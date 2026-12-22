//! The colour packing of the GE vertex arrays (`GEVertexArray` type 1, `GXVERTEX_STD_COLOR`'s ARGB word) and
//! `UMFloatToLong`, which the renderer's colour, effect and DirectX 7 paths still use. The arrays themselves went
//! with their last users (the effect batches and built models keep their own vertices).

/// `UMFloatToLong`: round to nearest, ties to even (x87 `fistp` / `lrintf` in the default mode). An unrepresentable
/// value gives the x87 "integer indefinite", `i32::MIN` (x86-64 `lrintf` too; only garbage colours reach this).
#[inline]
pub fn round_to_int(value: f32) -> i32 {
    let rounded = ee_base::math::um::rint(value);
    if (-2_147_483_648.0..2_147_483_648.0).contains(&rounded) {
        rounded as i32
    } else {
        i32::MIN
    }
}

/// A 0..1 colour component as its byte value, times 255 [`round_to_int`] (unclamped).
#[inline]
pub fn unit_to_byte(value: f32) -> i32 {
    round_to_int(value * 255.0)
}

/// `GXRGBA(r, g, b, a)` (red, green, blue, then alpha) on [`round_to_int`] values: unclamped, each component shifted into place and wrapped to 32
/// bits exactly as the C++ macro's `unsigned long` arithmetic did (components above 255 bleed into the next byte).
#[inline]
pub const fn pack_argb(rgb: [i32; 3], a: i32) -> u32 {
    ((a as u32) << 24) | pack_rgb(rgb)
}

/// `GXRGB_MAKE(r, g, b)`: as [`pack_argb`], with no alpha.
#[inline]
pub const fn pack_rgb([r, g, b]: [i32; 3]) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// A packed colour with its red, green and blue replaced (unclamped: [`pack_rgb`]'s overflow reaches the alpha byte).
#[inline]
pub const fn with_rgb(color: u32, rgb: [i32; 3]) -> u32 {
    (color & 0xff00_0000) | pack_rgb(rgb)
}

/// A packed colour with its alpha byte replaced, keeping the 24 bits below it.
#[inline]
pub const fn with_alpha(color: u32, a: i32) -> u32 {
    ((a as u32) << 24) | (color & 0x00ff_ffff)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Golden values: printed by a scratch C++ generator (not checked in): `lrintf` and the GX.h macros on these inputs,
    // compiled with clang-cl -O1, the same evaluation as the shipped C++.
    #[test]
    fn round_to_int_rounds_ties_to_even_like_lrintf() {
        for (input, expected) in [
            (0.0f32, 0),
            (0.5, 0),
            (1.5, 2),
            (2.5, 2),
            (-0.5, 0),
            (-1.5, -2),
            (-2.5, -2),
            (254.5, 254),
            (255.0, 255),
            (127.49999, 127),
            (1_048_576.5, 1_048_576),
            (2_147_483_500.0, 2_147_483_520),
        ] {
            assert_eq!(round_to_int(input), expected, "{input}");
        }
    }

    #[test]
    fn round_to_int_out_of_range_is_x87_indefinite() {
        assert_eq!(round_to_int(3e20), i32::MIN);
        assert_eq!(round_to_int(-3e20), i32::MIN);
        assert_eq!(round_to_int(f32::NAN), i32::MIN);
    }

    #[test]
    fn color_packing_goldens() {
        assert_eq!(pack_argb([255, 0, 128], 64), 0x40ff_0080);
        assert_eq!(pack_argb([300, 256, 0], 255), 0xff00_0000 | (300 << 16) | (256 << 8));
        assert_eq!(pack_argb([-1, 0, 0], 255), 0xffff_0000);
        assert_eq!(pack_rgb([12, 34, 56]), 0x000c_2238);
        assert_eq!(pack_rgb([256, 0, 0]), 0x0100_0000);
    }

    #[test]
    fn a_colour_write_keeps_the_alpha_and_an_opacity_write_the_colour() {
        // the coloured vertex array's SetColor and SetOpacity: unclamped, in the same wrap
        let color = pack_argb([1.0f32, 0.5, 0.25].map(unit_to_byte), unit_to_byte(0.5));
        assert_eq!(color, 0x80ff_8040, "lrintf(127.5) = 128, lrintf(63.75) = 64");
        let red = with_rgb(color, [2.0f32, 0.0, 0.0].map(unit_to_byte));
        assert_eq!(red, 0x8000_0000 | (510u32 << 16));
        assert_eq!(with_alpha(red, unit_to_byte(0.0)), 0x00fe_0000, "the opacity write keeps only the low 24 bits");
    }
}
