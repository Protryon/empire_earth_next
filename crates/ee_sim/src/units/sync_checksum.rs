//! Lockstep checksum. Sample unit records and their orders under one shared
//! borrow. Map sampling updates its cursor, so the remaining contributions
//! follow separately in map, continent and calamity order.

use crate::World;

pub const MAP_FLAG: u32 = 4;
pub const TRACE_FLAGS: u32 = 0x1 | 0x2 | 0x10 | 0x40 | 0x100;

/// Sample the placed chain for an EE-SIM communications tick trace.
pub fn placed_units(world: &World) -> (u32, u32) {
    let mut sum = 0u32;
    let mut count = 0u32;
    let mut current = world.units().first_placed();
    while let Some(unit) = current {
        sum = sum.wrapping_add(super::cu_life::tile_physics_checksum(world, unit.key()));
        count = count.wrapping_add(1);
        current = unit.tile_node.and_then(|link| world.units().get_by_handle(link.next as u64));
    }
    (count, sum)
}

/// The caller supplies the number of processed input messages from its own replay stream.
/// Only a map diagnostic advances state, by one 64 x 64 window.
pub fn compute(world: &mut World, flags: u32, processed: u32) -> u32 {
    let parts = ChecksumParts::read(world, flags, processed);
    let map = if parts.includes_map() { crate::app::map::compute_checksum(world) as u32 } else { 0 };
    parts.finish_in(world, map)
}

/// Keep the contributions separate until the wire checksum is requested.
/// Replay can then identify diverging subsystems even when two changes
/// cancel out in the wrapping sum.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChecksumParts {
    flags: u32,
    units: u32,
    diagnostics: u32,
    groups: u32,
    tick: u32,
    seed: u32,
    processed: u32,
    ai: u32,
    mods: u32,
}

impl ChecksumParts {
    pub fn read(world: &World, flags: u32, processed: u32) -> Self {
        // The store covers tile and physics flags. For diagnostics follow
        // the placed-unit chain, including links through non-complex units.
        let (units, head) = world.checksum_inputs(flags);
        let mut diagnostics = 0u32;
        let mut handle = head as u64;
        while handle != 0 {
            let Some(unit) = world.units().get_by_handle(handle) else { break };
            diagnostics = diagnostics.wrapping_add(super::cu_life::diagnostic_checksum(world, unit, flags));
            handle = unit.tile_node.map_or(0, |link| link.next as u64);
        }
        // Once published, the RTS slots take priority over staged players.
        // A standalone world can instead own the complete roster directly.
        let view = crate::world::WorldView::from_world(world);
        let groups = if flags & (0x200 | 0x40) != 0 {
            use super::group_obj::PlayerGroups;
            match view {
                Some(view) => PlayerGroups::sync_checksum(world, view.published_players().map(|p| p.key()), flags),
                None => PlayerGroups::sync_checksum(world, world.players().map(|(_, p)| p.handle()), flags),
            }
        } else {
            0
        };
        let ai = if view.is_some() { crate::ai::checksum(world) } else { crate::ai::installed_checksum(world) };
        Self {
            flags,
            units,
            diagnostics,
            groups,
            tick: world.saved_physics().mCurrentTick,
            seed: world.gameplay_seed(),
            processed,
            ai,
            mods: world.mods.checksum(),
        }
    }

    /// The same seed that contributes to the wire checksum.
    pub(crate) fn gameplay_seed(&self) -> u32 {
        self.seed
    }

    pub fn includes_map(&self) -> bool {
        self.flags & MAP_FLAG != 0
    }
    pub fn includes_continents(&self) -> bool {
        self.flags & 0x100 != 0
    }
    pub fn includes_calamities(&self) -> bool {
        self.flags & 0x10 != 0
    }
    pub fn finish_in(self, world: &World, map: u32) -> u32 {
        let continents =
            if self.includes_continents() { crate::astar::world_view::continent_checksum(world) } else { 0 };
        let calamities = if self.includes_calamities() { world.active_casts.sync_checksum() as u32 } else { 0 };
        self.finish(map, continents, calamities)
    }
    pub fn finish(self, map: u32, continents: u32, calamities: u32) -> u32 {
        self.units
            .wrapping_add(self.diagnostics)
            .wrapping_add(self.groups)
            .wrapping_add(self.tick)
            .wrapping_add(self.seed)
            .wrapping_add(self.processed)
            .wrapping_add(self.ai)
            .wrapping_add(self.mods)
            .wrapping_add(map)
            .wrapping_add(continents)
            .wrapping_add(calamities)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitHandle;

    #[test]
    fn replay_distinguishes_equal_sums_with_different_random_inputs() {
        let mut world = World::new();
        world.restore_gameplay_seed(11);
        let first = ChecksumParts::read(&world, 1, 2);
        world.restore_gameplay_seed(12);
        let second = ChecksumParts::read(&world, 1, 1);
        assert_eq!(first.finish_in(&world, 0), second.finish_in(&world, 0));
        assert_eq!((first.gameplay_seed(), second.gameplay_seed()), (11, 12));
        assert_ne!(first, second);
    }

    #[test]
    fn normal_checks_are_session_local_and_do_not_advance_the_random_stream() {
        let mut world = World::new();
        let mut other = World::new();
        world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
            mCurrentTick: 7,
            ..world.saved_physics()
        });
        world.restore_gameplay_seed(u32::MAX);
        other.restore_gameplay_seed(19);
        let check = || ChecksumParts::read(&world, 1, 5).finish(0, 0, 0);
        assert_eq!(check(), 11);
        other.draw();
        assert_eq!(check(), 11);
        assert_eq!(world.gameplay_seed(), u32::MAX);
    }

    #[test]
    fn standalone_checks_include_installed_player_caps_until_publication() {
        let mut world = World::new();
        let mut p = Box::new(crate::world::Player::new());
        p.rts.mPlayerID = 1;
        p.saved.mResourceCaps[6] = 5;
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mUnitID = 19;
        let handle = world.units_mut().insert(unit, true).1;
        let active = world.groups_mut().alloc(crate::world::group::Group {
            units: vec![UnitHandle::from_u64(handle).unwrap()],
            ..Default::default()
        });
        p.objects.mActiveGroup = Some(active);
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), p);
        world.restore_gameplay_seed(9);
        assert_eq!(compute(&mut world, 0, 3), 22);
        assert_eq!(compute(&mut world, 0x200, 3), 41);
        let published = crate::world::view_tests::FakeWorld::default();
        crate::world::game_hooks::GameSession::publish(
            &mut world,
            crate::world::WorldView::fixture(&published).fixture_records(),
        );
        assert_eq!(compute(&mut world, 0x200, 3), 12);
    }

    #[test]
    fn diagnostic_sum_follows_live_links_through_base_units() {
        use crate::units::{
            goals::EeUnitsGoalQueue,
            kinds,
            location::{EeUnitsLocationGoal, GOAL_LOCATION},
        };
        let mut world = World::new();
        let goal = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
        world.goals_mut().set_kind_state(
            goal,
            crate::world::GoalKind::Location(EeUnitsLocationGoal { location: [1., -1., 0.], ..Default::default() }),
        );
        let mut first = Box::new(crate::world::Unit::new(true));
        first.rts.mObjectKind.mValue = kinds::EE_OBJECT_UNIT;
        first.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { goals: vec![Some(goal)], ..Default::default() }));
        let (id, _) = world.units_mut().insert(first, true);
        let mut second = Box::new(crate::world::Unit::new(true));
        second.rts.mObjectKind.mValue = kinds::EE_OBJECT_COMPLEX_UNIT;
        for goals in [vec![Some(goal), None], vec![], vec![Some(goal)]] {
            second.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { goals, ..Default::default() }));
        }
        let (_, next) = world.units_mut().insert(second, true);
        world.units_mut().chain_first = Some(id);
        world.restore_gameplay_seed(7);
        assert_eq!(ChecksumParts::read(&world, 0x20, 3).finish(0, 0, 0), 10);
        world.units_mut().get_mut(id).unwrap().tile_node =
            Some(crate::world::unit::RtsUnitLink { next: next as usize, prev: 0 });
        let parts = ChecksumParts::read(&world, 0x13c, 3);
        assert!(parts.includes_map() && parts.includes_continents() && parts.includes_calamities());
        let one = 1f32.to_bits().wrapping_add((-1f32).to_bits());
        assert_eq!(parts.finish(1, 2, 3), 16u32.wrapping_add(one.wrapping_mul(2)));
        assert_eq!(ChecksumParts::read(&world, 8, 3).finish(0, 0, 0), 10);
    }
}
