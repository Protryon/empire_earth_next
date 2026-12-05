//! The C ABI of `GEViewport`'s math (`viewport.rs`).

use crate::geval::viewport::GeViewport;
use ee_base::math::types::{Ge3DPlane, GeRectangle, GeTransformation};

// ---- GEViewport ----

/// `GEViewport()`.
///
/// # Safety
/// `out` is valid for a write.
#[no_mangle]
pub unsafe extern "C" fn ee_ge_viewport_default(out: *mut GeViewport) {
    // SAFETY: the function's contract
    unsafe { *out = GeViewport::default() };
}

/// `GEViewport::GetFrustrumWorldPlanes(rectangle, planes, orthographic)`: the six planes into `out`.
///
/// # Safety
/// `v` and `rectangle` are valid; `out` holds six planes.
#[no_mangle]
pub unsafe extern "C" fn ee_ge_viewport_frustum_planes(
    v: *const GeViewport,
    rectangle: *const GeRectangle,
    orthographic: bool,
    out: *mut Ge3DPlane,
) {
    // SAFETY: the function's contract
    unsafe {
        let planes = (*v).frustum_world_planes(&*rectangle, orthographic);
        std::ptr::copy_nonoverlapping(planes.as_ptr(), out, 6);
    }
}

/// `GEViewport::SetFieldOfView`.
///
/// # Safety
/// `v` is a live viewport.
#[no_mangle]
pub unsafe extern "C" fn ee_ge_viewport_set_field_of_view(v: *mut GeViewport, field_of_view: f32) {
    // SAFETY: the function's contract
    unsafe { (*v).set_field_of_view(field_of_view) };
}

/// `GEViewport::SetFrontClippingDistance`.
///
/// # Safety
/// `v` is a live viewport.
#[no_mangle]
pub unsafe extern "C" fn ee_ge_viewport_set_front(v: *mut GeViewport, distance: f32) {
    // SAFETY: the function's contract
    unsafe { (*v).set_front_clipping_distance(distance) };
}

/// `GEViewport::SetRearClippingDistance`.
///
/// # Safety
/// `v` is a live viewport.
#[no_mangle]
pub unsafe extern "C" fn ee_ge_viewport_set_rear(v: *mut GeViewport, distance: f32) {
    // SAFETY: the function's contract
    unsafe { (*v).set_rear_clipping_distance(distance) };
}

/// `GEViewport::SetViewRectangle`.
///
/// # Safety
/// `v` is a live viewport; `rectangle` is valid.
#[no_mangle]
pub unsafe extern "C" fn ee_ge_viewport_set_view_rectangle(v: *mut GeViewport, rectangle: *const GeRectangle) {
    // SAFETY: the function's contract (the rectangle is copied first)
    unsafe {
        let r = *rectangle;
        (*v).set_view_rectangle(&r);
    }
}

/// `GEViewport::SetCamera`.
///
/// # Safety
/// `v` is a live viewport; `camera` is valid.
#[no_mangle]
pub unsafe extern "C" fn ee_ge_viewport_set_camera(v: *mut GeViewport, camera: *const GeTransformation) {
    // SAFETY: the function's contract (the camera is copied first)
    unsafe {
        let c = *camera;
        (*v).set_camera(&c);
    }
}

/// `GEViewport::SetOrthographicRectangle`.
///
/// # Safety
/// `v` is a live viewport; `rectangle` is valid.
#[no_mangle]
pub unsafe extern "C" fn ee_ge_viewport_set_orthographic_rectangle(v: *mut GeViewport, rectangle: *const GeRectangle) {
    // SAFETY: the function's contract (the rectangle is copied first)
    unsafe {
        let r = *rectangle;
        (*v).set_orthographic_rectangle(&r);
    }
}

/// `GEViewport::SetDepthRange`.
///
/// # Safety
/// `v` is a live viewport.
#[no_mangle]
pub unsafe extern "C" fn ee_ge_viewport_set_depth_range(v: *mut GeViewport, near: f32, far: f32) {
    // SAFETY: the function's contract
    unsafe {
        (*v).near_depth = near;
        (*v).far_depth = far;
    }
}
