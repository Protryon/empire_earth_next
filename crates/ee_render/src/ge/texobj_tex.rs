//! `GETexture`: a texture's stage, frames, surface, screen, sizes and flags, with every method of GETexture.cpp (the
//! constructors' fields, the destructor's releases, `Load`'s two frame formats, `Recreate`, the stage setters over
//! every frame, `SetFrame`, `SetSurface`, the texture pack's logical shift) and the header's accessors. The old UI's
//! 2D textures (buttons, the editor's terrain previews, the epoch backgrounds) until iced Phase 3; the 3D renderer
//! loads its own (`renderer::texture_files`).
//!
//! A texture is reached by its `GETexture*` (the reference-counted shell `cppobj::made::texture_make` allocates around
//! it): the DX7 plug-in and the old UI hold those. Every call a texture makes on another object (its surfaces, its
//! screen, the decoded file, its frames' textures, its manager) is a method of its [`TextureHost`], in the original's
//! order. A frame texture (format 0: one texture per frame) is read and written as its own object, which the host
//! hands over ([`TextureHost::texture`]).

use std::ffi::c_void;

use crate::ge::pixel;
use crate::ge::texobj::EeGeSurfaceDescription;
use crate::ge::texture;
use ee_base::math::types::GeRectangle;

/// A decoded texture file's size and frame count (`FileInfo`'s answer).
pub struct EeOfTextureInfo {
    pub width: u32,
    pub height: u32,
    pub frame_count: u32,
}

/// One frame of a decoded texture file (`FileFrame`'s answer): `width` x `height` pixels, top row first, `channels`
/// (3 or 4) bytes per pixel, R, G, B(, A); `pixels` borrows from the file.
pub struct EeOfTextureFrame {
    pub width: u32,
    pub height: u32,
    pub channels: u32,
    pub pixels: *const u8,
}

/// `kErrorOK`, `kErrorAlreadyExists`, `kErrorOutOfMemory` (lle/LowLevelEngineCore.h).
pub const OK: i32 = 0;
const ALREADY_EXISTS: i32 = 2;
const OUT_OF_MEMORY: i32 = 8;
/// `kErrorFailed`.
const FAILED: i32 = 9;
/// `kStageOpTexture`, `kAddressingClamp`, `kMinFilterPoint`, `kMagFilterPoint`, `kMipFilterPoint`
/// (rust/render/gestate.h).
const STAGE_OP_TEXTURE: u32 = 1;
const ADDRESSING_CLAMP: u32 = 0;
const MIN_FILTER_POINT: u32 = 0;
const MAG_FILTER_POINT: u32 = 0;
const MIP_FILTER_POINT: u32 = 1;
/// `kSurfaceTexture` (a file has one MIP level: frame format 1's surfaces are never `kSurfaceMipMappedTexture`).
const SURFACE_TEXTURE: u32 = 5;

/// `GETStage`: how a texture is sampled and combined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureStage {
    /// `mTexture` (`GETexture*`, GetStageTexture).
    pub texture: *mut c_void,
    /// SetStageColorMode.
    pub color_mode: u32,
    /// SetStageAlphaMode.
    pub alpha_mode: u32,
    pub texture_addressing_mode: u32,
    pub min_filter_mode: u32,
    pub mag_filter_mode: u32,
    pub mip_filter_mode: u32,
    pub mip_map_bias: f32,
}

/// The name the DX7 plug-in reads a stage by.
pub type EeGeTStage = TextureStage;

/// One stage setting (each `SetStage...` setter), with its value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StageSetting {
    AlphaMode(u32),
    ColorMode(u32),
    MagFilterMode(u32),
    MinFilterMode(u32),
    /// Kept at point filtering for a texture pack's texture with MIP levels (`texture::mip_filter_mode`).
    MipFilterMode(u32),
    MipMapBias(f32),
    TextureAddressingMode(u32),
}

/// `GETextureCoordinate`: u, v.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGeTexCoord {
    pub u: f32,
    pub v: f32,
}

/// A rectangle as GERectangle's setters fill it: left, top, right, bottom.
pub type EeGeTexRect = [f32; 4];

/// A copy between two surfaces: the source and destination rectangles.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGeTexCopy {
    pub source: GeRectangle,
    pub destination: GeRectangle,
}

/// A rectangle as GERectangle's (left, top, right, bottom) constructor makes it.
pub fn ge_rect(r: &EeGeTexRect) -> GeRectangle {
    GeRectangle { bottom: r[3], left: r[0], right: r[2], top: r[1] }
}

/// The calls a texture makes on the objects around it. Surfaces, screens, decoded files, textures and managers are
/// their `GE...*` addresses (`usize`, 0 for none); a texture's are the ones it holds referenced.
pub trait TextureHost: Sync {
    /// `surface->Reference()`.
    fn surface_reference(&self, surface: usize);
    /// `surface->Dereference()`.
    fn surface_release(&self, surface: usize);
    /// `surface->GetParentScreen()`.
    fn surface_screen(&self, surface: usize) -> usize;
    /// `surface->GetAllocatedSize()`.
    fn surface_allocated_size(&self, surface: usize) -> u32;
    /// `surface->GetLogicalShift()`.
    fn surface_logical_shift(&self, surface: usize) -> u32;
    /// `surface->SetLogicalShift(shift)`.
    fn set_surface_logical_shift(&self, surface: usize, shift: u32);
    /// `surface->Lock()`: its status.
    fn surface_lock(&self, surface: usize) -> i32;
    /// `surface->Unlock()`: its status.
    fn surface_unlock(&self, surface: usize) -> i32;
    /// A locked surface's `GetMemoryAddress()` and `GetBytesPerRow()`.
    fn surface_memory(&self, surface: usize) -> (*mut u8, u32);
    /// `surface->GetSurfaceDescription()`.
    fn surface_description(&self, surface: usize) -> EeGeSurfaceDescription;
    /// `surface->GetAttachedSurface(0)`: the next MIP level (None for none).
    fn surface_attached(&self, surface: usize) -> Option<usize>;
    /// `surface->GetWidth()`, `GetHeight()` (logical).
    fn surface_size(&self, surface: usize) -> (u32, u32);
    /// `from->CopyWithFilter(to, copy's source, copy's destination)`.
    fn copy_with_filter(&self, from: usize, to: usize, copy: &EeGeTexCopy);
    /// `from->CopyTo(to, copy's source, copy's destination, false)`: its status.
    fn copy_to(&self, from: usize, to: usize, copy: &EeGeTexCopy) -> i32;
    /// `screen->CreateSurface(description, &surface)`: the new surface (one reference) or the status.
    fn create_surface(&self, screen: usize, description: &mut EeGeSurfaceDescription) -> Result<usize, i32>;
    /// The decoded file's width, height and frame count.
    fn file_info(&self, file: usize) -> EeOfTextureInfo;
    /// Frame `frame` of the decoded file.
    fn file_frame(&self, file: usize, frame: u32) -> EeOfTextureFrame;
    /// `new GETexture(manager)`: a frame's texture.
    fn texture_new(&self, manager: usize) -> usize;
    /// The object of the texture `texture` (live).
    fn texture(&self, texture: usize) -> *mut EeGeTexture;
    /// `texture->mReferenceCount`.
    fn texture_reference_count(&self, texture: usize) -> u32;
    /// `texture->UReferenceCounter::Dereference()` (the last reference destroys it).
    fn texture_release(&self, texture: usize);
    /// `manager->RemoveTexture(texture)`: its status.
    fn manager_remove(&self, manager: usize, texture: usize) -> i32;
    /// `manager->PromoteTexture(texture)`: its status.
    fn manager_promote(&self, manager: usize, texture: usize) -> i32;
    /// The rasterizer's `CreateTextureHandle(texture)` over `surface` (the game's needs none).
    fn handle_created(&self, _texture: usize, _surface: usize) {}
    /// The rasterizer's `DestroyTextureHandle(texture)` over `surface` (the game's needs none).
    fn handle_destroyed(&self, _texture: usize, _surface: usize) {}
}

/// The texture.
pub struct EeGeTexture {
    host: &'static dyn TextureHost,
    /// The `GETexture*` of this object (`this`).
    owner: usize,
    stage: TextureStage,
    /// `mFrameTopLeftCorner`.
    corner: EeGeTexCoord,
    is_managed: bool,
    screen: usize,
    surface: usize,
    /// `mFrameTexture`: the current frame's texture (the texture itself when unframed).
    frame_texture: usize,
    /// `mFrames` (`new GETexture*[count]`, `None` for NULL); frame format 0 only.
    frames: Option<Vec<usize>>,
    manager: usize,
    data: usize,
    frame_uv_size: f32,
    frame_format: u32,
    frame: u32,
    frame_count: u32,
    frames_per_row: u32,
    mip_level_count: i32,
    num_mip_levels_to_drop: u32,
    is_compressed: bool,
    is_promoted: bool,
    has_changed: bool,
    /// Unset by the constructors in the original (set by `Load`); false here.
    create_mipmaps: bool,
    is_from_texture_pack: bool,
    texture_pack_mip_levels: i32,
}

/// The game's objects: surfaces and screens are the DX7 plug-in's (`dx7::surfobj`, `dx7::scrobj`; a `GESurface` is a
/// reference-counted shell over its `EeDx7Surface` with its logical members in place, `cppobj::CppSurface`; a
/// `GEScreen` is `cppobj::CppScreen`), textures are `cppobj` shells, a manager is its Rust object alone, files are
/// ee_openformats'.
#[cfg(not(test))]
pub struct GameTextureHost;

#[cfg(not(test))]
mod game_host {
    use super::*;
    use crate::dx7::api::SurfaceDescription;
    use crate::dx7::gx::{RawGx, RawHost};
    use crate::ge::cppobj::{self, ScreenShell, SurfaceShell, TextureShell};
    use crate::ge::texobj::EeGeTextureManager;
    use ee_base::png::PngTexture;

    // The handles are the live objects a texture holds referenced or was handed by its manager (the trait's
    // contract), each of the kind the method names: these make their typed handles.

    fn surface(s: usize) -> SurfaceShell {
        // SAFETY: a live surface (the trait's contract)
        unsafe { SurfaceShell::from_handle(s) }.expect("a surface")
    }

    fn texture_shell(t: usize) -> TextureShell {
        // SAFETY: a live texture (the trait's contract)
        unsafe { TextureShell::from_handle(t) }.expect("a texture")
    }

    fn screen(s: usize) -> ScreenShell {
        // SAFETY: a live screen (the trait's contract)
        unsafe { ScreenShell::from_handle(s) }.expect("a screen")
    }

    fn file<'a>(f: usize) -> &'a PngTexture {
        // SAFETY: a decoded file the manager found and frees after the load (the trait's contract)
        unsafe { &*(f as *const PngTexture) }
    }

    fn manager<'a>(m: usize) -> &'a mut EeGeTextureManager {
        // SAFETY: the texture's live manager (the trait's contract)
        unsafe { &mut *cppobj::plain::<EeGeTextureManager>(m) }
    }

    impl EeOfTextureInfo {
        fn of(texture: &PngTexture) -> Self {
            EeOfTextureInfo { width: texture.width, height: texture.height, frame_count: texture.frames.len() as u32 }
        }
    }

    impl EeOfTextureFrame {
        fn of(texture: &PngTexture, index: u32) -> Self {
            let f = &texture.frames[index as usize];
            EeOfTextureFrame { width: f.width, height: f.height, channels: f.channels, pixels: f.pixels.as_ptr() }
        }
    }

    impl TextureHost for GameTextureHost {
        fn surface_reference(&self, s: usize) {
            surface(s).shared().reference();
        }
        fn surface_release(&self, s: usize) {
            surface(s).shared().release();
        }
        fn surface_screen(&self, s: usize) -> usize {
            surface(s).surface().parent as usize
        }
        fn surface_allocated_size(&self, s: usize) -> u32 {
            surface(s).allocated_size()
        }
        fn surface_logical_shift(&self, s: usize) -> u32 {
            surface(s).logical_shift()
        }
        fn set_surface_logical_shift(&self, s: usize, shift: u32) {
            surface(s).set_logical_shift(shift);
        }
        fn surface_lock(&self, s: usize) -> i32 {
            surface(s).surface().lock(&mut RawGx, &mut RawHost)
        }
        fn surface_unlock(&self, s: usize) -> i32 {
            surface(s).surface().unlock(&mut RawGx, &mut RawHost)
        }
        fn surface_memory(&self, s: usize) -> (*mut u8, u32) {
            let shell = surface(s);
            let s = shell.surface();
            (s.memory.cast(), s.bytes_per_row)
        }
        fn surface_description(&self, s: usize) -> EeGeSurfaceDescription {
            surface(s).surface().desc.into()
        }
        fn surface_attached(&self, s: usize) -> Option<usize> {
            surface(s).surface().attached.first().map(|&a| a as usize)
        }
        fn surface_size(&self, s: usize) -> (u32, u32) {
            let s = surface(s);
            (s.logical_size(false), s.logical_size(true))
        }
        fn copy_with_filter(&self, from: usize, to: usize, copy: &EeGeTexCopy) {
            surface(from).copy_with_filter(surface(to), copy.source, copy.destination);
        }
        fn copy_to(&self, from: usize, to: usize, copy: &EeGeTexCopy) -> i32 {
            surface(from).copy_to(surface(to), copy.source, copy.destination)
        }
        fn create_surface(&self, screen_handle: usize, description: &mut EeGeSurfaceDescription) -> Result<usize, i32> {
            let shell = screen(screen_handle);
            let screen = shell.get().dx7.as_deref().expect("screen initialized");
            let mut desc = SurfaceDescription::from(*description);
            let mut out = std::ptr::null_mut();
            let result = screen.create_surface(&mut RawGx, &mut RawHost, &mut desc, &mut out);
            *description = desc.into();
            if result == OK {
                Ok(out as usize)
            } else {
                Err(result)
            }
        }
        fn file_info(&self, f: usize) -> EeOfTextureInfo {
            EeOfTextureInfo::of(file(f))
        }
        fn file_frame(&self, f: usize, frame: u32) -> EeOfTextureFrame {
            EeOfTextureFrame::of(file(f), frame)
        }
        fn texture_new(&self, manager: usize) -> usize {
            cppobj::made::texture_make(manager as *mut c_void) as usize
        }
        fn texture(&self, texture: usize) -> *mut EeGeTexture {
            texture_shell(texture).object()
        }
        fn texture_reference_count(&self, texture: usize) -> u32 {
            texture_shell(texture).shared().count()
        }
        fn texture_release(&self, texture: usize) {
            texture_shell(texture).shared().release();
        }
        fn manager_remove(&self, m: usize, texture: usize) -> i32 {
            match manager(m).remove(texture) {
                Ok(()) => OK,
                Err(e) => e,
            }
        }
        fn manager_promote(&self, m: usize, texture: usize) -> i32 {
            manager(m).promote(texture);
            OK
        }
    }
}

impl EeGeTexture {
    /// `GETexture(manager)`: an empty single-frame texture, point filtering, clamped addressing; `owner` is its
    /// `GETexture*`.
    pub fn new(host: &'static dyn TextureHost, owner: usize, manager: usize) -> Box<Self> {
        Box::new(Self {
            host,
            owner,
            stage: TextureStage {
                texture: owner as *mut c_void,
                color_mode: STAGE_OP_TEXTURE,
                alpha_mode: STAGE_OP_TEXTURE,
                texture_addressing_mode: ADDRESSING_CLAMP,
                min_filter_mode: MIN_FILTER_POINT,
                mag_filter_mode: MAG_FILTER_POINT,
                mip_filter_mode: MIP_FILTER_POINT,
                mip_map_bias: 0.0,
            },
            corner: EeGeTexCoord::default(),
            is_managed: false,
            screen: 0,
            surface: 0,
            frame_texture: owner,
            frames: None,
            manager,
            data: 0,
            frame_uv_size: 1.0,
            frame_format: 1,
            frame: 0,
            frame_count: 1,
            frames_per_row: 1,
            mip_level_count: 0,
            num_mip_levels_to_drop: 0,
            is_compressed: false,
            is_promoted: false,
            has_changed: true,
            create_mipmaps: false,
            is_from_texture_pack: false,
            texture_pack_mip_levels: 0,
        })
    }

    /// `GETexture(surface, manager)`'s second half: the texture around `surface` (referenced), its screen, the
    /// rasterizer's handle.
    pub fn construct_on_surface(&mut self, surface: usize) {
        self.surface = surface;
        self.host.surface_reference(surface);
        self.screen = self.host.surface_screen(surface);
        self.host.handle_created(self.owner, self.surface);
    }

    /// The destructor: the extra frames released (format 0) and frame 0 shown, the rasterizer's handle destroyed, the
    /// surface released; the object freed.
    ///
    /// # Safety
    /// `p` is from [`EeGeTexture::new`] (`Box::into_raw`), at its last reference; it is freed.
    pub unsafe fn destroy(p: *mut Self) {
        let mut t = Box::from_raw(p);
        if t.frame_format == 0 {
            for i in 1..t.frame_count {
                let frame = t.frame_at(i);
                if frame != 0 {
                    t.host.texture_release(frame);
                }
            }
            t.set_frame(0);
            t.frames = None;
        }
        t.host.handle_destroyed(t.owner, t.surface);
        if t.surface != 0 {
            t.host.surface_release(t.surface);
            t.surface = 0;
        }
    }

    /// `mFrames[i]` (NULL past the array or without one: the original read past it).
    fn frame_at(&self, i: u32) -> usize {
        self.frames.as_ref().and_then(|f| f.get(i as usize).copied()).unwrap_or(0)
    }

    /// `mFrames[i] = texture`.
    fn set_frame_entry(&mut self, i: usize, texture: usize) {
        if let Some(entry) = self.frames.as_mut().and_then(|f| f.get_mut(i)) {
            *entry = texture;
        }
    }

    /// Calls `f` on the object of `texture`, one of this texture's frames: this texture itself for its own handle.
    fn with_frame<R>(&mut self, texture: usize, f: impl FnOnce(&mut EeGeTexture) -> R) -> R {
        if texture == self.owner {
            return f(self);
        }
        // SAFETY: a frame's texture is a distinct live texture this one holds referenced (`mFrames`)
        f(unsafe { &mut *self.host.texture(texture) })
    }

    /// Reads the current frame's texture (this texture when unframed).
    fn current_frame<R>(&self, f: impl FnOnce(&EeGeTexture) -> R) -> R {
        if self.frame_texture == self.owner {
            return f(self);
        }
        // SAFETY: the current frame's texture is one of this texture's frames (referenced while it holds them)
        f(unsafe { &*self.host.texture(self.frame_texture) })
    }

    /// `GEStoreFrame(surface, frame)`: frame `frame` of the decoded file `file` stored into `surface` as the
    /// original's Targa reader stored a texture file's frame (`pixel::store_frame`); a frame larger than the surface's
    /// pixels is refused (`kErrorFailed`) before the lock.
    fn store_frame(&self, surface: usize, file: usize, frame: u32) -> i32 {
        let host = self.host;
        let f = host.file_frame(file, frame);
        let desc = host.surface_description(surface);
        let mut target = pixel::StoreTarget {
            pixel_depth: desc.pixel_depth,
            pixel_format: desc.pixel_format,
            no_alpha: desc.no_alpha,
            pixel_width: desc.width,
            pixel_height: desc.height,
            bytes_per_row: 0,
        };
        if !pixel::frame_fits(&target, f.width, f.height) {
            return FAILED;
        }
        let result = host.surface_lock(surface);
        if result != OK {
            return result;
        }
        let (memory, bytes_per_row) = host.surface_memory(surface);
        target.bytes_per_row = bytes_per_row;
        let src_len = f.width as usize * f.height as usize * f.channels as usize;
        let dst_len = target.bytes_per_row as usize * target.pixel_height as usize;
        // SAFETY: the decoded frame's pixels (`width * height * channels` bytes) and the locked surface's memory
        // (`bytes_per_row * height` bytes) are live for the store
        let (pixels, dst) = unsafe {
            (
                if src_len == 0 || f.pixels.is_null() {
                    &[][..]
                } else {
                    std::slice::from_raw_parts(f.pixels, src_len)
                },
                if dst_len == 0 || memory.is_null() {
                    &mut [][..]
                } else {
                    std::slice::from_raw_parts_mut(memory, dst_len)
                },
            )
        };
        pixel::store_frame(&target, f.width, f.height, f.channels, pixels, dst);
        host.surface_unlock(surface)
    }

    /// The texture manager's surface description of this texture: its surface's pixel format, depth, volatility,
    /// 3D and transparency flags and lack of alpha into `desc`, the rest as it was.
    ///
    /// The original's `RefreshAllTextures` left `mNoAlpha` as its local's constructor made it (false), so a 32-bit
    /// texture loaded without alpha (`A8R8G8B8` with `mNoAlpha`: the file's alpha bytes ignored) came back from a
    /// screen change with its file's alpha. A terrain whose files carry zero alpha (Sand - Medium's
    /// `rockysand_1_2..4`) then drew nothing: the sky showed through its tiles once the scenario editor's Test changed
    /// from the menus' size to the game's (issue #8). The surface's own flag is kept now.
    pub fn surface_description(&self, desc: &mut EeGeSurfaceDescription) {
        let own = self.host.surface_description(self.surface);
        desc.pixel_format = own.pixel_format;
        desc.pixel_depth = own.pixel_depth;
        desc.surface_volatility = own.surface_volatility;
        desc.is_3d_renderable = own.is_3d_renderable;
        desc.is_transparency_enabled = own.is_transparency_enabled;
        desc.no_alpha = own.no_alpha;
    }

    /// The texture pack's log line of this texture named `name` with `dropped` MIP levels dropped
    /// (`EE_TEXTURE_PACK_LOG` set: the test's evidence, posix_game.py): its logical and pixel sizes.
    pub fn pack_log(&self, name: &[u8], dropped: i32) {
        if std::env::var_os("EE_TEXTURE_PACK_LOG").is_none() {
            return;
        }
        let (w, h) = self.host.surface_size(self.surface);
        let desc = self.host.surface_description(self.surface);
        eprintln!(
            "texture pack: {} logical {w}x{h} pixels {}x{} ({dropped} MIP levels dropped)",
            String::from_utf8_lossy(name),
            desc.width,
            desc.height
        );
    }

    /// `GetAllocatedSize`.
    pub fn allocated_size(&self) -> u32 {
        let size = self.host.surface_allocated_size(self.surface);
        texture::allocated_size(size, self.frame_format, self.frame_count)
    }

    /// `Lock`: the surface locked; its memory and row pitch, or the lock's status.
    pub fn lock(&mut self) -> Result<(*mut u8, u32), i32> {
        match self.host.surface_lock(self.surface) {
            OK => Ok(self.host.surface_memory(self.surface)),
            e => Err(e),
        }
    }

    /// `Unlock`.
    pub fn unlock(&mut self) -> i32 {
        self.host.surface_unlock(self.surface)
    }

    /// The logical shift of every frame's surface (a texture pack's texture).
    pub fn set_logical_shift(&mut self, shift: u32) {
        let host = self.host;
        if self.surface != 0 {
            host.set_surface_logical_shift(self.surface, shift);
        }
        if self.frame_format == 0 && self.frames.is_some() {
            for i in 1..self.frame_count {
                let frame = self.frame_at(i);
                if frame != 0 {
                    let frame_surface = self.with_frame(frame, |t| t.surface);
                    if frame_surface != 0 {
                        host.set_surface_logical_shift(frame_surface, shift);
                    }
                }
            }
        }
    }

    /// A `SetStage...` setter: the setting made on every frame's texture (format 0) or on the texture, each changed
    /// one marked changed. A MIP filter mode is first kept at point filtering for a texture pack's texture with MIP
    /// levels.
    pub fn set_stage(&mut self, setting: StageSetting) {
        let setting = match setting {
            StageSetting::MipFilterMode(mode) => {
                // a texture pack's texture is drawn smaller than its pixels: its MIP levels are used even where the
                // game asks for none
                let shift = if self.surface != 0 { self.host.surface_logical_shift(self.surface) } else { 0 };
                StageSetting::MipFilterMode(texture::mip_filter_mode(
                    mode,
                    self.surface != 0,
                    shift,
                    self.create_mipmaps,
                ))
            }
            other => other,
        };
        if self.frame_format == 0 {
            for i in 0..self.frame_count {
                let texture = self.frame_at(i);
                if texture != 0 {
                    self.with_frame(texture, |t| t.apply_stage(setting));
                }
            }
        } else {
            self.apply_stage(setting);
        }
    }

    /// The setting on this texture's own stage; marked changed when it changes it.
    fn apply_stage(&mut self, setting: StageSetting) {
        // stored only when it differs (the original's compare-and-set: a bias of -0.0 leaves 0.0)
        fn put<T: PartialEq>(slot: &mut T, value: T) -> bool {
            let changed = *slot != value;
            if changed {
                *slot = value;
            }
            changed
        }
        let s = &mut self.stage;
        let changed = match setting {
            StageSetting::AlphaMode(v) => put(&mut s.alpha_mode, v),
            StageSetting::ColorMode(v) => put(&mut s.color_mode, v),
            StageSetting::MagFilterMode(v) => put(&mut s.mag_filter_mode, v),
            StageSetting::MinFilterMode(v) => put(&mut s.min_filter_mode, v),
            StageSetting::MipFilterMode(v) => put(&mut s.mip_filter_mode, v),
            StageSetting::MipMapBias(v) => put(&mut s.mip_map_bias, v),
            StageSetting::TextureAddressingMode(v) => put(&mut s.texture_addressing_mode, v),
        };
        if changed {
            self.has_changed = true;
        }
    }

    /// `SetStageTexture(texture)` on every frame's stage (format 0) or the texture's.
    pub fn set_stage_texture(&mut self, texture: *mut c_void) {
        let mark = |t: &mut EeGeTexture| {
            if t.stage.texture != texture {
                t.stage.texture = texture;
                t.has_changed = true;
            }
        };
        if self.frame_format == 0 {
            for i in 0..self.frame_count {
                let frame = self.frame_at(i);
                if frame != 0 {
                    self.with_frame(frame, mark);
                }
            }
        } else {
            mark(self);
        }
    }

    /// `SetSurface`: a new surface (referenced; the old one's handle destroyed and the surface released, the new
    /// one's handle made, promotion cleared); `kErrorAlreadyExists` for the same surface.
    pub fn set_surface(&mut self, surface: usize) -> Result<(), i32> {
        if surface == self.surface {
            return Err(ALREADY_EXISTS);
        }
        let host = self.host;
        if self.surface != 0 {
            host.handle_destroyed(self.owner, self.surface);
            host.surface_release(self.surface);
        }
        self.surface = surface;
        host.surface_reference(surface);
        self.screen = host.surface_screen(surface);
        self.is_promoted = false;
        host.handle_created(self.owner, self.surface);
        self.has_changed = true;
        Ok(())
    }

    /// `Promote`: the current frame's texture promoted by the manager unless it is.
    ///
    /// # Safety
    /// `p` is live and not borrowed: the manager writes the promoted texture, which may be this one.
    pub unsafe fn promote(p: *mut Self) -> Result<(), i32> {
        let (host, frame, manager) = ((*p).host, (*p).frame_texture, (*p).manager);
        if (*p).current_frame(|t| t.is_promoted) {
            return Ok(());
        }
        match host.manager_promote(manager, frame) {
            OK => Ok(()),
            e => Err(e),
        }
    }

    /// `SetFrame(frame)`.
    pub fn set_frame(&mut self, frame: u32) {
        self.frame = frame;
        if self.frame_format == 0 {
            self.frame_texture = self.frame_at(frame);
        } else {
            let (u, v) = texture::frame_corner(frame, self.frames_per_row);
            self.corner = EeGeTexCoord { u, v };
        }
        self.has_changed = true;
    }

    /// `Dereference`: one reference dropped while others hold it; a managed texture at its last outside reference
    /// removed from its manager.
    ///
    /// # Safety
    /// `p` is live and not borrowed; it may be freed.
    pub unsafe fn dereference(p: *mut Self) {
        let (host, owner, manager, managed) = ((*p).host, (*p).owner, (*p).manager, (*p).is_managed);
        let count = host.texture_reference_count(owner);
        let (dereference, remove) = texture::dereference_decision(count, managed);
        if dereference {
            host.texture_release(owner);
        }
        if remove {
            // the original read `mManager` here, after the reference it dropped (one is left)
            host.manager_remove(manager, owner);
        }
    }

    /// `Load(file, description, screen, create_mipmaps, drop, frame_format)`: the decoded file's frames into
    /// surfaces of `screen`, one texture per frame (format 0) or a grid of cells in one surface (format 1).
    pub fn load(
        &mut self,
        file: usize,
        description: &mut EeGeSurfaceDescription,
        screen: usize,
        create_mipmaps: bool,
        num_mip_levels_to_drop: i32,
        frame_format: u32,
    ) -> Result<(), i32> {
        let host = self.host;
        let mut drop_levels = num_mip_levels_to_drop;
        let mut source: EeGeTexRect = [0.0; 4];
        let mut destination: EeGeTexRect = [0.0; 4];
        let mut result: i32;
        if self.surface != 0 {
            host.surface_release(self.surface);
            self.surface = 0;
        }
        if self.frame_format == 0 {
            for i in 1..self.frame_count {
                let frame = self.frame_at(i);
                if frame != 0 {
                    // GETexture's own Dereference
                    // SAFETY: a frame this texture holds referenced, distinct from it
                    unsafe { Self::dereference(host.texture(frame)) };
                }
            }
            self.frames = None;
        }
        self.num_mip_levels_to_drop = drop_levels as u32;
        self.create_mipmaps = create_mipmaps;
        let info = host.file_info(file);
        let (width, height, count) = (info.width, info.height, info.frame_count);
        result = OK;
        if frame_format == 0 {
            let owner = self.owner;
            self.frame_format = 0;
            self.frames = Some(vec![0; count as usize]);
            self.set_frame_entry(0, owner);
            self.frame_texture = owner;
            for i in 1..count as usize {
                let frame = host.texture_new(self.manager);
                self.set_frame_entry(i, frame);
            }
            let mut desc = *description;
            desc.width = width;
            desc.height = height;
            desc.m14 = 0;
            let plan = texture::frame_plan(width, height, create_mipmaps, drop_levels);
            drop_levels = plan.drop;
            desc.kind = plan.surface_type;
            desc.mip_level_count = plan.mip_level_count;
            let mut drop_desc = EeGeSurfaceDescription::default();
            if plan.has_drop {
                drop_desc = desc;
                drop_desc.width = plan.drop_width;
                drop_desc.height = plan.drop_height;
                drop_desc.kind = plan.drop_type;
                drop_desc.mip_level_count = plan.drop_mip_level_count;
                *description = drop_desc;
                self.mip_level_count = drop_desc.mip_level_count;
            }
            self.frame_count = count;
            for frame in 0..count {
                let mut surface = match host.create_surface(screen, &mut desc) {
                    Ok(surface) => surface,
                    Err(_) => {
                        // no surface for this frame: reported (the original set a stale pointer)
                        result = OUT_OF_MEMORY;
                        continue;
                    }
                };
                if self.store_frame(surface, file, frame) == OK {
                    let mut mip = surface;
                    for _ in 1..desc.mip_level_count {
                        let next = host.surface_attached(mip).unwrap_or(0);
                        let (w, h) = host.surface_size(mip);
                        source[2] = w as f32;
                        source[3] = h as f32;
                        let (w, h) = host.surface_size(next);
                        destination[2] = w as f32;
                        destination[3] = h as f32;
                        let copy = EeGeTexCopy { source: ge_rect(&source), destination: ge_rect(&destination) };
                        host.copy_with_filter(mip, next, &copy);
                        mip = next;
                    }
                }
                if drop_levels > 0 {
                    // the reduced surface replaces the frame's only when it was made
                    if let Ok(drop_surface) = host.create_surface(screen, &mut drop_desc) {
                        let mut target = drop_surface;
                        let mut mip = surface;
                        for _ in 0..drop_levels {
                            mip = host.surface_attached(mip).unwrap_or(0);
                        }
                        let mut j: i32 = 0;
                        while j < self.mip_level_count {
                            let (w, h) = host.surface_size(mip);
                            source[2] = w as f32;
                            source[3] = h as f32;
                            let copy = EeGeTexCopy { source: ge_rect(&source), destination: ge_rect(&source) };
                            host.copy_to(mip, target, &copy);
                            j += 1;
                            if j < self.mip_level_count {
                                mip = host.surface_attached(mip).unwrap_or(0);
                                target = host.surface_attached(target).unwrap_or(0);
                            }
                        }
                        host.surface_release(surface);
                        surface = drop_surface;
                    }
                }
                let texture = self.frame_at(frame);
                result = match self.with_frame(texture, |t| t.set_surface(surface)) {
                    Ok(()) => {
                        host.surface_release(surface);
                        OK
                    }
                    Err(e) => e,
                };
            }
        } else if frame_format == 1 {
            let grid = texture::grid_plan(count);
            self.frames_per_row = grid.frames_per_row;
            self.frame_uv_size = grid.uv_size;
            self.frame_texture = self.owner;
            self.frame_format = 1;
            self.frame_count = count;
            self.corner = EeGeTexCoord { u: 0.0, v: 0.0 };
            description.width = width;
            description.height = height;
            description.m14 = 0;
            // the file has one MIP level
            description.kind = SURFACE_TEXTURE;
            description.mip_level_count = 1;
            match host.create_surface(screen, description) {
                Err(e) => result = e,
                Ok(surface) => {
                    let per_row = self.frames_per_row;
                    description.width = per_row.wrapping_mul(width);
                    description.height = per_row.wrapping_mul(height);
                    match host.create_surface(screen, description) {
                        Err(e) => result = e,
                        Ok(grid_surface) => {
                            // a failed store or copy ends the loops (the surfaces are released below)
                            let mut i: u32 = 0;
                            while i < count && result == OK {
                                result = self.store_frame(surface, file, i);
                                if result == OK {
                                    let (w, h) = host.surface_size(surface);
                                    source = [0.0, 0.0, w as f32, h as f32];
                                    destination = texture::grid_cell(i, self.frames_per_row, w, h);
                                    let copy =
                                        EeGeTexCopy { source: ge_rect(&source), destination: ge_rect(&destination) };
                                    result = host.copy_to(surface, grid_surface, &copy);
                                }
                                i += 1;
                            }
                            if result == OK {
                                result = match self.set_surface(grid_surface) {
                                    Ok(()) => {
                                        host.surface_release(grid_surface);
                                        OK
                                    }
                                    Err(e) => e,
                                };
                            } else {
                                host.surface_release(grid_surface);
                            }
                        }
                    }
                    // the single-frame staging surface (the original leaked it on every path)
                    host.surface_release(surface);
                }
            }
        }
        if result == OK {
            Ok(())
        } else {
            Err(result)
        }
    }

    /// `Recreate(screen)`: the surface made again on `screen` with its description and logical shift.
    pub fn recreate(&mut self, screen: usize) -> Result<(), i32> {
        let host = self.host;
        self.screen = screen;
        let mut desc = host.surface_description(self.surface);
        let shift = host.surface_logical_shift(self.surface);
        host.surface_release(self.surface);
        self.surface = 0;
        let created = host.create_surface(self.screen, &mut desc)?;
        self.surface = created;
        host.set_surface_logical_shift(created, shift);
        Ok(())
    }

    // ---- the header's accessors

    /// `GetStage()`.
    pub fn stage(&self) -> &TextureStage {
        &self.stage
    }

    /// `GetFrameTopLeftCorner()`.
    pub fn corner(&self) -> EeGeTexCoord {
        self.corner
    }

    /// `GetFrameUVSize()`.
    pub fn frame_uv_size(&self) -> f32 {
        self.frame_uv_size
    }

    /// `GetFrame()`.
    pub fn frame(&self) -> u32 {
        self.frame
    }

    /// `GetFrameCount()`.
    pub fn frame_count(&self) -> u32 {
        self.frame_count
    }

    /// `GetFrameFormat()`: 0 one texture per frame, 1 a grid in one surface.
    pub fn frame_format(&self) -> u32 {
        self.frame_format
    }

    /// `GetFramesPerRow()`.
    pub fn frames_per_row(&self) -> u32 {
        self.frames_per_row
    }

    /// `GetCreateMIPMaps()`.
    pub fn create_mipmaps(&self) -> bool {
        self.create_mipmaps
    }

    /// `GetMipLevelCount()`.
    pub fn mip_level_count(&self) -> i32 {
        self.mip_level_count
    }

    /// `GetNumMipLevelsToDrop()`.
    pub fn num_mip_levels_to_drop(&self) -> u32 {
        self.num_mip_levels_to_drop
    }

    /// `SetNumMipLevelsToDrop(drop)`.
    pub fn set_num_mip_levels_to_drop(&mut self, drop: u32) {
        self.num_mip_levels_to_drop = drop;
    }

    /// `GetHasChanged()`.
    pub fn has_changed(&self) -> bool {
        self.has_changed
    }

    /// `SetHasChanged()` (true) or `ValidateChanges()` (false).
    pub fn set_has_changed(&mut self, changed: bool) {
        self.has_changed = changed;
    }

    /// `GetIsManaged()`.
    pub fn is_managed(&self) -> bool {
        self.is_managed
    }

    /// `SetIsManaged(managed)`.
    pub fn set_managed(&mut self, managed: bool) {
        self.is_managed = managed;
    }

    /// `GetIsPromoted()`.
    pub fn is_promoted(&self) -> bool {
        self.is_promoted
    }

    /// `SetIsPromoted(promoted)`.
    pub fn set_promoted(&mut self, promoted: bool) {
        self.is_promoted = promoted;
    }

    /// `GetIsCompressed()`.
    pub fn is_compressed(&self) -> bool {
        self.is_compressed
    }

    /// Whether the texture was loaded from the texture pack, and with how many more MIP levels dropped.
    pub fn pack(&self) -> (bool, i32) {
        (self.is_from_texture_pack, self.texture_pack_mip_levels)
    }

    /// `SetIsFromTexturePack(from_pack)`, `SetTexturePackMipLevels(levels)`.
    pub fn set_pack(&mut self, from_pack: bool, levels: i32) {
        self.is_from_texture_pack = from_pack;
        self.texture_pack_mip_levels = levels;
    }

    /// `GetSurface()`.
    pub fn surface(&self) -> usize {
        self.surface
    }

    /// `GetScreen()`.
    pub fn screen(&self) -> usize {
        self.screen
    }

    /// `GetManager()`.
    pub fn manager(&self) -> usize {
        self.manager
    }

    /// `GetData()`.
    pub fn data(&self) -> usize {
        self.data
    }

    /// The current frame's texture (`mFrameTexture`; this texture when unframed).
    pub fn frame_texture(&self) -> usize {
        self.frame_texture
    }

    /// The current frame's texture's surface (`GetFrameSurface()`).
    pub fn frame_surface(&self) -> usize {
        self.current_frame(|t| t.surface)
    }

    /// The current frame's texture's data (`GetFrameData()`).
    pub fn frame_data(&self) -> usize {
        self.current_frame(|t| t.data)
    }

    /// The current frame's texture's `GetIsCompressed()` and `GetIsPromoted()`.
    pub fn frame_flags(&self) -> (bool, bool) {
        self.current_frame(|t| (t.is_compressed, t.is_promoted))
    }

    /// `SetFrameData(data)`: the current frame's texture's data.
    pub fn set_frame_data(&mut self, data: usize) {
        self.with_frame(self.frame_texture, |t| t.data = data);
    }

    /// Whether the surface has no alpha (a 32-bit surface loaded without it: its file's alpha ignored).
    pub fn no_alpha(&self) -> bool {
        self.host.surface_description(self.surface).no_alpha
    }

    /// `GetFrameTexture(frame)`: frame `frame`'s texture in format 0, else the array's first (NULL without an array or
    /// past it: the original read past it).
    pub fn frame_texture_at(&self, frame: u32) -> usize {
        self.frame_at(if self.frame_format == 0 { frame } else { 0 })
    }
}

// ---- the DX7 plug-in's and the game's 2D glue's readers (lane r4-dx7 retires them with the plug-in)

/// A field the DX7 plug-in reads or writes (`ee_ge_tex_get` / [`EeGeTexture::set`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeGeTexVal {
    /// The current frame's texture's surface.
    FrameSurface,
    /// `mHasChanged` (set: true, or false for `ValidateChanges`).
    HasChanged,
}

/// A stage field (`ee_ge_tex_set_stage`): each `SetStage...` setter but the bias.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeGeTexStageField {
    AlphaMode,
    ColorMode,
    MagFilterMode,
    MinFilterMode,
    MipFilterMode,
    TextureAddressingMode,
}

impl EeGeTexStageField {
    /// The setting of this field to `mode`.
    pub fn with(self, mode: u32) -> StageSetting {
        match self {
            Self::AlphaMode => StageSetting::AlphaMode(mode),
            Self::ColorMode => StageSetting::ColorMode(mode),
            Self::MagFilterMode => StageSetting::MagFilterMode(mode),
            Self::MinFilterMode => StageSetting::MinFilterMode(mode),
            Self::MipFilterMode => StageSetting::MipFilterMode(mode),
            Self::TextureAddressingMode => StageSetting::TextureAddressingMode(mode),
        }
    }
}

impl EeGeTexture {
    /// A field written (the DX7 plug-in's `ValidateChanges`).
    ///
    /// # Safety
    /// `p` is live and not borrowed.
    pub unsafe fn set(p: *mut Self, field: EeGeTexVal, value: isize) {
        if field == EeGeTexVal::HasChanged {
            (*p).set_has_changed(value != 0);
        }
    }
}

/// A field read.
///
/// # Safety
/// `p` is live and not borrowed mutably.
pub unsafe fn ee_ge_tex_get(p: *mut EeGeTexture, field: EeGeTexVal) -> isize {
    let t = &*p;
    match field {
        EeGeTexVal::FrameSurface => t.frame_surface() as isize,
        EeGeTexVal::HasChanged => t.has_changed() as isize,
    }
}

/// `GetStage()`: the stage inside the object.
///
/// # Safety
/// `p` is live.
pub unsafe fn ee_ge_tex_stage(p: *mut EeGeTexture) -> *const TextureStage {
    &(*p).stage
}

/// `GetFrameTopLeftCorner()`: the corner inside the object.
///
/// # Safety
/// `p` is live.
pub unsafe fn ee_ge_tex_corner(p: *mut EeGeTexture) -> *const EeGeTexCoord {
    &(*p).corner
}

/// `GetFrameUVSize()`.
///
/// # Safety
/// `p` is live.
pub unsafe fn ee_ge_tex_frame_uv_size(p: *mut EeGeTexture) -> f32 {
    (*p).frame_uv_size
}

/// `Dereference`.
///
/// # Safety
/// `p` is live and not borrowed; it may be freed.
pub unsafe fn ee_ge_tex_dereference(p: *mut EeGeTexture) {
    EeGeTexture::dereference(p)
}

/// `SetStageAlphaMode` .. `SetStageTextureAddressingMode`.
///
/// # Safety
/// `p` is live and not borrowed.
pub unsafe fn ee_ge_tex_set_stage(p: *mut EeGeTexture, which: EeGeTexStageField, mode: u32) {
    (*p).set_stage(which.with(mode))
}

/// `SetStageMipMapBias(bias)`.
///
/// # Safety
/// `p` is live and not borrowed.
pub unsafe fn ee_ge_tex_set_stage_bias(p: *mut EeGeTexture, bias: f32) {
    (*p).set_stage(StageSetting::MipMapBias(bias))
}

#[cfg(test)]
#[path = "texobj_tex_tests.rs"]
mod tests;
