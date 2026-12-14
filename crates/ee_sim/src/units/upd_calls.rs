//! The update and `ActionChanged` hosts' operations that were one call of a Rust body (units round 15, fork D): each
//! was an `EEUpdateAct` case of EEUnitUpdate.cpp handing the context's class and unit to an `ee_units_*` export; the
//! host's table calls them here before the C++ host is asked (upd_entry.rs `act`). Each keeps the case's arguments
//! and its answer's conversion (`break`: 0).
#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::uc_rest::*;
use crate::units::ucx_transports::*;
use crate::units::upd_entry::EeUnitsUpdateContext;
use crate::units::upd_split::*;
use std::ffi::c_void;

/// The operation `code` of the context's class and unit when it is one Rust call (None: the C++ host's).
pub(crate) fn upd_call(x: &mut EeUnitsUpdateContext, code: i32, a: i64, b: i64) -> Option<i64> {
    use crate::units::uca_air::game::landable_op_call;
    let (class, unit) = (x.mClass as *mut c_void, x.mUnit as *mut c_void);
    let (ch, uh) = (x.mClass as usize as u64, x.mUnit as usize as u64);
    Some(match code {
        EE_UNITS_UPD_X_NEAREST_TARGET_BUILDING => {
            crate::units::ucn_noted::ee_units_ucn_nearest_target_building(ch, a as u64) as i64
        }
        EE_UNITS_UPD_X_AIR_ANIMAL_DEATH_ROLL => {
            crate::units::uca_air::air_animal_death_roll(&mut crate::units::uca_air::game::GameA::default(), ch, uh);
            0
        }
        EE_UNITS_UPD_X_LANDABLE => {
            let mut slot = x.mAirport as usize as u64;
            let r = landable_op_call((ch, uh), a as i32, b, &mut slot);
            x.mAirport = std::ptr::with_exposed_provenance_mut(slot as usize);
            r
        }
        EE_UNITS_UPD_X_HELICOPTER_PATH => {
            crate::units::uca_air::helicopter_path(&mut crate::units::uca_air::game::GameA::default(), ch, uh);
            0
        }
        EE_UNITS_UPD_X_SPACESHIP_HOLDING => {
            crate::units::uca_air::spaceship_holding(&mut crate::units::uca_air::game::GameA::default(), ch, uh);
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
        EE_UNITS_UPD_X_AIRPLANE_HOLDING => {
            crate::units::cls_carrier_host::ee_units_cr_holding_pattern(ch, uh);
            0
        }
        // units round 20 (fork C): the owner's members (player_kind.rs, group_host.rs) and the unit's Kill
        _ => return None,
    })
}
