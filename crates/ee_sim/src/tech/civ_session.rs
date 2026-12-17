//! Civilization upgrades in a single simulation session. Each effect re-resolves
//! the player and releases the world before calling a unit or technology service.

use super::capture_rec::{CivilizationFiles, UpgradeRecord};
use super::civ::UpgradePlan;
use super::civ_apply::{self, EeTechCivStats, LevelValue, PlayerChange, StatStep, UpgradeChange};
use super::civ_file::Civilization;
use super::civilization::cost_now;
use super::nodes::{active_tree, BoundTree};
use crate::ids::{PlayerId, TechNodeId};
use crate::units::player_objects::SelectedGroupHandle;
use crate::units::player_units::Roster;
use crate::units::uu_body::HealthUpgrade;
use crate::world::game_hooks::GameWorld;
use crate::world::Player;
use ee_data::generated::rules_gen::CivApply;

/// File application and adaptation fund each price before checking affordability. Reapplying a
/// previously purchased effect to another slot leaves the budget untouched.
enum Charge {
    Free,
    Purchase { allow_custom: bool },
    Accepted { fallback_custom: bool },
    Funded { allow_custom: Option<bool> },
}

impl Charge {
    fn prepare(self, world: &mut crate::World, player: u64, upgrade: u32) -> Option<u32> {
        let allow = match self {
            Self::Free => {
                let id = world.player_by_handle(player)?.rts.mPlayerID;
                return Some(id);
            }
            Self::Purchase { allow_custom } => allow_custom,
            Self::Accepted { fallback_custom } => crate::world::WorldView::from_world(world)
                .map_or(fallback_custom, |w| w.lobby_options().get().mAllowCustomCivs),
            Self::Funded { allow_custom } => allow_custom.unwrap_or_else(|| {
                crate::world::WorldView::from_world(world).is_some_and(|w| w.lobby_options().get().mAllowCustomCivs)
            }),
        };
        let civ = &world.player_by_handle(player)?.civilization;
        let cost = cost_now(&world.tech().civ, civ.mPurchasedUpgrades.as_slice(), upgrade);
        let buyer = world.player_by_handle_mut(player)?;
        let civ = &mut buyer.civilization;
        if matches!(self, Self::Funded { .. }) {
            civ.mMaxPoints = civ.mMaxPoints.wrapping_add(cost);
            civ.mAvailablePoints = civ.mMaxPoints;
        }
        // Check the funded balance, including overflow of the grant.
        if allow && cost > civ.mAvailablePoints {
            return None;
        }
        civ.mAvailablePoints = civ.mAvailablePoints.wrapping_sub(cost);
        civ.mPurchasedUpgrades.push(upgrade);
        Some(buyer.rts.mPlayerID)
    }
}

/// A committed purchase or a replay of a previously purchased upgrade.
/// The game can record its premade files before the first effect runs.
#[must_use]
pub struct Upgrade<'a> {
    owner: &'a dyn GameWorld,
    ready: PreparedUpgrade,
}

/// All inputs to the effect walk, sampled after charging the buyer. No
/// session access is needed to price, commit or capture this snapshot.
struct PreparedUpgrade {
    buyer: Option<u64>,
    target: i32,
    plan: UpgradePlan,
    before: Option<UpgradeRecord>,
    #[cfg(not(test))]
    assets: std::sync::Arc<crate::world::game_hooks::SharedWorld>,
}

impl PreparedUpgrade {
    fn snapshot(world: &crate::World, buyer: Option<u64>, target: i32, upgrade: u32) -> Self {
        let plan = UpgradePlan::in_world(world, upgrade);
        let before = plan.capture.as_ref().map(|_| UpgradeRecord::begin(world, upgrade, target, plan.unit_types()));
        Self {
            buyer,
            target,
            plan,
            before,
            #[cfg(not(test))]
            assets: world.shared.clone(),
        }
    }
}

impl<'a> Upgrade<'a> {
    pub fn replay(owner: &'a dyn GameWorld, upgrade: u32, target: i32) -> Self {
        let ready = super::store::with_in(owner, |_, world| PreparedUpgrade::snapshot(world, None, target, upgrade));
        Self { owner, ready }
    }

    /// Only charged purchases change the budget. Even an invalid effect
    /// still counts as a purchase once its cost has been committed.
    pub fn purchase(
        owner: &'a dyn GameWorld,
        player: u64,
        upgrade: u32,
        target: Option<i32>,
        purchase_rules: Option<bool>,
    ) -> Option<Self> {
        let charge = purchase_rules.map_or(Charge::Free, |allow_custom| Charge::Purchase { allow_custom });
        Self::prepare(owner, player, upgrade, target, charge)
    }

    fn prepare(
        owner: &'a dyn GameWorld,
        player: u64,
        upgrade: u32,
        target: Option<i32>,
        charge: Charge,
    ) -> Option<Self> {
        if player == 0 {
            return None;
        }
        let ready =
            super::store::edit_in(owner, |edit| edit.civilization(player.into()).purchase(upgrade, target, charge))?;
        Some(Self { owner, ready })
    }

    pub fn capture(&self) -> Option<&CivilizationFiles> {
        self.ready.plan.capture.as_ref()
    }

    #[cfg(not(test))]
    pub fn apply(self) -> bool {
        let owner = self.owner;
        let (result, buyer) = self.apply_effects();
        if let Some(player) = buyer {
            super::store::edit_in(owner, |edit| edit.civilization(player.into()).finish_purchase());
        }
        result
    }

    /// Return only after media and capture have seen the effects. A file or
    /// grant can then settle this purchase while preparing its successor.
    #[cfg(not(test))]
    fn apply_effects(self) -> (bool, Option<u64>) {
        let PreparedUpgrade { target, plan, before, assets, buyer } = self.ready;
        let mut session = Session { owner: self.owner, assets };
        let result = plan.apply(&mut session, target);
        if let Some((files, before)) = plan.capture.as_ref().zip(before) {
            let bytes = session.finish_record(target, before, result);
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
fn resolve_player(world: &crate::World, source: Roster) -> u64 {
    match source {
        Roster::Slot(index) if crate::world::WorldView::from_world(world).is_none() => {
            PlayerId::from_index(index).map_or(0, |id| world.player_handle(id))
        }
        _ => source.resolve(world),
    }
}

/// The first purchase pauses before effects so the recording can include
/// the premade catalog. No file service is needed by the simulation.
#[must_use]
pub struct Application<'a> {
    owner: &'a dyn GameWorld,
    player: u64,
    funding: Funding,
    pending: Option<Upgrade<'a>>,
    remaining: std::slice::Iter<'a, u32>,
}

impl Civilization {
    /// Commit a server-approved choice against the existing budget. Unlike a
    /// file import this preserves earlier purchases and stops on refusal.
    pub fn accept<'a>(
        &'a self,
        owner: &'a dyn GameWorld,
        slot: PlayerId,
        rules: GrantRules,
    ) -> Option<Application<'a>> {
        self.start(owner, Roster::Slot(slot.index()), Funding::Grant { slot, rules }, true)
    }

    /// A standalone choice uses the simulation's own lobby rules.
    #[cfg(not(test))]
    pub fn apply(&self, owner: &dyn GameWorld, player: u64) {
        let app = self.start(owner, player.into(), Funding::File(None), false).expect("file import cannot be refused");
        if app.pending.is_some() {
            app.finish();
        }
    }

    /// The editor and campaign can supply lobby rules before publishing
    /// the player. Clear previous purchases and start a fresh funded budget.
    pub fn begin<'a>(&'a self, owner: &'a dyn GameWorld, player: u64, allow_custom: Option<bool>) -> Application<'a> {
        self.start(owner, player.into(), Funding::File(allow_custom), true).expect("file import cannot be refused")
    }

    fn start<'a>(
        &'a self,
        owner: &'a dyn GameWorld,
        source: Roster,
        funding: Funding,
        staged: bool,
    ) -> Option<Application<'a>> {
        let mut application = Application { owner, player: 0, funding, pending: None, remaining: self.upgrades.iter() };
        application.advance(ChoiceStep::Open { source, name: &self.name, staged })?;
        Some(application)
    }
}

enum ChoiceStep<'a> {
    Open { source: Roster, name: &'a [u8], staged: bool },
    AfterEffects(Option<u64>),
}

impl Application<'_> {
    /// File imports skip refusals, but a server grant stops at the first
    /// unaffordable item. Neither can run an effect during this decision.
    fn prepare_next(&mut self, world: &mut crate::World) {
        let player = self.player;
        let ready = match self.funding {
            Funding::File(allow_custom) => self.remaining.find_map(|&upgrade| {
                CivilizationEdit::new(world, player.into()).purchase(upgrade, None, Charge::Funded { allow_custom })
            }),
            Funding::Grant { slot, rules } => self.remaining.next().and_then(|&upgrade| {
                CivilizationEdit::new(world, player.into()).purchase(
                    upgrade,
                    Some(i32::from(slot.raw())),
                    Charge::Accepted { fallback_custom: rules.allow_custom },
                )
            }),
        };
        self.pending = ready.map(|ready| Upgrade { owner: self.owner, ready });
    }

    pub fn capture(&self) -> Option<&CivilizationFiles> {
        self.pending.as_ref()?.capture()
    }

    #[cfg(not(test))]
    pub fn finish(mut self) {
        loop {
            let buyer = self.pending.take().and_then(|upgrade| upgrade.apply_effects().1);
            self.advance(ChoiceStep::AfterEffects(buyer)).expect("accepted choice");
            if self.pending.is_none() {
                break;
            }
        }
    }

    /// Bind the next purchase in the same edit that opened the choice
    /// or settled its predecessor. Staged callers get their capture pause
    /// even on refusal. A direct import with no effects can settle now.
    fn advance(&mut self, step: ChoiceStep<'_>) -> Option<()> {
        self.owner.update(|world| {
            let pause = match step {
                ChoiceStep::Open { source, name, staged } => {
                    self.player = resolve_player(world, source);
                    let Some(p) = world.player_by_handle_mut(self.player) else {
                        return matches!(self.funding, Funding::File(_)).then_some(());
                    };
                    let civ = &mut p.civilization;
                    match self.funding {
                        Funding::File(_) => {
                            civ.mPurchasedUpgrades.clear();
                            civ.mAvailablePoints = 0;
                            civ.mMaxPoints = 0;
                        }
                        Funding::Grant { rules, .. } if rules.can_buy && p.saved.mCivUpgradesPurchased => return None,
                        Funding::Grant { .. } => {}
                    }
                    civ.mName = crate::wide_text::WideText::from_bytes(name);
                    civ.mUnchanged = false;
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
                    p.civilization.mAvailablePoints = 0;
                }
            }
            Funding::Grant { rules, .. } => {
                let current = if crate::world::WorldView::from_world(world).is_some() {
                    Roster::Current.resolve(world)
                } else {
                    rules.local.map_or(0, |id| world.player_handle(id))
                };
                if let Some(p) = world.player_by_handle_mut(self.player) {
                    p.saved.mCivUpgradesPurchased = true;
                    if self.player != current {
                        p.saved.mCivilizationChosen = true;
                        p.saved.mCivilizationLocked = true;
                    }
                }
            }
        }
    }
}

/// Adaptation temporarily tops up the buyer before the normal purchase.
/// The conversion restores the previous available balance after effects run.
fn adaptation(owner: &dyn GameWorld, player: u64, upgrade: u32) -> Option<Upgrade<'_>> {
    Upgrade::prepare(owner, player, upgrade, None, Charge::Funded { allow_custom: None })
}

#[cfg(not(test))]
pub(crate) fn grant(owner: &dyn GameWorld, player: u64, upgrade: u32) {
    if let Some(purchase) = adaptation(owner, player, upgrade) {
        purchase.apply();
    }
}

struct Session<'a> {
    owner: &'a dyn GameWorld,
    #[cfg(not(test))]
    assets: std::sync::Arc<crate::world::game_hooks::SharedWorld>,
}

fn research_target(
    world: &crate::World,
    player: &Player,
    prerequisite: i32,
    tech: i32,
) -> Option<(BoundTree, TechNodeId)> {
    let tree = active_tree(world, player.as_handle())?;
    let required = world.tech().tree_get(tree, prerequisite)?;
    if !world.tech().fields(required).mIsResearched {
        return None;
    }
    let node = world.tech().tree_get(tree, tech)?;
    Some((BoundTree::of_node(world, node)?, node))
}

enum Resume {
    Health(HealthUpgrade),
    Area(SelectedGroupHandle),
}

/// The class list is frozen by the purchase, but every callback may
/// replace a player or upgrade. Keep only the scaled value and cursor.
struct StatWalk<'a> {
    batch: civ_apply::StatBatch<'a>,
    active: Option<(i64, f32, std::slice::Iter<'a, CivApply>)>,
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
                let unit = i64::from(unit);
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
pub(super) struct CivilizationEdit<'a> {
    world: &'a mut crate::World,
    player: u64,
}

impl<'a> CivilizationEdit<'a> {
    pub(super) fn new(world: &'a mut crate::World, source: Roster) -> Self {
        let player = resolve_player(world, source);
        Self { world, player }
    }

    fn finish_purchase(self) {
        if let Some(player) = self.world.player_by_handle_mut(self.player) {
            player.civilization.mUnchanged = false;
        }
    }

    fn purchase(self, upgrade: u32, target: Option<i32>, charge: Charge) -> Option<PreparedUpgrade> {
        let id = charge.prepare(self.world, self.player, upgrade)?;
        Some(PreparedUpgrade::snapshot(self.world, Some(self.player), target.unwrap_or(id as i32), upgrade))
    }

    fn add_media(self, handle: usize) {
        use crate::units::player_lists::PlayerList;
        let Some(player) = self.world.player_by_handle_mut(self.player) else { return };
        // Media entries do not retain unit or patrol references.
        let lists = player.lists.as_deref_mut().expect("live player lists");
        lists.add(&mut Vec::new(), PlayerList::Media, handle as u64);
    }

    /// Advance until a callback. Each step observes the previous write,
    /// even when two rules update the same field.
    fn advance(&mut self, unit: i64, value: f32, changes: &mut std::slice::Iter<'_, CivApply>) -> Option<Resume> {
        let (world, player) = (&mut *self.world, self.player);
        for apply in changes {
            let stats = EeTechCivStats::for_player(world, player.into(), unit)?;
            match civ_apply::stat_step(apply, stats, value) {
                StatStep::Skip => {}
                StatStep::Write(stat) => {
                    stat.write(world, player.into(), unit);
                    if matches!(stat, UpgradeChange::AreaEffectScale(_)) {
                        use crate::units::player::PlayerQuery;
                        crate::units::uu_body::GeneratedEffects.read(world, player);
                        return Some(Resume::Area(world.player_by_handle(player)?.objects.mSelectedGroup));
                    }
                }
                StatStep::HitPoints => {
                    let upgrade = world
                        .player_by_handle(player)?
                        .objects
                        .upgrades
                        .get(unit as i32 as usize)
                        .copied()
                        .unwrap_or(0);
                    if let Some(post) = HealthUpgrade::begin(world, upgrade, i64::from(unit as i32), value, player) {
                        return Some(Resume::Health(post));
                    }
                }
                StatStep::Population(change) => {
                    #[cfg(not(test))]
                    use crate::cp::player_game::production_limit;
                    #[cfg(test)]
                    fn production_limit(world: &mut crate::World, player: u64) -> i32 {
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
                    let bonus = &mut world.player_by_handle_mut(player)?.fields.mShareBonus;
                    *bonus = change.bonus(*bonus, limit);
                    production_limit(world, player);
                }
                StatStep::HighGround => {
                    let field = &mut world.player_by_handle_mut(player)?.saved.mHighGroundBonus;
                    *field = civ_apply::high_ground(*field, apply.mode, value);
                }
                StatStep::Conversion => {
                    let field = &mut world.player_by_handle_mut(player)?.fields.mConversionFactor;
                    *field = civ_apply::conversion(*field, apply.mode, value);
                }
            }
        }
        None
    }

    /// A disallowed technology can recursively obsolete other nodes. Bind the
    /// tree while changing its flag, then leave the arena before the walk.
    fn change(self, change: PlayerChange) -> Option<(BoundTree, TechNodeId)> {
        let Self { world, player: handle } = self;
        match change {
            PlayerChange::Technology { technology, allow } => {
                let tree = active_tree(world, handle)?;
                let node = world.tech().tree_get(tree, technology)?;
                world.tech_mut().fields_mut(node).mIsAllowed = allow;
                if !allow {
                    return Some((BoundTree::of_node(world, node)?, node));
                }
            }
            PlayerChange::MiningLimit(n) => world.player_by_handle_mut(handle)?.fields.mMiningLimit = n,
        }
        None
    }
}

/// Resolve the player slot just once, then follow the live successor of
/// the last match. A sight callback can change that link.
struct SightWalk {
    player: usize,
    kind: u32,
    previous: Option<u64>,
}

impl SightWalk {
    fn next(&mut self, world: &crate::World) -> Option<u64> {
        let mut handle = match self.previous {
            None => {
                crate::units::player::with_player_in(world, resolve_player(world, Roster::Slot(self.player)), |p| {
                    p.objects.mFirstUnit.raw() as u64
                })?
            }
            Some(previous) => world.units().handle_of_opt(world.units().get_by_handle(previous)?.rts.mNext),
        };
        while let Some(row) = world.units().get_by_handle(handle) {
            let kind = row.unit.mUnitClass.and_then(|id| world.class(id)).map_or(0, |c| c.fields.mUnitType);
            if kind == self.kind {
                self.previous = Some(handle);
                return Some(handle);
            }
            handle = world.units().handle_of_opt(row.rts.mNext);
        }
        None
    }
}

impl Session<'_> {
    fn player(&self, index: i32) -> u64 {
        self.read(index, |_, p| p.as_handle())
    }

    fn finish_record(&self, index: i32, before: UpgradeRecord, result: bool) -> Vec<u8> {
        super::store::with_in(self.owner, |_, world| {
            before.finish(world, resolve_player(world, Roster::Slot(index as usize)), result)
        })
    }

    fn read<R: Default>(&self, index: i32, f: impl FnOnce(&crate::World, &Player) -> R) -> R {
        super::store::with_in(self.owner, |_, world| {
            crate::units::player::with_player_in(world, resolve_player(world, Roster::Slot(index as usize)), |p| {
                f(world, p)
            })
            .unwrap_or_default()
        })
    }

    fn edit(&self, index: i32, change: PlayerChange) -> Option<(BoundTree, TechNodeId)> {
        super::store::edit_in(self.owner, |edit| edit.civilization(Roster::Slot(index as usize)).change(change))
    }

    #[cfg(not(test))]
    fn add_media(&self, player: i32, handle: usize) {
        super::store::edit_in(self.owner, |edit| edit.civilization(Roster::Slot(player as usize)).add_media(handle));
    }
}

#[cfg(not(test))]
use {super::civ_apply::CivHost, crate::units::group_host::GameGroups};

#[cfg(not(test))]
impl CivHost for Session<'_> {
    fn checked_value(&mut self, player: i32, unit: i64, value: LevelValue) -> Option<f32> {
        self.read(player, |w, p| {
            EeTechCivStats::for_player(w, p.as_handle().into(), unit)?;
            Some(value.resolve(|| crate::units::player_civ::variant_factor(w, unit as u32)))
        })
    }
    fn apply_stats(&mut self, player: i32, batch: civ_apply::StatBatch<'_>) {
        let mut walk = StatWalk { batch, active: None };
        while walk.pending() {
            let next = super::store::edit_in(self.owner, |edit| {
                walk.advance(edit.civilization(Roster::Slot(player as usize)))
            });
            match next {
                Some(Resume::Health(post)) => post.apply(self.owner),
                Some(Resume::Area(group)) => {
                    crate::units::group_obj::show_selection_areas(&mut GameGroups::for_owner(self.owner), group.cast())
                }
                None => {}
            }
        }
    }
    fn sight(&mut self, player: i32, unit: i64, enabled: bool) {
        let mut walk = SightWalk { player: player as usize, kind: unit as u32, previous: None };
        while let Some((sight, at)) = super::store::with_in(self.owner, |_, world| {
            while let Some(current) = walk.next(world) {
                if let Some(prepared) = crate::units::sight_host::PreparedSight::complex(world, current, None) {
                    return Some(prepared);
                }
            }
            None
        }) {
            sight.run(self.owner, at, enabled);
        }
    }
    fn change_player(&mut self, player: i32, change: PlayerChange) {
        if let Some((tree, node)) = self.edit(player, change) {
            tree.walk_in(self.owner).set_obsolete(node, true);
        }
    }
    fn research(&mut self, player: i32, tech: i64) {
        let tree = self.read(player, |w, p| BoundTree::resolve(w, active_tree(w, p.as_handle())?));
        if let Some(tree) = tree {
            tree.walk_in(self.owner).research(tech as i32, None);
        }
    }
    fn research_if(&mut self, player: i32, prerequisite: i32, tech: i32) {
        if let Some((tree, node)) = self.read(player, |w, p| research_target(w, p, prerequisite, tech)) {
            tree.walk_in(self.owner).research_node_now(node);
        }
    }
    fn load_sound(&mut self, player: i32, id: i64) {
        let sounds = &self.assets.sounds;
        let sound = sounds.handle(id as u32);
        if sound != 0 {
            sounds.load_media(self.owner, sound, true);
            self.add_media(player, sound);
        }
    }
    fn load_effect(&mut self, player: i32, id: i64) {
        let shared = &self.assets;
        let effect = shared.graphic_effects.get(id as u32);
        if effect != 0 {
            shared.graphic_effects.load(self.owner, &shared.graphics, effect, true, false);
            self.add_media(player, effect);
        }
    }
    fn pulse_sight(&mut self, player: i32, unit: i64, radius: f32) {
        crate::units::player_body::PulseTargets::Placed { player: player as usize, kind: unit as i32, radius }
            .run(&GameGroups::for_owner(self.owner));
    }
    fn camouflage(&mut self, player: i32) {
        crate::units::player_body::camouflage(&mut GameGroups::for_owner(self.owner), self.player(player), true);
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

    fn install(owner: &dyn GameWorld, header: &mut FakeWorld) -> u64 {
        let handle = owner.update(|world| {
            let id = PlayerId::new(2).unwrap();
            let mut player = Box::new(Player::new());
            player.rts.mPlayerID = 2;
            player.fields.mShareBonus = 3;
            player.saved.mHighGroundBonus = 3.5;
            player.civilization.mMaxPoints = 90;
            player.civilization.mAvailablePoints = 5;
            world.set_player(id, player);
            header.rts.mPlayers[2] = std::ptr::from_ref(world.player(id).unwrap()).cast_mut().cast();
            world.player_handle(id)
        });
        let records = WorldView::fixture(header).fixture_records();
        owner.update(|world| crate::world::game_hooks::GameSession::publish(world, records));
        handle
    }

    #[test]
    fn free_and_refused_upgrades_leave_the_same_player_budget_unchanged() {
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        let mut header = FakeWorld::default();
        let player = install(owner, &mut header);
        owner.update(|world| {
            let tables = world.tech_mut().civ_mut();
            tables.categories.push(EeTechCivCategory { mCost: 25, ..Default::default() });
            tables.levels.push(vec![EeTechCivLevel { mValue: 1.0, mBonus: 0.25 }]);
        });
        assert!(Upgrade::purchase(owner, player, 1, None, Some(true)).is_none());
        let free = Upgrade::purchase(owner, player, 1, Some(7), None).unwrap();
        assert_eq!((free.ready.target, free.ready.buyer), (7, Some(player)));
        owner.inspect(|world| {
            let civ = &world.player_by_handle(player).unwrap().civilization;
            assert_eq!((civ.mMaxPoints, civ.mAvailablePoints), (90, 5));
            assert!(civ.mPurchasedUpgrades.as_slice().is_empty());
        });
        assert!(Upgrade::purchase(owner, player, 1, None, Some(false)).is_some());
        owner.inspect(|world| {
            let civ = &world.player_by_handle(player).unwrap().civilization;
            assert_eq!(civ.mAvailablePoints, 5u32.wrapping_sub(25));
            assert_eq!(civ.mPurchasedUpgrades.as_slice(), &[1]);
        });
    }

    #[test]
    fn staged_purchase_and_loaded_media_need_only_the_borrowed_world() {
        use crate::units::player_lists::PlayerList;
        let mut world = crate::World::new();
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = 4;
        player.lists = Some(Box::default());
        let buyer = world.register_unplaced_player(player);
        let ready = CivilizationEdit::new(&mut world, buyer.into())
            .purchase(1, None, Charge::Purchase { allow_custom: true })
            .unwrap();
        assert_eq!((ready.target, ready.buyer), (4, Some(buyer)));
        CivilizationEdit::new(&mut world, Roster::Slot(4)).add_media(3);
        for media in [0, 5, 5] {
            CivilizationEdit::new(&mut world, buyer.into()).add_media(media);
        }
        let player = world.player_by_handle(buyer).unwrap();
        assert_eq!(player.civilization.mPurchasedUpgrades.as_slice(), &[1]);
        assert_eq!(player.lists.as_deref().unwrap()[PlayerList::Media], [5, 5]);
    }

    #[test]
    fn replay_holds_the_before_record_only_while_capturing() {
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        assert!(Upgrade::replay(owner, 0x10002, 20).ready.before.is_none());
        owner.inspect(|w| w.shared.recording.attach(Vec::<u8>::new(), &[]).unwrap());
        let pending = Upgrade::replay(owner, 0x10002, 20);
        assert!(pending.capture().is_some());
        let bytes =
            Session { owner: pending.owner }.finish_record(pending.ready.target, pending.ready.before.unwrap(), true);
        assert_eq!(&bytes[..8], &[2, 0, 1, 0, 20, 0, 0, 0]);
    }

    #[test]
    fn accepted_grant_stops_on_refusal_then_locks_remote_and_rejects_duplicates() {
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        let mut header = FakeWorld::default();
        header.lobby.mAllowCustomCivs = true;
        let player = install(owner, &mut header);
        let slot = PlayerId::new(2).unwrap();
        owner.update(|world| {
            let tables = world.tech_mut().civ_mut();
            tables.categories.push(EeTechCivCategory { mCost: 25, ..Default::default() });
            tables.levels.push(vec![EeTechCivLevel { mValue: 1.0, mBonus: 0.25 }]);
            let civ = &mut world.player_by_handle_mut(player).unwrap().civilization;
            civ.mAvailablePoints = 30;
            civ.mPurchasedUpgrades.push(1 << 16);
        });
        // Both fallback inputs disagree with the published session.
        let rules = GrantRules { can_buy: true, allow_custom: false, local: Some(slot) };
        let grant = Civilization { name: b"Rome".to_vec(), upgrades: vec![1, 1, 0] };
        let mut app = grant.accept(owner, slot, rules).unwrap();
        let first = app.pending.take().unwrap();
        assert_eq!((first.ready.target, first.ready.buyer), (2, Some(player)));
        assert!(!owner.inspect(|w| w.player(slot).unwrap().saved.mCivUpgradesPurchased));
        app.advance(ChoiceStep::AfterEffects(first.ready.buyer)).unwrap();
        assert!(app.pending.is_none());
        let duplicate = Civilization { name: b"Other".to_vec(), upgrades: vec![] };
        assert!(duplicate.accept(owner, slot, rules).is_none());
        owner.inspect(|world| {
            let p = world.player(slot).unwrap();
            assert!(p.saved.mCivUpgradesPurchased && p.saved.mCivilizationLocked && p.saved.mCivilizationChosen);
            let civ = &p.civilization;
            assert_eq!(civ.mName.bytes_vec(), b"Rome");
            assert!(!civ.mUnchanged);
            assert_eq!(civ.mPurchasedUpgrades.as_slice(), &[1 << 16, 1]);
            assert_eq!((civ.mMaxPoints, civ.mAvailablePoints), (90, 5));
        });
    }

    #[test]
    fn grant_rechecks_lobby_after_effects_but_never_retries_a_refused_first_item() {
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        let mut header = FakeWorld::default();
        header.lobby.mAllowCustomCivs = true;
        let player = install(owner, &mut header);
        let slot = PlayerId::new(2).unwrap();
        owner.update(|world| {
            let tables = world.tech_mut().civ_mut();
            tables.categories.push(EeTechCivCategory { mCost: 4, ..Default::default() });
            tables.levels.push(vec![EeTechCivLevel { mValue: 1.0, mBonus: 0.25 }]);
        });
        let rules = GrantRules { can_buy: false, allow_custom: true, local: None };
        let grant = Civilization { name: b"Rome".to_vec(), upgrades: vec![1, 1] };
        let mut refused = grant.accept(owner, slot, rules).unwrap();
        assert!(refused.pending.is_none());
        assert!(!owner.inspect(|w| w.player(slot).unwrap().saved.mCivUpgradesPurchased));
        owner.update(|world| world.player_by_handle_mut(player).unwrap().civilization.mAvailablePoints = 25);
        refused.advance(ChoiceStep::AfterEffects(None)).unwrap();
        assert!(refused.pending.is_none());
        owner.inspect(|w| {
            let p = w.player(slot).unwrap();
            assert!(p.saved.mCivUpgradesPurchased);
            assert!(p.civilization.mPurchasedUpgrades.as_slice().is_empty());
        });

        let mut accepted = grant.accept(owner, slot, rules).unwrap();
        let first = accepted.pending.take().unwrap();
        // The first effect can touch player state and even change the lobby.
        owner.update(|world| {
            let civ = &mut world.player_by_handle_mut(player).unwrap().civilization;
            assert_eq!(civ.mAvailablePoints, 0);
            civ.mUnchanged = true;
            header.lobby.mAllowCustomCivs = false;
        });
        accepted.advance(ChoiceStep::AfterEffects(first.ready.buyer)).unwrap();
        let second = accepted.pending.take().unwrap();
        owner.inspect(|world| {
            let civ = &world.player_by_handle(player).unwrap().civilization;
            assert!(!civ.mUnchanged);
            assert_eq!(civ.mPurchasedUpgrades.as_slice(), &[1, 1]);
            assert_eq!(civ.mAvailablePoints, 0u32.wrapping_sub(29));
        });
        accepted.advance(ChoiceStep::AfterEffects(second.ready.buyer)).unwrap();
        assert!(accepted.pending.is_none());
    }

    #[test]
    fn standalone_local_scenario_grants_can_repeat_and_resolve_effects_without_a_header() {
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        let slot = PlayerId::new(2).unwrap();
        owner.update(|world| {
            let mut p = Box::new(Player::new());
            p.rts.mPlayerID = 2;
            p.saved.mCivUpgradesPurchased = true;
            world.set_player(slot, p);
        });
        let rules = GrantRules { can_buy: false, allow_custom: true, local: Some(slot) };
        let grant = Civilization { name: b"Local".to_vec(), upgrades: vec![] };
        let mut app = grant.accept(owner, slot, rules).unwrap();
        let session = Session { owner };
        assert!(session.edit(2, PlayerChange::MiningLimit(19)).is_none());
        app.advance(ChoiceStep::AfterEffects(None)).unwrap();
        assert_eq!(session.read(2, |_, p| p.fields.mMiningLimit), 19);
        owner.inspect(|world| {
            let p = world.player(slot).unwrap();
            assert_eq!(p.civilization.mName.bytes_vec(), b"Local");
            assert!(p.saved.mCivUpgradesPurchased);
            assert!(!p.saved.mCivilizationLocked && !p.saved.mCivilizationChosen);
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
            tables.categories.push(EeTechCivCategory { mCost: 4, ..Default::default() });
            tables.levels.push(vec![EeTechCivLevel { mValue: 1.0, mBonus: 0.25 }]);
            w.player_by_handle_mut(player).unwrap().civilization.mPurchasedUpgrades.push(77);
        });
        let file = Civilization { name: b"Rome".to_vec(), upgrades: vec![1, 1] };
        let mut app = file.begin(owner, player, Some(true));
        let first = app.pending.take().unwrap();
        assert_eq!((first.ready.target, first.ready.buyer), (2, Some(player)));
        owner.inspect(|w| {
            let civ = &w.player_by_handle(player).unwrap().civilization;
            assert_eq!(civ.mName.bytes_vec(), b"Rome");
            assert!(!civ.mUnchanged);
            assert_eq!(civ.mPurchasedUpgrades.as_slice(), &[1]);
            assert_eq!((civ.mAvailablePoints, civ.mMaxPoints), (0, 25));
        });
        app.advance(ChoiceStep::AfterEffects(first.ready.buyer)).unwrap();
        let second = app.pending.take().unwrap();
        owner.inspect(|w| {
            let civ = &w.player_by_handle(player).unwrap().civilization;
            assert_eq!(civ.mPurchasedUpgrades.as_slice(), &[1, 1]);
            assert_eq!((civ.mAvailablePoints, civ.mMaxPoints), (25, 54));
        });
        app.advance(ChoiceStep::AfterEffects(second.ready.buyer)).unwrap();
        owner.inspect(|w| {
            let civ = &w.player_by_handle(player).unwrap().civilization;
            assert_eq!((civ.mAvailablePoints, civ.mMaxPoints), (0, 54));
        });
    }

    #[test]
    fn adaptation_funds_the_live_price_before_committing_the_purchase() {
        let mut header = FakeWorld::default();
        header.lobby.mAllowCustomCivs = true;
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        let player = install(owner, &mut header);
        owner.update(|w| {
            let tables = w.tech_mut().civ_mut();
            tables.categories.push(EeTechCivCategory { mCost: 4, ..Default::default() });
            tables.levels.push(vec![EeTechCivLevel { mValue: 1.0, mBonus: 0.25 }]);
            w.player_by_handle_mut(player).unwrap().civilization.mPurchasedUpgrades.push(1);
        });
        assert!(Upgrade::purchase(owner, player, 1, None, Some(true)).is_none());
        let pending = adaptation(owner, player, 1).unwrap();
        assert_eq!((pending.ready.target, pending.ready.buyer, pending.ready.plan.index), (2, Some(player), 1));
        pending.owner.inspect(|world| {
            let civ = &world.player_by_handle(player).unwrap().civilization;
            assert_eq!(civ.mMaxPoints, 119);
            assert_eq!(civ.mAvailablePoints, 90);
            assert_eq!(civ.mPurchasedUpgrades.as_slice(), &[1, 1]);
        });
        assert!(adaptation(&TestOwner::default(), player, 1).is_none());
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
        assert!(host.read(2, |w, p| research_target(w, p, 7, 7)).is_none());
        let node = host.owner.update(|w| {
            let tech = w.tech_mut();
            tech.begin_database();
            let tree = tech.new_tree();
            let epoch = tech.prepare_epoch(tree, 0);
            let node = tech.prepare_node(epoch);
            tech.node_data_mut(node).unwrap().fields.mID = 7;
            tech.index_database_node(epoch, 0, node);
            tech.finish_database(tree, 1);
            w.player_mut(PlayerId::new(2).unwrap()).unwrap().objects.mTechnologies = Some(tree);
            node
        });
        assert!(host.read(2, |w, p| research_target(w, p, 7, 7)).is_none());
        host.owner.update(|w| w.tech_mut().fields_mut(node).mIsResearched = true);
        assert_eq!(host.read(2, |w, p| research_target(w, p, 7, 7)).map(|(_, n)| n), Some(node));
        assert!(Session { owner: &other }.read(2, |w, p| research_target(w, p, 7, 7)).is_none());
        let allow = |allow| PlayerChange::Technology { technology: 7, allow };
        assert!(host.edit(2, allow(true)).is_none());
        assert!(host.owner.inspect(|w| w.tech().fields(node).mIsAllowed));
        assert_eq!(host.edit(2, allow(false)).map(|(_, id)| id), Some(node));
        assert!(!host.owner.inspect(|w| w.tech().fields(node).mIsAllowed));
        assert_eq!(host.read(5, |_, p| p.fields.mShareBonus), 0);
        assert!(host.edit(2, PlayerChange::MiningLimit(12)).is_none());
        assert_eq!(host.read(2, |_, p| p.saved.mHighGroundBonus), 3.5);
        assert!(Session { owner: &other }.edit(2, PlayerChange::MiningLimit(55)).is_none());
        assert_eq!(host.read(2, |_, p| p.fields.mMiningLimit), 12);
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
        player.objects.upgrades = vec![0, old];
        let handle = world.register_unplaced_player(player);
        let changes = [CivApply { stat: K_CIV_STAT_ATTACK, mode: K_CIV_MODE_ADD, ..Default::default() }];
        let batch = civ_apply::StatBatch { units: &[1, 1, 1], value: LevelValue::Fixed(2.), changes: &changes };
        let mut walk = StatWalk { batch, active: None };
        world.improvement_rejected(Vec::new());
        assert!(walk.advance(CivilizationEdit::new(&mut world, handle.into())).is_none());
        assert!(walk.pending());
        assert_eq!(world.upgrade(old).unwrap().fields.mAttack, 2.);
        assert!(world.take_outputs().is_some());
        world.player_by_handle_mut(handle).unwrap().objects.upgrades[1] = new;
        assert!(walk.advance(CivilizationEdit::new(&mut world, handle.into())).is_none());
        assert!(!walk.pending());
        assert_eq!(world.upgrade(new).unwrap().fields.mAttack, 4.);
        assert_eq!(world.upgrade(old).unwrap().fields.mAttack, 2.);
    }

    #[test]
    fn stat_changes_resume_after_area_and_apply_population_in_the_same_borrow() {
        use ee_data::generated::rules_gen::*;
        let mut w = crate::World::new();
        let id = ClassId::new(1);
        w.unit_classes_mut().insert(id, UnitClass::new());
        let mut old = crate::world::UnitClassUpgrade::new(Some(id));
        old.fields.mAttack = 5.;
        let old = w.register_upgrade(old);
        let mut p = Box::new(Player::new());
        p.objects.upgrades = vec![0, old];
        p.objects.mSelectedGroup = SelectedGroupHandle::from_raw(73);
        let handle = w.register_unplaced_player(p);
        let changes = [
            K_CIV_STAT_ATTACK,
            K_CIV_STAT_ATTACK,
            K_CIV_STAT_AREA_EFFECT_SCALE,
            K_CIV_STAT_ATTACK,
            K_CIV_STAT_POPULATION,
        ]
        .map(|stat| CivApply { stat, mode: K_CIV_MODE_ADD, ..Default::default() });
        let batch = civ_apply::StatBatch { units: &[0, 1, 2], value: LevelValue::Fixed(2.), changes: &changes };
        let mut walk = StatWalk { batch, active: None };
        assert!(
            matches!(walk.advance(CivilizationEdit::new(&mut w, handle.into())), Some(Resume::Area(group)) if group.raw() == 73)
        );
        assert!(walk.pending());
        assert_eq!(w.upgrade(old).unwrap().fields.mAttack, 9.);
        let mut new = crate::world::UnitClassUpgrade::new(Some(id));
        new.fields.mAttack = 20.;
        let new = w.register_upgrade(new);
        w.player_by_handle_mut(handle).unwrap().objects.upgrades[1] = new;
        assert!(walk.advance(CivilizationEdit::new(&mut w, handle.into())).is_none());
        assert!(!walk.pending());
        assert_eq!(w.player_by_handle(handle).unwrap().fields.mShareBonus, 2);
        assert_eq!(w.upgrade(old).unwrap().fields.mAttack, 9.);
        assert_eq!(w.upgrade(new).unwrap().fields.mAttack, 22.);
        w.population_rules = Some(crate::units::player_econ::PopulationRules {
            player_limit: 73,
            deathmatch: false,
            lobby_difficulty: 2,
            wonders_to_win: 1,
        });
        let share = CivApply { stat: K_CIV_STAT_POPULATION, mode: K_CIV_MODE_SHARE, ..Default::default() };
        assert!(CivilizationEdit::new(&mut w, handle.into()).advance(1, 0.1, &mut [share].iter()).is_none());
        assert_eq!(w.player_by_handle(handle).unwrap().fields.mShareBonus, 10);
        w.player_by_handle_mut(handle).unwrap().objects.upgrades.clear();
        let changes = [CivApply { stat: K_CIV_STAT_HIT_POINTS, mode: K_CIV_MODE_ADD, ..Default::default() }];
        let mut iter = changes.iter();
        match CivilizationEdit::new(&mut w, handle.into()).advance(1, 2., &mut iter) {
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
            class.fields.mUnitType = 7;
            w.unit_classes_mut().insert(class_id, class);
            let mut matching = Box::new(Unit::new(false));
            matching.unit.mUnitClass = Some(class_id);
            let (id, target) = w.units_mut().insert(matching, false);
            let mut other = Box::new(Unit::new(false));
            other.rts.mNext = Some(id);
            let (_, head) = w.units_mut().insert(other, false);
            w.player_by_handle_mut(player).unwrap().objects.mFirstUnit =
                crate::units::player_objects::UnitPtrHandle::from_raw(head as usize);
            target
        });
        let session = Session { owner };
        let mut visited = Vec::new();
        let mut appended = 0;
        let mut walk = SightWalk { player: 2, kind: 7, previous: None };
        while let Some(u) = owner.inspect(|world| walk.next(world)) {
            visited.push((session.player(2), u));
            if u == expected {
                appended = owner.update(|w| {
                    let mut added = Box::new(Unit::new(false));
                    added.unit.mUnitClass = Some(ClassId::new(1));
                    let (id, unit) = w.units_mut().insert(added, false);
                    w.units_mut().get_by_handle_mut(u).unwrap().rts.mNext = Some(id);
                    unit
                });
            }
        }
        assert_eq!(visited, [(player, expected), (player, appended)]);
    }
}
