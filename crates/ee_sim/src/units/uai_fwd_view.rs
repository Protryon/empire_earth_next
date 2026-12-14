//! Native unit AI operations shared with typed action and update handlers.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::rust_goal::GoalAction;
use ee_base::math::types::GeTransformation;
use std::ffi::c_void;

pub(crate) fn p(h: u64) -> *mut c_void {
    std::ptr::with_exposed_provenance_mut(h as usize)
}

/// `mUnitClass`
pub(crate) fn class_of(unit: u64) -> u64 {
    crate::units::rec::unit_class_handle(unit)
}

/// `class->ActionChanged(unit)` (its inline body's one call)
pub(crate) fn action_changed(class: u64, unit: u64) -> i64 {
    crate::units::uck_kinds::game::call(
        crate::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED,
        [class, unit, 0],
        [0, 0],
        0.0,
    );
    0
}

/// `unit->StartAction(action)`
pub(crate) fn start_action(unit: u64, action: i64) -> i64 {
    crate::units::cu_body::start_action(&mut crate::units::cu_body::game::Game::default(), unit, action as i32 as i64);
    0
}

/// `unit->FindPassenger(id)`
pub(crate) fn find_passenger(unit: u64, id: u32) -> i64 {
    crate::units::cu_world::find_passenger(&mut crate::units::cu_body::game::Game::default(), unit, id as i64) as i64
}

/// `unit->GetNextWaypointPoint(*point)`
pub(crate) fn next_waypoint_point(unit: u64, point: &mut [f32; 3]) -> i64 {
    match crate::units::waypoints::with_list(unit, |l| l.path_start()).flatten() {
        Some((p, _)) => {
            *point = p;
            0
        }
        None => i64::from(crate::units::waypoints::EE_UNITS_WAYPOINTS_NONE),
    }
}

/// `unit->DistanceSquared3D(point)`
pub(super) fn distance_3d(unit: u64, point: [f32; 3]) -> f32 {
    crate::units::uc_rest::game::distance_3d(unit, point)
}

/// `player->NoticeForeignUnit(unit)`: a player meets another when it first sees a unit of a non-gaia player.
pub(crate) fn notice_foreign(player: u64, unit: u64) {
    let owner = crate::units::cu_fwd_view::owner(unit);
    let non_gaia = crate::units::rec::with_player(owner, |p| p.id() != 0).unwrap_or(false);
    if non_gaia {
        crate::units::rec::with_player_mut(player, |p| {
            if p.saved.mCombatState == 0 {
                p.saved.mCombatState = 1;
            }
        });
    }
}

/// `EEDamageFactor(row, column)`
pub(super) fn damage_factor(row: i32, column: i32) -> f32 {
    crate::combat::damage_table::ee_combat_damage_factor(row, column)
}

/// `goal` when it is a goal of `kind` (the C++ `EERustGoalCast`), else 0
pub(crate) fn goal_of_kind(goal: usize, kind: u8) -> usize {
    if goal != 0 && crate::units::goal_obj::goal_kind_at(goal) == kind {
        goal
    } else {
        0
    }
}

/// `EEUGRust::NewAttackUnit(attacker, target, arg, false)`
pub(crate) fn new_attack(attacker: u64, target: u64, arg: bool) -> usize {
    crate::units::goal_calls::attack(arg, attacker, target, false) as usize
}

/// The internal transform and bounding box come from one model frame.
pub(super) fn sunk_top_z(unit: u64) -> f32 {
    use crate::units::host_fwd::{unit_frame, unit_pm_model, unit_position, unit_scale, unit_transform};

    let position = unit_position(unit);
    let model = unit_pm_model(unit);
    let frame = unit_frame(unit);
    let snapshot = crate::world::game_hooks::shared().models.frame(model, frame);
    let location = GeTransformation { m: unit_transform(unit) };
    let transform =
        crate::units::cls_condition::sunk_transform(position, location, snapshot.internal, unit_scale(unit));
    snapshot.bounds.transform(&transform).top_right_back.z
}

/// `herd->GetAnimal()`'s fields copied by value from the animal table.
pub(super) fn herd_animal_fields(herd: u64) -> ee_data::tables::EeDataAnimalFields {
    let animal = crate::astar::objects::with_herd_fields(herd, |f| f.mAnimal).unwrap_or(0);
    ee_data::db_tables::animals().fields(animal).unwrap_or_default()
}

/// `unit->mGoalState->Call(op, unit)` (`Work`, `Step`, the face-yaw call)
pub(crate) fn goal_state_call(unit: u64, op: GoalAction) -> i64 {
    use crate::units::goal_obj::GoalCall;
    let call = crate::units::host_fwd::with_world_unit(unit, |world, u| {
        let goal = u.complex.mGoalState;
        GoalCall::from_record(goal.map_or(0, crate::ids::GoalId::to_raw), op, goal.and_then(|id| world.goals().get(id)))
    })
    .unwrap_or_else(|| GoalCall::from_record(0, op, None));
    call.invoke((unit, 0))
}
