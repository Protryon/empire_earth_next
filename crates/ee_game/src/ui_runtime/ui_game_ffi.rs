//! The UI loop against the original queue owner, and the game starts' calls that need the session's owner.

use std::sync::atomic::Ordering;

use crate::civilization::CivSource;
use crate::sim_world::{ReleasedWorld, WorldCell};
use crate::ui_host::game_cpp::{Cpp, Ffi};
use crate::ui_runtime::ui_game::{lag_status, publish_lag_status, run, LoopHost, StartHost};
use crate::ui_runtime::ui_game_calls::GameHost;
use crate::ui_runtime::ui_objects::{self, UiSignal};
use ee_sim::World;

/// `gContinentManager.Clear(map)`.
pub(crate) fn continents_clear(world: &mut World, owner: &'static WorldCell) {
    let map = world.rts_record.map;
    crate::gamecpp::app_direct::continents_clear(owner, map, world);
}
/// `gContinentManager.BuildRegions(map)`.
pub(crate) fn continents_build(world: &mut World, owner: &'static WorldCell) {
    let map = world.rts_record.map;
    crate::gamecpp::app_direct::continents_build_regions(owner, map, world);
}
pub(crate) fn land_continents(world: &mut World, owner: &'static WorldCell) {
    crate::gamecpp::world::update_land_continents(owner, world);
}
pub(crate) fn max_players(world: &mut World, owner: &'static WorldCell) {
    crate::ui_host::cpp_direct::ug_max_players(owner, world);
}
pub(crate) fn world_clear(world: &mut World, owner: &'static WorldCell) {
    crate::gamecpp::world::clear_g_world(owner, world);
}
pub(crate) fn state_clear(world: &mut World, owner: &'static WorldCell) {
    crate::gamecpp::sim_calls::game_state_clear(owner, world);
}
pub(crate) fn wait_for_preload(owner: &WorldCell, world: &mut ReleasedWorld<'_>) {
    crate::preload::wait_for_queue(&owner.preload, world);
}
pub(crate) fn unload_media(owner: &WorldCell) {
    crate::gamecpp::startup::unload_media(&owner.graphics());
}
pub(crate) fn edit_civilization(world: &mut World, owner: &'static WorldCell) {
    let host = &mut crate::civilization::civ_whole_ffi::Host::for_owner(owner);
    let _ = crate::civilization::civ_whole::edit_civilization(host, &owner.camera, world);
}
pub(crate) fn create_civilization(civ: CivSource, world: &mut World, owner: &'static WorldCell) {
    let host = &mut crate::civilization::civ_whole_ffi::Host::for_owner(owner);
    let _ = crate::civilization::civ_whole::create_civilization(host, &owner.camera, civ, world);
}

impl LoopHost for GameHost<'_, Ffi> {
    fn resume_input(&mut self) {
        self.c.mouse_resume();
        self.c.keyboard_resume();
    }
    fn set_locale(&mut self) {
        // port (decision D6): game text is UTF-8, so the C runtime's character classes stay the "C" locale's
        let locale = crate::ui_host::game_calls::string(ee_base::string_ids::IDS_ENGLISH);
        self.c.set_locale_all(crate::ui_host::game_cpp::EeScreensShimText::of(&locale));
    }
    fn create_render_object(&mut self) -> bool {
        self.c.gfx_push_ui_render_object(self.ui.owner);
        true
    }
    fn start_graphics(&mut self) {
        crate::ui_host::ui_calls::start_graphics(self.c, self.ui.owner);
    }
    fn round_to_nearest(&mut self) {
        ee_base::util::fp::round_to_nearest();
    }
    fn time(&mut self) -> u32 {
        ee_base::time::current_time() as u32
    }
    fn quitting(&mut self) -> bool {
        ui_objects::ui().is_none_or(|ui| ui.is_quitting.load(Ordering::Acquire))
    }
    fn updating(&mut self) -> bool {
        ui_objects::ui().is_some_and(|ui| ui.is_updating())
    }
    fn pause_after_signal(&mut self) {
        if !crate::rts::ge_direct::sim_mode() {
            self.sleep(1);
        }
    }
    fn pause_after_pass(&mut self) {
        if !crate::rts::ge_direct::sim_mode() {
            return self.sleep(1);
        }
        crate::sim_driver::interface_passed();
        // The menus and the lobby need their rounds. In a game nobody watches, each round only takes the World from the
        // simulation.
        let limit = match (self.c.ug_sim_run(), crate::lobby::shell::driving()) {
            (false, _) => 1,
            (true, true) => 20,
            (true, false) => 100,
        };
        self.ui.posts.wait(std::time::Duration::from_millis(limit));
    }
    fn receive(&mut self) -> Option<UiSignal> {
        self.ui.posts.next()
    }
    fn pump_window(&mut self) -> bool {
        ee_base::ts::pump_event()
    }
    fn begin_message(&mut self) {
        self.ui.session.clock.set_presentation_ms(ee_base::time::current_time());
    }
    fn take_capture(&mut self, width: i32, plain: bool, _: &mut ReleasedWorld<'_>) {
        crate::ui_runtime::ui_message_calls::take_capture(self.c, width, plain, self.ui.owner);
    }
    fn dispatch(&mut self, signal: UiSignal, world: &mut World) {
        crate::ui_runtime::ui_thread_ffi::handle(self.ui, signal, world);
    }
    fn update_interface(&mut self, world: &mut ReleasedWorld<'_>) {
        self.ui.session.clock.set_presentation_ms(ee_base::time::current_time());
        crate::ui_host::ui_calls_ffi::ui_update_interface(self.ui.owner, &self.ui.session, world);
    }
    fn free_camera(&mut self) -> bool {
        self.ui.session.camera.free()
    }
    fn update_camera(&mut self, seconds: f32, world: &mut World) {
        crate::gamecpp::camera_host::update(self.ui.owner, &self.ui.session, seconds, world);
    }
    fn leave_match(&mut self, world: &mut World) -> bool {
        crate::gamecpp::utilities::leave_network_game(world)
    }
    fn leave_room(&mut self) {
        crate::iced_ui::leave_lobby_game();
    }
    fn in_room(&mut self) -> bool {
        crate::iced_ui::lobby_game_goes_on()
    }
    fn end(&mut self) {
        self.c.ui_lobby_shutdown();
        self.ui.is_quitting.store(true, Ordering::Release);
    }
}

/// `EEUserInterface::Run` on the live UI object: the UI thread's loop until it quits.
pub fn ui_run() -> i64 {
    let Some(ui) = ui_objects::ui() else { return 0 };
    run(&mut GameHost { c: &mut Ffi, ui }, ui.owner)
}

/// Refresh the active game's waiting status.
pub fn ui_show_lag_status(player: u32, lagging: bool, sim_world: &mut ee_sim::World) {
    let main_game = crate::iced_ui::top_world_form() == Some(crate::iced_ui::ScreenId::Hud);
    let lobby = !main_game && crate::iced_ui::nav_top() == Some(crate::iced_ui::ScreenId::RandomMap);
    let status = lag_status(main_game, lobby, player, lagging);
    let mut host = crate::menu::menus_ffi::Form::model();
    publish_lag_status(&mut host, status, sim_world);
}
