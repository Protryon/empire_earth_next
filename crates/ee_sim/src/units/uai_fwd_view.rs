//! Native unit AI operations shared with typed action and update handlers.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::rust_goal::GoalAction;
use ee_base::math::types::GeTransformation;
use std::ffi::c_void;

use crate::units::ai::{EE_UNITS_AI_H_ACTION_CHANGED, EE_UNITS_AI_H_START_ACTION};
use crate::units::cls_condition::{
    EeUnitsCondIo, EE_UNITS_COND_CAN_BE_ATTACKED, EE_UNITS_COND_CAN_CONVERT, EE_UNITS_COND_DAMAGE_FACTOR,
    EE_UNITS_COND_DISTANCE_3D, EE_UNITS_COND_ENEMY_IN_RANGE, EE_UNITS_COND_HIT_DISTANCE, EE_UNITS_COND_MAX_VELOCITY,
};

use crate::units::rec::with_unit;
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
fn distance_3d(unit: u64, point: [f32; 3]) -> f32 {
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
fn damage_factor(row: i32, column: i32) -> f32 {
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
fn sunk_top_z(unit: u64) -> f32 {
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

/// The answer of the trigger host's statement `op` when its member's body is Rust (None: the host's).
pub(crate) fn cond_fwd(op: i32, a: u64, b: u64, c: i64, d: i64, mut io: Option<&mut EeUnitsCondIo>) -> Option<i64> {
    Some(match op {
        EE_UNITS_COND_DISTANCE_3D => {
            let io = io.as_mut()?;
            io.f = distance_3d(a, io.p);
            0
        }
        crate::units::cls_condition::EE_UNITS_COND_MOVE_FREELY => {
            i64::from(crate::combat::cg_context::moves_freely(a)?)
        }
        crate::units::cls_condition::EE_UNITS_COND_CONVERSION_COST => crate::units::uc_host_fwd::conversion_cost(a),
        EE_UNITS_AI_H_START_ACTION => start_action(a, c),
        EE_UNITS_AI_H_ACTION_CHANGED => action_changed(class_of(a), a),
        EE_UNITS_COND_CAN_BE_ATTACKED => {
            i64::from(crate::units::host_fwd::with_class(b, |c| !c.fields.mIsFlare).unwrap_or(false))
        }
        EE_UNITS_COND_DAMAGE_FACTOR => {
            io.as_mut()?.f = damage_factor(c as i32 as i32, d as i32 as i32);
            0
        }
        EE_UNITS_COND_HIT_DISTANCE => {
            io.as_mut()?.f = crate::combat::cg_query::cgq_hit_distance_squared(a, b, -10000.0, -10000.0);
            0
        }
        EE_UNITS_COND_ENEMY_IN_RANGE => i64::from(crate::combat::cg_query::cgq_is_enemy_within_range(a)),
        EE_UNITS_COND_MAX_VELOCITY => {
            io.as_mut()?.f =
                crate::units::pm_flight::unit_rate(a, crate::units::pm_flight::EE_UNITS_PM_RATE_MAX_VELOCITY);
            0
        }
        EE_UNITS_COND_CAN_CONVERT => i64::from(crate::units::ucp_people::game::conversion(a, b).0),
        crate::units::cls_condition::EE_UNITS_COND_FRAME_COUNT => {
            let model = crate::units::host_fwd::unit_model(a);
            let anim = with_unit(a, |u| u.complex.mAnimation as usize).unwrap_or(0);
            crate::units::rec::with_graphic_fields(model, |g| g.mFrameCounts[anim] as i64).unwrap_or(0)
        }
        crate::units::cls_condition::EE_UNITS_COND_SUNK_TOP_Z => {
            io?.f = sunk_top_z(a);
            0
        }
        _ => return None,
    })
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
