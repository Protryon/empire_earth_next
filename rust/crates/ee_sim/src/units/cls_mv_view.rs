//! The class bodies' plain statements of `EEUnitClassMoveOp` (EEUnitClass.cpp; the units' lane, round 13): each
//! `EE_UNITS_CLS_MV_*`, `_CR_*`, `_LV_*`, `_ST_*` and `_R_*` statement that reads or stores one member of a Rust
//! record or layout entry (the unit's, its goal's, its player's air traffic, its tile's, the world's), or calls a
//! Rust function, answered over the world views before [`ClsGame::call`](super::cls_host::ClsGame) asks the C++
//! host; their cases left the C++ switch. `a` is the unit, `b` an object (a goal, a unit, a tile).

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::cls_carrier_host::*;
use crate::units::cls_host::*;
use crate::units::cls_level_host::*;
use crate::units::cls_move_host::*;
use crate::units::cls_status_host::*;
use crate::units::uc_view::air_traffic;
use crate::world::layout::layout;
use crate::world::unit_fields::EeUnitsComplexUnitFields;
use crate::world::view::{UnitView, WorldRead, WorldView};
use crate::world_field;
use std::os::raw::c_long;

/// `kResourceWood`
const RESOURCE_WOOD: u64 = 3;

/// The statement `op` when it is a plain one; None for the C++ host's.
pub(crate) fn cls_mv_view(op: i32, a: u64, b: u64, c: i64, d: i64, io: &mut EeUnitsClsIo) -> Option<i64> {
    if let Some(v) = calls(op, a, b, c, d, io) {
        return Some(v);
    }
    // SAFETY: the class bodies run inside the C++ caller's hold of the world; their handles are live
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above (`a` a complex unit)
    let u = || unsafe { UnitView::of(&t, a) };
    // SAFETY: as above (`b` a unit)
    let o = || unsafe { UnitView::of(&t, b) };
    // the unit's record, for a store
    let cx = || Some(u()?.complex().ptr() as *mut EeUnitsComplexUnitFields);
    let point = |p: [f32; 3]| ee_base::math::types::Ge3DPoint { x: p[0], y: p[1], z: p[2] };
    Some(match op {
        // units round 17 (fork A): the math members are the record's
        // SAFETY: the unit's member
        EE_UNITS_CLS_MV_CONTACT_DIFFERS => i64::from(unsafe { (*cx()?).mInitialContactLocation } != point(io.p)),
        EE_UNITS_CLS_MV_INITIAL_CONTACT => {
            // SAFETY: the unit's member
            unsafe { (*cx()?).mInitialContactLocation = point(io.p) };
            0
        }
        EE_UNITS_CLS_CR_SET_ORIENTATION => {
            let o = ee_base::math::types::GeOrientation { yaw: io.p[0], pitch: io.p[1], roll: io.p[2] };
            // SAFETY: the unit's member
            unsafe { (*cx()?).mOrientation = o };
            0
        }
        EE_UNITS_CLS_MV_GOAL | EE_UNITS_CLS_CR_GOAL => u()?.goal_handle() as i64,
        EE_UNITS_CLS_MV_ACTIVE_GOAL => u()?.active_goal_handle() as i64,
        EE_UNITS_CLS_MV_BLOCKING_UNIT => world_field!(u()?.complex(), mBlockingUnit) as usize as i64,
        EE_UNITS_CLS_MV_LAST_ATTACKER => u()?.last_attacker_handle() as i64,
        EE_UNITS_CLS_MV_CLEAR_LAST_ATTACKER => {
            let p = u()?.complex().ptr() as *mut EeUnitsComplexUnitFields;
            // SAFETY: the unit's member
            unsafe { (*p).mLastAttacker = std::ptr::null_mut() };
            0
        }
        // a goal is its Rust record at offset 0 (goal_obj.rs)
        EE_UNITS_CLS_MV_GOAL_FLAG | EE_UNITS_CLS_MV_GOAL_B1D => {
            let g = b as usize as *const crate::units::goal_obj::EeUnitsGoalBase;
            // SAFETY: the live goal's flag byte
            let at = unsafe {
                if op == EE_UNITS_CLS_MV_GOAL_FLAG {
                    std::ptr::addr_of!((*g).b1c)
                } else {
                    std::ptr::addr_of!((*g).b1d)
                }
            };
            // SAFETY: as above
            i64::from(unsafe { crate::world::unit_fields::bool_byte(at) })
        }
        EE_UNITS_CLS_MV_PATH_ATTEMPTS => {
            let g = b as usize as *mut crate::units::goal_obj::EeUnitsGoalBase;
            // SAFETY: the live goal's member
            unsafe { (*g).path_attempts = (*g).path_attempts.wrapping_add(c as c_long) };
            0
        }
        EE_UNITS_CLS_MV_GOAL_KIND => {
            if b == 0 {
                return None;
            }
            // SAFETY: a live goal's kind byte
            i64::from(unsafe { crate::units::goal_obj::goal_kind_at(b as usize) })
        }
        EE_UNITS_CLS_MV_RESOURCE_IS_WOOD => i64::from(o()?.resource_type() == RESOURCE_WOOD),
        EE_UNITS_CLS_CR_HAS_AIR_TRAFFIC => i64::from(air_traffic(&u()?)? != 0),
        EE_UNITS_CLS_R_ATC => air_traffic(&u()?)? as i64,
        EE_UNITS_CLS_CR_ATC_SLOTS => {
            let atc = air_traffic(&u()?)?;
            // SAFETY: the player's live air traffic state
            unsafe { crate::units::atc::ee_units_atc_slot_count(atc as usize as *const _) as u64 as i64 }
        }
        EE_UNITS_CLS_ST_CINEMATIC_INTERVAL => i64::from(WorldView::global(&t)?.in_cinematic()),
        EE_UNITS_CLS_ST_CLOAKED_ENEMY => {
            let w = WorldView::global(&t)?;
            let current = w.player(w.current_player_index() as usize).map_or(0, |p| p.handle());
            i64::from(crate::units::uu_ffi::ee_units_uu_cloaked_enemy(a, current))
        }
        EE_UNITS_CLS_R_HIT_POINTS_OF => o()?.hit_points(),
        EE_UNITS_CLS_R_COMPLEX_OF => o()?.complex_unit_handle() as i64,
        EE_UNITS_CLS_R_LOCATION_OF => {
            io.p = o()?.location();
            0
        }
        EE_UNITS_CLS_R_TILE_CENTER_OF => {
            let o = o()?;
            let (x, y) = o.tile_xy();
            io.p = [x as c_long as f32 + 0.5, y as c_long as f32 + 0.5, o.tile()?.height()];
            0
        }
        EE_UNITS_CLS_LV_SET_TILE_HEIGHT => {
            if a == 0 {
                return None;
            }
            // SAFETY: the map tile `a`'s height member
            unsafe { std::ptr::write((a as usize + layout().tile_height as usize) as *mut f32, io.f) };
            0
        }
        _ => return None,
    })
}

/// The statements that were one call of a unit or class member whose inline body (ee/EEUnit.h) is one call of a
/// Rust entry point: the entry point called with the arguments the member passed on (`a` the unit, `b` the other
/// unit, the class or the goal).
fn calls(op: i32, a: u64, b: u64, c: i64, d: i64, io: &mut EeUnitsClsIo) -> Option<i64> {
    use crate::units::cu_body::game::ee_units_cu_body;
    use crate::units::cu_body::*;
    use crate::units::cu_misc::*;
    use crate::units::cu_small::game::ee_units_cu_small;
    use crate::units::cu_small::*;
    use crate::units::cu_world::*;
    use crate::units::u12a_small::game::ee_units_cu_tiny;
    use crate::units::u12a_small::*;
    use crate::units::uca_air::game::ee_units_uca_call;
    use crate::units::uca_air::*;
    use crate::units::uck_kinds::game::ee_units_uck_call;
    use crate::units::uck_kinds::*;
    use std::os::raw::c_void;
    let (u, o) = (a as usize as *mut c_void, b as usize as *mut c_void);
    // SAFETY: the Rust entry points the C++ members called, with the live unit and objects the body handed over,
    // as the members passed them on
    unsafe {
        match op {
            // units round 18: the bounded path tiles are a Rust-owned array of the unit's record
            EE_UNITS_CLS_MV_BOUNDED | EE_UNITS_CLS_MV_PUSH_BOUNDED => {
                use crate::world::unit_arrays::RawArray;
                let tiles = &mut (*((a as usize + crate::world::heads::COMPLEX_UNIT_FIELDS)
                    as *mut EeUnitsComplexUnitFields))
                    .mBoundedPathTiles;
                if op == EE_UNITS_CLS_MV_BOUNDED {
                    tiles.clear();
                } else {
                    tiles.push(crate::world::unit_fields::EeUnitsTilePoint { mX: io.a as c_long, mY: io.b as c_long });
                }
            }
            EE_UNITS_CLS_MV_IGNORE_TARGET => {
                ee_units_cu_small(EE_UNITS_CU_S_DO_IGNORE_TARGET, u, o, 0);
            }
            EE_UNITS_CLS_MV_SET_BLOCKING => {
                ee_units_cu_body(EE_UNITS_CU_DO_SET_BLOCKING_UNIT, u, b as i64, 0, 0);
            }
            EE_UNITS_CLS_MV_SET_VELOCITY => {
                // SAFETY: the live unit (its two records, as the member passed them)
                let t = WorldRead::begin();
                let v = UnitView::of(&t, a)?;
                crate::units::cu_inline::ee_units_cu_set_velocity(v.fields().ptr(), v.complex().ptr() as *mut _, io.f);
            }
            EE_UNITS_CLS_MV_START_ACTION => {
                ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, u, c as c_long as i64, 0, 0);
            }
            EE_UNITS_CLS_MV_ACTION_CHANGED => {
                ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, o, u, 0, 0, 0, 0.0);
            }
            EE_UNITS_CLS_MV_UPDATE_WATER_STATE => {
                ee_units_cu_body(EE_UNITS_CU_DO_UPDATE_WATER_STATE, u, 1, 0, 0);
            }
            EE_UNITS_CLS_CR_ROUTE_DOCK => crate::units::ucn_noted::ee_units_ucn_route_dock_waypoint(b, a),
            EE_UNITS_CLS_CR_CLEAR_GOAL_QUEUE => {
                ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, u, 0, 0, 0);
            }
            EE_UNITS_CLS_CR_SET_GOAL => crate::units::goals::ee_units_unit_set_goal(a, b, false, 0),
            EE_UNITS_CLS_R_SET_GOAL_KEEP => crate::units::goals::ee_units_unit_set_goal(a, b, c != 0, 0),
            EE_UNITS_CLS_CR_KILL => {
                ee_units_cu_body(EE_UNITS_CU_DO_KILL, u, 1, 0, 0);
            }
            EE_UNITS_CLS_CR_HOME_FIRST_SLOT => {
                let t = WorldRead::begin();
                let atc = air_traffic(&UnitView::of(&t, a)?)?;
                drop(t);
                let airport = crate::units::atc::ee_units_atc_slot_airport(atc as usize as *const _, 0);
                ee_units_cu_body(EE_UNITS_CU_DO_SET_HOME_BASE, u, airport as usize as i64, 0, 0);
            }
            EE_UNITS_CLS_LV_LINK_PART => {
                ee_units_cu_body(EE_UNITS_CU_DO_LINK_PART, u, b as i64, 0, 0);
            }
            EE_UNITS_CLS_ST_CHAIN => crate::units::player_rest::game::ee_units_cloak_chain(a, 0, d != 0),
            EE_UNITS_CLS_ST_CLOAKED_CHAIN => crate::units::player_rest::game::ee_units_cloak_chain(a, 1, d != 0),
            EE_UNITS_CLS_ST_OPACITY_CHAIN => {
                let mut value = io.f;
                ee_units_uca_call(EE_UNITS_UCA_DO_OPACITY_CHAIN, std::ptr::null_mut(), u, 0, 0, 0, &mut value);
            }
            EE_UNITS_CLS_ST_CLOAK_DETECTION => ee_units_st_cloak_detection(b, a),
            EE_UNITS_CLS_ST_HAS_AREA_CLOAK => {
                let has = ee_units_cu_tiny(EE_UNITS_CU_T_DO_HAS_EFFECT, u, std::ptr::null(), 8, 0, 0.0, 0.0, 0.0);
                return Some(i64::from(has != 0));
            }
            _ => return None,
        }
    }
    Some(0)
}
