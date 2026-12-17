//! `EEScenarioManager.cpp` host functions answered directly in Rust (sim round 2).
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use core::ffi::c_void;
use core::ptr::{addr_of, null_mut};

use ee_base::math::types::Ge3DPoint;

use crate::app::camera::{EeAppCameraMove, EE_APP_CAMERA_NO_UNIT};
use crate::gamecpp::app_direct;
use crate::gamecpp::camera_io;
use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::globals as g;
use crate::gamecpp::records::{g_physics_saved, g_player, g_world, rts};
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
        let _ = crate::rts::graphics::post_direct(gfx, msg, (value, 0));
    }
}

fn window_size(win: usize, height: bool) -> u32 {
    // SAFETY: the game owns the live window during the size query.
    unsafe { (*super::cppobj_plain::<ee_render::ge::smallobj::GameWindow>(win)).size(height) }
}

use ee_sim::scenario::entry::ScenarioSession;
pub(crate) struct Game;
impl ee_sim::scenario::entry::ScenarioGame for Game {
    fn last_checksum() -> u32 {
        let physics = g::get!(gPhysics);
        if physics.is_null() {
            return 0;
        }
        crate::gamecpp::records::physics_obj(physics as P).members.mLastOutOfSynchChecksum
    }
    fn checksum(flags: u32) -> u32 {
        ee_physics_out_of_synch_checksum(g::get!(gPhysics), false, flags)
    }
    fn restore_checksum(value: u32) -> u32 {
        let physics = g::get!(gPhysics);
        if physics.is_null() {
            return 0;
        }
        crate::gamecpp::records::physics_obj(physics as P).members.mLastOutOfSynchChecksum = value;
        value
    }
    fn save_camera(session: ScenarioSession<'_>, manager: ee_sim::ids::ScenarioManagerId) {
        if let Some(camera) = camera_io::scenario_controls(session) {
            camera.save_camera(manager);
        }
    }
    fn restore_camera(session: ScenarioSession<'_>, manager: ee_sim::ids::ScenarioManagerId) {
        if let Some(camera) = camera_io::scenario_controls(session) {
            camera.restore_camera(manager);
        }
    }
    fn camera_path_progress(session: ScenarioSession<'_>) -> (u32, u32) {
        camera_io::scenario_controls(session).map_or((0, 0), |camera| camera.path_progress())
    }
    fn reset_camera_path(session: ScenarioSession<'_>) {
        if let Some(camera) = camera_io::scenario_controls(session) {
            camera.reset_path();
        }
    }
    fn reset_camera_turn(session: ScenarioSession<'_>) {
        if let Some(camera) = camera_io::scenario_controls(session) {
            camera.reset_turn();
        }
    }
    fn cinematic_camera_mode(session: ScenarioSession<'_>, zoom: Option<f32>) {
        if let Some(camera) = camera_io::scenario_controls(session) {
            camera.cinematic_mode(zoom);
        }
    }
    fn latency(value: u32) {
        if let Some(m) = g::sound_manager() {
            let _ = m.set_latency(value);
        }
    }
    fn hide_messages() {
        crate::screens::ui_objects::UiSignal::HideMessages.post();
    }
    fn stop_sounds() {
        if let Some(m) = g::sound_manager() {
            m.stop_all_one_shots();
        }
    }
    fn letterbox_out() {
        graphics_post(0x509, 3000);
    }
    fn letterbox_in() {
        graphics_post(0x508, 3000);
    }
    fn fade_in() {
        graphics_post(0x506, 0);
    }
    fn save_game_speed() -> f32 {
        let s = crate::gamecpp::records::world_rts().mGameSpeed;
        crate::gamecpp::records::with_world_fields_mut(|r| r.mSavedGameSpeed = s);
        s
    }
    fn restore_game_speed() {
        app_direct::set_game_speed(crate::gamecpp::records::world_fields().mSavedGameSpeed);
    }
    fn close_main_form() {
        crate::screens::ui_objects::ui_post(0x419, crate::screens::ui_objects::main_game_form(), null_mut());
    }
    fn ui_state(state: u32) {
        crate::screens::main_form_ffi::set_ui_state_of(crate::screens::ui_objects::main_game_form(), state as i64);
    }
    fn cursor_lock(locked: bool) {
        crate::gamecpp::records::with_main_form(|r| r.mIsCursorLocked = locked);
    }
    fn mouse_pointer(index: i32) {
        crate::rts::mouse::with(|m| m.set_pointer(index));
    }
    fn center_mouse() {
        let win = g::get!(gGameWindow) as usize;
        let x = (window_size(win, false) / 2) as f32;
        let y = (window_size(win, true) / 2) as f32;
        crate::rts::mouse::with(|m| m.set_position(ee_base::math::types::Ge2DPoint { x, y }));
    }
}

fn message_move(unit: u64, scroll_speed: i32, facing: bool) {
    let u = unit as usize;
    let off = Ge3DPoint { x: -10000.0, y: 0.0, z: 0.0 };
    let (ub, yaw) = if facing { (u, 3.1415927f32) } else { (0, 0.0f32) };
    camera_move_to(u, off, true, scroll_speed as f32, ub, off, false, 0.1, yaw, 0.0);
}

/// A manual request clears the flag even if the game is paused.
pub(crate) fn show_dialog(
    owner: &crate::sim_world::WorldCell,
    view: ee_sim::world::WorldView<'_>,
    manager: ee_sim::ids::ScenarioManagerId,
) {
    owner.update(std::panic::Location::caller(), |world| {
        world.scenario_mut().manager_mut(manager).expect("live manager").fields.mIsShowingDialog = false;
    });
    present_dialog(owner, &owner.shared(), view, manager);
}

fn present_dialog(
    owner: &crate::sim_world::WorldCell,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    view: ee_sim::world::WorldView<'_>,
    manager: ee_sim::ids::ScenarioManagerId,
) {
    use ee_sim::scenario::{
        entry::ScenarioGame,
        round::{Dialog, DialogAction::*},
    };
    if !g::have!(gCommunications)
        || crate::gamecpp::net::global().get(ee_net::net::ffi_comms::EeNetCommsField::IsGamePaused) != 0
    {
        return;
    }
    let mut dialog = Dialog::Choose;
    loop {
        let action =
            owner.update(std::panic::Location::caller(), |world| dialog.resume(world, manager, view.in_cinematic()));
        match action {
            Stop => Game::stop_sounds(),
            Post(message) => crate::screens::ui_objects::post_dialog(message),
            ClearCamera => {
                if let Some(camera) = camera_io::scenario_controls(ScenarioSession { owner, shared }) {
                    camera.clear_dialog_camera()
                }
            }
            Move { unit, speed, facing } => message_move(unit, speed, facing),
            Hide => {
                Game::hide_messages();
                Game::stop_sounds();
                break;
            }
            Finish(_) => break,
        }
    }
}

fn move_camera_to_start(
    owner: &crate::sim_world::WorldCell,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    manager: ee_sim::ids::ScenarioManagerId,
) {
    let start = crate::gamecpp::records::world_rts().mLine.start;
    let zoom = camera_io::scenario_controls(ScenarioSession { owner, shared }).map_or(0., |camera| camera.zoom());
    let speed = gobj::with_settings(|p| p.mSideScrollSpeed);
    let moved = owner.update(std::panic::Location::caller(), |world| {
        let m = world.scenario_mut().manager_mut(manager).expect("live manager");
        ee_sim::scenario::manager_compose::move_camera_to_start(&mut m.fields, [start.x, start.y], zoom, speed)
    });
    if let Some([x, y]) = moved {
        let mut location = crate::gamecpp::records::world_rts().mLine.start;
        location.x = x;
        location.y = y;
        camera_io::CameraIoHost::new(owner, &shared.camera).set_location(location, false, true);
    }
}

/// Borrow through scheduling and capture assembly. Publish records and run
/// all presentation and trigger callbacks after releasing that borrow.
pub(crate) fn update_manager(
    manager: ee_sim::ids::ScenarioManagerId,
    difficulty: i32,
    view: ee_sim::world::WorldView<'_>,
    owner: &crate::sim_world::WorldCell,
    shared: &ee_sim::world::game_hooks::SharedWorld,
) {
    use ee_sim::scenario::{
        entry,
        round::{Schedule, Work},
    };
    let mut host = entry::begin_round::<Game>(manager, difficulty, view, owner, shared);
    let mut schedule = Schedule::new(view.game_speed(), g_physics_saved().mTickSeconds);
    loop {
        let (work, capture) =
            owner.update(std::panic::Location::caller(), |world| host.advance_round(world, &mut schedule));
        capture.publish(&shared.recording);
        match work {
            Work::Dialog => present_dialog(owner, shared, view, manager),
            Work::Camera => move_camera_to_start(owner, shared, manager),
            Work::Trigger(trigger) => host.evaluate_trigger(&mut schedule, trigger),
            Work::Timed(effect, cinematic) => host.execute_timed(effect, cinematic),
            Work::Idle | Work::CompletedRound => break,
        }
    }
    let ending = owner.inspect(std::panic::Location::caller(), |world| {
        world.scenario().manager(manager).expect("live manager").fields.mIsEndingCinematic
    });
    if ending && g::get!(gF4BE374) == 1. {
        owner.update(std::panic::Location::caller(), |world| {
            world.scenario_mut().manager_mut(manager).expect("live manager").fields.mIsEndingCinematic = false
        });
        ee_sim::scenario::cinematic::exit_cinematic(&mut host);
    }
}

/// Preserve the original manager through media callbacks. Resource unloading
/// uses the live game player, including when retiring a detached manager.
pub(crate) fn release_media(
    owner: &crate::sim_world::WorldCell,
    mut release: ee_sim::scenario::manager_compose::MediaRelease,
) {
    while let Some(media) = owner.update(std::panic::Location::caller(), |world| release.resume(world.scenario_mut())) {
        crate::gamecpp::player_class_media(
            owner,
            g_player(media.mPlayer as u32 as usize),
            media.mUnitClass,
            ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
        );
    }
}

pub(crate) fn prepare_and_apply_pending(
    view: ee_sim::world::WorldView<'_>,
    owner: &crate::sim_world::WorldCell,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    prepare: bool,
) {
    use ee_sim::scenario::{
        entry::Startup,
        lists::MediaCursor,
        manager_compose::{MediaRelease, PendingReplay},
    };
    let mut startup = Startup::new(view, owner, shared);
    if prepare {
        let manager = startup.manager();
        release_media(owner, MediaRelease::prepare(manager));
        let mut cursor = MediaCursor::default();
        let mut loaded = None;
        while let Some(candidate) = owner
            .update(std::panic::Location::caller(), |world| cursor.resume(world.scenario_mut(), manager, loaded.take()))
        {
            let Some(media) = startup.resolve_media::<Game>(candidate) else { continue };
            let player = view.player(media.mPlayer as u32 as usize);
            ee_sim::units::host_fwd::player_class_media(
                owner,
                player.map_or(0, |p| p.handle()),
                media.mUnitClass,
                ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
            );
            loaded = Some(media);
        }
    }
    // The media callbacks may have published a different manager.
    let mut pending = PendingReplay::new(startup.manager());
    while let Some(effect) = owner.update(std::panic::Location::caller(), |world| pending.resume(world.scenario_mut()))
    {
        startup.replay::<Game>(effect);
    }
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
    fn play_creation_sound(sound: u64) {
        crate::preload_media::play_default(sound as usize);
    }
    fn scenario_sound(index: u32) -> usize {
        crate::preload_media::sound_get(index) as usize
    }
    fn play_scenario_sound(sound: usize) {
        crate::preload_media::play_sound(sound, 1.0, 0.0, 1.0);
    }
    fn sound_path() -> Vec<u8> {
        sme_sound_path()
    }
    fn load_sound(path: &[u8]) -> (u32, u32) {
        // (the simulation's binding keeps the C++ out parameters: none is u32::MAX)
        super::startup::load_sound(path, false).unwrap_or(super::startup::NO_SOUND)
    }
    fn chat_log(text: &[u8], color: u32) {
        wstr::add_chat_line([0.0, 0.0, 0.0], b"", text, crate::screens::chat_log_ffi::ChatDuration::Fixed(color), 1);
    }
    fn display(text: &[u8]) {
        super::server_direct::display_message(text, false, true);
    }
    fn load_graphic(index: u32) -> Option<(usize, std::sync::Arc<ee_sim::world::graphic_effects::GraphicEffects>)> {
        crate::preload_media::load_graphic_effect(index)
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
}
