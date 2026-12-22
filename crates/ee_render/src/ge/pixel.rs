//! The engine's pixel formats ('Graphics Engine.cpp': `GEPackColor`, `GEUnpackRed`..`GEUnpackAlpha` over the
//! `sPixelFormats` table).

pub use ee_data::pixel::{
    pack_channels, pack_float, unpack_alpha, unpack_blue, unpack_green, unpack_red, PixelFormat, PixelFormatId,
    PIXEL_FORMATS,
};

/// `GEPackColor(format, red, green, blue, alpha)`: 8-bit channels into a pixel of the format (the C++ ors alpha, blue,
/// green, red in that order; the or is commutative).
pub fn pack(format: PixelFormatId, red: u32, green: u32, blue: u32, alpha: u32) -> u32 {
    pack_channels(format, [red, green, blue, alpha])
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
}
