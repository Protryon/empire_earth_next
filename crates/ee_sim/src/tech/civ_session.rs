//! Civilization upgrades in a single simulation session. Each effect re-resolves
//! the player and releases the world before calling a unit or technology service.

use super::capture_rec::{CivilizationFiles, UpgradeRecord};
use super::civ::UpgradePlan;
use super::civ_apply::{self, EeTechCivStats, PlayerChange, StatStep, UpgradeChange};
use super::civilization::cost_now;
use super::nodes::{active_tree, BoundTree};
use crate::ids::TechNodeId;
use crate::units::player_units::Roster;
use crate::units::uu_body::HealthUpgrade;
use crate::world::game_hooks::GameWorld;
use crate::world::Player;
use ee_data::generated::rules_gen::CivApply;

/// Adaptation funds the price before checking affordability. Reapplying a
/// previously purchased effect to another slot leaves the budget untouched.
enum Charge {
    Free,
    Purchase { allow_custom: bool },
    Adapt,
}

impl Charge {
    fn prepare(self, world: &mut crate::World, player: u64, upgrade: u32) -> Option<u32> {
        let allow = match self {
            Self::Free => {
                let id = world.player_by_handle(player)?.rts.mPlayerID;
                return Some(id);
            }
            Self::Purchase { allow_custom } => allow_custom,
            Self::Adapt => {
                crate::world::WorldView::from_world(world).is_some_and(|w| w.lobby_options().get().mAllowCustomCivs)
            }
        };
        let civ = &world.player_by_handle(player)?.civilization;
        let cost = cost_now(&world.tech().civ, civ.mPurchasedUpgrades.as_slice(), upgrade);
        let buyer = world.player_by_handle_mut(player)?;
        let civ = &mut buyer.civilization;
        if matches!(self, Self::Adapt) {
            civ.mMaxPoints = civ.mMaxPoints.wrapping_add(cost);
            civ.mAvailablePoints = civ.mMaxPoints;
        }
        // Check the funded balance, including overflow of the adaptation grant.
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
    session: Session<'a>,
    buyer: Option<u64>,
    target: i32,
    plan: UpgradePlan,
    before: Option<UpgradeRecord>,
}

impl<'a> Upgrade<'a> {
    pub fn replay(owner: &'a dyn GameWorld, upgrade: u32, target: i32) -> Self {
        super::store::with_in(owner, |_, world| Self::bind(owner, world, None, target, upgrade))
    }

    /// Snapshot the paid balance and the plan's class IDs together. The game
    /// records its premade files before apply commits the completed CVAP.
    fn bind(owner: &'a dyn GameWorld, world: &crate::World, buyer: Option<u64>, target: i32, upgrade: u32) -> Self {
        let plan = UpgradePlan::in_world(world, upgrade);
        let before = plan.capture.as_ref().map(|_| UpgradeRecord::begin(world, upgrade, target, plan.unit_types()));
        let session = Session {
            owner,
            #[cfg(not(test))]
            assets: world.shared.clone(),
        };
        Self { session, buyer, target, plan, before }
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
        owner.update(|world| {
            let id = charge.prepare(world, player, upgrade)?;
            Some(Self::bind(owner, world, Some(player), target.unwrap_or(id as i32), upgrade))
        })
    }

    pub fn capture(&self) -> Option<&CivilizationFiles> {
        self.plan.capture.as_ref()
    }

    #[cfg(not(test))]
    pub fn apply(self) -> bool {
        let Self { mut session, buyer, target, plan, before } = self;
        let result = plan.apply(&mut session, target);
        if let Some((files, before)) = plan.capture.as_ref().zip(before) {
            let bytes = session.slot(target, |w, handle| before.finish(w, handle, result));
            files.commit(b"CVAP", &bytes);
        }
        if let Some(player) = buyer {
            crate::units::player_objects::with_player_civ_mut(session.owner, player, |_, civ| civ.mUnchanged = false);
        }
        result
    }
}

/// Adaptation temporarily tops up the buyer before the normal purchase.
/// The conversion restores the previous available balance after effects run.
fn adaptation(owner: &dyn GameWorld, player: u64, upgrade: u32) -> Option<Upgrade<'_>> {
    Upgrade::prepare(owner, player, upgrade, None, Charge::Adapt)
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
    Area,
    Population(i32),
}

/// Advance through the callback-free part of this level. Each step observes
/// the previous write, even when two rules update the same field.
fn apply_in(
    world: &mut crate::World,
    roster: Roster,
    unit: i64,
    value: f32,
    changes: &mut std::slice::Iter<'_, CivApply>,
) -> Option<Resume> {
    let player = roster.resolve(world);
    for apply in changes {
        let stats = EeTechCivStats::for_player(world, player.into(), unit)?;
        match civ_apply::stat_step(apply, stats, value) {
            StatStep::Skip => {}
            StatStep::Write(stat) => {
                stat.write(world, player.into(), unit);
                if matches!(stat, UpgradeChange::AreaEffectScale(_)) {
                    return Some(Resume::Area);
                }
            }
            StatStep::HitPoints => {
                let upgrade =
                    world.player_by_handle(player)?.objects.upgrades.get(unit as i32 as usize).copied().unwrap_or(0);
                if let Some(post) = HealthUpgrade::begin(world, upgrade, i64::from(unit as i32), value, player) {
                    return Some(Resume::Health(post));
                }
            }
            StatStep::Population => return Some(Resume::Population(apply.mode)),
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

impl Session<'_> {
    fn player(&self, index: i32) -> u64 {
        self.read(index, |_, p| p.as_handle())
    }

    /// Rebind the published slot for each effect. Never retain the player
    /// across a callback, even when several effects name the same slot.
    fn slot<R>(&self, index: i32, f: impl FnOnce(&crate::World, u64) -> R) -> R {
        self.owner.inspect(|world| f(world, Roster::Slot(index as usize).resolve(world)))
    }

    fn read<R: Default>(&self, index: i32, f: impl FnOnce(&crate::World, &Player) -> R) -> R {
        self.slot(index, |world, handle| {
            world.player_by_handle(handle).map(|player| f(world, player)).unwrap_or_default()
        })
    }

    /// A disallowed technology can recursively obsolete other nodes. Bind the
    /// tree while changing its flag, then leave the arena before the walk.
    fn edit(&self, index: i32, change: PlayerChange) -> Option<(BoundTree, TechNodeId)> {
        self.owner.update(|world| {
            let handle = Roster::Slot(index as usize).resolve(world);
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
                PlayerChange::AddShare(add) => {
                    let fields = &mut world.player_by_handle_mut(handle)?.fields;
                    fields.mShareBonus = fields.mShareBonus.wrapping_add(add);
                }
                PlayerChange::ScaleShare { mode, value } => {
                    let fields = &mut world.player_by_handle_mut(handle)?.fields;
                    fields.mShareBonus = civ_apply::mode_long(fields.mShareBonus, mode, value);
                }
            }
            None
        })
    }

    fn walk_type(&self, player: i32, unit: i64, mut visit: impl FnMut(u64)) {
        use crate::units::player_units::UnitQuery;

        let matching = |w: &crate::World, mut handle: u64| {
            while let Some(row) = w.units().get_by_handle(handle) {
                let kind = row.unit.mUnitClass.and_then(|id| w.class(id)).map_or(0, |c| c.fields.mUnitType);
                if kind == unit as u32 {
                    return Some(handle);
                }
                handle = w.units().handle_of_opt(row.rts.mNext);
            }
            None
        };
        // Resolve the slot and scan the head together. Sight callbacks can
        // relink the list, so follow the live successor only after each visit.
        let (player, mut next) =
            self.read(player, |w, p| (p.as_handle(), matching(w, p.objects.mFirstUnit.raw() as u64)));
        while let Some(previous) = next {
            visit(previous);
            next = UnitQuery::Next { player, previous }.read_for(self.owner, matching).flatten();
        }
    }

    #[cfg(not(test))]
    fn add_media(&self, player: i32, handle: usize) {
        use crate::units::player_lists::{player_op_in, ListOp, PlayerList};

        let player = self.player(player);
        if player != 0 {
            player_op_in(self.owner, player, PlayerList::Media, ListOp::Add(handle as u64));
        }
    }
}

#[cfg(not(test))]
use {super::civ_apply::CivHost, crate::units::group_host::GameGroups};

#[cfg(not(test))]
impl CivHost for Session<'_> {
    fn class_stats(&mut self, player: i32, unit: i64) -> Option<EeTechCivStats> {
        self.read(player, |w, p| EeTechCivStats::for_player(w, p.as_handle().into(), unit))
    }
    fn apply_stats(&mut self, player: i32, unit: i64, value: f32, changes: &[CivApply]) {
        let mut changes = changes.iter();
        while !changes.as_slice().is_empty() {
            let next = self.owner.update(|w| apply_in(w, Roster::Slot(player as usize), unit, value, &mut changes));
            match next {
                Some(Resume::Health(post)) => post.apply(self.owner),
                Some(Resume::Area) => self.area_effects(player),
                Some(Resume::Population(mode)) => civ_apply::population(self, player, mode, value),
                None => break,
            }
        }
    }
    fn hit_point_factor(&mut self, player: i32, unit: i64) -> Option<f32> {
        self.read(player, |w, p| EeTechCivStats::hit_point_factor(w, p.as_handle().into(), unit))
    }
    fn sight(&mut self, player: i32, unit: i64, enabled: bool) {
        self.walk_type(player, unit, |current| {
            crate::units::unit_calls::game::sight_here_in(self.owner, current, enabled)
        });
    }
    fn change_player(&mut self, player: i32, change: PlayerChange) {
        if let Some((tree, node)) = self.edit(player, change) {
            tree.walk_in(self.owner).set_obsolete(node, true);
        }
    }
    fn population_limit(&mut self, player: i32) -> i32 {
        crate::units::player::refs_of(self.owner, self.player(player)).map_or(0, |p| p.population_limit(self.owner))
    }
    fn area_effects(&mut self, player: i32) {
        use crate::units::player::PlayerQuery;
        if let Some(group) = self.read(player, |world, p| {
            crate::units::uu_body::GeneratedEffects.read(world, p.as_handle());
            Some(p.objects.mSelectedGroup)
        }) {
            crate::units::group_obj::show_selection_areas(&mut GameGroups::for_owner(self.owner), group.cast());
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
        crate::units::player_body::pulse_sight(
            &mut GameGroups::for_owner(self.owner),
            self.player(player),
            false,
            radius,
            unit as i32,
        );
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
    use crate::units::player_objects::with_player_civ;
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
        assert_eq!((free.target, free.buyer), (7, Some(player)));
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
    fn replay_holds_the_before_record_only_while_capturing() {
        let cell = TestOwner::default();
        let owner: &dyn GameWorld = &cell;
        assert!(Upgrade::replay(owner, 0x10002, 20).before.is_none());
        owner.inspect(|w| w.shared.recording.attach(Vec::<u8>::new(), &[]).unwrap());
        let pending = Upgrade::replay(owner, 0x10002, 20);
        assert!(pending.capture().is_some());
        let bytes = pending.session.slot(pending.target, |w, handle| pending.before.unwrap().finish(w, handle, true));
        assert_eq!(&bytes[..8], &[2, 0, 1, 0, 20, 0, 0, 0]);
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
        assert_eq!((pending.target, pending.buyer, pending.plan.index), (2, Some(player), 1));
        with_player_civ(pending.session.owner, player, |_, civ| {
            assert_eq!(civ.mMaxPoints, 119);
            assert_eq!(civ.mAvailablePoints, 90);
            assert_eq!(civ.mPurchasedUpgrades.as_slice(), &[1, 1]);
        })
        .unwrap();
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
        assert!(host.edit(2, PlayerChange::AddShare(1)).is_none());
        assert_eq!(host.read(2, |_, p| p.fields.mShareBonus), 4);
        assert!(Session { owner: &other }.edit(2, PlayerChange::MiningLimit(55)).is_none());
        assert_eq!(host.read(2, |_, p| p.fields.mMiningLimit), 12);
    }

    #[test]
    fn stat_changes_resume_from_the_current_upgrade_after_area_and_population_callbacks() {
        use ee_data::generated::rules_gen::*;
        let mut w = crate::World::new();
        let id = ClassId::new(1);
        w.unit_classes_mut().insert(id, UnitClass::new());
        let mut old = crate::world::UnitClassUpgrade::new(Some(id));
        old.fields.mAttack = 5.;
        let old = w.register_upgrade(old);
        let mut p = Box::new(Player::new());
        p.objects.upgrades = vec![0, old];
        let handle = w.register_unplaced_player(p);
        let changes = [
            K_CIV_STAT_ATTACK,
            K_CIV_STAT_ATTACK,
            K_CIV_STAT_AREA_EFFECT_SCALE,
            K_CIV_STAT_ATTACK,
            K_CIV_STAT_POPULATION,
            K_CIV_STAT_HIT_POINTS,
        ]
        .map(|stat| CivApply { stat, mode: K_CIV_MODE_ADD, ..Default::default() });
        let mut iter = changes.iter();
        assert!(matches!(apply_in(&mut w, handle.into(), 1, 2., &mut iter), Some(Resume::Area)));
        assert_eq!(w.upgrade(old).unwrap().fields.mAttack, 9.);
        let mut new = crate::world::UnitClassUpgrade::new(Some(id));
        new.fields.mAttack = 20.;
        let new = w.register_upgrade(new);
        w.player_by_handle_mut(handle).unwrap().objects.upgrades[1] = new;
        assert!(matches!(apply_in(&mut w, handle.into(), 1, 2., &mut iter), Some(Resume::Population(K_CIV_MODE_ADD))));
        assert_eq!(w.upgrade(old).unwrap().fields.mAttack, 9.);
        assert_eq!(w.upgrade(new).unwrap().fields.mAttack, 22.);
        w.player_by_handle_mut(handle).unwrap().objects.upgrades.clear();
        match apply_in(&mut w, handle.into(), 1, 2., &mut iter) {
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
        session.walk_type(2, 7, |u| {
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
        });
        assert_eq!(visited, [(player, expected), (player, appended)]);
    }
}
