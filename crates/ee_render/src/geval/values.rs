//! The value types' file codecs (`GETransformation`, `GE3DPoint`, `GEOrientation`, `GERectangle`, `GEColor`) and
//! `GEViewport` copy.

use std::ffi::{c_long, c_void};

use crate::geval::io::{CppFileIo, FieldIo, OK};
use crate::geval::viewport::GeViewport;
use ee_base::fs::CppFile;
use ee_base::math::types::{Ge3DPoint, GeOrientation, GeRectangle, GeTransformation};

/// `Load(FSFile&)` (`write` false) or `Save(FSFile&)`: the sixteen elements row by row through the file's own
/// float reads or writes, stopping at the first error (a load leaves the elements read so far).
pub(crate) fn t_io(t: &mut GeTransformation, io: &mut impl FieldIo, write: bool) -> c_long {
    let mut result = OK;
    'rows: for row in t.m.iter_mut() {
        for element in row.iter_mut() {
            result = if write { io.write_f32(*element) } else { io.read_f32(element) };
            if result != OK {
                break 'rows;
            }
        }
    }
    result
}

/// `GETransformation::Load(FSFile&)` over a C++ file ([`t_io`]).
///
/// # Safety
/// `t` is valid; `file` is a live C++ `FSFile*`.
#[no_mangle]
pub unsafe extern "C" fn ee_ge_t_load(t: *mut GeTransformation, file: *mut c_void) -> c_long {
    // SAFETY: the function's contract
    t_io(unsafe { &mut *t }, &mut CppFileIo::from_raw(file), false)
}

/// `GETransformation::Save(FSFile&)` over a C++ file ([`t_io`]).
///
/// # Safety
/// As [`ee_ge_t_load`].
#[no_mangle]
pub unsafe extern "C" fn ee_ge_t_save(t: *const GeTransformation, file: *mut c_void) -> c_long {
    // SAFETY: the function's contract (a save only reads the elements)
    let mut copy = unsafe { *t };
    t_io(&mut copy, &mut CppFileIo::from_raw(file), true)
}

/// `kErrorNotOpen`.
const NOT_OPEN: c_long = 4;

/// The value types' file codecs (`GE3DPoint`, `GEOrientation`, `GERectangle`, `GEColor` `Load`/`Save`): the fields in
/// the order given through the file's own float reads or writes, stopping at the first error. `open` is the file's
/// `GetIsOpen()` (false: `kErrorNotOpen` with no access), or -1 for the codecs that do not ask (`GEColor`). `restore`:
/// the position is read first (its error returned as is) and set back after a failed field.
pub(crate) fn fields_io(
    fields: &mut [&mut f32],
    io: &mut impl FieldIo,
    open: i32,
    write: bool,
    restore: bool,
) -> c_long {
    if open == 0 {
        return NOT_OPEN;
    }
    let mut position: c_long = 0;
    if restore {
        let result = io.get_position(&mut position);
        if result != OK {
            return result;
        }
    }
    let mut result = OK;
    for field in fields.iter_mut() {
        result = if write { io.write_f32(**field) } else { io.read_f32(field) };
        if result != OK {
            break;
        }
    }
    if restore && result != OK {
        io.set_position(position);
    }
    result
}

/// [`fields_io`] over an `FSFile*`, asking `GetIsOpen()` first when `ask_open`, with no position to restore.
fn file_fields_io(fields: &mut [&mut f32], file: *mut c_void, ask_open: bool, write: bool) -> c_long {
    let open = if ask_open { i32::from(CppFile(file).is_open()) } else { -1 };
    fields_io(fields, &mut CppFileIo::from_raw(file), open, write, false)
}

/// `GE3DPoint::Load(F&)`: x, y, z; `kErrorNotOpen` when the file is not open ([`fields_io`]).
///
/// # Safety
/// `value` is valid; `file` is a live C++ `FSFile*`.
#[no_mangle]
pub unsafe extern "C" fn ee_ge_3d_point_load(value: *mut Ge3DPoint, file: *mut c_void) -> c_long {
    // SAFETY: the function's contract
    let v = unsafe { &mut *value };
    file_fields_io(&mut [&mut v.x, &mut v.y, &mut v.z], file, true, false)
}

/// `GE3DPoint::Save(F&)`: as the load.
///
/// # Safety
/// As [`ee_ge_3d_point_load`].
#[no_mangle]
pub unsafe extern "C" fn ee_ge_3d_point_save(value: *const Ge3DPoint, file: *mut c_void) -> c_long {
    // SAFETY: the function's contract
    let mut v = unsafe { *value };
    file_fields_io(&mut [&mut v.x, &mut v.y, &mut v.z], file, true, true)
}

/// `GEOrientation::Load(F&)`: yaw, pitch, roll; `kErrorNotOpen` when the file is not open ([`fields_io`]).
///
/// # Safety
/// `value` is valid; `file` is a live C++ `FSFile*`.
#[no_mangle]
pub unsafe extern "C" fn ee_ge_orientation_load(value: *mut GeOrientation, file: *mut c_void) -> c_long {
    // SAFETY: the function's contract
    let v = unsafe { &mut *value };
    file_fields_io(&mut [&mut v.yaw, &mut v.pitch, &mut v.roll], file, true, false)
}

/// `GEOrientation::Save(F&)`: as the load.
///
/// # Safety
/// As [`ee_ge_orientation_load`].
#[no_mangle]
pub unsafe extern "C" fn ee_ge_orientation_save(value: *const GeOrientation, file: *mut c_void) -> c_long {
    // SAFETY: the function's contract
    let mut v = unsafe { *value };
    file_fields_io(&mut [&mut v.yaw, &mut v.pitch, &mut v.roll], file, true, true)
}

/// `GERectangle::Load(F&)`: left, top, right, bottom; `kErrorNotOpen` when the file is not open ([`fields_io`]).
///
/// # Safety
/// `value` is valid; `file` is a live C++ `FSFile*`.
#[no_mangle]
pub unsafe extern "C" fn ee_ge_rect_load(value: *mut GeRectangle, file: *mut c_void) -> c_long {
    // SAFETY: the function's contract
    let v = unsafe { &mut *value };
    file_fields_io(&mut [&mut v.left, &mut v.top, &mut v.right, &mut v.bottom], file, true, false)
}

/// `GERectangle::Save(F&)`: as the load.
///
/// # Safety
/// As [`ee_ge_rect_load`].
#[no_mangle]
pub unsafe extern "C" fn ee_ge_rect_save(value: *const GeRectangle, file: *mut c_void) -> c_long {
    // SAFETY: the function's contract
    let mut v = unsafe { *value };
    file_fields_io(&mut [&mut v.left, &mut v.top, &mut v.right, &mut v.bottom], file, true, true)
}

/// `GEColor::Load(F&)`: red, green, blue (it does not ask whether the file is open) ([`fields_io`]).
///
/// # Safety
/// `value` is valid; `file` is a live C++ `FSFile*`.
#[no_mangle]
pub unsafe extern "C" fn ee_ge_color_load(value: *mut [f32; 3], file: *mut c_void) -> c_long {
    // SAFETY: the function's contract
    let [r, g, b] = unsafe { &mut *value };
    file_fields_io(&mut [r, g, b], file, false, false)
}

/// `GEColor::Save(F&)`: as the load.
///
/// # Safety
/// As [`ee_ge_color_load`].
#[no_mangle]
pub unsafe extern "C" fn ee_ge_color_save(value: *const [f32; 3], file: *mut c_void) -> c_long {
    // SAFETY: the function's contract
    let [mut r, mut g, mut b] = unsafe { *value };
    file_fields_io(&mut [&mut r, &mut g, &mut b], file, false, true)
}

/// `GEViewport::operator=`: every field.
///
/// # Safety
/// `out` and `v` are valid (they may be the same viewport).
#[no_mangle]
pub unsafe extern "C" fn ee_ge_viewport_copy(out: *mut GeViewport, v: *const GeViewport) {
    // SAFETY: the function's contract (the source is read whole before the store)
    unsafe {
        let source = *v;
        *out = source;
    }
}

#[cfg(test)]
#[path = "values_tests.rs"]
mod tests;
