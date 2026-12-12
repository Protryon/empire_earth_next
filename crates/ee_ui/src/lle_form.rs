//! Form host operations, the retail HUD record, and keyboard and IME input for
//! the focused control. Form state lives in `formobj.rs`.

// the logic is the game's hosts (absent from the crate's own tests)
#![cfg_attr(test, allow(dead_code))]

use crate::formobj::DbForm;
use crate::lle_cpp::{Cpp, EeUiShimU8Out as U8Out, EeUiShimULongOut as ULongOut, HostArgs};
use crate::lle_manager::new_lock;
use crate::obj::EeUiOp as Op;

/// `kErrorOK`.
const ERROR_OK: i32 = 0;
/// `kErrorFailed`.
const ERROR_FAILED: i32 = 9;
/// `sizeof(UIDbDataForms)`: the forms file's record.
const RECORD_SIZE: usize = core::mem::size_of::<DbForm>();

/// The form's host's moved cases (`UIForm::HostOp`); `None` for the C++ host's.
pub(crate) fn form_call<C: Cpp + ?Sized>(c: &mut C, h: &HostArgs) -> Option<isize> {
    let form = h.obj;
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
        Op::FormLockNew => new_lock(c, 1743) as isize,
        Op::FormBitmapTexSize => {
            let screen = c.form_screen(form);
            let texture = c.bitmap_texture(h.pa(), screen);
            h.set_f(0, c.texture_width(texture) as f32);
            let screen = c.form_screen(form);
            let texture = c.bitmap_texture(h.pa(), screen);
            h.set_f(1, c.texture_height(texture) as f32);
            0
        }
        Op::FormBitmapSetTexCoords => {
            let [u0, v0, u1, v1] = h.f4();
            c.bitmap_set_uvs(h.pa(), u0, v0, u1, v0, u0, v1, u1, v1);
            0
        }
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

/// Decode only the gameplay form. Its music, geometry, control count and help flags
/// come from the installed game. Other database forms are owned by iced.
fn read_hud(
    count: u32,
    hud_id: u32,
    mut read: impl FnMut(&mut [u8; RECORD_SIZE]) -> i32,
) -> Result<Option<DbForm>, i32> {
    let mut record = [0; RECORD_SIZE];
    for _ in 0..count {
        let status = read(&mut record);
        if status != ERROR_OK {
            return Err(status);
        }
        let word = |at: usize| u32::from_le_bytes(record[at..at + 4].try_into().unwrap());
        let form_id = word(0xcc) as i32;
        if form_id <= 0 || form_id as u32 != hud_id {
            continue;
        }
        return Ok(Some(DbForm {
            label: record[..0x64].try_into().unwrap(),
            music_file: record[0x64..0xc8].try_into().unwrap(),
            unused_id: word(0xc8) as i32,
            form_id,
            control_count: word(0xd0),
            control_group_count: word(0xd4),
            left_offset: f32::from_bits(word(0xd8)),
            right_offset: f32::from_bits(word(0xdc)),
            bottom_offset: f32::from_bits(word(0xe0)),
            top_offset: f32::from_bits(word(0xe4)),
            designed_width: word(0xe8),
            designed_height: word(0xec),
            help_text_time_delay: word(0xf0),
            unused: word(0xf4),
            left_offset_type: word(0xf8),
            right_offset_type: word(0xfc),
            top_offset_type: word(0x100),
            bottom_offset_type: word(0x104),
            tabbing_on: record[0x108] != 0,
            use_tool_tips: record[0x109] != 0,
            use_exclusive_coords: record[0x10a] != 0,
        }));
    }
    Ok(None)
}

/// The HUD must be in the manager before loading the controls and hotkeys.
pub(crate) fn load_hud(
    c: &mut impl Cpp,
    file: usize,
    manager: usize,
    hud_id: u32,
    make: fn(usize, &DbForm) -> usize,
) -> i32 {
    let mut count = 0;
    c.file_open(file);
    let result = c.file_read_count(file, ULongOut::of(&mut count));
    let record = if result == ERROR_OK {
        read_hud(count, hud_id, |out| c.file_read(file, U8Out(out.as_mut_ptr()), RECORD_SIZE as u32))
    } else {
        Err(result)
    };
    c.file_close(file);
    match record {
        Ok(Some(data)) => {
            let form = make(manager, &data);
            c.mgr_add_form(manager, form);
            c.form_enable_group0(form);
            ERROR_OK
        }
        Ok(None) => ERROR_OK,
        Err(error) => error,
    }
}

/// The IME and typed-key passes to the control holding the keyboard (`UIForm::AddIMEResultString`,
/// `ChangeIMECompositionString`, `CloseIMECompositionString`, `OpenIMECompositionString`, `UpdateTranslatedKey`):
/// `which` 0 the result string `a`, 1 the composition (`a` the string, `b` the attributes, `cursor`), 2 the close,
/// 3 the open, 4 the key `a` repeated `cursor` times. With no control: OK, but the open's failure.
pub(crate) fn pass_to_keyboard<C: Cpp + ?Sized>(
    c: &mut C,
    form: usize,
    which: u32,
    a: usize,
    b: usize,
    cursor: u32,
) -> i32 {
    let control = c.form_keyboard_captured(form);
    if control == 0 {
        return if which == 3 { ERROR_FAILED } else { ERROR_OK };
    }
    match which {
        0 => {
            c.control_ime_result(control, a);
            ERROR_OK
        }
        1 => c.control_ime_change(control, a, b, cursor),
        2 => c.control_ime_close(control),
        3 => c.control_ime_open(control),
        _ => c.control_translated_key(control, a, cursor as i32),
    }
}

/// The form's IME and typed-key members' bodies ([`pass_to_keyboard`]).
///
/// # Safety
/// `form` is a live `UIForm*`, `a` and `b` the live strings (or the key's characters) the call names.
#[cfg(not(test))]
pub(crate) unsafe fn ee_ui_form_pass_to_keyboard(
    form: *mut core::ffi::c_void,
    which: u32,
    a: *const core::ffi::c_void,
    b: *const core::ffi::c_void,
    cursor: u32,
) -> i32 {
    pass_to_keyboard(&mut crate::lle_cpp::Ffi, form as usize, which, a as usize, b as usize, cursor)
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
