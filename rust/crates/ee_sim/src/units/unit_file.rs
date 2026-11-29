//! A unit's Load or Save (units round 18, fork B; were EEComplexDoppelganger.cpp's `EEUnitFile` and
//! `EEUnitSaveOperation`): [`ee_units_unit_file`] runs unit_save.rs's or unit_load.rs's body over the records of the
//! unit's parts with [`operation`] as its host: the file's primitives, then the statements the views do not answer
//! (cu_view.rs `save_view`, dop_fwd_view.rs), each as the original made it.

#![cfg(not(test))]

use crate::units::dop_save::*;
use crate::units::unit_load::*;
use crate::units::unit_save::*;
use crate::world::layout::layout;
use ee_base::fs::{CppFile, FsFile, FsWrite};
use ee_base::math::types::{GeTransformation, U2DPointLong};
use std::cell::Cell;
use std::ffi::{c_int, c_long, c_ulong, c_void};

extern "C" {
    // the math values' file codecs (ee_render geval values.rs; ee_sim names no ee_render type: one module imports
    // them)
    pub(crate) fn ee_ge_t_save(t: *const c_void, file: *mut c_void) -> c_long;
    pub(crate) fn ee_ge_t_load(t: *mut c_void, file: *mut c_void) -> c_long;
    fn ee_ge_3d_point_save(value: *const c_void, file: *mut c_void) -> c_long;
    fn ee_ge_3d_point_load(value: *mut c_void, file: *mut c_void) -> c_long;
    fn ee_ge_orientation_save(value: *const c_void, file: *mut c_void) -> c_long;
    fn ee_ge_orientation_load(value: *mut c_void, file: *mut c_void) -> c_long;
    fn ee_ge_color_save(value: *const c_void, file: *mut c_void) -> c_long;
    fn ee_ge_color_load(value: *mut c_void, file: *mut c_void) -> c_long;
}

/// The save's or load's context (the original's `EEUnitSaveContext`): the unit (its `RTSUnit*`), the file, the
/// version and the complex unit's stand-in goal queue (a load's queues past its own).
struct Context {
    unit: u64,
    file: *mut c_void,
    major: c_ulong,
    minor: c_ulong,
    spare: *mut crate::units::goals::EeUnitsGoalQueue,
}

thread_local! {
    /// the shared locals of the original's operations: the path goal's tile, the loaded location, the loaded waypoint
    static GOAL_TILE: Cell<U2DPointLong> = const { Cell::new(U2DPointLong { x: 0, y: 0 }) };
    static LOCATION: Cell<GeTransformation> = const { Cell::new(GeTransformation::IDENTITY) };
    static WAYPOINT: Cell<crate::units::waypoints::EeUnitsWaypoint> =
        Cell::new(crate::units::waypoints::EeUnitsWaypoint::default());
}

/// `RTSUnit::Load`/`Save` (`depth` 0), `EEUnit`'s (1) and `EEComplexUnit`'s (2) on `unit`: the result.
///
/// # Safety
/// `unit` a live unit of at least the depth's class; `file` a live C++ `FSFile*`. (Declared by hand in ee/RTSUnit.h,
/// which includes no function header.)
/// cbindgen:ignore
#[no_mangle]
#[allow(clippy::unnecessary_cast)] // c_ulong is u32 on Windows, u64 on LP64
pub unsafe extern "C" fn ee_units_unit_file(
    load: bool,
    unit: *mut c_void,
    depth: c_int,
    major: c_ulong,
    minor: c_ulong,
    file: *mut c_void,
) -> c_long {
    let u = unit as usize as u64;
    let rts = crate::units::rec::rts(u);
    let fields = if depth >= 1 { crate::units::rec::unit(u) } else { std::ptr::null_mut() };
    let complex = if depth >= 2 { crate::units::rec::complex(u) } else { std::ptr::null_mut() };
    let spare = if load && !complex.is_null() { crate::units::goals::ee_units_gq_new(u) } else { std::ptr::null_mut() };
    let mut ctx = Context { unit: u, file, major, minor, spare };
    let input = EeUnitsUnitSaveIn {
        major: major as u32,
        minor: minor as u32,
        live_state: u8::from(!complex.is_null() && crate::save_versions::EESaveHasLiveState(major, minor)),
        running_state: u8::from(!complex.is_null() && crate::save_versions::EESaveHasRunningState(major, minor)),
    };
    let c = &mut ctx as *mut Context as *mut c_void;
    // SAFETY: the caller's contract; the context lives across the call
    let r = unsafe {
        if load {
            ee_units_unit_load(c, operation, rts, fields, complex, &input)
        } else {
            ee_units_unit_save(c, operation, rts, fields, complex, &input)
        }
    };
    if !spare.is_null() {
        // SAFETY: the queue made above
        unsafe { crate::units::goals::ee_units_gq_free(spare) };
    }
    r as c_long
}

/// The host of [`ee_units_unit_file`]'s bodies (the original's `EEUnitSaveOperation`): 0 for a statement it has not.
///
/// # Safety
/// `ctx` the live [`Context`]; `io` a live record.
unsafe extern "C" fn operation(ctx: *mut c_void, op: i32, index: u32, io: *mut EeUnitsUnitSaveIo) -> i32 {
    // SAFETY: the caller's contract
    let (ctx, io) = unsafe { (&*(ctx as *const Context), &mut *io) };
    if crate::units::save_prim::is_primitive(op) {
        // SAFETY: the context's live file
        return unsafe { crate::units::save_prim::game::ee_units_save_primitive(ctx.file, op, io) };
    }
    // SAFETY: the unit and the file live through the save or load; each statement reads or writes a member of the
    // unit, as its C++ did
    unsafe { statement(ctx, op, index, io) }
}

/// One statement of [`operation`] (its switch).
///
/// # Safety
/// As [`operation`].
#[allow(clippy::unnecessary_cast)] // c_long/c_ulong are 32-bit on Windows, 64-bit on LP64
unsafe fn statement(ctx: &Context, op: i32, index: u32, io: &mut EeUnitsUnitSaveIo) -> i32 {
    let file = ctx.file;
    let mut f = CppFile(file);
    let unit = ctx.unit;
    let l = layout();
    // SAFETY: the caller's contract (the complex statements are asked of a complex unit only)
    unsafe {
        let cx = crate::units::rec::complex(unit);
        let location = (unit as usize + l.complex_location as usize) as *mut c_void;
        let waypoints =
            *((unit as usize + l.complex_waypoints as usize) as *const *mut crate::units::waypoints::EeUnitsWaypoints);
        let p = |x: *const u8| x as *const c_void;
        let r: c_long = match op {
            EE_UNITS_UNIT_SAVE_PART => match index {
                EE_UNITS_UNIT_SAVE_PART_PROJECTILE_START => {
                    ee_ge_3d_point_save(p((&raw const (*cx).mProjectileStart).cast()), file)
                }
                EE_UNITS_UNIT_SAVE_PART_LOCATION => ee_ge_t_save(location, file),
                EE_UNITS_UNIT_SAVE_PART_ANGULAR_VELOCITY => {
                    ee_ge_orientation_save(p((&raw const (*cx).mAngularVelocity).cast()), file)
                }
                EE_UNITS_UNIT_SAVE_PART_ORIENTATION => {
                    ee_ge_orientation_save(p((&raw const (*cx).mOrientation).cast()), file)
                }
                EE_UNITS_UNIT_SAVE_PART_U0DC => {
                    ee_base::math::u2d::ee_u2d_point_io(file, (&raw mut (*cx).mU0DC).cast(), true, true)
                }
                EE_UNITS_UNIT_SAVE_PART_COLOR => ee_ge_color_save(p((&raw const (*cx).mColor).cast()), file),
                EE_UNITS_UNIT_SAVE_PART_FIRE_EFFECT => f.write_u32((*cx).mFireEffect.mValue) as c_long,
                EE_UNITS_UNIT_SAVE_PART_LAST_MAP_POSITION => {
                    ee_ge_3d_point_save(p((&raw const (*cx).mLastMapPosition).cast()), file)
                }
                _ => 0,
            },
            // ---- dop_save.rs's statements
            EE_UNITS_DOPS_WAYPOINT_COUNT => {
                io.i = crate::units::waypoints::ee_units_waypoints_len(waypoints) as i64;
                0
            }
            EE_UNITS_DOPS_WAYPOINT_SAVE_LOCATION => {
                let w = crate::units::waypoints::ee_units_waypoints_at(waypoints, index as usize);
                ee_ge_3d_point_save(p((&raw const (*w).location).cast()), file)
            }
            EE_UNITS_DOPS_WAYPOINT_DISTANCE => {
                io.f = (*crate::units::waypoints::ee_units_waypoints_at(waypoints, index as usize)).distance;
                0
            }
            EE_UNITS_DOPS_WAYPOINT_START_DISTANCE => {
                io.f = (*crate::units::waypoints::ee_units_waypoints_at(waypoints, index as usize)).start_distance;
                0
            }
            EE_UNITS_DOPS_MODEL_PARTS => {
                // the unit's model's turret parts (the repair host's statement: a C++ vector)
                io.i = crate::units::dop_repair::game::model_parts(unit);
                0
            }
            EE_UNITS_DOPS_GOAL_QUEUE_SAVE => {
                let q = crate::units::goals::unit_queues(unit)[index as usize];
                crate::units::goals::ee_units_gq_save_file(q, file, ctx.major, ctx.minor)
            }
            EE_UNITS_DOPS_PATH_GOAL => {
                let mut tile = [0 as c_long; 2];
                let found =
                    crate::astar::pm::ee_path_manager_path_goal(crate::astar::pm::global(), unit, tile.as_mut_ptr());
                GOAL_TILE.set(U2DPointLong { x: tile[0], y: tile[1] });
                io.b = u8::from(found);
                0
            }
            EE_UNITS_DOPS_TILE_SAVE => {
                let mut tile = GOAL_TILE.get();
                ee_base::math::u2d::ee_u2d_point_io(file, (&raw mut tile).cast(), false, true)
            }
            EE_UNITS_DOPS_TILE_RESET => {
                GOAL_TILE.set(U2DPointLong { x: 0, y: 0 });
                0
            }
            // `mHerd->HasUnit(this)`: a read whose answer the original dropped
            EE_UNITS_DOPS_HERD_HAS_UNIT => 0,
            EE_UNITS_DOPS_LOCATION_LOAD => {
                let mut t = LOCATION.get();
                let r = ee_ge_t_load((&raw mut t).cast(), file);
                LOCATION.set(t);
                r
            }
            EE_UNITS_DOPS_SET_LOCATION => {
                *(location as *mut GeTransformation) = LOCATION.get();
                0
            }
            EE_UNITS_DOPS_TILE_LOAD => {
                let mut tile = GOAL_TILE.get();
                let r = ee_base::math::u2d::ee_u2d_point_io(file, (&raw mut tile).cast(), false, false);
                GOAL_TILE.set(tile);
                r
            }
            EE_UNITS_DOPS_ADD_PENDING => {
                let tile = GOAL_TILE.get();
                let values = [i64::from((*crate::units::rec::rts(unit)).mUnitID as u32), tile.x as i64, tile.y as i64];
                crate::astar::pm::ee_path_manager_call_values(
                    crate::astar::pm::global(),
                    17,
                    0,
                    0,
                    values.as_ptr(),
                    values.len(),
                    std::ptr::null_mut(),
                );
                0
            }
            EE_UNITS_DOPS_LOADING_SCENARIO => {
                io.i = i64::from(crate::world::game_hooks::loading_scenario());
                0
            }
            EE_UNITS_DOPS_SET_SCALE => {
                *((unit as usize + l.complex_scale as usize) as *mut f32) = io.f;
                0
            }
            EE_UNITS_DOPS_DEREFERENCE_LAST_ATTACKER => {
                crate::units::cu_fwd_view::unit_dereference((*cx).mLastAttacker as usize as u64);
                0
            }
            EE_UNITS_DOPS_DEREFERENCE_OWNER => {
                crate::units::cu_fwd_view::unit_dereference((*cx).mOwner as usize as u64);
                0
            }
            EE_UNITS_DOPS_WAYPOINTS_CLEAR => {
                crate::units::waypoints::ee_units_waypoints_clear(waypoints);
                0
            }
            EE_UNITS_DOPS_WAYPOINT_LOAD_LOCATION => {
                let mut w = WAYPOINT.get();
                let r = ee_ge_3d_point_load((&raw mut w.location).cast(), file);
                WAYPOINT.set(w);
                r
            }
            EE_UNITS_DOPS_SET_WAYPOINT_DISTANCE => {
                WAYPOINT.set(crate::units::waypoints::EeUnitsWaypoint { distance: io.f, ..WAYPOINT.get() });
                0
            }
            EE_UNITS_DOPS_SET_WAYPOINT_START_DISTANCE => {
                WAYPOINT.set(crate::units::waypoints::EeUnitsWaypoint { start_distance: io.f, ..WAYPOINT.get() });
                0
            }
            EE_UNITS_DOPS_WAYPOINT_PUSH => {
                let w = WAYPOINT.get();
                crate::units::waypoints::ee_units_waypoints_push(waypoints, &w);
                0
            }
            EE_UNITS_DOPS_GOAL_QUEUE_LOAD => {
                let q = crate::units::goals::unit_queues(unit)[index as usize];
                crate::units::goals::ee_units_gq_load_file(q, file, ctx.major, ctx.minor)
            }
            EE_UNITS_DOPS_SPARE_QUEUE_LOAD => {
                crate::units::goals::ee_units_gq_load_file(ctx.spare, file, ctx.major, ctx.minor)
            }
            EE_UNITS_DOPS_READ_CONVERSION_EFFECT => f.read_u32(&mut (*cx).mConversionEffect.mValue) as c_long,
            EE_UNITS_DOPS_READ_HEAL_EFFECT => f.read_u32(&mut (*cx).mHealEffect.mValue) as c_long,
            // ---- the loads (unit_load.rs)
            EE_UNITS_UNIT_LOAD_TURRET_ANGLE => f.read_f32(&mut *(*cx).mTurretAngles.add(index as usize)) as c_long,
            EE_UNITS_UNIT_LOAD_PART => match index {
                EE_UNITS_UNIT_LOAD_PART_PROJECTILE_START => {
                    ee_ge_3d_point_load((&raw mut (*cx).mProjectileStart).cast(), file)
                }
                EE_UNITS_UNIT_LOAD_PART_ANGULAR_VELOCITY => {
                    ee_ge_orientation_load((&raw mut (*cx).mAngularVelocity).cast(), file)
                }
                EE_UNITS_UNIT_LOAD_PART_ORIENTATION => {
                    ee_ge_orientation_load((&raw mut (*cx).mOrientation).cast(), file)
                }
                EE_UNITS_UNIT_LOAD_PART_U0DC => {
                    ee_base::math::u2d::ee_u2d_point_io(file, (&raw mut (*cx).mU0DC).cast(), true, false)
                }
                EE_UNITS_UNIT_LOAD_PART_COLOR => ee_ge_color_load((&raw mut (*cx).mColor).cast(), file),
                EE_UNITS_UNIT_LOAD_PART_FIRE_EFFECT => f.read_u32(&mut (*cx).mFireEffect.mValue) as c_long,
                EE_UNITS_UNIT_LOAD_PART_LAST_MAP_POSITION => {
                    ee_ge_3d_point_load((&raw mut (*cx).mLastMapPosition).cast(), file)
                }
                EE_UNITS_UNIT_LOAD_PART_CONTACT_X => f.read_f32(&mut (*cx).mInitialContactLocation.x) as c_long,
                EE_UNITS_UNIT_LOAD_PART_CONTACT_Y => f.read_f32(&mut (*cx).mInitialContactLocation.y) as c_long,
                EE_UNITS_UNIT_LOAD_PART_CONTACT_Z => f.read_f32(&mut (*cx).mInitialContactLocation.z) as c_long,
                _ => 0,
            },
            EE_UNITS_UNIT_LOAD_SET if index == EE_UNITS_UNIT_LOAD_SET_TURRETS => {
                crate::units::cu_more::game::ee_units_cu_more(
                    crate::units::cu_more::EE_UNITS_CUM_DO_RESIZE_TURRETS,
                    unit as usize as *mut c_void,
                    io.i as c_long as c_ulong as i64,
                    0,
                    0,
                    0.0,
                    0.0,
                    0.0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                );
                0
            }
            _ => 0,
        };
        r as i32
    }
}
