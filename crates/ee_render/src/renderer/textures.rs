//! The renderer's textures: decoded once from the game's PNG files into RGBA images (with their MIP chain), uploaded
//! to the device the first time a pass draws with them, and found again by name. Each is a [`TextureId`] into the
//! renderer's own table, never an address.

use std::collections::HashMap;

use super::ids::{Id, Table};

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
        let frame = png.frames.first()?;
        let (width, height) = (frame.width, frame.height);
        let rgba = match frame.channels {
            4 => frame.pixels.clone(),
            3 => frame.pixels.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect(),
            _ => return None,
        };
        (width > 0 && height > 0 && rgba.len() == (width * height * 4) as usize).then_some(Image {
            width,
            height,
            rgba,
        })
    }

    /// The next MIP level: half the size each way (at least 1), filtered as the classic textures' MIP levels were
    /// made (`DX7Surface::Copy32BitWithFilter`: each texel the bilinear sample at its centre, rounded to even).
    pub fn half(&self) -> Image {
        use crate::dx7::filter::{copy_with_filter, Rect};
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let mut out = vec![0u32; (width * height) as usize];
        let rect = |w: u32, h: u32| Rect { left: 0.0, top: 0.0, right: w as f32, bottom: h as f32 };
        let source: Vec<u32> = self.rgba.as_chunks::<4>().0.iter().map(|&p| u32::from_le_bytes(p)).collect();
        copy_with_filter(
            &RgbaBytes,
            rect(self.width, self.height),
            rect(width, height),
            self.width,
            width,
            |i| source[i as usize],
            |i, v| out[i as usize] = v,
        );
        Image { width, height, rgba: out.iter().flat_map(|v| v.to_le_bytes()).collect() }
    }
}

/// An RGBA texel as a little-endian word (red the low byte) for the filtered copy.
struct RgbaBytes;

impl crate::dx7::filter::PixelOps for RgbaBytes {
    fn unpack_red(&self, pixel: u32) -> u8 {
        pixel as u8
    }
    fn unpack_green(&self, pixel: u32) -> u8 {
        (pixel >> 8) as u8
    }
    fn unpack_blue(&self, pixel: u32) -> u8 {
        (pixel >> 16) as u8
    }
    fn unpack_alpha(&self, pixel: u32) -> u8 {
        (pixel >> 24) as u8
    }
    fn pack(&self, red: i32, green: i32, blue: i32, alpha: i32) -> u32 {
        let c = |v: i32| v.clamp(0, 255) as u32;
        c(red) | (c(green) << 8) | (c(blue) << 16) | (c(alpha) << 24)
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

/// One texture: its levels until uploaded, then its view on the device.
pub struct Texture {
    levels: Vec<Image>,
    view: Option<wgpu::TextureView>,
}

pub type TextureId = Id<Texture>;

/// The renderer's textures, by id and by name.
#[derive(Default)]
pub struct Textures {
    table: Table<Texture>,
    by_name: HashMap<(String, TextureLoad), Option<TextureId>>,
}

impl Textures {
    /// The texture `name` (a game texture name, as `textures\fx_cloudtexture`) loaded as `load`: found again when
    /// asked before (None when it was missing then), else decoded from `read`'s PNG.
    pub fn named(
        &mut self,
        name: &str,
        load: TextureLoad,
        read: impl FnOnce() -> Option<ee_base::png::PngTexture>,
    ) -> Option<TextureId> {
        let key = (name.to_ascii_lowercase(), load);
        if let Some(id) = self.by_name.get(&key) {
            return *id;
        }
        let id = read().as_ref().and_then(Image::from_png).map(|image| self.insert(image, load));
        self.by_name.insert(key, id);
        id
    }

    /// An image as a new texture.
    pub fn insert(&mut self, image: Image, load: TextureLoad) -> TextureId {
        self.table.insert(Texture { levels: levels(image, load), view: None })
    }

    /// The size of the texture's top level.
    pub fn size(&self, id: TextureId) -> Option<(u32, u32)> {
        let t = self.table.get(id)?;
        t.levels.first().map(|l| (l.width, l.height))
    }

    /// Whether the texture has a MIP chain (it is sampled through it).
    pub fn mip_mapped(&self, id: TextureId) -> bool {
        self.table.get(id).is_some_and(|t| t.levels.len() > 1)
    }

    pub fn len(&self) -> usize {
        self.table.len()
    }

    pub fn is_empty(&self) -> bool {
        self.table.is_empty()
    }

    /// The texture's view on `device`, uploaded at the first call.
    pub fn view(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, id: TextureId) -> Option<&wgpu::TextureView> {
        let texture = self.table.get_mut(id)?;
        if texture.view.is_none() {
            texture.view = Some(upload(device, queue, &texture.levels));
        }
        texture.view.as_ref()
    }
}

/// The levels as an RGBA texture on the device.
fn upload(device: &wgpu::Device, queue: &wgpu::Queue, levels: &[Image]) -> wgpu::TextureView {
    let top = &levels[0];
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("renderer texture"),
        size: wgpu::Extent3d { width: top.width, height: top.height, depth_or_array_layers: 1 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (level, image) in levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &image.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.width * 4),
                rows_per_image: Some(image.height),
            },
            wgpu::Extent3d { width: image.width, height: image.height, depth_or_array_layers: 1 },
        );
    }
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// A 1 x 1 white texture (the untextured draws' sampler input: modulating by it changes nothing).
pub fn white(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    upload(device, queue, &[Image { width: 1, height: 1, rgba: vec![255; 4] }])
}
