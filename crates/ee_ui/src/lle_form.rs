//! Form host operations, keyboard input for
//! the focused control. Form state lives in `formobj.rs`.

// the logic is the game's hosts (absent from the crate's own tests)
#![cfg_attr(test, allow(dead_code))]

use crate::lle_cpp::{Cpp, HostArgs};
#[cfg(test)]
use crate::lle_manager::new_lock;
use crate::obj::EeUiOp as Op;

/// `kErrorOK`.
const ERROR_OK: i32 = 0;

/// The form's host's moved cases (`UIForm::HostOp`); `None` for the C++ host's.
pub(crate) fn form_call<C: Cpp + ?Sized>(c: &mut C, h: &HostArgs) -> Option<isize> {
    Some(match h.op {
        Op::FormHelpGet => {
            c.form_help_clear();
            c.control_help_string(h.pa()) as isize
        }
        Op::FormHotKeySetEvent => {
            let (key, event) = (h.pa(), h.c as usize);
            match h.b {
                0 => c.hot_key_set_just_pressed(key, event),
                1 => c.hot_key_set_pressed(key, event),
                2 => c.hot_key_set_just_unpressed(key, event),
                _ => c.hot_key_set_double_pressed(key, event),
            }
            0
        }
        Op::FormKeysFetch => {
            c.form_fetch_tab_key();
            c.form_fetch_shift_key();
            0
        }
        Op::FormEventCall => {
            match h.b {
                0 => c.event_uninitialize(h.pa()),
                1 => c.event_dereference(h.pa()),
                2 => c.event_reference(h.pa()),
                _ => c.event_initialize(h.pa()),
            }
            0
        }
        Op::FormMouseAsk => {
            let entity = h.pa();
            (match h.b {
                0 => c.entity_value(entity) != 0,
                1 => c.entity_just_pressed(entity),
                2 => c.entity_just_unpressed(entity),
                _ => c.entity_just_double_pressed(entity),
            }) as isize
        }
        #[cfg(test)]
        Op::FormLockNew => new_lock(c, 1743) as isize,
        _ => return None,
    })
}

/// The form's host: [`form_call`], then `UIForm::HostOp`.
///
/// # Safety
/// The C++ class's host contract: `obj` its live object, `f` the live floats its op reads and writes.
#[cfg(not(test))]
pub unsafe fn ee_ui_form_host(
    obj: *mut core::ffi::c_void,
    op: crate::obj::EeUiOp,
    a: isize,
    b: isize,
    c: isize,
    d: isize,
    f: *mut f32,
) -> isize {
    // SAFETY: the host contract, the arguments as given
    unsafe { crate::lle_cpp::host(form_call, &[crate::lle_hosts::form], obj, op, a, b, c, d, f) }
}

/// Make the gameplay form available for hotkey binding.
#[cfg(not(test))]
pub fn attach_hud(manager: usize, form: usize) {
    crate::lle_hosts::chains::mgr_add_form(manager, form);
    crate::lle_hosts::chains::form_enable_group0(form);
}

/// Register the retail keyboard bindings against the active form.
#[cfg(not(test))]
pub fn load_hotkeys(file: &mut ee_base::fs::CppFile) {
    crate::hotkeyobj::create_all(file, &crate::lle_hosts::FormEvents);
}

/// Pass a translated key to the focused control when there is one.
pub(crate) fn pass_to_keyboard<C: Cpp + ?Sized>(c: &mut C, form: usize, key: usize, repeat: i32) -> i32 {
    let control = c.form_keyboard_captured(form);
    if control == 0 {
        return ERROR_OK;
    }
    c.control_translated_key(control, key, repeat)
}

/// The forms' packs (`UIForm::AddHotKey`, `RemoveHotKey`): a key and three modifiers, 16 bits each from the low
/// end (a code past 0xffff is no key, as `kKeyNone` 0x7fff is).
pub fn ee_ui_form_pack_keys(key: u32, modifier1: u32, modifier2: u32, modifier3: u32) -> isize {
    [key, modifier1, modifier2, modifier3]
        .iter()
        .enumerate()
        .fold(0u64, |p, (i, &k)| p | ((k as u64).min(0xffff)) << (16 * i)) as isize
}

/// `UIForm::SetLayout`'s pack: the four offset types' low 16 bits each (left, right, top, bottom).
pub fn ee_ui_form_pack_types(left: u32, right: u32, top: u32, bottom: u32) -> isize {
    [left, right, top, bottom].iter().enumerate().fold(0u64, |p, (i, &t)| p | ((t as u64) & 0xffff) << (16 * i))
        as isize
}

/// Two floats' bits in one number (`x` low, `y` high: `UIForm::DrawBackground`'s location).
#[cfg(test)]
pub(crate) fn ee_ui_float_pair_bits(x: f32, y: f32) -> isize {
    (x.to_bits() as u64 | (y.to_bits() as u64) << 32) as isize
}

#[cfg(test)]
#[path = "lle_form_tests.rs"]
mod tests;
