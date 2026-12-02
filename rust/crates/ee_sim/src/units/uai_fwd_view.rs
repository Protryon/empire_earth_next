//! EEUnitAI.cpp's hosts' statements that were one call of a unit, class or goal member whose inline body is one call
//! of a Rust entry point (the units' lane, round 17, fork B): the trigger host's (`ee_units_cls_cond_host`: the
//! conditions, the unit AI's statements, AIStep's calls) and the update and `ActionChanged` host's
//! (`ee_units_upd_read`, `ee_units_upd_act`) answered here with the entry point the member called, before the C++
//! host is asked; their cases left the switches. As the members: a `long` truncated, an `unsigned long`
//! zero-extended, a bool 0 or 1; the inline setters (`SetOpenFraction`, `SetHeight`) store when the value differs.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};
use std::ptr::null_mut;

use crate::units::actions::*;
use crate::units::ai::{EE_UNITS_AI_H_ACTION_CHANGED, EE_UNITS_AI_H_START_ACTION};
use crate::units::cls_condition::{EeUnitsCondIo, EE_UNITS_COND_DISTANCE_3D};
use crate::units::cu_body::EE_UNITS_CU_DO_START_ACTION;
use crate::units::cu_world::EE_UNITS_CU_DO_FIND_PASSENGER;
use crate::units::uai_cond::{
    EE_UNITS_UAI_CITIZEN_QUEUE_SIZE, EE_UNITS_UAI_CONVERT_ATTACK, EE_UNITS_UAI_FIND_PASSENGER,
    EE_UNITS_UAI_IS_LAND_BUILDING,
};
use crate::units::upd_entry::EeUnitsUpdateContext;
use crate::units::upd_split::*;
use crate::units::update::{EE_UNITS_UPD_REGENERATE_POWER, EE_UNITS_UPD_R_IS_PRIEST};
use crate::world::heads::{COMPLEX_UNIT_FIELDS, UNIT_FIELDS};
use crate::world::layout::layout;
use crate::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsUnitFields};

fn p(h: u64) -> *mut c_void {
    h as usize as *mut c_void
}

fn cx(unit: u64) -> *mut EeUnitsComplexUnitFields {
    (unit as usize + COMPLEX_UNIT_FIELDS) as *mut EeUnitsComplexUnitFields
}

/// `mUnitClass`
///
/// # Safety
/// A live unit.
pub(crate) unsafe fn class_of(unit: u64) -> u64 {
    // SAFETY: the caller's contract
    unsafe { (*((unit as usize + UNIT_FIELDS) as *const EeUnitsUnitFields)).mUnitClass as u64 }
}

/// `class->ActionChanged(unit)` (its inline body's one call)
///
/// # Safety
/// A live class and complex unit.
pub(crate) unsafe fn action_changed(class: u64, unit: u64) -> i64 {
    let w = crate::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED;
    // SAFETY: the caller's contract
    unsafe { crate::units::uck_kinds::game::ee_units_uck_call(w, p(class), p(unit), 0, 0, 0, 0.0) };
    0
}

/// `unit->StartAction(action)`
///
/// # Safety
/// A live complex unit.
pub(crate) unsafe fn start_action(unit: u64, action: i64) -> i64 {
    // SAFETY: the caller's contract
    unsafe {
        crate::units::cu_body::game::ee_units_cu_body(
            EE_UNITS_CU_DO_START_ACTION,
            p(unit),
            action as c_long as i64,
            0,
            0,
        )
    };
    0
}

/// `unit->FindPassenger(id)`
///
/// # Safety
/// A live complex unit.
pub(crate) unsafe fn find_passenger(unit: u64, id: c_ulong) -> i64 {
    // SAFETY: the caller's contract
    unsafe { crate::units::cu_body::game::ee_units_cu_body(EE_UNITS_CU_DO_FIND_PASSENGER, p(unit), id as i64, 0, 0) }
}

/// `unit->GetNextWaypointPoint(*point)`
///
/// # Safety
/// A live complex unit; `point` three writable floats.
pub(crate) unsafe fn next_waypoint_point(unit: u64, point: *mut f32) -> i64 {
    // SAFETY: the unit's waypoint list handle (its member's first word, never null)
    let list = unsafe { crate::units::uc_view::word(unit, layout().complex_waypoints) };
    let list = list as usize as *const crate::units::waypoints::EeUnitsWaypoints;
    // SAFETY: the live list
    i64::from(unsafe { crate::units::waypoints::ee_units_waypoints_start(list, point, null_mut()) })
}

/// `unit->DistanceSquared3D(point)`
///
/// # Safety
/// A live complex unit.
unsafe fn distance_3d(unit: u64, point: [f32; 3]) -> f32 {
    let w = crate::units::uc_rest::EE_UNITS_UC_DO_R_DISTANCE_3D;
    let [x, y, z] = point;
    // SAFETY: the caller's contract
    unsafe { crate::units::uc_rest::game::ee_units_uc_rest_f(w, null_mut(), p(unit), 0, x, y, z) }
}

/// The answer of the trigger host's statement `op` when its member's body is Rust (None: the C++ host's).
///
/// # Safety
/// As the host's: `a` the live complex unit, `b` a goal or object, `io` null or the operation's values.
pub(crate) unsafe fn cond_fwd(op: i32, a: u64, b: u64, c: i64, io: *mut EeUnitsCondIo) -> Option<i64> {
    // SAFETY: the host's contract: each statement calls the member's Rust body on live objects, as its C++ did
    unsafe {
        Some(match op {
            EE_UNITS_COND_DISTANCE_3D => {
                let io = io.as_mut()?;
                io.f = distance_3d(a, io.p);
                0
            }
            EE_UNITS_UAI_CONVERT_ATTACK => i64::from(crate::combat::goal_attack::ee_combat_attack_of(b).convert != 0),
            EE_UNITS_UAI_FIND_PASSENGER => find_passenger(a, c as c_ulong),
            EE_UNITS_AI_H_START_ACTION => start_action(a, c),
            EE_UNITS_AI_H_ACTION_CHANGED => action_changed(class_of(a), a),
            // units round 20 (fork C): the target's class's IsLandBuilding (uck_dispatch.rs); the record's queue
            EE_UNITS_UAI_IS_LAND_BUILDING => crate::units::cu_fwd_view::class_test(
                crate::units::cls_dispatch::EE_UNITS_BODY_IS_LAND_BUILDING,
                class_of(b),
            ),
            EE_UNITS_UAI_CITIZEN_QUEUE_SIZE => {
                (*((a as usize + COMPLEX_UNIT_FIELDS) as *const EeUnitsComplexUnitFields)).mCitizenBuildQueue.mCount
                    as i64
            }
            _ => return None,
        })
    }
}

/// The update host's read `code` of the context's class and unit when it is one Rust call (None: the C++ host's).
///
/// # Safety
/// `ctx` is a sequence's live `EEUpdateContext`.
pub(crate) unsafe fn upd_read_fwd(ctx: *mut c_void, code: i32) -> Option<i64> {
    let x = ctx as *mut EeUnitsUpdateContext;
    // SAFETY: the caller's contract
    let class = unsafe { (*x).mClass } as usize as u64;
    Some(match code {
        EE_UNITS_UPD_R_IS_PRIEST => {
            i64::from(crate::units::uc_is::ee_units_uc_is(class, crate::units::uc_is::EE_UNITS_UC_IS_PRIEST))
        }
        _ => return None,
    })
}

/// The update host's operation `code` of the context's class and unit when it is one Rust call (None: the C++
/// host's).
///
/// # Safety
/// `ctx` is a sequence's live `EEUpdateContext`; `a` the case's object or value.
pub(crate) unsafe fn upd_act_fwd(ctx: *mut c_void, code: i32, a: i64) -> Option<i64> {
    let x = ctx as *mut EeUnitsUpdateContext;
    // SAFETY: the caller's contract; each call is the C++ case's, on the same live objects
    unsafe {
        let (class, unit) = ((*x).mClass as usize as u64, (*x).mUnit as usize as u64);
        Some(match code {
            EE_UNITS_UPD_REGENERATE_POWER => {
                crate::units::cls_status_host::ee_units_st_power(class, unit);
                0
            }
            // `GetLastLinked(unit)->SetOpenFraction(a's float)`
            EE_UNITS_UPD_X_LINKED_OPEN_FRACTION => {
                let w = crate::units::uc_rest::EE_UNITS_UC_DO_R_LAST_LINKED;
                let linked =
                    crate::units::uc_rest::game::ee_units_uc_rest(w, p(class), null_mut(), unit, 0, 0, null_mut());
                if linked == 0 {
                    return None;
                }
                let v = f32::from_bits(a as u32);
                let c = cx(linked as u64);
                if (*c).mOpenFraction != v {
                    (*c).mOpenFraction = v;
                }
                0
            }
            EE_UNITS_UPD_X_ACTION_CHANGED_OF => action_changed(class_of(a as u64), a as u64),
            EE_UNITS_ACT_CLOAK_CHAIN => {
                crate::units::player_rest::game::ee_units_cloak_chain(unit, 1, true);
                0
            }
            EE_UNITS_ACT_MOVE_TO_TILE_CENTRE => {
                let w = crate::units::uc_create::EE_UNITS_UC_DO_MOVE_TO_TILE_CENTRE;
                let (f, m) = (std::ptr::null(), std::ptr::null());
                crate::units::uc_create::game::ee_units_uc_call(w, p(class), p(unit), 0, 0, 0, f, m);
                0
            }
            EE_UNITS_ACT_FLEE => {
                crate::units::cls_move_host::ee_units_mv_flee(class, unit);
                0
            }
            EE_UNITS_ACT_FIND_PATH => {
                crate::units::cls_move_host::ee_units_mv_find_path(class, unit);
                0
            }
            EE_UNITS_UPD_X_FIND_STORAGE => {
                crate::units::ucn_noted::ee_units_ucn_find_storage(class, unit, a != 0) as i64
            }
            EE_UNITS_UPD_X_EXITING_PASSENGER => find_passenger(unit, (*cx(unit)).mExitingUnitID as c_ulong),
            EE_UNITS_UPD_X_NEXT_WAYPOINT_POINT => next_waypoint_point(unit, a as usize as *mut f32),
            // `unit->SetHeight(class->GetHeightAt(unit, *a))`
            EE_UNITS_UPD_X_SET_HEIGHT_AT => {
                let q = *(a as usize as *const [f32; 3]);
                let h = crate::units::ucn_noted::ee_units_ucn_height_at(class, unit, q[0], q[1], q[2]);
                let c = cx(unit);
                if (*c).mHeight != h {
                    (*c).mHeight = h;
                }
                0
            }
            EE_UNITS_ACT_CLASS_ACTION_CHANGED => action_changed(class, unit),
            _ => return None,
        })
    }
}
