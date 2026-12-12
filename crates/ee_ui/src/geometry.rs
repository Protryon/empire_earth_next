//! Geometry and bitmap state shared by the remaining toolkit controls.
//! A replay uses the supplied host operations instead of dereferencing its synthetic object handles.

use ee_base::math::types::Ge2DPoint;
use ee_render::ge::cppobj::{counted, plain};
use ee_render::ge::{bmpobj, prim};

use crate::direct;
use crate::managerobj::EeUiManagerCall;
use crate::rect::UiRect;

/// Game controls use the registered manager's GE objects. Replay hosts use synthetic handles.
fn live(handle: isize) -> bool {
    handle != 0 && !cfg!(test) && !direct::manager_of(core::ptr::null_mut()).is_null()
}

/// `RhombusSetRect`: `SetRectangle(r)`.
pub(crate) fn rhombus_set_rect(rhombus: isize, r: UiRect, op: impl FnOnce() -> isize) {
    if live(rhombus) {
        // SAFETY: a live GERhombus (the caller's object)
        unsafe { prim::ee_ge_prim_place(plain(rhombus as usize), &r, 0.0) }
    } else {
        op();
    }
}

/// `RhombusSetColor`: `SetColor(GEColor(c))`.
pub(crate) fn rhombus_set_color(rhombus: isize, c: [f32; 3], op: impl FnOnce() -> isize) {
    set_color(rhombus, 4, c, op);
}

fn set_color(handle: isize, vertices: u32, c: [f32; 3], op: impl FnOnce() -> isize) {
    if live(handle) {
        // SAFETY: callers supply the vertex count of a live line or rhombus. The color lives through each call.
        unsafe {
            let p = plain(handle as usize);
            for i in 0..vertices {
                prim::ee_ge_prim_vertex(p, bmpobj::EeGeBmpOp::VertexSetColor, i, c.as_ptr().cast_mut().cast());
            }
        }
    } else {
        op();
    }
}

/// `RhombusSetOpacity`: `SetOpacity(o)`.
pub(crate) fn rhombus_set_opacity(rhombus: isize, o: f32, op: impl FnOnce() -> isize) {
    if live(rhombus) {
        // SAFETY: as rhombus_set_rect
        unsafe {
            for i in 0..4 {
                prim::ee_ge_prim_set_opacity(plain(rhombus as usize), i, o);
            }
        }
    } else {
        op();
    }
}

/// `RhombusRect`: `GetRectangle()`.
pub(crate) fn rhombus_rect(rhombus: isize, op: impl FnOnce() -> UiRect) -> UiRect {
    if live(rhombus) {
        // SAFETY: as rhombus_set_rect
        unsafe { *prim::ee_ge_prim_rectangle(plain(rhombus as usize)) }
    } else {
        op()
    }
}

/// `RhombusAssign` / `RhombusCopy`: `*target = *source`.
pub(crate) fn rhombus_assign(target: isize, source: isize, op: impl FnOnce() -> isize) {
    if live(target) && source != 0 {
        // SAFETY: two live GERhombus
        unsafe { prim::ee_ge_prim_assign(plain(target as usize), plain(source as usize)) }
    } else {
        op();
    }
}

/// `LineSetPoints`: `SetStartPoint(p[0], p[1])`, `SetEndPoint(p[2], p[3])`.
pub(crate) fn line_set_points(line: isize, p: [f32; 4], op: impl FnOnce() -> isize) {
    if live(line) {
        // SAFETY: a live GELine
        unsafe {
            prim::ee_ge_prim_set_xy(plain(line as usize), 0, &Ge2DPoint { x: p[0], y: p[1] });
            prim::ee_ge_prim_set_xy(plain(line as usize), 1, &Ge2DPoint { x: p[2], y: p[3] });
        }
    } else {
        op();
    }
}

/// `LineSetColor`: `SetColor(GEColor(c))`.
pub(crate) fn line_set_color(line: isize, c: [f32; 3], op: impl FnOnce() -> isize) {
    set_color(line, 2, c, op);
}

/// `BitmapSetLocation`: `SetLocation(GE2DPoint(x, y))`.
pub(crate) fn bitmap_set_location(bitmap: isize, x: f32, y: f32, op: impl FnOnce() -> isize) {
    if live(bitmap) {
        // SAFETY: a live GEBitmap
        unsafe { bmpobj::ee_ge_bmp_set_location(counted(bitmap as usize), &Ge2DPoint { x, y }) }
    } else {
        op();
    }
}

/// `BitmapSetScale`: `SetXYScale(x, y)`.
pub(crate) fn bitmap_set_scale(bitmap: isize, x: f32, y: f32, op: impl FnOnce() -> isize) {
    if live(bitmap) {
        // SAFETY: a live GEBitmap
        unsafe { bmpobj::ee_ge_bmp_set_xy_scale(counted(bitmap as usize), x, y) }
    } else {
        op();
    }
}

/// `BitmapScale`: `GetXScale()`, `GetYScale()`.
pub(crate) fn bitmap_scale(bitmap: isize, op: impl FnOnce() -> crate::rect::UiPoint) -> crate::rect::UiPoint {
    if live(bitmap) {
        // SAFETY: a live GEBitmap
        let (x, y) = unsafe {
            let b = counted::<bmpobj::EeGeBitmap>(bitmap as usize);
            (
                bmpobj::ee_ge_bmp_getf(b, bmpobj::EeGeBmpFloat::XScale),
                bmpobj::ee_ge_bmp_getf(b, bmpobj::EeGeBmpFloat::YScale),
            )
        };
        crate::rect::UiPoint { x, y }
    } else {
        op()
    }
}

/// `BgBitmapStretch`: `ComputeStretchedCoordsAndScale(a, b, c, screen)` on the manager's screen.
pub(crate) fn bitmap_stretch(bitmap: isize, a: UiRect, b: UiRect, c: UiRect, op: impl FnOnce() -> isize) {
    let manager = direct::manager_of(core::ptr::null_mut());
    if cfg!(test)
        || bitmap == 0
        || manager.is_null()
        || direct::manager_call(manager, EeUiManagerCall::Rasterizer, 0, 0, 0) == 0
    {
        op();
        return;
    }
    let screen = direct::manager_call(manager, EeUiManagerCall::Screen, 0, 0, 0) as u32;
    // SAFETY: the manager owns the bitmap and all rectangles are valid for this call.
    unsafe { bmpobj::ee_ge_bmp_stretch(counted(bitmap as usize), &a, &b, &c, screen) };
}

/// `BitmapSetOpacity`: `SetOpacity(o)`.
pub(crate) fn bitmap_set_opacity(bitmap: isize, o: f32, op: impl FnOnce() -> isize) {
    if live(bitmap) {
        // SAFETY: a live GEBitmap
        unsafe { bmpobj::ee_ge_bmp_set_opacities(counted(bitmap as usize), &[o; 4]) }
    } else {
        op();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_geometry_uses_host_values_for_synthetic_handles() {
        let r = UiRect { left: 2.0, top: 4.0, right: 9.0, bottom: 13.0 };
        assert_eq!(rhombus_rect(5, || r), r);
        let mut updates = 0;
        let mut record = || {
            updates += 1;
            0
        };
        bitmap_stretch(5, r, r, r, &mut record);
        rhombus_set_rect(6, r, &mut record);
        line_set_points(7, [1.0, 2.0, 3.0, 4.0], &mut record);
        assert_eq!(updates, 3);
    }
}
