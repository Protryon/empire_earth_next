//! `EEScenarioManager.cpp` host functions answered directly in Rust (sim round 2).
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use core::cell::RefCell;
use core::ffi::{c_char, c_long, c_ulong, c_void, CStr};
use core::ptr::{addr_of, null_mut};

use ee_audio::sound::managerobj::{ee_sound_manager_set_latency, ee_sound_manager_stop_all_one_shots, EeSoundManager};
use ee_base::fs::path_obj::{self, EeFsPath};
use ee_base::fs::spec::{EeFsSpec, EeFsString};
use ee_base::math::types::Ge3DPoint;
use ee_base::ustring::{
    ee_ustring_init_text, ee_uwstring_append, ee_uwstring_assign, ee_uwstring_assign_text, ee_uwstring_text,
    EeUWideStringObj,
};
use ee_render::ge::cppobj;
use ee_render::ge::smallobj::ee_ge_win_size;
use ee_sim::scenario::cinematic::*;
use ee_sim::scenario::elements::{
    ee_scenario_media_section, ee_scenario_message_clone, ee_scenario_strings_push_text, EESMMediaStrings,
    EeScenarioManagerData, EeScenarioMessages,
};
use ee_sim::scenario::entry::{
    manager_lists, EeScenarioStreamContext, EeScenarioTextContext, EE_SCENARIO_EN_CAMPAIGN_PREFIX,
    EE_SCENARIO_EN_CAPTURE_SEED, EE_SCENARIO_EN_DATA_FIND, EE_SCENARIO_EN_MANAGER, EE_SCENARIO_EN_MANAGER_DATA,
    EE_SCENARIO_EN_MANAGER_MEDIA, EE_SCENARIO_EN_MANAGER_MESSAGES, EE_SCENARIO_EN_SAVE_VERSION,
    EE_SCENARIO_EN_STRING_APPEND_TEXT, EE_SCENARIO_EN_STRING_ASSIGN, EE_SCENARIO_EN_STRING_SET_TEXT,
    EE_SCENARIO_EN_STRING_TEXT, EE_SCENARIO_EN_UNIT_BY_ID, EE_SCENARIO_EN_VERIFY,
};
use ee_sim::scenario::fields::EeScenarioObjectFields;
use ee_sim::scenario::lists::EE_SCENARIO_LIST_OBJECTS;
use ee_sim::scenario::manager::EeScenarioManagerFields;
use ee_sim::scenario::manager_compose::*;
use ee_sim::scenario::round::*;
use ee_sim::scenario::sm_capture::*;
use ee_sim::scenario::stream::*;
use ee_sim::scenario::text::*;
use ee_sim::scenario::world_route::ee_scenario_f32_bits;
use ee_sim::world::layout::layout;

use crate::app::camera::{EeAppCameraKey, EeAppCameraMove, EE_APP_CAMERA_NO_UNIT};
use crate::app::camera_ffi::{ee_app_camera_move_to, ee_app_camera_set_location};
use crate::gamecpp::app_direct;
use crate::gamecpp::camera_io;
use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::globals as g;
use crate::gamecpp::persistent::Pf;
use crate::gamecpp::records::{g_fields, g_physics_saved, g_player, g_rts, g_world, rts};
use crate::gamecpp::{wstr, P};
use crate::physics::{ee_physics_out_of_synch_checksum, EePhysicsObject};
use crate::rts::graphics::EeRtsGraphicsFields;
use crate::rts::mouse::EeRtsMouseFields;

/// `EEScenarioManager` layout (ee/EEScenarioManager.h; no vtable, pure `#[repr(C)]`).
/// cbindgen:ignore
#[repr(C)]
#[allow(non_snake_case)]
pub(crate) struct EeScenarioManagerLayout {
    pub mFields: EeScenarioManagerFields,
    pub mK008: EeAppCameraKey,
    pub mData: EeScenarioManagerData,
    pub mMessages: EeScenarioMessages,
    pub mMediaStrings: EESMMediaStrings,
}

/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    use core::ffi::{c_char, c_ulong, c_void};
    extern "C" {
        pub fn ee_scenariocpp_entry_vec(op: u32, p: *mut c_void, a: i64, b: i64) -> i64;
        pub fn ee_scenariocpp_capture_cpp(op: u32, p: *const c_void, a: i64, b: i64) -> i64;
        pub fn ee_scenariocpp_host_world_cpp(run: *mut c_void, op: u32, a: *const i64) -> i64;
        pub fn ee_scenariocpp_player_set_result(player: *mut c_void, result: c_ulong);
        pub fn ee_units_ub_body(what: i32, a: u64, b: u64, c: i64, d: i64, e: i64) -> i64;
        pub fn ee_units_upgrade_media(
            media: *const ee_sim::units::upgrade_media::EeUnitsUpgradeMedia,
            op: i32,
            arg: core::ffi::c_long,
            value: *mut c_void,
        ) -> u64;
        pub fn ee_error_verify(file: *const c_char, line: c_ulong, expr: *const c_char);
        pub fn ee_uwstring_load_file(s: *mut c_void, file: *mut c_void) -> i32;
        pub fn ee_uwstring_save_file(s: *const c_void, file: *mut c_void) -> i32;
        pub fn ee_units_gq_len(q: *const c_void) -> usize;
        pub fn ee_units_gq_get(q: *const c_void, i: usize) -> usize;
        pub fn ee_screens_ui_post(ui: *const c_void, msg: u32, p1: *mut c_void, p2: *mut c_void) -> i32;
    }
}

pub(crate) unsafe fn camera_move_to(
    unit_a: usize,
    loc_a: Ge3DPoint,
    flag_a: bool,
    duration: f32,
    unit_b: usize,
    loc_b: Ge3DPoint,
    flag_b: bool,
    zoom: f32,
    yaw: f32,
    pitch: f32,
) {
    #[cfg(not(test))]
    {
        let id = |u: usize| -> u32 {
            if u == 0 {
                EE_APP_CAMERA_NO_UNIT
            } else {
                crate::rts::units::ee_rts_unit_handle_id(ee_sim::units::rec::rts(u as u64))
            }
        };
        let cam = camera_io::fields();
        let m = EeAppCameraMove {
            unit_a: id(unit_a),
            location_a: loc_a,
            flag_a,
            duration,
            unit_b: id(unit_b),
            location_b: loc_b,
            flag_b,
            zoom,
            turn_yaw: yaw,
            turn_pitch: pitch,
        };
        ee_app_camera_move_to(cam, cam.cast(), camera_io::ee_gamecpp_camera_host, &m);
    }
    #[cfg(test)]
    let _ = (unit_a, loc_a, flag_a, duration, unit_b, loc_b, flag_b, zoom, yaw, pitch);
}

pub(crate) unsafe fn graphics_post(msg: u32, value: usize) {
    let gfx = *addr_of!(g::gGraphics) as *const EeRtsGraphicsFields;
    if !gfx.is_null() {
        ee_base::ts::ee_ts_thread_post((*gfx).mThread.cast(), msg, value as *mut c_void, null_mut(), true);
    }
}

static mut ROUND_START: Ge3DPoint = Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 };

/// cbindgen:ignore
#[export_name = "ee_scenariocpp_round_op"]
unsafe extern "C" fn round_op(mgr: *mut c_void, op: u32, a: i64, _b: i64, _time: f32) -> i64 {
    let m = mgr as *mut EeScenarioManagerLayout;
    match op {
        EE_SCENARIO_ROUND_TICK_SECONDS => ee_scenario_f32_bits(g_physics_saved().mTickSeconds),
        EE_SCENARIO_ROUND_DIALOG_PAUSED => {
            let comm = *addr_of!(g::gCommunications);
            (comm.is_null()
                || crate::gamecpp::net::global().get(ee_net::net::ffi_comms::EeNetCommsField::IsGamePaused) != 0)
                as i64
        }
        EE_SCENARIO_ROUND_LINE_START => {
            ROUND_START = g_rts().mLine.start;
            core::ptr::addr_of_mut!(ROUND_START) as usize as i64
        }
        EE_SCENARIO_ROUND_SIDE_SCROLL_SPEED => ee_scenario_f32_bits(gobj::pref().mSideScrollSpeed),
        EE_SCENARIO_ROUND_CAMERA_SET_START => {
            #[cfg(not(test))]
            {
                let cam = camera_io::fields();
                ee_app_camera_set_location(
                    cam,
                    cam.cast(),
                    camera_io::ee_gamecpp_camera_host,
                    core::ptr::addr_of!(ROUND_START),
                    false,
                    true,
                );
            }
            0
        }
        EE_SCENARIO_ROUND_LETTERBOX => ee_scenario_f32_bits(*addr_of!(g::gF4BE374)),
        EE_SCENARIO_ROUND_LATENCY => {
            let sm = *addr_of!(g::gSoundManager) as *const EeSoundManager;
            ee_sound_manager_set_latency(sm, a as c_long as u32);
            0
        }
        EE_SCENARIO_ROUND_POST_HIDE => {
            #[cfg(not(test))]
            sys::ee_screens_ui_post((*addr_of!(g::gUserInterface)).cast(), 0x432, null_mut(), null_mut());
            0
        }
        EE_SCENARIO_ROUND_STOP_SOUNDS => {
            let sm = *addr_of!(g::gSoundManager) as *const EeSoundManager;
            ee_sound_manager_stop_all_one_shots(sm);
            0
        }
        EE_SCENARIO_ROUND_LETTERBOX_OUT => {
            graphics_post(0x509, 3000);
            0
        }
        EE_SCENARIO_ROUND_LETTERBOX_IN => {
            graphics_post(0x508, 3000);
            0
        }
        EE_SCENARIO_ROUND_FADE_IN => {
            graphics_post(0x506, 0);
            0
        }
        EE_SCENARIO_ROUND_SAVE_GAME_SPEED => {
            let s = g_rts().mGameSpeed;
            g_fields().mSavedGameSpeed = s;
            ee_scenario_f32_bits(s)
        }
        EE_SCENARIO_ROUND_RESTORE_GAME_SPEED => {
            app_direct::set_game_speed(g_world(), g_fields().mSavedGameSpeed);
            0
        }
        EE_SCENARIO_ROUND_CLOSE_MAIN_FORM => {
            #[cfg(not(test))]
            {
                let form = crate::screens::ui_objects::main_game_form();
                sys::ee_screens_ui_post((*addr_of!(g::gUserInterface)).cast(), 0x419, form, null_mut());
            }
            0
        }
        EE_SCENARIO_ROUND_FORM_UI_STATE => {
            #[cfg(not(test))]
            crate::screens::main_form_ffi::set_ui_state_of(
                crate::screens::ui_objects::main_game_form(),
                a as c_ulong as i64,
            );
            0
        }
        EE_SCENARIO_ROUND_FORM_CURSOR_LOCK => {
            let locked = a != 0;
            if let Some(rec) = crate::screens::main_form_fields::record(crate::screens::ui_objects::main_game_form()) {
                (*rec).mIsCursorLocked = locked;
            }
            locked as i64
        }
        EE_SCENARIO_ROUND_MOUSE_POINTER => {
            let mouse = *addr_of!(g::gMouse) as *mut EeRtsMouseFields;
            (*mouse).mPointer = a as c_long;
            (*mouse).mPointer as i64
        }
        EE_SCENARIO_ROUND_MOUSE_CENTER => {
            let win = *addr_of!(g::gGameWindow) as usize;
            let x = (ee_ge_win_size(cppobj::plain(win), false) / 2) as f32;
            let y = (ee_ge_win_size(cppobj::plain(win), true) / 2) as f32;
            let mouse = *addr_of!(g::gMouse) as *mut EeRtsMouseFields;
            (*mouse).mPosition = ee_base::records::Ge2DPoint { x, y };
            ee_render::gfx::ffi::ee_gfx_mouse_clamp(&mut (*mouse).mPosition, &(*mouse).mBounds);
            0
        }
        EE_SCENARIO_ROUND_POST_DIALOG => {
            #[cfg(not(test))]
            {
                let msg = (*m).mMessages.mData.add(a as usize);
                let cloned = ee_scenario_message_clone(msg);
                sys::ee_screens_ui_post((*addr_of!(g::gUserInterface)).cast(), 0x422, cloned.cast(), null_mut());
            }
            0
        }
        EE_SCENARIO_ROUND_MESSAGE_MOVE_TO | EE_SCENARIO_ROUND_MESSAGE_MOVE_TO_FACING => {
            let msg = &*(*m).mMessages.mData.add(a as usize);
            let u = ee_sim::world::game_hooks::world_unit(msg.mFields.mUnitID) as usize;
            let off = Ge3DPoint { x: -10000.0, y: 0.0, z: 0.0 };
            let (ub, yaw) =
                if op == EE_SCENARIO_ROUND_MESSAGE_MOVE_TO_FACING { (u, 3.1415927f32) } else { (0, 0.0f32) };
            camera_move_to(u, off, true, msg.mFields.mScrollSpeed as f32, ub, off, false, 0.1, yaw, 0.0);
            0
        }
        EE_SCENARIO_ROUND_MEDIA_UNLOAD => {
            #[cfg(not(test))]
            {
                let entry = &*(*m).mData.mUnitClassMedia.mData.add(a as usize);
                let pl = g_player(entry.mPlayer as c_ulong as usize);
                ee_sim::units::host_fwd::player_class_media(
                    pl as u64,
                    entry.mUnitClass,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                );
            }
            0
        }
        EE_SCENARIO_ROUND_MEDIA_TRACE => 0,
        _ => 0,
    }
}

thread_local! {
    static TEXT_BUF: RefCell<[c_char; 0x200]> = const { RefCell::new([0; 0x200]) };
    static TEXT_FMT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static TEXT_MSG: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// cbindgen:ignore
#[export_name = "ee_scenariocpp_text_op"]
unsafe extern "C" fn text_op(
    ctx: *mut EeScenarioTextContext,
    op: u32,
    slot: u32,
    value: c_long,
    _element: *mut c_void,
    text: *const c_char,
    text2: *const c_char,
) -> *mut c_void {
    let m = (*ctx).manager as *mut EeScenarioManagerLayout;
    let file = if (*ctx).file.is_null() { null_mut() } else { (*((*ctx).file as *const EeFsSpec)).stream };
    match op {
        EE_SCENARIO_TEXT_OP_PLAYER_NAME => {
            let pl = g_player(value as c_ulong as usize);
            if pl == 0 {
                null_mut()
            } else {
                ee_uwstring_text((*ee_sim::units::player_objects::names_of(pl as u64)).mName.rec) as *mut c_void
            }
        }
        EE_SCENARIO_TEXT_OP_SET_PLAYER_NAME => {
            let pl = g_player(value as c_ulong as usize);
            ee_uwstring_assign_text((*ee_sim::units::player_objects::names_of(pl as u64)).mName.rec, text);
            null_mut()
        }
        EE_SCENARIO_TEXT_OP_WRITE => {
            if libc::fprintf(file.cast(), c"%s".as_ptr(), text) < 0 {
                null_mut()
            } else {
                ctx.cast()
            }
        }
        EE_SCENARIO_TEXT_OP_EOF => {
            if libc::feof(file.cast()) != 0 {
                ctx.cast()
            } else {
                null_mut()
            }
        }
        EE_SCENARIO_TEXT_OP_READ => TEXT_BUF.with(|b| {
            let mut buf = b.borrow_mut();
            libc::fgets(buf.as_mut_ptr(), 0x200, file.cast()).cast()
        }),
        EE_SCENARIO_TEXT_OP_ERROR_FORMAT => {
            let mut s = EeUWideStringObj { rec: ee_base::ustring::ee_uwstring_new() };
            wstr::resource(&mut s as *mut EeUWideStringObj as P, value as c_ulong as i64);
            let p = ee_uwstring_text(s.rec);
            let mut v = if p.is_null() { Vec::new() } else { CStr::from_ptr(p).to_bytes().to_vec() };
            v.push(0);
            ee_base::ustring::ee_uwstring_delete(s.rec);
            TEXT_FMT.with(|f| *f.borrow_mut() = v);
            null_mut()
        }
        EE_SCENARIO_TEXT_OP_ERROR_PRINT_ID => {
            TEXT_FMT.with(|f| {
                let fmt = f.borrow();
                if fmt.is_empty() {
                    return;
                }
                let mut out = vec![0u8; 2048];
                libc::snprintf(out.as_mut_ptr().cast(), out.len(), fmt.as_ptr().cast(), value, text);
                TEXT_MSG.with(|m| *m.borrow_mut() = out);
            });
            null_mut()
        }
        EE_SCENARIO_TEXT_OP_ERROR_PRINT_TEXTS => {
            TEXT_FMT.with(|f| {
                let fmt = f.borrow();
                if fmt.is_empty() {
                    return;
                }
                let mut out = vec![0u8; 2048];
                libc::snprintf(out.as_mut_ptr().cast(), out.len(), fmt.as_ptr().cast(), text, text2);
                TEXT_MSG.with(|m| *m.borrow_mut() = out);
            });
            null_mut()
        }
        EE_SCENARIO_TEXT_OP_ERROR_PUSH => {
            TEXT_MSG.with(|msg| {
                let b = msg.borrow();
                let p = if b.is_empty() { c"".as_ptr() } else { b.as_ptr().cast() };
                ee_scenario_strings_push_text(&mut (*m).mData.mImportErrors, p);
            });
            null_mut()
        }
        EE_SCENARIO_TEXT_OP_MEDIA => {
            let sec = ee_scenario_media_section(&mut (*m).mMediaStrings, slot as c_ulong) as *const EeUWideStringObj;
            ee_uwstring_text((*sec).rec) as *mut c_void
        }
        EE_SCENARIO_TEXT_OP_SET_MEDIA => {
            let sec = ee_scenario_media_section(&mut (*m).mMediaStrings, slot as c_ulong) as *mut EeUWideStringObj;
            ee_uwstring_assign_text((*sec).rec, text);
            null_mut()
        }
        _ => null_mut(),
    }
}

/// cbindgen:ignore
#[export_name = "ee_scenariocpp_host_tiles"]
unsafe extern "C" fn host_tiles(_: *mut c_void, _: u32, _: i32, _: i32, _: i32, _: *mut c_void) {}

/// cbindgen:ignore
#[export_name = "ee_scenariocpp_stream_io"]
unsafe extern "C" fn stream_io(
    stream: *mut EeScenarioStreamContext,
    op: u32,
    slot: u32,
    _index: c_ulong,
    io_value: *mut c_void,
) -> i32 {
    let pf = Pf((*stream).file as usize);
    match op {
        EE_SCENARIO_IO_READ_ULONG => pf.read_ulong(io_value as *mut c_ulong) as i32,
        EE_SCENARIO_IO_READ_LONG => pf.read_long(io_value as *mut c_long) as i32,
        EE_SCENARIO_IO_READ_FLOAT => pf.read_f32(io_value as *mut f32) as i32,
        EE_SCENARIO_IO_READ_BOOL => pf.read_bool(io_value as *mut bool) as i32,
        EE_SCENARIO_IO_WRITE_ULONG => pf.write_ulong(*(io_value as *const c_ulong)) as i32,
        EE_SCENARIO_IO_WRITE_LONG => pf.write_long(*(io_value as *const c_long)) as i32,
        EE_SCENARIO_IO_WRITE_FLOAT => pf.write_f32(*(io_value as *const f32)) as i32,
        EE_SCENARIO_IO_WRITE_BOOL => pf.write_bool(*(io_value as *const bool)) as i32,
        EE_SCENARIO_IO_LOAD_STRING => {
            #[cfg(not(test))]
            {
                let s = *(*stream).strings.add(slot as usize) as *mut EeUWideStringObj;
                sys::ee_uwstring_load_file((*s).rec.cast(), (*stream).file)
            }
            #[cfg(test)]
            0
        }
        EE_SCENARIO_IO_SAVE_STRING => {
            #[cfg(not(test))]
            {
                let s = *(*stream).strings.add(slot as usize) as *const EeUWideStringObj;
                sys::ee_uwstring_save_file((*s).rec.cast(), (*stream).file)
            }
            #[cfg(test)]
            0
        }
        EE_SCENARIO_IO_LOADING_SCENARIO => crate::gamecpp::persist_save::ee_gamecpp_loading_scenario() as i32,
        _ => 0,
    }
}

/// cbindgen:ignore
#[export_name = "ee_scenariocpp_host_object"]
unsafe extern "C" fn host_object(_: *mut c_void, index: i32) -> *const EeScenarioObjectFields {
    let mgr = g_fields().mScenarioManager as *mut c_void;
    manager_lists(mgr).list(EE_SCENARIO_LIST_OBJECTS).get(index as c_ulong as usize).copied().unwrap_or(0)
        as *const EeScenarioObjectFields
}

/// cbindgen:ignore
#[export_name = "ee_scenariocpp_entry"]
unsafe extern "C" fn entry(op: u32, p: *mut c_void, a: i64, b: i64) -> i64 {
    match op {
        EE_SCENARIO_EN_MANAGER_DATA => &mut (*(p as *mut EeScenarioManagerLayout)).mData as *mut _ as usize as i64,
        EE_SCENARIO_EN_MANAGER_MEDIA => {
            &mut (*(p as *mut EeScenarioManagerLayout)).mMediaStrings as *mut _ as usize as i64
        }
        EE_SCENARIO_EN_MANAGER_MESSAGES => {
            &mut (*(p as *mut EeScenarioManagerLayout)).mMessages as *mut _ as usize as i64
        }
        EE_SCENARIO_EN_MANAGER => g_fields().mScenarioManager as usize as i64,
        EE_SCENARIO_EN_SAVE_VERSION => {
            ((gobj::kSaveGameMajorVersion as i64) << 32) | (gobj::kSaveGameMinorVersion as i64)
        }
        EE_SCENARIO_EN_UNIT_BY_ID => ee_sim::world::game_hooks::world_unit(a as c_ulong as u32) as usize as i64,
        EE_SCENARIO_EN_STRING_TEXT => ee_uwstring_text(wstr::state(p as usize)) as usize as i64,
        EE_SCENARIO_EN_STRING_SET_TEXT => {
            ee_uwstring_assign_text(wstr::state(p as usize), a as usize as *const c_char);
            0
        }
        EE_SCENARIO_EN_STRING_ASSIGN => {
            ee_uwstring_assign(wstr::state(p as usize), wstr::state(a as usize));
            0
        }
        EE_SCENARIO_EN_CAPTURE_SEED => capture(EE_SCENARIO_CAP_SEED, core::ptr::null(), 0, 0),
        EE_SCENARIO_EN_DATA_FIND => {
            let mut s = EeFsString::blank();
            ee_ustring_init_text(s.us(), a as usize as *const c_char);
            let path = cppobj::counted::<EeFsPath>(*addr_of!(g::gDataPath) as usize);
            let r = path_obj::ee_fs_path_find_file(path, &s, null_mut(), null_mut()) as i64;
            s.free();
            r
        }
        EE_SCENARIO_EN_CAMPAIGN_PREFIX => {
            let rec = (*(addr_of!(gobj::gU52A280) as *const EeFsString)).rec;
            ee_base::ustring::ee_ustring_text(rec) as usize as i64
        }
        EE_SCENARIO_EN_STRING_APPEND_TEXT => {
            ee_uwstring_append(wstr::state(p as usize), a as usize as *const c_char);
            0
        }
        EE_SCENARIO_EN_VERIFY => {
            #[cfg(not(test))]
            sys::ee_error_verify(p.cast(), a as c_ulong, b as usize as *const c_char);
            0
        }
        _ => {
            #[cfg(not(test))]
            return sys::ee_scenariocpp_entry_vec(op, p, a, b);
            #[cfg(test)]
            0
        }
    }
}

/// cbindgen:ignore
#[export_name = "ee_scenariocpp_capture"]
unsafe extern "C" fn capture(op: u32, p: *const c_void, a: i64, b: i64) -> i64 {
    match op {
        EE_SCENARIO_CAP_SEED => {
            let ph = *addr_of!(g::gPhysics) as *const EePhysicsObject;
            if ph.is_null() {
                0
            } else {
                (*ph).random[0] as i64
            }
        }
        EE_SCENARIO_CAP_MEDIA_SECTION => {
            let m = p as *mut EeScenarioManagerLayout;
            let sec = ee_scenario_media_section(&mut (*m).mMediaStrings, a as c_ulong) as *const EeUWideStringObj;
            ee_uwstring_text((*sec).rec) as usize as i64
        }
        EE_SCENARIO_CAP_LAST_SUM => {
            let ph = *addr_of!(g::gPhysics) as *const EePhysicsObject;
            (*ph).members.mLastOutOfSynchChecksum as i64
        }
        EE_SCENARIO_CAP_SUM => ee_physics_out_of_synch_checksum(*addr_of!(g::gPhysics), false, a as c_ulong) as i64,
        EE_SCENARIO_CAP_SET_LAST_SUM => {
            let ph = *addr_of!(g::gPhysics) as *mut EePhysicsObject;
            (*ph).members.mLastOutOfSynchChecksum = a as c_ulong;
            (*ph).members.mLastOutOfSynchChecksum as i64
        }
        EE_SCENARIO_CAP_FIRST_UNIT => {
            let list = (g_world() + layout().world_units_first as usize) as *const usize;
            *list as i64
        }
        EE_SCENARIO_CAP_NEXT_UNIT => {
            let node = rts(p as usize).mTileNode as *const usize;
            *node as i64
        }
        EE_SCENARIO_CAP_PLAYER_CIV_AVAILABLE => {
            let civ =
                crate::civilization::fields(ee_sim::units::player_objects::civilization_of(p as usize as u64) as P);
            civ.mAvailablePoints as i64
        }
        EE_SCENARIO_CAP_PLAYER_CIV_MAX => {
            let civ =
                crate::civilization::fields(ee_sim::units::player_objects::civilization_of(p as usize as u64) as P);
            civ.mMaxPoints as i64
        }
        EE_SCENARIO_CAP_QUEUE_LEN => {
            #[cfg(not(test))]
            {
                let t = ee_sim::world::view::WorldRead::begin();
                let q = ee_sim::world::view::UnitView::of(&t, p as usize as u64)
                    .and_then(|u| u.goal_queues().get(a as usize).copied())
                    .unwrap_or(0);
                sys::ee_units_gq_len(q as usize as *const c_void) as i64
            }
            #[cfg(test)]
            0
        }
        EE_SCENARIO_CAP_QUEUE_GOAL => {
            #[cfg(not(test))]
            {
                let t = ee_sim::world::view::WorldRead::begin();
                let q = ee_sim::world::view::UnitView::of(&t, p as usize as u64)
                    .and_then(|u| u.goal_queues().get(a as usize).copied())
                    .unwrap_or(0);
                sys::ee_units_gq_get(q as usize as *const c_void, b as usize) as i64
            }
            #[cfg(test)]
            0
        }
        _ => {
            #[cfg(not(test))]
            return sys::ee_scenariocpp_capture_cpp(op, p, a, b);
            #[cfg(test)]
            0
        }
    }
}

/// cbindgen:ignore
#[export_name = "ee_scenariocpp_capture_f"]
unsafe extern "C" fn capture_f(op: u32, _p: *const c_void) -> f64 {
    match op {
        EE_SCENARIO_CAP_TIME_OF_DAY => g_fields().mTimeOfDay as f64,
        _ => 0.0,
    }
}

thread_local! {
    static LIST_TEXT: RefCell<Option<EeUWideStringObj>> = const { RefCell::new(None) };
}

/// cbindgen:ignore
#[export_name = "ee_scenariocpp_list_op"]
unsafe extern "C" fn list_op(
    _ctx: *mut c_void,
    op: u32,
    list: u32,
    index: usize,
    _element: *mut c_void,
    _text: *const c_char,
) -> *mut c_void {
    use ee_sim::scenario::lists::{EE_SCENARIO_LIST_OP_MEDIA, EE_SCENARIO_LIST_OP_RESOURCE, EE_SCENARIO_LIST_OP_TEXT};
    match op {
        EE_SCENARIO_LIST_OP_RESOURCE => {
            LIST_TEXT.with(|cell| {
                let mut opt = cell.borrow_mut();
                let s = opt.get_or_insert_with(|| EeUWideStringObj { rec: ee_base::ustring::ee_uwstring_new() });
                wstr::resource(s as *mut EeUWideStringObj as P, index as c_ulong as i64);
            });
            null_mut()
        }
        EE_SCENARIO_LIST_OP_TEXT => LIST_TEXT.with(|cell| {
            let opt = cell.borrow();
            match opt.as_ref() {
                Some(s) => ee_uwstring_text(s.rec) as *mut c_void,
                None => c"".as_ptr() as *mut c_void,
            }
        }),
        EE_SCENARIO_LIST_OP_MEDIA => {
            #[cfg(not(test))]
            {
                let pl = g_player(list as usize);
                ee_sim::units::host_fwd::player_class_media(
                    pl as u64,
                    index as c_long,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                );
            }
            null_mut()
        }
        _ => null_mut(),
    }
}

/// cbindgen:ignore
#[export_name = "ee_scenariocpp_world_cu"]
unsafe extern "C" fn world_cu(ctx: *mut ee_sim::scenario::entry::EeScenarioHostContext, op: u32, a: *const i64) -> i64 {
    use ee_sim::scenario::unit_change::{
        EE_SCENARIO_CU_HIT_POINTS, EE_SCENARIO_CU_PAUSED, EE_SCENARIO_CU_SCALE, EE_SCENARIO_WORLD_CU_RANDOM,
    };
    let a = core::slice::from_raw_parts(a, 4);
    if op == EE_SCENARIO_WORLD_CU_RANDOM {
        return crate::rts::physics::ee_rts_physics_random_range(*addr_of!(g::gPhysics), a[0] as c_long, a[1] as c_long)
            as i64;
    }
    let unit = (*ctx).unit as usize;
    let complex = if unit != 0 { crate::gamecpp::records::un(unit).mComplexUnit as usize } else { 0 };
    #[cfg(not(test))]
    match a[0] {
        EE_SCENARIO_CU_HIT_POINTS => {
            ee_sim::units::eu_body::game::ee_units_eu_body(
                ee_sim::units::eu_body::EE_UNITS_EU_DO_SET_HIT_POINTS,
                unit as *mut c_void,
                a[1] as c_long as i64,
                0,
                0,
            );
        }
        EE_SCENARIO_CU_SCALE => {
            let scale = ee_sim::scenario::world_route::ee_scenario_bits_f32(a[1]);
            *((complex + ee_render::gfx::effect_reads::layout().complex_scale as usize) as *mut f32) = scale;
        }
        EE_SCENARIO_CU_PAUSED => {
            let anim = crate::gamecpp::records::cx(complex).mAnimation as i64;
            let frame =
                *((complex + ee_render::gfx::effect_reads::layout().complex_frame as usize) as *const c_ulong) as i64;
            ee_sim::units::cu_body::game::ee_units_cu_body(
                ee_sim::units::cu_body::EE_UNITS_CU_DO_SET_ANIMATION,
                complex as *mut c_void,
                anim,
                frame,
                i64::from(a[1] != 0),
            );
        }
        _ => {}
    }
    #[cfg(test)]
    let _ = complex;
    0
}

/// cbindgen:ignore
#[export_name = "ee_scenariocpp_world_read"]
unsafe extern "C" fn world_read(_ctx: *mut c_void, op: u32, a: *const i64) -> i64 {
    use ee_sim::scenario::read_compose::{EE_SCENARIO_RX_SET_CONTAINS, EE_SCENARIO_RX_UNIT_SET};
    let a = core::slice::from_raw_parts(a, 2);
    match op {
        EE_SCENARIO_RX_UNIT_SET => ee_sim::app::unit_sets::ee_unit_sets_get(a[0] as c_ulong as usize) as usize as i64,
        EE_SCENARIO_RX_SET_CONTAINS => {
            ee_sim::app::unit_sets::ee_unit_set_contains(a[0] as usize as *const _, a[1] as c_ulong as u32) as i64
        }
        _ => 0,
    }
}

/// cbindgen:ignore
#[export_name = "ee_scenariocpp_host_read"]
unsafe extern "C" fn host_read(_ctx: *mut c_void, op: u32, a: i32, b: i32, c: i32, d: i32) -> i64 {
    use ee_sim::scenario::host::*;
    let player_or_null = |idx: i32| -> usize {
        if (0..17).contains(&idx) {
            g_player(idx as usize)
        } else {
            0
        }
    };
    match op {
        EE_SCENARIO_READ_RANDOM => {
            crate::rts::physics::ee_rts_physics_random_range(*addr_of!(g::gPhysics), a as c_long, b as c_long) as i64
        }
        EE_SCENARIO_READ_POPULATION => {
            let pl = player_or_null(a);
            crate::gamecpp::msg_direct::player_econ(
                pl,
                ee_sim::units::player_econ::EE_UNITS_ECON_TOTAL_POPULATION,
                0,
                0,
                0,
                0,
                0.0,
                0,
            ) as c_long as i64
        }
        EE_SCENARIO_READ_POPULATION_LIMIT => {
            #[cfg(not(test))]
            {
                let pl = player_or_null(a);
                let Some(refs) = ee_sim::units::player::refs_of(pl as u64) else { return 0 };
                ee_sim::units::player_econ::ee_units_player_virtual(
                    &refs,
                    ee_sim::units::player::EE_UNITS_PLAYER_POPULATION_LIMIT,
                    null_mut(),
                    0,
                    0,
                    false,
                ) as c_long as i64
            }
            #[cfg(test)]
            0
        }
        EE_SCENARIO_READ_STATISTIC => {
            let pl = player_or_null(a);
            let stats = (*ee_sim::units::player_objects::statistics_of(pl as u64)).mStats;
            ee_sim::units::player_stats::ee_units_stats_value(stats, b as c_ulong, 1) as i64
        }
        EE_SCENARIO_READ_TIME_OF_DAY => ee_scenario_f32_bits(g_fields().mTimeOfDay),
        EE_SCENARIO_READ_DIFFICULTY => gobj::pref().mComputerPlayerDifficultyLevel as i64,
        EE_SCENARIO_READ_CONTINENT => {
            let cm = addr_of!(gobj::gContinentManager).cast::<ee_sim::astar::cm::EeAStarCmRecord>();
            ee_sim::astar::cm_inline::ee_astar_cm_continent_id_at(cm, a as c_long, b as c_long) as i64
        }
        EE_SCENARIO_READ_TOWN_CONTAINS => {
            let pl = g_player(a as usize);
            let lists = (*ee_sim::units::player_objects::objects_of(pl as u64)).mLists;
            let area = ee_sim::units::player_lists::ee_units_lists_at(
                lists,
                ee_sim::units::player_lists::EE_UNITS_LISTS_TOWNS,
                b as c_ulong as usize,
            ) as usize;
            let pt = ee_sim::astar::hull::EeHullPoint { x: c as c_long, y: d as c_long };
            ee_sim::astar::area_ops::ee_astar_area_hull_contains(
                area as *const ee_sim::astar::area::EeAStarAreaRecord,
                pt,
            ) as i64
        }
        EE_SCENARIO_READ_CATEGORY_IN_SET => {
            ee_sim::app::unit_sets::ee_unit_sets_contains(b as c_ulong as usize, a as c_long as u32) as i64
        }
        EE_SCENARIO_READ_UNIT_SET_COUNT => ee_sim::app::unit_sets::ee_unit_sets_count() as i64,
        ee_sim::scenario::objeval::EE_SCENARIO_READ_UNIT_SEEN_BY => {
            let u = ee_sim::world::game_hooks::world_unit(a as u32) as usize;
            let pl = g_player(b as usize);
            ee_sim::combat::cg_query::ee_units_cgq_is_seen_by(u as u64, pl as u64, false) as i64
        }
        _ => 0,
    }
}

/// cbindgen:ignore
#[export_name = "ee_scenariocpp_host_write"]
unsafe extern "C" fn host_write(_ctx: *mut c_void, op: u32, player: c_long, b: i64, c: i64, d: i64) {
    use ee_sim::scenario::player::{
        EE_SCENARIO_WRITE_ADD_TRIBUTE, EE_SCENARIO_WRITE_STATISTIC_ADD, EE_SCENARIO_WRITE_STATISTIC_SET,
    };
    if !(0..17).contains(&player) {
        return;
    }
    let pl = g_player(player as usize);
    match op {
        EE_SCENARIO_WRITE_ADD_TRIBUTE => {
            crate::gamecpp::msg_direct::add_tribute(pl, b as c_long, c as c_long, d as c_long);
        }
        EE_SCENARIO_WRITE_STATISTIC_ADD => {
            crate::gamecpp::msg_direct::statistics_record(pl, 1, b as c_long, c as c_long);
        }
        EE_SCENARIO_WRITE_STATISTIC_SET => {
            crate::gamecpp::msg_direct::statistics_record(pl, 0, b as c_long, c as c_long);
        }
        _ => {}
    }
}

/// `EESMEffectRun` head: `EeScenarioHostContext` followed by `EeScenarioRunState`.
#[repr(C)]
struct EeScenarioRunHead {
    ctx: ee_sim::scenario::entry::EeScenarioHostContext,
    state: ee_sim::scenario::run_state::EeScenarioRunState,
}

/// `ee_scenariocpp_world_atom` (was `EEScenarioManager.cpp`).
/// cbindgen:ignore
#[export_name = "ee_scenariocpp_world_atom"]
unsafe extern "C" fn world_atom(run: *mut c_void, op: u32, a: *const i64) -> i64 {
    use ee_sim::scenario::world_compose::*;
    let a = core::slice::from_raw_parts(a, 6);
    let head = &mut *(run as *mut EeScenarioRunHead);
    let unit = |id: i64| ee_sim::world::game_hooks::world_unit(id as u32) as usize;
    let unit_or_null = |id: i64| if id < 0 { 0 } else { unit(id) };
    let cx_of = |id: i64| crate::gamecpp::records::un(unit(id)).mComplexUnit as usize;
    let player = |idx: i64| g_player(idx as usize);
    let tech_of = |idx: i64| (*ee_sim::units::player_objects::objects_of(player(idx) as u64)).mTechnologies;
    let effect_tech = || (*(head.ctx.effect as *const ee_sim::scenario::fields::EeScenarioEffectFields)).mTechnology;
    match op {
        EE_SCENARIO_WX_FOUND_CAN_GATHER => {
            #[cfg(not(test))]
            {
                let u = unit(a[1]);
                let r = rts(u);
                ee_sim::units::eu_body::game::ee_units_eu_can_gather(
                    head.state.mFound[a[0] as usize],
                    u as *mut c_void,
                    r.mTileX as i64,
                    r.mTileY as i64,
                    1,
                    0,
                ) as i64
            }
            #[cfg(test)]
            0
        }
        EE_SCENARIO_WX_UGOAL_CAST => {
            let cal = head.state.lists().calamities[a[4] as usize];
            let g = ee_sim::units::goal_calls::ee_units_goal_new_call(
                11,
                true,
                ee_sim::units::rust_goal::EE_UNITS_GOAL_NEW_CALAMITY,
                cx_of(a[0]) as u64,
                unit_or_null(a[1]) as u64,
                a[2] as c_long as i64,
                a[3] as c_long as i64,
                cal as i64,
            );
            head.state.mUnitGoal = g as *mut _;
            g as i64
        }
        EE_SCENARIO_WX_UGOAL_FACE => {
            let loc =
                *((cx_of(a[0]) + layout().complex_location as usize) as *const ee_base::math::types::GeTransformation);
            let g = ee_sim::units::goal_calls::ee_units_goal_new_location(
                true,
                loc.m[3][0],
                loc.m[3][1],
                loc.m[3][2],
                true,
                true,
                ee_sim::scenario::world_route::ee_scenario_bits_f32(a[1]),
                false,
                0,
            );
            head.state.mUnitGoal = g as *mut _;
            g as i64
        }
        EE_SCENARIO_WX_ACKNOWLEDGE => {
            #[cfg(not(test))]
            {
                let u = ee_sim::units::group_host::ee_units_group_unit(head.state.mGroup, 0) as usize;
                let st = crate::gamecpp::records::un(u).mStats
                    as *mut ee_sim::world::stats_fields::EeUnitsUnitClassUpgradeLinks;
                let media = ee_sim::units::upgrade_media::EeUnitsUpgradeMedia {
                    slots: core::ptr::addr_of_mut!((*st).mButton).cast(),
                    busy: null_mut(),
                    fields: null_mut(),
                    upgrade: st.cast(),
                    player: null_mut(),
                };
                let snd = sys::ee_units_upgrade_media(
                    &media,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_ACKNOWLEDGE_SOUND,
                    -1,
                    null_mut(),
                ) as usize as *mut c_void;
                crate::gamecpp::utilities::ee_gamecpp_play_for_local(player(a[0]) as *mut c_void, snd);
            }
            0
        }
        EE_SCENARIO_WX_QUEUE_ADD_TIME => {
            let cx = cx_of(a[0]);
            let begin = *((cx + layout().complex_goal_queues as usize) as *const *const usize);
            let q = *begin.add(a[1] as usize) as *mut ee_sim::units::goals::EeUnitsGoalQueue;
            ee_sim::units::goals::ee_units_gq_timer(q, 1, a[2] as c_long);
            0
        }
        EE_SCENARIO_WX_CAL_CLEAR => {
            head.state.lists().calamities.clear();
            0
        }
        EE_SCENARIO_WX_NODE_IDS => {
            let tree = tech_of(a[0]).cast();
            let ids = &mut head.state.lists().node_ids;
            let n = ids.len();
            let add = crate::tech_tree::host::ee_gamecpp_tech_node_ids(tree, true, 0, null_mut(), 0);
            ids.resize(n + add, 0);
            crate::tech_tree::host::ee_gamecpp_tech_node_ids(tree, true, 0, ids.as_mut_ptr().add(n), add);
            0
        }
        EE_SCENARIO_WX_NODE_COUNT => head.state.lists().node_ids.len() as i64,
        EE_SCENARIO_WX_NODE_CALAMITY => {
            let id = head.state.lists().node_ids[a[1] as usize];
            let node = crate::tech_tree::objects::ee_gamecpp_tech_obj_get(tech_of(a[0]).cast(), id)
                as *const ee_sim::tech::nodes::EeTechNodeFields;
            (*(*node).mData).mCalamity as i64
        }
        EE_SCENARIO_WX_NODE_AVAILABLE => {
            let id = head.state.lists().node_ids[a[1] as usize];
            let node = crate::tech_tree::objects::ee_gamecpp_tech_obj_get(tech_of(a[0]).cast(), id)
                as *mut ee_sim::tech::nodes::EeTechNodeFields;
            let r = ee_sim::tech::nodes::EeTechNodeRef { obj: node.cast(), node, data: (*node).mData };
            i64::from(
                ee_sim::tech::nodes::ee_tech_walk_node(
                    (*node).mTree.cast(),
                    crate::tech_tree::host::ee_gamecpp_tech_host,
                    ee_sim::tech::nodes::EeTechNodeOp::IsAvailable,
                    (*node).mTree.cast(),
                    r,
                    0,
                    false,
                    null_mut(),
                ) != 0,
            )
        }
        EE_SCENARIO_WX_CAL_PUSH => {
            let lists = head.state.lists();
            let id = lists.node_ids[a[0] as usize];
            lists.calamities.push(id);
            0
        }
        EE_SCENARIO_WX_CAL_COUNT => head.state.lists().calamities.len() as i64,
        EE_SCENARIO_WX_CAL_CONTAINS => {
            let id = head.state.lists().calamities[a[2] as usize];
            let node = crate::tech_tree::objects::ee_gamecpp_tech_obj_get(tech_of(a[1]).cast(), id)
                as *const ee_sim::tech::nodes::EeTechNodeFields;
            let ut = (*ee_sim::units::rec::class(cx_of(a[0]) as u64)).mUnitType as c_long;
            i64::from(ee_sim::tech::nodes::ee_tech_node_classes_contains((*node).mData, ut))
        }
        EE_SCENARIO_WX_BEHAVIOR_IS => {
            let b = ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::UnitBehaviors, a[1] as usize);
            i64::from(crate::gamecpp::records::cx(cx_of(a[0])).mBehavior.cast::<c_void>() == b)
        }
        EE_SCENARIO_WX_SET_BEHAVIOR => {
            let b = ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::UnitBehaviors, a[1] as usize);
            crate::gamecpp::records::cx(cx_of(a[0])).mBehavior = b.cast();
            b as usize as i64
        }
        EE_SCENARIO_WX_SET_GAME_RESULT => {
            #[cfg(not(test))]
            sys::ee_scenariocpp_player_set_result(player(a[0]) as *mut c_void, a[1] as c_ulong);
            0
        }
        EE_SCENARIO_WX_TECH_REPLACE_QUEUED => {
            #[cfg(not(test))]
            {
                let node = crate::tech_tree::objects::ee_gamecpp_tech_obj_get(tech_of(a[0]).cast(), effect_tech())
                    as *const ee_sim::tech::nodes::EeTechNodeFields;
                let cls = crate::gamecpp::records::uc_at((*(*node).mData).mUnitClass as usize);
                sys::ee_units_ub_body(
                    ee_sim::units::uu_body::EE_UNITS_UB_DO_REPLACE_QUEUED_TECHNOLOGY,
                    player(a[0]) as u64,
                    cls as u64,
                    100000,
                    0,
                    0,
                );
            }
            0
        }
        EE_SCENARIO_WX_GFX_GET => {
            let eff = ee_render::gfx::geffect_table::ee_gfx_geffect_get(a[0] as c_ulong) as usize;
            head.state.lists().graphic = eff;
            if eff == 0 {
                0
            } else {
                (eff + layout().graphic_effect_fields as usize) as i64
            }
        }
        EE_SCENARIO_WX_GFX_LOAD => {
            crate::preload_media::effect_load(head.state.lists().graphic, false);
            0
        }
        EE_SCENARIO_WX_TILES_CLEAR => {
            head.state.lists().tiles.clear();
            0
        }
        EE_SCENARIO_WX_TILES_PUSH => {
            head.state.lists().tiles.push([a[0] as c_long, a[1] as c_long]);
            0
        }
        EE_SCENARIO_WX_WEATHER_CREATE => {
            let lists = head.state.lists();
            let ptr = if lists.tiles.is_empty() { null_mut() } else { lists.tiles.as_ptr().cast::<c_long>() };
            crate::gamecpp::fx_world::ee_gamecpp_fw_weather(
                crate::gamecpp::fx_world::current(),
                ptr,
                lists.tiles.len(),
                lists.graphic as *mut c_void,
                null_mut(),
            );
            0
        }
        EE_SCENARIO_WX_PLACED_CREATE => {
            let gfx = head.state.lists().graphic;
            crate::gamecpp::fx_world::ee_gamecpp_fw_placed(
                crate::gamecpp::fx_world::current(),
                &head.state.mPoint,
                gfx as *mut c_void,
                null_mut(),
            );
            0
        }
        EE_SCENARIO_WX_SET_2D_FROM_T => {
            let cx = crate::gamecpp::records::cx(cx_of(a[0]));
            let nx = head.state.mTransformation.m[3][0];
            let ny = head.state.mTransformation.m[3][1];
            if cx.mU0DC.x != nx || cx.mU0DC.y != ny {
                cx.mU0DC.x = nx;
                cx.mU0DC.y = ny;
            }
            0
        }
        EE_SCENARIO_WX_SELECTED_LOCALLY => {
            let cx = cx_of(a[0]);
            let pl = rts(cx).mPlayer as usize;
            let cur = g_player(g_fields().mCurrentPlayer as usize);
            if pl != cur {
                0
            } else {
                let grp = (*ee_sim::units::player_objects::objects_of(pl as u64)).mActiveGroup;
                i64::from(ee_sim::units::group_host::ee_units_group_contains(grp.cast(), cx as *mut c_void))
            }
        }
        EE_SCENARIO_WX_T_ORIENT_HEADING => {
            let loc =
                *((cx_of(a[0]) + layout().complex_location as usize) as *const ee_base::math::types::GeTransformation);
            let yaw = ee_base::math::ffi::ee_ge_um_arctan2(loc.m[1][0], loc.m[0][0]);
            ee_base::math::ffi::ee_ge_t_set_orientation(
                &mut head.state.mTransformation,
                4,
                yaw,
                head.state.mPitch,
                head.state.mRoll,
            );
            0
        }
        EE_SCENARIO_WX_T_SET_LOCATION => {
            let dst = (cx_of(a[0]) + layout().complex_location as usize) as *mut ee_base::math::types::GeTransformation;
            *dst = head.state.mTransformation;
            0
        }
        EE_SCENARIO_WX_TECH_NEEDS_MEDIA => {
            let node = crate::tech_tree::objects::ee_gamecpp_tech_obj_get(tech_of(a[0]).cast(), effect_tech())
                as *mut ee_sim::tech::nodes::EeTechNodeFields;
            i64::from(
                crate::tech_tree::load::ee_gamecpp_tech_needs_unit_media(node.cast(), true)
                    && !(*node).mIsUnitMediaLoaded,
            )
        }
        EE_SCENARIO_WX_TECH_LOAD_MEDIA => {
            #[cfg(not(test))]
            {
                let pl = player(a[0]);
                let node = crate::tech_tree::objects::ee_gamecpp_tech_obj_get(tech_of(a[0]).cast(), effect_tech())
                    as *const ee_sim::tech::nodes::EeTechNodeFields;
                let cls_id = (*(*node).mData).mUnitClass;
                ee_sim::units::host_fwd::player_class_media(
                    pl as u64,
                    cls_id,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                );
            }
            0
        }
        _ => 0,
    }
}

/// `ee_scenariocpp_host_world` (was `EEScenarioManager.cpp`).
/// cbindgen:ignore
#[export_name = "ee_scenariocpp_host_world"]
unsafe extern "C" fn host_world(run: *mut c_void, op: u32, a: *const i64) -> i64 {
    use ee_sim::scenario::effect::*;
    let args = core::slice::from_raw_parts(a, 6);
    let unit = |id: i64| ee_sim::world::game_hooks::world_unit(id as u32) as usize;
    match op {
        EE_SCENARIO_WORLD_CONVERT => {
            #[cfg(not(test))]
            sys::ee_units_ub_body(
                ee_sim::units::uu_body::EE_UNITS_UB_DO_CONVERT_UNIT,
                unit(args[0]) as u64,
                0,
                args[1],
                0,
                0,
            );
            0
        }
        EE_SCENARIO_WORLD_GFX_BETWEEN => {
            let head = &mut *(run as *mut EeScenarioRunHead);
            let gfx = head.state.lists().graphic;
            crate::gamecpp::fx_world::ee_gamecpp_fw_between_units(
                crate::gamecpp::fx_world::current(),
                unit(args[0]) as *mut c_void,
                unit(args[1]) as *mut c_void,
                gfx as *mut c_void,
                null_mut(),
            );
            0
        }
        EE_SCENARIO_WORLD_GFX_UNIT => {
            let head = &mut *(run as *mut EeScenarioRunHead);
            let gfx = head.state.lists().graphic;
            crate::gamecpp::fx_world::ee_gamecpp_fw_unit_effect(
                crate::gamecpp::fx_world::current(),
                unit(args[0]) as *mut c_void,
                gfx as *mut c_void,
                null_mut(),
                false,
                0,
                0,
            );
            0
        }
        EE_SCENARIO_WORLD_GFX_END => {
            let head = &mut *(run as *mut EeScenarioRunHead);
            crate::preload_media::effect_unload(head.state.lists().graphic);
            0
        }
        _ => {
            #[cfg(not(test))]
            {
                sys::ee_scenariocpp_host_world_cpp(run, op, a)
            }
            #[cfg(test)]
            0
        }
    }
}
