//! Chat controls live in the iced navigation model. The shared host still
//! serves world reads, network messages and game string lookups.

use ee_sim::World;

use crate::hud::{hud_sends, main_game::MainGameHost};
use crate::iced_ui::{
    self,
    chat_input::{self, Recipient},
    chat_log,
    nav::{HotKey, Model, Trigger},
    ScreenId,
};
use crate::menu::chat::*;
use crate::menu::menus_ffi::{on_model, pick_on_model, Form};
use crate::ui_host::{
    game_calls,
    game_cpp::{Cpp, EeScreensShimText, Ffi},
    game_texts, game_view,
};
use crate::ui_runtime::ui_objects;

fn input<R: Default>(f: impl FnOnce(&mut Model) -> R) -> R {
    iced_ui::nav_top().map_or_else(R::default, |screen| on_model(screen, f))
}

/// The control of the messages in the log's model.
const LOG: u32 = chat_log::Control::Log as u32;

fn log(change: impl FnOnce(&mut Model)) {
    iced_ui::with_nav_model(ScreenId::ChatLog, change);
}

impl ChatInputView for Form {
    fn string(&mut self, id: u32, _: &mut World) -> Vec<u8> {
        game_calls::string(id)
    }
    fn typed(&mut self) -> Vec<u8> {
        iced_ui::nav_edit_text(chat_input::Control::Edit.number())
    }
    fn observer(&mut self, world: &World) -> bool {
        game_view::chat_observer(world)
    }
    fn checked(&mut self, recipient: Recipient) -> bool {
        input(|m| m.radio_checked(recipient.control()))
    }
}

impl ChatInputHost for Form {
    fn send_on_enter(&mut self, event: ChatEvent) {
        self.add_hot_key(HotKey { key: HotKey::KEY_RETURN, modifier: HotKey::NO_MODIFIER, event: event.into() });
    }
    fn add_hot_key(&mut self, key: HotKey) {
        input(|m| m.add_hot_key(key));
    }
    fn clear_hot_keys(&mut self) {
        input(|m| m.clear_hot_keys());
    }
    fn check(&mut self, recipient: Recipient) {
        if let Some(screen) = iced_ui::nav_top() {
            pick_on_model(screen, |m| m.check_radio(recipient.control()));
        }
    }
    fn on_check(&mut self, recipient: Recipient, event: ChatEvent) {
        input(|m| m.set_trigger(recipient.control(), Trigger::Checked, event));
    }
    fn hide(&mut self, recipient: Recipient) {
        input(|m| m.set_display_mode(recipient.control(), 0));
    }
    // (iced owns the text input's focus; the recorded original's events are the replay's)
    fn focus_edit_box(&mut self) {}
    fn on_keyboard(&mut self, _: ChatEvent) {}
    fn keyboard_captured(&mut self) -> bool {
        false
    }
    fn set_tab_stop(&mut self, _: u32) {}
    fn mouse_inside(&mut self) -> bool {
        game_calls::ch_mouse_inside(&mut Ffi, self.0)
    }
    fn close(&mut self) -> i32 {
        ui_objects::UiSignal::CloseForm(ui_objects::main_game_form()).post();
        0
    }

    fn has_player(&mut self, world: &World) -> bool {
        MainGameHost::has_player(self, world)
    }
    fn chat_type(&mut self, world: &World) -> u32 {
        game_view::chat_type(world)
    }
    fn send_recipient(&mut self, recipient: Recipient) {
        hud_sends::send(&hud_sends::chat_type(recipient.chat_type()));
    }
    fn cheats_enabled(&mut self, world: &World) -> bool {
        game_view::cheats_enabled(world)
    }
    fn send_cheat(&mut self, line: &[u8], world: &mut World) {
        let owner = ui_objects::ui().expect("active menu interface").owner;
        game_texts::send_cheat(&mut Ffi, line, world, owner);
    }
    fn send_chat(&mut self, line: &[u8]) {
        Ffi.tp_ch_chat(EeScreensShimText::of(line));
    }
}

impl ChatLogHost for Form {
    fn string(&mut self, id: u32, _: &mut World) -> Vec<u8> {
        game_calls::string(id)
    }
    fn entries(&mut self, _: &World) -> Vec<ChatEntry> {
        game_view::chat_log()
    }
    fn player_name(&mut self, world: &mut World) -> Vec<u8> {
        game_view::current_player_name(&mut Ffi, world)
    }
    fn start(&mut self) {
        log(|model| {
            model.label_clear(LOG);
            model.set_label_centered(LOG, false);
        });
    }
    fn center(&mut self) {
        log(|model| model.set_label_centered(LOG, true));
    }
    fn append(&mut self, line: &[u8]) {
        log(|model| model.label_append(LOG, line));
    }
    fn scroll_to_end(&mut self) {
        log(|model| model.set_label_start_line(LOG, model.label_line_count(LOG).wrapping_sub(1)));
    }
    fn mouse_inside(&mut self) -> bool {
        game_calls::ch_mouse_inside(&mut Ffi, self.0)
    }
    fn pop(&mut self, world: &mut World) {
        iced_ui::close_top(world);
    }
    fn post_event(&mut self, event: ChatLogEvent) {
        game_calls::post_event(&mut Ffi, event);
    }
    fn pause(&mut self) {
        game_calls::pause(&mut Ffi);
    }
    fn unpause(&mut self) {
        game_calls::cl_unpause(&mut Ffi);
    }
}
