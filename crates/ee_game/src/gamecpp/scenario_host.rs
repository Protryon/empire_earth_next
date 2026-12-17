//! `EEScenarioManager.cpp` host functions answered directly in Rust (sim round 2).
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use core::ptr::{addr_of, null_mut};

use ee_base::math::types::Ge3DPoint;

use super::fx_world::EffectSite;

use crate::app::camera::{EeAppCameraMove, EE_APP_CAMERA_NO_UNIT};
use crate::gamecpp::camera_io;
use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::globals as g;
use crate::gamecpp::records::{g_physics_saved, g_player, g_rts, rts};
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

/// Apply each command before the scenario evaluates the next endpoint.
/// Only the presentation layer reads the camera or computes a view transform.
pub(crate) fn present_camera(owner: &crate::sim_world::WorldCell, command: ee_sim::world::outputs::ScenarioCamera) {
    use ee_sim::world::outputs::ScenarioCamera;
    let shared = owner.shared();
    let Some(camera) = camera_io::scenario_controls(ScenarioSession { owner, shared: &shared }) else { return };
    match command {
        ScenarioCamera::ResetPath => camera.reset_path(),
        ScenarioCamera::CinematicMode => camera.cinematic_mode(None),
        ScenarioCamera::Path { zoom, keys } => {
            camera.reset_turn();
            if zoom.is_some() {
                camera.cinematic_mode(zoom);
            }
            for (unit, duration) in keys {
                let unit = owner.inspect(std::panic::Location::caller(), |world| {
                    ee_sim::units::uu_cases::world_unit_in(world, unit.raw())
                }) as usize;
                // SAFETY: the simulation thread owns the camera while the command runs.
                let Some(fields) = (unsafe { camera_io::fields().as_ref() }) else { return };
                let offset = fields.mEndOffset;
                let focus = super::camera_host::unit_point_in(owner, super::records::UnitKey::Handle(unit));
                let key =
                    ee_sim::scenario::media_effects::camera_key(offset, focus, camera_io::unit_turn(unit), duration);
                camera_io::add_key(crate::app::camera::EeAppCameraKey {
                    mT00: key.view_turn,
                    mT40: key.offset_turn,
                    mOffset: key.offset,
                    mFocus: key.focus,
                    mWait: key.wait,
                    mRate: key.rate,
                    mChanged: key.changed,
                });
            }
            camera_io::start_path();
        }
        ScenarioCamera::Move { units, points, tracking, duration, zoom } => {
            let [unit_a, unit_b] = units.map(|id| id.map_or(EE_APP_CAMERA_NO_UNIT, ee_sim::ids::SavedUnitId::raw));
            camera_io::move_to(&EeAppCameraMove {
                unit_a,
                location_a: points[0],
                flag_a: tracking[0],
                duration: duration as f32,
                unit_b,
                location_b: points[1],
                flag_b: tracking[1],
                zoom,
                turn_yaw: 0.,
                turn_pitch: 0.,
            });
        }
    }
}

pub(crate) fn graphics_post(msg: u32, value: usize) {
    let gfx = g::get!(gGraphics) as usize;
    if gfx != 0 {
        let _ = crate::rts::graphics::post_direct(gfx, msg, (value, 0));
    }
}

fn window_size(height: bool) -> u32 {
    super::game_window().expect("the game window").get().size(height)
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
}

use ee_sim::world::outputs::CinematicCue;

pub(crate) fn present_cinematic(cue: CinematicCue) {
    match cue {
        CinematicCue::AudioLatency(ms) => {
            if let Some(m) = g::sound_manager() {
                let _ = m.set_latency(ms);
            }
        }
        CinematicCue::StopOneShots => {
            if let Some(m) = g::sound_manager() {
                m.stop_all_one_shots();
            }
        }
        CinematicCue::HideMessages => {
            crate::screens::ui_objects::UiSignal::HideMessages.post();
        }
        CinematicCue::Letterbox { enabled, duration_ms } => {
            graphics_post(if enabled { 0x508 } else { 0x509 }, duration_ms as usize)
        }
        CinematicCue::CloseMainForm => {
            crate::screens::ui_objects::ui_post(0x419, crate::screens::ui_objects::main_game_form(), null_mut());
        }
        CinematicCue::EnterControls | CinematicCue::RestoreControls => {
            let entering = matches!(cue, CinematicCue::EnterControls);
            crate::screens::main_form_ffi::set_ui_state_of(
                crate::screens::ui_objects::main_game_form(),
                if entering { 0x11 } else { 0 },
            );
            crate::gamecpp::records::with_main_form(|r| r.mIsCursorLocked = entering);
            crate::rts::mouse::with(|m| m.set_pointer(if entering { 6 } else { 0 }));
            if !entering {
                let x = (window_size(false) / 2) as f32;
                let y = (window_size(true) / 2) as f32;
                crate::rts::mouse::with(|m| m.set_position(ee_base::math::types::Ge2DPoint { x, y }));
            }
        }
    }
}

fn message_move(unit: u64, scroll_speed: i32, facing: bool) {
    let u = unit as usize;
    let off = Ge3DPoint { x: -10000.0, y: 0.0, z: 0.0 };
    let (ub, yaw) = if facing { (u, 3.1415927f32) } else { (0, 0.0f32) };
    camera_move_to(u, off, true, scroll_speed as f32, ub, off, false, 0.1, yaw, 0.0);
}

/// Consume the identified completion before checking pause, so a paused
/// game resumes presentation from the queue on its next unpaused round.
pub(crate) fn show_dialog(
    owner: &crate::sim_world::WorldCell,
    view: ee_sim::world::WorldView<'_>,
    manager: ee_sim::ids::ScenarioManagerId,
    id: ee_sim::scenario::round::DialogId,
) {
    if owner.update(std::panic::Location::caller(), |world| id.complete(world, manager)) {
        present_dialog(owner, &owner.shared(), view, manager);
    }
}

fn present_dialog(
    owner: &crate::sim_world::WorldCell,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    view: ee_sim::world::WorldView<'_>,
    manager: ee_sim::ids::ScenarioManagerId,
) {
    use ee_sim::scenario::round::{Dialog, DialogAction::*};
    if !g::have!(gCommunications)
        || crate::gamecpp::net::global().get(ee_net::net::ffi_comms::EeNetCommsField::IsGamePaused) != 0
    {
        return;
    }
    let mut dialog = Dialog::Choose;
    let mut key = None;
    loop {
        let action = owner.update(std::panic::Location::caller(), |world| {
            let action = dialog.resume(world, manager, view.in_cinematic());
            if let Finish(_) = action {
                let id = world.scenario().manager(manager).unwrap().fields.mShowingDialog.expect("posted dialog");
                owner.route_dialog(key, id);
            }
            action
        });
        match action {
            Stop => present_cinematic(CinematicCue::StopOneShots),
            Post(message) => key = crate::screens::ui_objects::post_dialog(owner, message),
            ClearCamera => {
                if let Some(camera) = camera_io::scenario_controls(ScenarioSession { owner, shared }) {
                    camera.clear_dialog_camera()
                }
            }
            Move { unit, speed, facing } => message_move(unit, speed, facing),
            Hide => {
                present_cinematic(CinematicCue::HideMessages);
                present_cinematic(CinematicCue::StopOneShots);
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
    let start = g_rts().mLine.start;
    let zoom = camera_io::scenario_controls(ScenarioSession { owner, shared }).map_or(0., |camera| camera.zoom());
    let speed = gobj::with_settings(|p| p.mSideScrollSpeed);
    let moved = owner.update(std::panic::Location::caller(), |world| {
        let m = world.scenario_mut().manager_mut(manager).expect("live manager");
        ee_sim::scenario::manager_compose::move_camera_to_start(&mut m.fields, [start.x, start.y], zoom, speed)
    });
    if let Some([x, y]) = moved {
        let mut location = g_rts().mLine.start;
        location.x = x;
        location.y = y;
        camera_io::CameraIoHost::new(owner, &shared.camera).set_location(location, false, true);
    }
}

/// The simulation yields only when a dialog or camera operation must
/// finish before the next scheduling decision.
pub(crate) fn update_manager(
    manager: ee_sim::ids::ScenarioManagerId,
    difficulty: i32,
    view: ee_sim::world::WorldView<'_>,
    owner: &crate::sim_world::WorldCell,
    shared: &ee_sim::world::game_hooks::SharedWorld,
) -> ee_sim::units::game_over::VictoryCheck {
    use ee_sim::scenario::{entry, round::RoundAction::*};
    use std::ops::ControlFlow::{Break, Continue};
    let prefix = sound_prefix(view);
    let mut round = entry::begin_round::<Game>(
        manager,
        difficulty,
        view,
        owner,
        shared,
        view.game_speed(),
        g_physics_saved().mTickSeconds,
    )
    .with_tick_rate(tick_rate())
    .with_sound_prefix(&prefix);
    loop {
        match round.run() {
            Continue(Dialog) => present_dialog(owner, shared, view, manager),
            Continue(Camera) => move_camera_to_start(owner, shared, manager),
            Break(check) => return check,
        }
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

pub(crate) fn tick_rate() -> u32 {
    let physics = g::get!(gPhysics) as P;
    if physics == 0 {
        0
    } else {
        super::records::physics_rts(physics).mTicksPerSecond
    }
}

pub(crate) fn prepare_and_apply_pending(
    view: ee_sim::world::WorldView<'_>,
    owner: &crate::sim_world::WorldCell,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    prepare: bool,
) {
    let prefix = sound_prefix(view);
    let mut startup = ee_sim::scenario::entry::Startup::new(view, owner, shared)
        .with_tick_rate(tick_rate())
        .with_sound_prefix(&prefix);
    if prepare {
        release_media(owner, startup.prepare_media());
    }
    while let Some(step) = owner.update(std::panic::Location::caller(), |world| startup.resume(world.scenario_mut())) {
        startup.apply::<Game>(step);
    }
}

/// Select the campaign prefix from the same publication as this round.
fn sound_prefix(view: ee_sim::world::WorldView<'_>) -> Vec<u8> {
    let opts = view.game_options_handle() as usize;
    if view.game_options().get().mCampaignChecksum > 0 && !wstr::bytes(opts + gobj::OPT_CAMPAIGN_NAME).is_empty() {
        wstr::narrow::bytes(addr_of!(gobj::gU52A280) as usize)
    } else {
        Vec::new()
    }
}

impl ee_sim::scenario::effect_bindings::EffectBindings for Game {
    fn load_graphic(
        _: &std::sync::Arc<ee_sim::world::graphic_effects::GraphicEffects>,
        index: u32,
    ) -> Option<(usize, std::sync::Arc<ee_sim::world::graphic_effects::GraphicEffects>)> {
        crate::preload_media::load_graphic_effect(index)
    }
    fn unload_graphic(graphic: usize) {
        crate::preload_media::effect_unload(graphic);
    }
    fn weather(tiles: &[[i32; 2]], graphic: usize) {
        super::fx_world::create(graphic, EffectSite::Weather(tiles));
    }
    fn placed(point: &Ge3DPoint, graphic: usize) {
        super::fx_world::create(graphic, EffectSite::Placed(*point));
    }
    fn between(units: [u64; 2], graphic: usize) {
        super::fx_world::create(graphic, EffectSite::BetweenUnits { from: units[0], to: units[1] });
    }
    fn on_unit(unit: u64, graphic: usize) {
        super::fx_world::create(graphic, EffectSite::Unit { unit, keeps_unit: false, goal_index: 0 });
    }
}
