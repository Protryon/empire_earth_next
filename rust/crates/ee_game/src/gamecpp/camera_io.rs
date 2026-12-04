//! The camera's host (game core lane, round 11, lane B; was EECameraControl.cpp's `EECameraHost`, `EECameraUnit`
//! and `AddKey`): ee_game app camera_ffi.rs's callback answered in Rust, each C++ call or member a one-statement
//! case of EECameraControl.cpp's `EECore10OpD7` ([`super::EeGameCpp`]'s `Ec` and `Dk` ops). The context is the
//! camera; a unit is resolved from its id each call (NULL for none or one that no longer resolves).
//!
//! The camera runs on the UI thread and the physics thread's update (the tour draws it; the app capture profile
//! compares CAMU).
#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::ffi::{c_long, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};

use ee_base::math::types::Ge3DPoint;

use crate::app::camera::{
    EeAppCameraFields, EE_APP_CAMERA_ALIVE, EE_APP_CAMERA_CINEMATIC, EE_APP_CAMERA_EXISTS, EE_APP_CAMERA_FAR_REAR,
    EE_APP_CAMERA_FREE, EE_APP_CAMERA_HAS_MAP, EE_APP_CAMERA_NO_UNIT, EE_APP_CAMERA_ON_MAP, EE_APP_CAMERA_ORTHOGRAPHIC,
    EE_APP_CAMERA_UNIT_A, EE_APP_CAMERA_UNIT_B,
};
use crate::app::camera_ffi::*;

use super::camera_host::ee_gamecpp_camera_unit_point;
use super::{h, hd, ptr, O, P};

/// The tile coordinate of a unit off the map.
const OFF_MAP: c_long = -10000;

/// The world's camera (the one `EECameraControl`, gWorld's): the object (the host's context) and its record.
static CAMERA: AtomicUsize = AtomicUsize::new(0);
static FIELDS: AtomicUsize = AtomicUsize::new(0);
/// `EECameraControl()`: the plain members' defaults, no followed unit; the camera is the world's from here on.
///
/// # Safety
/// `camera` is the EECameraControl being constructed and `rec` its record.
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_camera_new(camera: *mut c_void, rec: *mut EeAppCameraFields) {
    // SAFETY: the caller's record
    unsafe { ee_app_camera_default(rec) };
    CAMERA.store(camera as usize, Ordering::Relaxed);
    FIELDS.store(rec as usize, Ordering::Relaxed);
    set_unit(EE_APP_CAMERA_UNIT_A, EE_APP_CAMERA_NO_UNIT);
    set_unit(EE_APP_CAMERA_UNIT_B, EE_APP_CAMERA_NO_UNIT);
    ee_sim::scenario::world_views::register_camera(scenario_camera);
}

/// The scenario's camera statements (ee_sim scenario world_views.rs `EE_SCENARIO_CAMERA_*`), on the world's camera.
fn scenario_camera(op: u32, a: i64) -> i64 {
    use ee_sim::scenario::world_views::*;
    match op {
        EE_SCENARIO_CAMERA_RESET_PATH => reset_path(),
        EE_SCENARIO_CAMERA_CLEAR_A => clear_unit_a(),
        EE_SCENARIO_CAMERA_CLEAR_B => clear_unit_b(),
        // SAFETY: the world's camera's record
        EE_SCENARIO_CAMERA_TURN_RESET => unsafe { (*fields()).mTurnYaw = 0.0 },
        EE_SCENARIO_CAMERA_SET_MODE => set_mode(a as c_long),
        EE_SCENARIO_CAMERA_SET_CHANGED => set_changed(),
        // SAFETY (the eight): `a` the caller's live point or transformation; the world's camera's record
        EE_SCENARIO_CAMERA_SET_OFFSET => unsafe {
            ee_app_camera_set_offset(fields(), cam(), ee_gamecpp_camera_host, a as usize as *const Ge3DPoint, true)
        },
        EE_SCENARIO_CAMERA_SET_LOCATION => set_location(a as usize as *const Ge3DPoint, true, false),
        EE_SCENARIO_CAMERA_SET_VIEW_TURN => unsafe {
            ee_app_camera_set_view_turn(fields(), cam(), ee_gamecpp_camera_host, a as usize as *const _, true)
        },
        EE_SCENARIO_CAMERA_SET_OFFSET_TURN => unsafe {
            ee_app_camera_set_offset_turn(fields(), cam(), ee_gamecpp_camera_host, a as usize as *const _, true)
        },
        EE_SCENARIO_CAMERA_GET_OFFSET => unsafe {
            ee_app_camera_point(fields(), 0, (*fields()).mFraction, a as usize as *mut Ge3DPoint)
        },
        EE_SCENARIO_CAMERA_GET_LOCATION => unsafe {
            ee_app_camera_point(fields(), 1, (*fields()).mFraction, a as usize as *mut Ge3DPoint)
        },
        EE_SCENARIO_CAMERA_GET_VIEW_TURN => unsafe {
            ee_app_camera_turn(fields(), 0, (*fields()).mFraction, a as usize as *mut _)
        },
        EE_SCENARIO_CAMERA_GET_OFFSET_TURN => unsafe {
            ee_app_camera_turn(fields(), 1, (*fields()).mFraction, a as usize as *mut _)
        },
        EE_SCENARIO_CAMERA_UPDATE => update(0.0),
        // SAFETY: as above
        EE_SCENARIO_CAMERA_MODE => return unsafe { (*fields()).mMode } as i64,
        EE_SCENARIO_CAMERA_ZOOM => return zoom().to_bits() as i64,
        EE_SCENARIO_CAMERA_SET_ZOOM => set_zoom(f32::from_bits(a as u32)),
        EE_SCENARIO_CAMERA_KEYS => return keys().len() as i64,
        // SAFETY: as above
        EE_SCENARIO_CAMERA_PATH_INDEX => return unsafe { (*fields()).mPathIndex } as i64,
        _ => {}
    }
    0
}

/// The world's camera's record.
pub(crate) fn fields() -> *mut EeAppCameraFields {
    FIELDS.load(Ordering::Relaxed) as *mut EeAppCameraFields
}

fn cam() -> *mut c_void {
    CAMERA.load(Ordering::Relaxed) as *mut c_void
}

/// The followed unit in `slot` (`mUnitA.Get()`): NULL for none or one that no longer resolves.
pub fn unit(slot: u32) -> P {
    crate::rts::units::ee_rts_unit_resolve(ee_app_camera_unit(slot)) as P
}

/// The camera's followed unit's handle in `slot`: its saved id, or none.
fn slot_unit(slot: u32) -> u32 {
    if unit(slot) != 0 {
        ee_app_camera_unit(slot)
    } else {
        EE_APP_CAMERA_NO_UNIT
    }
}

// ---- the world's camera by path (were the hosts' `gWorld.mCameraControl.X()` cases)

/// `ClearUnitA`.
pub fn clear_unit_a() {
    // SAFETY (each below): the world's camera and its host
    unsafe { ee_app_camera_clear_unit_a(fields(), cam(), ee_gamecpp_camera_host) }
}

/// `ClearUnitB`.
pub fn clear_unit_b() {
    unsafe { ee_app_camera_clear_unit_b(fields(), cam(), ee_gamecpp_camera_host) }
}

/// `ResetPath`.
pub fn reset_path() {
    unsafe { ee_app_camera_reset_path(fields(), cam(), ee_gamecpp_camera_host) }
}

/// `StartPath`.
pub fn start_path() {
    unsafe { ee_app_camera_start_path(fields(), cam(), ee_gamecpp_camera_host) }
}

/// `GetUnitTurn(unit, out)`: the offset turn that looks at the unit of handle id `id` (EE_APP_CAMERA_NO_UNIT: none).
pub fn unit_turn(id: u32, out: *mut ee_base::math::types::GeTransformation) {
    unsafe { crate::app::camera_ffi::ee_app_camera_unit_turn(fields(), cam(), ee_gamecpp_camera_host, id, out) }
}

/// `SetChanged`.
pub fn set_changed() {
    unsafe { ee_app_camera_set_changed(fields()) }
}

/// `GetZoom`.
pub fn zoom() -> f32 {
    // SAFETY: the world's camera's record
    unsafe { (*fields()).mZoom }
}

/// `SetZoom` (`ResetZoom` is `set_zoom(1.0)`).
pub fn set_zoom(zoom: f32) {
    unsafe { ee_app_camera_set_zoom(fields(), cam(), ee_gamecpp_camera_host, zoom) }
}

/// `SetMode`.
pub fn set_mode(mode: c_long) {
    unsafe { ee_app_camera_set_mode(fields(), cam(), ee_gamecpp_camera_host, mode) }
}

/// `Revolve(GE3DPoint(yaw, pitch, 0))`.
pub fn revolve(yaw: f32, pitch: f32) {
    unsafe { ee_app_camera_revolve(fields(), cam(), ee_gamecpp_camera_host, yaw, pitch) }
}

/// `Rotate(GE3DPoint(yaw, pitch, 0))`.
pub fn rotate(yaw: f32, pitch: f32) {
    unsafe { ee_app_camera_rotate(fields(), cam(), ee_gamecpp_camera_host, yaw, pitch) }
}

/// `Scroll`.
pub fn scroll(dx: f32, dy: f32) {
    unsafe { ee_app_camera_scroll(fields(), cam(), ee_gamecpp_camera_host, dx, dy) }
}

/// `Update`.
pub fn update(elapsed: f32) {
    unsafe { super::camera_host::ee_gamecpp_camera_update(cam(), elapsed) }
}

/// `GetLocation(mFraction, out)`.
pub fn location() -> Ge3DPoint {
    let mut out = Ge3DPoint::default();
    unsafe { ee_app_camera_point(fields(), 1, (*fields()).mFraction, &mut out) };
    out
}

/// `SetLocation`.
pub fn set_location(location: *const Ge3DPoint, immediate: bool, follow_terrain: bool) {
    unsafe { ee_app_camera_set_location(fields(), cam(), ee_gamecpp_camera_host, location, immediate, follow_terrain) }
}

/// `EECameraID`: a unit's handle id, or none.
fn unit_id(unit: P) -> u32 {
    if unit != 0 {
        // SAFETY: the live unit's record
        unsafe { crate::rts::units::ee_rts_unit_handle_id(crate::gamecpp::records::un_rts(unit)) }
    } else {
        EE_APP_CAMERA_NO_UNIT
    }
}

/// `Follow(unit, flag, duration, turn yaw, turn pitch)` (an EEUnit, or none).
pub fn follow(unit: P, flag: bool, duration: f32, yaw: f32, pitch: f32) {
    // SAFETY: the world's camera and its host
    unsafe { ee_app_camera_follow(fields(), cam(), ee_gamecpp_camera_host, unit_id(unit), flag, duration, yaw, pitch) }
}

/// `Follow(unit, mIsFollowingUnitB, 1, mTurnYaw, mTurnPitch)`: the swapped unit's successor (an EEUnit, or none).
pub fn follow_swapped(unit: P) {
    // SAFETY: the world's camera's record
    let c = unsafe { *fields() };
    follow(unit, c.mIsFollowingUnitB, 1.0, c.mTurnYaw, c.mTurnPitch);
}

// ---- the screens' camera calls (were EEScreens.cpp's, EEUIFMainGame.cpp's and EEUserInterface.cpp's shims)

/// `SetChanged`.
#[no_mangle]
pub extern "C" fn ee_screenscpp_camera_set_changed() {
    set_changed();
}

/// `SetLocation((x, y, z), flag1, flag2)`.
#[no_mangle]
pub extern "C" fn ee_screenscpp_camera_set_location(x: f32, y: f32, z: f32, immediate: bool, follow_terrain: bool) {
    set_location(&Ge3DPoint::new(x, y, z), immediate, follow_terrain);
}

/// `Follow(unit, follow, 1, 0, 0)`.
#[no_mangle]
pub extern "C" fn ee_screenscpp_camera_follow(unit: usize, flag: bool) {
    follow(unit, flag, 1.0, 0.0, 0.0);
}

/// `ClearUnitA`.
#[no_mangle]
pub extern "C" fn ee_screenscpp_camera_clear_unit_a() {
    clear_unit_a();
}

/// `ClearUnitB`.
#[no_mangle]
pub extern "C" fn ee_screenscpp_camera_clear_unit_b() {
    clear_unit_b();
}

/// `Update(seconds)`.
#[no_mangle]
pub extern "C" fn ee_screenscpp_camera_update(seconds: f32) {
    update(seconds);
}

/// A unit's state bits (`EE_APP_CAMERA_EXISTS`, `_ALIVE`, `_ON_MAP`): 0 for none.
pub fn unit_state(exists: bool, hit_points: c_long, tile_x: c_long, tile_y: c_long) -> u32 {
    if !exists {
        return 0;
    }
    EE_APP_CAMERA_EXISTS
        | if hit_points > 0 { EE_APP_CAMERA_ALIVE } else { 0 }
        | if tile_x != OFF_MAP && tile_y != OFF_MAP { EE_APP_CAMERA_ON_MAP } else { 0 }
}

/// The world's switches as the camera's flag bits.
pub fn switches(free: bool, far_rear: bool, cinematic: bool, orthographic: bool, has_map: bool) -> u32 {
    [
        (free, EE_APP_CAMERA_FREE),
        (far_rear, EE_APP_CAMERA_FAR_REAR),
        (cinematic, EE_APP_CAMERA_CINEMATIC),
        (orthographic, EE_APP_CAMERA_ORTHOGRAPHIC),
        (has_map, EE_APP_CAMERA_HAS_MAP),
    ]
    .iter()
    .fold(0, |bits, &(on, bit)| if on { bits | bit } else { bits })
}

fn on(op: O) -> bool {
    h(op, 0, &[]) != 0
}

/// The camera's host (camera_ffi.rs `EeAppCameraFn`): the context is the camera.
///
/// # Safety
/// `context` is a live EECameraControl and `io` the operation's record.
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_camera_host(context: *mut c_void, op: i32, io: *mut EeAppCameraIo) -> i32 {
    let _ = context;
    // SAFETY: the caller's record for the call
    let io = unsafe { &mut *io };
    let unit = if (EE_APP_CAMERA_OP_REFERENCE..=EE_APP_CAMERA_OP_HIDDEN).contains(&op) {
        crate::rts::units::ee_rts_unit_resolve(io.id) as P
    } else {
        0
    };
    let complex = if unit != 0 { crate::gamecpp::records::un(unit).mComplexUnit as P } else { 0 };
    match op {
        EE_APP_CAMERA_OP_UNIT => io.id = slot_unit(io.slot),
        EE_APP_CAMERA_OP_SET_UNIT => {
            set_unit(io.slot, io.id);
        }
        EE_APP_CAMERA_OP_REFERENCE => {
            crate::gamecpp::unit_reference(unit);
        }
        EE_APP_CAMERA_OP_DEREFERENCE => {
            crate::gamecpp::unit_dereference(unit);
        }
        EE_APP_CAMERA_OP_UNIT_STATE => {
            io.id = if unit == 0 {
                0
            } else {
                unit_state(
                    true,
                    (crate::gamecpp::records::un(unit).mHitPoints as i64) as c_long,
                    (crate::gamecpp::records::rts(unit).mTileX as i64) as c_long,
                    (crate::gamecpp::records::rts(unit).mTileY as i64) as c_long,
                )
            };
        }
        EE_APP_CAMERA_OP_CONTAINER => {
            if complex != 0 && !crate::gamecpp::records::cx(complex).mContainer.is_null() {
                // SAFETY: EEUnitHandleID of the live container
                io.id = unsafe {
                    crate::rts::units::ee_rts_unit_handle_id(crate::gamecpp::records::cx(complex).mContainer.cast())
                };
            }
        }
        EE_APP_CAMERA_OP_UNIT_POINT => {
            ee_gamecpp_camera_unit_point(unit as *mut c_void, ptr(&mut io.point) as usize as *mut c_void)
        }
        EE_APP_CAMERA_OP_UNIT_LOCATION => {
            io.flag = complex != 0
                && (crate::gamecpp::records::uc(crate::gamecpp::records::un(unit).mUnitClass as usize).mFacesCamera
                    as i64)
                    == 0;
            if io.flag {
                crate::gamecpp::gameops_direct::cx_location(complex, &[ptr(&mut io.t)], &[]);
            }
        }
        EE_APP_CAMERA_OP_FOLLOW_RATE => {
            io.flag = complex != 0 && !super::records::g_fields().mInCinematic;
            if io.flag {
                io.x = crate::gamecpp::records::cx(complex).mVelocity * super::records::g_rts().mGameSpeed;
            }
        }
        EE_APP_CAMERA_OP_HIDDEN => {
            io.flag = unit != 0
                && crate::gamecpp::gameops_direct::un_player(unit, &[], &[]) as usize
                    != crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as usize
                // SAFETY: EECombatIsSeenBy(unit, the current player, true) over the live unit
                && !unsafe {
                    ee_sim::combat::cg_query::ee_units_cgq_is_seen_by(
                        unit as u64,
                        crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as u64,
                        true,
                    )
                };
        }
        EE_APP_CAMERA_OP_KEY_COUNT => io.id = keys().len() as u32,
        EE_APP_CAMERA_OP_KEY => {
            if let Some(k) = keys().get(io.id as usize) {
                io.key = *k;
            }
        }
        EE_APP_CAMERA_OP_CLEAR_KEYS => keys().clear(),
        EE_APP_CAMERA_OP_FLAGS => {
            io.id = switches(
                crate::gamecpp::globals::get!(gFreeCamera),
                super::records::settings().mB5C6, // gFarRearClipping
                super::records::g_fields().mInCinematic,
                on(O::RoOrthographic),
                !super::records::g_rts().mMap.is_null(),
            );
        }
        EE_APP_CAMERA_OP_WORLD_TRANSFORMATION => {
            io.t = super::records::g_rts().mTransformation;
        }
        EE_APP_CAMERA_OP_WORLD_CAMERA_YAW => io.x = super::records::g_rts().mCameraYaw,
        EE_APP_CAMERA_OP_VALID_TILE => io.flag = mesh_valid(io.x, io.y, true),
        EE_APP_CAMERA_OP_VALID_POINT => io.flag = mesh_valid(io.x, io.y, false),
        EE_APP_CAMERA_OP_MESH_Z => io.z = crate::gamecpp::gameops_direct::mesh_z_f(0, &[], &[io.x, io.y]) as f32,
        EE_APP_CAMERA_OP_EDGE_PLANES => {
            let mesh = super::rast::world_mesh();
            // SAFETY: the world's live terrain mesh; its four edge planes (GetFrontPlane .. GetRightPlane)
            unsafe {
                io.planes.front = *ee_render::ge::tmobj::ee_ge_tm_plane(mesh, 0);
                io.planes.back = *ee_render::ge::tmobj::ee_ge_tm_plane(mesh, 1);
                io.planes.left = *ee_render::ge::tmobj::ee_ge_tm_plane(mesh, 2);
                io.planes.right = *ee_render::ge::tmobj::ee_ge_tm_plane(mesh, 3);
            }
        }
        EE_APP_CAMERA_OP_SCREEN_LINE => {
            super::map::ee_gamecpp_map_screen_line(&ee_base::math::types::Ge2DPoint { x: io.x, y: io.y }, &mut io.line);
        }
        EE_APP_CAMERA_OP_LOCATION_ON_LINE => {
            io.flag = !super::map_more::ee_gamecpp_map_location_on_line(
                super::records::g_rts().mMap.cast(),
                &io.line,
                &mut io.point,
                true,
            )
            .is_null();
        }
        EE_APP_CAMERA_OP_VIEWPORT => {
            io.x = hd(O::MpViewXCenter, 0, &[], &[]);
            io.y = hd(O::MpViewYCenter, 0, &[], &[]);
            // SAFETY: the game's viewport (Rust's storage, for the program's life)
            io.z = unsafe { (*super::rast::game_viewport()).half_height };
        }
        EE_APP_CAMERA_OP_VIEWPORT_CAMERA => {
            // SAFETY: as above (the camera's translation: GETransformation's GetX, GetY, GetZ)
            let camera = unsafe { (*super::rast::game_viewport()).camera.m };
            io.point.x = camera[0][3];
            io.point.y = camera[1][3];
            io.point.z = camera[2][3];
        }
        EE_APP_CAMERA_OP_FRONT_CLIPPING => io.x = hd(O::MpViewFrontClip, 0, &[], &[]),
        EE_APP_CAMERA_OP_SET_CLIPPING => {
            let viewport = super::rast::game_viewport();
            // SAFETY: the game's viewport (Rust's storage, for the program's life)
            unsafe {
                ee_render::geval::viewport_ffi::ee_ge_viewport_set_front(viewport, io.x);
                ee_render::geval::viewport_ffi::ee_ge_viewport_set_rear(viewport, io.y);
            }
        }
        _ => {}
    }
    0
}

/// `AddKey`: a key appended to the camera's path -> 0, or 5 while a path plays (the camera locked).
#[no_mangle]
pub extern "C" fn ee_gamecpp_camera_add_key(camera: *mut c_void, key: *const c_void) -> c_long {
    let _ = camera;
    // SAFETY: the camera's record
    let locked = unsafe { (*fields()).mLocked };
    if locked {
        return 5;
    }
    // SAFETY: the caller's live key (an EECameraKey: this record's layout)
    keys().push(unsafe { *(key as *const crate::app::camera::EeAppCameraKey) });
    0
}

/// The camera's path keys (the C++'s `EECameraControl::mKeys`, a `std::vector<EECameraKey>` at +0x04 of the
/// world's camera, whose standard-library size moved every later member of gWorld). One camera (gWorld's).
static KEYS: std::sync::Mutex<Vec<crate::app::camera::EeAppCameraKey>> = std::sync::Mutex::new(Vec::new());

pub(crate) fn keys() -> std::sync::MutexGuard<'static, Vec<crate::app::camera::EeAppCameraKey>> {
    KEYS.lock().unwrap_or_else(|e| e.into_inner())
}

/// `gWorld.GetMap()->mTerrainMesh->GetIsValidTile` (`tile`) or `GetIsValidPoint` at the floored coordinates.
pub(crate) fn mesh_valid(x: f32, y: f32, tile: bool) -> bool {
    // SAFETY: the world's live terrain mesh
    unsafe {
        ee_render::ge::tmobj::ee_ge_tm_is_valid(
            super::rast::world_mesh(),
            ee_base::math::um::floor_unsigned(x) as std::ffi::c_ulong,
            ee_base::math::um::floor_unsigned(y) as std::ffi::c_ulong,
            tile,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_units_state_bits() {
        assert_eq!(unit_state(false, 10, 0, 0), 0);
        assert_eq!(unit_state(true, 10, 3, 4), EE_APP_CAMERA_EXISTS | EE_APP_CAMERA_ALIVE | EE_APP_CAMERA_ON_MAP);
        assert_eq!(unit_state(true, 0, OFF_MAP, 4), EE_APP_CAMERA_EXISTS);
        assert_eq!(unit_state(true, 1, 4, OFF_MAP), EE_APP_CAMERA_EXISTS | EE_APP_CAMERA_ALIVE);
    }

    #[test]
    fn the_switches_bits() {
        assert_eq!(switches(false, false, false, false, false), 0);
        assert_eq!(
            switches(true, false, true, false, true),
            EE_APP_CAMERA_FREE | EE_APP_CAMERA_CINEMATIC | EE_APP_CAMERA_HAS_MAP
        );
        assert_eq!(switches(false, true, false, true, false), EE_APP_CAMERA_FAR_REAR | EE_APP_CAMERA_ORTHOGRAPHIC);
    }
}
