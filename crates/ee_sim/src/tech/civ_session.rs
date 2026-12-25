//! Civilization upgrades in a single simulation session. Each effect re-resolves
//! the player and releases the world before calling a unit or technology service.

use super::capture_rec::{CivilizationFiles, UpgradeRecord};
use super::civ::UpgradePlan;
use super::civ_apply::{self, EeTechCivStats, LevelValue, PlayerChange, StatStep, UpgradeChange};
use super::civ_file::Civilization;
use super::civilization::cost_now;
use super::nodes::{active_tree, BoundTree};
use crate::ids::TechnologyId;
use crate::ids::{CivUpgrade, ClassId};
use crate::ids::{PlayerHandle, PlayerId, TechNodeId, UnitHandle};
use crate::units::player_units::Roster;
use crate::units::uu_body::HealthUpgrade;
use crate::world::game_hooks::GameWorld;
use crate::world::Player;
use ee_data::generated::rules_gen::CivApply;

#[path = "civ_replay.rs"]
mod replay;
pub use replay::{Replay, ReplayKind};

/// File application and adaptation fund each price before checking affordability. Reapplying a
/// previously purchased effect to another slot leaves the budget untouched.
enum Charge {
    Free,
    Accepted { fallback_custom: bool },
    Funded { allow_custom: Option<bool> },
}

impl Charge {
    fn prepare(self, world: &mut crate::World, player: Option<PlayerHandle>, upgrade: CivUpgrade) -> Option<PlayerId> {
        let seat = world.player_by_handle(player)?.player_id()?;
        let allow = match self {
            Self::Free => return Some(seat),
            Self::Accepted { fallback_custom } => crate::world::WorldView::from_world(world)
                .map_or(fallback_custom, |w| w.lobby_options().get().allow_custom_civs),
            Self::Funded { allow_custom } => allow_custom.unwrap_or_else(|| {
                crate::world::WorldView::from_world(world).is_some_and(|w| w.lobby_options().get().allow_custom_civs)
            }),
        };
        let civ = &world.player_by_handle(player)?.civilization;
        let cost = cost_now(&world.tech().civ, civ.purchased_upgrades.as_slice(), upgrade);
        let buyer = world.player_by_handle_mut(player)?;
        let civ = &mut buyer.civilization;
        if matches!(self, Self::Funded { .. }) {
            civ.max_points = civ.max_points.wrapping_add(cost);
            civ.available_points = civ.max_points;
        }
        // Check the funded balance, including overflow of the grant.
        if allow && cost > civ.available_points {
            return None;
        }
        civ.available_points = civ.available_points.wrapping_sub(cost);
        civ.purchased_upgrades.push(upgrade);
        Some(seat)
    }
}

/// All inputs to the effect walk, sampled after charging the buyer. No
/// session access is needed to price, commit or capture this snapshot.
pub(crate) struct PreparedUpgrade {
    /// Who pays; `None` for an effect that is applied without a purchase.
    buyer: Option<PlayerHandle>,
    target: PlayerId,
    plan: UpgradePlan,
    before: Option<UpgradeRecord>,
}

impl PreparedUpgrade {
    fn snapshot(world: &crate::World, buyer: Option<PlayerHandle>, target: PlayerId, upgrade: CivUpgrade) -> Self {
        let plan = UpgradePlan::in_world(world, upgrade);
        let before = plan.capture.as_ref().map(|_| UpgradeRecord::begin(world, upgrade, target, plan.unit_types()));
        Self { buyer, target, plan, before }
    }

    fn capture(&self) -> Option<&CivilizationFiles> {
        self.plan.capture.as_ref()
    }

    /// Adaptation binds the display name and funds its exact live price
    /// in the conversion phase. Effects run after releasing the borrow.
    pub(crate) fn adaptation(world: &mut crate::World, player: PlayerHandle, upgrade: CivUpgrade) -> Option<Self> {
        if !world.may_buy(Some(player), upgrade) {
            return None;
        }
        CivilizationEdit::new(world, player.into()).purchase(upgrade, None, Charge::Funded { allow_custom: None })
    }

    /// Return only after media and capture have seen the effects. A file or
    /// grant can then settle this purchase while preparing its successor.
    #[cfg(not(test))]
    pub(crate) fn apply_effects(
        self,
        owner: &dyn GameWorld,
        sim_world: &mut crate::World,
    ) -> (bool, Option<PlayerHandle>) {
        let PreparedUpgrade { target, plan, before, buyer } = self;
        let mut session = Session { owner };
        let result = plan.apply(&mut session, target, sim_world);
        if let Some((files, before)) = plan.capture.as_ref().zip(before) {
            let bytes = session.finish_record(target, before, result, sim_world);
            files.commit(b"CVAP", &bytes);
        }
        (result, buyer)
    }
}

/// Inputs supplied with a server-approved civilization. A published game
/// takes precedence for lobby rules and the local slot, including changes
/// made during earlier upgrade effects.
#[derive(Clone, Copy)]
pub struct GrantRules {
    pub can_buy: bool,
    pub allow_custom: bool,
    pub local: Option<PlayerId>,
}

enum Funding {
    File(Option<bool>),
    Grant { slot: PlayerId, rules: GrantRules },
}

/// A published slot can refer to a staged player. Only consult the installed
/// roster in a session without a published header.
fn resolve_player(world: &crate::World, source: Roster) -> Option<PlayerHandle> {
    match source {
        Roster::Slot(slot) if crate::world::WorldView::from_world(world).is_none() => world.player_key(slot),
        _ => source.resolve_key(world),
    }
}

/// The first purchase pauses before effects so the recording can include
/// the premade catalog. No file service is needed by the simulation.
#[must_use]
pub struct Application<'a> {
    owner: &'a dyn GameWorld,
    player: Option<PlayerHandle>,
    funding: Funding,
    pending: Option<PreparedUpgrade>,
    remaining: std::slice::Iter<'a, CivUpgrade>,
    #[cfg(not(test))]
    traits: bool,
}

impl Civilization {
    /// Commit a server-approved choice against the existing budget. Unlike a
    /// file import this preserves earlier purchases and stops on refusal.
    pub fn accept<'a>(
        &'a self,
        owner: &'a dyn GameWorld,
        slot: PlayerId,
        rules: GrantRules,
        sim_world: &mut crate::World,
    ) -> Option<Application<'a>> {
        self.start(owner, Roster::Slot(slot), Funding::Grant { slot, rules }, true, sim_world)
    }

    /// A standalone choice uses the simulation's own lobby rules.
    #[cfg(not(test))]
    pub fn apply(&self, owner: &dyn GameWorld, player: PlayerHandle, sim_world: &mut crate::World) {
        let app = self
            .start(owner, player.into(), Funding::File(None), false, sim_world)
            .expect("file import cannot be refused");
        if app.pending.is_some() {
            app.finish(sim_world);
        }
    }

    /// The editor and campaign can supply lobby rules before publishing
    /// the player. Clear previous purchases and start a fresh funded budget.
    pub fn begin<'a>(
        &'a self,
        owner: &'a dyn GameWorld,
        player: impl Into<Roster>,
        allow_custom: Option<bool>,
        sim_world: &mut crate::World,
    ) -> Application<'a> {
        self.start(owner, player.into(), Funding::File(allow_custom), true, sim_world)
            .expect("file import cannot be refused")
    }

    fn start<'a>(
        &'a self,
        owner: &'a dyn GameWorld,
        source: Roster,
        funding: Funding,
        staged: bool,
        sim_world: &mut crate::World,
    ) -> Option<Application<'a>> {
        let mut application = Application {
            owner,
            player: None,
            funding,
            pending: None,
            remaining: self.upgrades.iter(),
            #[cfg(not(test))]
            traits: true,
        };
        application.advance(ChoiceStep::Open { source, name: &self.name, staged }, sim_world)?;
        Some(application)
    }
}

enum ChoiceStep<'a> {
    Open { source: Roster, name: &'a [u8], staged: bool },
    AfterEffects(Option<PlayerHandle>),
}

impl Application<'_> {
    /// File imports skip refusals, but a server grant stops at the first
    /// unaffordable item. Neither can run an effect during this decision.
    /// What a mod refuses is passed over by both.
    fn prepare_next(&mut self, world: &mut crate::World) {
        let player = self.player;
        let ready = match self.funding {
            Funding::File(allow_custom) => self.remaining.find_map(|&upgrade| {
                if !world.may_buy(player, upgrade) {
                    return None;
                }
                CivilizationEdit::new(world, player.into()).purchase(upgrade, None, Charge::Funded { allow_custom })
            }),
            Funding::Grant { slot, rules } => {
                self.remaining.find(|&&u| world.may_buy(player, u)).and_then(|&upgrade| {
                    CivilizationEdit::new(world, player.into()).purchase(
                        upgrade,
                        Some(slot),
                        Charge::Accepted { fallback_custom: rules.allow_custom },
                    )
                })
            }
        };
        self.pending = ready;
    }

    pub fn capture(&self) -> Option<&CivilizationFiles> {
        self.pending.as_ref()?.capture()
    }

    #[cfg(not(test))]
    pub fn finish(mut self, sim_world: &mut crate::World) {
        loop {
            let buyer = self.pending.take().and_then(|upgrade| upgrade.apply_effects(self.owner, sim_world).1);
            self.advance(ChoiceStep::AfterEffects(buyer), sim_world).expect("accepted choice");
            if self.pending.is_none() {
                break;
            }
        }
        if self.traits {
            if let Some(player) = self.player {
                crate::tech::traits::apply(self.owner, player, true, sim_world);
                let args = [sim_world.script_player(player)];
                sim_world.announce(ee_data::mod_events::SimEvent::CivilizationApplied, &args);
            }
        }
    }

    /// Leave the player's units and technologies to the player: in the scenario editor, whose players are the
    /// scenario's.
    #[cfg(not(test))]
    pub fn without_traits(mut self) -> Self {
        self.traits = false;
        self
    }

    /// Bind the next purchase in the same edit that opened the choice
    /// or settled its predecessor. Staged callers get their capture pause
    /// even on refusal. A direct import with no effects can settle now.
    fn advance(&mut self, step: ChoiceStep<'_>, sim_world: &mut crate::World) -> Option<()> {
        self.owner.update_in(sim_world, |world| {
            let pause = match step {
                ChoiceStep::Open { source, name, staged } => {
                    self.player = resolve_player(world, source);
                    let Some(p) = world.player_by_handle_mut(self.player) else {
                        return matches!(self.funding, Funding::File(_)).then_some(());
                    };
                    let civ = &mut p.civilization;
                    match self.funding {
                        Funding::File(_) => {
                            civ.purchased_upgrades.clear();
                            civ.available_points = 0;
                            civ.max_points = 0;
                        }
                        Funding::Grant { rules, .. } if rules.can_buy && p.saved.civ_upgrades_purchased => return None,
                        Funding::Grant { .. } => {}
                    }
                    civ.name = crate::wide_text::WideText::from_bytes(name);
                    civ.unchanged = false;
                    staged
                }
                ChoiceStep::AfterEffects(Some(buyer)) => {
                    CivilizationEdit::new(world, buyer.into()).finish_purchase();
                    false
                }
                // An empty or refused first purchase must not be retried.
                ChoiceStep::AfterEffects(None) => {
                    self.settle(world);
                    return Some(());
                }
            };
            self.prepare_next(world);
            if !pause && self.pending.is_none() {
                self.settle(world);
            }
            Some(())
        })
    }

    fn settle(&self, world: &mut crate::World) {
        match self.funding {
            Funding::File(_) => {
                if let Some(p) = world.player_by_handle_mut(self.player) {
                    p.civilization.available_points = 0;
                }
            }
            Funding::Grant { rules, .. } => {
                let current = if crate::world::WorldView::from_world(world).is_some() {
                    Roster::Current.resolve_key(world)
                } else {
                    rules.local.and_then(|id| world.player_key(id))
                };
                if let Some(p) = world.player_by_handle_mut(self.player) {
                    p.saved.civ_upgrades_purchased = true;
                    if self.player != current {
                        p.saved.civilization_chosen = true;
                        p.saved.civilization_locked = true;
                    }
                }
            }
        }
    }
}

struct Session<'a> {
    owner: &'a dyn GameWorld,
}

fn research_target(
    world: &crate::World,
    player: Option<PlayerHandle>,
    prerequisite: TechnologyId,
    tech: TechnologyId,
) -> Option<(BoundTree, TechNodeId)> {
    let tree = active_tree(world, player)?;
    let required = world.tech().tree_get(tree, prerequisite)?;
    if !world.tech().fields(required).is_researched {
        return None;
    }
    let node = world.tech().tree_get(tree, tech)?;
    Some((BoundTree::of_node(world, node)?, node))
}

enum Resume {
    Health(HealthUpgrade),
    Area(crate::ids::GroupId),
}

/// The class list is frozen by the purchase, but every callback may
/// replace a player or upgrade. Keep only the scaled value and cursor.
struct StatWalk<'a> {
    batch: civ_apply::StatBatch<'a>,
    active: Option<(ClassId, f32, std::slice::Iter<'a, CivApply>)>,
}

impl StatWalk<'_> {
    fn pending(&self) -> bool {
        !self.batch.changes.is_empty() && (self.active.is_some() || !self.batch.units.is_empty())
    }

    fn advance(&mut self, mut edit: CivilizationEdit<'_>) -> Option<Resume> {
        while self.pending() {
            let (unit, value, mut changes) = if let Some(active) = self.active.take() {
                active
            } else {
                let (&unit, rest) = self.batch.units.split_first()?;
                self.batch.units = rest;
                let value = match self.batch.value {
                    LevelValue::Fixed(value) => value,
                    scaled @ LevelValue::HitPoints(_) => {
                        let Some(factor) = EeTechCivStats::hit_point_factor(edit.world, edit.player.into(), unit)
                        else {
                            continue;
                        };
                        scaled.resolve(|| factor)
                    }
                };
                (unit, value, self.batch.changes.iter())
            };
            if let Some(callback) = edit.advance(unit, value, &mut changes) {
                if !changes.as_slice().is_empty() {
                    self.active = Some((unit, value, changes));
                }
                return Some(callback);
            }
            // Delivery occurs on edit exit. Never read the next class
            // ahead of outputs queued by this one.
            if edit.world.has_outputs() {
                break;
            }
        }
        None
    }
}

/// A single callback-free phase. Resolve slots again after any game call,
/// while explicit buyer handles can name players still being installed.
struct CivilizationEdit<'a> {
    world: &'a mut crate::World,
    player: Option<PlayerHandle>,
}

impl<'a> CivilizationEdit<'a> {
    fn new(world: &'a mut crate::World, source: Roster) -> Self {
        let player = resolve_player(world, source);
        Self { world, player }
    }

    fn finish_purchase(&mut self) {
        if let Some(player) = self.world.player_by_handle_mut(self.player) {
            player.civilization.unchanged = false;
        }
    }

    fn purchase(self, upgrade: CivUpgrade, target: Option<PlayerId>, charge: Charge) -> Option<PreparedUpgrade> {
        let id = charge.prepare(self.world, self.player, upgrade)?;
        Some(PreparedUpgrade::snapshot(self.world, self.player, target.unwrap_or(id), upgrade))
    }

    /// Advance until a callback. Each step observes the previous write,
    /// even when two rules update the same field.
    fn advance(
        &mut self,
        unit_type: ClassId,
        value: f32,
        changes: &mut std::slice::Iter<'_, CivApply>,
    ) -> Option<Resume> {
        let (world, player) = (&mut *self.world, self.player);
        for apply in changes {
            let stats = EeTechCivStats::for_player(world, player.into(), unit_type)?;
            match civ_apply::stat_step(apply, stats, value) {
                StatStep::Skip => {}
                StatStep::Write(stat) => {
                    stat.write(world, player.into(), unit_type);
                    if matches!(stat, UpgradeChange::AreaEffectScale(_)) {
                        crate::units::uu_body::mark_generated(world, player);
                        return Some(Resume::Area(world.player_by_handle(player)?.objects.selected_group?));
                    }
                }
                StatStep::HitPoints => {
                    let upgrade =
                        world.player_by_handle(player)?.objects.upgrades.get(unit_type.index()).copied().flatten();
                    if let Some(post) = HealthUpgrade::begin(world, upgrade, unit_type, value, player) {
                        return Some(Resume::Health(post));
                    }
                }
                StatStep::Population(change) => {
                    #[cfg(not(test))]
                    use crate::cp::player_game::production_limit;
                    #[cfg(test)]
                    fn production_limit(world: &mut crate::World, player: Option<PlayerHandle>) -> i32 {
                        let p = world.player_by_handle(player).unwrap();
                        assert!(!p.is_computer());
                        crate::units::player_econ::base_population_limit(world, p)
                    }
                    // Keep the original cap checks around the bonus write. An
                    // inactive computer can recount (and capture) on each call.
                    let mut limit = production_limit(world, player);
                    if change.uses_limit() {
                        limit = production_limit(world, player);
                    }
                    let bonus = &mut world.player_by_handle_mut(player)?.fields.share_bonus;
                    *bonus = change.bonus(*bonus, limit);
                    production_limit(world, player);
                }
                StatStep::HighGround => {
                    let field = &mut world.player_by_handle_mut(player)?.saved.high_ground_bonus;
                    *field = civ_apply::high_ground(*field, apply.mode, value);
                }
                StatStep::Conversion => {
                    let field = &mut world.player_by_handle_mut(player)?.fields.conversion_factor;
                    *field = civ_apply::conversion(*field, apply.mode, value);
                }
            }
        }
        None
    }

    /// A disallowed technology can recursively obsolete other nodes. Bind the
    /// tree while changing its flag, then leave the arena before the walk.
    fn change(self, change: PlayerChange) -> Option<(BoundTree, TechNodeId)> {
        match change {
            PlayerChange::Technology { technology, allow } => {
                let Self { world, player: handle } = self;
                let tree = active_tree(world, handle)?;
                let node = world.tech().tree_get(tree, technology)?;
                world.tech_mut().fields_mut(node).is_allowed = allow;
                if !allow {
                    return Some((BoundTree::of_node(world, node)?, node));
                }
            }
            PlayerChange::MiningLimit(n) => self.world.player_by_handle_mut(self.player)?.fields.mining_limit = n,
        }
        None
    }
}

/// Resolve the player slot just once, then follow the live successor of
/// the last match. A sight callback can change that link.
struct SightWalk {
    slot: PlayerId,
    kind: ClassId,
    previous: Option<UnitHandle>,
}

impl SightWalk {
    fn next(&mut self, world: &crate::World) -> Option<UnitHandle> {
        let mut handle = match self.previous {
            None => crate::units::player::with_player_in(world, resolve_player(world, Roster::Slot(self.slot)), |p| {
                p.objects.first_unit
            })?,
            Some(previous) => world.units().get_by_handle(previous)?.rts.next.and_then(|id| world.units().key_of(id)),
        };
        while let Some(row) = world.units().get_by_handle(handle) {
            let kind =
                row.unit.unit_class.and_then(|id| world.class(id)).map(|c| c.fields.unit_type).unwrap_or_default();
            if kind == self.kind {
                self.previous = handle;
                return handle;
            }
            handle = row.rts.next.and_then(|id| world.units().key_of(id));
        }
        None
    }
}

impl Session<'_> {
    fn player(&self, slot: PlayerId, sim_world: &crate::World) -> Option<PlayerHandle> {
        self.read(slot, |world, handle| world.player_by_handle(handle).map(Player::handle), sim_world)
    }

    fn finish_record(&self, slot: PlayerId, before: UpgradeRecord, result: bool, sim_world: &crate::World) -> Vec<u8> {
        self.read(slot, |world, player| before.finish(world, player, result), sim_world)
    }

    // Capture also needs to observe an absent player after an effect.
    fn read<R>(
        &self,
        slot: PlayerId,
        f: impl FnOnce(&crate::World, Option<PlayerHandle>) -> R,
        sim_world: &crate::World,
    ) -> R {
        f(sim_world, resolve_player(sim_world, Roster::Slot(slot)))
    }

    fn edit(
        &self,
        slot: PlayerId,
        change: PlayerChange,
        sim_world: &mut crate::World,
    ) -> Option<(BoundTree, TechNodeId)> {
        self.owner.update_in(sim_world, |world| CivilizationEdit::new(world, Roster::Slot(slot)).change(change))
    }
}

#[cfg(not(test))]
use {super::civ_apply::CivHost, crate::units::group_host::GameGroups};

#[cfg(not(test))]
impl CivHost for Session<'_> {
    fn checked_value(
        &mut self,
        player: PlayerId,
        unit_type: ClassId,
        value: LevelValue,
        sim_world: &crate::World,
    ) -> Option<f32> {
        self.read(
            player,
            |w, p| {
                EeTechCivStats::for_player(w, p.into(), unit_type)?;
                Some(value.resolve(|| crate::units::player_civ::variant_factor(w, unit_type)))
            },
            sim_world,
        )
    }
    fn apply_stats(&mut self, player: PlayerId, batch: civ_apply::StatBatch<'_>, sim_world: &mut crate::World) {
        let mut walk = StatWalk { batch, active: None };
        while walk.pending() {
            let next = self
                .owner
                .update_in(sim_world, |world| walk.advance(CivilizationEdit::new(world, Roster::Slot(player))));
            match next {
                Some(Resume::Health(post)) => post.apply(self.owner, sim_world),
                Some(Resume::Area(group)) => crate::units::group_obj::show_selection_areas(
                    &mut GameGroups::for_owner(self.owner),
                    group,
                    sim_world,
                ),
                None => {}
            }
        }
    }
    fn sight(&mut self, player: PlayerId, unit_type: ClassId, enabled: bool, sim_world: &mut crate::World) {
        let mut walk = SightWalk { slot: player, kind: unit_type, previous: None };
        while let Some((sight, at)) = (|world: &crate::World| {
            while let Some(current) = walk.next(world) {
                if let Some(prepared) = crate::units::sight_host::PreparedSight::complex(world, current, None) {
                    return Some(prepared);
                }
            }
            None
        })(sim_world)
        {
            sight.run(self.owner, at, enabled, sim_world);
        }
    }
    fn change_player(&mut self, player: PlayerId, change: PlayerChange, sim_world: &mut crate::World) {
        if let Some((tree, node)) = self.edit(player, change, sim_world) {
            tree.walk_in(self.owner).set_obsolete(node, true, sim_world);
        }
    }
    fn research(&mut self, player: PlayerId, tech: TechnologyId, sim_world: &mut crate::World) {
        let tree = self.read(player, |w, p| BoundTree::resolve(w, active_tree(w, p)?), sim_world);
        if let Some(tree) = tree {
            tree.walk_in(self.owner).research(tech, None, sim_world);
        }
    }
    fn research_if(
        &mut self,
        player: PlayerId,
        prerequisite: TechnologyId,
        tech: TechnologyId,
        sim_world: &mut crate::World,
    ) {
        if let Some((tree, node)) = self.read(player, |w, p| research_target(w, p, prerequisite, tech), sim_world) {
            tree.walk_in(self.owner).research_node_now(node, sim_world);
        }
    }
    fn pulse_sight(&mut self, player: PlayerId, unit_type: ClassId, radius: f32, sim_world: &mut crate::World) {
        crate::units::player_body::PulseTargets::Placed { player, kind: unit_type, radius }
            .run(&GameGroups::for_owner(self.owner), sim_world);
    }
    fn camouflage(&mut self, player: PlayerId, sim_world: &mut crate::World) {
        if let Some(player) = self.player(player, sim_world) {
            crate::units::player_body::camouflage(&mut GameGroups::for_owner(self.owner), player, true, sim_world);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ClassId, PlayerId};
    use crate::tech::civ::{EeTechCivCategory, EeTechCivLevel};
    use crate::world::game_hooks::TestOwner;
    use crate::world::view_tests::FakeWorld;
    use crate::world::{unit::Unit, unit_class::UnitClass, WorldView};

    fn seat(number: u8) -> PlayerId {
        PlayerId::new(number).unwrap()
    }

    /// An upgrade to this level of the first category.
    fn up(level: u32) -> CivUpgrade {
        CivUpgrade::new(0, level)
    }

    fn install(owner: &dyn GameWorld, header: &mut FakeWorld) -> PlayerHandle {
        let handle = owner.update(|world| {
            let id = PlayerId::new(2).unwrap();
            let mut player = Box::new(Player::new());
            player.rts.player_id = PlayerId::new(2).unwrap();
            player.fields.share_bonus = 3;
            player.saved.high_ground_bonus = 3.5;
            player.civilization.max_points = 90;
            player.civilization.available_points = 5;
            world.set_player(id, player);
            header.rts.players[2] = Some(world.player(id).unwrap().handle());
            world.player_key(id).unwrap()
        });
        let publication = WorldView::fixture(header).fixture_records();
        owner.update(|world| crate::world::game_hooks::GameSession::publish(world, publication));
        handle
    }

    #[test]
    fn free_and_refused_upgrades_leave_the_same_player_budget_unchanged() {
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        let mut header = FakeWorld::default();
        header.lobby.allow_custom_civs = true;
        let player = install(owner, &mut header);
        owner.update(|world| {
            let tables = world.tech_mut().civ_mut();
            tables.categories.push(EeTechCivCategory { cost: 25, ..Default::default() });
            tables.levels.push(vec![EeTechCivLevel { value: 1.0, bonus: 0.25 }]);
        });
        assert!(owner
            .update(|w| CivilizationEdit::new(w, player.into()).purchase(
                up(1),
                None,
                Charge::Accepted { fallback_custom: true }
            ))
            .is_none());
        let free = owner
            .update(|world| CivilizationEdit::new(world, player.into()).purchase(up(1), Some(seat(7)), Charge::Free))
            .unwrap();
        assert_eq!((free.target, free.buyer), (seat(7), Some(player)));
        owner.inspect(|world| {
            let civ = &world.player_by_handle(player).unwrap().civilization;
            assert_eq!((civ.max_points, civ.available_points), (90, 5));
            assert!(civ.purchased_upgrades.as_slice().is_empty());
        });
        assert!(owner
            .update(|w| {
                header.lobby.allow_custom_civs = false;
                w.lobby_options.fields = header.lobby;
                CivilizationEdit::new(w, player.into()).purchase(
                    up(1),
                    None,
                    Charge::Accepted { fallback_custom: true },
                )
            })
            .is_some());
        owner.inspect(|world| {
            let civ = &world.player_by_handle(player).unwrap().civilization;
            assert_eq!(civ.available_points, 5u32.wrapping_sub(25));
            assert_eq!(civ.purchased_upgrades.as_slice(), &[up(1)]);
        });
    }

    #[test]
    fn staged_purchase_needs_only_the_borrowed_world() {
        let mut world = crate::World::new();
        let mut player = Box::new(Player::new());
        player.rts.player_id = PlayerId::new(4).unwrap();
        let buyer = world.register_unplaced_player(player);
        let ready = CivilizationEdit::new(&mut world, buyer.into())
            .purchase(up(1), None, Charge::Accepted { fallback_custom: true })
            .unwrap();
        assert_eq!((ready.target, ready.buyer), (seat(4), Some(buyer)));
        let player = world.player_by_handle(buyer).unwrap();
        assert_eq!(player.civilization.purchased_upgrades.as_slice(), &[up(1)]);
    }

    #[test]
    fn replay_holds_the_before_record_only_while_capturing() {
        let sim_world = &mut crate::World::new();
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        assert!(owner
            .inspect(|world| PreparedUpgrade::snapshot(world, None, seat(16), CivUpgrade::new(1, 2)))
            .before
            .is_none());
        owner.inspect(|w| w.shared.recording.attach(Vec::<u8>::new(), &[]).unwrap());
        let pending = owner.inspect(|world| PreparedUpgrade::snapshot(world, None, seat(16), CivUpgrade::new(1, 2)));
        assert!(pending.capture().is_some());
        let bytes = Session { owner }.finish_record(pending.target, pending.before.unwrap(), true, sim_world);
        assert_eq!(&bytes[..8], &[2, 0, 1, 0, 16, 0, 0, 0]);
    }

    #[test]
    fn accepted_grant_stops_on_refusal_then_locks_remote_and_rejects_duplicates() {
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        let mut header = FakeWorld::default();
        header.lobby.allow_custom_civs = true;
        let player = install(owner, &mut header);
        let slot = PlayerId::new(2).unwrap();
        owner.update(|world| {
            let tables = world.tech_mut().civ_mut();
            tables.categories.push(EeTechCivCategory { cost: 25, ..Default::default() });
            tables.levels.push(vec![EeTechCivLevel { value: 1.0, bonus: 0.25 }]);
            let civ = &mut world.player_by_handle_mut(player).unwrap().civilization;
            civ.available_points = 30;
            civ.purchased_upgrades.push(CivUpgrade::new(1, 0));
        });
        // Both fallback inputs disagree with the published session.
        let rules = GrantRules { can_buy: true, allow_custom: false, local: Some(slot) };
        let grant = Civilization { name: b"Rome".to_vec(), upgrades: vec![up(1), up(1), up(0)] };
        let mut app = owner.update(|sim_world| grant.accept(owner, slot, rules, sim_world)).unwrap();
        let first = app.pending.take().unwrap();
        assert_eq!((first.target, first.buyer), (seat(2), Some(player)));
        assert!(!owner.inspect(|w| w.player(slot).unwrap().saved.civ_upgrades_purchased));
        owner.update(|sim_world| app.advance(ChoiceStep::AfterEffects(first.buyer), sim_world)).unwrap();
        assert!(app.pending.is_none());
        let duplicate = Civilization { name: b"Other".to_vec(), upgrades: vec![] };
        assert!(owner.update(|sim_world| duplicate.accept(owner, slot, rules, sim_world)).is_none());
        owner.inspect(|world| {
            let p = world.player(slot).unwrap();
            assert!(p.saved.civ_upgrades_purchased && p.saved.civilization_locked && p.saved.civilization_chosen);
            let civ = &p.civilization;
            assert_eq!(civ.name.bytes_vec(), b"Rome");
            assert!(!civ.unchanged);
            assert_eq!(civ.purchased_upgrades.as_slice(), &[CivUpgrade::new(1, 0), up(1)]);
            assert_eq!((civ.max_points, civ.available_points), (90, 5));
        });
    }

    #[test]
    fn grant_rechecks_lobby_after_effects_but_never_retries_a_refused_first_item() {
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        let mut header = FakeWorld::default();
        header.lobby.allow_custom_civs = true;
        let player = install(owner, &mut header);
        let slot = PlayerId::new(2).unwrap();
        owner.update(|world| {
            let tables = world.tech_mut().civ_mut();
            tables.categories.push(EeTechCivCategory { cost: 4, ..Default::default() });
            tables.levels.push(vec![EeTechCivLevel { value: 1.0, bonus: 0.25 }]);
        });
        let rules = GrantRules { can_buy: false, allow_custom: true, local: None };
        let grant = Civilization { name: b"Rome".to_vec(), upgrades: vec![up(1); 2] };
        let mut refused = owner.update(|sim_world| grant.accept(owner, slot, rules, sim_world)).unwrap();
        assert!(refused.pending.is_none());
        assert!(!owner.inspect(|w| w.player(slot).unwrap().saved.civ_upgrades_purchased));
        owner.update(|world| world.player_by_handle_mut(player).unwrap().civilization.available_points = 25);
        owner.update(|sim_world| refused.advance(ChoiceStep::AfterEffects(None), sim_world)).unwrap();
        assert!(refused.pending.is_none());
        owner.inspect(|w| {
            let p = w.player(slot).unwrap();
            assert!(p.saved.civ_upgrades_purchased);
            assert!(p.civilization.purchased_upgrades.as_slice().is_empty());
        });

        let mut accepted = owner.update(|sim_world| grant.accept(owner, slot, rules, sim_world)).unwrap();
        let first = accepted.pending.take().unwrap();
        // The first effect can touch player state and even change the lobby.
        owner.update(|world| {
            let civ = &mut world.player_by_handle_mut(player).unwrap().civilization;
            assert_eq!(civ.available_points, 0);
            civ.unchanged = true;
            header.lobby.allow_custom_civs = false;
            world.lobby_options.fields = header.lobby;
        });
        owner.update(|sim_world| accepted.advance(ChoiceStep::AfterEffects(first.buyer), sim_world)).unwrap();
        let second = accepted.pending.take().unwrap();
        owner.inspect(|world| {
            let civ = &world.player_by_handle(player).unwrap().civilization;
            assert!(!civ.unchanged);
            assert_eq!(civ.purchased_upgrades.as_slice(), &[up(1); 2]);
            assert_eq!(civ.available_points, 0u32.wrapping_sub(29));
        });
        owner.update(|sim_world| accepted.advance(ChoiceStep::AfterEffects(second.buyer), sim_world)).unwrap();
        assert!(accepted.pending.is_none());
    }

    #[test]
    fn standalone_local_scenario_grants_can_repeat_and_resolve_effects_without_a_header() {
        let sim_world = &mut crate::World::new();
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        let slot = PlayerId::new(2).unwrap();
        owner.update(|world| {
            let mut p = Box::new(Player::new());
            p.rts.player_id = PlayerId::new(2).unwrap();
            p.saved.civ_upgrades_purchased = true;
            world.set_player(slot, p);
        });
        let rules = GrantRules { can_buy: false, allow_custom: true, local: Some(slot) };
        let grant = Civilization { name: b"Local".to_vec(), upgrades: vec![] };
        let mut app = owner.update(|sim_world| grant.accept(owner, slot, rules, sim_world)).unwrap();
        let session = Session { owner };
        assert!(session
            .owner
            .update(|sim_world| session.edit(seat(2), PlayerChange::MiningLimit(19), sim_world))
            .is_none());
        app.advance(ChoiceStep::AfterEffects(None), sim_world).unwrap();
        assert_eq!(
            session.owner.update(|sim_world| session.read(
                seat(2),
                |w, p| w.player_by_handle(p).unwrap().fields.mining_limit,
                sim_world
            )),
            19
        );
        owner.inspect(|world| {
            let p = world.player(slot).unwrap();
            assert_eq!(p.civilization.name.bytes_vec(), b"Local");
            assert!(p.saved.civ_upgrades_purchased);
            assert!(!p.saved.civilization_locked && !p.saved.civilization_chosen);
        });
    }

    #[test]
    fn file_replaces_purchases_and_funds_each_live_cost_before_effects() {
        let mut header = FakeWorld::default();
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        let player = install(owner, &mut header);
        owner.update(|w| {
            let tables = w.tech_mut().civ_mut();
            tables.categories.push(EeTechCivCategory { cost: 4, ..Default::default() });
            tables.levels.push(vec![EeTechCivLevel { value: 1.0, bonus: 0.25 }]);
            w.player_by_handle_mut(player).unwrap().civilization.purchased_upgrades.push(up(77));
        });
        let file = Civilization { name: b"Rome".to_vec(), upgrades: vec![up(1); 2] };
        let mut app = owner.update(|sim_world| file.begin(owner, player, Some(true), sim_world));
        let first = app.pending.take().unwrap();
        assert_eq!((first.target, first.buyer), (seat(2), Some(player)));
        owner.inspect(|w| {
            let civ = &w.player_by_handle(player).unwrap().civilization;
            assert_eq!(civ.name.bytes_vec(), b"Rome");
            assert!(!civ.unchanged);
            assert_eq!(civ.purchased_upgrades.as_slice(), &[up(1)]);
            assert_eq!((civ.available_points, civ.max_points), (0, 25));
        });
        owner.update(|sim_world| app.advance(ChoiceStep::AfterEffects(first.buyer), sim_world)).unwrap();
        let second = app.pending.take().unwrap();
        owner.inspect(|w| {
            let civ = &w.player_by_handle(player).unwrap().civilization;
            assert_eq!(civ.purchased_upgrades.as_slice(), &[up(1); 2]);
            assert_eq!((civ.available_points, civ.max_points), (25, 54));
        });
        owner.update(|sim_world| app.advance(ChoiceStep::AfterEffects(second.buyer), sim_world)).unwrap();
        owner.inspect(|w| {
            let civ = &w.player_by_handle(player).unwrap().civilization;
            assert_eq!((civ.available_points, civ.max_points), (0, 54));
        });
    }

    #[test]
    fn adaptation_funds_the_live_price_before_committing_the_purchase() {
        let mut header = FakeWorld::default();
        header.lobby.allow_custom_civs = true;
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        let player = install(owner, &mut header);
        owner.update(|w| {
            let tables = w.tech_mut().civ_mut();
            tables.categories.push(EeTechCivCategory { cost: 4, ..Default::default() });
            tables.levels.push(vec![EeTechCivLevel { value: 1.0, bonus: 0.25 }]);
            w.player_by_handle_mut(player).unwrap().civilization.purchased_upgrades.push(up(1));
        });
        assert!(owner
            .update(|w| CivilizationEdit::new(w, player.into()).purchase(
                up(1),
                None,
                Charge::Accepted { fallback_custom: true }
            ))
            .is_none());
        let pending = owner.update(|world| PreparedUpgrade::adaptation(world, player, up(1))).unwrap();
        assert_eq!((pending.target, pending.buyer, pending.plan.index), (seat(2), Some(player), 1));
        owner.inspect(|world| {
            let civ = &world.player_by_handle(player).unwrap().civilization;
            assert_eq!(civ.max_points, 119);
            assert_eq!(civ.available_points, 90);
            assert_eq!(civ.purchased_upgrades.as_slice(), &[up(1); 2]);
        });
        assert!(PreparedUpgrade::adaptation(&mut crate::World::new(), player, up(1)).is_none());
    }

    #[test]
    fn effects_resolve_only_the_published_player_of_their_own_world() {
        let mut header = FakeWorld::default();
        let mut other_header = FakeWorld::default();
        let cell = TestOwner::default();
        let other = TestOwner::default();
        install(&cell, &mut header);
        install(&other, &mut other_header);
        let host = Session { owner: &cell };
        assert!(host
            .owner
            .update(|sim_world| host.read(
                seat(2),
                |w, p| research_target(w, p, TechnologyId::new(7), TechnologyId::new(7)),
                sim_world
            ))
            .is_none());
        let node = host.owner.update(|w| {
            let tech = w.tech_mut();
            tech.begin_database();
            let tree = tech.new_tree();
            let epoch = tech.prepare_epoch(tree, 0);
            let node = tech.prepare_node(epoch);
            tech.node_data_mut(node).unwrap().fields.id = TechnologyId::new(7);
            tech.index_database_node(epoch, 0, node);
            tech.finish_database(tree, 1);
            w.player_mut(PlayerId::new(2).unwrap()).unwrap().objects.technologies = Some(tree);
            node
        });
        assert!(host
            .owner
            .update(|sim_world| host.read(
                seat(2),
                |w, p| research_target(w, p, TechnologyId::new(7), TechnologyId::new(7)),
                sim_world
            ))
            .is_none());
        host.owner.update(|w| w.tech_mut().fields_mut(node).is_researched = true);
        assert_eq!(
            host.owner
                .update(|sim_world| host.read(
                    seat(2),
                    |w, p| research_target(w, p, TechnologyId::new(7), TechnologyId::new(7)),
                    sim_world
                ))
                .map(|(_, n)| n),
            Some(node)
        );
        assert!(Session { owner: &other }
            .owner
            .update(|sim_world| Session { owner: &other }.read(
                seat(2),
                |w, p| research_target(w, p, TechnologyId::new(7), TechnologyId::new(7)),
                sim_world
            ))
            .is_none());
        let allow = |allow| PlayerChange::Technology { technology: TechnologyId::new(7), allow };
        assert!(host.owner.update(|sim_world| host.edit(seat(2), allow(true), sim_world)).is_none());
        assert!(host.owner.inspect(|w| w.tech().fields(node).is_allowed));
        assert_eq!(
            host.owner.update(|sim_world| host.edit(seat(2), allow(false), sim_world)).map(|(_, id)| id),
            Some(node)
        );
        assert!(!host.owner.inspect(|w| w.tech().fields(node).is_allowed));
        assert_eq!(
            host.owner.update(|sim_world| host.read(
                seat(5),
                |w, p| w.player_by_handle(p).map_or(0, |p| p.fields.share_bonus),
                sim_world
            )),
            0
        );
        assert!(host.owner.update(|sim_world| host.edit(seat(2), PlayerChange::MiningLimit(12), sim_world)).is_none());
        assert_eq!(
            host.owner.update(|sim_world| host.read(
                seat(2),
                |w, p| w.player_by_handle(p).unwrap().saved.high_ground_bonus,
                sim_world
            )),
            3.5
        );
        assert!(Session { owner: &other }
            .owner
            .update(|sim_world| Session { owner: &other }.edit(seat(2), PlayerChange::MiningLimit(55), sim_world))
            .is_none());
        assert_eq!(
            host.owner.update(|sim_world| host.read(
                seat(2),
                |w, p| w.player_by_handle(p).unwrap().fields.mining_limit,
                sim_world
            )),
            12
        );
    }

    #[test]
    fn pending_output_stops_a_stat_batch_before_the_next_class_lookup() {
        use ee_data::generated::rules_gen::*;
        let mut world = crate::World::new();
        let id = ClassId::new(1);
        world.unit_classes_mut().insert(id, UnitClass::new());
        let mut player = Box::new(Player::new());
        let old = world.register_upgrade(crate::world::UnitClassUpgrade::new(Some(id)));
        let new = world.register_upgrade(crate::world::UnitClassUpgrade::new(Some(id)));
        player.objects.upgrades = vec![None, Some(old)];
        let handle = world.register_unplaced_player(player);
        let changes = [CivApply { stat: K_CIV_STAT_ATTACK, mode: K_CIV_MODE_ADD, ..Default::default() }];
        let batch =
            civ_apply::StatBatch { units: &[ClassId::new(1); 3], value: LevelValue::Fixed(2.), changes: &changes };
        let mut walk = StatWalk { batch, active: None };
        world.improvement_rejected(Vec::new());
        assert!(walk.advance(CivilizationEdit::new(&mut world, handle.into())).is_none());
        assert!(walk.pending());
        assert_eq!(world.upgrade(old).unwrap().fields.attack, 2.);
        assert!(world.take_outputs().is_some());
        world.player_by_handle_mut(handle).unwrap().objects.upgrades[1] = Some(new);
        assert!(walk.advance(CivilizationEdit::new(&mut world, handle.into())).is_none());
        assert!(!walk.pending());
        assert_eq!(world.upgrade(new).unwrap().fields.attack, 4.);
        assert_eq!(world.upgrade(old).unwrap().fields.attack, 2.);
    }

    #[test]
    fn stat_changes_resume_after_area_and_apply_population_in_the_same_borrow() {
        use ee_data::generated::rules_gen::*;
        let mut w = crate::World::new();
        let id = ClassId::new(1);
        w.unit_classes_mut().insert(id, UnitClass::new());
        let mut old = crate::world::UnitClassUpgrade::new(Some(id));
        old.fields.attack = 5.;
        let old = w.register_upgrade(old);
        let mut p = Box::new(Player::new());
        p.objects.upgrades = vec![None, Some(old)];
        p.objects.selected_group = Some(crate::ids::GroupId::from_parts(73, 1));
        let handle = w.register_unplaced_player(p);
        let changes = [
            K_CIV_STAT_ATTACK,
            K_CIV_STAT_ATTACK,
            K_CIV_STAT_AREA_EFFECT_SCALE,
            K_CIV_STAT_ATTACK,
            K_CIV_STAT_POPULATION,
        ]
        .map(|stat| CivApply { stat, mode: K_CIV_MODE_ADD, ..Default::default() });
        let batch = civ_apply::StatBatch {
            units: &[0, 1, 2].map(ClassId::new),
            value: LevelValue::Fixed(2.),
            changes: &changes,
        };
        let mut walk = StatWalk { batch, active: None };
        assert!(
            matches!(walk.advance(CivilizationEdit::new(&mut w, handle.into())), Some(Resume::Area(group)) if group.index() == 73)
        );
        assert!(walk.pending());
        assert_eq!(w.upgrade(old).unwrap().fields.attack, 9.);
        let mut new = crate::world::UnitClassUpgrade::new(Some(id));
        new.fields.attack = 20.;
        let new = w.register_upgrade(new);
        w.player_by_handle_mut(handle).unwrap().objects.upgrades[1] = Some(new);
        assert!(walk.advance(CivilizationEdit::new(&mut w, handle.into())).is_none());
        assert!(!walk.pending());
        assert_eq!(w.player_by_handle(handle).unwrap().fields.share_bonus, 2);
        assert_eq!(w.upgrade(old).unwrap().fields.attack, 9.);
        assert_eq!(w.upgrade(new).unwrap().fields.attack, 22.);
        w.population_rules = Some(crate::units::player_econ::PopulationRules {
            player_limit: 73,
            deathmatch: false,
            lobby_difficulty: 2,
            wonders_to_win: 1,
        });
        let share = CivApply { stat: K_CIV_STAT_POPULATION, mode: K_CIV_MODE_SHARE, ..Default::default() };
        assert!(CivilizationEdit::new(&mut w, handle.into())
            .advance(ClassId::new(1), 0.1, &mut [share].iter())
            .is_none());
        assert_eq!(w.player_by_handle(handle).unwrap().fields.share_bonus, 10);
        w.player_by_handle_mut(handle).unwrap().objects.upgrades.clear();
        let changes = [CivApply { stat: K_CIV_STAT_HIT_POINTS, mode: K_CIV_MODE_ADD, ..Default::default() }];
        let mut iter = changes.iter();
        match CivilizationEdit::new(&mut w, handle.into()).advance(ClassId::new(1), 2., &mut iter) {
            None => {}
            Some(Resume::Health(post)) => {
                let _ = post;
                panic!("stale health upgrade");
            }
            _ => panic!("unexpected continuation"),
        }
    }

    #[test]
    fn sight_visits_matching_units_without_holding_the_world() {
        let mut header = FakeWorld::default();
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        let player = install(owner, &mut header);
        let expected = owner.update(|w| {
            let class_id = ClassId::new(1);
            let mut class = UnitClass::new();
            class.fields.unit_type = ClassId::new(7);
            w.unit_classes_mut().insert(class_id, class);
            let mut matching = Box::new(Unit::new(false));
            matching.unit.unit_class = Some(class_id);
            let (id, target) = w.units_mut().insert(matching, false);
            let mut other = Box::new(Unit::new(false));
            other.rts.next = Some(id);
            let (_, head) = w.units_mut().insert(other, false);
            w.player_by_handle_mut(player).unwrap().objects.first_unit = Some(head);
            target
        });
        let session = Session { owner };
        let mut visited = Vec::new();
        let mut appended = None;
        let mut walk = SightWalk { slot: seat(2), kind: ClassId::new(7), previous: None };
        while let Some(u) = owner.inspect(|world| walk.next(world)) {
            visited.push((session.owner.update(|sim_world| session.player(seat(2), sim_world)), u));
            if u == expected {
                appended = Some(owner.update(|w| {
                    let mut added = Box::new(Unit::new(false));
                    added.unit.unit_class = Some(ClassId::new(1));
                    let (id, unit) = w.units_mut().insert(added, false);
                    w.units_mut().get_by_handle_mut(u).unwrap().rts.next = Some(id);
                    unit
                }));
            }
        }
        assert_eq!(visited, [(Some(player), expected), (Some(player), appended.unwrap())]);
    }
}
