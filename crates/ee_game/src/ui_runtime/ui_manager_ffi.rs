//! Game manager initialization and editor setup.
use crate::ui_host::game_cpp::Ffi;
use crate::ui_runtime::ui_manager;
use crate::ui_runtime::ui_manager_calls::ManagerCall;
use crate::ui_runtime::ui_objects::{self, EeScreensUiManagerFields};

/// Publish the record before constructor callbacks can look it up.
pub(super) fn new_manager(
    owner: &'static crate::sim_world::WorldCell,
    session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    sim_world: &mut ee_sim::World,
) -> &'static EeScreensUiManagerFields {
    let rec = ui_objects::new_manager(owner, session, sim_world);
    ui_manager::construct(&mut ManagerCall::new(&mut Ffi, owner), sim_world);
    rec
}

pub(crate) fn start_editor(sim_world: &mut ee_sim::World) {
    if let Some(manager) = ui_objects::manager() {
        ui_manager::start_scenario_editor(&mut ManagerCall::new(&mut Ffi, manager.owner), sim_world);
    }
}

// ---- the UI thread's calls of other modules' functions

/// `EEResetGraphicsValues()` (EERenderObject.cpp): the game's render objects posted, not all.
pub(crate) fn reset_graphics_values(owner: &crate::sim_world::WorldCell) {
    crate::gamecpp::render_object::post_render_objects(&owner.graphics_thread, false);
}

/// `EEChangeGameScreen(width, height, flag)` (Empire Earth.cpp).
pub fn change_game_screen(width: u32, height: u32, flag: bool, sim_world: &mut ee_sim::World) {
    if let Some(manager) = ui_objects::manager() {
        crate::gamecpp::startup::change_screen(manager.owner, [width, height], flag, sim_world);
    }
}
