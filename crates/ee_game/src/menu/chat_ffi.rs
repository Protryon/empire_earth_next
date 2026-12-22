//! Chat controls live in the iced navigation model. The shared host still
//! serves world reads, network messages and game string lookups.

use crate::hud::hud_sends;
use crate::iced_ui::{
    self,
    chat_log::CTL_LOG,
    nav::{HotKey, Trigger},
    FORM_CHAT_LOG,
};
use crate::menu::chat::*;
use crate::menu::menus::EE_SCREENS_TEXT_STRING;
use crate::menu::menus_ffi::{control_call, ControlCall, Form};
use crate::ui_host::{game_calls, game_cpp::Ffi};

/// One of the chat forms' events and its result; `None` for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::menu::chat::dispatch(host, event, sim_world)
}

fn input(control: u32, call: ControlCall<'_>) -> u32 {
    iced_ui::nav_top_form().map_or(0, |form| control_call(form, control, call).value())
}

impl ChatHost for Form {
    fn call(&mut self, request: ChatOp, world: &mut ee_sim::World) -> u32 {
        match request {
            ChatOp::BindSend(event) => {
                input(0, ControlCall::HotKey(HotKey { key: HotKey::KEY_RETURN, modifier: HotKey::NO_MODIFIER, event }))
            }
            ChatOp::Hotkey(key, modifier, event) => input(0, ControlCall::HotKey(HotKey { key, modifier, event })),
            ChatOp::ClearHotkeys => input(0, ControlCall::ClearHotKeys),
            ChatOp::Check(radio) => input(radio, ControlCall::CheckRadio),
            ChatOp::Checked(radio) => input(radio, ControlCall::RadioChecked),
            ChatOp::Display(radio, mode) => input(radio, ControlCall::DisplayMode(mode)),
            ChatOp::OnTrigger(radio, id, event) => {
                Trigger::of(id).map_or(0, |trigger| input(radio, ControlCall::Trigger(trigger, event)))
            }
            // Iced owns text input focus. The historical replay host tracks its events.
            ChatOp::Focus(_) | ChatOp::BindFocus(_) | ChatOp::KeyboardCaptured | ChatOp::TabStop(_) => 0,
            ChatOp::StartLog => {
                iced_ui::with_nav_model(FORM_CHAT_LOG, |model| {
                    model.label_clear(CTL_LOG);
                    model.set_label_centered(CTL_LOG, false);
                });
                0
            }
            ChatOp::CenterLog => {
                iced_ui::with_nav_model(FORM_CHAT_LOG, |model| model.set_label_centered(CTL_LOG, true));
                0
            }
            ChatOp::ScrollToEnd => {
                iced_ui::with_nav_model(FORM_CHAT_LOG, |model| {
                    model.set_label_start_line(CTL_LOG, model.label_line_count(CTL_LOG).wrapping_sub(1));
                });
                0
            }
            ChatOp::Pop => {
                iced_ui::close_top(world);
                0
            }
            ChatOp::HasPlayer => self.op(crate::hud::main_game::EE_SCREENS_GAME_MG_HAS_PLAYER, 0, 0, 0, 0, world),
            ChatOp::Observer => self.op(EE_SCREENS_GAME_CH_OBSERVER, 0, 0, 0, 0, world),
            ChatOp::PlayerType => self.op(EE_SCREENS_GAME_CH_PLAYER_TYPE, 0, 0, 0, 0, world),
            ChatOp::Recipient(recipient) => {
                hud_sends::send(&hud_sends::chat_type(recipient));
                0
            }
            ChatOp::MouseInside => game_calls::ch_mouse_inside(&mut Ffi, self.word()),
            ChatOp::CloseInput => self.op(EE_SCREENS_GAME_CH_CLOSE, 0, 0, 0, 0, world),
            ChatOp::Cheats => self.op(EE_SCREENS_GAME_CH_CHEATS, 0, 0, 0, 0, world),
            ChatOp::Pause => {
                game_calls::pause(&mut Ffi);
                0
            }
            ChatOp::LogCount => self.op(EE_SCREENS_GAME_CL_COUNT, 0, 0, 0, 0, world),
            ChatOp::Unpause => {
                game_calls::cl_unpause(&mut Ffi);
                0
            }
            ChatOp::Post(event) => {
                game_calls::post_event(&mut Ffi, event);
                0
            }
        }
    }

    fn text(&mut self, source: ChatText, world: &mut ee_sim::World) -> Vec<u8> {
        match source {
            ChatText::Input => iced_ui::nav_edit_text(iced_ui::chat_input::CTL_EDIT),
            ChatText::Player => self.get(EE_SCREENS_TEXT_CL_PLAYER, 0, world),
            ChatText::Sender(row) => self.get(EE_SCREENS_TEXT_CL_NAME, row, world),
            ChatText::Message(row) => self.get(EE_SCREENS_TEXT_CL_TEXT, row, world),
        }
    }

    fn put_text(&mut self, destination: ChatOutput, text: &[u8], world: &mut ee_sim::World) {
        match destination {
            ChatOutput::Cheat => {
                self.put(EE_SCREENS_TEXT_CH_CHEAT, 0, text, world);
            }
            ChatOutput::Chat => {
                self.put(EE_SCREENS_TEXT_CH_CHAT, 0, text, world);
            }
            ChatOutput::Log => {
                iced_ui::with_nav_model(FORM_CHAT_LOG, |model| model.label_append(CTL_LOG, text));
            }
        }
    }

    fn string(&mut self, id: u32, world: &mut ee_sim::World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id, world)
    }
}
