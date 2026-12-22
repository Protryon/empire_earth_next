//! The computer player, placement and centre queries shared by their game operations.

#![cfg(not(test))]
// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

/// Class dispatch uses row zero's category for an absent class.
pub(super) fn building(category: u32) -> bool {
    crate::units::cls_dispatch::is_building(category as usize)
}

pub(crate) fn clear_goals(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: UnitHandle,
    sim_world: &mut crate::World,
) {
    crate::units::cu_misc::clear_goal_queue(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        unit.raw_u64(),
        0,
        sim_world,
    );
}
/// StartAction can replace the unit's class. Resolve it after the action,
/// then release the read before notifying the class.
pub(crate) fn start_action(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: UnitHandle,
    action: i64,
    sim_world: &mut crate::World,
) {
    crate::units::cu_body::start_action(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        unit.raw_u64(),
        action as i32 as i64,
        sim_world,
    );
    crate::units::uck_kinds::game::current_action(owner, unit.raw_u64(), false, sim_world);
}

use super::Owner;
use crate::cp::Selection;
use crate::ids::UnitHandle;

pub(super) fn units(world: &crate::World, player: &crate::world::Player) -> Vec<UnitHandle> {
    crate::world::PlayerView::from_player(player).units_in(world).map(|u| u.key()).collect()
}

pub(super) struct Upgrade(pub Owner, pub i32);

impl Selection for Upgrade {
    type Matched<'w> = &'w crate::world::UnitClassUpgrade;
    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>> {
        let owner = self.0.select_in(world)?;
        world.upgrade(*owner.objects.upgrades.get(self.1 as usize)?)
    }
}

pub(super) fn tech_kind(world: &crate::World, player: &crate::world::Player, tech: i32) -> Option<i32> {
    let tree = player.objects.mTechnologies?;
    let node = world.tech().tree_get(tree, tech)?;
    Some(world.tech().node_data(node).map_or(0, |d| d.fields.mKind as i32))
}

/// Preserve the player's linked-list order for anti-air placement.
pub(super) fn wonders(world: &crate::World, player: &crate::world::Player) -> Vec<UnitHandle> {
    crate::world::PlayerView::from_player(player)
        .units_in(world)
        .filter_map(|u| {
            let tech = u.class_in(world).map_or(0, |class| class.unit_class().fields.mTechnology);
            (tech_kind(world, player, tech) == Some(super::placement::CP_NODE_WONDER)).then_some(u.key())
        })
        .collect()
}

pub(super) fn repairable(w: &crate::World, u: &crate::world::UnitView<'_>) -> bool {
    let hp = u.unit_fields().mHitPoints;
    hp > 0
        && u.is_built()
        && w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit_fields().mStats))
            .is_some_and(|s| i64::from(hp) < s.fields.mMaxHitPoints as i64)
}

pub(super) fn can_move_on(w: &crate::World, u: &crate::world::UnitView<'_>, terrain: i32) -> bool {
    let stats = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit_fields().mStats));
    u.class_in(w).is_some_and(|c| {
        crate::units::cls_answers::can_move_on_terrain(&c.unit_class().fields, stats.map(|s| &s.fields), terrain)
    })
}
