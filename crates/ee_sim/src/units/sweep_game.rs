//! Commands issued by the EE-SIM unit and active-group capture profiles.
//! Each goal receives its own position; there is no shared scratch buffer.
#![cfg(not(test))]

use crate::units::{
    ag_sweep::{ActiveGroups, GroupCapture},
    unit_sweep::{Order, Producer},
};

use crate::units::goal_calls as goals;
pub struct UnitSweepHost<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);

impl UnitSweepHost<'_> {
    pub fn produce(&mut self, producer: Producer, class: u64) -> bool {
        crate::units::uc_produce::produce_unit(
            &mut crate::units::uc_body::game::Game::for_owner(self.0),
            producer.class,
            producer.unit,
            class,
            false,
        )
    }
    pub fn order(&mut self, unit: u64, order: Order) {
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
    fn plan(&mut self, group: u64) {
        crate::units::ag_host::ee_units_ag_plan(self.0, group);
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
            fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
                let last = world.patrol_groups().get_raw(self.0).and_then(|g| g.points().last().copied()).unwrap_or(0);
                let goal = GoalSeed::Bare(GOAL_PATROL).insert_in(world, true).expect("a resolved patrol");
                (goal, last)
            }
        }
        let (goal, last) = TownPatrol(patrol).commit_for(self.0);
        initialize_for_owner(
            self.0,
            goal,
            GOAL_PATROL,
            GoalAction::NewPatrol,
            (patrol, last),
            &mut EeUnitsGoalIo::default(),
        );
        goal
    }
}
