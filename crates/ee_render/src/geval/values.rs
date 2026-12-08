//! The value types' file codecs (`GETransformation`, `GE3DPoint`, `GEOrientation`, `GERectangle`, `GEColor`) and
//! `GEViewport` copy. The codecs live in `ee_data::value_codecs`; these wrappers forward C++ `FSFile*` callers.

use std::ffi::c_void;

#[cfg(test)]
use crate::geval::io::OK;
use crate::geval::viewport::GeViewport;
use ee_base::fs::CppFile;
use ee_base::math::types::{Ge3DPoint, GeOrientation, GeRectangle, GeTransformation};
#[cfg(test)]
pub(crate) use ee_data::value_codecs::{fields_io, transform_io as t_io};

/// `GETransformation::Load(FSFile&)` over a C++ file.
pub fn ee_ge_t_load(t: &mut GeTransformation, file: *mut c_void) -> i32 {
    ee_data::value_codecs::transform_load(t, CppFile(file))
}

/// `GETransformation::Save(FSFile&)` over a C++ file.
pub fn ee_ge_t_save(t: &GeTransformation, file: *mut c_void) -> i32 {
    ee_data::value_codecs::transform_save(t, CppFile(file))
}

/// `GE3DPoint::Load(F&)`: x, y, z; `kErrorNotOpen` when the file is not open.
pub fn ee_ge_3d_point_load(v: &mut Ge3DPoint, file: *mut c_void) -> i32 {
    ee_data::value_codecs::point_3d_load(v, CppFile(file))
}

/// `GE3DPoint::Save(F&)`: as the load.
pub fn ee_ge_3d_point_save(value: &Ge3DPoint, file: *mut c_void) -> i32 {
    ee_data::value_codecs::point_3d_save(value, CppFile(file))
}

/// `GEOrientation::Load(F&)`: yaw, pitch, roll; `kErrorNotOpen` when the file is not open.
pub fn ee_ge_orientation_load(v: &mut GeOrientation, file: *mut c_void) -> i32 {
    ee_data::value_codecs::orientation_load(v, CppFile(file))
}

/// `GEOrientation::Save(F&)`: as the load.
pub fn ee_ge_orientation_save(value: &GeOrientation, file: *mut c_void) -> i32 {
    ee_data::value_codecs::orientation_save(value, CppFile(file))
}

/// `GERectangle::Load(F&)`: left, top, right, bottom; `kErrorNotOpen` when the file is not open.
pub fn ee_ge_rect_load(v: &mut GeRectangle, file: *mut c_void) -> i32 {
    ee_data::value_codecs::rect_load(v, CppFile(file))
}

/// `GERectangle::Save(F&)`: as the load.
pub fn ee_ge_rect_save(value: &GeRectangle, file: *mut c_void) -> i32 {
    ee_data::value_codecs::rect_save(value, CppFile(file))
}

/// `GEColor::Load(F&)`: red, green, blue (it does not ask whether the file is open).
pub fn ee_ge_color_load(value: &mut [f32; 3], file: *mut c_void) -> i32 {
    ee_data::value_codecs::color_load(value, CppFile(file))
}

/// `GEColor::Save(F&)`: as the load.
pub fn ee_ge_color_save(value: &[f32; 3], file: *mut c_void) -> i32 {
    ee_data::value_codecs::color_save(value, CppFile(file))
}

/// `GEViewport::operator=`: every field.
pub fn ee_ge_viewport_copy(out: &mut GeViewport, v: &GeViewport) {
    *out = *v;
}

#[cfg(test)]
#[path = "values_tests.rs"]
mod tests;
