//! Commands issued by the EE-SIM unit and active-group capture profiles.
//! Each goal receives its own position; there is no shared scratch buffer.
#![cfg(not(test))]

use crate::units::{
    ag_sweep::{ActiveGroups, GroupCapture},
    group_host::GameGroups,
    group_obj as go,
    unit_sweep::{Order, PlacementHost, Producer, UnitOrders},
};

use crate::units::goal_calls as goals;
pub(super) struct UnitSweepHost<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);

/// `EEUnit::GetPosition(out)`: a complex unit's location, else its tile's centre at the tile's height.
fn position(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> [f32; 3] {
    owner.inspect(|world| {
        let Some(u) = crate::world::UnitView::from_world_handle(world, unit) else { return [0.0; 3] };
        if u.is_complex() {
            return u.location();
        }
        let (x, y) = u.tile_xy();
        [x as f32 + 0.5, y as f32 + 0.5, u.tile_in(world).map_or(0.0, |tile| tile.height())]
    })
}

impl PlacementHost for UnitSweepHost<'_> {
    fn create_unit(&mut self, class: u64, player_id: i32, (x, y): (i64, i64)) -> u64 {
        crate::units::uck_dispatch::game::create_unit(self.0, class, 0, [x as i32, y as i32], player_id, false) as u64
    }
    fn add_pending(&mut self, player: u64) {
        crate::units::player_units::add_pending_units(self.0, player, false, true);
    }
    fn flush_placements(&mut self) {
        crate::units::placement::flush_in(self.0);
    }
    fn place_on_ground(&mut self, unit: u64) {
        crate::units::cu_more::game::place_unit_on_ground(self.0, unit);
    }
}
impl UnitOrders for UnitSweepHost<'_> {
    fn produce(&mut self, producer: Producer, class: u64) -> bool {
        crate::units::uc_produce::produce_unit(
            &mut crate::units::uc_body::game::Game::for_owner(self.0),
            producer.class,
            producer.unit,
            class,
            false,
        )
    }
    fn order(&mut self, unit: u64, order: Order) {
        let goal = match order {
            Order::Attack(target) => goals::attack_in(self.0, true, unit, target, false),
            Order::Move([x, y, z]) => goals::goal_new_location_in(
                self.0,
                false,
                crate::units::location::EeUnitsLocationGoal {
                    location: [x, y, z],
                    forced_move: true,
                    ..Default::default()
                },
            ),
        };
        crate::units::goals::unit_set_goal_in(self.0, unit, crate::units::goals::QueueEntry { index: 0, goal }, false);
    }
}

impl GroupCapture for UnitSweepHost<'_> {
    fn move_goal(&mut self, [x, y, z]: [f32; 3], yaw: f32) -> u64 {
        goals::goal_new_location_in(
            self.0,
            true,
            crate::units::location::EeUnitsLocationGoal {
                location: [x, y, z],
                forced_move: true,
                should_face: yaw != 0.,
                yaw,
                ..Default::default()
            },
        )
    }
    fn move_together(&mut self, goal: u64, together: bool) {
        goals::set_group_movement_for(self.0, goal, together);
    }
    fn goal_sample(&mut self, goal: u64) -> (u8, u32, [f32; 3]) {
        crate::units::goal_obj::capture_location_in(self.0, goal)
    }
}
impl ActiveGroups for UnitSweepHost<'_> {
    fn create_group(&mut self, player: u64) -> u64 {
        go::new(&mut GameGroups::for_owner(self.0), crate::world::group::GroupKind::Active, player, 0) as u64
    }
    fn add_member(&mut self, group: u64, unit: u64) {
        go::add_member(&mut GameGroups::for_owner(self.0), group as go::G, unit, true);
    }
    fn set_formation(&mut self, group: u64, source: crate::formations::units::FormationSource) {
        go::set_formation_in(&GameGroups::for_owner(self.0), group, source);
    }
    fn set_goal(&mut self, group: u64, goal: u64, queued: bool) {
        go::set_goal(&mut GameGroups::for_owner(self.0), group as go::G, goal, queued);
    }
    fn enqueue_and_plan(&mut self, group: u64, markers: super::ag::MarkerSender) {
        use super::group_obj::GroupHost;
        let mut groups = GameGroups::for_owner(self.0);
        let player = groups.inspect(|w, _| go::player_of_in(w, group));
        groups.player_groups_push(player, go::GroupList::Pending, group);
        crate::units::ag_host::ee_units_ag_plan(self.0, markers, group);
    }
    fn tell(&mut self, group: u64, unit: u64) {
        let at = position(self.0, unit);
        go::tell_group(&mut GameGroups::for_owner(self.0), group as go::G, unit, at);
    }
    fn attack_unit(&mut self, unit: u64, target: u64) -> u64 {
        goals::attack_in(self.0, true, unit, target, false)
    }
    fn attack_ground(&mut self, point: [f32; 3]) -> u64 {
        goals::attack_ground_in(self.0, true, point)
    }
    fn gather(&mut self, resource: u64, storage: u64) -> u64 {
        goals::gather_in(self.0, true, resource, storage)
    }
    fn heal(&mut self, target: u64) -> u64 {
        goals::heal_in(self.0, true, target)
    }
    fn explore(&mut self) -> u64 {
        goals::explore_in(self.0, true)
    }
    fn unload(&mut self, unit: u64, (x, y): (i64, i64)) -> u64 {
        // Retain the original point buffer's float conversion before encoding the tile.
        goals::unload_in(self.0, true, unit, [x as f32 as i32, y as f32 as i32])
    }
    fn patrol(&mut self, patrol: u64) -> u64 {
        use super::goal_obj::{initialize_for_owner, GoalMutation, GoalSeed};
        use super::rust_goal::{EeUnitsGoalIo, GoalAction, GOAL_PATROL};
        struct TownPatrol(u64);
        impl GoalMutation for TownPatrol {
            type Pending = (u64, u64);
            fn prepare_in(self, world: &mut crate::World, registered: bool) -> Self::Pending {
                let last = super::patrol_group::last_in(world.patrol_groups(), self.0);
                let goal = GoalSeed::Bare(GOAL_PATROL).insert_in(world, true, registered).expect("a resolved patrol");
                (goal, last)
            }
        }
        let (service, (goal, last)) = TownPatrol(patrol).commit_for(Some(self.0));
        initialize_for_owner(
            self.0,
            service,
            goal,
            GOAL_PATROL,
            GoalAction::NewPatrol,
            (patrol, last),
            &mut EeUnitsGoalIo::default(),
        );
        goal
    }
}
