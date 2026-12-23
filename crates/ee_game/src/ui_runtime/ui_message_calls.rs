//! The live host of the UI thread's signals (`ui_thread.rs`) over the one-statement shims.

use crate::civilization::CivSource;
use crate::hud::main_form::HudUpdate;
use crate::iced_ui;
use crate::input::mouse_modes::MouseMode;
use crate::menu::chat_log::ChatLogEntry;
use crate::menu::dialog::request::Answer;
use crate::ui_host::game_cpp::Cpp;
use crate::ui_host::ui_calls;
use crate::ui_runtime::game_event::UiEvent;
use crate::ui_runtime::ui_game::{self, BuilderRequest, StartHost};
use crate::ui_runtime::ui_game_calls::GameHost;
use crate::ui_runtime::ui_objects::{self, EeScreensUserInterfaceFields, QueuedDialog, UI};
use crate::ui_runtime::ui_thread::{LobbyUpdate, MessageHost, UiLock};
use crate::ui_runtime::world_form::{self, FormKey};
use crate::ui_runtime::world_stack;
use ee_sim::World;
use std::sync::atomic::Ordering;

/// The messages of the UI that received them.
pub(crate) struct Messages<'a, C: Cpp>(pub(crate) GameHost<'a, C>);

impl<'a, C: Cpp> Messages<'a, C> {
    pub(crate) fn new(c: &'a mut C, ui: &'a EeScreensUserInterfaceFields) -> Self {
        Self(GameHost { c, ui })
    }

    /// The main game form (`None` without the UI manager).
    fn main_form(&mut self) -> Option<FormKey> {
        if self.0.c.uim_has_manager() {
            self.0.c.uim_main_form()
        } else {
            None
        }
    }

    fn update_hud(&mut self, update: HudUpdate, world: &mut World) {
        let main = self.main_form();
        self.0.c.hud_update(main, update, world);
    }
}

/// A screenshot, drawn and saved by the graphics thread and waited for: `width` pixels for the whole map, -1 for the
/// view as it is. `plain`: the screen as it is shown; otherwise the user interface is left out of the picture. Call it
/// with no World held: the graphics thread enters the World for the capture's frames.
pub(crate) fn take_capture<C: Cpp + ?Sized>(c: &mut C, width: i32, plain: bool) {
    if !plain {
        c.uim_reset_gfx_values();
    }
    c.uim_save_screenshot(width, plain);
    if !plain {
        c.uim_post_gfx_all();
    }
    c.request_redraw();
}

impl<C: Cpp> MessageHost for Messages<'_, C> {
    #[cfg(not(test))]
    fn defer_join_loading(&mut self) -> bool {
        crate::lobby::shell::defer_join_loading()
    }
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
    fn wait_graphics_paused(&mut self, paused: bool) {
        self.0.c.gfx_wait_paused(paused);
    }
    fn change_rasterizer(&mut self, world: &mut World) {
        ui_calls::change_rasterizer(self.0.c, world);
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
    fn current_form_is(&mut self, screen: iced_ui::ScreenId) -> bool {
        iced_ui::current_form_is(screen)
    }
    fn screen_visible(&mut self, screen: iced_ui::ScreenId) -> bool {
        iced_ui::nav_drawn(screen)
    }
    fn swap_screen(&mut self, screen: iced_ui::ScreenId, world: &mut World) {
        iced_ui::navigate(screen, true, world);
    }
    fn push_screen(&mut self, screen: iced_ui::ScreenId, world: &mut World) {
        iced_ui::navigate(screen, false, world);
    }
    fn run_screen_request(&mut self, world: &mut World) {
        if let Some((screen, swap)) = iced_ui::take_screen_request(world) {
            iced_ui::navigate(screen, swap, world);
        }
    }
    fn swap_form(&mut self, form: Option<FormKey>, world: &mut World) {
        iced_ui::swap_toolkit_form(form, world);
    }
    fn push_form(&mut self, form: Option<FormKey>, world: &mut World) {
        world_stack::push(form, world);
    }
    fn show_main_screen(&mut self, game: bool, world: &mut World) {
        let form = if game { ui_objects::main_game_form() } else { ui_objects::editor_form() };
        iced_ui::swap_toolkit_form(form, world);
        if game {
            self.0.ui.owner.ui.blinking.set(false, false);
            self.set_hud_mode(MouseMode::Cinematic, None, world);
        }
    }
    fn set_hud_mode(&mut self, mode: MouseMode, cursor_locked: Option<bool>, world: &mut World) {
        let form = ui_objects::main_game_form();
        #[cfg(not(test))]
        crate::hud::main_form_ffi::set_ui_state_of(form, mode, world);
        #[cfg(test)]
        let _ = (mode, world);
        if let Some(locked) = cursor_locked {
            crate::hud::main_form_fields::with_fields(form, |r| r.mIsCursorLocked = locked);
        }
    }
    fn show_backgrounds(&mut self, show: bool, world: &mut World) {
        self.update_hud(HudUpdate::BackgroundVisibility(show), world);
    }
    fn show_selection(&mut self, world: &mut World) {
        let Some(panel) = crate::hud::main_form_fields::main_group_key(ui_objects::main_game_form()) else { return };
        #[cfg(not(test))]
        crate::hud::main_group_ffi::show_selected_commands(panel, world);
        #[cfg(test)]
        let _ = world;
        crate::hud::main_form_fields::with_group(panel, |g| g.fields.mReset.set(true));
    }
    fn bind_dock(&mut self, dock: Option<i32>) {
        #[cfg(not(test))]
        crate::input::hud_shortcuts::live::dock(dock);
        #[cfg(test)]
        let _ = dock;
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
    fn set_bar(&mut self, screen: iced_ui::ScreenId, bar: u32, value: i32) {
        iced_ui::with_nav_model(screen, |model| model.set_bar_value(bar, value));
    }
    fn show_loading_text(&mut self, text: i32) {
        self.0.c.uim_show_loading_text(text);
    }
    fn select_editor_tab(&mut self, tab: u8, page: i32, world: &mut World) {
        self.0.c.uim_select_tab(tab, page, world);
    }

    fn show_epoch_name(&mut self, world: &mut World) {
        self.0.c.uim_show_epoch_name(world);
    }
    fn update_background_media(&mut self, world: &mut World) {
        self.update_hud(HudUpdate::BackgroundMedia { only_if_visible: true }, world);
    }
    fn refresh_group(&mut self) {
        crate::hud::main_form_fields::with_fields(ui_objects::main_game_form(), |r| r.mRefreshGroup = true);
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

    fn show_information(&mut self, key: usize, dialog: &QueuedDialog, world: &mut World) {
        self.0.c.uim_show_information(ui_objects::main_game_form(), key, dialog.clone(), world);
    }
    fn log_dialog(&mut self, dialog: &QueuedDialog) {
        crate::menu::chat_log_ffi::log_dialog(self.0.ui.owner, &dialog.message);
    }
    fn run_answer(&mut self, answer: Answer, world: &mut World) {
        crate::menu::question_answers_ffi::run(answer, world);
    }
    fn show_chat(&mut self, line: &ChatLogEntry) {
        if self.main_form().is_some() {
            let name = String::from_utf8_lossy(&line.name).into_owned();
            let text = String::from_utf8_lossy(&line.text).into_owned();
            iced_ui::hud_model::chat::post(name, text, line.colour, line.time);
        }
    }
    fn log_chat(&mut self, line: ChatLogEntry) {
        crate::menu::chat_log_ffi::add(self.0.ui.owner, line);
    }

    fn process_event(&mut self, event: &UiEvent, world: &mut World) {
        event.process(None, None, world);
    }
    fn quick_load(&mut self, _: &mut World) {
        // The editor owns the shared quick-save file. Loading reads from
        // disk and must not change the flags of an already queued save.
        self.0.c.post_editor_quick_load();
    }
    fn quit(&mut self) {
        if let Some(ui) = UI.matching(self.0.ui) {
            ui.mIsQuitting.store(true, Ordering::Release);
        }
    }
    fn queue_done(&mut self) {
        if let Some(ui) = UI.matching(self.0.ui) {
            ui.mMessageQueueDone.set();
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
    fn show_civilization_builder(&mut self, request: BuilderRequest, world: &mut World) {
        // The editor's civilization is held while the builder reads it. An editor that closed since the post has none.
        let mut held = None;
        if let BuilderRequest::Create(CivSource::Editor(form)) = request {
            if ui_objects::editor_form() == Some(form) {
                held = world_form::editor_civ(form);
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
    fn a_capture_without_the_interface_takes_it_off_and_posts_it_again() {
        let mut fake = Fake::default();
        take_capture(&mut fake, 1024, true);
        assert_eq!(fake.calls(), "uim_save_screenshot(1024, true)\nrequest_redraw()");
        let mut fake = Fake::default();
        take_capture(&mut fake, -1, false);
        assert_eq!(
            fake.calls(),
            "uim_reset_gfx_values()\nuim_save_screenshot(-1, false)\nuim_post_gfx_all()\nrequest_redraw()"
        );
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
        assert_eq!(calls, "uim_has_manager()\nuim_main_form()\nhud_update(Some(FormKey(8)), IconBar)");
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
    fn quick_load_posts_its_own_action() {
        assert_eq!(asked(Fake::default(), |h, w| h.quick_load(w)).1, "post_editor_quick_load()");
    }

    #[test]
    fn the_answers_and_the_dialogs() {
        assert_eq!(asked(Fake::default(), |h, _| h.wait_graphics_paused(true)).1, "gfx_wait_paused(true)");
        let logged = |h: &mut Messages<'_, Fake>, _: &mut World| {
            crate::menu::chat_log_ffi::clear(h.0.ui.owner);
            let message = std::sync::Arc::new(ee_sim::scenario::elements::EESMDialogMessage::new());
            h.log_dialog(&QueuedDialog { message, worker: Default::default() });
            crate::menu::chat_log_ffi::count(h.0.ui.owner)
        };
        assert_eq!(asked(Fake::default(), logged), (1, String::new()));
    }

    /// The builder of an editor that closed since the post never opens.
    #[test]
    fn a_closed_editors_builder_does_not_open() {
        let request = BuilderRequest::Create(CivSource::Editor(world_form::FormKey::from_word(usize::MAX).unwrap()));
        assert_eq!(asked(Fake::default(), |h, w| h.show_civilization_builder(request, w)).1, "");
    }
}
