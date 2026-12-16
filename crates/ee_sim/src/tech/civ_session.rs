//! Civilization upgrades in a single simulation session. Each effect re-resolves
//! the player and releases the world before calling a unit or technology service.

use super::capture_rec::CivilizationFiles;
use super::civ::UpgradePlan;
use super::civilization::UpgradeBudget;
use super::nodes::active_tree;
use crate::ids::TechNodeId;
use crate::units::player_objects::{with_player_civ, with_player_civ_mut};
use crate::units::player_units::Roster;
use crate::world::game_hooks::GameWorld;
use crate::world::Player;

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
        let id = if let Some(allow) = purchase_rules {
            let budget = UpgradeBudget::snapshot(owner, player)?;
            let (affordable, cost) = budget.quote(upgrade, allow);
            if !affordable {
                return None;
            }
            with_player_civ_mut(owner, player, |id, civ| budget.commit(civ, upgrade, cost).then_some(id))??
        } else {
            with_player_civ(owner, player, |id, _| id)?
        };
        let mut pending = Self::replay(owner, upgrade, target.unwrap_or(id as i32));
        pending.buyer = Some(player);
        Some(pending)
    }

    pub fn capture(&self) -> Option<&CivilizationFiles> {
        self.plan.capture.as_ref()
    }

    #[cfg(not(test))]
    pub fn apply(self) -> bool {
        use super::capture_rec::UpgradeRecord;
        let Self { owner, buyer, target, upgrade, plan } = self;
        let capture = plan.capture.as_ref().map(|files| {
            let before = owner.inspect(|w| UpgradeRecord::begin(w, upgrade, target, plan.unit_types()));
            (files, before)
        });
        let result = plan.apply(&mut Session(owner), target);
        if let Some((files, before)) = capture {
            let bytes = owner.inspect(|w| before.finish(w, result));
            files.commit(b"CVAP", &bytes);
        }
        if let Some(player) = buyer {
            with_player_civ_mut(owner, player, |_, civ| civ.mUnchanged = false);
        }
        result
    }
}

/// Adaptation temporarily tops up the buyer before the normal purchase.
/// The conversion restores the previous available balance after effects run.
fn adaptation(owner: &dyn GameWorld, player: u64, upgrade: u32) -> Option<Upgrade<'_>> {
    let allow = owner.inspect(|world| {
        crate::world::WorldView::from_world(world).is_some_and(|w| w.lobby_options().get().mAllowCustomCivs)
    });
    let budget = UpgradeBudget::snapshot(owner, player)?;
    let (_, cost) = budget.quote(upgrade, allow);
    with_player_civ_mut(owner, player, |_, civ| {
        civ.mMaxPoints = civ.mMaxPoints.wrapping_add(cost);
        civ.mAvailablePoints = civ.mMaxPoints;
    })?;
    Upgrade::purchase(owner, player, upgrade, None, Some(allow))
}

#[cfg(not(test))]
pub(crate) fn grant(owner: &dyn GameWorld, player: u64, upgrade: u32) {
    if let Some(purchase) = adaptation(owner, player, upgrade) {
        purchase.apply();
    }
}

struct Session<'a>(&'a dyn GameWorld);

impl Session<'_> {
    fn player(&self, index: i32) -> u64 {
        self.0.inspect(|world| Roster::Slot(index as usize).resolve(world))
    }

    fn read<R: Default>(&self, index: i32, f: impl FnOnce(&Player) -> R) -> R {
        self.0.inspect(|world| {
            let handle = Roster::Slot(index as usize).resolve(world);
            world.player_by_handle(handle).map(f).unwrap_or_default()
        })
    }

    fn edit(&self, index: i32, change: impl FnOnce(&mut Player)) {
        self.0.update(|world| {
            let handle = Roster::Slot(index as usize).resolve(world);
            if let Some(player) = world.player_by_handle_mut(handle) {
                change(player);
            }
        });
    }

    fn node(&self, player: i32, tech: i64) -> Option<TechNodeId> {
        self.0.inspect(|world| {
            let tree = active_tree(world, Roster::Slot(player as usize).resolve(world))?;
            world.tech().tree_get(tree, tech as i32)
        })
    }

    fn walk_type(&self, player: i32, unit: i64, mut visit: impl FnMut(u64)) {
        let player = self.player(player);
        let mut current = crate::units::player_units::next(self.0, player, 0);
        while current != 0 {
            let kind = self.0.inspect(|w| {
                w.units()
                    .get_by_handle(current)
                    .and_then(|u| w.class(u.unit.mUnitClass?))
                    .map_or(0, |c| c.fields.mUnitType)
            });
            if kind == unit as u32 {
                visit(current);
            }
            current = crate::units::player_units::next(self.0, player, current);
        }
    }

    #[cfg(not(test))]
    fn add_media(&self, player: i32, handle: usize) {
        use crate::units::player_lists::{player_op_in, ListOp, PlayerList};

        let player = self.player(player);
        if player != 0 {
            player_op_in(self.0, player, PlayerList::Media, ListOp::Add(handle as u64));
        }
    }
}

#[cfg(not(test))]
use {
    super::civ_apply::{CivHost, EeTechCivStats, UpgradeChange},
    super::nodes::BoundTree,
    crate::units::group_host::GameGroups,
};

#[cfg(not(test))]
impl CivHost for Session<'_> {
    fn class_stats(&mut self, player: i32, unit: i64) -> Option<EeTechCivStats> {
        self.0.inspect(|w| EeTechCivStats::for_player(w, Roster::Slot(player as usize), unit))
    }
    fn write_stat(&mut self, player: i32, unit: i64, stat: UpgradeChange) {
        self.0.update(|w| stat.write(w, Roster::Slot(player as usize), unit));
    }
    fn hit_point_factor(&mut self, player: i32, unit: i64) -> Option<f32> {
        self.0.inspect(|w| EeTechCivStats::hit_point_factor(w, Roster::Slot(player as usize), unit))
    }
    fn hit_points(&mut self, player: i32, unit: i64, value: f32) {
        let player = self.player(player);
        if player != 0 {
            let upgrade = crate::units::player_upgrades::at(self.0, player, unit as i32 as usize);
            crate::units::uu_body::upgrade_hit_points(
                &mut crate::units::uu_body::game::host(self.0),
                upgrade,
                i64::from(unit as i32),
                value,
                player,
            );
        }
    }
    fn sight(&mut self, player: i32, unit: i64, enabled: bool) {
        self.walk_type(player, unit, |current| crate::units::unit_calls::game::sight_here_in(self.0, current, enabled));
    }
    fn conversion(&mut self, player: i32) -> f32 {
        self.read(player, |p| p.fields.mConversionFactor)
    }
    fn set_conversion(&mut self, player: i32, value: f32) {
        self.edit(player, |p| p.fields.mConversionFactor = value);
    }
    fn high_ground(&mut self, player: i32) -> f32 {
        self.read(player, |p| p.saved.mHighGroundBonus)
    }
    fn set_high_ground(&mut self, player: i32, value: f32) {
        self.edit(player, |p| p.saved.mHighGroundBonus = value);
    }
    fn share_bonus(&mut self, player: i32) -> i32 {
        self.read(player, |p| p.fields.mShareBonus)
    }
    fn set_share_bonus(&mut self, player: i32, value: i32) {
        self.edit(player, |p| p.fields.mShareBonus = value);
    }
    fn population_limit(&mut self, player: i32) -> i32 {
        crate::units::player::refs_of(self.0, self.player(player)).map_or(0, |p| p.population_limit(self.0))
    }
    fn area_effects(&mut self, player: i32) {
        crate::units::uu_body::recompute_area_effects(self.0, self.player(player));
        if let Some(group) = self.read(player, |p| Some(p.objects.mSelectedGroup)) {
            crate::units::group_obj::show_selection_areas(&mut GameGroups::for_owner(self.0), group.cast());
        }
    }
    fn research(&mut self, player: i32, tech: i64) {
        let tree = self.0.inspect(|w| BoundTree::resolve(w, active_tree(w, Roster::Slot(player as usize).resolve(w))?));
        if let Some(tree) = tree {
            tree.walk_in(self.0).research(tech as i32, None);
        }
    }
    fn researched(&mut self, player: i32, tech: i64) -> Option<bool> {
        let node = self.node(player, tech)?;
        Some(self.0.inspect(|w| w.tech().fields(node).mIsResearched))
    }
    fn research_node(&mut self, player: i32, tech: i64) {
        let Some(node) = self.node(player, tech) else { return };
        if let Some(tree) = self.0.inspect(|w| BoundTree::of_node(w, node)) {
            tree.walk_in(self.0).research_node_now(node);
        }
    }
    fn load_sound(&mut self, player: i32, id: i64) {
        let sounds = self.0.inspect(|w| w.shared.sounds.clone());
        let sound = sounds.handle(id as u32);
        if sound != 0 {
            sounds.load_media(self.0, sound, true);
            self.add_media(player, sound);
        }
    }
    fn load_effect(&mut self, player: i32, id: i64) {
        let shared = self.0.inspect(|w| w.shared.clone());
        let effect = shared.graphic_effects.get(id as u32);
        if effect != 0 {
            shared.graphic_effects.load(self.0, &shared.graphics, effect, true, false);
            self.add_media(player, effect);
        }
    }
    fn pulse_sight(&mut self, player: i32, unit: i64, radius: f32) {
        crate::units::player_body::pulse_sight(
            &mut GameGroups::for_owner(self.0),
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
        crate::units::player_body::camouflage(&mut GameGroups::for_owner(self.0), self.player(player), true);
    }
    fn allow_tech(&mut self, player: i32, tech: i64, allow: bool) {
        let Some(node) = self.node(player, tech) else { return };
        let tree = self.0.update(|w| {
            w.tech_mut().fields_mut(node).mIsAllowed = allow;
            BoundTree::of_node(w, node)
        });
        if let Some(tree) = tree.filter(|_| !allow) {
            tree.walk_in(self.0).set_obsolete(node, true);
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
        let host = Session(&cell);
        assert_eq!(host.node(2, 7), None);
        let node = host.0.update(|w| {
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
        assert_eq!(host.node(2, 7), Some(node));
        assert_eq!(Session(&other).node(2, 7), None);
        assert_eq!(host.read(5, |p| p.fields.mShareBonus), 0);
        host.edit(2, |p| p.fields.mMiningLimit = 12);
        assert_eq!(host.read(2, |p| p.saved.mHighGroundBonus), 3.5);
        host.edit(2, |p| p.saved.mHighGroundBonus = 1.5);
        assert_eq!(host.read(2, |p| p.fields.mShareBonus), 3);
        Session(&other).edit(2, |p| p.fields.mMiningLimit = 55);
        assert_eq!(host.read(2, |p| p.fields.mMiningLimit), 12);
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
        let session = Session(owner);
        let mut visited = Vec::new();
        session.walk_type(2, 7, |u| visited.push((session.player(2), u)));
        assert_eq!(visited, [(player, expected)]);
    }
}
