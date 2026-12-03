//! The mini map control's host calls answered in Rust (LLE/UI round 12): `EEUserInterface.cpp`'s one-statement shims
//! over a rectangle, the control's record (`EeScreensMiniMapFields`: the outline's lines and their drawn flags) and
//! the three bitmaps the control keeps in scratch slots (the map, the world, the flare: their Rust bitmaps). The
//! logic over [`Cpp`](crate::screens::game_cpp::Cpp) is unchanged.

use core::ffi::{c_ulong, c_void};

use ee_base::math::types::{Ge2DPoint, GeRectangle};
use ee_render::ge::bmpobj::{
    ee_ge_bmp_getf, ee_ge_bmp_location, ee_ge_bmp_set_location, ee_ge_bmp_set_texture, ee_ge_bmp_set_xy_scale,
    ee_ge_bmp_texture, EeGeBitmap, EeGeBmpFloat,
};
use ee_render::ge::cppobj;

use crate::screens::hud_fields::EeScreensMiniMapFields as MmF;
use crate::screens::scratch::{ee_screens_scratch, EeScreensScratch as S};
use crate::screens::uit_direct::with_rec;

/// The bitmap slots by the shims' number: the map's, the world's, the flare's (`GEBitmap*`, NULL until made).
const BITMAPS: [S; 3] = [S::kScratchMapBitmap, S::kScratchWorldBitmap, S::kScratchFlareBitmap];

fn slot(i: u32) -> *mut usize {
    // SAFETY: a plain pointer slot (the C++ makes it with no constructor too)
    unsafe {
        ee_screens_scratch(BITMAPS[i as usize], core::mem::size_of::<usize>(), core::mem::align_of::<usize>(), None)
            as *mut usize
    }
}

/// The bitmap `i`'s Rust object.
fn bitmap(i: u32) -> *mut EeGeBitmap {
    // SAFETY: the slot's live GEBitmap
    unsafe { cppobj::counted(*slot(i)) }
}

fn screen() -> c_ulong {
    crate::gamecpp::rast::screen_index()
}

// ---- a rectangle's edges

fn rect<'a>(r: usize) -> &'a GeRectangle {
    // SAFETY: the caller's live GERectangle
    unsafe { &*(r as *const GeRectangle) }
}
pub(crate) fn mm_rect_left(r: usize) -> f32 {
    rect(r).left
}
pub(crate) fn mm_rect_top(r: usize) -> f32 {
    rect(r).top
}
pub(crate) fn mm_rect_right(r: usize) -> f32 {
    rect(r).right
}
pub(crate) fn mm_rect_bottom(r: usize) -> f32 {
    rect(r).bottom
}

// ---- the outline's lines

pub(crate) fn mm_line_drawn(map: usize, line: u32) -> bool {
    with_rec!(map, MiniMap, MmF, |r| [r.mDrawLine0, r.mDrawLine1, r.mDrawLine2, r.mDrawLine3][line as usize])
}
fn set_line_point(map: usize, line: u32, end: c_ulong, x: f32, y: f32) {
    let l = with_rec!(map, MiniMap, MmF, |r| r.mLines[line as usize] as usize);
    let p = Ge2DPoint { x, y };
    // SAFETY: the control's live GELine (its Rust primitive alone)
    unsafe { ee_render::ge::prim::ee_ge_prim_set_xy(cppobj::plain(l), end, &p) }
}
pub(crate) fn mm_line_start(map: usize, line: u32, x: f32, y: f32) {
    set_line_point(map, line, 0, x, y)
}
pub(crate) fn mm_line_end(map: usize, line: u32, x: f32, y: f32) {
    set_line_point(map, line, 1, x, y)
}

// ---- the bitmaps

pub(crate) fn mm_bitmap(i: u32) -> usize {
    // SAFETY: the plain slot
    unsafe { *slot(i) }
}
pub(crate) fn mm_bitmap_clear(i: u32) {
    // SAFETY: the plain slot
    unsafe { *slot(i) = 0 }
}
pub(crate) fn mm_bitmap_scale(i: u32, x: f32, y: f32) {
    // SAFETY: the slot's live bitmap
    unsafe { ee_ge_bmp_set_xy_scale(bitmap(i), x, y) }
}
pub(crate) fn mm_flare_texture() -> usize {
    // SAFETY: the flare's live bitmap
    unsafe { ee_ge_bmp_texture(bitmap(2), screen()) as usize }
}
pub(crate) fn mm_flare_texture_set(texture: usize) {
    // SAFETY: as mm_flare_texture
    unsafe { ee_ge_bmp_set_texture(bitmap(2), texture as *mut c_void, screen()) }
}
fn flare_location() -> Ge2DPoint {
    // SAFETY: as mm_flare_texture
    unsafe { *ee_ge_bmp_location(bitmap(2)) }
}
pub(crate) fn mm_flare_location_x() -> f32 {
    flare_location().x
}
pub(crate) fn mm_flare_location_y() -> f32 {
    flare_location().y
}
pub(crate) fn mm_flare_width() -> f32 {
    // SAFETY: as mm_flare_texture
    unsafe { ee_ge_bmp_getf(bitmap(2), EeGeBmpFloat::Width) }
}
pub(crate) fn mm_flare_at(x: f32, y: f32) {
    let p = Ge2DPoint { x, y };
    // SAFETY: as mm_flare_texture
    unsafe { ee_ge_bmp_set_location(bitmap(2), &p) }
}
