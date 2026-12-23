//! Commands issued by the EE-SIM unit and active-group capture profiles.
//! Each goal receives its own position; there is no shared scratch buffer.
#![cfg(not(test))]

use crate::ids::UnitClassHandle;
use crate::units::goal_calls as goals;
use crate::units::unit_sweep::{Order, Producer};
pub struct UnitSweepHost<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);

impl UnitSweepHost<'_> {
    pub fn produce(&mut self, producer: Producer, class: UnitClassHandle, sim_world: &mut crate::World) -> bool {
        crate::units::uc_produce::produce_unit(
            &mut crate::units::uc_body::game::Game::for_owner(self.0),
            producer.class,
            crate::ids::UnitHandle::from_u64(producer.unit),
            Some(class),
            false,
            sim_world,
        )
    }
    pub fn order(&mut self, unit: u64, order: Order, sim_world: &mut crate::World) {
        let goal = match order {
            Order::Attack(target) => goals::attack_in(
                self.0,
                true,
                crate::ids::UnitHandle::from_u64(unit),
                crate::ids::UnitHandle::from_u64(target),
                false,
                sim_world,
            ),
            Order::Move([x, y, z]) => goals::goal_new_location_in(
                self.0,
                false,
                crate::units::location::EeUnitsLocationGoal {
                    location: [x, y, z],
                    forced_move: true,
                    ..Default::default()
                },
                sim_world,
            ),
        };
        crate::units::goals::unit_set_goal_in(
            self.0,
            unit,
            crate::units::goals::QueueEntry { index: 0, goal: Some(goal) },
            false,
            sim_world,
        );
    }
}
