//! `GESurface`'s image-file pixel loops (R4.3, tenth part): a locked surface's rows as the 3-byte pixels the BMP
//! and JPEG writers take (blue, green, red for a BMP; red, green, blue or the alpha three times for a JPEG or a
//! JPG2's alpha image). The files and the codecs are surface_file.rs's, the
//! surface's virtuals C++'s (the renderer's DX7Surface implements them); each row's conversion is here.
//!
//! Pixels are read unaligned, in the machine's order.

use crate::ge::pixel::{unpack_alpha, unpack_blue, unpack_green, unpack_red};

/// The 3-byte order of `row_out`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowOrder {
    /// A BMP's: blue, green, red.
    Bgr = 0,
    /// A JPEG's: red, green, blue.
    Rgb,
    /// A JPG2's alpha image: the alpha three times.
    Alpha,
}

/// Pixel `x` of a row (32 or 16 bits), zero-extended.
fn read(row: &[u8], depth32: bool, x: usize) -> u32 {
    if depth32 {
        let i = x * 4;
        u32::from_ne_bytes([row[i], row[i + 1], row[i + 2], row[i + 3]])
    } else {
        let i = x * 2;
        u32::from(u16::from_ne_bytes([row[i], row[i + 1]]))
    }
}

/// `SaveAsBMP`'s, `SaveAsJPG`'s and `SaveAsJPG2`'s row: `width` pixels of `row` (`depth` 32, else 16 bits) as 3
/// bytes each into `out`.
pub fn row_out(
    format: crate::gestate::PixelFormatId,
    depth: u32,
    row: &[u8],
    width: u32,
    order: RowOrder,
    out: &mut [u8],
) {
    let depth32 = depth == 32;
    for x in 0..width as usize {
        let p = read(row, depth32, x);
        let o = &mut out[x * 3..x * 3 + 3];
        match order {
            RowOrder::Bgr => {
                o[2] = unpack_red(format, p);
                o[1] = unpack_green(format, p);
                o[0] = unpack_blue(format, p);
            }
            RowOrder::Rgb => {
                o[0] = unpack_red(format, p);
                o[1] = unpack_green(format, p);
                o[2] = unpack_blue(format, p);
            }
            RowOrder::Alpha => {
                let a = unpack_alpha(format, p);
                o[0] = a;
                o[1] = a;
                o[2] = a;
            }
        }
    }
}

#[cfg(test)]
#[path = "surface_px_tests.rs"]
mod tests;
