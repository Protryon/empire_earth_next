//! Original DX7 bitmap, line and rhombus drawing, replayed against `golden_draw.txt`.
#![allow(clippy::unnecessary_cast)]

use crate::dx7::draw::*;
use crate::dx7::vertex::Dx7StdColorVertex;

const INDICES_QUAD: [u16; 6] = [0, 1, 2, 2, 1, 3];

/// The line-nudge of `Draw(GELine*)` (`kLineOffset`).
const LINE_OFFSET: f32 = 0.001;

/// The per-object reads of the 2D draws. Handles are the C++ `GEBitmap*`, `GELine*` (array),
/// `GERhombus*`, `GETexture*`.
pub trait Draw2DHost: DrawHost {
    fn bitmap_texture(&mut self, bitmap: Handle) -> Handle;
    fn bitmap_vertices(&mut self, bitmap: Handle) -> *mut Dx7StdColorVertex;
    /// `GELine[0].GetTexture(screen)`.
    fn line_texture(&mut self, lines: Handle) -> Handle;
    /// `GELine[index]`'s two vertices.
    fn line_vertices(&mut self, lines: Handle, index: u32) -> *mut Dx7StdColorVertex;
    fn rhombus_vertices(&mut self, rhombus: Handle) -> *mut Dx7StdColorVertex;
    /// `GetFrameUVSize` and `GetFrameTopLeftCorner` of the texture.
    fn texture_frame(&mut self, texture: Handle) -> (f32, [f32; 2]);
}

unsafe fn remap_uv(v: *mut Dx7StdColorVertex, size: f32, corner: [f32; 2]) {
    let tu = unsafe { (*v).tu };
    let tv = unsafe { (*v).tv };
    unsafe {
        (*v).tu = tu * size + corner[0];
        (*v).tv = tv * size + corner[1];
    }
}

/// `Draw(GEBitmap*)`: a textured quad; rewrites the quad's four UVs in place into the texture's frame. 9 without a
/// texture.
pub fn draw_bitmap(h: &mut impl Draw2DHost, bitmap: Handle) -> LongResult {
    h.enter();
    h.set_2d_mode();
    let texture = h.bitmap_texture(bitmap);
    let result;
    if !texture.is_null() {
        let vertices = h.bitmap_vertices(bitmap);
        let (size, corner) = h.texture_frame(texture);
        if size != 1.0 {
            for i in 0..4 {
                unsafe { remap_uv(vertices.add(i), size, corner) };
            }
        }
        h.set_texture(texture);
        let buffer = h.lock_vb(4);
        unsafe { core::ptr::copy_nonoverlapping(vertices, buffer.add(h.vb_position() as usize), 4) };
        result = h.unlock_vb();
        let start = h.vb_position();
        draw_indexed_retry(h, PT_TRIANGLELIST, start, 4, INDICES_QUAD.as_ptr(), 6);
        h.advance_vb(4);
    } else {
        result = 9;
    }
    h.leave();
    result
}

/// `Draw(GELine*, count)`: one line list, both ends nudged by 0.001; only each line's first vertex UV is remapped in
/// place into the texture frame (a null texture: no remap).
pub fn draw_lines(h: &mut impl Draw2DHost, lines: Handle, count: u32) -> LongResult {
    let vertex_count = count * 2;
    h.enter();
    h.set_2d_mode();
    let texture = h.line_texture(lines);
    let has_texture = !texture.is_null();
    h.set_texture(texture);
    let locked = h.lock_vb(vertex_count);
    let mut buffer = unsafe { locked.add(h.vb_position() as usize) };
    for i in 0..count {
        let vertices = h.line_vertices(lines, i);
        if has_texture {
            let (size, corner) = h.texture_frame(texture);
            if size != 1.0 {
                unsafe { remap_uv(vertices, size, corner) };
            }
        }
        unsafe {
            core::ptr::copy_nonoverlapping(vertices, buffer, 2);
            (*buffer).x += LINE_OFFSET;
            (*buffer).y += LINE_OFFSET;
            (*buffer.add(1)).x += LINE_OFFSET;
            (*buffer.add(1)).y += LINE_OFFSET;
            buffer = buffer.add(2);
        }
    }
    let result = h.unlock_vb();
    let start = h.vb_position();
    draw_primitive_retry(h, PT_LINELIST, start, vertex_count);
    h.advance_vb(vertex_count);
    h.leave();
    result
}

/// `Draw(GERhombus*)`: an untextured quad.
pub fn draw_rhombus(h: &mut impl Draw2DHost, rhombus: Handle) -> LongResult {
    h.enter();
    h.set_2d_mode();
    h.set_texture(core::ptr::null_mut());
    let vertices = h.rhombus_vertices(rhombus);
    let buffer = h.lock_vb(4);
    unsafe { core::ptr::copy_nonoverlapping(vertices, buffer.add(h.vb_position() as usize), 4) };
    let result = h.unlock_vb();
    let start = h.vb_position();
    draw_indexed_retry(h, PT_TRIANGLELIST, start, 4, INDICES_QUAD.as_ptr(), 6);
    h.advance_vb(4);
    h.leave();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dx7::draw::testing::{golden_section, impl_draw_host_for_rec, Rec};

    /// The generator's vertex filler (`V` in the scratch source).
    fn cv(s: f32) -> Dx7StdColorVertex {
        Dx7StdColorVertex {
            x: s + 1.1,
            y: s + 2.2,
            z: s + 3.3,
            nx: 0.1,
            ny: 0.2,
            nz: 0.3,
            color: 0x8011_2233u32.wrapping_add(s as u32),
            tu: s * 0.125,
            tv: 1.0 - s * 0.0625,
        }
    }

    struct Host {
        rec: Rec,
        names: Vec<(Handle, &'static str)>,
        frames: Vec<(Handle, f32, [f32; 2])>,
        // the "objects": bitmap/rhombus -> (texture, vertices); line/point arrays -> texture and per-element vertices
        objects: Vec<(Handle, Handle, Vec<*mut Dx7StdColorVertex>)>,
    }
    impl_draw_host_for_rec!(Host, names);

    impl Draw2DHost for Host {
        fn bitmap_texture(&mut self, b: Handle) -> Handle {
            self.objects.iter().find(|o| o.0 == b).unwrap().1
        }
        fn bitmap_vertices(&mut self, b: Handle) -> *mut Dx7StdColorVertex {
            self.objects.iter().find(|o| o.0 == b).unwrap().2[0]
        }
        fn line_texture(&mut self, l: Handle) -> Handle {
            self.objects.iter().find(|o| o.0 == l).unwrap().1
        }
        fn line_vertices(&mut self, l: Handle, i: u32) -> *mut Dx7StdColorVertex {
            self.objects.iter().find(|o| o.0 == l).unwrap().2[i as usize]
        }
        fn rhombus_vertices(&mut self, r: Handle) -> *mut Dx7StdColorVertex {
            self.objects.iter().find(|o| o.0 == r).unwrap().2[0]
        }
        fn texture_frame(&mut self, t: Handle) -> (f32, [f32; 2]) {
            let f = self.frames.iter().find(|o| o.0 == t).unwrap();
            (f.1, f.2)
        }
    }

    fn handle(v: usize) -> Handle {
        v as Handle
    }

    fn host() -> Host {
        let (t1, t2) = (handle(0x100), handle(0x200));
        Host {
            rec: Rec::new(),
            names: vec![(t1, "T1"), (t2, "T2")],
            frames: vec![(t1, 0.5, [0.25, 0.125]), (t2, 1.0, [0.0, 0.0])],
            objects: Vec::new(),
        }
    }

    fn fmt_arr(v: &[Dx7StdColorVertex]) -> Vec<String> {
        use crate::dx7::draw::testing::b;
        v.iter().map(|x| format!("  arr {} {}", b(x.tu), b(x.tv))).collect()
    }

    fn assert_section(h: Host, section: &str) {
        let got = h.rec.log;
        let want = golden_section(section);
        assert_eq!(got, want, "section {section}");
    }

    fn finish(h: &mut Host, r: LongResult, arrs: &[Dx7StdColorVertex]) {
        h.rec.log.push(format!("ret {r}"));
        h.rec.log.extend(fmt_arr(arrs));
        let end = h.rec.end_line();
        h.rec.log.push(end);
    }

    #[test]
    fn bitmap_with_uv_rewrites_vertices_and_draws() {
        let mut h = host();
        let mut v: Vec<_> = (0..4).map(|i| cv(i as f32)).collect();
        h.objects.push((handle(1), handle(0x100), vec![v.as_mut_ptr()]));
        let r = draw_bitmap(&mut h, handle(1));
        finish(&mut h, r, &v);
        assert_section(h, "bitmap_uv");
    }

    #[test]
    fn bitmap_full_frame_keeps_uv_and_retries_busy() {
        let mut h = host();
        h.rec.busy = 2;
        let mut v: Vec<_> = (0..4).map(|i| cv(10.0 + i as f32)).collect();
        h.objects.push((handle(1), handle(0x200), vec![v.as_mut_ptr()]));
        let r = draw_bitmap(&mut h, handle(1));
        finish(&mut h, r, &v);
        assert_section(h, "bitmap_no_uv");
    }

    #[test]
    fn bitmap_without_texture_returns_9() {
        let mut h = host();
        let mut v: Vec<_> = (0..4).map(|i| cv(20.0 + i as f32)).collect();
        h.objects.push((handle(1), core::ptr::null_mut(), vec![v.as_mut_ptr()]));
        let r = draw_bitmap(&mut h, handle(1));
        finish(&mut h, r, &[]);
        assert_section(h, "bitmap_null");
    }

    #[test]
    fn bitmap_at_buffer_end_restarts_the_buffer() {
        let mut h = host();
        h.rec.position = 0x960 - 2;
        let mut v: Vec<_> = (0..4).map(|i| cv(30.0 + i as f32)).collect();
        h.objects.push((handle(1), handle(0x200), vec![v.as_mut_ptr()]));
        let r = draw_bitmap(&mut h, handle(1));
        finish(&mut h, r, &[]);
        assert_section(h, "bitmap_overflow");
    }

    fn run_lines(tex: Handle, section: &str) {
        let mut h = host();
        let mut data: Vec<_> = (0..3).flat_map(|k| (0..2).map(move |i| cv(100.0 * k as f32 + i as f32))).collect();
        let base = data.as_mut_ptr();
        let vptrs = (0..3).map(|k| unsafe { base.add(k * 2) }).collect();
        h.objects.push((handle(2), tex, vptrs));
        let r = draw_lines(&mut h, handle(2), 3);
        finish(&mut h, r, &data);
        assert_section(h, section);
    }

    #[test]
    fn lines_with_texture_remap_first_vertex_only() {
        run_lines(handle(0x100), "lines_tex");
    }

    #[test]
    fn lines_without_texture_are_only_nudged() {
        run_lines(core::ptr::null_mut(), "lines_notex");
    }

    #[test]
    fn rhombus_is_an_untextured_quad() {
        let mut h = host();
        let mut v: Vec<_> = (0..4).map(|i| cv(300.0 + i as f32)).collect();
        h.objects.push((handle(4), core::ptr::null_mut(), vec![v.as_mut_ptr()]));
        let r = draw_rhombus(&mut h, handle(4));
        finish(&mut h, r, &[]);
        assert_section(h, "rhombus");
    }
}
