//! `GESurface`'s image-file pixel loops (R4.3, tenth part): a locked surface's rows as the 3-byte pixels the BMP
//! and JPEG writers take (blue, green, red for a BMP; red, green, blue or the alpha three times for a JPEG or a
//! JPG2's alpha image), and a decoded PNG into the surface's top left. The files and the codecs are surface_file.rs's, the
//! surface's virtuals C++'s (the renderer's DX7Surface implements them); each row's conversion is here.
//!
//! A 32-bit surface is written as A8R8G8B8 whatever its format (the original's `(a << 24) | (r << 16) | ...`); a
//! 16-bit one through `GEPackColor` (`pixel::pack`). Pixels are read and written unaligned, in the machine's order.

use crate::ge::pixel::{pack, unpack_alpha, unpack_blue, unpack_green, unpack_red};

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

/// Writes pixel `x` of a row.
fn write(row: &mut [u8], depth32: bool, x: usize, value: u32) {
    if depth32 {
        let i = x * 4;
        row[i..i + 4].copy_from_slice(&value.to_ne_bytes());
    } else {
        let i = x * 2;
        row[i..i + 2].copy_from_slice(&(value as u16).to_ne_bytes());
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

/// `LoadPNG`'s store: the decoded picture (`width` x `height`, blue, green, red, alpha a pixel, top row first) into
/// the locked surface's top left (`depth` 32, else 16 bits; `no_alpha`: opaque).
#[allow(clippy::too_many_arguments)]
pub fn store_png(
    format: crate::gestate::PixelFormatId,
    depth: u32,
    no_alpha: bool,
    src: &[u8],
    width: u32,
    height: u32,
    memory: &mut [u8],
    bytes_per_row: u32,
) {
    let depth32 = depth == 32;
    let mut s = 0usize;
    for y in 0..height as usize {
        let row = &mut memory[y * bytes_per_row as usize..];
        for x in 0..width as usize {
            let (b, g, r) = (u32::from(src[s]), u32::from(src[s + 1]), u32::from(src[s + 2]));
            let a = if no_alpha { 0xff } else { u32::from(src[s + 3]) };
            let v = if depth32 { (a << 24) | (r << 16) | (g << 8) | b } else { pack(format, r, g, b, a) };
            write(row, depth32, x, v);
            s += 4;
        }
    }
}

#[cfg(test)]
#[path = "surface_px_tests.rs"]
mod tests;
