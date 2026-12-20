//! `GETextureManager`: the cache of the old UI's 2D textures by name (the original's `std::map<UString, GETexture*>`,
//! in `strcmp` order), the texture search path (held), the lock, the screen and the memory footprint, with every
//! method of GETextureManager.cpp and its file helpers (the cache name's stem, the texture pack's file first, the
//! surface description a texture description asks for). The 3D renderer loads its own textures
//! (`renderer::texture_files`); this manager goes with the old UI (iced Phase 3).
//!
//! The manager owns its texture pack and reentrant lock. [`ManagerHost`] handles the search path,
//! files and textures. The generated texture counter remains process-wide in `managers.rs`.

use std::collections::BTreeMap;

// An owned guard lets host callbacks borrow the manager mutably and reenter the cache.
#[cfg(not(test))]
type TextureLock = std::sync::Arc<parking_lot::ReentrantMutex<()>>;
#[cfg(test)]
use tests::TextureLock;

use crate::dx7::api::Gx;
use crate::ge::cppobj::{ScreenShell, SurfaceShell};
use crate::ge::managers::{self, NOT_FOUND, OK};
use crate::ge::managers::{dump_line, next_after};
use crate::ge::texobj_tex::{StageSetting, TextureStage};
use crate::gestate::{PixelFormatId, SurfaceType};
use crate::openformats::find::FindError;
use crate::renderer::texture_files::{texture_stem, TexturePack};

/// The original's buffer for a made texture's name (`char theName[64]`).
const MADE_NAME_CAPACITY: usize = 64;
/// The original's buffer for a texture pack name (`char theBuffer[1024]`).
const PACK_NAME_CAPACITY: usize = 1024;
/// The texture manager's dump heading.
const TEXTURE_DUMP_HEADER: &[u8] = b"\n\n*********Texture Manager - Current Loaded Files In Memory*********\n\n";

/// `GESurfaceDescription`. The DX7 plug-in's `dx7::api::SurfaceDescription` mirrors it field for field; the two
/// convert by value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeGeSurfaceDescription {
    /// `mType`: 5 texture, 6 texture with a mip chain.
    pub kind: SurfaceType,
    pub pixel_format: PixelFormatId,
    pub surface_volatility: u32,
    pub width: u32,
    pub height: u32,
    /// `GETexture::Load` stores 0.
    pub m14: u32,
    /// Signed (GETexture::Load's mip loop: jl).
    pub mip_level_count: i32,
    pub pixel_depth: u32,
    pub is_3d_renderable: bool,
    pub is_transparency_enabled: bool,
    /// 32-bit surfaces only: !GETextureDescription::mHasAlpha.
    pub no_alpha: bool,
}

impl From<crate::dx7::api::SurfaceDescription> for EeGeSurfaceDescription {
    fn from(d: crate::dx7::api::SurfaceDescription) -> Self {
        Self {
            kind: d.mType,
            pixel_format: d.mPixelFormat,
            surface_volatility: d.mSurfaceVolatility,
            width: d.mWidth,
            height: d.mHeight,
            m14: d.m14,
            mip_level_count: d.mMipLevelCount,
            pixel_depth: d.mPixelDepth,
            is_3d_renderable: d.mIs3DRenderable,
            is_transparency_enabled: d.mIsTransparencyEnabled,
            no_alpha: d.mNoAlpha,
        }
    }
}

impl From<EeGeSurfaceDescription> for crate::dx7::api::SurfaceDescription {
    fn from(d: EeGeSurfaceDescription) -> Self {
        Self {
            mType: d.kind,
            mPixelFormat: d.pixel_format,
            mSurfaceVolatility: d.surface_volatility,
            mWidth: d.width,
            mHeight: d.height,
            m14: d.m14,
            mMipLevelCount: d.mip_level_count,
            mPixelDepth: d.pixel_depth,
            mIs3DRenderable: d.is_3d_renderable,
            mIsTransparencyEnabled: d.is_transparency_enabled,
            mNoAlpha: d.no_alpha,
        }
    }
}

/// `GETextureDescription`: what a texture load asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeGeTextureDescription {
    pub surface_volatility: u32,
    pub frame_format: u32,
    pub pixel_depth: u32,
    pub num_mip_levels_to_drop: i32,
    pub is_3d_renderable: bool,
    pub is_transparency_enabled: bool,
    pub has_alpha: bool,
    pub create_mipmaps: bool,
    pub use_texture_pack: bool,
}

/// A texture's load facts the manager reads (`GetIsFromTexturePack`, `GetTexturePackMipLevels`,
/// `GetNumMipLevelsToDrop`, `GetCreateMIPMaps`, `GetFrameFormat`, `GetFrameCount`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextureFacts {
    pub from_pack: bool,
    pub pack_mip_levels: i32,
    pub drop: u32,
    pub create_mipmaps: bool,
    pub frame_format: u32,
    pub frame_count: u32,
}

/// `GETexture::Load`'s arguments but the texture and the screen.
#[derive(Debug)]
pub struct TextureLoad<'a, F: ?Sized> {
    /// The decoded file.
    pub file: &'a F,
    /// The description `Load` reads and writes.
    pub description: &'a mut EeGeSurfaceDescription,
    pub create_mipmaps: bool,
    pub num_mip_levels_to_drop: i32,
    pub frame_format: u32,
}

/// The texture manager's file and texture operations. Cloning the search path retains it.
pub trait ManagerHost: Sync + Sized + 'static {
    /// The texture search path (`FSPath`, reference counted).
    type Path: Clone;
    /// The file a dump writes to.
    type DumpFile: Copy;
    /// A decoded texture file, held from its lookup to its load's end.
    type File;
    /// The `GETextureManager*` the textures know their manager by.
    type Manager: Copy;
    /// A `GETexture*`.
    type Texture: Copy + PartialEq;
    /// `fprintf(*(FSFileSpec*)file, "%s", text)`: the dump's heading or one of its lines.
    fn dump_text(&self, file: Self::DumpFile, text: &[u8]);
    /// `GEFindTextureFile(path, name, &file)`: the decoded file, or the lookup's status.
    fn find_file(&self, path: Option<&Self::Path>, name: &[u8]) -> Result<Self::File, FindError>;
    /// The decoded file freed (the original's `Close`).
    fn free_file(&self, file: Self::File);
    /// `new GETexture(manager)`.
    fn texture_new(&self, manager: Self::Manager) -> Self::Texture;
    /// `new GETexture(surface, manager)`.
    fn texture_new_on_surface(&self, manager: Self::Manager, surface: SurfaceShell) -> Self::Texture;
    /// `texture->mReferenceCount`.
    fn texture_reference_count(&self, texture: Self::Texture) -> u32;
    /// `texture->Reference()`.
    fn texture_reference(&self, texture: Self::Texture);
    /// `texture->UReferenceCounter::Dereference()`.
    fn texture_release(&self, gx: &mut dyn Gx, texture: Self::Texture);
    /// `texture->Dereference()` (GETexture's own: it may remove the texture from its manager).
    fn texture_dereference(&self, manager: &mut EeGeTextureManager<Self>, gx: &mut dyn Gx, texture: Self::Texture);
    /// `texture->Load(load's file, *load's description, screen, ...)`: its status.
    fn texture_load(
        &self,
        manager: &mut EeGeTextureManager<Self>,
        gx: &mut dyn Gx,
        texture: Self::Texture,
        load: TextureLoad<'_, Self::File>,
        screen: Option<ScreenShell>,
    ) -> i32;
    /// The texture's load facts.
    fn texture_facts(&self, texture: Self::Texture) -> TextureFacts;
    /// `SetIsFromTexturePack(from_pack)` and `SetTexturePackMipLevels(levels)`.
    fn set_texture_pack(&self, texture: Self::Texture, from_pack: bool, levels: i32);
    /// `SetNumMipLevelsToDrop(drop)`.
    fn set_texture_drop(&self, texture: Self::Texture, drop: u32);
    /// `SetIsManaged(true)`.
    fn set_texture_managed(&self, texture: Self::Texture);
    /// `SetIsPromoted(true)`.
    fn set_texture_promoted(&self, texture: Self::Texture);
    /// `texture->SetLogicalShift(shift)`.
    fn set_texture_logical_shift(&self, texture: Self::Texture, shift: u32);
    /// `texture->GetStage()`.
    fn texture_stage(&self, texture: Self::Texture) -> TextureStage;
    /// `texture->SetStage...(value, -1)`.
    fn set_texture_stage(&self, texture: Self::Texture, setting: StageSetting);
    /// `texture->GetFrameTexture(frame)` (None for NULL).
    fn texture_frame(&self, texture: Self::Texture, frame: u32) -> Option<Self::Texture>;
    /// The texture's surface's facts into `desc` (`EeGeTexture::surface_description`).
    fn texture_surface_description(&self, texture: Self::Texture, desc: &mut EeGeSurfaceDescription);
    /// `texture->Recreate(screen)`: its status.
    fn texture_recreate(&self, gx: &mut dyn Gx, texture: Self::Texture, screen: Option<ScreenShell>) -> i32;
    /// `texture->GetAllocatedSize()`.
    fn texture_allocated_size(&self, texture: Self::Texture) -> u32;
    /// The texture pack's log line of a texture named `name` with `dropped` MIP levels dropped.
    fn texture_pack_log(&self, texture: Self::Texture, name: &[u8], dropped: i32);
}

/// `kStageOpModulate`, `kMipFilterPoint`, `kAddressingClamp` (rust/render/gestate.h).
const STAGE_OP_MODULATE: u32 = 2;
const MIP_FILTER_POINT: u32 = 1;
const ADDRESSING_CLAMP: u32 = 0;

/// The texture manager.
pub struct EeGeTextureManager<H: ManagerHost> {
    host: &'static H,
    /// The `GETextureManager*` the textures know their manager by (set once its owner holds it).
    owner: Option<H::Manager>,
    /// `mTextures`: name -> texture (the cache's reference).
    textures: BTreeMap<Vec<u8>, H::Texture>,
    lock: TextureLock,
    /// `mTexturePath` (referenced).
    path: Option<H::Path>,
    /// `mScreen`.
    screen: Option<ScreenShell>,
    /// `mMemoryFootprint`: the cached textures' `GetAllocatedSize`s.
    footprint: u32,
    /// The texture pack (`GETextureManager`'s statics `sTexturePackDirectory` and the rest).
    pack: TexturePack,
}

/// The name the game's glue knows the manager by: the manager over the game's host.
#[cfg(not(test))]
pub type TextureManager = EeGeTextureManager<GameManagerHost>;

/// The game's objects: a path an `FSPath`, a file ee_openformats' decoded texture, a texture
/// a `cppobj` shell over its [`EeGeTexture`](crate::ge::texobj_tex::EeGeTexture).
#[cfg(not(test))]
pub struct GameManagerHost;

#[cfg(not(test))]
mod game_host {
    use super::*;
    use crate::ge::cppobj::{self, TextureShell};
    use crate::ge::texobj_tex::EeGeTexture;
    use ee_base::fs::path_obj::SharedPath;
    use ee_base::fs::FileHandle;
    use ee_base::png::PngTexture;

    fn tex(texture: TextureShell) -> cppobj::Edit<EeGeTexture> {
        texture.get()
    }

    impl ManagerHost for GameManagerHost {
        type Path = SharedPath;
        type DumpFile = FileHandle;

        type File = PngTexture;
        type Manager = cppobj::ManagerShell;
        type Texture = TextureShell;

        fn dump_text(&self, file: FileHandle, text: &[u8]) {
            managers::write_dump(file, text)
        }
        fn find_file(&self, path: Option<&SharedPath>, name: &[u8]) -> Result<PngTexture, FindError> {
            crate::openformats::find::find_texture_in_path(path.map(|path| &**path), name)
        }
        fn free_file(&self, file: PngTexture) {
            drop(file);
        }
        fn texture_new(&self, manager: cppobj::ManagerShell) -> TextureShell {
            cppobj::made::texture_make(manager)
        }
        fn texture_new_on_surface(&self, manager: cppobj::ManagerShell, surface: SurfaceShell) -> TextureShell {
            cppobj::made::texture_make_on_surface(surface, manager)
        }
        fn texture_reference_count(&self, texture: TextureShell) -> u32 {
            texture.shared().count()
        }
        fn texture_reference(&self, texture: TextureShell) {
            texture.shared().reference();
        }
        fn texture_release(&self, gx: &mut dyn Gx, texture: TextureShell) {
            texture.shared().release(gx);
        }
        fn texture_dereference(&self, manager: &mut EeGeTextureManager<Self>, gx: &mut dyn Gx, texture: TextureShell) {
            let handles = texture.get().handles();
            handles.dereference_with(gx, |gx, owner, texture| {
                assert_eq!(owner, manager.owner());
                let _ = manager.remove(gx, texture);
            });
        }
        fn texture_load(
            &self,
            _manager: &mut EeGeTextureManager<Self>,
            gx: &mut dyn Gx,
            texture: TextureShell,
            load: TextureLoad<'_, PngTexture>,
            screen: Option<ScreenShell>,
        ) -> i32 {
            let TextureLoad { file, description, create_mipmaps, num_mip_levels_to_drop, frame_format } = load;
            let load = TextureLoad {
                file: file as &dyn crate::ge::texobj_tex::TextureFile,
                description,
                create_mipmaps,
                num_mip_levels_to_drop,
                frame_format,
            };
            match tex(texture).load(gx, load, screen) {
                Ok(()) => OK,
                Err(e) => e,
            }
        }
        fn texture_facts(&self, texture: TextureShell) -> TextureFacts {
            let t = tex(texture);
            let (from_pack, pack_mip_levels) = t.pack();
            TextureFacts {
                from_pack,
                pack_mip_levels,
                drop: t.num_mip_levels_to_drop(),
                create_mipmaps: t.create_mipmaps(),
                frame_format: t.frame_format(),
                frame_count: t.frame_count(),
            }
        }
        fn set_texture_pack(&self, texture: TextureShell, from_pack: bool, levels: i32) {
            tex(texture).set_pack(from_pack, levels);
        }
        fn set_texture_drop(&self, texture: TextureShell, drop: u32) {
            tex(texture).set_num_mip_levels_to_drop(drop);
        }
        fn set_texture_managed(&self, texture: TextureShell) {
            tex(texture).set_managed(true);
        }
        fn set_texture_promoted(&self, texture: TextureShell) {
            tex(texture).set_promoted(true);
        }
        fn set_texture_logical_shift(&self, texture: TextureShell, shift: u32) {
            tex(texture).set_logical_shift(shift);
        }
        fn texture_stage(&self, texture: TextureShell) -> TextureStage {
            *tex(texture).stage()
        }
        fn set_texture_stage(&self, texture: TextureShell, setting: StageSetting) {
            tex(texture).set_stage(setting);
        }
        fn texture_frame(&self, texture: TextureShell, frame: u32) -> Option<TextureShell> {
            tex(texture).frame_texture_at(frame)
        }
        fn texture_surface_description(&self, texture: TextureShell, desc: &mut EeGeSurfaceDescription) {
            tex(texture).surface_description(desc);
        }
        fn texture_recreate(&self, gx: &mut dyn Gx, texture: TextureShell, screen: Option<ScreenShell>) -> i32 {
            match tex(texture).recreate(gx, screen) {
                Ok(()) => OK,
                Err(e) => e,
            }
        }
        fn texture_allocated_size(&self, texture: TextureShell) -> u32 {
            tex(texture).allocated_size()
        }
        fn texture_pack_log(&self, texture: TextureShell, name: &[u8], dropped: i32) {
            tex(texture).pack_log(name, dropped);
        }
    }
}

/// The surface description a texture description asks for (`GESurfaceDescriptionFor`): its depth, format and alpha;
/// the volatility and the two flags copied; the rest as `d` had them.
pub fn surface_description_for(t: &EeGeTextureDescription, d: &mut EeGeSurfaceDescription) {
    let (depth, format, no_alpha) = managers::surface_format(t.pixel_depth, t.has_alpha);
    d.pixel_depth = depth;
    d.pixel_format = format;
    d.no_alpha = no_alpha;
    d.surface_volatility = t.surface_volatility;
    d.is_3d_renderable = t.is_3d_renderable;
    d.is_transparency_enabled = t.is_transparency_enabled;
}

/// A name through the original's fixed buffer (`capacity` bytes with its NUL): its first `capacity - 1` bytes up to a
/// NUL.
fn buffered(mut name: Vec<u8>, capacity: usize) -> Vec<u8> {
    name.truncate(capacity - 1);
    name.truncate(name.iter().position(|&b| b == 0).unwrap_or(name.len()));
    name
}

use ee_base::ustring::until_nul as text;

/// A status as a result.
fn status(code: i32) -> Result<(), i32> {
    if code == OK {
        Ok(())
    } else {
        Err(code)
    }
}

/// A texture's file found (and decoded) by [`EeGeTextureManager::find_uncached`]: for `stem`, from the pack or not.
pub struct FoundTexture<F> {
    stem: Vec<u8>,
    file: F,
    from_pack: bool,
}

impl<H: ManagerHost> EeGeTextureManager<H> {
    /// `GETextureManager(path)`: the manager the textures know as `owner`, the path referenced, its lock made,
    /// loading through `pack`.
    pub fn new(host: &'static H, owner: Option<H::Manager>, path: Option<&H::Path>, pack: TexturePack) -> Box<Self> {
        let path = path.cloned();
        let lock = TextureLock::default();
        Box::new(Self { host, owner, textures: BTreeMap::new(), lock, path, screen: None, footprint: 0, pack })
    }

    /// The handle the textures know this manager by.
    fn owner(&self) -> H::Manager {
        self.owner.expect("a manager its owner holds")
    }

    /// The handle the textures know this manager by, once its owner holds it (`GETextureManager*`).
    pub fn set_owner(&mut self, owner: H::Manager) {
        self.owner = Some(owner);
    }

    /// The texture pack the loads use.
    pub fn pack(&self) -> &TexturePack {
        &self.pack
    }

    /// `SetTexturePack`: the texture pack the next loads use.
    pub fn pack_mut(&mut self) -> &mut TexturePack {
        &mut self.pack
    }

    /// Whether the cache holds a texture loaded as `name` (`LoadTexture` would return it, not load it).
    pub fn holds(&self, name: &[u8]) -> bool {
        self.textures.contains_key(&name[..texture_stem(name)])
    }

    /// `GEFindCachedTextureFile`: a cached texture's files, the pack's first when it was loaded from there (the
    /// original's when the pack's are gone).
    fn find_cached(&self, name: &[u8], from_pack: bool) -> Result<H::File, FindError> {
        if from_pack {
            if let Some(packed) = self.pack.pack_name(name) {
                if let Ok(file) = self.host.find_file(self.path.as_ref(), &buffered(packed, PACK_NAME_CAPACITY)) {
                    return Ok(file);
                }
            }
        }
        self.host.find_file(self.path.as_ref(), text(name))
    }

    /// `SetTexturePackSizes`: a texture just loaded from the pack with `mips` more levels dropped than the caller asked.
    fn set_pack_sizes(&self, tex: H::Texture, mips: i32) {
        self.host.set_texture_pack(tex, true, mips);
        let drop = self.host.texture_facts(tex).drop;
        let (new_drop, shift) = self.pack.pack_sizes(drop, mips);
        self.host.set_texture_drop(tex, new_drop);
        self.host.set_texture_logical_shift(tex, shift);
    }

    /// `GETexture::Load(file, *description, mScreen, ...)`.
    fn load_texture(&mut self, gx: &mut dyn Gx, tex: H::Texture, load: TextureLoad<'_, H::File>) -> i32 {
        self.host.texture_load(self, gx, tex, load, self.screen)
    }

    /// The cache's removal of `tex` (named `key`) at its reference count: released and uncached when the cache's
    /// reference is the last.
    fn remove_entry(&mut self, gx: &mut dyn Gx, key: &[u8], tex: H::Texture) -> Result<(), i32> {
        let count = self.host.texture_reference_count(tex);
        let (remove, result) = managers::remove_decision(count);
        if remove {
            let size = self.host.texture_allocated_size(tex);
            self.footprint = self.footprint.wrapping_sub(size);
            self.host.texture_release(gx, tex);
            self.textures.remove(key);
        }
        status(result)
    }

    /// `DumpAllLoadedMedia(file)`.
    pub fn dump(&self, file: H::DumpFile) {
        let host = self.host;
        let _guard = self.lock.lock_arc();
        host.dump_text(file, TEXTURE_DUMP_HEADER);
        let mut at: Option<Vec<u8>> = None;
        while let Some((key, tex)) = next_after(&self.textures, at.as_deref()) {
            let count = host.texture_reference_count(tex) as i32;
            host.dump_text(file, text(&dump_line("texture", &key, count)));
            at = Some(key);
        }
    }

    /// `GetMemoryFootprint`.
    pub fn footprint(&self) -> u32 {
        self.footprint
    }

    /// `GetScreen`.
    pub fn screen(&self) -> Option<ScreenShell> {
        self.screen
    }

    /// `SetScreen(screen)`.
    pub fn set_screen(&mut self, screen: Option<ScreenShell>) {
        self.screen = screen;
    }

    /// The texture path the manager holds referenced.
    pub fn texture_path(&self) -> Option<&H::Path> {
        self.path.as_ref()
    }

    /// `GetTextureCount`.
    pub fn count(&self) -> usize {
        self.textures.len()
    }

    /// `GetTextureAt(index)`: the cache's texture at `index` in name order.
    pub fn texture_at(&self, index: usize) -> Option<H::Texture> {
        self.textures.values().nth(index).copied()
    }

    /// `LoadTexture(name, description)`: the cached texture of `name`'s stem, or one loaded from its file (the
    /// texture pack's first when the description takes it); None without a file or for a failed load.
    pub fn load(&mut self, gx: &mut dyn Gx, name: &[u8], t: &EeGeTextureDescription) -> Option<H::Texture> {
        self.load_found(gx, name, t, None)
    }

    /// `LoadTexture`'s file search and decode, without the graphics system: the file `load_found` would read for
    /// `name` (the pack's first when the description takes it), None when the texture is cached or has no file.
    /// The caller keeps the manager's calls serialized until `load_found` takes the file.
    pub fn find_uncached(&self, name: &[u8], t: &EeGeTextureDescription) -> Option<FoundTexture<H::File>> {
        let _guard = self.lock.lock_arc();
        let name = text(name);
        let stem = &name[..texture_stem(name)];
        if self.textures.contains_key(stem) {
            return None;
        }
        self.find_stem(stem, t)
    }

    fn find_stem(&self, stem: &[u8], t: &EeGeTextureDescription) -> Option<FoundTexture<H::File>> {
        let host = self.host;
        if t.use_texture_pack {
            if let Some(packed) = self.pack.enabled_pack_name(stem) {
                if let Ok(file) = host.find_file(self.path.as_ref(), &buffered(packed, PACK_NAME_CAPACITY)) {
                    return Some(FoundTexture { stem: stem.to_vec(), file, from_pack: true });
                }
            }
        }
        let file = host.find_file(self.path.as_ref(), stem).ok()?;
        Some(FoundTexture { stem: stem.to_vec(), file, from_pack: false })
    }

    /// [`Self::load`] with the file [`Self::find_uncached`] found (and decoded) before the graphics system was
    /// taken: a file found for another name, or one the cache no longer needs, is freed and the search made here.
    pub fn load_found(
        &mut self,
        gx: &mut dyn Gx,
        name: &[u8],
        t: &EeGeTextureDescription,
        found: Option<FoundTexture<H::File>>,
    ) -> Option<H::Texture> {
        let host = self.host;
        let _guard = self.lock.lock_arc();
        let name = text(name);
        let stem = name[..texture_stem(name)].to_vec();
        let mut tex = self.textures.get(&stem).copied();
        let found = match found {
            Some(found) if tex.is_none() && found.stem == stem => Some(found),
            Some(found) => {
                host.free_file(found.file);
                None
            }
            None => None,
        };
        if tex.is_none() {
            let (file, from_pack) = match found.or_else(|| self.find_stem(&stem, t)) {
                Some(FoundTexture { file, from_pack, .. }) => (Some(file), from_pack),
                None => (None, false),
            };
            if let Some(file) = file {
                let mut description = EeGeSurfaceDescription::default();
                surface_description_for(t, &mut description);
                let made = host.texture_new(self.owner());
                let (pack_drop, drop, mipmaps) =
                    self.pack.load_plan(t.create_mipmaps, t.num_mip_levels_to_drop, from_pack);
                if self.load_texture(
                    gx,
                    made,
                    TextureLoad {
                        file: &file,
                        description: &mut description,
                        create_mipmaps: mipmaps,
                        num_mip_levels_to_drop: drop,
                        frame_format: t.frame_format,
                    },
                ) == OK
                {
                    if from_pack {
                        self.set_pack_sizes(made, pack_drop);
                        host.texture_pack_log(made, &stem, drop);
                    }
                    self.textures.insert(stem, made);
                    let size = host.texture_allocated_size(made);
                    self.footprint = self.footprint.wrapping_add(size);
                    host.set_texture_managed(made);
                    tex = Some(made);
                } else {
                    host.texture_release(gx, made);
                }
                host.free_file(file);
            }
        }
        tex
    }

    /// `MakeTexture(surface)`: a texture over `surface`, cached under the next made name, modulating, point
    /// filtered, clamped.
    pub fn make(&mut self, surface: SurfaceShell) -> H::Texture {
        let host = self.host;
        let _guard = self.lock.lock_arc();
        let tex = host.texture_new_on_surface(self.owner(), surface);
        let name = buffered(managers::next_made_texture_name(), MADE_NAME_CAPACITY);
        self.textures.insert(name, tex);
        for setting in [
            StageSetting::AlphaMode(STAGE_OP_MODULATE),
            StageSetting::ColorMode(STAGE_OP_MODULATE),
            StageSetting::MinFilterMode(1),
            StageSetting::MagFilterMode(1),
            StageSetting::MipFilterMode(MIP_FILTER_POINT),
            StageSetting::MipMapBias(0.0),
            StageSetting::TextureAddressingMode(ADDRESSING_CLAMP),
        ] {
            host.set_texture_stage(tex, setting);
        }
        host.set_texture_managed(tex);
        tex
    }

    /// `PromoteTexture(texture)`.
    pub fn promote(&mut self, texture: H::Texture) {
        self.host.set_texture_promoted(texture);
    }

    /// `RefreshAllTextures`: every cached texture loaded again from its files (the pack's first when it came from
    /// there), its frames' stages kept; one without files made again on the screen. The last status.
    pub fn refresh_all(&mut self, gx: &mut dyn Gx) -> Result<(), i32> {
        let host = self.host;
        let mut result = OK;
        let mut frames: Vec<Option<H::Texture>> = Vec::new();
        let mut description = EeGeSurfaceDescription::default();
        let _guard = self.lock.lock_arc();
        let mut at: Option<Vec<u8>> = None;
        while let Some((key, tex)) = next_after(&self.textures, at.as_deref()) {
            let cached = host.texture_facts(tex);
            if let Ok(file) = self.find_cached(&key, cached.from_pack) {
                host.texture_surface_description(tex, &mut description);
                let frame_count = |host: &H| host.texture_facts(tex).frame_count as usize;
                let count = frame_count(host);
                if count > 1 {
                    if count > frames.len() {
                        frames.resize(count, None);
                    }
                    for (i, frame) in frames.iter_mut().enumerate().take(count).skip(1) {
                        *frame = host.texture_frame(tex, i as u32);
                        host.texture_reference(frame.expect("a frame's texture"));
                    }
                }
                let facts = host.texture_facts(tex);
                let drop = (facts.drop as i32).wrapping_add(facts.pack_mip_levels);
                if self.load_texture(
                    gx,
                    tex,
                    TextureLoad {
                        file: &file,
                        description: &mut description,
                        create_mipmaps: facts.create_mipmaps,
                        num_mip_levels_to_drop: drop,
                        frame_format: facts.frame_format,
                    },
                ) == OK
                    && facts.from_pack
                {
                    self.set_pack_sizes(tex, facts.pack_mip_levels);
                }
                let count = frame_count(host);
                for i in 1..count {
                    // a frame past the list (a reload that added frames) was the original's stale read
                    let frame = frames.get(i).copied().flatten().expect("a frame's texture");
                    let stage = host.texture_stage(frame);
                    for setting in [
                        StageSetting::AlphaMode(stage.alpha_mode),
                        StageSetting::ColorMode(stage.color_mode),
                        StageSetting::MagFilterMode(stage.mag_filter_mode),
                        StageSetting::MinFilterMode(stage.min_filter_mode),
                        StageSetting::MipFilterMode(stage.mip_filter_mode),
                        StageSetting::MipMapBias(stage.mip_map_bias),
                        StageSetting::TextureAddressingMode(stage.texture_addressing_mode),
                    ] {
                        host.set_texture_stage(tex, setting);
                    }
                    host.texture_dereference(self, gx, frame);
                }
                // the original's file Close result (always kErrorOK for the in-memory file it read)
                result = OK;
                host.free_file(file);
            } else {
                result = host.texture_recreate(gx, tex, self.screen);
            }
            at = Some(key);
        }
        status(result)
    }

    /// `ReloadTexture(name, description)`: the cached texture `name` loaded again from its files.
    pub fn reload(&mut self, gx: &mut dyn Gx, name: &[u8], t: &EeGeTextureDescription) -> Result<(), i32> {
        let host = self.host;
        let _guard = self.lock.lock_arc();
        let name = text(name).to_vec();
        match self.textures.get(&name).copied() {
            None => Err(NOT_FOUND),
            Some(tex) => {
                let cached = host.texture_facts(tex);
                let found = self.find_cached(&name, cached.from_pack).map_err(|error| match error {
                    FindError::NotFound => ee_base::fs::Error::NotFound.code(),
                    FindError::Invalid { .. } => ee_base::fs::Error::Failed.code(),
                });
                found.map(|file| {
                    let mut description = EeGeSurfaceDescription::default();
                    surface_description_for(t, &mut description);
                    let size = host.texture_allocated_size(tex);
                    self.footprint = self.footprint.wrapping_sub(size);
                    let facts = host.texture_facts(tex);
                    let mipmaps = t.create_mipmaps || (facts.from_pack && facts.create_mipmaps);
                    let loaded = self.load_texture(
                        gx,
                        tex,
                        TextureLoad {
                            file: &file,
                            description: &mut description,
                            create_mipmaps: mipmaps,
                            num_mip_levels_to_drop: t.num_mip_levels_to_drop.wrapping_add(facts.pack_mip_levels),
                            frame_format: t.frame_format,
                        },
                    );
                    if loaded == OK && facts.from_pack {
                        self.set_pack_sizes(tex, facts.pack_mip_levels);
                    }
                    if loaded == OK {
                        let size = host.texture_allocated_size(tex);
                        self.footprint = self.footprint.wrapping_add(size);
                    }
                    // the original's file Close result (always kErrorOK for the in-memory file it read)
                    host.free_file(file);
                })
            }
        }
    }

    /// `RemoveAllTextures`: every texture whose cache reference is its last released; the last refusal.
    pub fn remove_all(&mut self, gx: &mut dyn Gx) -> Result<(), i32> {
        let mut result = Ok(());
        let _guard = self.lock.lock_arc();
        let mut at: Option<Vec<u8>> = None;
        while let Some((key, tex)) = next_after(&self.textures, at.as_deref()) {
            if let Err(e) = self.remove_entry(gx, &key, tex) {
                result = Err(e);
            }
            at = Some(key);
        }
        result
    }

    /// `RemoveTexture(texture)`: released when the cache's reference is its last; `NOT_FOUND` when not cached.
    pub fn remove(&mut self, gx: &mut dyn Gx, texture: H::Texture) -> Result<(), i32> {
        let _guard = self.lock.lock_arc();
        let key = self
            .textures
            .iter()
            .find(|(_, cached)| **cached == texture)
            .map(|(key, _)| key.clone())
            .ok_or(NOT_FOUND)?;
        self.remove_entry(gx, &key, texture)
    }

    /// `SetTexturePath(path)`: the old path released, the new one referenced.
    pub fn set_path(&mut self, path: Option<&H::Path>) {
        drop(self.path.take());
        self.path = path.cloned();
    }

    /// `UpdateMIPFilterMode(mode)`: every texture filtering between MIP levels set to `mode`.
    pub fn update_mip_filter(&mut self, mode: u32) {
        let host = self.host;
        let _guard = self.lock.lock_arc();
        let mut at: Option<Vec<u8>> = None;
        while let Some((key, tex)) = next_after(&self.textures, at.as_deref()) {
            if host.texture_stage(tex).mip_filter_mode != 0 {
                host.set_texture_stage(tex, StageSetting::MipFilterMode(mode));
            }
            at = Some(key);
        }
    }
}

impl<H: ManagerHost> EeGeTextureManager<H> {
    /// `~GETextureManager`: every texture it can release released (their surfaces through `gx`), the path
    /// released, the lock destroyed.
    pub fn destroy(mut self, gx: &mut dyn Gx) {
        let _ = self.remove_all(gx);
        drop(self.path.take());
    }
}

#[cfg(test)]
#[path = "texobj_tests.rs"]
mod tests;
