//! Geometry shared by the remaining toolkit controls.
//! A replay uses the supplied host operations instead of dereferencing its synthetic object handles.

use ee_render::ge::cppobj::plain;
use ee_render::ge::{bmpobj, prim};

use crate::direct;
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

/// `RhombusAssign` / `RhombusCopy`: `*target = *source`.
pub(crate) fn rhombus_assign(target: isize, source: isize, op: impl FnOnce() -> isize) {
    if live(target) && source != 0 {
        // SAFETY: two live GERhombus
        unsafe { prim::ee_ge_prim_assign(plain(target as usize), plain(source as usize)) }
    } else {
        op();
    }
}
