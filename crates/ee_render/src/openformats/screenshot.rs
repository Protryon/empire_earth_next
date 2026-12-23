//! A frame's picture saved as a screenshot: a 24-bit BMP or a JPEG (the `jpeg-encoder` crate, quality 80). A file is an
//! `ee_base::fs::GameFile` (behind [`ScreenshotFile`]).

use crate::renderer::settings::FrameImage;

/// `kErrorFailed`: the status of a refused file or image.
const FAILED: i32 = 9;
const K_FILE_ACCESS_WRITE: u32 = 2;

/// A file operation's outcome: the file system's status code on failure.
pub type FileResult<T = ()> = Result<T, i32>;

/// The format a screenshot is saved in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenshotFormat {
    /// A bottom-up 24-bit BMP.
    Bmp,
    /// A quality-80 JPEG.
    Jpeg,
}

/// The file an image is written to.
pub trait ScreenshotFile {
    fn is_open(&self) -> bool;
    fn access(&self) -> u32;
    fn open(&mut self, access: u32) -> FileResult;
    fn close(&mut self) -> FileResult;
    fn write(&mut self, data: &[u8]) -> FileResult;
}

impl ScreenshotFile for ee_base::fs::GameFile {
    fn is_open(&self) -> bool {
        ee_base::fs::GameFile::is_open(self)
    }
    fn access(&self) -> u32 {
        self.as_file().as_spec().file_access
    }
    fn open(&mut self, access: u32) -> FileResult {
        self.as_file_mut().open(access).map_err(ee_base::fs::Error::code)
    }
    fn close(&mut self) -> FileResult {
        self.as_file_mut().close().map_err(ee_base::fs::Error::code)
    }
    fn write(&mut self, data: &[u8]) -> FileResult {
        self.as_file_mut().write(data).map(drop).map_err(ee_base::fs::Error::code)
    }
}

/// The BMP rows' size: `width * 3 + width % 4` (the original's padding).
fn row_size(width: u32) -> u32 {
    width.wrapping_mul(3).wrapping_add(width % 4)
}

/// Runs `write` on a file open for writing: one that is open must be open for writing (and stays open), a closed
/// one is opened and closed again (the close's status then the result's, as the original's).
fn writing(file: &mut dyn ScreenshotFile, write: impl FnOnce(&mut dyn ScreenshotFile) -> FileResult) -> FileResult {
    if file.is_open() {
        if file.access() != K_FILE_ACCESS_WRITE {
            return Err(FAILED);
        }
        return write(file);
    }
    file.open(K_FILE_ACCESS_WRITE)?;
    let result = write(file);
    let close = file.close();
    result.and(close)
}

/// The picture's rows, top first, as blue, green, red, alpha.
fn rows(picture: &FrameImage) -> impl DoubleEndedIterator<Item = &[[u8; 4]]> {
    let pixels = picture.bgra.as_chunks::<4>().0;
    (0..picture.height as usize).map(move |y| &pixels[y * picture.width as usize..][..picture.width as usize])
}

/// A bottom-up 24-bit BMP and two trailing bytes after the pixels.
fn save_bmp(picture: &FrameImage, file: &mut dyn ScreenshotFile) -> FileResult {
    let FrameImage { width, height, .. } = *picture;
    writing(file, |file| {
        let size = row_size(width);
        let mut header = Vec::with_capacity(14 + 40);
        header.extend_from_slice(&0x4d42u16.to_le_bytes());
        header.extend_from_slice(&size.wrapping_mul(height).wrapping_add(14 + 40 + 2).to_le_bytes());
        header.extend_from_slice(&[0, 0, 0, 0]);
        header.extend_from_slice(&54u32.to_le_bytes());
        file.write(&header)?;
        let mut info = Vec::with_capacity(40);
        for v in [40u32, width, height] {
            info.extend_from_slice(&v.to_le_bytes());
        }
        info.extend_from_slice(&1u16.to_le_bytes());
        info.extend_from_slice(&24u16.to_le_bytes());
        for v in [0u32, 0, 2834, 2834, 0, 0] {
            info.extend_from_slice(&v.to_le_bytes());
        }
        file.write(&info)?;
        // bottom row first, each as blue, green, red (a row's write status is not asked, as the original's)
        for row in rows(picture).rev() {
            let mut out: Vec<u8> = row.iter().flat_map(|&[blue, green, red, _]| [blue, green, red]).collect();
            out.resize(size as usize, 0);
            let _ = file.write(&out);
        }
        file.write(&[0, 0])
    })
}

/// A quality-80 JPEG. An empty picture or one with a side over 65,535 fails.
fn save_jpg(picture: &FrameImage, file: &mut dyn ScreenshotFile) -> FileResult {
    let data: Vec<u8> = rows(picture).flatten().flat_map(|&[blue, green, red, _]| [red, green, blue]).collect();
    let (Ok(w), Ok(h)) = (u16::try_from(picture.width), u16::try_from(picture.height)) else {
        return Err(FAILED);
    };
    let mut bytes = Vec::new();
    jpeg_encoder::Encoder::new(&mut bytes, 80).encode(&data, w, h, jpeg_encoder::ColorType::Rgb).map_err(|_| FAILED)?;
    writing(file, |file| file.write(&bytes))
}

/// Saves `picture` in `file` (opened and closed here unless it is open for writing).
pub fn save_screenshot(picture: &FrameImage, file: &mut dyn ScreenshotFile, format: ScreenshotFormat) -> FileResult {
    match format {
        ScreenshotFormat::Bmp => save_bmp(picture, file),
        ScreenshotFormat::Jpeg => save_jpg(picture, file),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::jpeg;

    /// A picture of 0xRRGGBB pixels.
    fn picture(width: u32, height: u32, pixels: &[u32]) -> FrameImage {
        FrameImage { width, height, bgra: pixels.iter().flat_map(|p| (p | 0xff00_0000).to_le_bytes()).collect() }
    }

    #[derive(Default)]
    struct File {
        open: bool,
        access: u32,
        opens: u32,
        closes: u32,
        written: Vec<u8>,
    }

    impl ScreenshotFile for File {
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
        let picture = picture(2, 2, &[0x10_2030, 0x40_5060, 0x70_8090, 0xa0_b0c0]);
        let mut file = File::default();
        assert_eq!(save_screenshot(&picture, &mut file, ScreenshotFormat::Bmp), Ok(()));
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
    fn a_file_open_for_reading_is_refused() {
        const K_FILE_ACCESS_READ: u32 = 1;
        for format in [ScreenshotFormat::Bmp, ScreenshotFormat::Jpeg] {
            let mut file = File { open: true, access: K_FILE_ACCESS_READ, ..File::default() };
            assert_eq!(save_screenshot(&picture(2, 1, &[0, 0]), &mut file, format), Err(FAILED));
            assert!(file.written.is_empty());
        }
    }

    #[test]
    fn a_jpeg_keeps_the_colours() {
        let mut file = File::default();
        let red = picture(8, 8, &[0xf8_0408; 64]);
        assert_eq!(save_screenshot(&red, &mut file, ScreenshotFormat::Jpeg), Ok(()));
        assert_eq!((file.opens, file.closes), (1, 1));
        let picture = jpeg::decode(&mut jpeg::SliceInput { data: &file.written, pos: 0 }).unwrap();
        assert_eq!((picture.width, picture.height, picture.comps), (8, 8, 3));
        // every pixel within the encoding's error
        for rgb in picture.rows.as_chunks::<3>().0 {
            assert!(rgb.iter().zip([0xf8u8, 4, 8]).all(|(&got, want)| got.abs_diff(want) <= 8), "{rgb:?}");
        }
    }

    #[test]
    fn an_empty_picture_saves_no_jpeg_and_fails() {
        let mut file = File::default();
        assert_eq!(save_screenshot(&picture(0, 2, &[]), &mut file, ScreenshotFormat::Jpeg), Err(FAILED));
        assert!(file.written.is_empty());
    }
}
