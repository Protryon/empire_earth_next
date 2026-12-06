//! Thin math FFI wrappers still called by a handful of `ee_game` / `ee_render` sites.
//! All other math callers use the safe Rust methods on `crate::math::types::*` and `crate::math::um::*` directly.

#![deny(unsafe_op_in_unsafe_fn)]

use crate::math::transform::RotationOrder;
use crate::math::types::{GeRectangle, GeTransformation, GeVector};
use crate::math::um;
use crate::math::vector::{build_quantized_table, quantized_index, QUANT_COUNT};

/// Writes `value` through `out` when there is one.
///
/// # Safety
/// `out` is null or valid for a write.
unsafe fn put<T>(out: *mut T, value: Option<T>) -> bool {
    match value {
        Some(v) => {
            // SAFETY: the caller's contract
            unsafe { *out = v };
            true
        }
        None => false,
    }
}

// ---- UMath ----

/// `UMCos`.
pub fn ee_ge_um_cos(angle: f32) -> f32 {
    um::um_cos(angle)
}

/// `UMArcCos`.
pub fn ee_ge_um_arccos(value: f32) -> f32 {
    um::um_arccos(value)
}

/// `UMArcTan2`.
pub fn ee_ge_um_arctan2(y: f32, x: f32) -> f32 {
    um::um_arctan2(y, x)
}

// ---- GEVector ----

/// `GEVector::Normalize` (a magnitude within 0.0001 of zero gives the zero vector).
///
/// # Safety
/// `v` is valid.
pub unsafe fn ee_ge_vector_normalize(v: *mut GeVector) {
    // SAFETY: the function's contract
    unsafe { (*v).normalize() }
}

/// The quantized direction table (`GEVector::sQuantizedVectorArray`, built on first use) and the shared zero vector.
static QUANT_TABLE: std::sync::OnceLock<Box<[GeVector]>> = std::sync::OnceLock::new();
static QUANT_ZERO_VECTOR: GeVector = GeVector { x: 0.0, y: 0.0, z: 0.0 };

/// `GEVector::GetQuantizedVersion`: the nearest entry of the quantized direction table (the cube face the vector's
/// ray hits, then the grid cell there), the shared zero vector for (0, 0, 0), NULL when no face is hit. The entries
/// live as long as the process (the C++ kept them in a static array).
///
/// # Safety
/// `v` is valid.
pub unsafe fn ee_ge_vector_quantized(v: *const GeVector) -> *const GeVector {
    // SAFETY: the function's contract
    let index = quantized_index(unsafe { *v });
    if index >= 0 {
        let table = QUANT_TABLE.get_or_init(|| {
            let mut table = vec![GeVector::default(); QUANT_COUNT].into_boxed_slice();
            build_quantized_table(&mut table);
            table
        });
        &table[index as usize]
    } else if index == crate::math::vector::QUANT_ZERO {
        &QUANT_ZERO_VECTOR
    } else {
        std::ptr::null()
    }
}

// ---- GETransformation ----

/// `GETransformation::SetOrientation{PRY,PYR,RPY,RYP,YPR,YRP}` (`order` 0..5 in that order).
///
/// # Safety
/// `t` is valid.
pub unsafe fn ee_ge_t_set_orientation(t: *mut GeTransformation, order: u32, yaw: f32, pitch: f32, roll: f32) {
    let order = match order {
        0 => RotationOrder::Pry,
        1 => RotationOrder::Pyr,
        2 => RotationOrder::Rpy,
        3 => RotationOrder::Ryp,
        4 => RotationOrder::Ypr,
        _ => RotationOrder::Yrp,
    };
    // SAFETY: the function's contract
    unsafe { (*t).set_orientation(order, yaw, pitch, roll) }
}

// ---- GERectangle ----

/// `GERectangle::And(rectangle, out)`: `out` written only when they overlap.
///
/// # Safety
/// The pointers are valid; `out` may equal either input.
pub unsafe fn ee_ge_rect_and(r: *const GeRectangle, other: *const GeRectangle, out: *mut GeRectangle) -> bool {
    // SAFETY: the function's contract (inputs copied before the store)
    unsafe { put(out, (*r).and(&*other)) }
}

#[cfg(test)]
mod quantized_tests {
    use super::*;

    #[test]
    fn the_quantized_vector_is_the_tables_entry() {
        let mut table = vec![GeVector::default(); QUANT_COUNT];
        build_quantized_table(&mut table);
        let v = GeVector::new(0.3, -0.7, 0.2);
        let index = quantized_index(v);
        assert!(index >= 0);
        // SAFETY: valid vectors
        unsafe {
            let p = ee_ge_vector_quantized(&v);
            assert_eq!(*p, table[index as usize]);
            assert_eq!(p, ee_ge_vector_quantized(&v), "one table for the process");
            let zero = GeVector::default();
            assert_eq!(*ee_ge_vector_quantized(&zero), zero);
            assert!(ee_ge_vector_quantized(&GeVector::new(f32::NAN, 1.0, 0.0)).is_null());
        }
    }
}
