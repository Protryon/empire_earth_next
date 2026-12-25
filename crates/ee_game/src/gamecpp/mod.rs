//! Game startup, persistence, session state and the adapters between game code and the simulation.
//!
//! Resolve live unit handles through the supplied world. The game operations in
//! `gameops_direct` use typed arguments and return positions by value. Capture and
//! replay rely on preserving the order of observable calls.

// the C++'s own casts (`long` and `unsigned long` are 32-bit here, 64-bit on LP64), literals, products and
// loops, kept as written
#![allow(
    clippy::unnecessary_cast,
    clippy::excessive_precision,
    clippy::approx_constant,
    clippy::neg_multiply,
    clippy::assign_op_pattern,
    clippy::needless_range_loop,
    clippy::too_many_arguments
)]

pub mod ambient_io;
pub(crate) mod app_direct;
pub(crate) mod app_direct_ops;
pub mod calamity;
pub mod calamity_capture;
pub mod calamity_hosts;
pub mod calamity_io;
pub mod calamity_objects;
pub mod camera_host;
pub mod camera_io;
pub mod cheats;
#[cfg(test)]
mod cpp_consts_tests;
pub(crate) mod database;
pub mod db_media;
pub mod db_text;
pub mod editor_actions_host;
pub mod effect_host;
pub mod entry;
pub mod fx_world;
pub mod game_actions_cpp_host;
pub(crate) mod gameops_direct;
mod gfxops_direct;
pub(crate) mod ghost_preview;
pub mod global_objects;
pub mod graphics;
pub mod map;
pub mod map_more;
pub mod message;
pub mod minimap;
pub mod mrecord;
pub mod msg_capture;
pub mod msg_direct;
pub mod msg_host;
pub mod msg_objs;
pub mod music_io;
pub mod net;
pub mod options;
pub mod persist_parts;
pub mod persist_save;
pub mod persist_text;
pub mod persist_world;
pub mod persistent;
pub mod picker;
pub(crate) mod pictures;
pub mod player_alloc;
pub mod player_archive;
pub mod player_hosts;
pub mod posix_main;
pub mod preferences;
pub mod rast;
mod record;
pub mod records;
pub mod render_object;
pub mod render_to;
pub(crate) mod rmap_host;
pub mod ro_misc;
pub mod ro_units;
pub mod ro_views;
pub mod saved_games;
#[cfg(not(test))]
pub(crate) mod scenario_host;
pub(crate) mod scenario_text;
#[cfg(not(test))]
pub(crate) mod scenario_world;
pub mod server;
pub mod server_direct;
pub mod session_objs;
pub mod sim_calls;
pub mod start_screen;
pub mod startup;
pub mod state;
pub mod stats_capture;
pub(crate) mod status;
pub mod teams;
pub mod tech_capture;
pub(crate) mod texture_layers;
#[cfg(test)]
mod texture_pack_scan_tests;
pub mod tile;
pub mod unit_ai_host;
pub mod unit_class_host;
pub mod unit_complex_host;
pub(crate) mod unit_objs;
pub mod utilities;
pub mod weather;
pub mod window_pump;
pub mod world;
pub mod world_stats;
pub mod wstr;

use ee_base::fs::GameFile;
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_sim::ids::{PlayerHandle, PlayerKey, UnitHandle, UnitHandleKey};
use ee_sim::unit_ids::EEUnitGoalKind;

/// Player `pl`'s `color` (red, green, blue; its `EeUnitsPlayerObjects` record).
pub fn pcolor(pl: impl PlayerKey, sim_world: &ee_sim::World) -> [f32; 3] {
    let c = records::with_player(pl, |p| p.objects.color, sim_world);
    [c.red, c.green, c.blue]
}

/// `EEUnit::Reference()` on a unit (its head's counter; were EEContagionManager.cpp's `CgUnitReference`).
pub(crate) fn unit_reference(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    u: impl UnitHandleKey,
    sim_world: &mut ee_sim::World,
) {
    ee_sim::units::cu_fwd_view::unit_reference_in(owner, u.key(), sim_world);
}

/// `EEUnit::Dereference()` on a unit (the count down, or its `LastDereference`; were `CgUnitDereference`).
pub(crate) fn unit_dereference(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    u: impl UnitHandleKey,
    sim_world: &mut ee_sim::World,
) {
    ee_sim::units::cu_fwd_view::release_unit_ref_in(owner, u.key(), sim_world)
}

pub(crate) fn message_show(title: &std::ffi::CStr, text: &std::ffi::CStr, flags: u32, _: &mut ee_sim::World) {
    ee_base::plat_core::message::show_message(title, text, flags);
}
/// Whether the campaign file loads.
pub(crate) fn campaign_loads(file: &[u8]) -> bool {
    let mut campaign = crate::campaign::Campaign::new();
    crate::campaign::campaign_load(&mut campaign, file, &mut None, false)
}
pub(crate) fn urandom_int(rng: &mut ee_base::random::LcgRandom, lo: i32, hi: i32) -> i32 {
    rng.generate_int(lo, hi)
}
/// Only the initialized part of the file can be read, and only during this call.
pub(crate) fn with_mem_bytes<R>(p: &mut GameFile, read: impl FnOnce(&[u8]) -> R) -> R {
    read(p.as_memory().expect("a memory file").state().contents())
}

/// Sets player `pl`'s color and shade color from the player color table at `color_index`.
pub(crate) fn set_player_color(pl: PlayerHandle, color_index: usize, sim_world: &mut ee_sim::World) {
    let c = database::data().player_color(color_index, 0);
    records::with_player_mut(
        pl,
        |p| {
            let po = &mut p.objects;
            ee_sim::units::player_rest::set_player_color(&mut po.color, &mut po.shade_color, c);
        },
        sim_world,
    );
}

/// Generates a uniform float in `[0, 1)` from a live `LcgRandom`.
pub(crate) fn urandom_generate(rng: &mut ee_base::random::LcgRandom) -> f32 {
    rng.generate()
}

/// Current local time of day.
pub(crate) fn time_of_day() -> ee_base::time::TimeOfDay {
    ee_base::time::time_of_day()
}

/// Saves the live calamity `calamity` (`load_or_save_calamity`).
pub(crate) fn calamity_save(
    calamity: ee_sim::ids::CastHandle,
    file: &mut ee_base::fs::GameFile,
    sim_world: &ee_sim::World,
) -> i32 {
    let mut record = records::calamity(calamity, sim_world).clone();
    calamity_io::load_or_save_calamity(&mut record, file, false, sim_world)
}

/// `player->GetName()`: the player's name (empty for no player).
pub fn player_name(pl: impl PlayerKey, sim_world: &ee_sim::World) -> Vec<u8> {
    crate::civilization::profile::Text::Name.read(pl, sim_world)
}

/// Quits the data preloading thread.
pub(crate) fn preload_shutdown(preload: &crate::preload_queue::PreloadQueue) {
    crate::preload::shutdown(preload);
}

/// Starts the network client threads.
pub(crate) fn entry_client_start_threads() {
    if let Some(c) = net::global().client {
        c.start_threads().ok();
    }
}

/// Replaces `world.map`, deleting any previous map.
pub(crate) fn world_set_map(
    owner: &crate::sim_world::WorldCell,
    map: Option<ee_sim::ids::MapHandle>,
    sim_world: &mut ee_sim::World,
) {
    if let Some(old) = sim_world.rts_record.map {
        app_direct_ops::st_delete_map(owner, old, sim_world);
    }
    sim_world.rts_record.map = map;
}

pub(crate) use weather::delete_manager as delete_environment;

/// The scenario manager and its elements are gone. An older generation is not there any more.
pub(crate) fn delete_scenario(manager: ee_sim::ids::ScenarioManagerId, sim_world: &mut ee_sim::World) {
    ee_sim::scenario::manager_compose::retire(sim_world.scenario_mut(), manager);
}

/// Take the world's scenario manager away and delete it.
pub(crate) fn drop_world_scenario(sim_world: &mut ee_sim::World) {
    if let Some(manager) = sim_world.world_record.scenario_manager.take() {
        delete_scenario(manager, sim_world);
    }
}

/// Creates a new client communications object in `gCommunications`.
pub(crate) fn entry_new_client(world_cell: &'static crate::sim_world::WorldCell) {
    session_objs::client_new(world_cell);
}

/// Creates a single player game's server and makes its session the current one.
pub(crate) fn entry_new_server(world_cell: &'static crate::sim_world::WorldCell) {
    session_objs::server_new(None, 0, 0, world_cell);
}

/// Deletes the current network session (which stays current unless `detach` is true).
pub(crate) fn comm_delete(detach: bool) {
    let session = if detach { session_objs::take_current() } else { session_objs::current() };
    if let Some(session) = session {
        session_objs::comms_delete(session);
    }
}

/// Deletes the graphics object.
pub(crate) fn gfx_delete(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    #[cfg(not(test))]
    crate::rts::graphics::destruct_direct(owner, sim_world);
    #[cfg(test)]
    let _ = (owner, sim_world);
}

/// Computes sound attenuation/pan/pitch at `at` for `volume`.
pub(crate) fn compute_sound(volume: f32, at: [f32; 3], sim_world: &ee_sim::World) -> [f32; 3] {
    ee_sim::units::uu_ffi::compute_sound_in(volume, at, sim_world)
}

/// Sets `gViewport`'s view rectangle.
pub(crate) fn viewport_set_view_rect(camera: &ee_render::camera::GameCamera, rect: &ee_base::math::types::GeRectangle) {
    camera.edit_viewport(|vp| vp.set_view_rectangle(rect));
}

/// OS window actions on the game window: 0=hide, 1=raise, 2=set_fixed_size, 3=text_input_start.
pub(crate) fn window_os_op(owner: &crate::sim_world::WorldCell, op: u8) {
    #[cfg(not(test))]
    {
        let Some(os) = owner.window.platform_window() else { return };
        match op {
            0 => os.show(false),
            1 => os.raise(),
            2 => os.set_fixed_size(true),
            3 => ee_base::plat_winit::start_text_input(),
            _ => {}
        }
    }
    #[cfg(test)]
    let _ = (owner, op);
}

/// Draws the effects of `queue` in the graphics system the caller holds, in the effects' scene block.
pub(crate) fn effect_queues_draw_in(
    g: &mut ee_render::renderer::system::System,
    queue: ee_render::effects::draw::EffectQueue,
) {
    g.begin_block(ee_render::renderer::RecordTarget::Effects);
    ee_render::effects::effect::queues_draw(g, queue);
    g.end_block(ee_render::renderer::RecordTarget::Effects);
}

/// RAII shared read guard on [`crate::sim_world::WorldCell`]: acquires a read lock only when the
/// lock is active and the calling thread does not already hold a read or write guard on `World`.
pub(crate) struct WorldReadGuard {
    acquired: bool,
}

impl WorldReadGuard {
    pub(crate) fn acquire() -> Self {
        if !crate::sim_world::is_lock_ready() || crate::sim_world::is_locked_on_current_thread() {
            return Self { acquired: false };
        }
        crate::sim_world::read_lock();
        Self { acquired: true }
    }
}

impl Drop for WorldReadGuard {
    fn drop(&mut self) {
        if self.acquired {
            crate::sim_world::read_unlock();
        }
    }
}

/// Runs `f` while holding a scoped shared read guard on `World`.
pub(crate) fn with_world_read_lock<R>(f: impl FnOnce() -> R) -> R {
    let _guard = WorldReadGuard::acquire();
    f()
}

/// `unit->GetUnitID()` (0 for no unit).
pub(crate) fn unit_id(unit: impl UnitHandleKey, sim_world: &ee_sim::World) -> i64 {
    unit.key().map_or(0, |unit| records::with_unit_in(unit, |u| u.rts.unit_id as i64, sim_world))
}

/// The unit, when it is a complex one.
pub(crate) fn complex_cast(u: impl UnitHandleKey, sim_world: &ee_sim::World) -> Option<UnitHandle> {
    u.key().filter(|&u| records::with_unit_in(u, |unit| unit.rts.object_kind.is_complex(), sim_world))
}

/// `cx->mGoalQueues[index].mGoals`.
pub(crate) fn with_goal_queue<R>(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    cx: UnitHandle,
    index: usize,
    read: impl FnOnce(&ee_sim::units::goals::EeUnitsGoalQueue) -> R,
    sim_world: &ee_sim::World,
) -> R {
    ee_sim::units::goals::with_queue_in(sim_world, cx, index, read).expect("live unit goal queue")
}

pub(crate) fn goal_kind(goal: ee_sim::ids::GoalId, sim_world: &ee_sim::World) -> Option<EEUnitGoalKind> {
    sim_world.goals().kind(goal)
}

/// `EERustGoalCast(goal, kind)`: returns `goal` when it is of `kind`.
pub(crate) fn goal_cast(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    goal: Option<ee_sim::ids::GoalId>,
    kind: EEUnitGoalKind,
    sim_world: &ee_sim::World,
) -> Option<ee_sim::ids::GoalId> {
    goal.filter(|&goal| goal_kind(goal, sim_world) == Some(kind))
}

/// Rewinds a live `MemoryFile` to byte offset 0.
pub(crate) fn mem_file_rewind(file: &mut GameFile) {
    let _ = file.as_memory_mut().expect("a memory file").state_mut().set_position(0, 0);
}

/// Put an action in the UI thread's queue (the tests have none).
pub(crate) fn post_action(action: game_actions_cpp_host::GameAction) {
    #[cfg(not(test))]
    crate::commands::runtime::post(action);
    #[cfg(test)]
    let _ = action;
}

/// The scenario editor's form (none under tests).
pub(crate) fn editor_form() -> Option<crate::ui_runtime::world_form::FormKey> {
    #[cfg(not(test))]
    {
        crate::ui_runtime::ui_objects::editor_form()
    }
    #[cfg(test)]
    None
}

/// Creates the UI manager. It is ready once its constructor has run.
pub(crate) fn new_ui_manager(
    owner: &'static crate::sim_world::WorldCell,
    session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    sim_world: &mut ee_sim::World,
) {
    #[cfg(test)]
    let _ = (owner, session);
    #[cfg(not(test))]
    {
        crate::ui_runtime::ui_make::ui_manager_new(owner, session, sim_world).set_ready();
    }
}

/// Deletes the UI manager.
pub(crate) fn delete_ui_manager(sim_world: &mut ee_sim::World) {
    #[cfg(not(test))]
    {
        if let Some(manager) = crate::ui_runtime::ui_objects::retire_manager() {
            crate::ui_runtime::ui_make::ui_manager_delete(manager, sim_world);
        }
    }
}

/// The scenario editor's selection cleared, before the world its units are in goes. The editor belongs to the UI
/// thread: a thread that loads a world only lets go of the units, and the UI thread hides their panels.
pub(crate) fn ui_editor_clear_selection(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    #[cfg(not(test))]
    if ee_base::ts::on_pump_thread() {
        crate::editor::editor_form_ffi::clear_selection(sim_world);
    } else {
        crate::editor::editor_form_host::release_selection(owner, sim_world);
        crate::ui_runtime::ui_objects::UiSignal::EditorSelectionGone.post();
    }
    #[cfg(test)]
    let _ = (owner, sim_world);
}

/// Sets a player's civilization name from the text at `name` and marks it modified.
pub(crate) fn pl_civ_set_name(pl: Option<PlayerHandle>, name: &[u8], sim_world: &mut ee_sim::World) {
    crate::civilization::profile::Change::Civilization(name).apply(pl, sim_world);
}

/// A transformation's position.
pub fn position(t: &GeTransformation) -> Ge3DPoint {
    Ge3DPoint::new(t.x(), t.y(), t.z())
}

/// `SetX`, `SetY`, `SetZ` of a transformation.
pub fn set_position(t: &mut GeTransformation, x: f32, y: f32, z: f32) {
    t.m[0][3] = x;
    t.m[1][3] = y;
    t.m[2][3] = z;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_positions_are_column_three() {
        let mut t = GeTransformation::IDENTITY;
        set_position(&mut t, 1.0, 2.0, 3.0);
        assert_eq!(position(&t), Ge3DPoint::new(1.0, 2.0, 3.0));
        assert_eq!(t.m[3], [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    #[should_panic(expected = "no C++")]
    fn a_host_call_in_a_test_is_a_bug() {
        crate::gamecpp::gameops_direct::sound_object_get(0);
    }
}
