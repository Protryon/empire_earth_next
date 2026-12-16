//! Civilization upgrades in a single simulation session. Each effect re-resolves
//! the player and releases the world before calling a unit or technology service.

use super::capture_rec::CivilizationFiles;
use super::civ::UpgradePlan;
use super::civilization::cost_now;
use super::nodes::{active_tree, BoundTree};
use crate::ids::TechNodeId;
use crate::units::player_units::Roster;
use crate::world::game_hooks::GameWorld;
use crate::world::Player;

/// Adaptation funds the price before checking affordability. Reapplying a
/// previously purchased effect to another slot leaves the budget untouched.
enum Charge {
    Free,
    Purchase { allow_custom: bool },
    Adapt,
}

impl Charge {
    fn prepare(self, world: &mut crate::World, player: u64, upgrade: u32) -> Option<(u32, UpgradePlan)> {
        let allow = match self {
            Self::Free => {
                let id = world.player_by_handle(player)?.rts.mPlayerID;
                return Some((id, UpgradePlan::in_world(world, upgrade)));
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
        let id = buyer.rts.mPlayerID;
        Some((id, UpgradePlan::in_world(world, upgrade)))
    }
}

/// A committed purchase or a replay of a previously purchased upgrade.
/// The game can record its premade files before the first effect runs.
#[must_use]
pub struct Upgrade<'a> {
    owner: &'a dyn GameWorld,
    buyer: Option<u64>,
    target: i32,
    upgrade: u32,
    plan: UpgradePlan,
}

impl<'a> Upgrade<'a> {
    pub fn replay(owner: &'a dyn GameWorld, upgrade: u32, target: i32) -> Self {
        Self { owner, buyer: None, target, upgrade, plan: UpgradePlan::prepare_in(owner, upgrade) }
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
        let (id, plan) = owner.update(|world| charge.prepare(world, player, upgrade))?;
        Some(Self { owner, buyer: Some(player), target: target.unwrap_or(id as i32), upgrade, plan })
    }

    pub fn capture(&self) -> Option<&CivilizationFiles> {
        self.plan.capture.as_ref()
    }

    #[cfg(not(test))]
    pub fn apply(self) -> bool {
        use super::capture_rec::UpgradeRecord;
        let Self { owner, buyer, target, upgrade, plan } = self;
        let (assets, before) = owner.inspect(|w| {
            let before = plan.capture.as_ref().map(|_| UpgradeRecord::begin(w, upgrade, target, plan.unit_types()));
            (w.shared.clone(), before)
        });
        let result = plan.apply(&mut Session { owner, assets }, target);
        let capture = plan.capture.as_ref().zip(before);
        if let Some((files, before)) = capture {
            let bytes = owner.inspect(|w| before.finish(w, result));
            files.commit(b"CVAP", &bytes);
        }
        if let Some(player) = buyer {
            crate::units::player_objects::with_player_civ_mut(owner, player, |_, civ| civ.mUnchanged = false);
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

impl Session<'_> {
    fn player(&self, index: i32) -> u64 {
        self.read(index, |_, p| p.as_handle())
    }

    /// Rebind the published slot for each effect. Never retain the player
    /// across a callback, even when several effects name the same slot.
    fn read<R: Default>(&self, index: i32, f: impl FnOnce(&crate::World, &Player) -> R) -> R {
        self.owner.inspect(|world| {
            let handle = Roster::Slot(index as usize).resolve(world);
            world.player_by_handle(handle).map(|player| f(world, player)).unwrap_or_default()
        })
    }

    fn edit(&self, index: i32, change: impl FnOnce(&mut Player)) {
        self.owner.update(|world| {
            let handle = Roster::Slot(index as usize).resolve(world);
            if let Some(player) = world.player_by_handle_mut(handle) {
                change(player);
            }
        });
    }

    fn walk_type(&self, player: i32, unit: i64, mut visit: impl FnMut(u64)) {
        let player = self.player(player);
        let mut current = 0;
        // A sight callback can relink the list. Scan only to the next
        // matching unit, then resume from its live successor.
        while let Some(next) = self.owner.inspect(|w| {
            let mut previous = current;
            loop {
                let handle = crate::units::player_units::next_unit_in(w, player, previous)?;
                if handle == 0 {
                    return None;
                }
                let kind = w
                    .units()
                    .get_by_handle(handle)
                    .and_then(|u| w.class(u.unit.mUnitClass?))
                    .map_or(0, |c| c.fields.mUnitType);
                if kind == unit as u32 {
                    return Some(handle);
                }
                previous = handle;
            }
        }) {
            visit(next);
            current = next;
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
use {
    super::civ_apply::{CivHost, EeTechCivStats, UpgradeChange},
    crate::units::group_host::GameGroups,
};

#[cfg(not(test))]
impl CivHost for Session<'_> {
    fn class_stats(&mut self, player: i32, unit: i64) -> Option<EeTechCivStats> {
        self.read(player, |w, p| EeTechCivStats::for_player(w, p.as_handle().into(), unit))
    }
    fn write_stat(&mut self, player: i32, unit: i64, stat: UpgradeChange) {
        self.owner.update(|w| stat.write(w, Roster::Slot(player as usize), unit));
    }
    fn hit_point_factor(&mut self, player: i32, unit: i64) -> Option<f32> {
        self.read(player, |w, p| EeTechCivStats::hit_point_factor(w, p.as_handle().into(), unit))
    }
    fn hit_points(&mut self, player: i32, unit: i64, value: f32) {
        if let Some((player, upgrade)) = self.read(player, |_, p| {
            Some((p.as_handle(), p.objects.upgrades.get(unit as i32 as usize).copied().unwrap_or(0)))
        }) {
            crate::units::uu_body::upgrade_hit_points(
                &mut crate::units::uu_body::game::host(self.owner),
                upgrade,
                i64::from(unit as i32),
                value,
                player,
            );
        }
    }
    fn sight(&mut self, player: i32, unit: i64, enabled: bool) {
        self.walk_type(player, unit, |current| {
            crate::units::unit_calls::game::sight_here_in(self.owner, current, enabled)
        });
    }
    fn update_conversion(&mut self, player: i32, change: impl FnOnce(f32) -> f32) {
        self.edit(player, |p| p.fields.mConversionFactor = change(p.fields.mConversionFactor));
    }
    fn update_high_ground(&mut self, player: i32, change: impl FnOnce(f32) -> f32) {
        self.edit(player, |p| p.saved.mHighGroundBonus = change(p.saved.mHighGroundBonus));
    }
    fn update_share_bonus(&mut self, player: i32, change: impl FnOnce(i32) -> i32) {
        self.edit(player, |p| p.fields.mShareBonus = change(p.fields.mShareBonus));
    }
    fn population_limit(&mut self, player: i32) -> i32 {
        crate::units::player::refs_of(self.owner, self.player(player)).map_or(0, |p| p.population_limit(self.owner))
    }
    fn area_effects(&mut self, player: i32) {
        crate::units::uu_body::recompute_area_effects(self.owner, self.player(player));
        if let Some(group) = self.read(player, |_, p| Some(p.objects.mSelectedGroup)) {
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
    fn mining_limit(&mut self, player: i32, value: i32) {
        self.edit(player, |p| p.fields.mMiningLimit = value);
    }
    fn camouflage(&mut self, player: i32) {
        crate::units::player_body::camouflage(&mut GameGroups::for_owner(self.owner), self.player(player), true);
    }
    fn allow_tech(&mut self, player: i32, tech: i64, allow: bool) {
        let transition = self.owner.update(|w| {
            let tree = active_tree(w, Roster::Slot(player as usize).resolve(w))?;
            let node = w.tech().tree_get(tree, tech as i32)?;
            w.tech_mut().fields_mut(node).mIsAllowed = allow;
            Some((BoundTree::of_node(w, node)?, node))
        });
        if let Some((tree, node)) = transition.filter(|_| !allow) {
            tree.walk_in(self.owner).set_obsolete(node, true);
        }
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
        assert_eq!((pending.target, pending.buyer, pending.upgrade), (2, Some(player), 1));
        with_player_civ(pending.owner, player, |_, civ| {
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
        assert_eq!(host.read(5, |_, p| p.fields.mShareBonus), 0);
        host.edit(2, |p| p.fields.mMiningLimit = 12);
        assert_eq!(host.read(2, |_, p| p.saved.mHighGroundBonus), 3.5);
        host.edit(2, |p| p.saved.mHighGroundBonus = 1.5);
        assert_eq!(host.read(2, |_, p| p.fields.mShareBonus), 3);
        Session { owner: &other }.edit(2, |p| p.fields.mMiningLimit = 55);
        assert_eq!(host.read(2, |_, p| p.fields.mMiningLimit), 12);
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
