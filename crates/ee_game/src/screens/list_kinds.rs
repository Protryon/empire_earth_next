use core::ffi::c_void;

use super::world_form::{self, Slot};

/// Callbacks can close or replace the active form, so retain its state for the call.
pub(crate) fn form_member(form: *mut c_void, slot: Slot) -> isize {
    let Some(state) = world_form::get(form) else { return 0 };
    match state.id() {
        crate::iced_ui::FORM_MAIN_GAME => super::main_form_ffi::lifecycle(form, slot),
        crate::iced_ui::FORM_SCENARIO_EDITOR => {
            match slot {
                Slot::Activate => state.activate(),
                Slot::Deactivate => state.deactivate(),
                _ => return super::editor_form_ffi::editor_slot(form, slot).unwrap_or_default(),
            }
            0
        }
        _ => unreachable!("unknown world form"),
    }
}
