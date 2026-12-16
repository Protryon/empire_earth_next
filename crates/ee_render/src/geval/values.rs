//! The value types' file codecs (`GETransformation`, `GE3DPoint`, `GEOrientation`, `GERectangle`, `GEColor`) and
//! `GEViewport` copy. The codecs live in `ee_data::value_codecs`; these wrappers forward to them.

#[cfg(test)]
use crate::geval::io::OK;
use crate::geval::viewport::GeViewport;
use ee_base::fs::FileIo;
#[cfg(test)]
use ee_base::math::types::GeTransformation;
use ee_base::math::types::{Ge3DPoint, GeRectangle};
#[cfg(test)]
pub(crate) use ee_data::value_codecs::{fields_io, transform_io as t_io};

/// `GE3DPoint::Load(F&)`: x, y, z; `kErrorNotOpen` when the file is not open.
pub fn ee_ge_3d_point_load(v: &mut Ge3DPoint, file: &mut (impl FileIo + ?Sized)) -> i32 {
    ee_data::value_codecs::point_3d_load(v, file)
}

/// `GE3DPoint::Save(F&)`: as the load.
pub fn ee_ge_3d_point_save(value: &Ge3DPoint, file: &mut (impl FileIo + ?Sized)) -> i32 {
    ee_data::value_codecs::point_3d_save(value, file)
}

/// `GERectangle::Load(F&)`: left, top, right, bottom; `kErrorNotOpen` when the file is not open.
pub fn ee_ge_rect_load(v: &mut GeRectangle, file: &mut (impl FileIo + ?Sized)) -> i32 {
    ee_data::value_codecs::rect_load(v, file)
}

/// `GERectangle::Save(F&)`: as the load.
pub fn ee_ge_rect_save(value: &GeRectangle, file: &mut (impl FileIo + ?Sized)) -> i32 {
    ee_data::value_codecs::rect_save(value, file)
}

/// `GEColor::Load(F&)`: red, green, blue (it does not ask whether the file is open).
pub fn ee_ge_color_load(value: &mut [f32; 3], file: &mut (impl FileIo + ?Sized)) -> i32 {
    ee_data::value_codecs::color_load(value, file)
}

/// `GEColor::Save(F&)`: as the load.
pub fn ee_ge_color_save(value: &[f32; 3], file: &mut (impl FileIo + ?Sized)) -> i32 {
    ee_data::value_codecs::color_save(value, file)
}

/// `GEViewport::operator=`: every field.
pub fn ee_ge_viewport_copy(out: &mut GeViewport, v: &GeViewport) {
    *out = *v;
}

#[cfg(test)]
#[path = "values_tests.rs"]
mod tests;
