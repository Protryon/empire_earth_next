//! Chat controls live in the iced navigation model. The shared host still
//! serves world reads, network messages and game string lookups.

use ee_sim::World;

use crate::hud::{hud_sends, main_game::MainGameHost};
use crate::iced_ui::{
    self,
    chat_input::{Recipient, CTL_EDIT},
    chat_log::CTL_LOG,
    nav::{HotKey, Model, Trigger},
    FORM_CHAT_LOG,
};
use crate::menu::chat::*;
use crate::menu::menus::EE_SCREENS_TEXT_STRING;
use crate::menu::menus_ffi::{control_call, ControlCall, Form};
use crate::ui_host::{
    game_calls,
    game_cpp::{Cpp, EeScreensShimText, Ffi},
    game_texts,
};
use crate::ui_runtime::ui_objects;

/// One of the chat forms' events and its result; `None` for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32, world: &mut World) -> Option<i32> {
    crate::menu::chat::dispatch(host, event, world)
}

fn input(control: u32, call: ControlCall<'_>) -> u32 {
    iced_ui::nav_top_form().map_or(0, |form| control_call(form, control, call).value())
}

fn log(change: impl FnOnce(&mut Model)) {
    iced_ui::with_nav_model(FORM_CHAT_LOG, change);
}

impl ChatInputView for Form {
    fn string(&mut self, id: u32, world: &mut World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id, world)
    }
    fn typed(&mut self) -> Vec<u8> {
        iced_ui::nav_edit_text(CTL_EDIT)
    }
    fn observer(&mut self, world: &World) -> bool {
        self.view_flag(EE_SCREENS_GAME_CH_OBSERVER, 0, world)
    }
    fn checked(&mut self, recipient: Recipient) -> bool {
        input(recipient.control(), ControlCall::RadioChecked) != 0
    }
}

impl ChatInputHost for Form {
    fn send_on_enter(&mut self, event: u32) {
        self.add_hot_key(HotKey { key: HotKey::KEY_RETURN, modifier: HotKey::NO_MODIFIER, event });
    }
    fn add_hot_key(&mut self, key: HotKey) {
        input(0, ControlCall::HotKey(key));
    }
    fn clear_hot_keys(&mut self) {
        input(0, ControlCall::ClearHotKeys);
    }
    fn check(&mut self, recipient: Recipient) {
        input(recipient.control(), ControlCall::CheckRadio);
    }
    fn on_check(&mut self, recipient: Recipient, event: u32) {
        input(recipient.control(), ControlCall::Trigger(Trigger::Checked, event));
    }
    fn hide(&mut self, recipient: Recipient) {
        input(recipient.control(), ControlCall::DisplayMode(0));
    }
    // (iced owns the text input's focus; the recorded original's events are the replay's)
    fn focus_edit_box(&mut self) {}
    fn on_keyboard(&mut self, _: u32) {}
    fn keyboard_captured(&mut self) -> bool {
        false
    }
    fn set_tab_stop(&mut self, _: u32) {}
    fn mouse_inside(&mut self) -> bool {
        game_calls::ch_mouse_inside(&mut Ffi, self.word())
    }
    fn close(&mut self) -> i32 {
        ui_objects::UiSignal::CloseForm(ui_objects::main_game_form()).post();
        0
    }

    fn has_player(&mut self, world: &World) -> bool {
        MainGameHost::has_player(self, world)
    }
    fn chat_type(&mut self, world: &World) -> u32 {
        self.view(EE_SCREENS_GAME_CH_PLAYER_TYPE, 0, 0, world).unwrap_or(0)
    }
    fn send_recipient(&mut self, recipient: Recipient) {
        hud_sends::send(&hud_sends::chat_type(recipient.chat_type()));
    }
    fn cheats_enabled(&mut self, world: &World) -> bool {
        self.view_flag(EE_SCREENS_GAME_CH_CHEATS, 0, world)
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
    fn string(&mut self, id: u32, world: &mut World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id, world)
    }
    fn entries(&mut self, world: &World) -> Vec<ChatEntry> {
        let count = self.view(EE_SCREENS_GAME_CL_COUNT, 0, 0, world).unwrap_or(0);
        (0..count)
            .map(|entry| ChatEntry {
                sender: self.view_text(EE_SCREENS_TEXT_CL_NAME, entry, world).unwrap_or_default(),
                text: self.view_text(EE_SCREENS_TEXT_CL_TEXT, entry, world).unwrap_or_default(),
            })
            .collect()
    }
    fn player_name(&mut self, world: &mut World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_CL_PLAYER, 0, world)
    }
    fn start(&mut self) {
        log(|model| {
            model.label_clear(CTL_LOG);
            model.set_label_centered(CTL_LOG, false);
        });
    }
    fn center(&mut self) {
        log(|model| model.set_label_centered(CTL_LOG, true));
    }
    fn append(&mut self, line: &[u8]) {
        log(|model| model.label_append(CTL_LOG, line));
    }
    fn scroll_to_end(&mut self) {
        log(|model| model.set_label_start_line(CTL_LOG, model.label_line_count(CTL_LOG).wrapping_sub(1)));
    }
    fn mouse_inside(&mut self) -> bool {
        game_calls::ch_mouse_inside(&mut Ffi, self.word())
    }
    fn pop(&mut self, world: &mut World) {
        iced_ui::close_top(world);
    }
    fn post_event(&mut self, event: u32) {
        game_calls::post_event(&mut Ffi, event);
    }
    fn pause(&mut self) {
        game_calls::pause(&mut Ffi);
    }
    fn unpause(&mut self) {
        game_calls::cl_unpause(&mut Ffi);
    }
}
