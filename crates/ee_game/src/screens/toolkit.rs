//! Operations on form navigation and events shared by the screens.
//! Individual controls and their triggers are owned by the screen models.

use super::ui_objects::live_manager;
use crate::screens::menus::*;
use crate::screens::save_load::{EE_SCREENS_OP_CURRENT_FORM_IS, EE_SCREENS_OP_SWAP_FORM};
use core::ffi::c_void;

/// Only the HUD and editor still hold lifecycle handlers. A missing record
/// needs no allocation, and a zero event clears the existing binding.
fn set_form_event(form: *mut c_void, index: usize, code: u32) {
    let Some(target) = super::world_form::get(form) else { return };
    let event = super::cpp_events::screen_event(code, 0, 0) as usize;
    target.events.set(index, event);
    if event != 0 {
        super::obj_direct::ref_release(event);
    }
}

fn event_group(op: u32, a: u32, b: u32) -> Option<u32> {
    match op {
        // The settings form's open event belongs to its model.
        #[cfg(not(test))]
        EE_SCREENS_OP_OPEN_EVENT if a == crate::iced_ui::FORM_SETTINGS => {
            crate::screens::settings_form_ffi::set_open_event(b);
        }
        // and the load screen's (form 4, model-backed: the lobby's load screens set its open event; the screen stack
        // runs it at the push)
        EE_SCREENS_OP_OPEN_EVENT if a == crate::iced_ui::FORM_IN_GAME_LOAD => {
            crate::iced_ui::set_nav_open_event(a, b);
        }
        // Other model-backed screens have fixed lifecycle handlers in navigation (e.g. Single Player and
        // Campaign). There is no toolkit form to hold an event or release it at close.
        EE_SCREENS_OP_OPEN_EVENT | EE_SCREENS_OP_CLOSE_EVENT if !crate::iced_ui::creates_toolkit_form(a) => {}
        EE_SCREENS_OP_OPEN_EVENT | EE_SCREENS_OP_CLOSE_EVENT => {
            if let Some(manager) = live_manager() {
                set_form_event(manager.form_by_id(a), usize::from(op == EE_SCREENS_OP_CLOSE_EVENT), b);
            }
        }
        _ => return None,
    }
    Some(0)
}

/// Returns `None` for operations handled outside the form toolkit.
pub(crate) fn op(form: *mut c_void, op: u32, a: u32, b: u32) -> Option<u32> {
    ee_ui::direct::check_op("op", op);
    if let Some(r) = crate::screens::hud_direct::main_game(form, op, a) {
        return Some(r);
    }
    if let Some(r) = event_group(op, a, b) {
        return Some(r);
    }
    let r = match op {
        EE_SCREENS_OP_PUSH | EE_SCREENS_OP_SWAP_FORM => {
            crate::iced_ui::navigate(live_manager(), a, op == EE_SCREENS_OP_SWAP_FORM);
            0
        }
        EE_SCREENS_OP_POP => {
            crate::iced_ui::close_top(live_manager());
            0
        }
        EE_SCREENS_OP_CURRENT_FORM_IS => crate::iced_ui::current_form_is(live_manager(), a) as u32,
        _ => return None,
    };
    Some(r)
}

#[cfg(test)]
#[path = "toolkit_tests.rs"]
mod tests;
