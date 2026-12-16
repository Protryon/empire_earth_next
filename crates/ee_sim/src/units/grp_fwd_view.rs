//! Forward unit helper operations to the corresponding Rust bodies.
//! Missing unit IDs leave orders unchanged.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::ffi::UnitLookup;
use crate::units::{
    uh_body::OrderAction,
    unit_queries::{Target, UnitQueries},
};

impl Target<'_> {
    pub(super) fn target(&self, id: u32) -> u64 {
        self.world.unit_ids.resolve(id, UnitLookup::Live) as u64
    }
}

impl crate::units::uh_body::game::UhGame<'_> {
    pub(super) fn can_deliver(&mut self, unit: u32, site: u32, check_load: bool) -> bool {
        UnitQueries::order(unit).inspect_target_for(self.0, |order| {
            crate::units::uh_body::accepts_delivery(
                order.world,
                order.handle,
                order.target(site),
                check_load.then_some(unit),
            )
        })
    }

    pub(super) fn rally_targetable(&mut self, id: u32, seen: bool) -> bool {
        UnitQueries::order(id).inspect_target_for(self.0, |order| {
            crate::units::uh_body::rally_targetable(order.world, id, order.handle, seen)
        })
    }

    /// Resolve the goal and its live route while its owner is still borrowed.
    pub(super) fn unit_goal_patrol_route(&mut self, id: u32) -> u64 {
        UnitQueries::order(id).inspect_target_for(self.0, |order| {
            let Some(goal) = order.unit().and_then(|u| u.complex.mGoalState).and_then(|id| order.world.goals().get(id))
            else {
                return 0;
            };
            match &goal.state {
                crate::world::GoalKind::Patrol(p) if goal.kind == 9 => p.group_handle(),
                _ => 0,
            }
        })
    }

    pub(super) fn unit_load_farm(&mut self, id: u32) -> u32 {
        UnitQueries::order(id).inspect_target_for(self.0, |order| {
            let Some(goal) =
                order.unit().and_then(|u| u.complex.mActiveGoal).and_then(|id| order.world.goals().get(id))
            else {
                return u32::MAX;
            };
            match &goal.state {
                crate::world::GoalKind::Gather(g) if goal.kind == 6 => {
                    crate::units::uh_body::farm_id(order.world, g.handles().0)
                }
                _ => u32::MAX,
            }
        })
    }
}
impl crate::units::uh_body::UnitOrders for crate::units::uh_body::game::UhGame<'_> {
    fn start_unit_action(&mut self, id: u32, action: OrderAction) {
        super::cu_body::start_order_action(self.0, id, action);
    }
    fn create_building(&mut self, kind: i32, player: i32, tile: [i32; 2]) -> u64 {
        let Ok(slot) = u16::try_from(kind) else { return 0 };
        crate::units::uck_dispatch::game::create_from_slot(self.0, crate::ids::ClassId::new(slot), tile, player)
            .unwrap_or(0) as u64
    }
    fn add_build_target(&mut self, id: u32, target: u32) {
        use crate::units::step::{StepUnit, UnitStep};
        UnitStep::for_owner(self.0, StepUnit::Live(id), |mut step| step.queue_build(target));
    }
    fn order_repair(&mut self, id: u32, target: u32) {
        super::cu_cargo::RepairOrder::Linked { part: id, target }
            .issue(&mut super::cu_body::game::Game::for_owner(self.0));
    }
    fn set_goal(&mut self, id: u32, goal: u64) {
        crate::units::goals::set_order_goal(self.0, id, goal);
    }
    fn load_valid(&mut self, goal: u64) -> bool {
        crate::units::load::is_valid(self.0, goal)
    }
    fn nearest_town_point(&mut self, unit: u32, town: u64) -> Option<u32> {
        UnitQueries::order(unit).inspect_target_for(self.0, |order| {
            let patrol = order.world.towns().get(town)?.town.mPatrolGroup?;
            let tile = order.unit().map_or([0, 0], |unit| [unit.rts.mTileX, unit.rts.mTileY]);
            let units = order.world.units();
            let point = order.world.patrol_groups().get(patrol).map_or(0, |route| route.closest(units, tile));
            Some(if point == 0 { u32::MAX } else { units.get_by_handle(point).map_or(0, |u| u.rts.mUnitID) })
        })
    }
    fn delete_goal(&mut self, goal: u64) {
        crate::units::goal_obj::delete_goal_in(self.0, goal);
    }
    fn goal_clone(&mut self, goal: u64) -> u64 {
        crate::units::goal_obj::clone_goal_in(self.0, goal)
    }
    fn free_farm_ids(&mut self, unit: u32, out: &mut Vec<u32>) {
        use super::step::{StepUnit, UnitStep};
        let mut notes = super::gather_world::FarmNotes::default();
        UnitStep::for_owner(self.0, StepUnit::Live(unit), |step| {
            super::uh_body::collect_farm_ids(step.handle, out, |ring| {
                let farm = notes.free_farm(step.world, step.handle, ring);
                (farm != 0).then(|| step.world.units().get_by_handle(farm).map_or(0, |u| u.rts.mUnitID))
            });
        });
        notes.publish();
    }
}
