//! The UI loop against the original queue owner, and the game starts' calls that need the session's owner.

use std::sync::atomic::Ordering;

use crate::civilization::CivSource;
use crate::sim_world::{ReleasedWorld, WorldCell};
use crate::ui_host::game_cpp::{Cpp, Ffi};
use crate::ui_runtime::ui_game::{lag_status, publish_lag_status, run, LoopHost, StartHost};
use crate::ui_runtime::ui_game_calls::GameHost;
use crate::ui_runtime::ui_objects::{self, UiSignal, UI};
use ee_sim::World;

/// `gContinentManager.Clear(map)`.
pub(crate) fn continents_clear(world: &mut World, owner: &'static WorldCell) {
    let map = world.rts_record.mMap;
    crate::gamecpp::app_direct::continents_clear(owner, map, world);
}
/// `gContinentManager.BuildRegions(map)`.
pub(crate) fn continents_build(world: &mut World, owner: &'static WorldCell) {
    let map = world.rts_record.mMap;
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
    crate::preload::ee_preload_wait_for_queue(&owner.preload, world);
}
pub(crate) fn unload_media(owner: &WorldCell) {
    crate::gamecpp::startup::unload_media(&owner.graphics());
}
pub(crate) fn edit_civilization(world: &mut World, owner: &'static WorldCell) {
    let host = &mut crate::civilization::civ_whole_ffi::Host::for_owner(owner);
    crate::civilization::civ_whole::edit_civilization(host, &owner.camera, world);
}
pub(crate) fn create_civilization(civ: CivSource, world: &mut World, owner: &'static WorldCell) {
    let host = &mut crate::civilization::civ_whole_ffi::Host::for_owner(owner);
    crate::civilization::civ_whole::create_civilization(host, &owner.camera, civ, world);
}

impl LoopHost for GameHost<'_, Ffi> {
    fn resume_input(&mut self) {
        self.c.mouse_resume();
        self.c.keyboard_resume();
    }
    fn set_locale(&mut self) {
        // port (decision D6): game text is UTF-8, so the C runtime's character classes stay the "C" locale's
        const IDS_ENGLISH: u32 = 6;
        let locale = crate::ui_host::game_calls::string(IDS_ENGLISH);
        self.c.set_locale_all(crate::ui_host::game_cpp::EeScreensShimText::of(&locale));
    }
    fn create_render_object(&mut self) -> bool {
        self.c.gfx_push_ui_render_object();
        true
    }
    fn start_graphics(&mut self) {
        crate::ui_host::ui_calls::start_graphics(self.c);
    }
    fn round_to_nearest(&mut self) {
        ee_base::util::fp::round_to_nearest();
    }
    fn time(&mut self) -> u32 {
        ee_base::time::current_time() as u32
    }
    fn quitting(&mut self) -> bool {
        UI.matching(self.ui).is_none_or(|ui| ui.mIsQuitting.load(Ordering::Acquire))
    }
    fn updating(&mut self) -> bool {
        UI.matching(self.ui).is_some_and(|ui| ui.is_updating())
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
        ee_base::ts::SCHEDULER.pump_here()
    }
    fn begin_message(&mut self) {
        self.ui.session.clock.set_presentation_ms(ee_base::time::current_time());
    }
    fn take_capture(&mut self, width: i32, plain: bool, _: &mut ReleasedWorld<'_>) {
        crate::ui_runtime::ui_message_calls::take_capture(self.c, width, plain);
    }
    fn dispatch(&mut self, signal: UiSignal, world: &mut World) {
        crate::ui_runtime::ui_thread_ffi::handle(self.ui, signal, world);
    }
    fn update_interface(&mut self, world: &mut ReleasedWorld<'_>) {
        self.ui.session.clock.set_presentation_ms(ee_base::time::current_time());
        crate::ui_host::ui_calls_ffi::ee_screens_ui_update_interface(self.ui.owner, &self.ui.session, world);
    }
    fn free_camera(&mut self) -> bool {
        self.ui.session.camera.free()
    }
    fn update_camera(&mut self, seconds: f32, world: &mut World) {
        crate::gamecpp::with_world_read_lock(|| {
            crate::gamecpp::camera_host::update(self.ui.owner, &self.ui.session, seconds, world)
        });
    }
}

/// `EEUserInterface::Run` on the live UI object: the UI thread's loop until it quits.
pub fn ee_screens_ui_run() -> i64 {
    let Some(ui) = ui_objects::ui() else { return 0 };
    run(&mut GameHost { c: &mut Ffi, ui: &ui }, ui.owner)
}

/// Refresh the active game's waiting status under the UI frame lock.
pub fn ee_screens_ui_show_lag_status(player: u32, lagging: bool, sim_world: &mut ee_sim::World) {
    let _frame = crate::frame::FrameGuard::hold();
    let current = crate::ui_runtime::world_stack::current_key();
    let main_game =
        current.is_some() && current == crate::ui_runtime::world_stack::form_by_id(crate::iced_ui::FORM_MAIN_GAME);
    let lobby = !main_game && crate::iced_ui::nav_top_form() == Some(crate::iced_ui::FORM_RANDOM_MAP);
    let status = lag_status(main_game, lobby, player, lagging);
    let mut host = crate::menu::menus_ffi::Form::model();
    publish_lag_status(&mut host, status, sim_world);
}
