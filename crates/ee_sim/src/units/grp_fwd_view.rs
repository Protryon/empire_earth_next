//! Forward unit helper operations to the corresponding Rust bodies.
//! Missing unit IDs leave orders unchanged.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::uai_fwd_view::{action_changed, class_of, start_action};
use crate::units::{
    goal_spec::resolve,
    uc_body::{apply_unit_edit, EditTarget, UnitEdit},
};

/// `mComplexUnit`
fn complex_of(unit: u64) -> u64 {
    crate::units::rec::complex_handle(unit)
}

/// Inspect a live unit and its selected goal in the same world snapshot.
fn unit_goal(id: u32, choose: impl FnOnce(&crate::World, &crate::world::Unit) -> Option<crate::ids::GoalId>) -> u64 {
    if id == crate::units::host::EE_UNIT_ID_NONE {
        return 0;
    }
    crate::units::ffi::with_resolved_id(id, false, |world, handle| {
        if handle == 0 {
            return 0;
        }
        world.units().get_by_handle(handle as u64).and_then(|u| choose(world, u)).map_or(0, |id| id.to_raw() as u64)
    })
}
impl crate::units::uh_body::UnitOrders for crate::units::uh_body::game::UhGame {
    fn start_linked_action(&mut self, id: u32, action: i64) {
        let unit = resolve(id);
        if unit != 0 {
            start_action(complex_of(unit), action);
        }
    }
    fn linked_action_changed(&mut self, id: u32) {
        let unit = resolve(id);
        if unit != 0 {
            let actor = complex_of(unit);
            action_changed(class_of(actor), actor);
        }
    }
    fn start_unit_action(&mut self, id: u32, action: i64) {
        let unit = resolve(id);
        if unit != 0 {
            start_action(unit, action);
        }
    }
    fn unit_action_changed(&mut self, id: u32) {
        let unit = resolve(id);
        if unit != 0 {
            action_changed(class_of(unit), unit);
        }
    }
    fn create_building(&mut self, kind: i32, player: i32, tile: [i32; 2]) -> u64 {
        let t = crate::world::view::WorldRead::begin();
        let Some(class) = crate::world::view::ClassView::by_index(&t, kind as usize) else { return 0 };
        crate::units::uck_dispatch::game::create_unit(class.handle(), 0, tile, player, false) as u64
    }
    fn is_transport(&mut self, id: u32) -> bool {
        let unit = resolve(id);
        unit != 0 && crate::units::uc_is::is_transport(class_of(unit))
    }
    fn add_build_target(&mut self, id: u32, target: u32) {
        let target = resolve(target);
        let unit = resolve(id);
        if unit != 0 {
            crate::units::cu_cargo::add_build_target(
                &mut crate::units::cu_body::game::Game::default(),
                complex_of(unit),
                target,
            );
        }
    }
    fn order_repair(&mut self, id: u32, target: u32) {
        let target = resolve(target);
        let unit = resolve(id);
        if unit != 0 {
            crate::units::cu_cargo::order_repair(
                &mut crate::units::cu_body::game::Game::default(),
                complex_of(unit),
                target,
            );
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
    fn node_makes_unit(&mut self, node: u64) -> bool {
        crate::units::rec::with_node_data(node, |d| d.fields.mMakesUnit).unwrap_or(false)
    }
    fn is_epoch(&mut self, tech: i64) -> bool {
        tech >= 0 && tech < i64::from(crate::tech::tech_ids::ee_tech_epoch_count())
    }
    fn load_valid(&mut self, goal: u64) -> bool {
        crate::units::load::is_valid(goal)
    }
    fn patrol_origin(&mut self, town: u64, unit: u32) -> Option<(u64, [i32; 2])> {
        crate::units::ffi::with_resolved_id(unit, false, |world, handle| {
            let group = world.towns().get(town)?.town.mPatrolGroup?.to_raw();
            let handle = if unit == crate::units::host::EE_UNIT_ID_NONE { 0 } else { handle };
            let tile =
                world.units().get_by_handle(handle as u64).map(|u| [u.rts.mTileX, u.rts.mTileY]).unwrap_or_default();
            Some((group, tile))
        })
    }
    fn add_patrol_group(&mut self, player: u64, group: u64) {
        crate::units::player_lists::player_op(
            player,
            crate::units::player_lists::PlayerList::Patrols,
            crate::units::player_lists::ListOp::Add(group),
        );
    }
    fn patrol_goal(&mut self, id: u32) -> u64 {
        unit_goal(id, |world, u| u.complex.mGoalState.filter(|&g| world.goal_kind(g) == Some(9)))
    }
    fn load_gather_goal(&mut self, id: u32) -> u64 {
        unit_goal(id, |world, u| u.complex.mActiveGoal.filter(|&g| world.goal_kind(g) == Some(6)))
    }
    fn load_goal(&mut self, id: u32) -> u64 {
        unit_goal(id, |_, u| u.complex.mActiveGoal)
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
    fn gather_resource(&mut self, goal: u64) -> u64 {
        crate::units::goal_obj::invoke(goal, crate::units::rust_goal::GoalAction::GatherFields, (0, 0)) as u64
    }
    fn unit_blocks(&mut self, first: u32, other: u64) -> bool {
        if crate::units::rec::with_unit_class(other, |_, cls| cls.fields.mTileSize).unwrap_or(0) <= 1 {
            return false;
        }
        let unit = resolve(first);
        unit != 0 && !crate::units::unit_calls::game::is_passable_by(other, complex_of(unit))
    }
}
