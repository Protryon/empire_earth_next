//! The UI loop against the original queue owner, and the game starts' calls that need the session's owner.

use std::sync::atomic::Ordering;

use crate::sim_world::{ReleasedWorld, WorldCell};
use crate::ui_host::game_cpp::{Cpp, Ffi};
use crate::ui_runtime::ui_game::{lag_status, publish_lag_status, run, LoopHost};
use crate::ui_runtime::ui_game_calls::GameHost;
use crate::ui_runtime::ui_objects::{self, EeScreensUserInterfaceFields, UI};
use ee_base::ts::Posted;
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
pub(crate) fn create_civilization(civ: usize, reload: bool, world: &mut World, owner: &'static WorldCell) {
    let host = &mut crate::civilization::civ_whole_ffi::Host::for_owner(owner);
    crate::civilization::civ_whole::create_civilization(host, &owner.camera, civ, reload, world);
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
        UI.matching(self.ui).is_some_and(|ui| ui.mIsUpdating.load(Ordering::Acquire) != 0)
    }
    fn headless(&mut self) -> bool {
        self.c.ug_sim_run()
    }
    fn wait_message(&mut self) {
        // The lobby needs its rounds. In a game nobody watches, each round only takes the World from the simulation.
        let limit = std::time::Duration::from_millis(if crate::lobby::shell::driving() { 20 } else { 100 });
        match &self.ui.mThread {
            Some(thread) => thread.wait_posted(limit),
            None => std::thread::sleep(limit),
        }
    }
    fn lock_queue(&mut self) {
        with_queue(self.ui, |queue| queue.enter());
    }
    fn unlock_queue(&mut self) {
        with_queue(self.ui, |queue| queue.leave());
    }
    fn receive(&mut self) -> Option<Posted> {
        self.ui.mThread.as_ref()?.receive(&ee_base::ts::SCHEDULER).ok()
    }

    fn begin_message(&mut self) {
        self.ui.session.clock.set_presentation_ms(ee_base::time::current_time());
    }
    fn take_capture(&mut self, capture: usize, plain: bool, _: &mut ReleasedWorld<'_>) {
        crate::ui_runtime::ui_message_calls::take_capture(self.c, capture, plain);
    }
    fn dispatch(&mut self, message: Posted, world: &mut World) {
        crate::ui_runtime::ui_thread_ffi::ee_screens_ui_message(self.ui, message, world);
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

fn with_queue(ui: &EeScreensUserInterfaceFields, run: impl FnOnce(&ee_base::ts::ReentrantMutex)) {
    if let Some(thread) = UI.matching(ui).as_ref().and_then(|ui| ui.mThread.as_ref()) {
        run(thread.message_lock());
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
