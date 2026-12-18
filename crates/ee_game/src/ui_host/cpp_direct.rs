//! The screens' calls answered in Rust that were one-statement `ee_screenscpp_*` shims of EEUserInterface.cpp and
//! EEScreens.cpp (LLE/UI round 8), each a Rust export called on a game global: the physics' posts,
//! the scenario editor's creation, the mini map's texture, the data paths, the exit, the preferences, the
//! WON object's release and the camera's grab.

use crate::gamecpp::globals::get;

/// `ee_physics_post(gPhysics, 0x509)`.
pub fn physics_post_init() {
    crate::physics::ee_physics_post(get!(gPhysics), 0x509);
}

/// `ee_physics_run_owed_ticks(gPhysics)`.
pub fn physics_run_owed_ticks(_sim_world: &mut ee_sim::World) {
    crate::physics::ee_physics_run_owed_ticks(get!(gPhysics));
}

/// `ee_physics_init(gPhysics)`.
pub fn physics_init(sim_world: &mut ee_sim::World) {
    crate::physics::ee_physics_init(get!(gPhysics), sim_world);
}

/// `ee_physics_post(gPhysics, 0x508)` (the dialog shown).
pub fn sc_mg_show_dialog() -> u32 {
    crate::iced_ui::hud_model::dialog::dismiss()
}

/// `EEUIManager::CreateScenarioEditor` on gUIManager.
pub fn ug_create_editor(sim_world: &mut ee_sim::World) {
    crate::ui_runtime::ui_manager_calls::create_editor(
        &mut crate::ui_host::game_cpp::Ffi,
        get!(gUIManager) as usize,
        sim_world,
    );
}

/// `ee_gamecpp_startup_set_data_paths()`.
pub fn set_data_paths() {
    crate::gamecpp::startup::ee_gamecpp_startup_set_data_paths();
}

/// `ee_gamecpp_startup_data_paths()` (the single player screen's).
pub fn rc_show_single_player(sim_world: &mut ee_sim::World) {
    crate::gamecpp::startup::ee_gamecpp_startup_data_paths(sim_world);
}

/// `exit_game()`.
pub fn rc_go_exit(sim_world: &mut ee_sim::World) {
    crate::gamecpp::utilities::exit_game(sim_world);
}

/// `is_not_korean()`.
pub fn gv_not_korean() -> bool {
    crate::gamecpp::preferences::is_not_korean()
}

/// The texture resolution preference set.
pub fn rc_texture_resolution(value: i32) {
    crate::gamecpp::preferences::apply_texture_resolution(value);
}

/// The grab scroll released (`ee_screens_camera_grab_reset(0)`).
pub fn mfb_release_grab_scroll() {
    crate::input::camera_ffi::ee_screens_camera_grab_reset(0);
}

/// `&gWorld` (gamecpp global_objects.rs' storage).
fn world(sim_world: &ee_sim::World) -> *mut core::ffi::c_void {
    sim_world.shared.host_world_ptr().cast()
}

/// `gWorld.ClearGhostUnits()`.
pub fn world_clear_ghosts(rec: &crate::hud::hud_direct::FormCallHead, sim_world: &mut ee_sim::World) {
    if let Some(owner) = rec.owner {
        crate::gamecpp::world::clear_ghosts(owner, sim_world);
    }
}

/// `gWorld.mMap->PrepareSave()` (scenario/RTS 5: was EEUserInterface.cpp's shim).
pub fn ug_prepare_save(sim_world: &mut ee_sim::World) {
    crate::gamecpp::map::prepare_save(sim_world);
}

/// `gWorld.RestartUnits()`.
pub fn ug_restart_units(sim_world: &mut ee_sim::World, owner: &crate::sim_world::WorldCell) {
    crate::gamecpp::world::ee_gamecpp_world_sight_all(owner, true, sim_world);
}

/// The world's computer players given the AI their game options name (a scenario's or the editor's seats).
pub fn ug_apply_engines(owner: &crate::sim_world::WorldCell, seed: u32, sim_world: &mut ee_sim::World) {
    // TestScenario can restart the edited map without rebuilding its roster.
    ({
        let arena = &mut *sim_world;
        arena.set_ai_seed(seed)
    });
    crate::gamecpp::world::apply_engines(
        owner,
        world(sim_world) as usize,
        seed,
        crate::gamecpp::state::Start::New,
        sim_world,
    );
}

/// `gWorld.UnpauseGame()` (game core 24: was EEScreens.cpp's shim).
pub fn sc_cl_unpause() {
    crate::gamecpp::world::ee_gamecpp_world_pause(false);
}

/// `gWorld.SetNumPlayers(gWorld.mMaxPlayers)` (game core 24: was EEUserInterface.cpp's shim).
pub fn ug_max_players(owner: &dyn ee_sim::world::game_hooks::GameWorld, sim_world: &mut ee_sim::World) {
    let max = crate::gamecpp::records::world_fields(&sim_world.shared).mMaxPlayers;
    crate::gamecpp::world::ee_gamecpp_world_set_count(owner, world(sim_world), false, max as u32, sim_world);
}

/// `gGamePreferences.Save()` (game core 24: was EEScreens.cpp's shim; nonzero -> true, as the C++ `bool` return).
pub fn preferences_save() -> bool {
    crate::gamecpp::preferences::save_g_prefs() != 0
}

/// `(int32_t)gGamePreferences.Save()` (game core 24: was EEScreens.cpp's shim).
pub fn sc_preferences_save() -> i32 {
    crate::gamecpp::preferences::save_g_prefs()
}

/// `EESetGameViewRectangle(GERectangle(left, top, right, bottom))` (game core 24: was EEScreens.cpp's shim).
pub fn set_game_view(left: f32, top: f32, right: f32, bottom: f32) {
    let r = ee_base::math::types::GeRectangle { bottom, left, right, top };
    if let Some(manager) = crate::ui_runtime::ui_objects::manager() {
        crate::gamecpp::startup::set_game_view(&manager.session.camera, r);
    }
}

/// `gMusicManager->Start()` (LLE/UI round 12: was EEScreens.cpp's shim).
pub fn rc_music_start() {
    crate::gamecpp::music_io::request_start();
}

/// `gMusicManager->Stop()`.
pub fn rc_music_stop() {
    crate::gamecpp::music_io::request_stop();
}

/// `gMouse->SetSensitivity(value)` (its RTSMouse record's member).
pub fn rc_mouse_sensitivity(value: f32) {
    crate::rts::mouse::with(|m| m.set_sensitivity(value));
}

/// `EECreateScreenEvent(event)` (EEScreens.cpp's event maker, shared with the toolkit's).
pub fn screen_event_new(event: u32) -> usize {
    crate::gamecpp::server_direct::new_screen_event(event)
}
