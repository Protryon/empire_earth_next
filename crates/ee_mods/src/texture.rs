//! The original game's textures, `.sst` and `.tga` (docs/MODEL_FORMATS.md 3, tools/eemodel/sst.py), as PNG files.

use ee_base::png::{frame_to_png, Failure, PngFrame};

/// The most frames a texture can have: a claim in the file, not yet read.
const MAX_FRAMES: u32 = 4096;

fn take<'a>(data: &mut &'a [u8], size: usize) -> Result<&'a [u8], String> {
    let (taken, rest) = data.split_at_checked(size).ok_or("the file ends early")?;
    *data = rest;
    Ok(taken)
}

fn u16_at(bytes: &[u8], at: usize) -> usize {
    usize::from(bytes[at]) | usize::from(bytes[at + 1]) << 8
}

/// An uncompressed 24 or 32-bit Targa picture, the only kind the original reads; `data` goes on after it.
fn targa(data: &mut &[u8]) -> Result<PngFrame, String> {
    let header = take(data, 18)?;
    let (kind, depth, order) = (header[2], header[16], header[17]);
    if kind != 2 || !matches!(depth, 24 | 32) {
        return Err(format!("a Targa of type {kind} with {depth} bits: only uncompressed 24 and 32 bits are read"));
    }
    let (width, height, channels) = (u16_at(header, 12), u16_at(header, 14), usize::from(depth / 8));
    if width == 0 || height == 0 {
        return Err("a picture without a size".to_string());
    }
    take(data, usize::from(header[0]))?;
    let source = take(data, width * height * channels)?;
    let mut pixels = Vec::with_capacity(source.len());
    for y in 0..height {
        let row = if order & 0x20 == 0 { height - 1 - y } else { y };
        let row = &source[row * width * channels..][..width * channels];
        for x in 0..width {
            let column = if order & 0x10 == 0 { x } else { width - 1 - x };
            let pixel = &row[column * channels..][..channels];
            pixels.extend([pixel[2], pixel[1], pixel[0]]);
            pixels.extend(&pixel[3..]);
        }
    }
    Ok(PngFrame { width: width as u32, height: height as u32, channels: channels as u32, pixels })
}

fn png(frame: &PngFrame, surface: Option<(u32, u32)>) -> Result<Vec<u8>, String> {
    frame_to_png(frame, surface).map_err(|Failure(why)| String::from_utf8_lossy(&why).into_owned())
}

/// A `.tga` file as a PNG file.
pub fn tga_to_png(mut data: &[u8]) -> Result<Vec<u8>, String> {
    png(&targa(&mut data)?, None)
}

/// A `.sst` file as PNG files, one for each frame.
pub fn sst_to_png(mut data: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    let header = take(&mut data, 14)?;
    let word = |at: usize| u32::from_le_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]);
    let (count, surface) = (word(2), (word(6), word(10)));
    if !(1..=MAX_FRAMES).contains(&count) {
        return Err(format!("a texture of {count} frames"));
    }
    let mut files = Vec::new();
    for i in 0..count {
        let kind = take(&mut data, 1)?[0];
        if kind != 0 {
            return Err(format!("a frame of type {kind}: only Targa frames are read"));
        }
        let frame = targa(&mut data)?;
        files.push(png(&frame, Some(surface).filter(|&s| i == 0 && s != (frame.width, frame.height)))?);
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::png::png_to_texture;

    /// A 2 x 2 Targa, its rows and columns in the order of `order`: blue 0 to 3 from the top left.
    fn picture(channels: u8, order: u8) -> Vec<u8> {
        let mut out = vec![1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 2, 0, channels * 8, order, b'i'];
        for y in 0..2 {
            for x in 0..2 {
                let y = if order & 0x20 == 0 { 1 - y } else { y };
                let x = if order & 0x10 == 0 { x } else { 1 - x };
                out.extend(&[y * 2 + x, 10, 20, 128][..channels.into()]);
            }
        }
        out
    }

    #[test]
    fn a_picture_is_read_in_its_order_of_rows_and_columns() {
        for (channels, order) in [(3, 0), (3, 0x20), (4, 0x18), (4, 0x38)] {
            let read = png_to_texture(&[&tga_to_png(&picture(channels, order)).unwrap()]).unwrap();
            let want: Vec<u8> = (0..4).flat_map(|b| [20, 10, b, 128][..channels.into()].to_vec()).collect();
            assert_eq!((read.width, read.height, &read.frames[0].pixels), (2, 2, &want), "{channels} {order:x}");
        }
    }

    #[test]
    fn a_texture_gives_a_file_for_each_frame_and_keeps_its_size() {
        let mut file = vec![0, 1, 2, 0, 0, 0, 8, 0, 0, 0, 4, 0, 0, 0];
        for channels in [3, 4] {
            file.push(0);
            file.extend(picture(channels, 0));
        }
        let files = sst_to_png(&file).unwrap();
        let read = png_to_texture(&files.iter().map(Vec::as_slice).collect::<Vec<_>>()).unwrap();
        assert_eq!((read.width, read.height, read.frames.len(), read.frames[1].channels), (8, 4, 2, 4));
        for end in 0..file.len() {
            assert!(sst_to_png(&file[..end]).is_err(), "cut at {end}");
        }
        file[14] = 1;
        assert_eq!(sst_to_png(&file).unwrap_err(), "a frame of type 1: only Targa frames are read");
    }
}
