//! Pixel format bit-field layouts and pure channel packing/unpacking (`sPixelFormats` / `GEPackColor` /
//! `GEUnpackRed`..`GEUnpackAlpha`), shared by the minimap, data media helpers, and renderer.

use ee_base::math::um::lrintf;

/// `GESurface`'s pixel formats (`kPixelFormat...`), shared by the renderer's surfaces (`ee_render::gestate`
/// re-exports it) and the colour packing below, which knows the first eight.
/// The variants are the original's names without the prefix.
#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PixelFormatId {
    /// DX7Screen gPixelFormats[0] RGB|ALPHAPIXELS 32: 00ff0000/0000ff00/000000ff/ff000000 (provisional name)
    #[default]
    A8R8G8B8 = 0,
    /// DX7Screen gPixelFormats[1] RGB 32: 00ff0000/0000ff00/000000ff (provisional name)
    X8R8G8B8 = 1,
    /// DX7Screen gPixelFormats[2] RGB|ALPHAPIXELS 16: 0f00/00f0/000f/f000 (provisional name)
    A4R4G4B4 = 2,
    /// DX7Screen gPixelFormats[3] RGB|ALPHAPIXELS 16: 7c00/03e0/001f/8000 (provisional name)
    A1R5G5B5 = 3,
    /// DX7Screen gPixelFormats[4] RGB|ALPHAPIXELS 16: f800/07c0/003e/0001 (provisional name)
    R5G5B5A1 = 4,
    /// DX7Screen gPixelFormats[5] RGB 16: 7c00/03e0/001f (provisional name)
    X1R5G5B5 = 5,
    /// DX7Screen gPixelFormats[6] RGB 16: f800/07c0/003e (provisional name)
    R5G5B5X1 = 6,
    /// DX7Screen gPixelFormats[7] RGB 16: f800/07e0/001f (provisional name)
    R5G6B5 = 7,
    /// DX7Screen gPixelFormats[8] FOURCC DXT1 (provisional name)
    Dxt1 = 8,
    /// DX7Screen gPixelFormats[9] ZBUFFER 32 (provisional name)
    Z32 = 9,
    /// DX7Screen gPixelFormats[10] ZBUFFER 24 (provisional name)
    Z24 = 10,
    /// DX7Screen gPixelFormats[11] ZBUFFER 16 (provisional name)
    Z16 = 11,
    /// CreateSurface type 3: tries 0xb (16), then 0xa (24), then 9 (32) (provisional name)
    ZPrefer16 = 12,
    /// CreateSurface type 3: tries 9 (32), then 0xa (24), then 0xb (16) (provisional name)
    ZPrefer32 = 13,
    /// EnumVideoModeCallback: default when no gPixelFormats entry matches the mode (provisional name)
    Unknown = 14,
}

impl PixelFormatId {
    /// Every format, by value (`ALL[n] as u32 == n`).
    pub const ALL: [Self; 15] = [
        Self::A8R8G8B8,
        Self::X8R8G8B8,
        Self::A4R4G4B4,
        Self::A1R5G5B5,
        Self::R5G5B5A1,
        Self::X1R5G5B5,
        Self::R5G5B5X1,
        Self::R5G6B5,
        Self::Dxt1,
        Self::Z32,
        Self::Z24,
        Self::Z16,
        Self::ZPrefer16,
        Self::ZPrefer32,
        Self::Unknown,
    ];

    /// The format numbered `value`, if there is one.
    pub fn from_u32(value: u32) -> Option<Self> {
        Self::ALL.get(value as usize).copied()
    }
}

/// One format: the right shift (from 8 bits) and the position of each channel (red, green, blue, alpha).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelFormat {
    pub red_shift: u32,
    pub red_position: u32,
    pub green_shift: u32,
    pub green_position: u32,
    pub blue_shift: u32,
    pub blue_position: u32,
    pub alpha_shift: u32,
    pub alpha_position: u32,
}

const fn pf(v: [u32; 8]) -> PixelFormat {
    PixelFormat {
        red_shift: v[0],
        red_position: v[1],
        green_shift: v[2],
        green_position: v[3],
        blue_shift: v[4],
        blue_position: v[5],
        alpha_shift: v[6],
        alpha_position: v[7],
    }
}

/// `sPixelFormats` (0x100d9eb8): A8R8G8B8, X8R8G8B8, A4R4G4B4, A1R5G5B5, R5G6B5 and the three 16-bit forms without
/// alpha, by `GESurface`'s format numbers (a colour format's [`PixelFormatId`] indexes it: the others panic).
pub const PIXEL_FORMATS: [PixelFormat; 8] = [
    pf([0, 16, 0, 8, 0, 0, 0, 24]),
    pf([0, 16, 0, 8, 0, 0, 8, 0]),
    pf([4, 8, 4, 4, 4, 0, 4, 12]),
    pf([3, 10, 3, 5, 3, 0, 7, 15]),
    pf([3, 11, 3, 6, 3, 1, 7, 0]),
    pf([3, 10, 3, 5, 3, 0, 8, 0]),
    pf([3, 11, 3, 6, 3, 1, 8, 0]),
    pf([3, 11, 2, 5, 3, 0, 8, 0]),
];

/// `GEPackColor(format, red, green, blue, alpha)`: 8-bit `[red, green, blue, alpha]` channels into a pixel of the
/// format.
pub fn pack_channels(format: PixelFormatId, rgba: [u32; 4]) -> u32 {
    let f = &PIXEL_FORMATS[format as usize];
    (rgba[3] >> f.alpha_shift) << f.alpha_position
        | (rgba[2] >> f.blue_shift) << f.blue_position
        | (rgba[1] >> f.green_shift) << f.green_position
        | (rgba[0] >> f.red_shift) << f.red_position
}

/// `GEPackColor(format, color, alpha)`: float channels scaled by 255 and rounded (`UMFloatToLong`) into a pixel.
pub fn pack_float(format: PixelFormatId, red: f32, green: f32, blue: f32, alpha: f32) -> u32 {
    let f = &PIXEL_FORMATS[format as usize];
    let r = lrintf(red * 255.0) as i32 as u32;
    let g = lrintf(green * 255.0) as i32 as u32;
    let b = lrintf(blue * 255.0) as i32 as u32;
    let a = lrintf(alpha * 255.0) as i32 as u32;
    (r >> f.red_shift) << f.red_position
        | (g >> f.green_shift) << f.green_position
        | (b >> f.blue_shift) << f.blue_position
        | (a >> f.alpha_shift) << f.alpha_position
}

/// `GEUnpackRed`: a pixel's red channel scaled to 8 bits.
pub fn unpack_red(format: PixelFormatId, color: u32) -> u8 {
    let f = &PIXEL_FORMATS[format as usize];
    ((color >> f.red_position) << f.red_shift) as u8
}

/// `GEUnpackGreen`.
pub fn unpack_green(format: PixelFormatId, color: u32) -> u8 {
    let f = &PIXEL_FORMATS[format as usize];
    ((color >> f.green_position) << f.green_shift) as u8
}

/// `GEUnpackBlue`.
pub fn unpack_blue(format: PixelFormatId, color: u32) -> u8 {
    let f = &PIXEL_FORMATS[format as usize];
    ((color >> f.blue_position) << f.blue_shift) as u8
}

/// `GEUnpackAlpha`.
pub fn unpack_alpha(format: PixelFormatId, color: u32) -> u8 {
    let f = &PIXEL_FORMATS[format as usize];
    ((color >> f.alpha_position) << f.alpha_shift) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_and_unpack_round_trip() {
        let p = pack_channels(PixelFormatId::A8R8G8B8, [0x12, 0x34, 0x56, 0x78]);
        assert_eq!(p, 0x7812_3456);
        assert_eq!(unpack_red(PixelFormatId::A8R8G8B8, p), 0x12);
        assert_eq!(unpack_green(PixelFormatId::A8R8G8B8, p), 0x34);
        assert_eq!(unpack_blue(PixelFormatId::A8R8G8B8, p), 0x56);
        assert_eq!(unpack_alpha(PixelFormatId::A8R8G8B8, p), 0x78);

        // R5G6B5 (format 7)
        let r565 = pack_float(PixelFormatId::R5G6B5, 1.0, 0.5, 0.0, 1.0);
        assert_eq!(r565, (31 << 11) | (32 << 5));
        assert_eq!(pack_float(PixelFormatId::A8R8G8B8, 1.0, 0.5, 0.0, 1.0), 0xff00_0000 | (255 << 16) | (128 << 8));
    }

    #[test]
    fn each_format_drops_the_bits_it_has_no_room_for() {
        assert_eq!(pack_channels(PixelFormatId::X8R8G8B8, [0x12, 0x34, 0x56, 0x78]), 0x0012_3456, "no alpha");
        assert_eq!(pack_channels(PixelFormatId::A4R4G4B4, [0xff, 0x80, 0x10, 0xf0]), 0xff81);
        assert_eq!(pack_channels(PixelFormatId::A1R5G5B5, [0xff, 0x00, 0xff, 0xff]), 0x801f | (0x1f << 10));
        assert_eq!(pack_channels(PixelFormatId::R5G6B5, [0, 0xff, 0, 0xff]), 0x3f << 5, "the green keeps six bits");
        assert_eq!(pack_channels(PixelFormatId::R5G5B5A1, [0, 0xff, 0, 0]), 0x1f << 6, "here it has only five");
    }

    #[test]
    fn a_16_bit_format_unpacks_the_high_bits() {
        let p = pack_channels(PixelFormatId::A4R4G4B4, [0xff, 0x80, 0x10, 0xf0]);
        assert_eq!(unpack_red(PixelFormatId::A4R4G4B4, p) & 0xf0, 0xf0);
        assert_eq!(unpack_green(PixelFormatId::A4R4G4B4, p) & 0xf0, 0x80);
        assert_eq!(unpack_blue(PixelFormatId::A4R4G4B4, p) & 0xf0, 0x10);
    }

    #[test]
    fn the_float_form_rounds_as_lrintf() {
        // 0.1 * 255 is slightly below 25.5
        let red = lrintf(0.1f32 * 255.0) as u32;
        assert_eq!(pack_float(PixelFormatId::A8R8G8B8, 0.1, 0.0, 0.0, 0.0), red << 16);
    }

    #[test]
    fn from_u32_is_the_value() {
        for (i, f) in PixelFormatId::ALL.iter().enumerate() {
            assert_eq!(PixelFormatId::from_u32(i as u32), Some(*f));
            assert_eq!(*f as u32, i as u32);
        }
        assert_eq!(PixelFormatId::from_u32(15), None);
    }
}
