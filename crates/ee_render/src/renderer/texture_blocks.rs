//! Textures compressed ahead of time (BC7): a `.dds` file of a texture pack, which the device samples as it is, at a
//! quarter of RGBA's memory and without decoding a picture or making its MIP chain at load time. The files are made by
//! the program `texture_blocks` (tools/upscale/bc7.py) from the PNGs' levels ([`super::textures::levels`]).
//!
//! A file is a DDS with a DX10 header: one 2D texture, `BC7_UNORM`, its whole MIP chain down to 1 x 1. The header's alpha
//! mode says whether every texel of every level is fully opaque. Whoever needs pixels ([`BlockTexture::image`]) decodes
//! them: the interface, the mods' texture layers, a device without BC7.

use super::textures::{Image, TextureLoad};
use ee_base::png::{PngFrame, PngTexture};

/// One level's 4 x 4 blocks, 16 bytes each, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockLevel {
    /// The level's size in texels (its last blocks may reach past it).
    pub width: u32,
    pub height: u32,
    pub blocks: Vec<u8>,
}

/// A compressed texture: its MIP chain, the top level first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockTexture {
    pub levels: Vec<BlockLevel>,
    /// Every texel of every level is fully opaque.
    pub opaque: bool,
}

/// A texture's frames as its files hold them.
pub enum TextureFile {
    Png(PngTexture),
    Blocks(Vec<BlockTexture>),
}

impl From<PngTexture> for TextureFile {
    fn from(png: PngTexture) -> Self {
        TextureFile::Png(png)
    }
}

impl TextureFile {
    pub fn frame_count(&self) -> usize {
        match self {
            TextureFile::Png(png) => png.frames.len(),
            TextureFile::Blocks(frames) => frames.len(),
        }
    }

    /// The frames' pixels: the blocks decoded.
    pub fn into_png(self) -> PngTexture {
        let frames = match self {
            TextureFile::Png(png) => return png,
            TextureFile::Blocks(frames) => frames,
        };
        let frames: Vec<_> = frames
            .iter()
            .map(|frame| {
                let Image { width, height, rgba } = frame.image();
                PngFrame { width, height, channels: 4, pixels: rgba }
            })
            .collect();
        let (width, height) = frames.first().map_or((0, 0), |f| (f.width, f.height));
        PngTexture { width, height, frames }
    }
}

pub const BLOCK_BYTES: usize = 16;
const HEADER_BYTES: usize = 148;
/// The largest side a file may name (the devices' limit is 8192 or 16384).
const MAX_SIDE: u32 = 1 << 14;
const DXGI_BC7_UNORM: u32 = 98;
const TEXTURE_2D: u32 = 3;
const ALPHA_STRAIGHT: u32 = 1;
const ALPHA_OPAQUE: u32 = 3;

/// The levels of a whole MIP chain.
fn chain_levels(width: u32, height: u32) -> u32 {
    width.max(height).ilog2() + 1
}

fn block_bytes(width: u32, height: u32) -> usize {
    width.div_ceil(4) as usize * height.div_ceil(4) as usize * BLOCK_BYTES
}

impl BlockLevel {
    /// The level's texels.
    pub fn image(&self) -> Image {
        let (width, height) = (self.width as usize, self.height as usize);
        let mut rgba = vec![0; width * height * 4];
        let across = width.div_ceil(4);
        for (i, block) in self.blocks.as_chunks::<BLOCK_BYTES>().0.iter().enumerate() {
            let mut texels = [0; 64];
            bcdec_rs::bc7(block, &mut texels, 16);
            let (x, y) = (i % across * 4, i / across * 4);
            let columns = 4.min(width - x);
            for (row, texels) in texels.as_chunks::<16>().0.iter().enumerate().take(height - y) {
                let at = ((y + row) * width + x) * 4;
                rgba[at..at + columns * 4].copy_from_slice(&texels[..columns * 4]);
            }
        }
        Image { width: self.width, height: self.height, rgba }
    }
}

impl BlockTexture {
    /// The top level's texels.
    pub fn image(&self) -> Image {
        self.levels[0].image()
    }

    /// The levels a load draws, their blocks as they are; the texture back when its pixels are needed: for a load that ignores an
    /// alpha the blocks have, or a top level (after the dropped ones) that is not of whole blocks, which no device takes.
    pub fn loaded(mut self, load: TextureLoad) -> Result<Self, Self> {
        let last = self.levels.len() - 1;
        let top = &self.levels[last.min(load.drop_levels as usize)];
        if (load.opaque && !self.opaque) || !top.width.is_multiple_of(4) || !top.height.is_multiple_of(4) {
            return Err(self);
        }
        self.levels.drain(..last.min(load.drop_levels as usize));
        if !load.mip_maps {
            self.levels.truncate(1);
        }
        Ok(self)
    }

    /// A `.dds` file's texture; the problem of a file that is not one of ours.
    pub fn from_dds(file: &[u8]) -> Result<BlockTexture, &'static str> {
        let word = |at: usize| {
            file.get(at..at + 4)
                .and_then(|b| b.try_into().ok())
                .map(u32::from_le_bytes)
                .ok_or("the DDS header is cut off")
        };
        if !file.starts_with(b"DDS ") {
            return Err("not a DDS file");
        }
        if file.get(84..88) != Some(b"DX10")
            || word(128)? != DXGI_BC7_UNORM
            || word(132)? != TEXTURE_2D
            || word(140)? != 1
        {
            return Err("not a single BC7_UNORM picture with a DX10 header");
        }
        let (mut width, mut height, count) = (word(16)?, word(12)?, word(28)?);
        if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
            return Err("a side of 0 or more than 16384 texels");
        }
        if count != chain_levels(width, height) {
            return Err("not a whole MIP chain");
        }
        let opaque = word(144)? == ALPHA_OPAQUE;
        let mut rest = &file[HEADER_BYTES..];
        let mut levels = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let (blocks, after) = rest.split_at_checked(block_bytes(width, height)).ok_or("the levels are cut off")?;
            levels.push(BlockLevel { width, height, blocks: blocks.to_vec() });
            rest = after;
            (width, height) = ((width / 2).max(1), (height / 2).max(1));
        }
        if !rest.is_empty() {
            return Err("more bytes than its levels have");
        }
        Ok(BlockTexture { levels, opaque })
    }

    /// The texture as a `.dds` file.
    pub fn to_dds(&self) -> Vec<u8> {
        // caps, height, width, pixel format, MIP count, linear size
        const FLAGS: u32 = 0x1 | 0x2 | 0x4 | 0x1000 | 0x2_0000 | 0x8_0000;
        const FOUR_CC: u32 = 0x4;
        // texture, complex, MIP chain
        const CAPS: u32 = 0x1000 | 0x8 | 0x40_0000;
        let top = &self.levels[0];
        let mut header = [0u8; HEADER_BYTES];
        header[..4].copy_from_slice(b"DDS ");
        header[84..88].copy_from_slice(b"DX10");
        let alpha = if self.opaque { ALPHA_OPAQUE } else { ALPHA_STRAIGHT };
        for (at, value) in [
            (4, 124),
            (8, FLAGS),
            (12, top.height),
            (16, top.width),
            (20, top.blocks.len() as u32),
            (28, self.levels.len() as u32),
            (76, 32),
            (80, FOUR_CC),
            (108, CAPS),
            (128, DXGI_BC7_UNORM),
            (132, TEXTURE_2D),
            (140, 1),
            (144, alpha),
        ] {
            header[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        let mut file = header.to_vec();
        self.levels.iter().for_each(|level| file.extend_from_slice(&level.blocks));
        file
    }
}

#[cfg(test)]
#[path = "texture_blocks_tests.rs"]
pub(crate) mod tests;
