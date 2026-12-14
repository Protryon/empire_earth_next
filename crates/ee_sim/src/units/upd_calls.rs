//! The update and `ActionChanged` hosts' operations that were one call of a Rust body (units round 15, fork D): each
//! was an `EEUpdateAct` case of EEUnitUpdate.cpp handing the context's class and unit to an `ee_units_*` export; the
//! host's table calls them here before the C++ host is asked (upd_entry.rs `act`). Each keeps the case's arguments
//! and its answer's conversion (`break`: 0).
#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::actions::*;
use crate::units::cls_dispatch::*;
use crate::units::uc_create::*;
use crate::units::uc_rest::*;
use crate::units::uca_air::*;
use crate::units::ucb_release::*;
use crate::units::ucx_transports::*;
use crate::units::upd_entry::EeUnitsUpdateContext;
use crate::units::upd_split::*;
use std::ffi::c_void;

/// The operation `code` of the context's class and unit when it is one Rust call (None: the C++ host's).
pub(crate) fn upd_call(x: &mut EeUnitsUpdateContext, code: i32, a: i64, b: i64) -> Option<i64> {
    use crate::units::uc_create::game::call as uc;
    use crate::units::uca_air::game::{call as uca, landable_op_call};
    use crate::units::ucb_release::game::ee_units_ucb_call as ucb;
    let (class, unit) = (x.mClass as *mut c_void, x.mUnit as *mut c_void);
    let (ch, uh) = (x.mClass as usize as u64, x.mUnit as usize as u64);
    Some(match code {
        EE_UNITS_ACT_UNIT_DIED => {
            uc(EE_UNITS_UC_DO_UNIT_DIED, [ch, uh, 0], [0, 0], None, None);
            0
        }
        EE_UNITS_ACT_FIND_SAFE_LOCATION => {
            uc(EE_UNITS_UC_DO_FIND_SAFE_LOCATION, [ch, uh, 0], [0, 0], None, None);
            0
        }
        EE_UNITS_ACT_RELEASE_UNIT => {
            ucb(EE_UNITS_UCB_DO_RELEASE_UNIT, [ch, uh, 0], [0, 0], None);
            0
        }
        EE_UNITS_ACT_ATTACKED => {
            crate::units::ucn_noted::ee_units_ucn_attacked(ch, uh);
            0
        }
        EE_UNITS_ACT_FLEE_ATTACKER => {
            crate::units::cls_move_host::ee_units_mv_flee_attacker(ch, uh);
            0
        }
        EE_UNITS_ACT_PATH_TO_GOAL => {
            crate::units::cls_move_host::ee_units_mv_path_to_goal(ch, uh);
            0
        }
        EE_UNITS_ACT_CALL_PARATROOP_PLANE => {
            crate::units::uck_dispatch::game::run_dispatch(
                EE_UNITS_BODY_CALL_PARATROOP_PLANE,
                (ch, uh),
                (0, 0, 0),
                None,
            );
            0
        }
        EE_UNITS_UPD_X_NEAREST_TARGET_BUILDING => {
            crate::units::ucn_noted::ee_units_ucn_nearest_target_building(ch, a as u64) as i64
        }
        EE_UNITS_ACT_RETURN_TO_AIRPORT => {
            uca(EE_UNITS_UCA_DO_AIR_ANIMAL_RETURN, [ch, uh], 0);
            0
        }
        EE_UNITS_UPD_X_AIR_ANIMAL_DEATH_ROLL => {
            uca(EE_UNITS_UCA_DO_AIR_ANIMAL_DEATH_ROLL, [ch, uh], 0);
            0
        }
        EE_UNITS_UPD_X_LANDABLE => {
            let mut slot = x.mAirport as usize as u64;
            let r = landable_op_call((ch, uh), a as i32, b, &mut slot);
            x.mAirport = std::ptr::with_exposed_provenance_mut(slot as usize);
            r
        }
        EE_UNITS_UPD_X_HELICOPTER_PATH => {
            uca(EE_UNITS_UCA_DO_HELICOPTER_PATH, [ch, uh], 0);
            0
        }
        EE_UNITS_ACT_AIR_ANIMAL_PATH => {
            uca(EE_UNITS_UCA_DO_AIR_ANIMAL_PATH, [ch, uh], 0);
            0
        }
        EE_UNITS_UPD_X_SPACESHIP_HOLDING => {
            uca(EE_UNITS_UCA_DO_SPACESHIP_HOLDING, [ch, uh], 0);
            0
        }
        EE_UNITS_ACT_FLY_OFF_MAP => {
            crate::units::uca_air::game::depart(ch, uh);
            0
        }
        EE_UNITS_UPD_X_HELICOPTER_TRANSPORT_PATH => {
            crate::units::ucx_transports::game::ee_units_ucx_call(
                EE_UNITS_UCX_DO_HELICOPTER_PATH,
                class,
                unit,
                0,
                0,
                0,
            );
            0
        }
        EE_UNITS_UPD_X_HELICOPTER_PRIEST_PATH => {
            crate::units::uc_rest::game::call(EE_UNITS_UC_DO_R_HELICOPTER_PRIEST_PATH, (ch, uh), (0, 0, 0));
            0
        }
        EE_UNITS_ACT_CIRCLE_SIDE => {
            crate::units::cls_carrier_host::ee_units_cr_circle_side(uh);
            0
        }
        EE_UNITS_UPD_X_AIRPLANE_HOLDING => {
            crate::units::cls_carrier_host::ee_units_cr_holding_pattern(ch, uh);
            0
        }
        // units round 20 (fork C): the owner's members (player_kind.rs, group_host.rs) and the unit's Kill
        EE_UNITS_ACT_UNIT_GOAL_DONE => {
            crate::units::player_kind::unit_goal_done(crate::units::cu_fwd_view::owner(uh), uh);
            0
        }
        EE_UNITS_ACT_DESELECT => {
            crate::units::group_host::selection_call(
                crate::units::cu_fwd_view::owner(uh),
                7,
                (uh, 0),
                &[],
                (false, false),
            );
            0
        }
        EE_UNITS_ACT_KILL => {
            use crate::units::unit_calls::{game::ee_units_unit_call, EE_UNITS_VC_KILL};
            ee_units_unit_call(EE_UNITS_VC_KILL, unit, i64::from(a != 0), 0, 0, 0);
            0
        }
        _ => return None,
    })
}
