use core::ffi::c_void;

/// Dispatch the two world forms. Unhandled members use the toolkit base implementation.
pub(crate) fn form_virt(
    kind: ee_ui::formobj::EeUiFormKind,
    form: *mut c_void,
    slot: ee_ui::formobj::EeUiFormSlot,
    _a: isize,
    _b: isize,
    f: *mut f32,
) -> Option<isize> {
    use ee_ui::formobj::EeUiFormKind as K;
    match kind {
        K::MainGame => main_game_slot(form, slot),
        K::ScenarioEditor => crate::screens::editor_form_ffi::editor_slot(form, slot, f),

        K::Plain => None,
    }
}

/// Dispatch activation changes to the current form using its own overrides.
pub(crate) fn form_member(form: *mut c_void, slot: ee_ui::formobj::EeUiFormSlot) {
    // SAFETY: the live form; activation and deactivation have no arguments.
    unsafe { ee_ui::formobj::ee_ui_form_virtual(form, slot, 0, 0, core::ptr::null_mut()) };
}

/// Run an override if the control kind handles this slot.
#[cfg(not(test))]
pub(crate) fn control_virt(
    kind: ee_ui::controlobj::EeUiControlKind,
    control: *mut c_void,
    slot: ee_ui::controlobj::EeUiControlSlot,
    a: isize,
) -> bool {
    use ee_ui::controlobj::EeUiControlKind as K;
    use ee_ui::controlobj::EeUiControlSlot as S;
    if slot == S::SetDirty && kind.is_a(K::Upgrade) {
        crate::screens::hud_bodies_ffi::ee_screens_upb_set_dirty(control as usize, a != 0);
        return true;
    }
    false
}

/// The main game form's (`EEUIFMainGame`) members by slot, on a fresh call record (`EEUIFMGFormCall(this)`: the form,
/// the other objects NULL, three empty strings); `None` for the slots it does not override (UIForm's run).
#[cfg(not(test))]
fn main_game_slot(form: *mut c_void, slot: ee_ui::formobj::EeUiFormSlot) -> Option<isize> {
    use crate::screens::hud_direct::{EeScreensFormCallObjects, FormCallHead};
    use crate::screens::main_form as mf;
    use crate::screens::main_form_ffi::{ee_screens_main_form_copy_data, ee_screens_main_form_member};
    use ee_base::ustring::{ee_uwstring_new, EeUWideStringObj};
    use ee_ui::formobj::EeUiFormSlot as S;
    let which = match slot {
        S::Activate => mf::EE_SCREENS_MF_DO_ACTIVATE,
        S::Deactivate => mf::EE_SCREENS_MF_DO_DEACTIVATE,
        S::UpdateKeyboard => mf::EE_SCREENS_MF_DO_KEYBOARD,
        S::UpdateMouse => mf::EE_SCREENS_MF_DO_MOUSE,
        S::Close => mf::EE_SCREENS_MF_DO_CLOSE,
        S::Open => mf::EE_SCREENS_MF_DO_OPEN,
        S::CopyData => 0,
        // the form's destructor body (its actions, groups, poll and unit hack)
        S::Destroy => {
            crate::screens::hud_bodies_ffi::ee_screens_mfb_destroy(form as usize);
            return Some(0);
        }
        // (an empty `ret` in the original)
        S::SetHelpTextPopupLocation => return Some(0),
        _ => return None,
    };
    // the keyboard mode of the form's interface state (`mKeyboardModes[mUIState]`)
    let a = if slot == S::UpdateKeyboard {
        // SAFETY: the live main form's record
        crate::screens::main_form_fields::record(form)
            .map_or(0, |r| unsafe { (*r).mKeyboardModes.get((*r).mUIState as usize).copied().unwrap_or(0) as i64 })
    } else {
        0
    };
    let wide = || EeUWideStringObj { rec: ee_uwstring_new() };
    // SAFETY: an all-NULL objects record is the C++ constructor's (only mForm set)
    let mut objects: EeScreensFormCallObjects = unsafe { core::mem::zeroed() };
    objects.mForm = form;
    let mut call = FormCallHead { o: objects, text: wide() };
    let p = core::ptr::from_mut(&mut call).cast();
    let r =
        if slot == S::CopyData { ee_screens_main_form_copy_data(p) } else { ee_screens_main_form_member(p, which, a) };
    // SAFETY: the three strings were made here and nothing holds them
    unsafe {
        call.text.free();
    }
    // (the members' results are `long`s)
    Some(r as i32 as isize)
}
