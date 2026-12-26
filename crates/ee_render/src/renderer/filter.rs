//! `DX7Surface::Copy32BitWithFilter` / `Copy16BitWithFilter`: bilinear rectangle copy, using
//! the shared colour formats to filter texture MIP levels.
//!
//! Golden: `golden_filter.txt`, printed by a scratch copy of the C++ loop (`DX7Surface.cpp`, the two functions, with
//! the `GEPixelFormat` table of `Graphics Engine.cpp`), compiled with clang-cl -O1.

pub use ee_base::texture::{filter_rgba, Rect};
use ee_data::pixel::{self, PixelFormatId};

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
