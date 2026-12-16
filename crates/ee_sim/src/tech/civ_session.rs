//! Civilization upgrades in a single simulation session. Each effect re-resolves
//! the player and releases the world before calling a unit or technology service.

use super::capture_rec::{CivilizationFiles, UpgradeRecord};
use super::civ::UpgradePlan;
use super::civ_apply::{CivHost, EeTechCivStats, UpgradeChange};
use super::civilization::UpgradeBudget;
use super::nodes::{active_tree, BoundTree};
use crate::ids::TechNodeId;
use crate::units::group_host::GameGroups;
use crate::units::player_lists::{player_op_in, ListOp, PlayerList};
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

    pub fn apply(self) -> bool {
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
pub(crate) fn grant(owner: &dyn GameWorld, player: u64, upgrade: u32) {
    let allow = owner.inspect(|world| {
        crate::world::WorldView::from_world(world).is_some_and(|w| w.lobby_options().get().mAllowCustomCivs)
    });
    let Some(budget) = UpgradeBudget::snapshot(owner, player) else { return };
    let (_, cost) = budget.quote(upgrade, allow);
    with_player_civ_mut(owner, player, |_, civ| {
        civ.mMaxPoints = civ.mMaxPoints.wrapping_add(cost);
        civ.mAvailablePoints = civ.mMaxPoints;
    });
    if let Some(purchase) = Upgrade::purchase(owner, player, upgrade, None, Some(allow)) {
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

    fn add_media(&self, player: i32, handle: usize) {
        let player = self.player(player);
        if player != 0 {
            player_op_in(self.0, player, PlayerList::Media, ListOp::Add(handle as u64));
        }
    }
}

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
                crate::units::unit_calls::game::sight_here_in(self.0, current, enabled);
            }
            current = crate::units::player_units::next(self.0, player, current);
        }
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
        if let Some(group) = self.read(player, |p| Some(p.objects.mSelectedGroup.raw())) {
            crate::units::group_obj::show_selection_areas(&mut GameGroups::for_owner(self.0), group as *mut _);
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
            sounds.load_media(sound, true);
            self.add_media(player, sound);
        }
    }
    fn load_effect(&mut self, player: i32, id: i64) {
        let shared = self.0.inspect(|w| w.shared.clone());
        let effect = shared.graphic_effects.get(id as u32);
        if effect != 0 {
            shared.graphic_effects.load(&shared.graphics, effect, true, false);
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
