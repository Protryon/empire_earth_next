//! `EEScenarioManager.cpp` host functions answered directly in Rust (sim round 2).
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use core::ffi::c_void;
use core::ptr::{addr_of, null_mut};

use ee_audio::sound::managerobj::{ee_sound_manager_set_latency, ee_sound_manager_stop_all_one_shots};
use ee_base::math::types::Ge3DPoint;
use ee_render::ge::smallobj::ee_ge_win_size;
use ee_sim::scenario::cinematic::*;
use ee_sim::scenario::elements::ee_scenario_message_clone;
use ee_sim::scenario::manager_compose::*;
use ee_sim::scenario::round::*;
use ee_sim::scenario::sm_capture::CapturePhysics;
use ee_sim::scenario::world_route::ee_scenario_f32_bits;

use crate::app::camera::{EeAppCameraMove, EE_APP_CAMERA_NO_UNIT};
use crate::gamecpp::app_direct;
use crate::gamecpp::camera_io;
use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::globals as g;
use crate::gamecpp::records::{g_fields, g_physics_saved, g_player, g_rts, g_world, rts};
use crate::gamecpp::{wstr, P};
use crate::physics::ee_physics_out_of_synch_checksum;

pub(crate) fn camera_move_to(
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
                crate::rts::units::unit_handle_id(rts(u))
            }
        };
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
        camera_io::move_to(&m);
    }
    #[cfg(test)]
    let _ = (unit_a, loc_a, flag_a, duration, unit_b, loc_b, flag_b, zoom, yaw, pitch);
}

pub(crate) fn graphics_post(msg: u32, value: usize) {
    let gfx = g::get!(gGraphics) as usize;
    if gfx != 0 {
        crate::rts::graphics::post_direct(gfx, msg, (value, 0));
    }
}

enum ScCmd<'a> {
    WinSize(usize, bool),
    #[cfg(not(test))]
    PostDialog(&'a ee_sim::scenario::elements::EESMDialogMessage),
}

fn exec_sc(cmd: ScCmd<'_>) -> i64 {
    // SAFETY: the game owns the live window during the size query
    unsafe {
        match cmd {
            ScCmd::WinSize(win, height) => ee_ge_win_size(super::cppobj_plain(win), height) as i64,
            #[cfg(not(test))]
            ScCmd::PostDialog(msg) => {
                crate::screens::ui_objects::ui_post_with(0x422, || {
                    core::ptr::without_provenance_mut(ee_scenario_message_clone(msg) as usize)
                });
                0
            }
        }
    }
}

/// cbindgen:ignore
pub(crate) fn round_op(
    op: u32,
    a: i64,
    b: i64,
    _time: f32,
    msg: Option<&ee_sim::scenario::elements::EESMDialogMessage>,
) -> i64 {
    match op {
        EE_SCENARIO_ROUND_TICK_SECONDS => ee_scenario_f32_bits(g_physics_saved().mTickSeconds),
        EE_SCENARIO_ROUND_DIALOG_PAUSED => {
            (!g::have!(gCommunications)
                || crate::gamecpp::net::global().get(ee_net::net::ffi_comms::EeNetCommsField::IsGamePaused) != 0)
                as i64
        }
        EE_SCENARIO_ROUND_LINE_START => {
            let s = g_rts().mLine.start;
            ((s.x.to_bits() as u64) | ((s.y.to_bits() as u64) << 32)) as i64
        }
        EE_SCENARIO_ROUND_SIDE_SCROLL_SPEED => ee_scenario_f32_bits(gobj::with_pref(|p| p.mSideScrollSpeed)),
        EE_SCENARIO_ROUND_CAMERA_SET_START => {
            let mut s = g_rts().mLine.start;
            s.x = f32::from_bits(a as u32);
            s.y = f32::from_bits(b as u32);
            #[cfg(not(test))]
            camera_io::set_location(&s, false, true);
            0
        }
        EE_SCENARIO_ROUND_LETTERBOX => ee_scenario_f32_bits(g::get!(gF4BE374)),
        EE_SCENARIO_ROUND_LATENCY => {
            let sm = g::get!(gSoundManager) as usize;
            ee_sound_manager_set_latency(sm, a as i32 as u32);
            0
        }
        EE_SCENARIO_ROUND_POST_HIDE => {
            crate::screens::ui_objects::UiSignal::HideMessages.post();
            0
        }
        EE_SCENARIO_ROUND_STOP_SOUNDS => {
            let sm = g::get!(gSoundManager) as usize;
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
            crate::screens::ui_objects::ui_post(0x419, crate::screens::ui_objects::main_game_form(), null_mut());
            0
        }
        EE_SCENARIO_ROUND_FORM_UI_STATE => {
            #[cfg(not(test))]
            crate::screens::main_form_ffi::set_ui_state_of(
                crate::screens::ui_objects::main_game_form(),
                a as u32 as i64,
            );
            0
        }
        EE_SCENARIO_ROUND_FORM_CURSOR_LOCK => {
            let locked = a != 0;
            crate::gamecpp::records::with_main_form(|r| r.mIsCursorLocked = locked);
            locked as i64
        }
        EE_SCENARIO_ROUND_MOUSE_POINTER => {
            ee_render::gfx::input_views::set_mouse_pointer(a as i32);
            a as i32 as i64
        }
        EE_SCENARIO_ROUND_MOUSE_CENTER => {
            let win = g::get!(gGameWindow) as usize;
            let x = (exec_sc(ScCmd::WinSize(win, false)) / 2) as f32;
            let y = (exec_sc(ScCmd::WinSize(win, true)) / 2) as f32;
            ee_render::gfx::input_views::set_mouse_position(ee_base::records::Ge2DPoint { x, y });
            0
        }
        EE_SCENARIO_ROUND_POST_DIALOG => {
            #[cfg(not(test))]
            if let Some(msg) = msg {
                exec_sc(ScCmd::PostDialog(msg));
            }
            0
        }
        EE_SCENARIO_ROUND_MESSAGE_MOVE_TO | EE_SCENARIO_ROUND_MESSAGE_MOVE_TO_FACING => {
            if let Some(msg) = msg {
                #[allow(clippy::unnecessary_cast)]
                let u = ee_sim::world::game_hooks::world_unit(msg.mFields.mUnitID as u32) as usize;
                let off = Ge3DPoint { x: -10000.0, y: 0.0, z: 0.0 };
                let (ub, yaw) =
                    if op == EE_SCENARIO_ROUND_MESSAGE_MOVE_TO_FACING { (u, 3.1415927f32) } else { (0, 0.0f32) };
                camera_move_to(u, off, true, msg.mFields.mScrollSpeed as f32, ub, off, false, 0.1, yaw, 0.0);
            }
            0
        }
        EE_SCENARIO_ROUND_MEDIA_UNLOAD => {
            #[cfg(not(test))]
            {
                let pl = g_player(a as u32 as usize);
                ee_sim::units::host_fwd::player_class_media(
                    pl as u64,
                    b as i32,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                );
            }
            0
        }
        EE_SCENARIO_ROUND_MEDIA_TRACE => 0,
        _ => 0,
    }
}

/// Calculate a checksum without holding a physics record borrow across the simulation call.
pub(crate) fn capture_physics(query: CapturePhysics) -> u32 {
    let physics = g::get!(gPhysics);
    if let CapturePhysics::Checksum(flags) = query {
        return ee_physics_out_of_synch_checksum(physics, false, flags);
    }
    if physics.is_null() {
        return 0;
    }
    let ph = crate::gamecpp::records::physics_obj(physics as P);
    if let CapturePhysics::Seed = query {
        return ph.random.seed;
    }
    if let CapturePhysics::RestoreChecksum(saved) = query {
        ph.members.mLastOutOfSynchChecksum = saved;
    }
    ph.members.mLastOutOfSynchChecksum
}

/// The campaign's sound folder ("" outside a campaign).
fn sme_sound_path() -> Vec<u8> {
    let opts = crate::gamecpp::records::world_options_ptr(g_world());
    let fields = crate::gamecpp::records::world_options_mut(g_world());
    if !wstr::bytes(opts + gobj::OPT_CAMPAIGN_NAME).is_empty() && fields.mCampaignChecksum > 0 {
        wstr::narrow::bytes(addr_of!(gobj::gU52A280) as usize)
    } else {
        Vec::new()
    }
}

impl ee_sim::scenario::effect_bindings::EffectBindings for Game {
    fn acknowledge(player: u64, sound: u64) {
        super::utilities::ee_gamecpp_play_for_local(player as *mut c_void, sound as *mut c_void);
    }
    fn play_creation_sound(sound: u64) {
        super::unit_media::ee_units_snd_play_sample(sound, 0.0, 0.0, 1.0, true, false);
    }
    fn sound_path() -> Vec<u8> {
        sme_sound_path()
    }
    fn load_sound(path: &[u8]) -> (u32, u32) {
        super::startup::load_sound(path, false)
    }
    fn chat_log(text: &[u8], color: u32) {
        wstr::add_chat_line([0.0, 0.0, 0.0], b"", text, color, 1);
    }
    fn display(text: &[u8]) {
        super::server_direct::display_message(text, false, true);
    }
    fn graphic(index: u32) -> usize {
        ee_render::gfx::geffect_table::ee_gfx_geffect_get(index) as usize
    }
    fn load_graphic(graphic: usize) {
        crate::preload_media::effect_load(graphic, false);
    }
    fn unload_graphic(graphic: usize) {
        crate::preload_media::effect_unload(graphic);
    }
    fn weather(tiles: &[[i32; 2]], graphic: usize) {
        super::fx_world::ee_gamecpp_fw_weather(super::fx_world::current(), tiles, graphic as *mut c_void, null_mut());
    }
    fn placed(point: &Ge3DPoint, graphic: usize) {
        super::fx_world::ee_gamecpp_fw_placed(super::fx_world::current(), point, graphic as *mut c_void, null_mut());
    }
    fn between(units: [u64; 2], graphic: usize) {
        super::fx_world::ee_gamecpp_fw_between_units(
            super::fx_world::current(),
            units[0] as *mut c_void,
            units[1] as *mut c_void,
            graphic as *mut c_void,
            null_mut(),
        );
    }
    fn on_unit(unit: u64, graphic: usize) {
        super::fx_world::ee_gamecpp_fw_unit_effect(
            super::fx_world::current(),
            unit as *mut c_void,
            graphic as *mut c_void,
            null_mut(),
            false,
            0,
            0,
        );
    }
    fn needs_media(node: ee_sim::ids::TechNodeId) -> bool {
        crate::tech_tree::load::ee_gamecpp_tech_needs_unit_media(node, true)
    }
}
