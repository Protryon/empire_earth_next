//! `EEScenarioManager.cpp` host functions answered directly in Rust (sim round 2).
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use crate::rts::mouse::PointerShape;
use ee_base::math::types::Ge3DPoint;

use super::fx_world::EffectSite;

use crate::app::camera::EeAppCameraMove;
use crate::gamecpp::camera_io;
use crate::gamecpp::global_objects as gobj;

pub(crate) fn camera_move_to(
    unit_a: Option<ee_sim::ids::UnitHandle>,
    loc_a: Ge3DPoint,
    flag_a: bool,
    duration: f32,
    unit_b: Option<ee_sim::ids::UnitHandle>,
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
        let id = |unit: Option<ee_sim::ids::UnitHandle>| {
            let unit = sim_world.units().get_by_handle(unit?).expect("live unit");
            ee_sim::ids::SavedUnitId::from_record(unit.rts.unit_id as i32)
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
    let Some(camera) = camera_io::scenario_controls(owner) else { return };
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
                let unit = ee_sim::units::uu_cases::world_unit_in(sim_world, unit.raw());
                let offset = owner.camera.edit_fields(|fields| fields.end_offset);
                let focus = super::camera_host::unit_point_in(owner, super::records::UnitKey::Handle(unit), sim_world);
                let key = ee_sim::scenario::media_effects::camera_key(
                    offset,
                    focus,
                    camera_io::unit_turn(unit, sim_world, owner),
                    duration,
                );
                camera_io::add_key(
                    owner,
                    crate::app::camera::EeAppCameraKey {
                        view_turn: key.view_turn,
                        offset_turn: key.offset_turn,
                        offset: key.offset,
                        focus: key.focus,
                        wait: key.wait,
                        rate: key.rate,
                        changed: key.changed,
                    },
                );
            }
            camera_io::start_path(sim_world, owner);
        }
        ScenarioCamera::Move { units, points, tracking, duration, zoom } => {
            let [unit_a, unit_b] = units;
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

fn window_size(owner: &crate::sim_world::WorldCell, height: bool) -> u32 {
    let (w, h) = owner.window.client_size().expect("the game window");
    if height {
        h
    } else {
        w
    }
}

/// Append the two live viewer fields without feeding them back into simulation.
pub(crate) fn capture_effect(owner: &crate::sim_world::WorldCell, mut payload: Vec<u8>) {
    let shared = owner.shared();
    let (keys, path) = camera_io::scenario_controls(owner).map_or((0, 0), |camera| camera.path_progress());
    payload.extend(keys.to_le_bytes());
    payload.extend(path.to_le_bytes());
    shared.recording.commit(u32::from_le_bytes(*b"SMEW"), &payload);
}

use ee_sim::world::outputs::CinematicCue;

pub(crate) fn present_cinematic(owner: &crate::sim_world::WorldCell, cue: CinematicCue) {
    match cue {
        CinematicCue::AudioLatency(ms) => {
            if let Some(m) = ee_audio::sound::managerobj::current() {
                let _ = m.set_latency(ms);
            }
        }
        CinematicCue::StopOneShots => {
            if let Some(m) = ee_audio::sound::managerobj::current() {
                m.stop_all_one_shots();
            }
        }
        CinematicCue::HideMessages => {
            crate::ui_runtime::ui_objects::UiSignal::HideMessages.post();
        }
        CinematicCue::Letterbox { enabled, duration_ms } => {
            use ee_render::frame::game_scene::SceneChange;
            let bars = SceneChange::Letterbox { out: !enabled, frames: duration_ms as u32 };
            owner.graphics_thread.post(crate::rts::graphics::Request::Scene(bars));
        }
        CinematicCue::CloseMainForm => {
            crate::ui_runtime::ui_objects::UiSignal::CloseForm(crate::ui_runtime::ui_objects::main_game_form()).post();
        }
        CinematicCue::EnterControls | CinematicCue::RestoreControls => {
            let entering = matches!(cue, CinematicCue::EnterControls);
            use crate::input::mouse_modes::MouseMode;
            let mode = if entering { MouseMode::Cinematic } else { MouseMode::Normal };
            crate::ui_runtime::ui_objects::UiSignal::HudMode { mode, cursor_locked: Some(entering) }.post();
            owner.mouse.set_pointer(if entering { PointerShape::Hidden } else { PointerShape::Normal });
            if !entering {
                let x = (window_size(owner, false) / 2) as f32;
                let y = (window_size(owner, true) / 2) as f32;
                owner.mouse.set_position(ee_base::math::types::Ge2DPoint { x, y });
            }
        }
    }
}

fn message_move(
    owner: &crate::sim_world::WorldCell,
    unit: Option<ee_sim::ids::UnitHandle>,
    scroll_speed: i32,
    facing: bool,
    sim_world: &mut ee_sim::World,
) {
    let off = Ge3DPoint { x: -10000.0, y: 0.0, z: 0.0 };
    let (ub, yaw) = if facing { (unit, 3.1415927f32) } else { (None, 0.0f32) };
    camera_move_to(unit, off, true, scroll_speed as f32, ub, off, false, 0.1, yaw, 0.0, sim_world, owner);
}

/// Consume the identified completion before checking pause, so a paused
/// game resumes presentation from the queue on its next unpaused round.
pub(crate) fn show_dialog(
    owner: &crate::sim_world::WorldCell,
    manager: ee_sim::ids::ScenarioManagerId,
    id: ee_sim::scenario::round::DialogId,
    sim_world: &mut ee_sim::World,
) {
    if sim_world.scenario().shares_messages() {
        // A late dismissal cannot clear the next message or stop its audio.
        if sim_world.scenario().manager(manager).is_none_or(|m| m.fields.showing_dialog != Some(id)) {
            return;
        }
        retire_dialog(owner);
        return;
    }
    if id.complete(sim_world, manager) {
        if let Some(tape) = crate::sim_driver::input_tape::current() {
            tape.completed(ee_sim::scenario::round::DialogCompletion { id, paused: dialog_paused() });
        }
        present_dialog(owner, manager, sim_world);
    }
}

fn dialog_paused() -> bool {
    !crate::gamecpp::net::present() || crate::gamecpp::net::global().is_paused()
}

/// Retire the last local line once, even if the next line arrives on the
/// same tick. A player outside its audience has no sound or text to stop.
fn retire_dialog(owner: &crate::sim_world::WorldCell) {
    if owner.retire_dialog() {
        present_cinematic(owner, CinematicCue::HideMessages);
        present_cinematic(owner, CinematicCue::StopOneShots);
    }
}

fn present_dialog(
    owner: &crate::sim_world::WorldCell,
    manager: ee_sim::ids::ScenarioManagerId,
    sim_world: &mut ee_sim::World,
) {
    use ee_sim::scenario::round::{Dialog, DialogAction::*};
    let shared = sim_world.scenario().shares_messages();
    if shared {
        retire_dialog(owner);
    } else if dialog_paused() {
        return;
    }
    let header = sim_world.published().expect("active scenario");
    let mut dialog = Dialog::Choose;
    let mut key = None;
    loop {
        let action = {
            let world = &mut *sim_world;
            let action = dialog.resume(world, manager, header.of(world).in_cinematic());
            if let Finish(_) = action {
                let id = world.scenario().manager(manager).unwrap().fields.showing_dialog.expect("posted dialog");
                owner.route_dialog(key, id);
            }
            action
        };
        match action {
            Stop => present_cinematic(owner, CinematicCue::StopOneShots),
            Post(message) => key = crate::ui_runtime::ui_objects::post_dialog(owner, message),
            ClearCamera => {
                if let Some(camera) = camera_io::scenario_controls(owner) {
                    camera.clear_dialog_camera(sim_world)
                }
            }
            Move { unit, speed, facing } => message_move(owner, unit, speed, facing, sim_world),
            Hide => {
                if !shared {
                    present_cinematic(owner, CinematicCue::HideMessages);
                    present_cinematic(owner, CinematicCue::StopOneShots);
                }
                break;
            }
            Elsewhere => {}
            Finish(_) => break,
        }
    }
}

fn move_camera_to_start(
    owner: &crate::sim_world::WorldCell,
    manager: ee_sim::ids::ScenarioManagerId,
    sim_world: &mut ee_sim::World,
) {
    let start = sim_world.rts_record.line.start;
    let zoom = camera_io::scenario_controls(owner).map_or(0., |camera| camera.zoom());
    let speed = gobj::with_settings(|p| p.side_scroll_speed);
    let moved = {
        let world = &mut *sim_world;
        let m = world.scenario_mut().manager_mut(manager).expect("live manager");
        ee_sim::scenario::manager_compose::move_camera_to_start(&mut m.fields, [start.x, start.y], zoom, speed)
    };
    if let Some([x, y]) = moved {
        let mut location = sim_world.rts_record.line.start;
        location.x = x;
        location.y = y;
        camera_io::CameraIoHost::new(sim_world, owner, &owner.camera).set_location(location, false, true, sim_world);
    }
}

/// The simulation yields only when a dialog or camera operation must
/// finish before the next scheduling decision.
pub(crate) fn update_manager(
    manager: ee_sim::ids::ScenarioManagerId,
    difficulty: i32,
    owner: &crate::sim_world::WorldCell,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) -> ee_sim::units::game_over::VictoryCheck {
    use ee_sim::scenario::{entry, round::RoundAction::*};
    use std::ops::ControlFlow::{Break, Continue};
    let header = sim_world.published().expect("active scenario");
    let prefix = sound_prefix(&sim_world.game_options);
    let mut round = entry::begin_round(
        manager,
        difficulty,
        header,
        owner,
        shared,
        header.of(sim_world).game_speed(),
        sim_world.saved_physics().tick_seconds,
    )
    .with_physics(scenario_physics(owner))
    .with_sound_prefix(&prefix);
    loop {
        match round.run(sim_world) {
            Continue(Dialog) => present_dialog(owner, manager, sim_world),
            Continue(Camera) => move_camera_to_start(owner, manager, sim_world),
            Break(check) => return check,
        }
    }
}

fn scenario_physics(owner: &crate::sim_world::WorldCell) -> ee_sim::scenario::entry::ScenarioPhysics {
    let Some(physics) = owner.try_physics() else {
        return Default::default();
    };
    let worker = physics.worker();
    ee_sim::scenario::entry::ScenarioPhysics {
        ticks_per_second: worker.rts.ticks_per_second.get(),
        processed: worker.members.input_messages_processed.get() as u32,
    }
}

pub(crate) fn apply_pending(
    owner: &crate::sim_world::WorldCell,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    let header = sim_world.published().expect("live scenario world");
    let prefix = sound_prefix(&sim_world.game_options);
    let mut startup = ee_sim::scenario::entry::Startup::new(header, owner, shared)
        .with_physics(scenario_physics(owner))
        .with_sound_prefix(&prefix);
    while let Some(step) = {
        let world = &mut *sim_world;
        startup.resume(world)
    } {
        startup.apply(step, sim_world);
    }
}

/// A campaign's sounds have a prefix.
fn sound_prefix(options: &ee_sim::app::options::GameOptions) -> Vec<u8> {
    if options.is_campaign() {
        gobj::CAMPAIGN_FILE_PREFIX.to_vec()
    } else {
        Vec::new()
    }
}

/// How long the voices of the scenario are. The names are read first: no file is opened while the World is held.
pub(crate) fn measure_voices(owner: &crate::sim_world::WorldCell) -> Vec<ee_sim::scenario::shared_messages::Voice> {
    let (prefix, effects) = owner.command(|world| (sound_prefix(&world.game_options), world.speaking_effects()));
    let mut lengths = std::collections::HashMap::new();
    let voices = effects.into_iter().filter_map(|(effect, file)| {
        let name = [b"Sounds\\".as_slice(), &prefix, &file].concat();
        let ms = *lengths.entry(name).or_insert_with_key(|name| super::startup::sound_length_ms(name));
        Some(ee_sim::scenario::shared_messages::Voice { effect, ms: ms? })
    });
    voices.collect()
}

pub(crate) fn present_graphic(
    owner: &crate::sim_world::WorldCell,
    action: ee_sim::world::outputs::ScenarioGraphic,
    sim_world: &mut ee_sim::World,
) {
    use ee_sim::world::outputs::ScenarioGraphic::*;
    let (graphic, site) = match action {
        Weather(id, ref tiles) => (id, EffectSite::Weather(tiles)),
        Placed(id, point) => (id, EffectSite::Placed(point)),
        Between(id, [from, to]) => (id, EffectSite::BetweenUnits { from: Some(from), to: Some(to) }),
        Unit(id, unit) => (id, EffectSite::Unit { unit: Some(unit), keeps_unit: false, goal_index: 0 }),
    };
    super::fx_world::create(owner, Some(graphic), site, sim_world);
}
