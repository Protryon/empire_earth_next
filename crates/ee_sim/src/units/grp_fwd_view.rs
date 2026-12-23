//! Forward unit helper operations to the corresponding Rust bodies.
//! Missing unit IDs leave orders unchanged.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{GoalId, UnitHandle};
use crate::units::ffi::UnitLookup;
use crate::units::{
    uh_body::OrderAction,
    unit_queries::{Target, UnitQueries},
};

impl Target<'_> {
    pub(super) fn target(&self, id: u32) -> u64 {
        self.world.unit_ids.resolve(id, UnitLookup::Live) as u64
    }
    pub(super) fn load_farm(&self) -> u32 {
        let Some(goal) = self.unit().and_then(|u| u.complex.mActiveGoal).and_then(|id| self.world.goals().get(id))
        else {
            return u32::MAX;
        };
        match &goal.state {
            crate::world::GoalKind::Gather(g) if goal.kind == 6 => {
                crate::units::uh_body::farm_id(self.world, UnitHandle::opt_u64(g.handles().0))
            }
            _ => u32::MAX,
        }
    }
    pub(super) fn patrol_route(&self) -> u64 {
        let Some(goal) = self.unit().and_then(|u| u.complex.mGoalState).and_then(|id| self.world.goals().get(id))
        else {
            return 0;
        };
        match &goal.state {
            crate::world::GoalKind::Patrol(p) if goal.kind == 9 => {
                p.group_handle().map_or(0, crate::ids::PatrolGroupId::to_raw)
            }
            _ => 0,
        }
    }
}

impl crate::units::uh_body::game::UhGame<'_> {
    pub(super) fn can_deliver(&mut self, unit: u32, site: u32, check_load: bool, sim_world: &crate::World) -> bool {
        UnitQueries::order(unit).inspect_target_for(
            self.0,
            |order| {
                crate::units::uh_body::accepts_delivery(
                    order.world,
                    UnitHandle::opt_u64(order.handle),
                    order.target(site),
                    check_load.then_some(unit),
                )
            },
            sim_world,
        )
    }
}
impl crate::units::uh_body::UnitOrders for crate::units::uh_body::game::UhGame<'_> {
    fn start_unit_action(&mut self, id: u32, action: OrderAction, sim_world: &mut crate::World) {
        super::cu_body::CommandChange::Order { id, request: action }.run(self.0, sim_world);
    }
    fn create_building(&mut self, kind: i32, player: i32, tile: [i32; 2], sim_world: &mut crate::World) -> u64 {
        let Ok(slot) = u16::try_from(kind) else { return 0 };
        let created = crate::units::uck_dispatch::game::create_from_slot(
            self.0,
            crate::ids::ClassId::new(slot),
            tile,
            player,
            sim_world,
        );
        crate::ids::UnitHandle::opt_u64(created.flatten())
    }
    fn add_build_target(&mut self, id: u32, target: u32, sim_world: &mut crate::World) {
        super::cu_cargo::BuildOrder::Linked { part: id, target }.append(self.0, sim_world);
    }
    fn order_repair(&mut self, id: u32, target: u32, sim_world: &mut crate::World) {
        super::cu_cargo::BuildOrder::Linked { part: id, target }
            .repair(&mut super::cu_body::game::Game::for_owner(self.0), sim_world);
    }
    fn set_goal(&mut self, id: u32, goal: GoalId, sim_world: &mut crate::World) {
        crate::units::goals::set_order_goal(self.0, id, goal, sim_world);
    }
    fn load_valid(&mut self, goal: GoalId, sim_world: &crate::World) -> bool {
        crate::units::load::is_valid(self.0, goal, sim_world)
    }
    fn delete_goal(&mut self, goal: GoalId, sim_world: &mut crate::World) {
        crate::units::goal_obj::delete_goal_in(self.0, goal, sim_world);
    }
    fn goal_clone(&mut self, goal: GoalId, sim_world: &mut crate::World) -> Option<GoalId> {
        crate::units::goal_obj::clone_goal_in(self.0, goal, sim_world)
    }
}

/// A construction order names the original building by saved id, while
/// farmer orders already carry the complex unit's live id.
pub(super) enum FarmSearch {
    Site(u32),
    Granary { building: u32, first: u32 },
}

impl FarmSearch {
    pub(super) fn collect(self, world: &mut crate::World, out: &mut Vec<u32>) -> super::gather_world::FarmNotes {
        use super::host::EE_UNIT_ID_NONE;
        out.clear();
        let mut notes = super::gather_world::FarmNotes::default();
        let (site, worker) = match self {
            Self::Site(unit) => (unit, None),
            Self::Granary { building, first } => {
                let key = super::rec::UnitKey::SavedOrLegacy(crate::ids::SavedUnitId::new(building));
                let complex = (building != EE_UNIT_ID_NONE)
                    .then(|| key.resolve(world))
                    .flatten()
                    .and_then(|(id, _)| crate::world::UnitView::from_world_id(world, id))
                    .and_then(|u| u.complex_unit_in(world))
                    .map_or(EE_UNIT_ID_NONE, |c| c.id());
                (complex, Some(first))
            }
        };
        let handle = UnitLookup::Live.resolve_in(world, site) as u64;
        super::uh_body::collect_farm_ids(handle, out, |ring| {
            let farm = notes.free_farm(world, UnitHandle::from_u64(handle), ring);
            farm.map(|farm| world.units().get_by_handle(farm).map_or(0, |u| u.rts.mUnitID))
        });
        if let Some(worker) = worker.filter(|_| !out.is_empty()) {
            let at = world.unit_record(worker).map_or((0, 0), |u| (u.tile_x, u.tile_y));
            super::uh_body::sort_farms(world, out, at.0, at.1, false);
        }
        notes
    }
}
