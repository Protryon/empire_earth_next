//! `GELine` as the one screen line the raster table still draws through the DX7 2D path (`screen_line`): two
//! coloured vertices in a vertex array of the rasterizer's coloured kind, white, facing -z, texture coordinates
//! (0, 0) and (1, 1), at the given points and opacities. Nothing sets a line's texture, so it has none.
//!
//! The DX7 2D path reads a line through a `GELine*` array (`dx7::draw_ffi`'s `prim_at`): [`ee_ge_prim_vertices`] and
//! [`ee_ge_prim_texture`] keep that reader's shape until the 2D path goes (lane r4-dx7).

use std::ffi::c_void;

use crate::ge::cppobj::CppArray;
use crate::geval::vertarr::{Dx7StdColorVertex, StdColorVertexArray};

/// A screen line: its vertices, and the `GEVertexArray` shell the DX7 2D path reads them through.
pub struct ScreenLine {
    vertices: StdColorVertexArray,
    /// The vertices as a `GEVertexArray*` (`cppobj::vertices` reads its `data`); no Rust array behind it.
    shell: CppArray,
}

/// The name the DX7 2D path reads a line by.
pub type EeGePrim = ScreenLine;

impl ScreenLine {
    /// `GELine()` with its start and end points at `start` and `end` (z 0) and the vertices' opacities.
    pub fn new(start: [f32; 2], end: [f32; 2], opacities: [f32; 2]) -> Self {
        let mut vertices = StdColorVertexArray::new(2);
        let normal = [0.0, 0.0, -1.0];
        let white = [1.0; 3];
        for (i, (point, uv)) in [(start, [0.0, 0.0]), (end, [1.0, 1.0])].into_iter().enumerate() {
            vertices.set_vertex(white, [point[0], point[1], 0.0], normal, uv, opacities[i], i as u32);
        }
        let data = vertices.as_mut_ptr().cast();
        Self { vertices, shell: CppArray { data, rust: std::ptr::null_mut() } }
    }

    /// The two vertices as the device draws them.
    pub fn vertices(&self) -> &[Dx7StdColorVertex] {
        self.vertices.vertices()
    }
}

/// `GetTexture(screen)`: a screen line has none.
///
/// # Safety
/// `p` is a live line (unread).
pub unsafe fn ee_ge_prim_texture(_p: *const EeGePrim, _screen: u32) -> *mut c_void {
    std::ptr::null_mut()
}

/// `GetVertexArray()`: the line's `GEVertexArray` shell, live while the line is.
///
/// # Safety
/// `p` is a live line.
pub unsafe fn ee_ge_prim_vertices(p: *const EeGePrim) -> *mut c_void {
    std::ptr::from_ref(&(*p).shell).cast_mut().cast()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_line_is_two_white_vertices_at_its_points() {
        let line = ScreenLine::new([3.0, 4.0], [5.5, -6.0], [1.0, 0.5]);
        let v = line.vertices();
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].x, v[0].y, v[0].z), (3.0, 4.0, 0.0));
        assert_eq!((v[1].x, v[1].y, v[1].z), (5.5, -6.0, 0.0));
        assert_eq!((v[0].nx, v[0].ny, v[0].nz), (0.0, 0.0, -1.0));
        assert_eq!((v[0].tu, v[0].tv, v[1].tu, v[1].tv), (0.0, 0.0, 1.0, 1.0));
        assert_eq!(v[0].color, 0xffff_ffff);
        // 0.5 * 255 = 127.5, rounded to even by lrintf
        assert_eq!(v[1].color, 0x80ff_ffff);
        unsafe {
            assert!(ee_ge_prim_texture(&line, 0).is_null());
            let shell = ee_ge_prim_vertices(&line);
            assert_eq!(crate::ge::cppobj::vertices(shell as usize).cast_const(), v.as_ptr().cast());
        }
    }
}
