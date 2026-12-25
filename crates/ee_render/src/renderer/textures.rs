//! The renderer's textures: decoded once from the game's PNG files into RGBA images (with their MIP chain), or a
//! texture pack's compressed blocks as they are ([`super::texture_blocks`]), uploaded
//! to the device the first time a pass draws with them, and found again by name. Each is a [`TextureId`] into the
//! renderer's own table, never an address.

use std::borrow::Cow;
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::sync::Arc;

use super::ids::{Id, Table};
use super::models::{AddressMode, StageOp};
use super::texture_blocks::{BlockLevel, BlockTexture, TextureFile, BLOCK_BYTES};
use super::texture_files::{self, TextureFiles, TexturePack, TextureRequest};
use crate::holder::{Held, Holder};
use crate::scene::draw_names::TextureLoading;

/// An RGBA image, 8 bits a channel, top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    /// From a PNG texture's first frame (RGB frames get an opaque alpha).
    pub fn from_png(png: &ee_base::png::PngTexture) -> Option<Image> {
        Self::from_frame(Cow::Borrowed(png.frames.first()?))
    }

    fn from_frame(frame: Cow<'_, ee_base::png::PngFrame>) -> Option<Image> {
        let (width, height) = (frame.width, frame.height);
        let rgba = match frame.channels {
            4 => frame.into_owned().pixels,
            3 => frame.pixels.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect(),
            _ => return None,
        };
        (width > 0 && height > 0 && rgba.len() == (width * height * 4) as usize).then_some(Image {
            width,
            height,
            rgba,
        })
    }

    /// Whether every texel is fully opaque.
    fn opaque(&self) -> bool {
        self.rgba
            .chunks(4096)
            .all(|texels| texels.as_chunks::<4>().0.iter().fold(255, |all, texel| all & texel[3]) == 255)
    }

    /// Sets alpha to 0 for every texel whose RGB exactly matches `rgb` (pointer blue colour key).
    pub fn with_color_key(mut self, rgb: [u8; 3]) -> Self {
        for px in self.rgba.as_chunks_mut::<4>().0 {
            if px[0] == rgb[0] && px[1] == rgb[1] && px[2] == rgb[2] {
                px[3] = 0;
            }
        }
        self
    }

    /// The next MIP level: half the size each way (at least 1), filtered as the classic textures' MIP levels were
    /// made (`DX7Surface::Copy32BitWithFilter`: each texel the bilinear sample at its centre, rounded to even).
    pub fn half(&self) -> Image {
        use crate::renderer::filter::{copy_with_filter, Rect};
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let mut out = vec![0u32; (width * height) as usize];
        let rect = |w: u32, h: u32| Rect { left: 0.0, top: 0.0, right: w as f32, bottom: h as f32 };
        // the texels as A8R8G8B8 words, the classic surfaces' format (GE's pixel format 0)
        let source: Vec<u32> =
            self.rgba.as_chunks::<4>().0.iter().map(|&[r, g, b, a]| u32::from_le_bytes([b, g, r, a])).collect();
        copy_with_filter(
            &crate::renderer::filter::FormatOps(ee_data::pixel::PixelFormatId::A8R8G8B8),
            rect(self.width, self.height),
            rect(width, height),
            self.width,
            width,
            |i| source[i as usize],
            |i, v| out[i as usize] = v,
        );
        let rgba = out.iter().map(|v| v.to_le_bytes()).flat_map(|[b, g, r, a]| [r, g, b, a]).collect();
        Image { width, height, rgba }
    }
}

/// How a texture is loaded: the MIP levels dropped from the top (the settings' texture detail), whether the passes
/// sample a MIP chain (trilinear filtering) or the top level only, and whether its file's alpha is ignored (a
/// surface without alpha: every texel opaque).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextureLoad {
    pub drop_levels: u32,
    pub mip_maps: bool,
    pub opaque: bool,
}

/// A texture's levels: the top first (after the dropped ones), then the MIP chain down to 1 x 1 when asked for.
pub fn levels(image: Image, load: TextureLoad) -> Vec<Image> {
    let mut top = image;
    if load.opaque {
        top.rgba.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
    }
    for _ in 0..load.drop_levels {
        if top.width == 1 && top.height == 1 {
            break;
        }
        top = top.half();
    }
    let mut out = vec![top];
    if load.mip_maps {
        while let Some(last) = out.last().filter(|l| l.width > 1 || l.height > 1) {
            let next = last.half();
            out.push(next);
        }
    }
    out
}

/// Like [`levels`], packing the top level and filtering every MIP level in 16-bit `A4R4G4B4` (`DX7Surface` +
/// `CopyWithFilter` with `kPixelFormatA4R4G4B4`), then expanding each level's 4-bit channels as `nibble * 17` for GPU upload. Matches classic `load_cliff_textures` (`pixel_depth: 16, has_alpha: true`).
pub fn levels_a4r4g4b4(mut image: Image, load: TextureLoad) -> Vec<Image> {
    use crate::renderer::filter::{copy_with_filter, Rect};
    use ee_data::pixel;
    const A4R4G4B4: ee_data::pixel::PixelFormatId = ee_data::pixel::PixelFormatId::A4R4G4B4;

    if load.opaque {
        image.rgba.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
    }
    let ops = crate::renderer::filter::FormatOps(A4R4G4B4);
    let mut w = image.width;
    let mut h = image.height;
    let mut buf: Vec<u16> = image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&channels| pixel::pack_channels(A4R4G4B4, channels.map(u32::from)) as u16)
        .collect();
    let half_a4 = |src: &[u16], sw: u32, sh: u32| -> (Vec<u16>, u32, u32) {
        let (dw, dh) = ((sw / 2).max(1), (sh / 2).max(1));
        let mut dst = vec![0u16; (dw * dh) as usize];
        let rect = |rw: u32, rh: u32| Rect { left: 0.0, top: 0.0, right: rw as f32, bottom: rh as f32 };
        copy_with_filter(
            &ops,
            rect(sw, sh),
            rect(dw, dh),
            sw,
            dw,
            |i| u32::from(src[i as usize]),
            |i, v| dst[i as usize] = v as u16,
        );
        (dst, dw, dh)
    };
    let to_image = |src: &[u16], sw: u32, sh: u32| -> Image {
        let rgba = src
            .iter()
            .flat_map(|&p| {
                let a = (((p >> 12) & 0xf) * 17) as u8;
                let r = (((p >> 8) & 0xf) * 17) as u8;
                let g = (((p >> 4) & 0xf) * 17) as u8;
                let b = ((p & 0xf) * 17) as u8;
                [r, g, b, a]
            })
            .collect();
        Image { width: sw, height: sh, rgba }
    };
    for _ in 0..load.drop_levels {
        if w == 1 && h == 1 {
            break;
        }
        (buf, w, h) = half_a4(&buf, w, h);
    }
    let mut out = vec![to_image(&buf, w, h)];
    if load.mip_maps {
        while w > 1 || h > 1 {
            (buf, w, h) = half_a4(&buf, w, h);
            out.push(to_image(&buf, w, h));
        }
    }
    out
}

/// One texture. The device keeps its pixels once a pass has drawn with it.
pub struct Texture {
    width: u32,
    height: u32,
    mip_mapped: bool,
    /// every texel of every level is fully opaque (the pixels never change: a changed picture is another texture)
    opaque: bool,
    pixels: Pixels,
}

enum Pixels {
    Decoded(Arc<[Image]>),
    Blocks(Arc<[BlockLevel]>),
    Uploaded(wgpu::TextureView),
}

/// A texture's levels on their way to the device.
enum Levels {
    Decoded(Arc<[Image]>),
    Blocks(Arc<[BlockLevel]>),
}

impl Texture {
    fn new(levels: Vec<Image>) -> Texture {
        let (width, height) = (levels[0].width, levels[0].height);
        Texture {
            width,
            height,
            mip_mapped: levels.len() > 1,
            opaque: levels.iter().all(Image::opaque),
            pixels: Pixels::Decoded(levels.into()),
        }
    }

    /// A compressed texture, its blocks kept when `load` can draw them.
    fn from_blocks(blocks: BlockTexture, load: TextureLoad) -> Texture {
        match blocks.loaded(load) {
            Ok(BlockTexture { levels, opaque }) => Texture {
                width: levels[0].width,
                height: levels[0].height,
                mip_mapped: levels.len() > 1,
                opaque,
                pixels: Pixels::Blocks(levels.into()),
            },
            Err(blocks) => Texture::new(levels(blocks.image(), load)),
        }
    }

    /// The first frame of a texture's files.
    fn from_file(file: TextureFile, load: TextureLoad) -> Option<Texture> {
        match file {
            TextureFile::Png(png) => Image::from_png(&png).map(|image| Texture::new(levels(image, load))),
            TextureFile::Blocks(frames) => frames.into_iter().next().map(|blocks| Texture::from_blocks(blocks, load)),
        }
    }
}

pub type TextureId = Id<Texture>;

/// The renderer's textures, by id and by name.
#[derive(Default)]
pub struct Textures {
    table: Table<Texture>,
    by_name: HashMap<(String, TextureLoad), Option<TextureId>>,
}

/// Fallback disk read for a game texture name when the caller's reader returned `None` (on case-sensitive
/// filesystems like Linux, `Data/Textures/<stem>.png` is lowercase while DB names can be mixed case).
fn read_texture_fallback(name: &str) -> Option<ee_base::png::PngTexture> {
    let stem = name.rsplit(['\\', '/']).next().unwrap_or(name);
    let lower = stem.to_ascii_lowercase();
    let base = lower.strip_suffix(".png").unwrap_or(&lower);
    let bytes = std::fs::read(format!("Data/Textures/{base}.png")).ok()?;
    let png = ee_base::png::png_to_texture(&[&bytes]).ok()?;
    super::texture_pack_log::original(
        "the renderer's fallback",
        format!("textures\\{base}").as_bytes(),
        super::texture_pack_log::pack_file_on_disk,
    );
    Some(png)
}

impl Textures {
    /// An image as a new texture.
    pub fn insert(&mut self, image: Image, load: TextureLoad) -> TextureId {
        self.table.insert(Texture::new(levels(image, load)))
    }

    /// The size of the texture's top level.
    pub fn size(&self, id: TextureId) -> Option<(u32, u32)> {
        self.table.get(id).map(|t| (t.width, t.height))
    }

    /// Whether the texture has a MIP chain (it is sampled through it).
    pub fn mip_mapped(&self, id: TextureId) -> bool {
        self.table.get(id).is_some_and(|t| t.mip_mapped)
    }

    pub fn len(&self) -> usize {
        self.table.len()
    }

    pub fn is_empty(&self) -> bool {
        self.table.is_empty()
    }
}

/// How a material samples its texture (`GETStage`: the MIP bias, the addressing and the colour and alpha
/// operations), a property of the texture: every frame of an animated texture shares it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureStage {
    pub mip_map_bias: f32,
    pub address_mode: AddressMode,
    pub color_mode: StageOp,
    pub alpha_mode: StageOp,
}

impl Default for TextureStage {
    fn default() -> Self {
        TextureStage {
            mip_map_bias: 0.0,
            address_mode: AddressMode::Wrap,
            color_mode: StageOp::Modulate,
            alpha_mode: StageOp::Modulate,
        }
    }
}

/// A texture as a material holds it: its frames (one for a still texture; a frame whose file is missing is drawn
/// untextured) and its stage. Which frame is drawn is the material's ([`MaterialTexture`]).
#[derive(Clone, Debug, PartialEq)]
pub struct AnimatedTexture {
    frames: Vec<Option<TextureId>>,
    stage: TextureStage,
}

pub use ee_base::render_ids::AnimatedTextureId;

/// What a material samples: an animated texture at one of its frames, or (`frame` None) at its first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialTexture {
    pub texture: AnimatedTextureId,
    pub frame: Option<u32>,
}

impl MaterialTexture {
    /// The texture at its first frame.
    pub fn current(texture: AnimatedTextureId) -> MaterialTexture {
        MaterialTexture { texture, frame: None }
    }
}

/// The renderer's animated textures, by id: what materials hold (and which frame of them). The ones the
/// renderer loaded itself ([`AnimatedTextures::insert_loaded`]) are found again by their cache name while a load of
/// them is not released, as GE's texture manager cached its textures: a name's first load decides its files for every
/// later load of it, until its last user releases it.
#[derive(Default)]
pub struct AnimatedTextures {
    table: ee_base::render_ids::TaggedTable<AnimatedTexture, ee_base::render_ids::AnimatedTextureKey>,
    /// The loaded textures in use by cache name: the texture and its uses (the loads not released since).
    loaded: HashMap<String, (AnimatedTextureId, u32)>,
    /// Every loaded texture's cache name and first frame's load (kept for the session, as the textures are).
    files: HashMap<AnimatedTextureId, (String, TextureLoad)>,
    /// The loaded textures decoded from the texture pack: the pack file and load of their first frame.
    packed: HashMap<AnimatedTextureId, (String, TextureLoad)>,
}

impl AnimatedTextures {
    /// The texture loaded as `name` (a cache name: `texture_files::texture_stem`) and not released by all its users,
    /// if any: one more use of it.
    pub fn use_loaded(&mut self, name: &str) -> Option<AnimatedTextureId> {
        let (texture, uses) = self.loaded.get_mut(name)?;
        *uses += 1;
        Some(*texture)
    }

    fn use_at(&mut self, name: &str, stage: TextureStage) -> Option<AnimatedTextureId> {
        let id = self.use_loaded(name)?;
        self.set_stage(id, stage);
        Some(id)
    }

    fn insert_frames(
        &mut self,
        files: &TextureFiles,
        ids: Vec<Option<TextureId>>,
        stage: TextureStage,
    ) -> Option<AnimatedTextureId> {
        if !ids.iter().any(Option::is_some) {
            return None;
        }
        let id = self.insert_loaded(&files.name, files.frames[0].1, ids, stage);
        if files.from_pack {
            let (file, load) = &files.decode[0];
            self.set_packed(id, file, *load);
        }
        Some(id)
    }

    /// A texture of `frames` loaded as `name` (its first frame's load `load`), showing frame 0, sampled as `stage`:
    /// its first use, found again by [`AnimatedTextures::use_loaded`].
    pub fn insert_loaded(
        &mut self,
        name: &str,
        load: TextureLoad,
        frames: Vec<Option<TextureId>>,
        stage: TextureStage,
    ) -> AnimatedTextureId {
        let texture = self.insert(frames, stage);
        self.loaded.insert(name.to_owned(), (texture, 1));
        self.files.insert(texture, (name.to_owned(), load));
        texture
    }

    /// One use of a loaded texture released: after its last, its name is loaded again by the next load (the id
    /// stays valid for whoever still holds it).
    pub fn release_loaded(&mut self, texture: AnimatedTextureId) {
        let Some((name, _)) = self.files.get(&texture) else { return };
        if let Some((held, uses)) = self.loaded.get_mut(name.as_str()) {
            if *held == texture {
                *uses -= 1;
                if *uses == 0 {
                    self.loaded.remove(name.as_str());
                }
            }
        }
    }

    /// A loaded texture's first frame decoded from the texture pack's `file` with `load` (the passes that decode a
    /// loaded texture's file again, the terrain's and the sky's, read it: [`AnimatedTextures::packed_as`]).
    pub fn set_packed(&mut self, texture: AnimatedTextureId, file: &str, load: TextureLoad) {
        self.packed.insert(texture, (file.to_owned(), load));
    }

    /// The pack file and load a loaded texture's first frame was decoded from (None: the original's, or not loaded
    /// by the renderer).
    pub fn packed_as(&self, texture: AnimatedTextureId) -> Option<(&str, TextureLoad)> {
        self.packed.get(&texture).map(|(file, load)| (file.as_str(), *load))
    }

    /// The cache name and first frame's load a texture was loaded as (None: not loaded by the renderer).
    pub fn loaded_as(&self, texture: AnimatedTextureId) -> Option<(&str, TextureLoad)> {
        self.files.get(&texture).map(|(name, load)| (name.as_str(), *load))
    }

    /// A texture of `frames`, sampled as `stage`.
    pub fn insert(&mut self, frames: Vec<Option<TextureId>>, stage: TextureStage) -> AnimatedTextureId {
        self.table.insert(AnimatedTexture { frames, stage })
    }

    /// The number of `texture`'s frames (0 for a stale id).
    pub fn frame_count(&self, texture: AnimatedTextureId) -> u32 {
        self.table.get(texture).map_or(0, |t| t.frames.len() as u32)
    }

    /// The stage `texture` is sampled with from now.
    pub fn set_stage(&mut self, texture: AnimatedTextureId, stage: TextureStage) {
        if let Some(t) = self.table.get_mut(texture) {
            t.stage = stage;
        }
    }

    /// The addressing `texture` is sampled with from now (the rest of its stage kept).
    pub fn set_address_mode(&mut self, texture: AnimatedTextureId, mode: AddressMode) {
        if let Some(t) = self.table.get_mut(texture) {
            t.stage.address_mode = mode;
        }
    }

    /// What a material holding `texture` draws now: the frame's texture (None: untextured; a still texture shows its
    /// one frame whatever the frame asked) and the stage. None for a stale id.
    pub fn resolve(&self, texture: MaterialTexture) -> Option<(Option<TextureId>, TextureStage)> {
        let t = self.table.get(texture.texture)?;
        let frame = if t.frames.len() == 1 { 0 } else { texture.frame.unwrap_or(0) };
        Some((t.frames.get(frame as usize).copied().flatten(), t.stage))
    }

    pub fn len(&self) -> usize {
        self.table.len()
    }

    pub fn is_empty(&self) -> bool {
        self.table.is_empty()
    }
}

/// A loaded texture's files and settings, for one made of it.
#[derive(Clone, Debug, PartialEq)]
pub struct MadeFrom {
    /// Its cache name (`textures\\x`), whatever pack it came from.
    pub name: String,
    /// The first frame's file; the others are `<file>@1`, ...
    pub file: String,
    pub load: TextureLoad,
    pub frames: usize,
    pub stage: TextureStage,
}

/// The two texture tables: the decoded textures and the textures materials hold.
#[derive(Default)]
pub struct TextureTables {
    pub textures: Textures,
    pub animated: AnimatedTextures,
}

/// The renderer's textures, shared with the game's loaders: a load or a release reaches them from any thread without
/// the graphics system, and a pass takes the views it draws with ([`TextureLibrary::views`]) before it draws. One
/// thread holds them at a time; the graphics thread takes them only while it holds the system (system, then textures),
/// a loader takes them alone.
#[derive(Default)]
pub struct TextureLibrary {
    tables: parking_lot::Mutex<TextureTables>,
    holder: Holder,
    /// Where [`TextureLibrary::load`] finds the pictures; none finds nothing.
    source: Option<Box<dyn TextureSource>>,
}

/// Where the game's pictures are.
pub trait TextureSource: Send + Sync {
    /// The texture pack the player's settings ask for now.
    fn pack(&self) -> TexturePack;
    /// The picture in `file`, exactly this name.
    fn read(&self, file: &str) -> Option<TextureFile>;
    /// The picture `name`, or the one with its file name alone.
    fn picture(&self, name: &str) -> Option<TextureFile>;
}

/// Part of the texture tables, held by this thread until dropped.
pub struct TexturesHeld<'a, T> {
    // dropped before the lock is released
    _holder: Held<'a>,
    held: parking_lot::MappedMutexGuard<'a, T>,
}

impl<T> std::ops::Deref for TexturesHeld<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.held
    }
}

impl<T> std::ops::DerefMut for TexturesHeld<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.held
    }
}

impl TextureLibrary {
    fn held<T>(&self, part: impl FnOnce(&mut TextureTables) -> &mut T) -> TexturesHeld<'_, T> {
        self.holder.check("the texture library is locked again on the thread that holds it");
        crate::media::not_in_a_tick("the texture tables");
        let held = parking_lot::MutexGuard::map(self.tables.lock(), part);
        TexturesHeld { _holder: self.holder.mark(), held }
    }

    /// No textures yet, the pictures in `source`.
    pub fn new(source: Box<dyn TextureSource>) -> Self {
        Self { source: Some(source), ..Self::default() }
    }

    /// The animated texture `name` (a game texture name, as `textures\fx_cloudtexture`) loaded as `load` asks, sampled
    /// with its stage. Its files and loads are [`texture_files::texture_files`]' choice in the library's pictures with
    /// the player's texture pack; a name loaded before and not released by all its users is the same texture (its first
    /// load decides its files), its stage set again. Each load is a use [`TextureLibrary::release`] gives back. None
    /// when its file is not found.
    pub fn load(&self, name: &str, load: &TextureLoading) -> Option<AnimatedTextureId> {
        let source = self.source.as_ref()?;
        self.load_animated(name, load.stage, &load.request, || source.pack(), |file| source.read(file))
    }

    /// One use of a texture [`TextureLibrary::load`] loaded given back: after its last, its name is loaded again by
    /// the next load.
    pub fn release(&self, texture: AnimatedTextureId) {
        self.animated().release_loaded(texture);
    }

    /// The picture `name` as its file has it, for a caller that decodes it itself.
    pub fn picture(&self, name: &str) -> Option<TextureFile> {
        self.source.as_ref()?.picture(name)
    }

    /// Load a model texture. The read which chooses the pack and counts the frames has already
    /// decoded every PNG. Keep those pixels and build MIP chains without blocking draws.
    fn load_animated<F: Into<TextureFile>>(
        &self,
        name: &str,
        stage: TextureStage,
        request: &TextureRequest,
        pack: impl FnOnce() -> TexturePack,
        mut read: impl FnMut(&str) -> Option<F>,
    ) -> Option<AnimatedTextureId> {
        let stem = &name[..texture_files::texture_stem(name.as_bytes())];
        if let Some(id) = self.animated().use_at(stem, stage) {
            return Some(id);
        }

        let mut frames = None;
        let files = texture_files::texture_files(name, request, &pack(), |file| {
            let read = frames.insert(read(file)?.into());
            Some(read.frame_count() as u32)
        })?;
        let keys: Vec<_> = files.decode.iter().map(|(file, load)| (file.to_ascii_lowercase(), *load)).collect();
        {
            let mut tables = self.lock();
            if let Some(id) = tables.animated.use_at(stem, stage) {
                return Some(id);
            }
            // A released animation may still have every frame in the name cache (including misses).
            let cached: Option<Vec<_>> = keys.iter().map(|k| tables.textures.by_name.get(k).copied()).collect();
            if let Some(ids) = cached {
                return tables.animated.insert_frames(&files, ids, stage);
            }
        }

        // A grid texture uses just the first frame. Each separate frame has its own load.
        let loads = keys.iter().map(|&(_, load)| load);
        let mut prepared: Vec<_> = match frames? {
            TextureFile::Png(png) => loads
                .zip(png.frames)
                .map(|(load, frame)| {
                    Image::from_frame(Cow::Owned(frame)).map(|image| Texture::new(levels(image, load)))
                })
                .collect(),
            TextureFile::Blocks(frames) => {
                loads.zip(frames).map(|(load, blocks)| Some(Texture::from_blocks(blocks, load))).collect()
            }
        };

        // Another loader may have won the race or the tables may have been cleared. Never carry
        // IDs across the unlocked interval. Give existing entries priority and count each use.
        let mut tables = self.lock();
        let TextureTables { textures, animated } = &mut *tables;
        if let Some(id) = animated.use_at(stem, stage) {
            return Some(id);
        }
        let ids = keys
            .into_iter()
            .zip(&mut prepared)
            .map(|(key, frame)| {
                *textures.by_name.entry(key).or_insert_with(|| frame.take().map(|t| textures.table.insert(t)))
            })
            .collect();
        animated.insert_frames(&files, ids, stage)
    }

    /// What another texture is made of a loaded one with ([`TextureLibrary::insert_made`]): the file of its first frame
    /// (the texture pack's when it came from the pack) and how that frame was decoded.
    pub fn made_from(&self, texture: AnimatedTextureId) -> Option<MadeFrom> {
        let tables = self.animated();
        let (name, load) = tables.loaded_as(texture)?;
        let (file, decoded) = tables.packed_as(texture).unwrap_or((name, load));
        let held = tables.table.get(texture)?;
        Some(MadeFrom {
            name: name.to_owned(),
            file: file.to_owned(),
            load: decoded,
            frames: held.frames.len(),
            stage: held.stage,
        })
    }

    /// A texture of `frames`, decoded as the one they were made from -> its id and the bytes of its levels. Whoever
    /// asked for it owns it: [`TextureLibrary::remove_made`].
    pub fn insert_made(
        &self,
        from: &MadeFrom,
        frames: Vec<ee_base::png::PngFrame>,
    ) -> Option<(AnimatedTextureId, usize)> {
        // (as `texture_files::frame_loads` has them: the later frames bare)
        let bare = TextureLoad { drop_levels: 0, mip_maps: false, ..from.load };
        let loads = std::iter::once(from.load).chain(std::iter::repeat(bare));
        let mut bytes = 0;
        let made: Option<Vec<_>> = frames
            .into_iter()
            .take(from.frames)
            .zip(loads)
            .map(|(frame, load)| {
                let levels = levels(Image::from_frame(Cow::Owned(frame))?, load);
                bytes += levels.iter().map(|level| level.rgba.len()).sum::<usize>();
                Some(Texture::new(levels))
            })
            .collect();
        let made = made.filter(|made| !made.is_empty())?;
        let mut tables = self.lock();
        let TextureTables { textures, animated } = &mut *tables;
        let ids = made.into_iter().map(|texture| Some(textures.table.insert(texture))).collect();
        Some((animated.insert(ids, from.stage), bytes))
    }

    /// A made texture and its frames gone. A pass that has their views draws them to its end.
    pub fn remove_made(&self, texture: AnimatedTextureId) {
        let mut tables = self.lock();
        let TextureTables { textures, animated } = &mut *tables;
        let frames = animated.table.remove(texture).map_or_else(Vec::new, |t| t.frames);
        for frame in frames.into_iter().flatten() {
            textures.table.remove(frame);
        }
    }

    /// Both tables.
    pub fn lock(&self) -> TexturesHeld<'_, TextureTables> {
        self.held(|t| t)
    }

    /// The decoded textures.
    pub fn textures(&self) -> TexturesHeld<'_, Textures> {
        self.held(|t| &mut t.textures)
    }

    /// The texture `name` (a game texture name, as `textures\fx_cloudtexture`) loaded as `load`: found again when
    /// asked before (None when it was missing then), else made from `read`'s file. The tables are free while it is
    /// read and decoded.
    pub fn named<F: Into<TextureFile>>(
        &self,
        name: &str,
        load: TextureLoad,
        read: impl FnOnce() -> Option<F>,
    ) -> Option<TextureId> {
        self.named_as(name, name.to_ascii_lowercase(), load, read, |file| Texture::from_file(file, load))
    }

    /// Like [`TextureLibrary::named`], quantizing the texture and its MIP chain to 16-bit `A4R4G4B4` (matching classic
    /// `pixel_depth: 16, has_alpha: true` textures such as space cliffs).
    pub fn named_a4r4g4b4<F: Into<TextureFile>>(
        &self,
        name: &str,
        load: TextureLoad,
        read: impl FnOnce() -> Option<F>,
    ) -> Option<TextureId> {
        let key = format!("{}#a4r4g4b4", name.to_ascii_lowercase());
        self.named_as(name, key, load, read, |file| {
            Some(Texture::new(levels_a4r4g4b4(Image::from_png(&file.into_png())?, load)))
        })
    }

    /// Like [`TextureLibrary::named`], but applies an RGB colour key (setting matching texels' alpha to 0).
    pub fn named_keyed(
        &self,
        name: &str,
        [red, green, blue]: [u8; 3],
        load: TextureLoad,
        read: impl FnOnce() -> Option<ee_base::png::PngTexture>,
    ) -> Option<TextureId> {
        let key = format!("{}#key:{red:02x}{green:02x}{blue:02x}", name.to_ascii_lowercase());
        self.named_as(name, key, load, read, |file| {
            let image = Image::from_png(&file.into_png())?;
            Some(Texture::new(levels(image.with_color_key([red, green, blue]), load)))
        })
    }

    fn named_as<F: Into<TextureFile>>(
        &self,
        name: &str,
        key: String,
        load: TextureLoad,
        read: impl FnOnce() -> Option<F>,
        make: impl FnOnce(TextureFile) -> Option<Texture>,
    ) -> Option<TextureId> {
        let key = (key, load);
        if let Some(id) = self.textures().by_name.get(&key) {
            return *id;
        }
        let file = read().map(Into::into).or_else(|| read_texture_fallback(name).map(Into::into));
        let texture = file.and_then(make);
        // another thread may have loaded it meanwhile: its texture stays
        let mut textures = self.textures();
        let Textures { table, by_name } = &mut *textures;
        *by_name.entry(key).or_insert_with(|| texture.map(|t| table.insert(t)))
    }

    /// The views of `ids` on `device`, a texture uploaded at its first use. A pass takes them all before it draws, and
    /// the tables are free while a texture is uploaded: no loader waits for the driver.
    pub fn views(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ids: impl IntoIterator<Item = Option<TextureId>>,
    ) -> TextureViews {
        let mut views = HashMap::new();
        let mut new: Vec<(TextureId, Levels, Sampled)> = Vec::new();
        {
            let textures = self.textures();
            for id in ids.into_iter().flatten() {
                let Entry::Vacant(entry) = views.entry(id) else { continue };
                let Some(texture) = textures.table.get(id) else { continue };
                let sampled = Sampled { mip_mapped: texture.mip_mapped, opaque: texture.opaque };
                match &texture.pixels {
                    Pixels::Uploaded(view) => drop(entry.insert((view.clone(), sampled))),
                    _ if new.iter().any(|(other, ..)| *other == id) => {}
                    Pixels::Decoded(levels) => new.push((id, Levels::Decoded(Arc::clone(levels)), sampled)),
                    Pixels::Blocks(levels) => new.push((id, Levels::Blocks(Arc::clone(levels)), sampled)),
                }
            }
        }
        if !new.is_empty() {
            let upload = |levels| match levels {
                Levels::Decoded(levels) => upload(device, queue, &levels),
                Levels::Blocks(levels) => upload_blocks(device, queue, &levels),
            };
            let uploaded: Vec<_> = new.into_iter().map(|(id, levels, sampled)| (id, upload(levels), sampled)).collect();
            let mut textures = self.textures();
            for (id, view, sampled) in uploaded {
                if let Some(texture) = textures.table.get_mut(id) {
                    texture.pixels = Pixels::Uploaded(view.clone());
                }
                views.insert(id, (view, sampled));
            }
        }
        TextureViews(views)
    }

    /// The textures materials hold.
    pub fn animated(&self) -> TexturesHeld<'_, AnimatedTextures> {
        self.held(|t| &mut t.animated)
    }
}

/// What a pass knows of a texture it samples.
#[derive(Clone, Copy)]
struct Sampled {
    mip_mapped: bool,
    opaque: bool,
}

/// The views a pass draws with, its own: a texture dropped from the library meanwhile is still drawn.
pub struct TextureViews(HashMap<TextureId, (wgpu::TextureView, Sampled)>);

impl TextureViews {
    /// The view of `texture` (None: untextured, or a stale id).
    pub fn get(&self, texture: Option<TextureId>) -> Option<&wgpu::TextureView> {
        self.0.get(&texture?).map(|(view, _)| view)
    }

    /// Whether `texture` has a MIP chain.
    pub fn mip_mapped(&self, texture: Option<TextureId>) -> bool {
        texture.and_then(|id| self.0.get(&id)).is_some_and(|(_, sampled)| sampled.mip_mapped)
    }

    /// Whether every texel a draw with `texture` samples is fully opaque (without a view it samples white).
    pub fn opaque(&self, texture: Option<TextureId>) -> bool {
        texture.and_then(|id| self.0.get(&id)).is_none_or(|(_, sampled)| sampled.opaque)
    }
}

/// The levels as an RGBA texture on the device.
fn upload(device: &wgpu::Device, queue: &wgpu::Queue, levels: &[Image]) -> wgpu::TextureView {
    let levels = levels.iter().map(|l| DeviceLevel {
        size: (l.width, l.height),
        bytes: &l.rgba,
        bytes_per_row: l.width * 4,
        rows: l.height,
    });
    upload_as(device, queue, wgpu::TextureFormat::Rgba8Unorm, levels)
}

/// The levels as a BC7 texture on the device; decoded first for one that has no BC7.
fn upload_blocks(device: &wgpu::Device, queue: &wgpu::Queue, levels: &[BlockLevel]) -> wgpu::TextureView {
    if !device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {
        let decoded: Vec<_> = levels.iter().map(BlockLevel::image).collect();
        return upload(device, queue, &decoded);
    }
    // (a copy is of whole blocks, past the edge of a level that is not)
    let levels = levels.iter().map(|l| DeviceLevel {
        size: (l.width.next_multiple_of(4), l.height.next_multiple_of(4)),
        bytes: &l.blocks,
        bytes_per_row: l.width.div_ceil(4) * BLOCK_BYTES as u32,
        rows: l.height.div_ceil(4),
    });
    upload_as(device, queue, wgpu::TextureFormat::Bc7RgbaUnorm, levels)
}

/// One level as the device copies it: its size, its bytes, those of a row (of texels or blocks) and the rows.
struct DeviceLevel<'a> {
    size: (u32, u32),
    bytes: &'a [u8],
    bytes_per_row: u32,
    rows: u32,
}

fn upload_as<'a>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    levels: impl ExactSizeIterator<Item = DeviceLevel<'a>>,
) -> wgpu::TextureView {
    let mut levels = levels.peekable();
    let (width, height) = levels.peek().map_or((1, 1), |top| top.size);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("renderer texture"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (mip_level, level) in (0..).zip(levels) {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            level.bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(level.bytes_per_row),
                rows_per_image: Some(level.rows),
            },
            wgpu::Extent3d { width: level.size.0, height: level.size.1, depth_or_array_layers: 1 },
        );
    }
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// A 1 x 1 white texture (the untextured draws' sampler input: modulating by it changes nothing).
pub fn white(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    upload(device, queue, &[Image { width: 1, height: 1, rgba: vec![255; 4] }])
}

#[cfg(test)]
#[path = "textures_tests.rs"]
mod tests;
