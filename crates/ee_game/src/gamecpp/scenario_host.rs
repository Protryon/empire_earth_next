//! `EEScenarioManager.cpp` host functions answered directly in Rust (sim round 2).
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use core::ptr::addr_of;

use ee_base::math::types::Ge3DPoint;

use super::fx_world::EffectSite;

use crate::app::camera::{EeAppCameraMove, EE_APP_CAMERA_NO_UNIT};
use crate::gamecpp::camera_io;
use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::globals as g;
use crate::gamecpp::records::player_at;
use crate::gamecpp::wstr;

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
    sim_world: &mut ee_sim::World,
    owner: &crate::sim_world::WorldCell,
) {
    #[cfg(not(test))]
    {
        let id = |u: usize| -> u32 {
            if u == 0 {
                EE_APP_CAMERA_NO_UNIT
            } else {
                crate::rts::units::unit_handle_id(&sim_world.units().get_by_handle(u as u64).expect("live unit").rts)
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
        camera_io::move_to(&m, sim_world, owner);
    }
    #[cfg(test)]
    let _ = (unit_a, loc_a, flag_a, duration, unit_b, loc_b, flag_b, zoom, yaw, pitch);
}

/// Apply each command before the scenario evaluates the next endpoint.
/// Only the presentation layer reads the camera or computes a view transform.
pub(crate) fn present_camera(
    owner: &crate::sim_world::WorldCell,
    command: ee_sim::world::outputs::ScenarioCamera,
    sim_world: &mut ee_sim::World,
) {
    use ee_sim::world::outputs::ScenarioCamera;
    let shared = owner.shared();
    let Some(camera) = camera_io::scenario_controls(ScenarioSession { owner, shared: &shared }) else { return };
    match command {
        ScenarioCamera::Save(manager) => camera.save_camera(manager, sim_world),
        ScenarioCamera::Restore(manager) => camera.restore_camera(manager, sim_world),
        ScenarioCamera::ResetPath => camera.reset_path(sim_world),
        ScenarioCamera::CinematicMode => camera.cinematic_mode(None, sim_world),
        ScenarioCamera::Path { zoom, keys } => {
            camera.reset_turn(sim_world);
            if zoom.is_some() {
                camera.cinematic_mode(zoom, sim_world);
            }
            for (unit, duration) in keys {
                let unit = ({
                    let world = &*sim_world;
                    ee_sim::units::uu_cases::world_unit_in(world, unit.raw())
                }) as usize;
                let offset = shared.camera.edit_fields(|fields| fields.mEndOffset);
                let focus = super::camera_host::unit_point_in(owner, super::records::UnitKey::Handle(unit), sim_world);
                let key = ee_sim::scenario::media_effects::camera_key(
                    offset,
                    focus,
                    camera_io::unit_turn(unit, sim_world, owner),
                    duration,
                );
                camera_io::add_key(
                    crate::app::camera::EeAppCameraKey {
                        mT00: key.view_turn,
                        mT40: key.offset_turn,
                        mOffset: key.offset,
                        mFocus: key.focus,
                        mWait: key.wait,
                        mRate: key.rate,
                        mChanged: key.changed,
                    },
                    sim_world,
                );
            }
            camera_io::start_path(sim_world, owner);
        }
        ScenarioCamera::Move { units, points, tracking, duration, zoom } => {
            let [unit_a, unit_b] = units.map(|id| id.map_or(EE_APP_CAMERA_NO_UNIT, ee_sim::ids::SavedUnitId::raw));
            camera_io::move_to(
                &EeAppCameraMove {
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
                },
                sim_world,
                owner,
            );
        }
    }
}

pub(crate) fn graphics_post(msg: u32, value: usize) {
    if let Some(gfx) = crate::rts::graphics::GraphicsId::current() {
        let _ = crate::rts::graphics::post_direct(gfx, msg, (value, 0));
    }
}

fn window_size(height: bool) -> u32 {
    let (w, h) = super::published_window_size().expect("the game window");
    if height {
        h
    } else {
        w
    }
}

use ee_sim::scenario::entry::ScenarioSession;
/// Append the two live viewer fields without feeding them back into simulation.
pub(crate) fn capture_effect(owner: &crate::sim_world::WorldCell, mut payload: Vec<u8>) {
    let shared = owner.shared();
    let (keys, path) = camera_io::scenario_controls(ScenarioSession { owner, shared: &shared })
        .map_or((0, 0), |camera| camera.path_progress());
    payload.extend(keys.to_le_bytes());
    payload.extend(path.to_le_bytes());
    shared.recording.commit(u32::from_le_bytes(*b"SMEW"), &payload);
}

use ee_sim::world::outputs::CinematicCue;

pub(crate) fn present_cinematic(cue: CinematicCue, sim_world: &mut ee_sim::World) {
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
            crate::ui_runtime::ui_objects::UiSignal::HideMessages.post();
        }
        CinematicCue::Letterbox { enabled, duration_ms } => {
            graphics_post(if enabled { 0x508 } else { 0x509 }, duration_ms as usize)
        }
        CinematicCue::CloseMainForm => {
            crate::ui_runtime::ui_objects::UiSignal::CloseForm(
                crate::ui_runtime::ui_objects::main_game_form().expose_provenance(),
            )
            .post();
        }
        CinematicCue::EnterControls | CinematicCue::RestoreControls => {
            let entering = matches!(cue, CinematicCue::EnterControls);
            crate::hud::main_form_ffi::set_ui_state_of(
                crate::ui_runtime::ui_objects::main_game_form().expose_provenance(),
                if entering { 0x11 } else { 0 },
                sim_world,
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

fn message_move(
    owner: &crate::sim_world::WorldCell,
    unit: u64,
    scroll_speed: i32,
    facing: bool,
    sim_world: &mut ee_sim::World,
) {
    let u = unit as usize;
    let off = Ge3DPoint { x: -10000.0, y: 0.0, z: 0.0 };
    let (ub, yaw) = if facing { (u, 3.1415927f32) } else { (0, 0.0f32) };
    camera_move_to(u, off, true, scroll_speed as f32, ub, off, false, 0.1, yaw, 0.0, sim_world, owner);
}

/// Consume the identified completion before checking pause, so a paused
/// game resumes presentation from the queue on its next unpaused round.
pub(crate) fn show_dialog(
    owner: &crate::sim_world::WorldCell,
    view: ee_sim::world::WorldView<'_>,
    manager: ee_sim::ids::ScenarioManagerId,
    id: ee_sim::scenario::round::DialogId,
    sim_world: &mut ee_sim::World,
) {
    if {
        let world = &mut *sim_world;
        id.complete(world, manager)
    } {
        if let Some(tape) = crate::sim_driver::input_tape::current() {
            tape.completed(ee_sim::scenario::round::DialogCompletion { id, paused: dialog_paused() });
        }
        present_dialog(owner, &owner.shared(), view, manager, sim_world);
    }
}

fn dialog_paused() -> bool {
    !g::have!(gCommunications)
        || crate::gamecpp::net::global().get(ee_net::net::ffi_comms::EeNetCommsField::IsGamePaused) != 0
}

fn present_dialog(
    owner: &crate::sim_world::WorldCell,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    view: ee_sim::world::WorldView<'_>,
    manager: ee_sim::ids::ScenarioManagerId,
    sim_world: &mut ee_sim::World,
) {
    use ee_sim::scenario::round::{Dialog, DialogAction::*};
    if dialog_paused() {
        return;
    }
    let mut dialog = Dialog::Choose;
    let mut key = None;
    loop {
        let action = {
            let world = &mut *sim_world;
            let action = dialog.resume(world, manager, view.in_cinematic());
            if let Finish(_) = action {
                let id = world.scenario().manager(manager).unwrap().fields.mShowingDialog.expect("posted dialog");
                owner.route_dialog(key, id);
            }
            action
        };
        match action {
            Stop => present_cinematic(CinematicCue::StopOneShots, sim_world),
            Post(message) => key = crate::ui_runtime::ui_objects::post_dialog(owner, message),
            ClearCamera => {
                if let Some(camera) = camera_io::scenario_controls(ScenarioSession { owner, shared }) {
                    camera.clear_dialog_camera(sim_world)
                }
            }
            Move { unit, speed, facing } => message_move(owner, unit, speed, facing, sim_world),
            Hide => {
                present_cinematic(CinematicCue::HideMessages, sim_world);
                present_cinematic(CinematicCue::StopOneShots, sim_world);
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
    sim_world: &mut ee_sim::World,
) {
    let start = crate::gamecpp::records::world_rts(&sim_world.shared).mLine.start;
    let zoom = camera_io::scenario_controls(ScenarioSession { owner, shared }).map_or(0., |camera| camera.zoom());
    let speed = gobj::with_settings(|p| p.mSideScrollSpeed);
    let moved = {
        let world = &mut *sim_world;
        let m = world.scenario_mut().manager_mut(manager).expect("live manager");
        ee_sim::scenario::manager_compose::move_camera_to_start(&mut m.fields, [start.x, start.y], zoom, speed)
    };
    if let Some([x, y]) = moved {
        let mut location = crate::gamecpp::records::world_rts(&sim_world.shared).mLine.start;
        location.x = x;
        location.y = y;
        camera_io::CameraIoHost::new(sim_world.shared.clone(), owner, &shared.camera)
            .set_location(location, false, true, sim_world);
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
    sim_world: &mut ee_sim::World,
) -> ee_sim::units::game_over::VictoryCheck {
    use ee_sim::scenario::{entry, round::RoundAction::*};
    use std::ops::ControlFlow::{Break, Continue};
    let prefix = sound_prefix(view, shared);
    let mut round = entry::begin_round(
        manager,
        difficulty,
        view,
        owner,
        shared,
        view.game_speed(),
        shared.clock.saved().mTickSeconds,
    )
    .with_physics(scenario_physics(owner))
    .with_sound_prefix(&prefix);
    loop {
        match round.run(sim_world) {
            Continue(Dialog) => present_dialog(owner, shared, view, manager, sim_world),
            Continue(Camera) => move_camera_to_start(owner, shared, manager, sim_world),
            Break(check) => return check,
        }
    }
}

/// Preserve the original manager through media callbacks. Resource unloading
/// uses the live game player, including when retiring a detached manager.
pub(crate) fn release_media(
    owner: &crate::sim_world::WorldCell,
    mut release: ee_sim::scenario::manager_compose::MediaRelease,
    sim_world: &mut ee_sim::World,
) {
    while let Some(media) = {
        let world = &mut *sim_world;
        release.resume(world.scenario_mut())
    } {
        crate::gamecpp::player_class_media(
            owner,
            player_at(&sim_world.shared, media.mPlayer as u32 as usize),
            media.mUnitClass,
            ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
            sim_world,
        );
    }
}

fn scenario_physics(owner: &crate::sim_world::WorldCell) -> ee_sim::scenario::entry::ScenarioPhysics {
    let Some(physics) = owner.try_physics() else {
        return Default::default();
    };
    let worker = physics.worker();
    ee_sim::scenario::entry::ScenarioPhysics {
        ticks_per_second: worker.rts.mTicksPerSecond.get(),
        processed: worker.members.mInputMessagesProcessed.get() as u32,
    }
}

pub(crate) fn prepare_and_apply_pending(
    view: ee_sim::world::WorldView<'_>,
    owner: &crate::sim_world::WorldCell,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    prepare: bool,
    sim_world: &mut ee_sim::World,
) {
    let prefix = sound_prefix(view, shared);
    let mut startup = ee_sim::scenario::entry::Startup::new(view, owner, shared)
        .with_physics(scenario_physics(owner))
        .with_sound_prefix(&prefix);
    if prepare {
        release_media(owner, startup.prepare_media(), sim_world);
    }
    while let Some(step) = {
        let world = &mut *sim_world;
        startup.resume(world)
    } {
        startup.apply(step, sim_world);
    }
}

/// Select the campaign prefix from the same publication as this round.
fn sound_prefix(view: ee_sim::world::WorldView<'_>, shared: &ee_sim::world::game_hooks::SharedWorld) -> Vec<u8> {
    let opts = super::records::world_options_ptr(super::records::world_handle(shared));
    if view.game_options().get().mCampaignChecksum > 0 && !wstr::bytes(opts + gobj::OPT_CAMPAIGN_NAME).is_empty() {
        wstr::narrow::bytes(addr_of!(gobj::gU52A280) as usize)
    } else {
        Vec::new()
    }
}

pub(crate) fn present_graphic(
    environment: &ee_sim::world::environment::Environment,
    action: ee_sim::world::outputs::ScenarioGraphic,
    sim_world: &mut ee_sim::World,
) {
    use ee_sim::world::outputs::ScenarioGraphic::*;
    let (graphic, site) = match action {
        Load(id) => return crate::preload_media::effect_media(environment, id.handle(), true),
        Unload(id) => return crate::preload_media::effect_media(environment, id.handle(), false),
        Weather(id, ref tiles) => (id, EffectSite::Weather(tiles)),
        Placed(id, point) => (id, EffectSite::Placed(point)),
        Between(id, [from, to]) => (id, EffectSite::BetweenUnits { from, to }),
        Unit(id, unit) => (id, EffectSite::Unit { unit, keeps_unit: false, goal_index: 0 }),
    };
    super::fx_world::create(Some(graphic), site, sim_world);
}
