//! The live host of the UI thread's messages (`ui_thread.rs`) over the one-statement shims.

use crate::hud::main_form::HudUpdate;
use crate::iced_ui;
use crate::menu::chat_log::ChatLogEntry;
use crate::ui_host::game_cpp::Cpp;
use crate::ui_host::ui_calls;
use crate::ui_runtime::ui_game::{self, BuilderRequest, StartHost};
use crate::ui_runtime::ui_game_calls::GameHost;
use crate::ui_runtime::ui_objects::{self, EeScreensUserInterfaceFields, UI};
use crate::ui_runtime::ui_thread::{LobbyUpdate, MessageHost, UiLock};
use crate::ui_runtime::world_form::{self, FormKey};
use crate::ui_runtime::world_stack;
use ee_sim::World;
use std::sync::atomic::Ordering;

/// The original's line of the capture event's check (`ESVERIFY_AT`).
const CAPTURE_VERIFY_LINE: u32 = 1956;

/// The messages of the UI that received them.
pub(crate) struct Messages<'a, C: Cpp>(pub(crate) GameHost<'a, C>);

impl<'a, C: Cpp> Messages<'a, C> {
    pub(crate) fn new(c: &'a mut C, ui: &'a EeScreensUserInterfaceFields) -> Self {
        Self(GameHost { c, ui })
    }

    /// The main game form (0 without the UI manager).
    fn main_form(&mut self) -> usize {
        if self.0.c.uim_has_manager() {
            self.0.c.uim_main_form()
        } else {
            0
        }
    }

    fn update_hud(&mut self, update: HudUpdate, world: &mut World) {
        let main = self.main_form();
        self.0.c.hud_update(main, update, world);
    }
}

/// Message 0x41b: the screen capture `capture`, drawn by the graphics thread and waited for, then freed. `plain`: the
/// screen as it is shown; otherwise the user interface is left out of the picture. Call it with no World held: the
/// graphics thread enters the World for the capture's frames.
pub(crate) fn take_capture<C: Cpp + ?Sized>(c: &mut C, capture: usize, plain: bool) {
    if !plain {
        c.uim_reset_gfx_values();
    }
    if !c.uim_capture_event(capture) {
        c.uim_verify(CAPTURE_VERIFY_LINE);
    }
    c.uim_capture_post(capture);
    c.uim_capture_wait(capture);
    c.uim_capture_event_free(capture);
    if c.uim_capture_width(capture) != -1 {
        c.uim_capture_surface_release(capture);
    }
    c.uim_capture_delete(capture);
    if !plain {
        c.uim_post_gfx_all();
    }
    c.request_redraw();
}

impl<C: Cpp> MessageHost for Messages<'_, C> {
    fn lock(&mut self, lock: UiLock) {
        match lock {
            UiLock::Frame => crate::frame::enter(),
            UiLock::WorldRead => self.0.c.world_read_lock(),
            UiLock::WorldWrite => self.0.c.world_write_lock(),
        }
    }
    fn unlock(&mut self, lock: UiLock) {
        match lock {
            UiLock::Frame => crate::frame::leave(),
            UiLock::WorldRead => self.0.c.world_read_unlock(),
            UiLock::WorldWrite => self.0.c.world_write_unlock(),
        }
    }
    fn pause_graphics(&mut self) {
        self.0.c.uim_pause();
    }
    fn resume_graphics(&mut self) {
        self.0.c.uim_resume();
    }
    fn post_graphics_pause(&mut self) -> bool {
        self.0.c.uim_gfx_post_pause()
    }
    fn post_graphics_resume(&mut self) {
        self.0.c.uim_gfx_post_resume();
    }
    fn graphics_paused(&mut self) -> bool {
        self.0.c.uim_gfx_paused()
    }
    fn sleep(&mut self) {
        self.0.c.sleep(1);
    }
    fn change_rasterizer(&mut self, rasterizer: i32, screen: i32, world: &mut World) {
        ui_calls::change_rasterizer(self.0.c, self.0.ui.owner, rasterizer, screen, world);
    }

    fn has_manager(&mut self) -> bool {
        ui_objects::manager().is_some()
    }
    fn has_main_form(&mut self) -> bool {
        ui_objects::main_game_form().is_some()
    }
    fn has_editor_form(&mut self) -> bool {
        ui_objects::editor_form().is_some()
    }
    fn main_form_visible(&mut self) -> bool {
        world_stack::is_visible(ui_objects::main_game_form())
    }
    fn current_form_is(&mut self, id: u32) -> bool {
        iced_ui::current_form_is(id)
    }
    fn screen_visible(&mut self, id: u32) -> bool {
        iced_ui::nav_drawn(id)
    }
    fn swap_screen(&mut self, id: u32, world: &mut World) {
        iced_ui::navigate(id, true, world);
    }
    fn push_screen(&mut self, id: u32, world: &mut World) {
        iced_ui::navigate(id, false, world);
    }
    fn run_screen_request(&mut self, world: &mut World) {
        if let Some((form, swap)) = iced_ui::take_screen_request(world) {
            iced_ui::navigate(form, swap, world);
        }
    }
    fn swap_form(&mut self, form: Option<FormKey>, world: &mut World) {
        iced_ui::swap_toolkit_form(form, world);
    }
    fn push_form(&mut self, form: Option<FormKey>, world: &mut World) {
        world_stack::push(form, world);
    }
    fn pop(&mut self, world: &mut World) {
        iced_ui::close_top(world);
    }
    fn pop_to(&mut self, form: FormKey, world: &mut World) {
        // the form the toolkit's top: the model-backed screens over it close (the chat input over the main game
        // form), as the toolkit's forms over it did
        if world_stack::current_key() == Some(form) {
            iced_ui::nav_pop_over_toolkit(world);
        }
        world_stack::pop_to(Some(form), world);
    }
    fn on_stack(&mut self, form: Option<FormKey>) -> bool {
        world_stack::on_stack(form)
    }
    fn delete_form(&mut self, form: FormKey, world: &mut World) {
        self.0.c.uim_delete_form(FormKey::word(Some(form)), world);
    }
    fn redraw(&mut self) {
        crate::frame::request_redraw();
    }
    fn resize_to_game(&mut self, world: &mut World) {
        self.0.c.uim_resize_game(world);
    }
    fn resize_to_menu(&mut self, world: &mut World) {
        self.0.c.uim_resize_menu(world);
    }
    fn activate_game_screen(&mut self, world: &mut World) {
        self.0.c.uim_screen_active(world);
    }
    fn set_bar(&mut self, id: u32, bar: u32, value: i32) {
        iced_ui::with_nav_model(id, |model| model.set_bar_value(bar, value));
    }
    fn show_loading_text(&mut self, text: i64) {
        self.0.c.uim_show_loading_text(text);
    }
    fn select_editor_tab(&mut self, tab: u8, page: i64, world: &mut World) {
        self.0.c.uim_select_tab(tab, page, world);
    }

    fn show_epoch_name(&mut self, world: &mut World) {
        self.0.c.uim_show_epoch_name(world);
    }
    fn update_background_media(&mut self, world: &mut World) {
        self.update_hud(HudUpdate::BackgroundMedia { only_if_visible: true }, world);
    }
    fn refresh_group(&mut self) {
        crate::hud::main_form_fields::with_fields(ui_objects::main_game_word(), |r| r.mRefreshGroup = true);
    }
    fn update_icon_bar(&mut self, world: &mut World) {
        self.update_hud(HudUpdate::IconBar, world);
        self.0.ui.posts.acknowledge_icon_bar();
    }
    fn hide_messages(&mut self, world: &mut World) {
        self.update_hud(HudUpdate::HideMessages, world);
    }
    fn pause_information(&mut self, paused: bool, world: &mut World) {
        self.update_hud(HudUpdate::PauseInformation(paused), world);
    }
    fn refresh_saved_group(&mut self, control: u32, world: &mut World) {
        let record = iced_ui::hud_model::record_saved_group;
        crate::menu::shells_saved::refresh(self.0.c, control, false, record, world);
    }

    fn show_information(&mut self, key: usize, world: &mut World) {
        if let Some(dialog) = self.0.ui.queued_dialog(key) {
            self.0.c.uim_show_information(ui_objects::main_game_word(), key, dialog, world);
        }
    }
    fn log_dialog(&mut self, key: usize) {
        crate::menu::chat_log_ffi::log_dialog(self.0.ui, key);
    }
    fn delete_dialog(&mut self, key: usize) {
        self.0.ui.release_dialog(key);
    }
    fn has_error_callback(&mut self, key: usize) -> bool {
        self.0.c.uim_error_has_callback(key)
    }
    fn call_error_callback(&mut self, key: usize, world: &mut World) {
        self.0.c.uim_error_callback(key, world);
    }
    fn delete_error_data(&mut self, key: usize) {
        self.0.c.uim_delete_error_data(key);
    }
    fn take_chat(&mut self, key: usize) -> Option<ChatLogEntry> {
        self.0.ui.owner.ui.take_chat(key)
    }
    fn show_chat(&mut self, line: &ChatLogEntry) {
        if self.main_form() != 0 {
            let name = String::from_utf8_lossy(&line.name).into_owned();
            let text = String::from_utf8_lossy(&line.text).into_owned();
            iced_ui::hud_model::chat::post(name, text, line.colour, line.time);
        }
    }
    fn log_chat(&mut self, line: ChatLogEntry) {
        crate::menu::chat_log_ffi::add(self.0.ui.owner, line);
    }

    fn process_event(&mut self, key: usize, world: &mut World) {
        if let Some(event) = UI.matching(self.0.ui).and_then(|ui| ui.take_event(key)) {
            event.process(0, None, world);
        }
    }
    fn quick_load(&mut self, key: usize, world: &mut World) {
        // The editor owns the shared quick-save file. Loading reads from
        // disk and must not change the flags of an already queued save.
        let c = &mut *self.0.c;
        let load = c.new_editor_quick_load();
        c.post_action(load, world);
        c.action_dereference(load, world);
        c.action_dereference(key, world);
    }
    fn quit(&mut self) {
        if let Some(ui) = UI.matching(self.0.ui) {
            ui.mIsQuitting.store(true, Ordering::Release);
        }
    }
    fn queue_done(&mut self) {
        if let Some(ui) = UI.matching(self.0.ui) {
            if let Some(event) = &ui.mMessageQueueDone {
                event.set();
            }
        }
    }

    fn post_load(&mut self) {
        self.0.post_load(false, false);
    }
    fn save_and_test_scenario(&mut self, world: &mut World) {
        ui_game::save_and_test_scenario(&mut self.0, world);
    }
    fn test_scenario(&mut self, world: &mut World) {
        ui_game::test_scenario(&mut self.0, world);
    }
    fn load_from_editor(&mut self, world: &mut World) {
        ui_game::start_loading_from_editor(&mut self.0, world);
    }
    fn host_gone(&mut self, world: &mut World) {
        let c = &mut *self.0.c;
        c.set_quit_flag();
        let action = c.boot_client_host_gone_new();
        c.post_action(action, world);
        c.action_dereference(action, world);
        c.client_disconnect();
        if c.communications() != 0 {
            c.delete_communications();
        }
        ui_calls::new_client(c, self.0.ui.owner);
    }
    fn show_civilization_builder(&mut self, request: BuilderRequest, world: &mut World) {
        // The editor's civilization is held while the builder reads it. An editor that closed since the post has none.
        let mut held = None;
        if let BuilderRequest::Civilization { civ, editor: true } = request {
            if ui_objects::editor_word() == civ {
                held = world_form::editor_owner(civ);
            }
            if held.is_none() {
                return;
            }
        }
        ui_game::show_civilization_builder(&mut self.0, request, world);
        drop(held);
    }
    fn update_lobby(&mut self, update: LobbyUpdate, world: &mut World) {
        self.0.c.uim_update_lobby(update, world);
    }
    fn show_lag_status(&mut self, player: u32, lagging: bool, world: &mut World) {
        self.0.c.uim_show_lag_status(player, lagging, world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    /// The calls `ask` makes on a host over `fake`, and its answer.
    fn asked<R>(mut fake: Fake, ask: impl FnOnce(&mut Messages<'_, Fake>, &mut World) -> R) -> (R, String) {
        let ui = EeScreensUserInterfaceFields::default();
        let answer = ask(&mut Messages::new(&mut fake, &ui), &mut World::new());
        (answer, fake.calls())
    }

    #[test]
    fn the_capture_waits_then_frees_its_surface_unless_none() {
        let mut fake = Fake::default();
        fake.answer("uim_capture_event", &[1]).answer("uim_capture_width", &[-1]);
        take_capture(&mut fake, 5, true);
        assert_eq!(
            fake.calls(),
            "uim_capture_event(5)\nuim_capture_post(5)\nuim_capture_wait(5)\nuim_capture_event_free(5)\n\
             uim_capture_width(5)\nuim_capture_delete(5)\nrequest_redraw()"
        );
        let mut fake = Fake::default();
        take_capture(&mut fake, 5, true);
        assert!(fake.calls().starts_with("uim_capture_event(5)\nuim_verify(1956)"));
        assert!(fake.calls().contains("uim_capture_surface_release(5)"));
    }

    #[test]
    fn the_icon_bar_update_clears_its_post() {
        let mut fake = Fake::default();
        fake.answer("uim_has_manager", &[1]).answer("uim_main_form", &[8]);
        let (_, calls) = asked(fake, |h, w| {
            let posts = &h.0.ui.posts;
            assert!(posts.icon_bar_once() && !posts.icon_bar_once());
            h.update_icon_bar(w);
            assert!(posts.icon_bar_once());
        });
        assert_eq!(calls, "uim_has_manager()\nuim_main_form()\nhud_update(8, IconBar)");
    }

    #[test]
    fn the_world_locks() {
        let (_, calls) = asked(Fake::default(), |h, _| {
            for lock in [UiLock::WorldRead, UiLock::WorldWrite] {
                h.lock(lock);
                h.unlock(lock);
            }
        });
        assert_eq!(calls, "world_read_lock()\nworld_read_unlock()\nworld_write_lock()\nworld_write_unlock()");
    }

    #[test]
    fn a_gone_host_boots_the_client() {
        assert_eq!(
            asked(Fake::default(), |h, w| h.host_gone(w)).1,
            "set_quit_flag()\nboot_client_host_gone_new()\npost_action(0)\naction_dereference(0)\nclient_disconnect()\n\
             communications()\nnew_client()\nclient_start_threads()"
        );
    }

    #[test]
    fn quick_load_posts_a_distinct_action_and_releases_both_references() {
        let mut fake = Fake::default();
        fake.answer("new_editor_quick_load", &[73]);
        assert_eq!(
            asked(fake, |h, w| h.quick_load(91, w)).1,
            "new_editor_quick_load()\npost_action(73)\naction_dereference(73)\naction_dereference(91)"
        );
    }

    #[test]
    fn the_answers_and_the_dialogs() {
        let mut fake = Fake::default();
        fake.answer("uim_gfx_paused", &[1]);
        assert!(asked(fake, |h, _| h.graphics_paused()).0);
        // one released since its post is logged as an empty line
        let logged = |h: &mut Messages<'_, Fake>, _: &mut World| {
            crate::menu::chat_log_ffi::clear(h.0.ui.owner);
            h.log_dialog(8);
            crate::menu::chat_log_ffi::count(h.0.ui.owner)
        };
        assert_eq!(asked(Fake::default(), logged), (1, String::new()));
        // a dialog released since its post shows nothing
        assert_eq!(asked(Fake::default(), |h, w| h.show_information(8, w)).1, "");
    }

    /// The builder of an editor that closed since the post never opens.
    #[test]
    fn a_closed_editors_builder_does_not_open() {
        let request = BuilderRequest::Civilization { civ: usize::MAX, editor: true };
        assert_eq!(asked(Fake::default(), |h, w| h.show_civilization_builder(request, w)).1, "");
    }
}
