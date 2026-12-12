//! DX7 line drawing for world effects, replayed against `golden_draw.txt`.
#![allow(clippy::unnecessary_cast)]

use crate::dx7::draw::*;
use crate::dx7::vertex::Dx7StdColorVertex;

/// The line-nudge of `Draw(GELine*)` (`kLineOffset`).
const LINE_OFFSET: f32 = 0.001;

/// The line vertex and texture accessors shared with the rasterizer.
pub trait Draw2DHost: DrawHost {
    /// `GELine[0].GetTexture(screen)`.
    fn line_texture(&mut self, lines: Handle) -> Handle;
    /// `GELine[index]`'s two vertices.
    fn line_vertices(&mut self, lines: Handle, index: u32) -> *mut Dx7StdColorVertex;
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
        // Line arrays map to a texture and per-element vertices.
        objects: Vec<(Handle, Handle, Vec<*mut Dx7StdColorVertex>)>,
    }
    impl_draw_host_for_rec!(Host, names);

    impl Draw2DHost for Host {
        fn line_texture(&mut self, l: Handle) -> Handle {
            self.objects.iter().find(|o| o.0 == l).unwrap().1
        }
        fn line_vertices(&mut self, l: Handle, i: u32) -> *mut Dx7StdColorVertex {
            self.objects.iter().find(|o| o.0 == l).unwrap().2[i as usize]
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
}
