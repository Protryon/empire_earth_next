//! `GESurface`'s image files: the PNG a surface is loaded from (the mouse pointers), the BMP or JPEG a screenshot is
//! saved as, and a PNG's size. The rows are `ge`'s (`surface_px.rs`), the PNG decoder `ee_base`'s (`png.rs`).
//!
//! A file is an `ee_base::fs::GameFile` (behind [`SurfFile`]) and a surface a locked DX7 surface (behind
//! [`SurfTarget`]). Every byte goes through the file's own reads and writes: the original's C stream calls
//! (`fopen`, `fseek`, `fread`, `fwrite`, `_getw`/`_putw`) served only the JPEG readers and the JPG2 format, which
//! nothing reads or writes any more (2026-12-16). A JPEG is written by the `jpeg-encoder` crate at quality 80.

use crate::ge::surface_px::{row_out, store_png, RowOrder};

use ee_base::png::png_to_picture;

/// `kErrorFailed`: the status of a refused file or image.
const FAILED: i32 = 9;
const K_FILE_ACCESS_READ: u32 = 1;
const K_FILE_ACCESS_WRITE: u32 = 2;

/// A file operation's outcome: the file system's status code on failure.
pub type FileResult<T = ()> = Result<T, i32>;

#[cfg_attr(test, allow(dead_code))]
fn status(result: i32) -> FileResult {
    if result == 0 {
        Ok(())
    } else {
        Err(result)
    }
}

/// The format a screenshot is saved in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenshotFormat {
    /// A bottom-up 24-bit BMP.
    Bmp,
    /// A quality-80 JPEG.
    Jpeg,
}

/// The surface an image is loaded into or saved from.
pub(crate) trait SurfTarget {
    fn format(&self) -> crate::gestate::PixelFormatId;
    fn pixel_depth(&self) -> u32;
    fn pixel_width(&self) -> u32;
    fn pixel_height(&self) -> u32;
    fn no_alpha(&self) -> bool;
    /// Locks the surface and lends `access` its memory (`pixel_height` rows) and its bytes per row, both as the lock
    /// set them (a surface's memory and pitch are known only while it is locked); the lock's status when
    /// it fails (and `access` is not called), else the unlock's.
    fn with_pixels(&mut self, access: &mut dyn FnMut(&mut [u8], u32)) -> FileResult;
}

/// The file an image is read from or written to.
pub(crate) trait SurfFile {
    fn is_open(&self) -> bool;
    fn access(&self) -> u32;
    fn open(&mut self, access: u32) -> FileResult;
    fn close(&mut self) -> FileResult;
    /// From the file's start (`kFileOriginBegin`).
    fn set_position(&mut self, offset: i32, extend: bool) -> FileResult;
    fn write(&mut self, data: &[u8]) -> FileResult;
    /// Into `out`: the count read.
    fn read(&mut self, out: &mut [u8]) -> FileResult<u32>;
    fn length(&self) -> FileResult<u32>;
}

/// A DX7 surface with the GX its lock calls.
#[cfg(not(test))]
struct GxSurfaceTarget<'a, G: crate::dx7::api::Gx> {
    surface: &'a mut crate::dx7::surfobj::EeDx7Surface,
    gx: &'a mut G,
}

#[cfg(not(test))]
impl<G: crate::dx7::api::Gx> SurfTarget for GxSurfaceTarget<'_, G> {
    fn format(&self) -> crate::gestate::PixelFormatId {
        self.surface.desc.mPixelFormat
    }
    fn pixel_depth(&self) -> u32 {
        self.surface.desc.mPixelDepth
    }
    fn pixel_width(&self) -> u32 {
        self.surface.desc.mWidth
    }
    fn pixel_height(&self) -> u32 {
        self.surface.desc.mHeight
    }
    fn no_alpha(&self) -> bool {
        self.surface.desc.mNoAlpha
    }
    fn with_pixels(&mut self, access: &mut dyn FnMut(&mut [u8], u32)) -> FileResult {
        use crate::dx7::gx::RawHost;
        status(self.surface.lock(self.gx, &mut RawHost))?;
        let pitch = self.surface.bytes_per_row;
        let bytes = self.surface.locked_bytes();
        if !bytes.is_empty() {
            access(bytes, pitch);
        }
        status(self.surface.unlock(self.gx, &mut RawHost))
    }
}

#[cfg(not(test))]
impl SurfFile for ee_base::fs::GameFile {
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
    fn set_position(&mut self, offset: i32, extend: bool) -> FileResult {
        const K_FILE_ORIGIN_BEGIN: u32 = 0;
        self.as_file_mut().set_position(offset, K_FILE_ORIGIN_BEGIN, extend).map_err(ee_base::fs::Error::code)
    }
    fn write(&mut self, data: &[u8]) -> FileResult {
        self.as_file_mut().write(data).map(drop).map_err(ee_base::fs::Error::code)
    }
    fn read(&mut self, out: &mut [u8]) -> FileResult<u32> {
        self.as_file_mut().read(out).map(|n| n as u32).map_err(ee_base::fs::Error::code)
    }
    fn length(&self) -> FileResult<u32> {
        self.as_file().length().map_err(ee_base::fs::Error::code)
    }
}

/// The surface's depth as its rows hold it: 32, or 16 for any other.
fn depth_of(surface: &dyn SurfTarget) -> u32 {
    if surface.pixel_depth() == 32 {
        32
    } else {
        16
    }
}

/// The BMP rows' size: `width * 3 + width % 4` (the original's padding).
fn row_size(width: u32) -> u32 {
    width.wrapping_mul(3).wrapping_add(width % 4)
}

/// Runs `write` on a file open for writing: one that is open must be open for writing (and stays open), a closed
/// one is opened and closed again (the close's status then the result's, as the original's).
fn writing(file: &mut dyn SurfFile, write: impl FnOnce(&mut dyn SurfFile) -> FileResult) -> FileResult {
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

/// The surface's rows, top first, each as three bytes a pixel in `order` (`row_size` bytes with the padding); the
/// lock's status when it fails.
fn rows_out(surface: &mut dyn SurfTarget, order: RowOrder) -> Result<Vec<Vec<u8>>, i32> {
    let format = surface.format();
    let width = surface.pixel_width();
    let height = surface.pixel_height();
    let depth = depth_of(surface);
    let row_bytes = width as usize * (depth / 8) as usize;
    let mut rows = Vec::with_capacity(height as usize);
    surface.with_pixels(&mut |memory, bytes_per_row| {
        let pitch = (bytes_per_row / (depth / 8) * (depth / 8)) as usize;
        for y in 0..height as usize {
            let mut buffer = vec![0u8; row_size(width) as usize];
            row_out(format, depth, &memory[y * pitch..][..row_bytes], width, order, &mut buffer);
            rows.push(buffer);
        }
    })?;
    Ok(rows)
}

/// `SaveAsBMP`: a bottom-up 24-bit BMP and two trailing bytes after the pixels.
fn save_bmp(surface: &mut dyn SurfTarget, file: &mut dyn SurfFile) -> FileResult {
    let width = surface.pixel_width();
    let height = surface.pixel_height();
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
        for row in rows_out(surface, RowOrder::Bgr)?.iter().rev() {
            let _ = file.write(row);
        }
        file.write(&[0, 0])
    })
}

/// `SaveAsJPG`: a quality-80 JPEG of the surface (black when it does not lock). An empty image or one with a side
/// over 65,535 fails (libjpeg's error manager ended the process).
fn save_jpg(surface: &mut dyn SurfTarget, file: &mut dyn SurfFile) -> FileResult {
    let width = surface.pixel_width();
    let height = surface.pixel_height();
    let w3 = width as usize * 3;
    let data: Vec<u8> = match rows_out(surface, RowOrder::Rgb) {
        Ok(rows) => rows.iter().flat_map(|row| &row[..w3]).copied().collect(),
        Err(_) => vec![0u8; w3 * height as usize],
    };
    let (Ok(w), Ok(h)) = (u16::try_from(width), u16::try_from(height)) else {
        return Err(FAILED);
    };
    let mut bytes = Vec::new();
    jpeg_encoder::Encoder::new(&mut bytes, 80).encode(&data, w, h, jpeg_encoder::ColorType::Rgb).map_err(|_| FAILED)?;
    writing(file, |file| file.write(&bytes))
}

/// A whole file's bytes from its start: an open file must be open for reading (and stays open), a closed one is
/// opened and closed again.
fn read_whole(file: &mut dyn SurfFile) -> FileResult<Vec<u8>> {
    let was_open = file.is_open();
    if was_open {
        if file.access() != K_FILE_ACCESS_READ {
            return Err(FAILED);
        }
        file.set_position(0, true)?;
    } else {
        file.open(K_FILE_ACCESS_READ)?;
    }
    let read = |file: &mut dyn SurfFile| -> FileResult<Vec<u8>> {
        let length = file.length()?;
        let mut data = vec![0u8; length as usize];
        if length != 0 && file.read(&mut data)? != length {
            return Err(FAILED);
        }
        Ok(data)
    };
    let data = read(file);
    if !was_open {
        let close = file.close();
        if data.is_ok() {
            close?;
        }
    }
    data
}

/// A PNG file decoded (B, G, R, A per pixel, top row first).
fn decode_png(file: &mut dyn SurfFile) -> FileResult<ee_base::png::Picture> {
    png_to_picture(&read_whole(file)?).map_err(|_| FAILED)
}

/// `LoadPNG`: the picture into the surface's top left corner (its alpha, or 0xff without one or when the surface has
/// no alpha), packed to the surface's format; a picture larger than the surface is refused.
pub(crate) fn load_png(surface: &mut dyn SurfTarget, file: &mut dyn SurfFile) -> FileResult {
    let format = surface.format();
    let no_alpha = surface.no_alpha();
    let picture = decode_png(file)?;
    let (width, height) = (picture.width, picture.height);
    if width > surface.pixel_width() || height > surface.pixel_height() {
        return Err(FAILED);
    }
    let depth = depth_of(surface);
    surface.with_pixels(&mut |memory, bytes_per_row| {
        let total = height as usize * bytes_per_row as usize;
        if total > 0 {
            store_png(format, depth, no_alpha, &picture.bgra, width, height, &mut memory[..total], bytes_per_row);
        }
    })
}

/// `GESurface::Save(file, type)` of a screenshot.
pub(crate) fn save_surface(
    surface: &mut dyn SurfTarget,
    file: &mut dyn SurfFile,
    format: ScreenshotFormat,
) -> FileResult {
    match format {
        ScreenshotFormat::Bmp => save_bmp(surface, file),
        ScreenshotFormat::Jpeg => save_jpg(surface, file),
    }
}

/// A PNG's width and height (the file read whole from its start).
pub(crate) fn png_size(file: &mut dyn SurfFile) -> FileResult<[u32; 2]> {
    decode_png(file).map(|p| [p.width, p.height])
}

/// Loads a PNG into the surface (`GESurface::Load(file, kImageFilePNG)`), locking it on `gx`.
#[cfg(not(test))]
pub fn load_surface_png<G: crate::dx7::api::Gx>(
    gx: &mut G,
    surface: &mut crate::dx7::surfobj::EeDx7Surface,
    file: &mut ee_base::fs::GameFile,
) -> FileResult {
    load_png(&mut GxSurfaceTarget { surface, gx }, file)
}

/// Saves the captured frame as a screenshot, locking the surface on `gx`.
#[cfg(not(test))]
pub fn save_screenshot<G: crate::dx7::api::Gx>(
    gx: &mut G,
    surface: &mut crate::dx7::surfobj::EeDx7Surface,
    file: &mut ee_base::fs::GameFile,
    format: ScreenshotFormat,
) -> FileResult {
    save_surface(&mut GxSurfaceTarget { surface, gx }, file, format)
}

/// A PNG cursor's width and height.
#[cfg(not(test))]
pub fn png_dimensions(file: &mut ee_base::fs::GameFile) -> FileResult<[u32; 2]> {
    png_size(file)
}

#[cfg(test)]
#[path = "surface_file_tests.rs"]
mod tests;
