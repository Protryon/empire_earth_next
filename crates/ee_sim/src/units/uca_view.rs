//! The air classes' host's statements answered over the world views (the units' lane, round 14):
//! EEUnitClassAir.cpp's reads and stores of plain members, its closest tile and the carrier's fighters (their technology ids passed in `c`). Asked by
//! [`kind_view`](super::uc_kind_view::kind_view) for the air kind after its plain reads.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::rec::{unit_view, with_unit_mut};
use crate::units::uc_view::Ctx;
use crate::units::uca_air::*;

fn set_f(f: &mut [f32; 4], v: f32) -> i64 {
    f[0] = v;
    0
}

/// The air kind's statement `op` when it is one of these.
pub(crate) fn air_view(x: &Ctx<'_>, op: i32, b: i64, _c: i64, f: &mut [f32; 4]) -> Option<i64> {
    let u = || x.u();
    Some(match op {
        EE_UNITS_UCA_HAS_PROJECTILE => i64::from(u()?.class()?.links().mProjectileClass.is_some()),
        EE_UNITS_UCA_LOCATION_OF => {
            let at = x.o()?.location();
            f[..3].copy_from_slice(&at);
            0
        }
        EE_UNITS_UCA_CRUISE => set_f(f, x.cls()?.unit_class().fields.mCruiseAltitude),
        EE_UNITS_UCA_CLOSEST_TILE => crate::terrain::ground::closest_tile([f[0], f[1], f[2]]).0 as i64,
        EE_UNITS_UCA_RANGE => set_f(f, u()?.stats()?.range()),
        EE_UNITS_UCA_LAUNCH_SPEED => set_f(f, u()?.stats()?.upgrade().fields.mLaunchSpeed),
        EE_UNITS_UCA_AREA_EFFECT => set_f(f, u()?.stats()?.upgrade().fields.mAreaEffect),
        EE_UNITS_UCA_TILE_HEIGHT => set_f(f, u()?.tile()?.height()),
        EE_UNITS_UCA_HOME_FACING => {
            let home = unit_view(x.t, u()?.home_base_handle())?;
            i64::from(home.complex_fields().mFacing)
        }
        EE_UNITS_UCA_TARGETS_ENEMIES => {
            let b = crate::world::unit_fields::behavior_fields(u()?.behavior_id())?;
            i64::from(b.mCanTargetEnemies)
        }
        _ => {
            // Resolve source class and stats before borrowing the destination.
            enum Edit {
                Commandable(bool),
                Height(f32),
                FlightTime(i32),
                Ammunition(u32),
            }
            let (unit, edit) = match op {
                EE_UNITS_UCA_SET_COMMANDABLE => (x.unit, Edit::Commandable(b != 0)),
                EE_UNITS_UCA_SET_HEIGHT => (x.unit, Edit::Height(f[0])),
                EE_UNITS_UCA_SET_STATS_FLIGHT_TIME => {
                    (x.unit, Edit::FlightTime(u()?.stats()?.upgrade().fields.mFlightTime))
                }
                EE_UNITS_UCA_SET_AMMUNITION => {
                    (x.unit, Edit::Ammunition(x.cls()?.unit_class().fields.mAmmunition as u32))
                }
                EE_UNITS_UCA_SET_FLIGHT_TIME_OF => (x.a, Edit::FlightTime(b as i32)),
                _ => return None,
            };
            with_unit_mut(unit, |u| match edit {
                Edit::Commandable(v) => u.complex.mIsCommandable = v,
                Edit::Height(v) => u.complex.mHeight = v,
                Edit::FlightTime(v) => u.complex.mFlightTime = v,
                Edit::Ammunition(v) => u.complex.mAmmunition = v,
            })?;
            0
        }
    })
}
