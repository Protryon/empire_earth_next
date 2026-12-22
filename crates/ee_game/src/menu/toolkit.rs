//! Operations on form navigation and events shared by the screens.
//! Individual controls and their triggers are owned by the screen models.

use crate::menu::menus::*;
use crate::menu::save_load::{EE_SCREENS_OP_CURRENT_FORM_IS, EE_SCREENS_OP_SWAP_FORM};
use crate::ui_runtime::world_form::FormKey;

fn event_group(op: u32, a: u32, b: u32) -> Option<u32> {
    match op {
        // The settings form's open event belongs to its model.
        #[cfg(not(test))]
        EE_SCREENS_OP_OPEN_EVENT if a == crate::iced_ui::FORM_SETTINGS => {
            crate::menu::settings_form_ffi::set_open_event(b);
        }
        // The lobby selects the load handler before pushing the screen.
        EE_SCREENS_OP_OPEN_EVENT if a == crate::iced_ui::FORM_IN_GAME_LOAD => {
            crate::iced_ui::set_nav_open_event(a, b);
        }
        // Other screens use fixed lifecycle handlers in navigation.
        EE_SCREENS_OP_OPEN_EVENT | EE_SCREENS_OP_CLOSE_EVENT => {}
        _ => return None,
    }
    Some(0)
}

/// Returns `None` for operations handled outside the form toolkit.
pub(crate) fn op(form: Option<FormKey>, op: u32, a: u32, b: u32, sim_world: &mut ee_sim::World) -> Option<u32> {
    if let Some(r) = crate::hud::hud_direct::main_game(FormKey::word(form), op, a, sim_world) {
        return Some(r);
    }
    if let Some(r) = event_group(op, a, b) {
        return Some(r);
    }
    let r = match op {
        EE_SCREENS_OP_PUSH | EE_SCREENS_OP_SWAP_FORM => {
            crate::iced_ui::navigate(a, op == EE_SCREENS_OP_SWAP_FORM, sim_world);
            0
        }
        EE_SCREENS_OP_POP => {
            crate::iced_ui::close_top(sim_world);
            0
        }
        EE_SCREENS_OP_CURRENT_FORM_IS => crate::iced_ui::current_form_is(a) as u32,
        _ => return None,
    };
    Some(r)
}

#[cfg(test)]
#[path = "toolkit_tests.rs"]
mod tests;
