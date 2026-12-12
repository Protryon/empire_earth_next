use core::ffi::c_void;

use super::world_form::{self, Slot};

/// Callbacks can close or replace the active form, so retain its state for the call.
pub(crate) fn form_member(form: *mut c_void, slot: Slot) -> isize {
    let Some(state) = world_form::get(form) else { return 0 };
    match state.id() {
        crate::iced_ui::FORM_MAIN_GAME => main_game_slot(form, slot),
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

/// Run one HUD lifecycle callback with a fresh game action record.
fn main_game_slot(form: *mut c_void, slot: Slot) -> isize {
    use crate::screens::hud_direct::{EeScreensFormCallObjects, FormCallHead};
    use crate::screens::main_form as mf;
    use crate::screens::main_form_ffi::{ee_screens_main_form_copy_data, ee_screens_main_form_member};
    use ee_base::ustring::{ee_uwstring_new, EeUWideStringObj};
    use Slot as S;
    let which = match slot {
        S::Activate => mf::EE_SCREENS_MF_DO_ACTIVATE,
        S::Deactivate => mf::EE_SCREENS_MF_DO_DEACTIVATE,
        S::Close => mf::EE_SCREENS_MF_DO_CLOSE,
        S::Open => mf::EE_SCREENS_MF_DO_OPEN,
        S::CopyData => 0,
        // the form's destructor body (its actions, groups, poll and unit hack)
        S::Destroy => {
            crate::screens::hud_bodies_ffi::ee_screens_mfb_destroy(form as usize);
            return 0;
        }
    };
    let wide = || EeUWideStringObj { rec: ee_uwstring_new() };
    // SAFETY: an all-NULL objects record is the C++ constructor's (only mForm set)
    let mut objects: EeScreensFormCallObjects = unsafe { core::mem::zeroed() };
    objects.mForm = form;
    let mut call = FormCallHead { o: objects, text: wide() };
    let p = core::ptr::from_mut(&mut call).cast();
    let r =
        if slot == S::CopyData { ee_screens_main_form_copy_data(p) } else { ee_screens_main_form_member(p, which, 0) };
    // SAFETY: the temporary string belongs to this call.
    unsafe {
        call.text.free();
    }
    // (the members' results are `long`s)
    r as i32 as isize
}
