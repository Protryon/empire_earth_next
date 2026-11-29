//! The unit utilities' hosts' record statements answered in Rust (LLE/UI round 6, the records pass's phase 1): the
//! cases of `ee_units_sr_host`, `ee_units_lf_host`, `ee_units_ub_host`, `ee_units_uu_host_world`, `_world_f` and
//! `_spot` (User Interface Thread/EEFOFindNewTargetNearOldTarget.cpp) that only read or write a field of a unit's,
//! a complex unit's, a class's or an upgrade's Rust record (or the unit's player pointer) read the record in place
//! here, before the C++ is asked. None: the C++ answers. Each case is the C++ statement it replaced, with its casts.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64
#![cfg_attr(test, allow(dead_code))] // the hooks are the game hosts' (not(test))
// an arm's constant that is not in scope would bind everything: refuse it
#![deny(non_snake_case, unreachable_patterns)]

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
pub fn uf<'a>(u: usize) -> &'a mut EeUnitsUnitFields {
    rec(u, crate::world::heads::UNIT_FIELDS as u64)
}

/// A unit's `RTSUnit` record.
pub fn rf<'a>(u: usize) -> &'a mut EeUnitsRtsUnitFields {
    rec(u, crate::world::heads::RTS_UNIT_FIELDS as u64)
}

/// A complex unit's record.
fn cf<'a>(cx: usize) -> &'a mut EeUnitsComplexUnitFields {
    rec(cx, crate::world::heads::COMPLEX_UNIT_FIELDS as u64)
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
pub fn class<'a>(u: usize) -> &'a mut EeUnitsUnitClassFields {
    kf(uf(u).mUnitClass as usize)
}

/// `unit->mStats`'s record.
pub fn stats<'a>(u: usize) -> &'a mut EeUnitsUnitClassUpgradeFields {
    sf(uf(u).mStats as usize)
}

/// `gUnitClassTable[i]` (unchecked, as the C++'s `operator[]`).
fn class_table(i: i64) -> usize {
    // SAFETY: the table's live array (its begin pointer at the registered address)
    unsafe {
        let begin = *(layout().unit_class_table as usize as *const usize);
        *((begin as u64).wrapping_add((i as u64).wrapping_mul(std::mem::size_of::<usize>() as u64)) as usize
            as *const usize)
    }
}

/// `unit->mPlayer`.
fn player(u: usize) -> usize {
    // SAFETY: a live unit's pointer member
    unsafe { *((u + layout().unit_player() as usize) as *const usize) }
}

/// `unit->mComplexUnit`.
fn complex(u: usize) -> usize {
    uf(u).mComplexUnit as usize
}

/// `ee_units_sr_host`'s record cases (`unit` the searching complex unit, `a` the other object).
pub(crate) fn sr(op: i32, unit: u64, a: u64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::uu_search::{
        EE_UNITS_SR_CLASS, EE_UNITS_SR_COMPLEX, EE_UNITS_SR_DISABLED, EE_UNITS_SR_GOAL_STATE, EE_UNITS_SR_HIT_POINTS,
        EE_UNITS_SR_LAUNCHER, EE_UNITS_SR_MELEE, EE_UNITS_SR_MIN_RANGE, EE_UNITS_SR_OVER_WALLS,
        EE_UNITS_SR_SAME_PLAYER, EE_UNITS_SR_SHOOTS_HIGH, EE_UNITS_SR_TILE_X, EE_UNITS_SR_TILE_Y, EE_UNITS_SR_UNIT_ID,
    };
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
    use crate::units::uu_fill::{
        EE_UNITS_LF_ANIMATION, EE_UNITS_LF_FIRING_HIGH, EE_UNITS_LF_LAUNCH_SPEED, EE_UNITS_LF_PLAYER,
        EE_UNITS_LF_SHOOTS_HIGH, EE_UNITS_LF_STATS_OVER_WALLS, EE_UNITS_LF_WONDER_SET,
    };
    use crate::units::uu_line::{
        EE_UNITS_LF_BUILT, EE_UNITS_LF_COMPLEX, EE_UNITS_LF_HIT_POINTS, EE_UNITS_LF_MAX_HIT_POINTS, EE_UNITS_LF_MELEE,
        EE_UNITS_LF_SKIPS_CHECK, EE_UNITS_LF_TILE_X, EE_UNITS_LF_TILE_Y, EE_UNITS_LF_UNIT_ID, EE_UNITS_LF_WEAPON_INDEX,
    };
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
    use crate::units::uu_body::{
        EE_UNITS_UB_AMMO_TYPE, EE_UNITS_UB_CATEGORY, EE_UNITS_UB_CLASS_OF_TYPE, EE_UNITS_UB_CLASS_TECHNOLOGY,
        EE_UNITS_UB_CLASS_TYPE, EE_UNITS_UB_CLEAR_COLLISION_COUNT, EE_UNITS_UB_CLEAR_COLLISION_STATE,
        EE_UNITS_UB_CLEAR_PRODUCTION_TIME, EE_UNITS_UB_COLLISION_STATE, EE_UNITS_UB_COMPLEX_OF, EE_UNITS_UB_DOMAINS,
        EE_UNITS_UB_FIRES_OVER_WALLS, EE_UNITS_UB_GOAL_STATE, EE_UNITS_UB_HEIGHT, EE_UNITS_UB_HIT_FRACTION,
        EE_UNITS_UB_HIT_POINTS, EE_UNITS_UB_IS_BUILT, EE_UNITS_UB_IS_PAID_FOR, EE_UNITS_UB_IS_TOWER,
        EE_UNITS_UB_IS_WALL, EE_UNITS_UB_MAX_HIT_POINTS, EE_UNITS_UB_NEXT_PART, EE_UNITS_UB_PLAYER_OF,
        EE_UNITS_UB_POINT, EE_UNITS_UB_PREVIOUS_PART, EE_UNITS_UB_PRODUCTION_TIME, EE_UNITS_UB_READ_LONG,
        EE_UNITS_UB_SET_HEIGHT, EE_UNITS_UB_SET_LONG, EE_UNITS_UB_SET_PAID_FOR, EE_UNITS_UB_SET_POINT,
        EE_UNITS_UB_SET_UPGRADE_MAX_HIT_POINTS, EE_UNITS_UB_SHOOTS_HIGH, EE_UNITS_UB_SHUTDOWN, EE_UNITS_UB_TILE_SIZE,
        EE_UNITS_UB_TILE_X, EE_UNITS_UB_TILE_Y, EE_UNITS_UB_UNIT_CLASS,
    };
    let a = a as usize;
    Some(match op {
        EE_UNITS_UB_UNIT_CLASS => uf(a).mUnitClass as usize as i64,
        EE_UNITS_UB_CLASS_TYPE => kf(a).mUnitType as i64,
        EE_UNITS_UB_IS_BUILT => i64::from(cf(complex(a)).mIsBuilt),
        EE_UNITS_UB_HIT_FRACTION => (uf(a).mHitPoints as f32 / stats(a).mMaxHitPoints as f32).to_bits() as i64,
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
        EE_UNITS_UB_CLASS_OF_TYPE => class_table(c) as i64,
        EE_UNITS_UB_SHUTDOWN => i64::from(ee_base::util::system::ee_util_shutdown_in_progress()),
        _ => return None,
    })
}

/// `ee_units_uu_host_world`'s record cases (the C++ switch's numbers).
pub(crate) fn world(which: i32, a: u64, x: i32) -> Option<u64> {
    let a = a as usize;
    Some(match which {
        41 => kf(class_table(i64::from(x))).mWeight as i64 as u64,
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

/// The hosts' cases that only called back into a Rust export (a Rust -> C++ -> Rust round trip): the export is
/// called here. Each arm is its C++ statement.
/// cbindgen:ignore
#[cfg(not(test))]
pub(crate) mod calls {
    use std::os::raw::{c_long, c_void};

    use super::{cf, uf};
    use crate::units::cu_body::game::ee_units_cu_body;
    use crate::units::cu_small::game::ee_units_cu_small;
    use crate::units::dm_body::game::ee_units_dm_body;
    use crate::units::eu_body::game::ee_units_eu_nearest_footprint_tile;
    use crate::units::ucp_people::game::ee_units_ucp_can_convert;
    use crate::units::uu_body::game::ee_units_ub_body;
    use crate::units::uu_fill::game::{ee_units_lf_attach_point, ee_units_lf_ballistic_pitch};

    extern "C" {
        // (uu_line.rs' and uu_search.rs' exports: their game modules are private)
        fn ee_units_lf_line_blocked(unit: u64, target: u64, blocker: *mut u64, x: *mut c_long, y: *mut c_long) -> u8;
        fn ee_units_sr_search_along_list(unit: u64, x: i32, y: i32, scale: f32) -> u64;
    }

    fn p(handle: u64) -> *mut c_void {
        handle as usize as *mut c_void
    }

    /// `ee_units_sr_host`'s.
    pub(crate) fn sr(op: i32, unit: u64, a: u64, c: i64) -> Option<i64> {
        use crate::units::cu_small::EE_UNITS_CU_S_DO_IGNORE_TARGET;
        use crate::units::uu_body::EE_UNITS_UB_DO_CAN_PRIEST_CONVERT;
        use crate::units::uu_search::{
            EeUnitsSrLine, EE_UNITS_SR_CAN_PRIEST_CONVERT, EE_UNITS_SR_FOOTPRINT_TILE, EE_UNITS_SR_IGNORE,
            EE_UNITS_SR_LINE_BLOCKED, EE_UNITS_SR_REACHABLE,
        };
        // SAFETY: the search runs inside the C++ call that handed over its live objects; `c` is the case's out record
        unsafe {
            Some(match op {
                EE_UNITS_SR_CAN_PRIEST_CONVERT => {
                    i64::from(ee_units_ub_body(EE_UNITS_UB_DO_CAN_PRIEST_CONVERT, unit, a, 0, 0, 0) != 0)
                }
                EE_UNITS_SR_LINE_BLOCKED => {
                    let line = &mut *(c as usize as *mut EeUnitsSrLine);
                    i64::from(ee_units_lf_line_blocked(unit, a, &mut line.blocker, &mut line.x, &mut line.y) != 0)
                }
                EE_UNITS_SR_REACHABLE => {
                    let tile = c as usize as *mut c_long;
                    i64::from(crate::combat::cg_query::ee_units_cgq_is_attack_reachable(unit, a, tile, tile.add(1)))
                }
                EE_UNITS_SR_IGNORE => {
                    ee_units_cu_small(EE_UNITS_CU_S_DO_IGNORE_TARGET, p(unit), p(a), 0);
                    0
                }
                EE_UNITS_SR_FOOTPRINT_TILE => {
                    let tile = c as usize as *mut c_long;
                    ee_units_eu_nearest_footprint_tile(p(unit), p(a), tile, tile.add(1));
                    0
                }
                _ => return None,
            })
        }
    }

    /// `ee_units_ub_host`'s.
    pub(crate) fn ub(op: i32, a: u64, b: u64, c: i64, d: i64, e: i64) -> Option<i64> {
        use crate::units::cu_small::{EE_UNITS_CU_S_DO_CLEAR_ALL_GOAL_QUEUES, EE_UNITS_CU_S_DO_IGNORE_TARGET};
        use crate::units::dm_body::EE_UNITS_DM_DO_ADD_FOR_UNSEEN;
        use crate::units::uu_body::{
            EE_UNITS_UB_ADD_FOR_UNSEEN, EE_UNITS_UB_APPROACH_ATTACH_POINT, EE_UNITS_UB_BALLISTIC_PITCH,
            EE_UNITS_UB_CAN_CONVERT, EE_UNITS_UB_CLEAR_ALL_GOAL_QUEUES, EE_UNITS_UB_CLEAR_BLOCKING,
            EE_UNITS_UB_CLEAR_BUILD_TARGETS, EE_UNITS_UB_CLEAR_GARRISON, EE_UNITS_UB_DROP_PATH, EE_UNITS_UB_DROP_TILES,
            EE_UNITS_UB_DROP_UNSUITED_GOALS, EE_UNITS_UB_IGNORE_TARGET, EE_UNITS_UB_LINE_TO_UNIT_BLOCKED,
            EE_UNITS_UB_NUM_POWERS, EE_UNITS_UB_OUTERMOST_CARRIER, EE_UNITS_UB_PLAY_EFFECT,
            EE_UNITS_UB_REPLACE_RESEARCH, EE_UNITS_UB_SEARCH_ALONG_LIST,
        };
        // SAFETY: the body runs inside the C++ function that handed over its live objects; the pointers are its own
        unsafe {
            Some(match op {
                EE_UNITS_UB_CLEAR_GARRISON => {
                    crate::units::u12a_small::game::ee_units_cu_clear_garrison(cf(a as usize));
                    0
                }
                EE_UNITS_UB_CLEAR_ALL_GOAL_QUEUES => {
                    ee_units_cu_small(EE_UNITS_CU_S_DO_CLEAR_ALL_GOAL_QUEUES, p(a), std::ptr::null_mut(), 0);
                    0
                }
                EE_UNITS_UB_CLEAR_BUILD_TARGETS => {
                    ee_units_cu_body(crate::units::cu_world::EE_UNITS_CU_DO_CLEAR_BUILD_TARGETS, p(a), 0, 0, 0);
                    0
                }
                EE_UNITS_UB_PLAY_EFFECT => {
                    ee_units_cu_body(crate::units::cu_misc::EE_UNITS_CU_DO_PLAY_EFFECT, p(a), c as c_long as i64, 0, 0);
                    0
                }
                EE_UNITS_UB_DROP_UNSUITED_GOALS => {
                    crate::units::goals::ee_units_unit_drop_unsuited_goals(a, 0);
                    0
                }
                EE_UNITS_UB_ADD_FOR_UNSEEN => {
                    ee_units_dm_body(EE_UNITS_DM_DO_ADD_FOR_UNSEEN, p(a), 0, 0, 0);
                    0
                }
                EE_UNITS_UB_REPLACE_RESEARCH => {
                    ee_units_cu_body(
                        crate::units::cu_cargo::EE_UNITS_CU_DO_REPLACE_RESEARCH,
                        p(a),
                        c as c_long as i64,
                        d as c_long as i64,
                        0,
                    );
                    0
                }
                EE_UNITS_UB_CLEAR_BLOCKING => {
                    ee_units_cu_body(crate::units::cu_world::EE_UNITS_CU_DO_SET_BLOCKING_UNIT, p(a), 0, 0, 0);
                    0
                }
                EE_UNITS_UB_DROP_PATH => {
                    crate::units::waypoints::ee_units_waypoints_drop(a);
                    0
                }
                EE_UNITS_UB_IGNORE_TARGET => {
                    ee_units_cu_small(EE_UNITS_CU_S_DO_IGNORE_TARGET, p(a), p(b), 0);
                    0
                }
                EE_UNITS_UB_OUTERMOST_CARRIER => {
                    crate::units::cu_inline::ee_units_cu_outermost_carrier(a as usize as *mut _) as usize as i64
                }
                EE_UNITS_UB_APPROACH_ATTACH_POINT => {
                    i64::from(ee_units_lf_attach_point(a, b as usize as *mut [f32; 3]) != 0)
                }
                EE_UNITS_UB_BALLISTIC_PITCH => i64::from(
                    ee_units_lf_ballistic_pitch(
                        a,
                        uf(a as usize).mStats as usize as u64,
                        b as usize as *const [f32; 3],
                        c as usize as *const [f32; 3],
                        d as usize as *mut f32,
                    ) != 0,
                ),
                EE_UNITS_UB_LINE_TO_UNIT_BLOCKED => i64::from(
                    ee_units_lf_line_blocked(
                        a,
                        b,
                        c as usize as *mut u64,
                        d as usize as *mut c_long,
                        e as usize as *mut c_long,
                    ) != 0,
                ),
                EE_UNITS_UB_CAN_CONVERT => i64::from(ee_units_ucp_can_convert(p(a), p(b), c as usize as *mut bool)),
                EE_UNITS_UB_SEARCH_ALONG_LIST => {
                    ee_units_sr_search_along_list(a, c as c_long as i32, d as c_long as i32, f32::from_bits(e as u32))
                        as i64
                }
                EE_UNITS_UB_DROP_TILES => {
                    crate::units::uu_ffi::ee_units_uu_drop_tiles(c as i32, p(a));
                    0
                }
                EE_UNITS_UB_NUM_POWERS => crate::tech::civ::ee_tech_civ_power_count() as i64,
                _ => return None,
            })
        }
    }

    /// `ee_units_uu_host_world`'s.
    pub(crate) fn world(which: i32, a: u64, b: u64) -> Option<u64> {
        use crate::units::dm_body::EE_UNITS_DM_DO_ADD_FOR_UNSEEN;
        // SAFETY: the objects are live ones the C++ gave
        unsafe {
            match which {
                21 => ee_units_cu_body(
                    crate::units::cu_cargo::EE_UNITS_CU_DO_ADD_BUILD_TARGET,
                    p(a),
                    b as usize as i64,
                    0,
                    0,
                ),
                22 => ee_units_cu_body(crate::units::cu_life::EE_UNITS_CU_DO_CLEAR_GOALS, p(a), 0, 0, 0),
                47 => ee_units_dm_body(EE_UNITS_DM_DO_ADD_FOR_UNSEEN, p(a), 0, 0, 0),
                _ => return None,
            };
        }
        Some(0)
    }

    /// `ee_units_uu_host_world_f`'s.
    pub(crate) fn world_f(which: i32, a: u64, b: u64, f: f32) -> Option<f32> {
        // SAFETY: the objects are live ones the C++ gave
        (which == 1).then(|| {
            if unsafe { crate::combat::cg_query::ee_units_cgq_in_gather_reach(f, a, b) } {
                1.0
            } else {
                0.0
            }
        })
    }
}

/// The hosts' cases that read the world, the physics or a player through the world views (ee_sim world view.rs).
/// cbindgen:ignore
#[cfg(not(test))]
pub(crate) mod views {
    use std::os::raw::{c_long, c_ulong};

    use super::{cf, player, rec};
    use crate::world::layout::layout;
    use crate::world::{PlayerView, WorldRead, WorldView};

    fn token() -> WorldRead {
        // SAFETY: the hosts' reads of the live world, inside the C++ calls that handed over its objects
        unsafe { WorldRead::begin() }
    }

    /// `pl->mEnemies[of->GetPlayerID()]` for the players `pl` and `of` (handles).
    fn enemy(pl: usize, of: usize) -> u64 {
        let t = token();
        // SAFETY: live players (the C++ statement dereferenced them)
        let (pl, of) = unsafe { (PlayerView::of(&t, pl as u64), PlayerView::of(&t, of as u64)) };
        match (pl, of) {
            (Some(pl), Some(of)) => pl.enemy(of.id() as usize),
            _ => 0,
        }
    }

    /// The pointer member at `object + offset`.
    fn ptr(object: usize, offset: u64) -> i64 {
        *rec::<usize>(object, offset) as i64
    }

    /// `gPhysics->mNumTicksDone` (0 before the physics exists): the UUTL record's tick.
    pub(crate) fn ticks() -> u32 {
        let t = token();
        WorldView::global(&t).and_then(|w| w.physics()).map_or(0, |p| {
            let v: c_ulong = crate::world_field!(p, mNumTicksDone);
            v as u32
        })
    }

    /// `ee_units_sr_host`'s.
    pub(crate) fn sr(op: i32, unit: u64, a: u64) -> Option<i64> {
        use crate::units::uu_search::{EE_UNITS_SR_ENEMY, EE_UNITS_SR_TICK_RANDOM};
        Some(match op {
            EE_UNITS_SR_ENEMY => i64::from(enemy(player(unit as usize), player(a as usize)) != 0),
            EE_UNITS_SR_TICK_RANDOM => {
                let t = token();
                let p = WorldView::global(&t)?.physics()?;
                let v: c_long = crate::world_field!(p, mTickRandom);
                v as i32 as i64
            }
            _ => return None,
        })
    }

    /// `ee_units_lf_host`'s.
    pub(crate) fn lf(op: i32, a: u64, b: u64) -> Option<i64> {
        (op == crate::units::uu_fill::EE_UNITS_LF_ALLIED)
            .then(|| i64::from(enemy(player(a as usize), player(b as usize)) == 0))
    }

    /// `ee_units_ub_host`'s.
    pub(crate) fn ub(op: i32, a: u64, c: i64) -> Option<i64> {
        use crate::units::uu_body::{
            EE_UNITS_UB_COMMAND, EE_UNITS_UB_CURRENT_PLAYER, EE_UNITS_UB_FIRST_UNIT, EE_UNITS_UB_GOAL_KIND,
            EE_UNITS_UB_LOADING_SAVED_GAME, EE_UNITS_UB_NEXT_UNIT, EE_UNITS_UB_NUM_PLAYERS, EE_UNITS_UB_PLAYER_AT,
            EE_UNITS_UB_PLAYER_ID, EE_UNITS_UB_TILE_NODE,
        };
        let a = a as usize;
        let l = layout();
        let t = token();
        Some(match op {
            EE_UNITS_UB_PLAYER_AT => WorldView::global(&t)?.player(c as usize).map_or(0, |p| p.handle() as i64),
            EE_UNITS_UB_CURRENT_PLAYER => WorldView::global(&t)?.current_player().map_or(0, |p| p.handle() as i64),
            EE_UNITS_UB_NUM_PLAYERS => WorldView::global(&t)?.num_players() as i64,
            EE_UNITS_UB_LOADING_SAVED_GAME => i64::from(WorldView::global(&t)?.loading_saved_game()),
            // SAFETY: a live player (the C++ statement dereferenced it)
            EE_UNITS_UB_PLAYER_ID => i64::from(unsafe { PlayerView::of(&t, a as u64) }?.id()),
            // SAFETY: a live player
            EE_UNITS_UB_FIRST_UNIT => unsafe { (*crate::world::player_fields::objects_of(a as u64)).mFirstUnit as i64 },
            EE_UNITS_UB_NEXT_UNIT => ptr(a, l.unit_next()),
            EE_UNITS_UB_TILE_NODE => ptr(a, l.unit_tile_node()),
            // SAFETY: a live goal (the C++ statement read its kind)
            EE_UNITS_UB_GOAL_KIND => i64::from(unsafe { crate::units::goal_obj::goal_kind_at(a as usize) }),
            EE_UNITS_UB_COMMAND => {
                let command = cf(a).mCommand as usize;
                if command == 0 {
                    0
                } else {
                    *rec::<u32>(command, l.action_type) as i64
                }
            }
            _ => return None,
        })
    }

    /// `ee_units_uu_host_world`'s.
    pub(crate) fn world(which: i32) -> Option<u64> {
        let t = token();
        (which == 9).then(|| u64::from(WorldView::global(&t).is_some_and(|w| w.loading_saved_game())))
    }
}
