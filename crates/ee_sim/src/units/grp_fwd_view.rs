//! Forward unit helper operations to the corresponding Rust bodies.
//! Missing unit IDs leave orders unchanged.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::uai_fwd_view::{action_changed, start_action};
use crate::units::{
    goal_spec::resolve,
    uc_body::{apply_unit_edit, EditTarget, UnitEdit},
};

/// Resolve a command's unit and its related records before issuing an action.
/// A missing actor still has a default tile for the town patrol search.
struct Order<'a> {
    world: &'a crate::World,
    handle: u64,
}

impl Order<'_> {
    fn unit(&self) -> Option<&crate::world::Unit> {
        self.world.units().get_by_handle(self.handle)
    }

    fn complex(&self) -> u64 {
        self.world.units().handle_of_opt(self.unit().and_then(|unit| unit.unit.mComplexUnit))
    }

    fn target(&self, id: u32) -> u64 {
        if id == crate::units::host::EE_UNIT_ID_NONE {
            0
        } else {
            self.world.unit_ids.resolve(id, false) as u64
        }
    }

    fn class(&self, handle: u64) -> u64 {
        self.world
            .units()
            .get_by_handle(handle)
            .and_then(|u| self.world.class(u.unit.mUnitClass?))
            .map_or(0, crate::world::UnitClass::as_handle)
    }
}

fn inspect_order<R>(id: u32, read: impl FnOnce(Order<'_>) -> R) -> R {
    crate::units::ffi::with_resolved_id(id, false, |world, handle| {
        let handle = if id == crate::units::host::EE_UNIT_ID_NONE { 0 } else { handle as u64 };
        read(Order { world, handle })
    })
}

pub(super) fn can_deliver(unit: u32, site: u32, check_load: bool) -> bool {
    inspect_order(unit, |order| {
        crate::units::uh_body::accepts_delivery(
            order.world,
            order.handle,
            order.target(site),
            check_load.then_some(unit),
        )
    })
}

pub(super) fn rally_targetable(id: u32, seen: bool) -> bool {
    inspect_order(id, |order| crate::units::uh_body::rally_targetable(order.world, id, order.handle, seen))
}

/// Resolve the goal and its live route while its owner is still borrowed.
pub(super) fn unit_goal_patrol_route(id: u32) -> u64 {
    inspect_order(id, |order| {
        let Some(goal) = order.unit().and_then(|u| u.complex.mGoalState).and_then(|id| order.world.goals().get(id))
        else {
            return 0;
        };
        match &goal.state {
            crate::world::GoalKind::Patrol(p) if goal.kind == 9 && crate::units::goal_obj::registered().is_some() => {
                p.group_handle()
            }
            _ => 0,
        }
    })
}

pub(super) fn unit_load_farm(id: u32) -> u32 {
    inspect_order(id, |order| {
        let Some(goal) = order.unit().and_then(|u| u.complex.mActiveGoal).and_then(|id| order.world.goals().get(id))
        else {
            return u32::MAX;
        };
        match &goal.state {
            crate::world::GoalKind::Gather(g) if goal.kind == 6 && crate::units::goal_obj::registered().is_some() => {
                crate::units::uh_body::farm_id(order.world, g.handles().0)
            }
            _ => u32::MAX,
        }
    })
}

impl crate::units::uh_body::UnitOrders for crate::units::uh_body::game::UhGame {
    fn start_linked_action(&mut self, id: u32, action: i64) {
        if let Some(actor) = inspect_order(id, |order| (order.handle != 0).then(|| order.complex())) {
            start_action(actor, action);
        }
    }
    fn linked_action_changed(&mut self, id: u32) {
        if let Some((class, actor)) = inspect_order(id, |order| {
            let actor = order.complex();
            (order.handle != 0).then(|| (order.class(actor), actor))
        }) {
            action_changed(class, actor);
        }
    }
    fn start_unit_action(&mut self, id: u32, action: i64) {
        let unit = resolve(id);
        if unit != 0 {
            start_action(unit, action);
        }
    }
    fn unit_action_changed(&mut self, id: u32) {
        if let Some((class, unit)) =
            inspect_order(id, |order| (order.handle != 0).then(|| (order.class(order.handle), order.handle)))
        {
            action_changed(class, unit);
        }
    }
    fn create_building(&mut self, kind: i32, player: i32, tile: [i32; 2]) -> u64 {
        let Ok(slot) = u16::try_from(kind) else { return 0 };
        crate::units::uck_dispatch::game::create_from_slot(crate::ids::ClassId::new(slot), tile, player).unwrap_or(0)
            as u64
    }
    fn is_transport(&mut self, id: u32) -> bool {
        inspect_order(id, |order| {
            order
                .unit()
                .and_then(|u| order.world.class(u.unit.mUnitClass?))
                .is_some_and(|class| class.fields.is_transport())
        })
    }
    fn add_build_target(&mut self, id: u32, target: u32) {
        if let Some((actor, target)) =
            inspect_order(id, |order| (order.handle != 0).then(|| (order.complex(), order.target(target))))
        {
            crate::units::cu_cargo::add_build_target(&mut crate::units::cu_body::game::Game::default(), actor, target);
        }
    }
    fn order_repair(&mut self, id: u32, target: u32) {
        if let Some((actor, target)) =
            inspect_order(id, |order| (order.handle != 0).then(|| (order.complex(), order.target(target))))
        {
            crate::units::cu_cargo::order_repair(&mut crate::units::cu_body::game::Game::default(), actor, target);
        }
    }
    fn set_goal(&mut self, id: u32, goal: u64) {
        let unit = resolve(id);
        if unit != 0 {
            crate::units::goals::ee_units_unit_set_goal(unit, goal, false, 0);
        }
    }
    fn split_casters(&mut self, group: u64, spell: (u64, u64), target: u32) {
        let target = if target == u32::MAX { 0 } else { resolve(target) };
        crate::units::ag_host::ee_units_ag_split_calamity_casters(group, spell.0, spell.1, target);
    }
    fn is_epoch(&mut self, tech: i64) -> bool {
        tech >= 0 && tech < i64::from(crate::tech::tech_ids::ee_tech_epoch_count())
    }
    fn load_valid(&mut self, goal: u64) -> bool {
        crate::units::load::is_valid(goal)
    }
    fn nearest_town_point(&mut self, unit: u32, town: u64) -> Option<u32> {
        inspect_order(unit, |order| {
            let patrol = order.world.towns().get(town)?.town.mPatrolGroup?;
            let tile = order.unit().map_or([0, 0], |unit| [unit.rts.mTileX, unit.rts.mTileY]);
            let units = order.world.units();
            let point = order.world.patrol_groups().get(patrol).map_or(0, |route| route.closest(units, tile));
            Some(if point == 0 { u32::MAX } else { units.get_by_handle(point).map_or(0, |u| u.rts.mUnitID) })
        })
    }
    fn add_patrol_group(&mut self, player: u64, group: u64) {
        crate::units::player_lists::player_op(
            player,
            crate::units::player_lists::PlayerList::Patrols,
            crate::units::player_lists::ListOp::Add(group),
        );
    }
    fn load_goal(&mut self, id: u32) -> u64 {
        inspect_order(id, |order| {
            order.unit().and_then(|u| u.complex.mActiveGoal).map_or(0, crate::ids::GoalId::to_raw)
        })
    }
    fn restore_combat_readiness(&mut self, unit: u64) {
        apply_unit_edit(EditTarget::ComplexOf(unit), UnitEdit::RestoreCombatReadiness);
    }
    fn delete_goal(&mut self, goal: u64) {
        crate::units::goal_obj::delete_goal(goal);
    }
    fn goal_clone(&mut self, goal: u64) -> u64 {
        crate::units::goal_obj::clone_goal(goal)
    }
    fn load_tile(&mut self, goal: u64) -> [i32; 2] {
        crate::units::load::load_unit_tile(goal)
    }
    fn find_free_farm(&mut self, unit: u64, ring: &mut i32) -> u64 {
        crate::units::uu_adapt::ee_units_uu_find_free_farm_at(unit, true, ring)
    }
    fn goal_patrol_group(&mut self, goal: u64) -> u64 {
        crate::units::goal_obj::invoke(goal, crate::units::rust_goal::GoalAction::PatrolGroup, (0, 0)) as u64
    }
    fn unit_blocks(&mut self, first: u32, other: u64) -> bool {
        let actor = inspect_order(first, |order| {
            let other = order.world.units().get_by_handle(other)?;
            let class = order.world.class(other.unit.mUnitClass?)?;
            (class.fields.mTileSize > 1 && order.handle != 0).then(|| order.complex())
        });
        actor.is_some_and(|actor| !crate::units::unit_calls::game::is_passable_by(other, actor))
    }
}
