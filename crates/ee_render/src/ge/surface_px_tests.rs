//! `surface_px.rs`'s tests: each loop against the original's formulas on 32-bit and 16-bit surfaces (the scratch
//! golden over the unmodified GESurface.cpp ran the whole codecs through libjpeg, gone since; these pin the rows).

use super::*;

use crate::gestate::PixelFormatId::{A8R8G8B8, R5G6B5};

fn bytes_u32(px: &[u32]) -> Vec<u8> {
    px.iter().flat_map(|v| v.to_ne_bytes()).collect()
}
fn bytes_u16(px: &[u16]) -> Vec<u8> {
    px.iter().flat_map(|v| v.to_ne_bytes()).collect()
}
#[test]
fn a_row_out_in_each_order() {
    let row32 = bytes_u32(&[0x8011_2233, 0xff44_5566]);
    let mut out = [0u8; 6];
    row_out(A8R8G8B8, 32, &row32, 2, RowOrder::Bgr, &mut out);
    assert_eq!(out, [0x33, 0x22, 0x11, 0x66, 0x55, 0x44]);
    row_out(A8R8G8B8, 32, &row32, 2, RowOrder::Rgb, &mut out);
    assert_eq!(out, [0x11, 0x22, 0x33, 0x44, 0x55, 0x66]);
    row_out(A8R8G8B8, 32, &row32, 2, RowOrder::Alpha, &mut out);
    assert_eq!(out, [0x80, 0x80, 0x80, 0xff, 0xff, 0xff]);
    let row16 = bytes_u16(&[0xf81f]);
    let mut out = [0u8; 3];
    row_out(R5G6B5, 16, &row16, 1, RowOrder::Rgb, &mut out);
    let p = u32::from(0xf81fu16);
    assert_eq!(out, [unpack_red(R5G6B5, p), unpack_green(R5G6B5, p), unpack_blue(R5G6B5, p)]);
    assert_eq!(out[1], 0);
}
