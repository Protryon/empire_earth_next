//! Immediate GE drawing for the toolkit, HUD and font bitmaps.
//!
//! Bitmap, line and rhombus draws use the registered DX7 rasterizer. Clipped text uses the font
//! bitmap when present, otherwise it draws on the designated surface or the screen's secondary
//! surface. Unclipped text draws onto the font bitmap's surface.
//!
//! A replay uses its own host and never registers game drawing. In that case [`ready`] is false
//! and temporary [`Shape`]s are unavailable.
#![allow(clippy::missing_safety_doc)]

use core::ffi::c_void;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

use ee_base::math::types::{Ge2DPoint, GeRectangle};

use crate::ge::bmpobj::{EeGeBitmap, EeGeBmpHostFn, EeGeBmpOp};
use crate::ge::cppobj;
use crate::ge::prim::{
    ee_ge_prim_destroy, ee_ge_prim_new, ee_ge_prim_place, ee_ge_prim_rectangle, ee_ge_prim_set_opacity,
    ee_ge_prim_vertex, EeGePrim, EeGePrimKind,
};

static VERTEX_HOST: OnceLock<EeGeBmpHostFn> = OnceLock::new();
/// `GERasterizer*` -> its `EeDx7Rasterizer*` (the DX7 rasterizers alive).
static DIRECT: Mutex<BTreeMap<usize, usize>> = Mutex::new(BTreeMap::new());

/// All game rasterizers use the same vertex host. Replays leave it unset.
#[cfg(not(test))]
pub(super) fn set_vertex_host(host: EeGeBmpHostFn) {
    let _ = VERTEX_HOST.set(host);
}

/// `rasterizer` (a `GERasterizer*`) draws through `dx7` (its `EeDx7Rasterizer*`); null `dx7` forgets it (the
/// rasterizer's destructor).
pub fn ee_ge_draw2d_direct(rasterizer: *mut c_void, dx7: *mut c_void) {
    let mut d = DIRECT.lock().unwrap_or_else(|e| e.into_inner());
    if dx7.is_null() {
        d.remove(&(rasterizer as usize));
    } else {
        d.insert(rasterizer as usize, dx7 as usize);
    }
}

/// Whether the game has registered its 2D primitives.
pub fn ready() -> bool {
    VERTEX_HOST.get().is_some()
}

fn direct_of(rasterizer: usize) -> usize {
    DIRECT.lock().map(|d| d.get(&rasterizer).copied().unwrap_or(0)).unwrap_or(0)
}

/// Where a command draws: a `GERasterizer*` and its screen index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub rasterizer: usize,
    pub screen: u32,
}

/// One 2D draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// A `GEBitmap*`.
    Bitmap(usize),
    /// A `GERhombus*`.
    Rhombus(usize),
    /// A `GELine` array and its count.
    Lines(usize, u32),
    /// A `GEText*` clipped to the rectangle, on a surface (0: the screen's secondary surface).
    TextClipped { text: usize, clip: GeRectangle, surface: usize },
    /// A `GEText*` on a surface.
    Text { text: usize, surface: usize },
}

/// Text backed by a font bitmap is drawn through its atlas. Only ordinary text needs a surface.
#[derive(Debug, PartialEq, Eq)]
enum ClippedTarget {
    FontBitmap(usize),
    Surface(usize),
}

fn clipped_target(bitmap: usize, surface: usize, secondary: impl FnOnce() -> usize) -> ClippedTarget {
    if bitmap != 0 {
        ClippedTarget::FontBitmap(bitmap)
    } else if surface != 0 {
        ClippedTarget::Surface(surface)
    } else {
        ClippedTarget::Surface(secondary())
    }
}

/// Draw one command immediately. Without a live backend the original host returns zero.
pub fn draw(t: Target, cmd: &Cmd) -> i32 {
    if !ready() {
        return 0;
    }
    #[cfg(not(test))]
    {
        draw_direct(t, cmd)
    }
    #[cfg(test)]
    {
        let _ = (t, cmd);
        unreachable!("a replay must use its own draw host")
    }
}

#[cfg(not(test))]
fn draw_direct(t: Target, cmd: &Cmd) -> i32 {
    use crate::dx7::draw_ffi::{
        ee_dx7r_draw_bitmap, ee_dx7r_draw_lines, ee_dx7r_draw_rhombus, ee_dx7r_draw_text, ee_dx7r_draw_text_clipped,
    };
    use crate::dx7::rastobj::EeDx7Rasterizer;
    use crate::dx7::surfobj::ee_dx7sf_gx;
    use crate::ge::smallobj::{ee_ge_font_bitmap, ee_ge_text_font};
    let r = match cmd {
        Cmd::Bitmap(_) | Cmd::Rhombus(_) | Cmd::Lines(_, _) => {
            let dx7 = direct_of(t.rasterizer);
            if dx7 == 0 {
                return 0;
            }
            dx7 as *mut EeDx7Rasterizer
        }
        Cmd::Text { .. } | Cmd::TextClipped { .. } => core::ptr::null_mut(),
    };
    // SAFETY: the registered rasterizer and command objects live through this synchronous call.
    // Bitmap and surface handles refer to counted objects. Text and rasterizer handles are plain.
    unsafe {
        match *cmd {
            Cmd::Bitmap(bitmap) => {
                let rust: *mut EeGeBitmap = cppobj::counted(bitmap);
                ee_dx7r_draw_bitmap(r, t.screen, rust.cast())
            }
            Cmd::Rhombus(shape) => ee_dx7r_draw_rhombus(r, t.screen, shape as *mut c_void),
            Cmd::Lines(lines, count) => ee_dx7r_draw_lines(r, t.screen, lines as *mut c_void, count),
            Cmd::TextClipped { text, clip, surface } => {
                let font = ee_ge_text_font(cppobj::plain(text));
                let fb = ee_ge_font_bitmap(cppobj::counted(font as usize));
                let text = text as *mut c_void;
                let target = clipped_target(fb as usize, surface, || {
                    (*crate::ge::rastobj::ee_ge_rast_screen(cppobj::plain(t.rasterizer), t.screen)).secondary_surface
                        as usize
                });
                match target {
                    ClippedTarget::FontBitmap(bitmap) => crate::ge::fbobj::ee_ge_fb_draw(
                        cppobj::counted(bitmap),
                        text,
                        &clip,
                        t.rasterizer as *mut c_void,
                        0,
                    ),
                    ClippedTarget::Surface(surface) => {
                        let gx = ee_dx7sf_gx(cppobj::counted(surface));
                        ee_dx7r_draw_text_clipped(text, core::ptr::from_ref(&clip).cast(), gx)
                    }
                }
            }
            Cmd::Text { text, surface } => {
                let gx = ee_dx7sf_gx(cppobj::counted(surface));
                ee_dx7r_draw_text(text as *mut c_void, core::ptr::null(), gx)
            }
        }
    }
}

/// A colour (`GEColor`: red, green, blue).
pub type Color = [f32; 3];

/// A rhombus or line made in Rust: a C++ `GERhombus`/`GELine` in layout (the Rust object's pointer
/// in a cell of its own, whose address is the C++ object's), destroyed on drop.
pub struct Shape {
    cell: Box<*mut EeGePrim>,
    vertices: u32,
}

impl Shape {
    fn make(make: impl FnOnce(EeGeBmpHostFn, *mut c_void) -> *mut EeGePrim, vertices: u32) -> Option<Shape> {
        let host = *VERTEX_HOST.get()?;
        let mut cell = Box::new(core::ptr::null_mut::<EeGePrim>());
        let owner = core::ptr::from_mut(&mut *cell).cast::<c_void>();
        *cell = make(host, owner);
        Some(Shape { cell, vertices })
    }

    /// `GERhombus()`: white, opaque, empty (None without the game's vertex host).
    pub fn rhombus() -> Option<Shape> {
        // SAFETY: the host is the game's GEVertexHost
        Self::make(|h, o| unsafe { ee_ge_prim_new(h, o, EeGePrimKind::Rhombus) }, 4)
    }

    /// `GELine()`.
    pub fn line() -> Option<Shape> {
        // SAFETY: as rhombus
        Self::make(|h, o| unsafe { ee_ge_prim_new(h, o, EeGePrimKind::Line) }, 2)
    }

    /// The C++ object's address (`GERhombus*`, `GELine*`).
    pub fn handle(&self) -> usize {
        core::ptr::from_ref(&*self.cell) as usize
    }

    /// `SetColor`: every vertex.
    pub fn set_color(&mut self, color: Color) -> &mut Self {
        for i in 0..self.vertices {
            // SAFETY: a live primitive; the colour lives for the call
            unsafe { ee_ge_prim_vertex(*self.cell, EeGeBmpOp::VertexSetColor, i, color.as_ptr().cast_mut().cast()) };
        }
        self
    }

    /// `SetOpacity`: every vertex.
    pub fn set_opacity(&mut self, opacity: f32) -> &mut Self {
        for i in 0..self.vertices {
            // SAFETY: a live primitive
            unsafe { ee_ge_prim_set_opacity(*self.cell, i, opacity) };
        }
        self
    }

    /// `GERhombus::SetRectangle` (unrotated).
    pub fn set_rectangle(&mut self, rect: GeRectangle) -> &mut Self {
        // SAFETY: a live rhombus; the rectangle lives for the call
        unsafe { ee_ge_prim_place(*self.cell, &rect, 0.0) };
        self
    }

    /// `GERhombus::GetRectangle`.
    pub fn rectangle(&self) -> GeRectangle {
        // SAFETY: a live rhombus
        unsafe { *ee_ge_prim_rectangle(*self.cell) }
    }

    /// `SetStartPoint` / `SetEndPoint` (a line's vertex 0 / 1).
    pub fn set_point(&mut self, index: u32, point: Ge2DPoint) -> &mut Self {
        // SAFETY: a live line
        unsafe { crate::ge::prim::ee_ge_prim_set_xy(*self.cell, index, &point) };
        self
    }
}

impl Drop for Shape {
    fn drop(&mut self) {
        // SAFETY: made by ee_ge_prim_new*, destroyed once
        unsafe { ee_ge_prim_destroy(*self.cell) };
    }
}

// ---- the GE objects' members by their C++ pointer (`GERhombus*`, `GELine*`, `GEBitmap*`), as the C++ inlines make
// them: the callers' C++ objects (a cell holding the primitive's Rust object; a reference-counted bitmap)

/// `SetColor` of a rhombus (`vertices` 4) or a line (2): every vertex.
///
/// # Safety
/// `handle` is a live C++ primitive.
pub unsafe fn prim_set_color(handle: usize, vertices: u32, color: Color) {
    let prim: *mut EeGePrim = cppobj::plain(handle);
    for i in 0..vertices {
        ee_ge_prim_vertex(prim, EeGeBmpOp::VertexSetColor, i, color.as_ptr().cast_mut().cast());
    }
}

/// `SetOpacity` of a rhombus (4) or a line (2).
///
/// # Safety
/// As [`prim_set_color`].
pub unsafe fn prim_set_opacity(handle: usize, vertices: u32, opacity: f32) {
    let prim: *mut EeGePrim = cppobj::plain(handle);
    for i in 0..vertices {
        ee_ge_prim_set_opacity(prim, i, opacity);
    }
}

/// `GERhombus::SetRectangle`.
///
/// # Safety
/// `handle` is a live `GERhombus`.
pub unsafe fn rhombus_set_rectangle(handle: usize, rect: GeRectangle) {
    ee_ge_prim_place(cppobj::plain(handle), &rect, 0.0);
}

/// `GERhombus::GetRectangle`.
///
/// # Safety
/// As [`rhombus_set_rectangle`].
pub unsafe fn rhombus_rectangle(handle: usize) -> GeRectangle {
    *ee_ge_prim_rectangle(cppobj::plain(handle))
}

/// `*target = *source` of two `GERhombus`es.
///
/// # Safety
/// Both are live.
pub unsafe fn rhombus_assign(target: usize, source: usize) {
    crate::ge::prim::ee_ge_prim_assign(cppobj::plain(target), cppobj::plain(source));
}

/// `GELine::SetStartPoint` (0) / `SetEndPoint` (1).
///
/// # Safety
/// `handle` is a live `GELine`.
pub unsafe fn line_set_point(handle: usize, index: u32, point: Ge2DPoint) {
    crate::ge::prim::ee_ge_prim_set_xy(cppobj::plain(handle), index, &point);
}

/// `GEBitmap::SetLocation`.
///
/// # Safety
/// `handle` is a live `GEBitmap`.
pub unsafe fn bitmap_set_location(handle: usize, point: Ge2DPoint) {
    crate::ge::bmpobj::ee_ge_bmp_set_location(cppobj::counted(handle), &point);
}

/// `GEBitmap::SetXYScale`.
///
/// # Safety
/// As [`bitmap_set_location`].
pub unsafe fn bitmap_set_scale(handle: usize, x: f32, y: f32) {
    crate::ge::bmpobj::ee_ge_bmp_set_xy_scale(cppobj::counted(handle), x, y);
}

/// `GEBitmap::GetXScale`, `GetYScale`.
///
/// # Safety
/// As [`bitmap_set_location`].
pub unsafe fn bitmap_scale(handle: usize) -> (f32, f32) {
    use crate::ge::bmpobj::{ee_ge_bmp_getf, EeGeBmpFloat};
    let bmp: *mut EeGeBitmap = cppobj::counted(handle);
    (ee_ge_bmp_getf(bmp, EeGeBmpFloat::XScale), ee_ge_bmp_getf(bmp, EeGeBmpFloat::YScale))
}

/// `GEBitmap::ComputeStretchedCoordsAndScale(texture, source, destination, screen)`.
///
/// # Safety
/// As [`bitmap_set_location`].
pub unsafe fn bitmap_stretch(
    handle: usize,
    texture: GeRectangle,
    source: GeRectangle,
    destination: GeRectangle,
    screen: u32,
) {
    crate::ge::bmpobj::ee_ge_bmp_stretch(cppobj::counted(handle), &texture, &source, &destination, screen);
}

/// `GEBitmap::SetOpacity`: every corner.
///
/// # Safety
/// As [`bitmap_set_location`].
pub unsafe fn bitmap_set_opacity(handle: usize, opacity: f32) {
    crate::ge::bmpobj::ee_ge_bmp_set_opacities(cppobj::counted(handle), &[opacity; 4]);
}

// ---- the C++'s immediates: a temporary primitive drawn once (the C++ built it on its stack)

/// A rectangle filled with a colour at an opacity (`GERhombus r; r.SetColor; r.SetRectangle; r.SetOpacity;
/// Draw(&r)`) -> the draw's result.
pub unsafe fn ee_ge_draw2d_fill(
    rasterizer: *mut c_void,
    screen: u32,
    rect: *const GeRectangle,
    color: *const f32,
    opacity: f32,
) -> i32 {
    let (rect, color) = (*rect, [*color, *color.add(1), *color.add(2)]);
    fill(Target { rasterizer: rasterizer as usize, screen }, rect, color, opacity)
}

/// [`ee_ge_draw2d_fill`] in Rust.
pub fn fill(t: Target, rect: GeRectangle, color: Color, opacity: f32) -> i32 {
    let Some(mut r) = Shape::rhombus() else { return 0 };
    r.set_color(color).set_rectangle(rect).set_opacity(opacity);
    draw(t, &Cmd::Rhombus(r.handle()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_renderer_every_command_is_a_noop() {
        assert!(!ready());
        assert!(Shape::rhombus().is_none());
        assert!(Shape::line().is_none());
        let t = Target { rasterizer: 0x1000, screen: 1 };
        let clip = GeRectangle { bottom: 4.0, left: 1.0, right: 3.0, top: 2.0 };
        for cmd in [
            Cmd::Rhombus(0x2000),
            Cmd::Bitmap(1),
            Cmd::Lines(2, 3),
            Cmd::TextClipped { text: 7, clip, surface: 0 },
            Cmd::TextClipped { text: 7, clip, surface: 11 },
            Cmd::Text { text: 3, surface: 11 },
        ] {
            assert_eq!(draw(t, &cmd), 0, "{cmd:?}");
        }
    }

    #[test]
    fn clipped_text_uses_the_font_bitmap_then_the_requested_surface_then_the_screen() {
        let unused = || panic!("unexpected screen lookup");
        assert_eq!(clipped_target(5, 7, unused), ClippedTarget::FontBitmap(5));
        assert_eq!(clipped_target(5, 0, unused), ClippedTarget::FontBitmap(5));
        assert_eq!(clipped_target(0, 7, unused), ClippedTarget::Surface(7));
        assert_eq!(clipped_target(0, 0, || 9), ClippedTarget::Surface(9));
    }

    #[test]
    fn direct_registry_adds_and_forgets() {
        ee_ge_draw2d_direct(0x5000 as *mut c_void, 0x6000 as *mut c_void);
        assert_eq!(direct_of(0x5000), 0x6000);
        ee_ge_draw2d_direct(0x5000 as *mut c_void, core::ptr::null_mut());
        assert_eq!(direct_of(0x5000), 0);
    }
}
