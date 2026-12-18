//! Dispatch thread messages on their receiving UI and handle window events.

use crate::ui_runtime::ui_objects::EeScreensUserInterfaceFields;

use crate::ui_runtime::ui_thread::{event_kind, handle_event, handle_message, EventState, UiHost};

/// cbindgen:ignore
mod sys {
    extern "C" {}
}

struct MessageHost<'a>(&'a EeScreensUserInterfaceFields);

impl UiHost for MessageHost<'_> {
    fn take_chat(&mut self, entry: usize) -> Option<crate::menu::chat_log::ChatLogEntry> {
        self.0.session.ui.take_chat(entry)
    }

    fn show_chat(&mut self, line: &crate::menu::chat_log::ChatLogEntry, sim_world: &mut ee_sim::World) {
        if crate::ui_runtime::ui_message_calls::main_form(&mut crate::ui_host::game_cpp::Ffi) != 0 {
            let name = String::from_utf8_lossy(&line.name).into_owned();
            let text = String::from_utf8_lossy(&line.text).into_owned();
            crate::iced_ui::hud_model::chat::post(name, text, line.colour, line.time, sim_world);
        }
    }

    fn log_chat(&mut self, line: crate::menu::chat_log::ChatLogEntry) {
        crate::menu::chat_log_ffi::add(line);
    }

    fn op(&mut self, op: u32, a: i64, b: i64, c: i64, sim_world: &mut ee_sim::World) -> i64 {
        if op == crate::ui_runtime::ui_thread::EE_SCREENS_UI_OP_CHANGE_RASTERIZER {
            crate::ui_host::ui_calls::change_rasterizer(
                &mut crate::ui_host::game_cpp::Ffi,
                self.0.owner,
                a as i32,
                b as i32,
                sim_world,
            );
            return 0;
        }
        if let Ok(by_id) = crate::hud::hud_views::ById::try_from((op, [a, b, c])) {
            return crate::hud::hud_views::ui_message_by_id(by_id, sim_world);
        }
        if let Some(r) = crate::ui_runtime::ui_objects_ffi::ui_message(self.0, op, a, b, c, sim_world) {
            return r;
        }
        if let Some(r) = crate::ui_host::ui_direct::ui_message(op, a, sim_world) {
            return r;
        }
        if let Some(r) = crate::hud::hud_views::ui_message_manager(op, a, sim_world) {
            return r;
        }
        if let Some(r) =
            crate::ui_host::ui_calls::ui_message(&mut crate::ui_host::game_cpp::Ffi, op, a, sim_world, self.0.owner)
        {
            return r;
        }
        crate::ui_runtime::ui_message_calls::ui_message(
            &mut crate::ui_host::game_cpp::Ffi,
            core::ptr::from_ref(self.0) as usize,
            op,
            a,
            b,
            c,
            sim_world,
        )
    }
}

struct EventHost;

impl UiHost for EventHost {
    fn op(&mut self, op: u32, a: i64, _b: i64, _c: i64, _sim_world: &mut ee_sim::World) -> i64 {
        if let Some(r) = crate::ui_runtime::ui_objects_ffi::ui_event(op, a) {
            return r;
        }
        crate::ui_host::ui_calls::ui_event(&mut crate::ui_host::game_cpp::Ffi, op, a).unwrap_or(0)
    }
}

/// `EEUserInterface::HandleMessage`: the thread message `posted` with its two parameters, on the UI object `ui`.
pub(super) fn ee_screens_ui_message(
    ui: &EeScreensUserInterfaceFields,
    posted: ee_base::ts::Posted,
    sim_world: &mut ee_sim::World,
) {
    handle_message(&mut MessageHost(ui), posted.message, posted.first as i64, posted.second as i64, sim_world);
}

static SCREENS_UI_EVENT_STATE: EventState = EventState::new();

/// Iced receives characters and preedit text in the window pump. Only window
/// state changes need the game thread handler.
pub fn ee_screens_ui_event(event: &ee_base::plat_ui::event::Event, sim_world: &mut ee_sim::World) {
    handle_event(&mut EventHost, &SCREENS_UI_EVENT_STATE, event_kind(event), sim_world);
}
