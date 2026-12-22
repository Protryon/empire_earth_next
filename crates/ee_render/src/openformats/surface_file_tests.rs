//! `surface_file.rs`'s tests over a memory surface and a memory file.

use super::*;
use ee_base::jpeg;

struct Surface {
    format: crate::gestate::PixelFormatId,
    depth: u32,
    width: u32,
    height: u32,
    bytes_per_row: u32,
    pixels: Vec<u8>,
    lock_fails: bool,
    locks: u32,
}

impl Surface {
    fn new(width: u32, height: u32, depth: u32) -> Surface {
        let bytes_per_row = width * depth / 8 + 4;
        Surface {
            format: crate::gestate::PixelFormatId::A8R8G8B8,
            depth,
            width,
            height,
            bytes_per_row,
            pixels: vec![0; (bytes_per_row * height) as usize],
            lock_fails: false,
            locks: 0,
        }
    }

    fn at(&self, x: usize, y: usize) -> usize {
        y * self.bytes_per_row as usize + x * (self.depth / 8) as usize
    }

    fn set_pixel32(&mut self, x: usize, y: usize, value: u32) {
        let at = self.at(x, y);
        self.pixels[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn pixel32(&self, x: usize, y: usize) -> u32 {
        let at = self.at(x, y);
        u32::from_le_bytes(self.pixels[at..at + 4].try_into().unwrap())
    }
}

impl SurfTarget for Surface {
    fn format(&self) -> crate::gestate::PixelFormatId {
        self.format
    }
    fn pixel_depth(&self) -> u32 {
        self.depth
    }
    fn pixel_width(&self) -> u32 {
        self.width
    }
    fn pixel_height(&self) -> u32 {
        self.height
    }
    fn with_pixels(&mut self, access: &mut dyn FnMut(&mut [u8], u32)) -> FileResult {
        if self.lock_fails {
            return Err(FAILED);
        }
        self.locks += 1;
        access(&mut self.pixels, self.bytes_per_row);
        Ok(())
    }
}

#[derive(Default)]
struct File {
    open: bool,
    access: u32,
    opens: u32,
    closes: u32,
    written: Vec<u8>,
}

impl SurfFile for File {
    fn is_open(&self) -> bool {
        self.open
    }
    fn access(&self) -> u32 {
        self.access
    }
    fn open(&mut self, access: u32) -> FileResult {
        self.open = true;
        self.access = access;
        self.opens += 1;
        Ok(())
    }
    fn close(&mut self) -> FileResult {
        self.open = false;
        self.closes += 1;
        Ok(())
    }
    fn write(&mut self, data: &[u8]) -> FileResult {
        self.written.extend_from_slice(data);
        Ok(())
    }
}

#[test]
fn a_bmp_is_bottom_up_bgr_with_two_trailing_bytes() {
    let mut surface = Surface::new(2, 2, 32);
    surface.set_pixel32(0, 0, 0xff10_2030);
    surface.set_pixel32(1, 0, 0xff40_5060);
    surface.set_pixel32(0, 1, 0xff70_8090);
    surface.set_pixel32(1, 1, 0xffa0_b0c0);
    let mut file = File::default();
    assert_eq!(save_surface(&mut surface, &mut file, ScreenshotFormat::Bmp), Ok(()));
    let written = &file.written;
    // the headers: 'BM', the size (2 rows of 2 * 3 + 2 bytes, the headers, 2), the offset 54, 2 x 2 at 24 bits
    assert_eq!(&written[0..2], b"BM");
    assert_eq!(u32::from_le_bytes(written[2..6].try_into().unwrap()), 8 * 2 + 54 + 2);
    assert_eq!(u32::from_le_bytes(written[10..14].try_into().unwrap()), 54);
    assert_eq!(u32::from_le_bytes(written[18..22].try_into().unwrap()), 2);
    assert_eq!(u16::from_le_bytes(written[28..30].try_into().unwrap()), 24);
    // the bottom row first, blue, green, red, two bytes of padding (2 % 4)
    assert_eq!(&written[54..62], &[0x90, 0x80, 0x70, 0xc0, 0xb0, 0xa0, 0, 0]);
    assert_eq!(&written[62..70], &[0x30, 0x20, 0x10, 0x60, 0x50, 0x40, 0, 0]);
    assert_eq!(&written[70..], &[0, 0]);
    // a closed file is opened for writing and closed again
    assert_eq!((file.opens, file.closes, file.access, file.open), (1, 1, K_FILE_ACCESS_WRITE, false));
}

#[test]
fn a_bmp_refuses_a_file_open_for_reading_and_stops_at_a_failed_lock() {
    let mut surface = Surface::new(2, 2, 16);
    const K_FILE_ACCESS_READ: u32 = 1;
    let mut file = File { open: true, access: K_FILE_ACCESS_READ, ..File::default() };
    assert_eq!(save_surface(&mut surface, &mut file, ScreenshotFormat::Bmp), Err(FAILED));
    assert!(file.written.is_empty());
    // the headers are written, the pixels and the trailer are not, and the file is closed
    surface.lock_fails = true;
    let mut file = File::default();
    assert_eq!(save_surface(&mut surface, &mut file, ScreenshotFormat::Bmp), Err(FAILED));
    assert_eq!(file.written.len(), 54);
    assert_eq!(file.closes, 1);
}

fn close_to(got: u8, want: u8, tolerance: i32) -> bool {
    (i32::from(got) - i32::from(want)).abs() <= tolerance
}

#[test]
fn a_jpeg_saves_a_16_bit_surface() {
    let mut surface = Surface::new(8, 8, 16);
    // 0xf800: pure red in 5-6-5 (format 0)
    for y in 0..8 {
        for x in 0..8 {
            let at = surface.at(x, y);
            surface.pixels[at..at + 2].copy_from_slice(&0xf800u16.to_le_bytes());
        }
    }
    let mut file = File::default();
    assert_eq!(save_surface(&mut surface, &mut file, ScreenshotFormat::Jpeg), Ok(()));
    assert_eq!((file.opens, file.closes), (1, 1));
    let picture = jpeg::decode(&mut jpeg::SliceInput { data: &file.written, pos: 0 }).unwrap();
    assert_eq!((picture.width, picture.height, picture.comps), (8, 8, 3));
    // every pixel within the encoding's error of the surface's colour as its rows unpack it
    let mut want = [0u8; 3];
    row_out(surface.format, 16, &surface.pixels[..2], 1, RowOrder::Rgb, &mut want);
    assert!(want.iter().any(|&c| c > 200), "{want:?}");
    for rgb in picture.rows.as_chunks::<3>().0 {
        assert!(rgb.iter().zip(want).all(|(&got, want)| close_to(got, want, 8)), "{rgb:?} for {want:?}");
    }
}

#[test]
fn a_jpeg_of_an_unlocked_surface_is_black() {
    let mut surface = Surface { lock_fails: true, ..Surface::new(2, 3, 16) };
    let mut file = File::default();
    assert_eq!(save_surface(&mut surface, &mut file, ScreenshotFormat::Jpeg), Ok(()));
    let picture = jpeg::decode(&mut jpeg::SliceInput { data: &file.written, pos: 0 }).unwrap();
    assert_eq!((picture.width, picture.height), (2, 3));
    assert!(picture.rows.iter().all(|&v| v <= 2));
}

#[test]
fn an_empty_surface_saves_no_jpeg_and_fails() {
    let mut surface = Surface::new(0, 2, 32);
    let mut file = File::default();
    assert_eq!(save_surface(&mut surface, &mut file, ScreenshotFormat::Jpeg), Err(FAILED));
    assert!(file.written.is_empty());
}
