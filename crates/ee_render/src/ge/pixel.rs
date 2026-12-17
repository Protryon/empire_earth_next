//! The engine's pixel formats ('Graphics Engine.cpp': `GEPackColor`, `GEUnpackRed`..`GEUnpackAlpha` over the
//! `sPixelFormats` table) and the store of one decoded texture frame into a surface's memory (`GETexture.cpp`'s
//! `GEStoreFrame`, which is the original's Targa reader's loop: 32-bit surfaces get A8R8G8B8 whatever their format,
//! 16-bit ones the packed colour of their format, no alpha is 0xff).
//!
//! `unsigned long` arithmetic is `c_ulong`'s, so the packed value's bits are the C++'s on each data model (a caller
//! keeps the low 16 or 32 bits).

#![allow(clippy::unnecessary_cast)] // c_long and c_ulong differ per target

pub use ee_data::pixel::{
    pack_channels, pack_float, unpack_alpha, unpack_blue, unpack_green, unpack_red, PixelFormat, PixelFormatId,
    PIXEL_FORMATS,
};

/// `GEPackColor(format, red, green, blue, alpha)`: 8-bit channels into a pixel of the format (the C++ ors alpha, blue,
/// green, red in that order; the or is commutative).
pub fn pack(format: PixelFormatId, red: u32, green: u32, blue: u32, alpha: u32) -> u32 {
    pack_channels(format, [red, green, blue, alpha])
}

/// A locked surface a frame is stored into: its depth (16 or 32), format, whether its description refuses alpha, its
/// pixel size and row pitch.
#[derive(Clone, Copy, Debug)]
pub struct StoreTarget {
    pub pixel_depth: u32,
    pub pixel_format: crate::gestate::PixelFormatId,
    pub no_alpha: bool,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub bytes_per_row: u32,
}

/// Whether a `width` x `height` frame fits the surface (`GEStoreFrame` refuses a larger one before locking).
pub fn frame_fits(target: &StoreTarget, width: u32, height: u32) -> bool {
    !(width as u32 > target.pixel_width || height as u32 > target.pixel_height)
}

/// Stores a decoded frame (`width` x `height` pixels of `channels` bytes, top row first, R, G, B(, A)) into the
/// surface's memory: each row continues after the surface's pixel width minus the frame's plus its row padding
/// (`LoadTGA`'s skip, computed from the surface's pixel width). `memory` holds the surface's rows.
pub fn store_frame(target: &StoreTarget, width: u32, height: u32, channels: u32, pixels: &[u8], memory: &mut [u8]) {
    let bytes_per_pixel = channels as usize;
    let has_alpha = channels == 4 && !target.no_alpha;
    let mut src = 0usize;
    let mut dst = 0usize;
    if target.pixel_depth == 32 {
        let skip = (target.bytes_per_row.wrapping_sub(target.pixel_width.wrapping_mul(4)) / 4) as usize * 4;
        for _ in 0..height {
            for _ in 0..width {
                let red = pixels[src] as u32;
                let green = pixels[src + 1] as u32;
                let blue = pixels[src + 2] as u32;
                let alpha = if has_alpha { pixels[src + 3] as u32 } else { 0xff };
                src += bytes_per_pixel;
                let packed = (alpha << 24) | (red << 16) | (green << 8) | blue;
                memory[dst..dst + 4].copy_from_slice(&packed.to_le_bytes());
                dst += 4;
            }
            dst += skip;
        }
    } else {
        let skip = (target.bytes_per_row.wrapping_sub(target.pixel_width.wrapping_mul(2)) / 2) as usize * 2;
        for _ in 0..height {
            for _ in 0..width {
                let red = pixels[src] as u32;
                let green = pixels[src + 1] as u32;
                let blue = pixels[src + 2] as u32;
                let alpha = if has_alpha { pixels[src + 3] as u32 } else { 0xff };
                src += bytes_per_pixel;
                let packed = pack(target.pixel_format, red, green, blue, alpha) as u16;
                memory[dst..dst + 2].copy_from_slice(&packed.to_le_bytes());
                dst += 2;
            }
            dst += skip;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a8r8g8b8_packs_each_channel_in_its_byte() {
        assert_eq!(pack(PixelFormatId::A8R8G8B8, 0x12, 0x34, 0x56, 0x78), 0x7812_3456);
        assert_eq!(pack(PixelFormatId::X8R8G8B8, 0x12, 0x34, 0x56, 0x78), 0x0012_3456);
        // X8R8G8B8 drops the alpha
    }

    #[test]
    fn the_16_bit_formats_drop_the_low_bits() {
        // A4R4G4B4
        assert_eq!(pack(PixelFormatId::A4R4G4B4, 0xff, 0x80, 0x10, 0xf0), 0xff81);
        // A1R5G5B5
        assert_eq!(pack(PixelFormatId::A1R5G5B5, 0xff, 0x00, 0xff, 0xff), 0x801f | (0x1f << 10));
        // R5G6B5 (format 7): the green keeps six bits
        assert_eq!(pack(PixelFormatId::R5G6B5, 0, 0xff, 0, 0xff), 0x3f << 5);
        assert_eq!(pack(PixelFormatId::R5G5B5A1, 0, 0xff, 0, 0), 0x1f << 6); // format 4's green has only five
    }

    #[test]
    fn the_float_form_rounds_half_to_even() {
        use ee_base::math::um::lrintf;
        assert_eq!(pack_float(PixelFormatId::A8R8G8B8, 1.0, 0.5, 0.0, 1.0), 0xff00_0000 | (255 << 16) | (128 << 8));
        // 0.1 * 255 = 25.5 (as f32 slightly below): lrintf gives 25 or 26 as the C++ does: both agree with lrintf
        assert_eq!(pack_float(PixelFormatId::A8R8G8B8, 0.1, 0.0, 0.0, 0.0), ((lrintf(0.1f32 * 255.0) as u32) << 16));
    }

    #[test]
    fn unpack_inverts_pack_for_8_bit_channels() {
        let p = pack(PixelFormatId::A8R8G8B8, 0x12, 0x34, 0x56, 0x78);
        assert_eq!(unpack_red(PixelFormatId::A8R8G8B8, p), 0x12);
        assert_eq!(unpack_green(PixelFormatId::A8R8G8B8, p), 0x34);
        assert_eq!(unpack_blue(PixelFormatId::A8R8G8B8, p), 0x56);
        assert_eq!(unpack_alpha(PixelFormatId::A8R8G8B8, p), 0x78);
        // a 16-bit format gives the channel's high bits back
        let q = pack(PixelFormatId::A4R4G4B4, 0xff, 0x80, 0x10, 0xf0);
        assert_eq!(unpack_red(PixelFormatId::A4R4G4B4, q) & 0xf0, 0xf0);
        assert_eq!(unpack_green(PixelFormatId::A4R4G4B4, q) & 0xf0, 0x80);
        assert_eq!(unpack_blue(PixelFormatId::A4R4G4B4, q) & 0xf0, 0x10);
    }

    fn target(depth: u32, format: PixelFormatId, no_alpha: bool, w: u32, h: u32, pitch: u32) -> StoreTarget {
        StoreTarget {
            pixel_depth: depth,
            pixel_format: format,
            no_alpha,
            pixel_width: w,
            pixel_height: h,
            bytes_per_row: pitch,
        }
    }

    #[test]
    fn a_larger_frame_is_refused() {
        let t = target(32, PixelFormatId::A8R8G8B8, false, 4, 4, 16);
        assert!(frame_fits(&t, 4, 4));
        assert!(!frame_fits(&t, 5, 4));
        assert!(!frame_fits(&t, 4, 5));
    }

    #[test]
    fn a_32_bit_store_skips_the_row_padding_computed_from_the_surface_width() {
        // a 2-pixel wide surface with 8 padding bytes per row, a 2 x 2 RGBA frame: the rows land in the surface's
        let t = target(32, PixelFormatId::R5G6B5, false, 2, 2, 2 * 4 + 8);
        let pixels: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        let mut memory = vec![0xaau8; 16 * 2];
        store_frame(&t, 2, 2, 4, &pixels, &mut memory);
        let px = |k: usize| u32::from_le_bytes(memory[k * 4..][..4].try_into().unwrap());
        assert_eq!(px(0), 0x0401_0203);
        assert_eq!(px(1), 0x0805_0607);
        assert_eq!(px(2), 0xaaaa_aaaa); // the padding
        assert_eq!(px(3), 0xaaaa_aaaa);
        assert_eq!(px(4), 0x0c09_0a0b);
        assert_eq!(px(5), 0x100d_0e0f);
    }

    #[test]
    fn a_narrower_frame_continues_after_the_skip_of_the_surface_width() {
        // LoadTGA's quirk, kept: the skip is the surface's pixel width minus the frame's plus the padding, so a 2-wide
        // frame in a 4-wide surface puts its second row 4 pixels after its first (in the first row's padding)
        let t = target(32, PixelFormatId::R5G6B5, false, 4, 2, 4 * 4 + 8);
        let pixels: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        let mut memory = vec![0xaau8; 24 * 2];
        store_frame(&t, 2, 2, 4, &pixels, &mut memory);
        let px = |k: usize| u32::from_le_bytes(memory[k * 4..][..4].try_into().unwrap());
        assert_eq!(px(0), 0x0401_0203);
        assert_eq!(px(1), 0x0805_0607);
        assert_eq!(px(2), 0xaaaa_aaaa);
        assert_eq!(px(4), 0x0c09_0a0b);
        assert_eq!(px(5), 0x100d_0e0f);
        assert_eq!(px(6), 0xaaaa_aaaa); // the second surface row is untouched
    }

    #[test]
    fn no_alpha_is_opaque_and_rgb_frames_too() {
        let t = target(32, PixelFormatId::A8R8G8B8, true, 1, 1, 4);
        let mut memory = [0u8; 4];
        store_frame(&t, 1, 1, 4, &[9, 8, 7, 0], &mut memory);
        assert_eq!(u32::from_le_bytes(memory), 0xff09_0807);
        let t = target(32, PixelFormatId::A8R8G8B8, false, 1, 1, 4);
        store_frame(&t, 1, 1, 3, &[9, 8, 7], &mut memory);
        assert_eq!(u32::from_le_bytes(memory), 0xff09_0807);
    }

    #[test]
    fn a_16_bit_store_packs_with_the_surface_format() {
        let t = target(16, PixelFormatId::A4R4G4B4, false, 2, 1, 2 * 2 + 8);
        let mut memory = [0u8; 12];
        store_frame(&t, 2, 1, 4, &[0xff, 0x80, 0x10, 0xf0, 0, 0, 0, 0], &mut memory);
        assert_eq!(u16::from_le_bytes([memory[0], memory[1]]), 0xff81);
        assert_eq!(u16::from_le_bytes([memory[2], memory[3]]), 0);
    }
}
