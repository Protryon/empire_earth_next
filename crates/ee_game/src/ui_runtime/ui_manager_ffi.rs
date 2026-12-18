//! Game manager initialization and editor setup.
use crate::ui_host::game_cpp::Ffi;
use crate::ui_host::ui15a_direct;
use crate::ui_runtime::ui_manager;
use crate::ui_runtime::ui_manager_calls::ManagerCall;
use crate::ui_runtime::ui_objects::{self, EeScreensUiManagerFields};
use crate::ui_runtime::ui_thread::UiHost;

impl UiHost for ManagerCall {
    fn op(&mut self, op: u32, a: i64, _b: i64, _c: i64, sim_world: &mut ee_sim::World) -> i64 {
        match op {
            ui_manager::EE_SCREENS_UM_OP_FORMS => crate::ui_runtime::ui_objects_ffi::manager_forms(),
            ui_manager::EE_SCREENS_UM_OP_MUSIC => ui15a_direct::um_music(),
            ui_manager::EE_SCREENS_UM_OP_CITIZENS => {
                return crate::ui_runtime::uit_lobby::world_long(
                    ee_data::world_constants::EEWorldConstant::kWorldStartingCitizensDefault as u32,
                )
            }
            _ => return self.dispatch(&mut Ffi, op, a, sim_world).unwrap_or_default(),
        }
        0
    }
}

impl ui_manager::EditorHost for ManagerCall {
    fn set_player(&mut self, player: ui_manager::EditorPlayer, sim_world: &ee_sim::World) {
        self.install_player(&mut Ffi, player, sim_world);
    }
}

/// Publish the record before constructor callbacks can look it up.
pub(super) fn new_manager(
    owner: &'static crate::sim_world::WorldCell,
    session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    sim_world: &mut ee_sim::World,
) -> *mut EeScreensUiManagerFields {
    let rec = ui_objects::new_manager(owner, session);
    ui_manager::construct(&mut ManagerCall::new(rec as usize, owner), sim_world);
    rec
}

pub(crate) fn start_editor(manager: usize, sim_world: &mut ee_sim::World) {
    if let Some(record) = ui_objects::manager_for(manager) {
        ui_manager::start_scenario_editor(&mut ManagerCall::new(manager, record.owner), sim_world);
    }
}

// ---- the UI thread's calls of other units' functions whose bodies are Rust (UI round 16: the shim list names these
// instead of a C++ shim calling the C++ forwarder)

/// `EEResetGraphicsValues()` (EERenderObject.cpp): the game's render objects posted, not all.
pub fn ee_screens_reset_graphics_values() {
    crate::gamecpp::render_object::post_render_objects(false);
}

/// `EEChangeGameScreen(width, height, flag)` (Empire Earth.cpp).
pub fn ee_screens_change_game_screen(width: u32, height: u32, flag: bool, sim_world: &mut ee_sim::World) {
    if let Some(manager) = ui_objects::manager() {
        crate::gamecpp::startup::ee_gamecpp_startup_change_screen(
            manager.owner,
            &manager.session.camera,
            width,
            height,
            flag,
            sim_world,
        );
    }
}
