//! The unit utilities' hosts' record statements answered in Rust (LLE/UI round 6, the records pass's phase 1): the
//! cases of `ee_units_sr_host`, `ee_units_lf_host`, `ee_units_ub_host`, `ee_units_uu_host_world`, `_world_f` and
//! `_spot` (User Interface Thread/EEFOFindNewTargetNearOldTarget.cpp) that only read or write a field of a unit's,
//! a complex unit's, a class's or an upgrade's Rust record (or the unit's player pointer) read the record in place
//! here, before the C++ is asked. None: the C++ answers. Each case is the C++ statement it replaced, with its casts.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64
#![cfg_attr(test, allow(dead_code))] // the hooks are the game hosts' (not(test))

use std::os::raw::c_long;

use crate::world::layout::layout;
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use crate::world::unit_class_fields::EeUnitsUnitClassFields;
use crate::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};

/// The record at `object + offset`.
fn rec<'a, T>(object: usize, offset: u64) -> &'a mut T {
    // SAFETY: a live object's record (the C++ statement dereferenced the object; the handles are its pointers)
    unsafe { &mut *((object + offset as usize) as *mut T) }
}

/// A unit's `EEUnit` record (`u` an `EEUnit*` or `EEComplexUnit*`).
fn uf<'a>(u: usize) -> &'a mut EeUnitsUnitFields {
    rec(u, layout().unit_fields)
}

/// A unit's `RTSUnit` record.
fn rf<'a>(u: usize) -> &'a mut EeUnitsRtsUnitFields {
    rec(u, layout().rts_unit_fields)
}

/// A complex unit's record.
fn cf<'a>(cx: usize) -> &'a mut EeUnitsComplexUnitFields {
    rec(cx, layout().complex_unit_fields)
}

/// A unit class's record (`c` an `EEUnitClass*`).
fn kf<'a>(c: usize) -> &'a mut EeUnitsUnitClassFields {
    rec(c, layout().unit_class_fields)
}

/// An upgrade's record (`s` an `EEUnitClassUpgrade*`).
fn sf<'a>(s: usize) -> &'a mut EeUnitsUnitClassUpgradeFields {
    rec(s, layout().stats_fields)
}

/// `unit->mUnitClass`'s record.
fn class<'a>(u: usize) -> &'a mut EeUnitsUnitClassFields {
    kf(uf(u).mUnitClass as usize)
}

/// `unit->mStats`'s record.
fn stats<'a>(u: usize) -> &'a mut EeUnitsUnitClassUpgradeFields {
    sf(uf(u).mStats as usize)
}

/// `unit->mPlayer`.
fn player(u: usize) -> usize {
    // SAFETY: a live unit's pointer member
    unsafe { *((u + layout().unit_player as usize) as *const usize) }
}

/// `unit->mComplexUnit`.
fn complex(u: usize) -> usize {
    uf(u).mComplexUnit as usize
}

/// `ee_units_sr_host`'s record cases (`unit` the searching complex unit, `a` the other object).
pub(crate) fn sr(op: i32, unit: u64, a: u64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::uu_search::{EE_UNITS_SR_CLASS, EE_UNITS_SR_COMPLEX, EE_UNITS_SR_DISABLED, EE_UNITS_SR_GOAL_STATE, EE_UNITS_SR_HIT_POINTS, EE_UNITS_SR_LAUNCHER, EE_UNITS_SR_MELEE, EE_UNITS_SR_MIN_RANGE, EE_UNITS_SR_OVER_WALLS, EE_UNITS_SR_SAME_PLAYER, EE_UNITS_SR_SHOOTS_HIGH, EE_UNITS_SR_TILE_X, EE_UNITS_SR_TILE_Y, EE_UNITS_SR_UNIT_ID};
    let (u, a) = (unit as usize, a as usize);
    Some(match op {
        EE_UNITS_SR_SAME_PLAYER => i64::from(player(a) == player(u)),
        EE_UNITS_SR_HIT_POINTS => uf(a).mHitPoints as i64,
        EE_UNITS_SR_DISABLED => i64::from(cf(a).mIsDisabled),
        EE_UNITS_SR_CLASS => uf(a).mUnitClass as usize as i64,
        EE_UNITS_SR_LAUNCHER => i64::from(!cf(a).mLauncherClass.is_null()),
        EE_UNITS_SR_GOAL_STATE => cf(a).mGoalState as usize as i64,
        EE_UNITS_SR_COMPLEX => complex(a) as i64,
        EE_UNITS_SR_UNIT_ID => rf(a).mUnitID as i64,
        EE_UNITS_SR_MIN_RANGE => {
            f[0] = class(u).mMinRange;
            0
        }
        EE_UNITS_SR_MELEE => i64::from(class(u).mIsMelee),
        EE_UNITS_SR_SHOOTS_HIGH => i64::from(class(u).mShootsHigh),
        EE_UNITS_SR_OVER_WALLS => i64::from(stats(u).mCanFireOverWalls),
        EE_UNITS_SR_TILE_X => rf(u).mTileX as i64,
        EE_UNITS_SR_TILE_Y => rf(u).mTileY as i64,
        _ => return None,
    })
}

/// `ee_units_lf_host`'s record cases.
pub(crate) fn lf(op: i32, a: u64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::uu_fill::{EE_UNITS_LF_ANIMATION, EE_UNITS_LF_FIRING_HIGH, EE_UNITS_LF_LAUNCH_SPEED, EE_UNITS_LF_PLAYER, EE_UNITS_LF_SHOOTS_HIGH, EE_UNITS_LF_STATS_OVER_WALLS, EE_UNITS_LF_WONDER_SET};
    use crate::units::uu_line::{EE_UNITS_LF_BUILT, EE_UNITS_LF_COMPLEX, EE_UNITS_LF_HIT_POINTS, EE_UNITS_LF_MAX_HIT_POINTS, EE_UNITS_LF_MELEE, EE_UNITS_LF_SKIPS_CHECK, EE_UNITS_LF_TILE_X, EE_UNITS_LF_TILE_Y, EE_UNITS_LF_UNIT_ID, EE_UNITS_LF_WEAPON_INDEX};
    let a = a as usize;
    Some(match op {
        EE_UNITS_LF_TILE_X => rf(a).mTileX as i64,
        EE_UNITS_LF_TILE_Y => rf(a).mTileY as i64,
        EE_UNITS_LF_SKIPS_CHECK => i64::from(class(a).mSkipsLineOfFireCheck),
        EE_UNITS_LF_HIT_POINTS => uf(a).mHitPoints as i64,
        EE_UNITS_LF_MELEE => i64::from(class(a).mIsMelee),
        EE_UNITS_LF_UNIT_ID => rf(a).mUnitID as i64,
        EE_UNITS_LF_COMPLEX => complex(a) as i64,
        EE_UNITS_LF_WEAPON_INDEX => cf(a).mWeaponTagPoint as i64,
        EE_UNITS_LF_BUILT => i64::from(cf(a).mIsBuilt),
        EE_UNITS_LF_MAX_HIT_POINTS => stats(a).mMaxHitPoints as i64,
        EE_UNITS_LF_LAUNCH_SPEED => {
            f[0] = sf(a).mLaunchSpeed;
            0
        }
        EE_UNITS_LF_SHOOTS_HIGH => i64::from(class(a).mShootsHigh),
        EE_UNITS_LF_STATS_OVER_WALLS => i64::from(sf(a).mCanFireOverWalls),
        EE_UNITS_LF_FIRING_HIGH => i64::from(cf(a).mIsFiringHigh),
        EE_UNITS_LF_ANIMATION => cf(a).mAnimation as i64,
        EE_UNITS_LF_WONDER_SET => stats(a).mWonderUnitSet as i64,
        EE_UNITS_LF_PLAYER => player(a) as i64,
        _ => return None,
    })
}

/// `ee_units_ub_host`'s record cases.
pub(crate) fn ub(op: i32, a: u64, c: i64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::uu_body::{EE_UNITS_UB_AMMO_TYPE, EE_UNITS_UB_CATEGORY, EE_UNITS_UB_CLASS_TECHNOLOGY, EE_UNITS_UB_CLASS_TYPE, EE_UNITS_UB_CLEAR_COLLISION_COUNT, EE_UNITS_UB_CLEAR_COLLISION_STATE, EE_UNITS_UB_CLEAR_PRODUCTION_TIME, EE_UNITS_UB_COLLISION_STATE, EE_UNITS_UB_COMPLEX_OF, EE_UNITS_UB_DOMAINS, EE_UNITS_UB_FIRES_OVER_WALLS, EE_UNITS_UB_GOAL_STATE, EE_UNITS_UB_HEIGHT, EE_UNITS_UB_HIT_FRACTION, EE_UNITS_UB_HIT_POINTS, EE_UNITS_UB_IS_BUILT, EE_UNITS_UB_IS_PAID_FOR, EE_UNITS_UB_IS_TOWER, EE_UNITS_UB_IS_WALL, EE_UNITS_UB_MAX_HIT_POINTS, EE_UNITS_UB_NEXT_PART, EE_UNITS_UB_PLAYER_OF, EE_UNITS_UB_POINT, EE_UNITS_UB_PREVIOUS_PART, EE_UNITS_UB_PRODUCTION_TIME, EE_UNITS_UB_READ_LONG, EE_UNITS_UB_SET_HEIGHT, EE_UNITS_UB_SET_LONG, EE_UNITS_UB_SET_PAID_FOR, EE_UNITS_UB_SET_POINT, EE_UNITS_UB_SET_UPGRADE_MAX_HIT_POINTS, EE_UNITS_UB_SHOOTS_HIGH, EE_UNITS_UB_TILE_SIZE, EE_UNITS_UB_TILE_X, EE_UNITS_UB_TILE_Y, EE_UNITS_UB_UNIT_CLASS};
    let a = a as usize;
    Some(match op {
        EE_UNITS_UB_UNIT_CLASS => uf(a).mUnitClass as usize as i64,
        EE_UNITS_UB_CLASS_TYPE => kf(a).mUnitType as i64,
        EE_UNITS_UB_IS_BUILT => i64::from(cf(complex(a)).mIsBuilt),
        EE_UNITS_UB_HIT_FRACTION => {
            (uf(a).mHitPoints as f32 / stats(a).mMaxHitPoints as f32).to_bits() as i64
        }
        EE_UNITS_UB_COMPLEX_OF => complex(a) as i64,
        EE_UNITS_UB_IS_WALL => i64::from(kf(a).mIsWall),
        EE_UNITS_UB_IS_TOWER => i64::from(kf(a).mIsTower),
        EE_UNITS_UB_CATEGORY => kf(a).mCategory as i64,
        EE_UNITS_UB_PREVIOUS_PART => cf(a).mPreviousPart as usize as i64,
        EE_UNITS_UB_PRODUCTION_TIME => cf(a).mProductionTime as i64,
        EE_UNITS_UB_CLEAR_PRODUCTION_TIME => {
            cf(a).mProductionTime = 0;
            0
        }
        EE_UNITS_UB_TILE_X => rf(a).mTileX as i64,
        EE_UNITS_UB_TILE_Y => rf(a).mTileY as i64,
        EE_UNITS_UB_MAX_HIT_POINTS => stats(a).mMaxHitPoints as i64,
        EE_UNITS_UB_PLAYER_OF => player(a) as i64,
        EE_UNITS_UB_NEXT_PART => cf(a).mNextPart as usize as i64,
        EE_UNITS_UB_HIT_POINTS => uf(a).mHitPoints as i64,
        EE_UNITS_UB_IS_PAID_FOR => i64::from(cf(a).mIsPaidFor),
        EE_UNITS_UB_SET_PAID_FOR => {
            cf(a).mIsPaidFor = true;
            0
        }
        EE_UNITS_UB_CLASS_TECHNOLOGY => kf(a).mTechnology as i64,
        EE_UNITS_UB_CLEAR_COLLISION_COUNT => {
            cf(a).mCollisionResolutionCount = 0.0;
            0
        }
        EE_UNITS_UB_COLLISION_STATE => cf(a).mCollisionState as i64,
        EE_UNITS_UB_CLEAR_COLLISION_STATE => {
            cf(a).mCollisionState = 0;
            0
        }
        EE_UNITS_UB_SET_LONG => {
            // SAFETY: the body's own long (the C++ statement's pointer)
            unsafe { *(a as *mut c_long) = c as c_long };
            0
        }
        // SAFETY: as above
        EE_UNITS_UB_READ_LONG => (unsafe { *(a as *const c_long) }) as i64,
        EE_UNITS_UB_SET_POINT => {
            // SAFETY: a live GE3DPoint (three floats)
            unsafe { *(a as *mut [f32; 3]) = [f[0], f[1], f[2]] };
            0
        }
        EE_UNITS_UB_POINT => {
            // SAFETY: as above
            let p = unsafe { *(a as *const [f32; 3]) };
            f[..3].copy_from_slice(&p);
            0
        }
        EE_UNITS_UB_DOMAINS => kf(a).mDomains as i64,
        EE_UNITS_UB_HEIGHT => cf(a).mHeight.to_bits() as i64,
        EE_UNITS_UB_SET_HEIGHT => {
            cf(a).mHeight = f32::from_bits(c as u32);
            0
        }
        EE_UNITS_UB_GOAL_STATE => cf(a).mGoalState as usize as i64,
        EE_UNITS_UB_SET_UPGRADE_MAX_HIT_POINTS => {
            sf(a).mMaxHitPoints = c as c_long;
            0
        }
        EE_UNITS_UB_TILE_SIZE => kf(a).mTileSize as i64,
        EE_UNITS_UB_AMMO_TYPE => kf(a).mAmmoType as i64,
        EE_UNITS_UB_SHOOTS_HIGH => i64::from(kf(a).mShootsHigh),
        EE_UNITS_UB_FIRES_OVER_WALLS => i64::from(stats(a).mCanFireOverWalls),
        _ => return None,
    })
}

/// `ee_units_uu_host_world`'s record cases (the C++ switch's numbers).
pub(crate) fn world(which: i32, a: u64) -> Option<u64> {
    let a = a as usize;
    Some(match which {
        12 => cf(a).mLastResource as usize as u64,
        20 => {
            if a == 0 {
                -2i64 as u64
            } else {
                rf(a).mUnitID as c_long as i64 as u64
            }
        }
        28 => class(a).mUnitType as i64 as u64,
        29 => u64::from(class(a).mIsDeletable),
        30 => uf(a).mResourceAmount as i64 as u64,
        31 => {
            uf(a).mResourceAmount = 0;
            0
        }
        37 => complex(a) as u64,
        38 => player(a) as u64,
        39 => class(a).mTransportCapacity as i64 as u64,
        40 => cf(a).mCargoRoom as i64 as u64,
        49 => u64::from(class(a).mIsWall && !class(a).mIsTower),
        51 => stats(a).mMaxHitPoints as i64 as u64,
        55 => u64::from(cf(a).mIsPaidFor),
        56 => {
            cf(a).mIsPaidFor = true;
            0
        }
        57 => class(a).mCategory as i64 as u64,
        58 => u64::from(cf(complex(a)).mIsBuilt),
        _ => return None,
    })
}

/// `ee_units_uu_host_world_f`'s record cases.
pub(crate) fn world_f(which: i32, a: u64) -> Option<f32> {
    let a = a as usize;
    Some(match which {
        7 => uf(complex(a)).mHitPoints as f32,
        8 => stats(complex(a)).mMaxHitPoints as f32,
        _ => return None,
    })
}

/// `ee_units_uu_host_spot`'s record cases.
pub(crate) fn spot(which: i32, unit: u64) -> Option<i32> {
    let u = unit as usize;
    Some(match which {
        4 => uf(u).mHitPoints as i32,
        5 => i32::from(complex(u) != 0),
        _ => return None,
    })
}
