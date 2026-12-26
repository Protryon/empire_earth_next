//! `DX7Surface::Copy32BitWithFilter` / `Copy16BitWithFilter`: bilinear rectangle copy, using
//! the shared colour formats to filter texture MIP levels.
//!
//! Golden: `golden_filter.txt`, printed by a scratch copy of the C++ loop (`DX7Surface.cpp`, the two functions, with
//! the `GEPixelFormat` table of `Graphics Engine.cpp`), compiled with clang-cl -O1.

use crate::renderer::vertex_color::round_to_int;
use ee_data::pixel::{self, PixelFormatId};

/// A source/destination rectangle in float pixels (`GERectangle`'s left, top, right, bottom, right/bottom exclusive).
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect {
    pub(super) fn from_size([width, height]: [u32; 2]) -> Self {
        Self { left: 0., top: 0., right: width as f32, bottom: height as f32 }
    }

    fn width(&self) -> f32 {
        self.right - self.left
    }
    fn height(&self) -> f32 {
        self.bottom - self.top
    }
}

/// Bilinear copy between packed colour surfaces. Both pitches are in
/// pixels. A four-bit source channel is shifted to its high nibble here.
/// Expanding the nibble for display happens only after filtering.
pub fn copy_with_filter(
    format: PixelFormatId,
    source: Rect,
    destination: Rect,
    source_pitch: u32,
    destination_pitch: u32,
    mut read: impl FnMut(i64) -> u32,
    mut write: impl FnMut(u64, u32),
) {
    filter_rgba(
        source,
        destination,
        source_pitch,
        destination_pitch,
        |i| {
            let p = read(i);
            [
                pixel::unpack_red(format, p),
                pixel::unpack_green(format, p),
                pixel::unpack_blue(format, p),
                pixel::unpack_alpha(format, p),
            ]
        },
        |i, rgba| write(i, pixel::pack_channels(format, rgba.map(u32::from))),
    );
}

/// Each component is interpolated along the two rows first and then
/// vertically. Round to even just once, after both passes.
pub(super) fn filter_rgba(
    source: Rect,
    destination: Rect,
    source_pitch: u32,
    destination_pitch: u32,
    mut read: impl FnMut(i64) -> [u8; 4],
    mut write: impl FnMut(u64, [u8; 4]),
) {
    // (unsigned long)float: truncation
    let top = destination.top as u32;
    let bottom = destination.bottom as u32;
    let left = destination.left as u32;
    let right = destination.right as u32;
    let x_step = 1.0f32 / destination.width();
    let y_step = 1.0f32 / destination.height();
    let x_offset = 1.0f32 / (2.0f32 * destination.width());
    let y_offset = 1.0f32 / (2.0f32 * destination.height());
    let min_x = source.left as i32;
    let max_x = source.right as i32 - 1;
    let min_y = source.top as i32;
    let max_y = source.bottom as i32 - 1;
    for y in top..bottom {
        for x in left..right {
            let tx = source.width() * ((x.wrapping_sub(left).wrapping_add(1)) as f32 * x_step - x_offset) + source.left
                - 0.5;
            let ty =
                source.height() * ((y.wrapping_sub(top).wrapping_add(1)) as f32 * y_step - y_offset) + source.top - 0.5;
            let mut sx = round_to_int(tx);
            let mut sy = round_to_int(ty);
            let mut fx = tx - sx as f32;
            let mut fy = ty - sy as f32;
            if fx < 0.0 {
                fx += 1.0;
                sx -= 1;
            }
            if fy < 0.0 {
                fy += 1.0;
                sy -= 1;
            }
            if sx < min_x {
                sx = min_x;
                fx = 0.0;
            }
            if sx > max_x {
                sx = max_x;
            }
            if sy < min_y {
                sy = min_y;
                fy = 0.0;
            }
            if sy > max_y {
                sy = max_y;
            }
            let next_x: i64 = i64::from(sx < max_x);
            let next_y: i64 = if sy < max_y { source_pitch as i64 } else { 0 };
            let ix = 1.0f32 - fx;
            let iy = 1.0f32 - fy;
            let index = (sy as i64) * (source_pitch as i64) + sx as i64;
            let p00 = read(index).map(f32::from);
            let p01 = read(index + next_x).map(f32::from);
            let p10 = read(index + next_y).map(f32::from);
            let p11 = read(index + next_y + next_x).map(f32::from);
            let rgba = std::array::from_fn(|c| {
                let top = p00[c] * ix + p01[c] * fx;
                let bottom = p10[c] * ix + p11[c] * fx;
                round_to_int(top * iy + bottom * fy) as u8
            });
            write(u64::from(y) * u64::from(destination_pitch) + u64::from(x), rgba);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run32(format: PixelFormatId, src: &[u32], w: u32, s: Rect, d: Rect, [out_w, out_h]: [u32; 2]) -> Vec<u32> {
        let mut out = vec![0u32; (out_w * out_h) as usize];
        copy_with_filter(format, s, d, w, out_w, |i| src[i as usize], |i, v| out[i as usize] = v);
        out
    }

    // golden_filter.txt: format, srcw, srch, src pixels..., dstw, dsth, dst pixels... (hex)
    #[test]
    fn matches_cpp_golden() {
        let text = include_str!("golden_filter.txt");
        let mut lines = text.lines();
        let mut cases = 0;
        while let Some(line) = lines.next() {
            let header: Vec<u32> =
                line.split(' ').filter(|s| !s.is_empty()).map(|s| u32::from_str_radix(s, 16).unwrap()).collect();
            if header.len() < 5 {
                continue;
            }
            let (format, sw, sh, dw, dh) =
                (PixelFormatId::from_u32(header[0]).unwrap(), header[1], header[2], header[3], header[4]);
            let src: Vec<u32> = lines.next().unwrap().split(' ').map(|s| u32::from_str_radix(s, 16).unwrap()).collect();
            let expected: Vec<u32> =
                lines.next().unwrap().split(' ').map(|s| u32::from_str_radix(s, 16).unwrap()).collect();
            let s = Rect { left: 0.0, top: 0.0, right: sw as f32, bottom: sh as f32 };
            let d = Rect { left: 0.0, top: 0.0, right: dw as f32, bottom: dh as f32 };
            let got = run32(format, &src, sw, s, d, [dw, dh]);
            assert_eq!(got, expected, "case {cases} format {format:?}");
            cases += 1;
        }
        assert!(cases >= 4, "golden cases read: {cases}");
    }

    #[test]
    fn identity_rect_one_to_one_copies_pixels_format1() {
        // 2x2 source mapped 1:1 onto a 2x2 destination at format X8R8G8B8: bilinear at exact centres -> unchanged
        let src = [0x0102_0304u32, 0x0a0b_0c0d, 0x1112_1314, 0x2122_2324];
        let s = Rect { left: 0.0, top: 0.0, right: 2.0, bottom: 2.0 };
        let got = run32(PixelFormatId::X8R8G8B8, &src, 2, s, s, [2, 2]);
        assert_eq!(got, [0x0002_0304, 0x000b_0c0d, 0x0012_1314, 0x0022_2324]);
    }

    #[test]
    fn every_packed_colour_format_preserves_its_own_pixels() {
        let rect = Rect::from_size([3, 1]);
        for format in PixelFormatId::ALL.into_iter().take(pixel::PIXEL_FORMATS.len()) {
            let src = [[47, 73, 161, 201], [255, 0, 3, 7], [0, 204, 18, 255]]
                .map(|channels| pixel::pack_channels(format, channels));
            assert_eq!(run32(format, &src, 3, rect, rect, [3, 1]), src, "{format:?}");
        }
    }

    #[test]
    fn taps_clamp_inside_rect() {
        let src = [0x00ff_0000u32];
        let s = Rect { left: 0.0, top: 0.0, right: 1.0, bottom: 1.0 };
        let d = Rect { left: 0.0, top: 0.0, right: 3.0, bottom: 3.0 };
        let got = run32(PixelFormatId::X8R8G8B8, &src, 1, s, d, [3, 3]);
        assert!(got.iter().all(|&p| p == 0x00ff_0000), "{got:x?}");
    }
}
