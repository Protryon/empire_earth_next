//! The database's media tables in Rust (game core lane, round 10; was EETerrainTable.cpp, EEButtonObject.cpp,
//! EEAnimal.cpp): the db loaders' read of a counted record file, the terrains (their load, the mesh textures' use
//! count and attach, the list-box previews, the dump), the cliff terrains, the button images (their load, the
//! texture's use count and reload) and the animal types (their load with their media and
//! sounds). The records and their copies are ee_data's (tables.rs), the use count pattern is ee_data's media.rs.
//!
//! Game core round 27: the objects are Rust allocations ([`EeGameTerrain`], [`EeGameCliff`], [`EeGameButton`],
//! [`EeGameTerrainColor`]); their C++ classes are views over them (never constructed in C++), and
//! the C++ calls the bodies made (textures, files, media) are ee_base's and ee_render's functions on the
//! objects' Rust parts (EEDataTextFile.cpp, which held their cases, is gone). The use counts' lock is one Rust
//! section (was that unit's `sDatabaseLock`).

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::cell::Cell;
use std::ffi::CString;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

use ee_base::fs::FileHandle;
use ee_base::math::types::GeColor;
use ee_base::ustring::UString;
use ee_data::db_tables::{animals, buttons, cliff_terrains, terrains, Animal};
use ee_data::media::{self, MediaLock, MediaUse};
use ee_data::tables::{
    animal_fields, button_file_name, cliff_terrain_fields, cliff_terrain_name, terrain_default, terrain_extra,
    terrain_texture_file, DbAnimal, DbButton, DbCliffTerrain, DbTerrain, EeDataButtonFields, EeDataCliffTerrainFields,
    EeDataName, EeDataTerrainExtra, EeDataTerrainFields,
};
use ee_render::ge::cppobj::HeldTexture;
use ee_render::ge::texobj::EeGeTextureDescription;
use ee_render::gestate::StageOperation;
use ee_render::gfx::raster::EeGfxTextureLoad;
use ee_render::renderer::terrain_state::{TerrainRender, TerrainTextureSet, TextureSetId};
use ee_render::renderer::textures::AnimatedTextureId;

use super::db_text::{file_close, file_open_read, file_read};
use super::persistent::Pf;
use super::rast::{set_texture_stages, StageSetting};
use super::P;

/// `kErrorOK`.
const DB_OK: i64 = 0;
/// LoadTexture's status for a missing button texture.
const DB_NO_TEXTURE: i32 = 3;
/// The texture stages' values (rust/render/gestate.h).
const DB_ADDRESSING_CLAMP: i64 = 0;
const DB_MIP_NONE: u32 = 0;
const DB_MIP_POINT: i64 = 1;
const DB_MIP_LINEAR: i64 = 2;
/// The colour palette (the original's .tga as PNG: RUST_PLAN D9).
const DB_PALETTE: &std::ffi::CStr = c"textures\\ColorPalette.png";
/// The terrain texture file name's room (the original's 256-byte buffer, its NUL included).
const DB_TEXTURE_NAME_ROOM: usize = 256;

// ---- the objects (Rust allocations; their C++ classes, ee/EEDatabaseTables.h, ee/EEButtonObject.h, ee/EEAnimal.h,
// ee/EETerrainColorTable.h, derive from these records and are never constructed in C++)

/// `EETerrainTable`'s members after its records.
#[allow(non_snake_case)]
pub struct EeGameTerrainMembers {
    pub mName: UString,
    /// The lead string: the texture file, numbered _1 .. _n.
    pub mTextureName: UString,
    pub mColor: GeColor,
    /// The renderer's textures, `[mColumns * row + column]` (mRows * mColumns; empty while unloaded). The media
    /// load and unload change them on a published terrain, so they are behind a lock.
    pub mTextures: std::sync::Mutex<Vec<Option<AnimatedTextureId>>>,
    /// The textures numbered over the table.
    pub mFirstTexture: i32,
    /// The mesh's texture set index (set on a published terrain).
    pub mTextureSetID: AtomicI32,
    /// Ambient unit class indices in the order defined by the terrain record.
    pub mUnitClasses: Box<[i32]>,
}

/// An `EETerrainTable` (db\dbterrain.dat's row): the record, the use count, the members. A terrain is filled while
/// its load owns it ([`terrain_new`]'s box) and is then published in `terrains()`; from there it is reached only
/// by shared reference ([`with_terrain`]): the record and the names are fixed, the textures and the texture set
/// change through a lock and an atomic.
pub struct EeGameTerrain {
    library: std::sync::Arc<ee_render::renderer::textures::TextureLibrary>,
    pub fields: EeDataTerrainFields,
    pub usage: MediaUse,
    pub members: EeGameTerrainMembers,
}

/// `EECliffTerrainTable`'s members after its record.
#[allow(non_snake_case)]
pub struct EeGameCliffMembers {
    pub mName: UString,
}

/// An `EECliffTerrainTable` (db\dbcliffterrain.dat's row).
pub struct EeGameCliff {
    pub fields: EeDataCliffTerrainFields,
    pub members: EeGameCliffMembers,
}

/// A command image owns one texture reference while loaded.
pub struct EeGameButton {
    fields: EeDataButtonFields,
    usage: MediaUse,
    name: CString,
    /// The button's reference to its texture (None while unloaded).
    texture: Mutex<Option<ButtonTexture>>,
}

/// An `EETerrainColorTable` (one colour of the terrain palette).
#[allow(non_snake_case)]
pub struct EeGameTerrainColor {
    pub mColor: GeColor,
}

/// A new string handle (`UString()`).
fn new_string() -> UString {
    UString::new()
}

/// `EEDbCopyName(name, from)`: the record's name copied in (`Copy(text, 0, length, 0, true)`).
fn copy_name(name: &mut UString, from: &EeDataName) {
    let b = from.as_bytes();
    if !b.is_empty() && name.is_allocated() {
        name.assign_bytes(b);
        name.compact();
    }
}

// ---- the record files and the use count

/// EEDbReadLeadRecords: opens the file, reads the count, calls `begin(count)` (false: no records), then for every
/// record `lead(index)` and `each(index, bytes)`; a failed read still hands the buffer on, and with `stop_on_error`
/// the loop ends after that record. Returns the last read status.
pub(super) fn read_records(
    file: FileHandle,
    size: usize,
    begin: &mut dyn FnMut(u32) -> bool,
    lead: &mut dyn FnMut(u32),
    each: &mut dyn FnMut(u32, &[u8]),
    stop_on_error: bool,
) -> i64 {
    let mut record = vec![0u8; size];
    let mut count: u32 = 0;
    let _ = file_open_read(file);
    let mut result = Pf(file).read_ulong(&mut count);
    if result == DB_OK && begin(count) {
        for i in 0..count {
            lead(i);
            let mut read: u32 = 0;
            result = file_read(file, &mut record, &mut read);
            each(i, &record);
            if stop_on_error && result != DB_OK {
                break;
            }
        }
    }
    let _ = file_close(file);
    result
}

/// The terrains' and buttons' lock (was EEDataTextFile.cpp's `sDatabaseLock`).
static TABLES_LOCK: ee_base::ts::ReentrantMutex = ee_base::ts::ReentrantMutex::new();

/// The tables' lock as the use count's lock.
struct TablesLock;

impl MediaLock for TablesLock {
    fn enter(&self) {
        TABLES_LOCK.enter();
    }
    fn leave(&self) {
        TABLES_LOCK.leave();
    }
    fn sleep(&self) {
        ee_base::plat_core::time::sleep(1);
    }
}

/// Stop at the first NUL in a database texture name.
fn before_nul(bytes: &[u8]) -> &[u8] {
    &bytes[..bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len())]
}

/// fprintf(file, "%s", text) on a media dump file (its stream).
fn print(file: FileHandle, text: &[u8], sim_world: &mut ee_sim::World) {
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    super::fwrite_bytes(file, &text[..end], sim_world);
}

fn use_count(usage: &MediaUse) -> u32 {
    usage.count()
}

// ---- the textures and surfaces (their C++ objects' Rust parts)

/// A button may outlive the manager that loaded its GE texture.
struct ButtonTexture {
    graphics: std::sync::Arc<ee_render::renderer::system::Graphics>,
    held: HeldTexture,
}

fn tex_dereference(texture: ButtonTexture) {
    // a live GE texture held by the database media tables
    crate::rts::graphics::release(&texture.graphics, crate::rts::graphics::Release::Texture(texture.held));
}

/// `gTexturePixelDepth`.
fn pixel_depth() -> u32 {
    super::records::with_settings(|s| s.mTextureBitDepth) as u32
}

/// The primary surface's width on the game's screen (`gRasterizer->GetPrimarySurface(gScreenIndex)->GetWidth()`).
fn screen_width() -> u32 {
    super::rast::rast().primary_surface().expect("an activated screen").logical_size(false)
}

// ---- the terrains

/// Read-only editor data captured as each terrain loads. No terrain pointers
/// escape or need to stay live while the editor inspects its ambient classes.
pub(crate) struct TerrainAmbient {
    pub(crate) color_type: i32,
    pub(crate) chance: i32,
    pub(crate) ambients_only: bool,
    pub(crate) classes: Box<[i32]>,
    name_id: i32,
}

impl TerrainAmbient {
    fn capture(terrain: &EeGameTerrain) -> Self {
        Self {
            color_type: terrain.fields.mColorType,
            chance: terrain.fields.mAmbientUnitChance,
            ambients_only: terrain.fields.mIsAmbientsOnly,
            classes: terrain.members.mUnitClasses.clone(),
            name_id: terrain.fields.mNameID,
        }
    }

    pub(crate) fn class(&self, index: i32) -> Option<i32> {
        self.classes.get(index as usize).copied()
    }
}

type TerrainTable = Vec<Option<std::sync::Arc<TerrainAmbient>>>;
static TERRAIN_AMBIENT: std::sync::RwLock<TerrainTable> = std::sync::RwLock::new(Vec::new());

pub(crate) fn editor_terrain(index: i32) -> Option<std::sync::Arc<TerrainAmbient>> {
    TERRAIN_AMBIENT.read().unwrap().get(index as usize)?.clone()
}

/// `EETerrainTable::Get(i)->mAmbientUnitChance` (0 if out of range).
pub(super) fn terrain_ambient_chance(i: i32) -> i32 {
    editor_terrain(i).map_or(0, |terrain| terrain.chance)
}

/// A loaded terrain's place in `terrains()` (`EETerrainTable::Get`'s index).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerrainIndex(u32);

#[cfg_attr(test, allow(dead_code))] // (the editor's calls)
impl TerrainIndex {
    /// The untyped handle the editor's calls carry: the index + 1 (0: none).
    pub(crate) fn handle(self) -> usize {
        self.0 as usize + 1
    }
    pub(crate) fn from_handle(handle: usize) -> Option<Self> {
        handle.checked_sub(1).map(|i| Self(i as u32))
    }
}

/// Run `f` with the loaded terrain `t`, by shared reference.
pub(crate) fn with_terrain<R>(t: TerrainIndex, f: impl FnOnce(&EeGameTerrain) -> R) -> R {
    with_published(terrains().at(t.0 as usize) as P, f)
}

/// Run `f` with the published terrain at `t`, by shared reference.
fn with_published<R>(t: P, f: impl FnOnce(&EeGameTerrain) -> R) -> R {
    assert_ne!(t, 0, "a published terrain");
    // SAFETY: `t` is a terrain `publish` handed out (`Box::into_raw`, its address exposed) and listed in
    // `terrains()`; only `terrain_unload` (or a test that made it) frees it, after taking it out of use. Once
    // published it is reached only here, by shared reference: its record and names are never written again and
    // its textures and texture set change through a `Mutex` and an atomic, so this borrow, nested or on another
    // thread, aliases no `&mut`; it cannot outlive `f`.
    f(unsafe { &*core::ptr::with_exposed_provenance::<EeGameTerrain>(t) })
}

/// A copy of a loaded terrain's record.
pub(crate) fn terrain_record(t: TerrainIndex) -> EeDataTerrainFields {
    with_terrain(t, |terrain| terrain.fields)
}

/// A terrain's textures, for one operation.
fn textures(terrain: &EeGameTerrain) -> std::sync::MutexGuard<'_, Vec<Option<AnimatedTextureId>>> {
    terrain.members.mTextures.lock().unwrap_or_else(|e| e.into_inner())
}

/// A published terrain at an index (any id; None for an empty row or past the table).
pub(crate) fn terrain_slot(i: usize) -> Option<TerrainIndex> {
    (!terrains().at(i).is_null()).then_some(TerrainIndex(i as u32))
}

/// `EETerrainTable::Get`: the loaded terrain at an index; None past the table, for an empty row or a negative id.
pub(crate) fn terrain_get(i: i32) -> Option<TerrainIndex> {
    terrain_slot(i as u32 as usize).filter(|&t| terrain_record(t).mID >= 0)
}

/// Capture the ambient classes in table order before the editor starts loading or unloading media.
#[cfg(not(test))]
pub(crate) fn editor_terrain_media(index: i32) -> Option<(usize, i32, Box<[i32]>)> {
    let handle = terrain_get(index)?.handle();
    let terrain = editor_terrain(index)?;
    Some((handle, terrain.name_id, terrain.classes.clone()))
}

/// A terrain's texture set (0 for none).
pub(super) fn terrain_texture_set_id(t: Option<TerrainIndex>) -> i32 {
    t.map_or(0, |t| with_terrain(t, |terrain| terrain.members.mTextureSetID.load(Ordering::Relaxed)))
}

pub(super) fn terrain_set_texture_set_id(t: TerrainIndex, id: i32) {
    with_terrain(t, |terrain| terrain.members.mTextureSetID.store(id, Ordering::Relaxed));
}

/// The terrain colours (`EETerrainColorTable`: the palette's pixels), made by `colors_load`, emptied by
/// `colors_unload`.
static TERRAIN_COLORS: std::sync::RwLock<Vec<EeGameTerrainColor>> = std::sync::RwLock::new(Vec::new());

fn terrain_colors() -> std::sync::RwLockReadGuard<'static, Vec<EeGameTerrainColor>> {
    TERRAIN_COLORS.read().unwrap_or_else(|e| e.into_inner())
}

/// The terrain colour `i` (black past the table).
pub(crate) fn terrain_color_at(i: u32) -> [f32; 3] {
    terrain_colors().get(i as usize).map_or([0.0; 3], |c| [c.mColor.red, c.mColor.green, c.mColor.blue])
}

/// `EETerrainTable::Get(i)->mColor`.
#[cfg_attr(test, allow(dead_code))]
pub(super) fn terrain_color(i: i32) -> GeColor {
    with_terrain(terrain_get(i).expect("a loaded terrain"), |terrain| terrain.members.mColor)
}

/// The terrain colours' count (`EETerrainColorTable::GetCount`).
pub(super) fn terrain_color_count() -> u32 {
    terrain_colors().len() as u32
}

/// `EETerrainColorTable::Get(i) != NULL`.
pub(super) fn terrain_color_exists(i: u32) -> bool {
    (i as usize) < terrain_colors().len()
}

/// The terrains' count (`EETerrainTable::GetNumTables`).
pub(super) fn terrains_len() -> u32 {
    terrains().len() as u32
}

/// `gDefaultTerrain`, as the host's 64-bit answer.
pub(super) fn default_terrain() -> i64 {
    super::globals::get!(gDefaultTerrain) as i64
}

/// `gFirstCliffTerrain`.
pub(super) fn first_cliff_terrain() -> i32 {
    super::globals::get!(gFirstCliffTerrain)
}

/// The cliff terrains' count (`EETerrainTable::GetNumCliffTerrains`).
pub(super) fn cliff_count() -> u32 {
    cliff_terrains().len() as u32
}

/// `EETerrainTable::GetCliff(i)`: the cliff terrain at an index.
pub(super) fn cliff_get(i: u32) -> P {
    cliff_terrains().at(i as usize) as P
}

/// A cliff terrain's record (`sCliffTable[i]`; None for an empty row or past the table).
pub(super) fn cliff_fields(i: u32) -> Option<EeDataCliffTerrainFields> {
    let c = cliff_terrains().at(i as usize);
    // SAFETY: a listed cliff terrain (its record first)
    (!c.is_null()).then(|| super::records::at_head_mut::<EeGameCliff>(c as P, 0).fields)
}

/// Each nonzero range is inclusive. Repeated classes affect the editor's
/// random selection, so preserve overlaps and the order of the three ranges.
fn ambient_classes(extra: &EeDataTerrainExtra) -> Box<[i32]> {
    extra
        .first
        .into_iter()
        .zip(extra.last)
        .filter(|&(first, last)| first != 0 && last != 0)
        .flat_map(|(first, last)| first..=last)
        .map(|id| id as i32)
        .collect()
}

/// `new EETerrainTable`: the record's defaults, no textures, no classes (owned until [`publish`]).
fn terrain_new(library: std::sync::Arc<ee_render::renderer::textures::TextureLibrary>) -> Box<EeGameTerrain> {
    let fields = terrain_default();
    Box::new(EeGameTerrain {
        library,
        fields,
        usage: MediaUse::default(),
        members: EeGameTerrainMembers {
            mName: new_string(),
            mTextureName: new_string(),
            mColor: GeColor { red: 1.0, green: 1.0, blue: 1.0 },
            mTextures: Default::default(),
            mFirstTexture: 0,
            mTextureSetID: AtomicI32::new(0),
            mUnitClasses: Box::default(),
        },
    })
}

/// A filled terrain handed out by address: from here on reached through [`with_terrain`].
fn publish(t: Box<EeGameTerrain>) -> P {
    Box::into_raw(t).expose_provenance()
}

/// Release the native strings. The terrain owns its textures and ambient class list.
fn terrain_free(mut t: EeGameTerrain) {
    let m = &mut t.members;
    super::wstr::free_narrow(&mut m.mName);
    super::wstr::free_narrow(&mut m.mTextureName);
}

/// Free a published terrain (out of use and out of the table).
fn terrain_delete(t: P) {
    if t == 0 {
        return;
    }
    terrain_free(*super::take_boxed::<EeGameTerrain>(t));
}

/// The terrain's texture of index `i` (`mTextures[i]`; none while unloaded).
fn texture_at(t: TerrainIndex, i: i32) -> Option<AnimatedTextureId> {
    with_terrain(t, |terrain| textures(terrain).get(i as u32 as usize).copied().flatten())
}

/// EETerrainTable::Load(FSFileSpec*): the terrains read (each after its texture file name), their textures numbered
/// over the table, the first named one the default terrain.
pub fn terrain_load(file: FileHandle, library: &std::sync::Arc<ee_render::renderer::textures::TextureLibrary>) -> i32 {
    super::globals::set!(gDefaultTerrain, -1);
    let base = Cell::new(0 as i32);
    // the terrain being read: owned by the load until its record is in, then published
    let terrain = Cell::new(None::<Box<EeGameTerrain>>);
    read_records(
        file,
        ee_data::tables::DbTerrain::SIZE,
        &mut |count| {
            terrains().resize(count as usize);
            *TERRAIN_AMBIENT.write().unwrap() = vec![None; count as usize];
            true
        },
        &mut |_| {
            let mut t = terrain_new(library.clone());
            let m = &mut t.members;
            m.mFirstTexture = base.get();
            if m.mTextureName.is_allocated() {
                let _ = m.mTextureName.load(&mut { file });
            }
            if let Some(stray) = terrain.replace(Some(t)) {
                terrain_free(*stray);
            }
        },
        &mut |i, record| {
            let mut terrain = terrain.take().expect("a terrain read before its record");
            let record = DbTerrain::from_bytes(record);
            terrain.fields = ee_data::tables::terrain_fields(&record);
            let extra = terrain_extra(&record);
            let m = &mut terrain.members;
            copy_name(&mut m.mName, &extra.name);
            m.mUnitClasses = ambient_classes(&extra);
            m.mColor = GeColor { red: extra.color[0], green: extra.color[1], blue: extra.color[2] };
            let fields = terrain.fields;
            if super::globals::get!(gDefaultTerrain) == -1 && m.mName.length() > 0 && fields.mID != -1 {
                super::globals::set!(gDefaultTerrain, fields.mID);
            }
            let ambient = TerrainAmbient::capture(&terrain);
            terrains().set(i as usize, core::ptr::with_exposed_provenance_mut(publish(terrain)));
            if let Some(slot) = TERRAIN_AMBIENT.write().unwrap().get_mut(i as usize) {
                *slot = Some(std::sync::Arc::new(ambient));
            }
            base.set(base.get().wrapping_add(fields.mNumTextures));
        },
        false,
    ) as i32
}

/// EETerrainTable::Unload: every terrain's textures released, the terrains destroyed, the table emptied.
pub fn terrain_unload() {
    let count = terrains().len();
    for i in 0..count {
        let t = terrains().at(i) as P;
        if t == 0 {
            continue;
        }
        with_published(t, |terrain| {
            for texture in textures(terrain).iter().flatten() {
                super::ro_models::release_loaded(&terrain.library, *texture);
            }
        });
        terrain_delete(t);
    }
    terrains().resize(0);
    TERRAIN_AMBIENT.write().unwrap().clear();
}

/// EETerrainTable::DumpAllLoadedMedia: each referenced terrain and each with a list-box preview.
pub fn terrain_dump(file: FileHandle, sim_world: &mut ee_sim::World) {
    print(file, b"\n\n**********Terrain Table*********\n\n", sim_world);
    let count = terrains().len() as u32;
    for i in 0..count {
        let Some(t) = terrain_get(i as i32) else {
            continue;
        };
        let line = with_terrain(t, |o| {
            let uses = use_count(&o.usage);
            (uses > 0).then(|| {
                let mut line = b"\t".to_vec();
                line.extend(o.members.mName.bytes());
                line.extend(format!(" has a media count of {}\n", uses as i32).bytes());
                line
            })
        });
        if let Some(line) = line {
            print(file, &line, sim_world);
        }
    }
}

/// Sets the terrain's textures (columns mirrored) into a texture set.
fn attach(t: TerrainIndex, set: &mut TerrainTextureSet) {
    let f = terrain_record(t);
    for y in 0..f.mRows {
        for x in 0..f.mColumns {
            let texture = texture_at(t, f.mColumns.wrapping_mul(y).wrapping_add(x));
            set.set((f.mColumns - x - 1) as u32, y as u32, texture);
        }
    }
}

/// EETerrainTable::Load(GETerrainMesh&) (`load`) and Unload(GETerrainMesh&): the first reference loads the textures
/// and attaches them to the map's terrain's texture set (`render`'s); the last detaches and releases them.
pub fn terrain_mesh(t: Option<TerrainIndex>, render: &mut TerrainRender, load: bool) {
    let Some(t) = t else {
        return;
    };
    with_terrain(t, |terrain| {
        let lock = TablesLock;
        let usage = &terrain.usage;
        let id = TextureSetId(terrain.members.mTextureSetID.load(Ordering::Relaxed) as u32);
        if load {
            let load_step = || {
                terrain_textures(t);
                Ok::<(), std::convert::Infallible>(())
            };
            let after = || {
                if let Some(set) = render.texture_set_mut(id) {
                    attach(t, set);
                }
            };
            let Ok(()) = media::acquire(usage, &lock, load_step, after, false);
        } else {
            let unload = || {
                let f = terrain.fields;
                if let Some(set) = render.texture_set_mut(id) {
                    for y in 0..f.mRows {
                        for x in 0..f.mColumns {
                            set.set(x as u32, y as u32, None);
                        }
                    }
                }
                let taken = std::mem::take(&mut *textures(terrain));
                for texture in taken.into_iter().flatten() {
                    super::ro_models::release_loaded(&terrain.library, texture);
                }
                true
            };
            media::release(usage, &lock, unload);
        }
    })
}

/// EETerrainTable::AttachTextures: the loaded textures (columns mirrored) into a texture set, once any load is done.
pub fn terrain_attach(t: TerrainIndex, texture_set: &mut TerrainTextureSet) {
    with_terrain(t, |terrain| {
        let lock = TablesLock;
        let usage = &terrain.usage;
        let attach_step = || {
            if use_count(usage) > 0 {
                attach(t, texture_set);
            }
        };
        media::locked(usage, &lock, attach_step);
    })
}

/// EETerrainTable::LoadTexture: one terrain texture (the renderer's, R4.5b step 5 part 2) with its terrain stage
/// modes (modulated, clamped, MIP bias -1; the filters are the terrain pass's sampler's). One use of it, released
/// with the terrain's textures.
pub fn terrain_texture(terrain: TerrainIndex, name: &str) -> Option<AnimatedTextureId> {
    let mip = if super::global_objects::with_settings(|p| p.mTrilinearFilter) { DB_MIP_LINEAR } else { DB_MIP_POINT };
    let load = EeGfxTextureLoad {
        pixel_depth: pixel_depth(),
        mip_levels_to_drop: super::records::with_settings(|s| s.mTerrainMIPLevelsToDrop) as u32,
        frame_format: 0,
        volatility: 1,
        use_pack: true,
        has_alpha: terrain_record(terrain).mHasAlpha,
        mip_maps: true,
        alpha_mode: StageOperation::Modulate,
        color_mode: StageOperation::Modulate,
        min_filter: 1,
        mag_filter: 1,
        mip_filter: mip as u32,
        mip_bias: -1.0,
        addressing: DB_ADDRESSING_CLAMP as u32,
    };
    with_terrain(terrain, |row| super::ro_models::load_animated(&row.library, name, &load))
}

/// A terrain texture's file: the terrain's texture name numbered _n before its extension (the original's 256-byte
/// buffer: at most 255 bytes kept).
fn texture_file(terrain: &EeGameTerrain, n: i32) -> String {
    let mut file = terrain_texture_file(terrain.members.mTextureName.bytes(), n);
    file.truncate(DB_TEXTURE_NAME_ROOM - 1);
    String::from_utf8_lossy(before_nul(&file)).into_owned()
}

/// The terrain list shows the first unit button for ambient-only terrain, otherwise texture 1.
#[cfg_attr(test, allow(dead_code))] // (the editor's calls)
pub(crate) fn terrain_preview_name(t: TerrainIndex, sim_world: &ee_sim::World) -> Option<String> {
    with_terrain(t, |terrain| preview_name(terrain, sim_world))
}

fn preview_name(terrain: &EeGameTerrain, sim_world: &ee_sim::World) -> Option<String> {
    // The shipped database uses Windows paths even on Unix. The PNG pack uses lowercase stems.
    let stem = |name: &str| {
        let file = name.rsplit(['\\', '/']).next()?;
        Some(std::path::Path::new(file).file_stem()?.to_str()?.to_ascii_lowercase())
    };
    if !terrain.fields.mIsAmbientsOnly || terrain.members.mUnitClasses.is_empty() {
        return stem(&texture_file(terrain, 1));
    }
    let first = terrain.members.mUnitClasses[0];
    let class = crate::tech_tree::objects::class_at(i64::from(first), sim_world);
    if class == 0 {
        return None;
    }
    let button = crate::gamecpp::records::with_class(class, |rec| rec.links.mButton, sim_world).raw();
    if button == 0 {
        return None;
    }
    stem(&buttons().lookup(button)?.name().to_string_lossy())
}

fn load_texture(t: TerrainIndex, n: i32) -> Option<AnimatedTextureId> {
    terrain_texture(t, &with_terrain(t, |terrain| texture_file(terrain, n)))
}

/// EETerrainTable::LoadTextures: every texture of the grid (numbered _n, from the last down).
pub fn terrain_textures(t: TerrainIndex) {
    let f = terrain_record(t);
    let count = f.mRows.wrapping_mul(f.mColumns) as u32 as usize;
    // (loaded outside the textures' lock: each load reads the terrain again)
    let loaded = (1..=count).rev().map(|n| load_texture(t, n as i32)).collect();
    with_terrain(t, |terrain| *textures(terrain) = loaded);
}

// ---- the cliff terrains

/// EECliffTerrainTable::Load: the cliff terrains (NULL for a row with a negative index); the first one noted.
pub fn cliff_load(file: FileHandle) -> i32 {
    let mut found = false;
    read_records(
        file,
        ee_data::tables::DbCliffTerrain::SIZE,
        &mut |count| {
            cliff_terrains().resize(count as usize);
            true
        },
        &mut |_| {},
        &mut |i, record| {
            let mut cliff = Box::new(EeGameCliff {
                fields: EeDataCliffTerrainFields::default(),
                members: EeGameCliffMembers { mName: new_string() },
            });
            let record = DbCliffTerrain::from_bytes(record);
            let p = if let Some(fields) = cliff_terrain_fields(&record) {
                cliff.fields = fields;
                copy_name(&mut cliff.members.mName, &cliff_terrain_name(&record));
                if !found {
                    super::globals::set!(gFirstCliffTerrain, i as i32);
                    found = true;
                }
                Box::into_raw(cliff).cast()
            } else {
                cliff_delete(Box::into_raw(cliff) as P);
                std::ptr::null_mut()
            };
            cliff_terrains().set(i as usize, p);
        },
        false,
    ) as i32
}

/// `delete cliff` (NULL: nothing).
fn cliff_delete(c: P) {
    if c != 0 {
        let mut c = super::take_boxed::<EeGameCliff>(c);
        super::wstr::free_narrow(&mut c.members.mName);
    }
}

/// EECliffTerrainTable::Unload: every cliff terrain destroyed, the table emptied; 0.
pub fn cliff_unload() -> i32 {
    let count = cliff_terrains().len();
    for i in 0..count {
        cliff_delete(cliff_terrains().at(i) as P);
    }
    cliff_terrains().resize(0);
    0
}

// ---- the button images

pub(crate) fn button_fields(button: P) -> Option<EeDataButtonFields> {
    buttons().lookup(button).map(|row| row.fields())
}

fn new_button(record: &[u8]) -> EeGameButton {
    let record = DbButton::from_bytes(record);
    let (fields, name) = (ee_data::tables::button_fields(&record), button_file_name(&record));
    EeGameButton {
        fields,
        usage: MediaUse::default(),
        name: CString::new(name.as_bytes()).expect("database names end at the first NUL"),
        texture: Mutex::new(None),
    }
}

/// One mip level dropped at 800 pixels wide or less.
fn button_mip_drop() -> i32 {
    if screen_width() > 800 {
        0
    } else {
        1
    }
}

impl Drop for EeGameButton {
    fn drop(&mut self) {
        if let Some(texture) = self.texture.get_mut().unwrap_or_else(|e| e.into_inner()).take() {
            tex_dereference(texture);
        }
    }
}

/// EEButtonObject::Load: the button images (stopping at the first read error).
pub fn button_load(file: FileHandle) -> i32 {
    read_records(
        file,
        ee_data::tables::DbButton::SIZE,
        &mut |count| {
            buttons().reset(count as usize);
            true
        },
        &mut |_| {},
        &mut |i, record| {
            let button = new_button(record);
            buttons().set(i as usize, button);
        },
        true,
    ) as i32
}

/// EEButtonObject::Unload: every button image destroyed, the table emptied.
pub fn button_unload() {
    buttons().reset(0);
}

/// EEButtonObject::DumpAllLoadedMedia: each referenced button image.
pub fn button_dump(file: FileHandle, sim_world: &mut ee_sim::World) {
    print(file, b"\n\n**********Button Database Table*********\n\n", sim_world);
    for row in buttons().snapshot() {
        let count = row.count() as i32;
        if count != 0 {
            let mut line = b"\t".to_vec();
            line.extend(row.name().to_bytes());
            line.extend(format!(" (filename) has a media count of {count}\n").bytes());
            print(file, &line, sim_world);
        }
    }
}

impl ee_data::db_tables::Button for EeGameButton {
    fn fields(&self) -> EeDataButtonFields {
        self.fields
    }
    fn name(&self) -> &std::ffi::CStr {
        &self.name
    }
    fn count(&self) -> u32 {
        self.usage.count()
    }

    fn load_media(&self, load: bool) -> i32 {
        let lock = TablesLock;
        if load {
            media::acquire(&self.usage, &lock, || button_load_texture(self), || {}, true).map_or(DB_NO_TEXTURE, |()| 0)
        } else {
            media::release(&self.usage, &lock, || {
                let held = self.texture.lock().unwrap_or_else(|e| e.into_inner()).take();
                if let Some(texture) = held {
                    tex_dereference(texture);
                }
                true
            });
            0
        }
    }
}

/// EEButtonObject::LoadTexture: the texture (a mip level dropped at 800 pixels wide or less, alpha for ids below 50).
fn button_load_texture(b: &EeGameButton) -> Result<(), MissingTexture> {
    let pixel_depth = pixel_depth();
    let mip_levels_to_drop = button_mip_drop();
    let fields = b.fields;
    let description = EeGeTextureDescription {
        surface_volatility: 1,
        frame_format: 0,
        pixel_depth,
        num_mip_levels_to_drop: mip_levels_to_drop,
        is_3d_renderable: false,
        is_transparency_enabled: false,
        has_alpha: fields.mID < 50,
        create_mipmaps: false,
        use_texture_pack: true,
    };
    let Some((texture, graphics)) = super::texture_manager::load(&b.name, &description) else {
        *b.texture.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return Err(MissingTexture);
    };
    *b.texture.lock().unwrap_or_else(|e| e.into_inner()) =
        Some(ButtonTexture { graphics, held: HeldTexture::reference(texture) });
    set_texture_stages(
        texture,
        &[
            StageSetting::MinFilterMode(0),
            StageSetting::MagFilterMode(0),
            StageSetting::MipFilterMode(DB_MIP_NONE),
            StageSetting::MipMapBias(0.0),
        ],
    );
    Ok(())
}

/// The button's texture is not in the data (the table's status 3).
struct MissingTexture;

/// Reload referenced button textures under the table lock and return the first error.
pub fn button_reload() -> i32 {
    let mut description = EeGeTextureDescription {
        surface_volatility: 1,
        frame_format: 0,
        pixel_depth: 16,
        num_mip_levels_to_drop: 0,
        is_3d_renderable: false,
        is_transparency_enabled: false,
        has_alpha: true,
        create_mipmaps: true,
        use_texture_pack: true,
    };
    let mut result = DB_OK;
    TABLES_LOCK.enter();
    description.pixel_depth = pixel_depth();
    description.create_mipmaps = false;
    description.num_mip_levels_to_drop = button_mip_drop();
    for row in buttons().snapshot() {
        if result != DB_OK {
            break;
        }
        if row.count() > 0 {
            description.has_alpha = row.fields().mID < 50;
            result = super::texture_manager::reload(row.name(), &description) as i64;
        }
    }
    TABLES_LOCK.leave();
    result as i32
}

// ---- the animal types

/// EEAnimal::Load: the animal types (any loaded ones unloaded first), each one's media and up to three sounds loaded.
pub fn animal_load(file: FileHandle) -> i32 {
    animal_unload();
    read_records(
        file,
        ee_data::tables::DbAnimal::SIZE,
        &mut |_| true,
        &mut |_| {},
        &mut |_, record| {
            let mut animal = Animal::default();
            let (fields, m) = animal_fields(&DbAnimal::from_bytes(record));
            animal.fields = fields;
            if m.media >= 0 {
                let media = crate::preload_media::media_get(m.media as u32 as u64);
                animal.media = media;
                if media != 0 {
                    crate::preload_media::media_load(media, true);
                }
            }
            for k in 0..3 {
                let sound =
                    if m.sounds[k] >= 0 { crate::preload_media::media_get(m.sounds[k] as u32 as u64) } else { 0 };
                if sound != 0 {
                    crate::preload_media::media_load(sound, true);
                    animal.sounds.push(sound);
                }
            }
            for k in 0..4 {
                if m.list[k] > 0 {
                    animal.list.push(m.list[k] as i32);
                }
            }
            animals().push(animal);
        },
        false,
    ) as i32
}

/// EEAnimal::Unload: every animal type destroyed (last first), the table emptied.
pub fn animal_unload() {
    for animal in animals().take().into_iter().rev() {
        for sound in animal.sounds.into_iter().rev() {
            crate::preload_media::media_load(sound, false);
        }
        if animal.media != 0 {
            crate::preload_media::media_load(animal.media, false);
        }
    }
}

// ---- the terrain colours

use ee_render::dx7::api::SurfaceDescription;

/// The colour palette's components to 0..1 (the original's constant 1/255).
const DC_COLOR_SCALE: f32 = 1.0 / 255.0;

/// `ESVERIFY_AT(ok, line)` (the C++ case's file and expression).
fn verify(ok: bool, line: u32) {
    if !ok {
        ee_base::error::verify("C:\\EEX\\Empire Earth\\Database\\EEDataTextFile.cpp", line, "a[0] != 0");
    }
}

/// EETerrainColorTable::Load: the terrain colours from the pixels of the colour palette texture (16 per row; each
/// component / 255); the texture load status.
pub fn colors_load(graphics: &ee_render::renderer::system::Graphics) -> i32 {
    let mut description = SurfaceDescription {
        mType: ee_render::gestate::SurfaceType::SystemMemory,
        mPixelFormat: ee_render::gestate::PixelFormatId::A8R8G8B8,
        mWidth: 16,
        mHeight: 16,
        mPixelDepth: 32,
        ..Default::default()
    };
    let (created, held) = super::gfxops_direct::create_surface(graphics, None, &mut description);
    verify(created == 0, 76);
    // the original's .tga as PNG (RUST_PLAN D9)
    let loaded = super::gfxops_direct::load_texture(graphics, held.as_ref().map(|held| held.shell()), DB_PALETTE);
    verify(loaded.is_ok(), 81);
    verify(loaded.is_ok(), 82);
    let result = loaded.unwrap_or_else(|error| error) as i64;
    verify(result == DB_OK, 84);
    let pixels = held.as_ref().and_then(|held| locked_pixels(graphics, held.shell()));
    if result == DB_OK {
        let Some(pixels) = pixels else {
            if let Some(held) = held {
                super::release_surface(graphics, held);
            }
            verify(false, 84);
            return 1;
        };
        let colors = pixels.into_iter().map(|pixel| EeGameTerrainColor {
            mColor: GeColor {
                red: ee_data::pixel::unpack_red(ee_data::pixel::PixelFormatId::A8R8G8B8, pixel) as f32 * DC_COLOR_SCALE,
                green: ee_data::pixel::unpack_green(ee_data::pixel::PixelFormatId::A8R8G8B8, pixel) as f32
                    * DC_COLOR_SCALE,
                blue: ee_data::pixel::unpack_blue(ee_data::pixel::PixelFormatId::A8R8G8B8, pixel) as f32
                    * DC_COLOR_SCALE,
            },
        });
        *TERRAIN_COLORS.write().unwrap_or_else(|e| e.into_inner()) = colors.collect();
    }
    if let Some(held) = held {
        super::release_surface(graphics, held);
    }
    result as i32
}

/// The pixels of `surface`, locked for the read (the loaders' palette and volcano reads).
pub(crate) fn locked_pixels(
    graphics: &ee_render::renderer::system::Graphics,
    surface: ee_render::ge::cppobj::SurfaceShell,
) -> Option<Vec<u32>> {
    super::gfxops_direct::surface_lock(graphics, surface, true);
    let pixels = super::surface_pixels(graphics, surface);
    super::gfxops_direct::surface_lock(graphics, surface, false);
    pixels
}

/// EETerrainColorTable::Unload: every colour destroyed, the table emptied.
pub fn colors_unload() {
    TERRAIN_COLORS.write().unwrap_or_else(|e| e.into_inner()).clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn the_surface_description_is_the_cpps() {
        assert_eq!(size_of::<SurfaceDescription>(), 9 * size_of::<u32>());
        assert_eq!(offset_of!(SurfaceDescription, mIs3DRenderable), size_of::<[u32; 8]>());
        assert_eq!(DB_PALETTE.to_bytes(), b"textures\\ColorPalette.png");
        assert_eq!(DC_COLOR_SCALE, 1.0f32 / 255.0f32);
    }

    #[test]
    fn command_metadata_is_copied_before_its_texture_owner_retires() {
        use ee_data::tables::DbButton;
        let mut row = vec![0; ee_data::tables::DbButton::SIZE];
        let id = offset_of!(DbButton, mID);
        row[id..id + 4].copy_from_slice(&417i32.to_le_bytes());
        let table = ee_data::db_tables::ButtonTable::default();
        table.reset(2);
        table.set(0, new_button(&row));
        let handle = table.at(0);
        let reader = table.lookup(handle).unwrap();
        let copy = reader.fields();
        assert_eq!(table.at(1), 0);
        table.set(0, new_button(&row));
        assert!(table.lookup(handle).is_none());
        table.reset(0);
        assert!(table.snapshot().is_empty());
        assert_eq!(reader.fields().mID, 417);
        assert_eq!(copy.mID, 417);
    }

    #[test]
    fn a_failed_button_load_reports_its_status_and_releases_its_use() {
        let mut runs = 0;
        let usage = MediaUse::default();
        let load = || {
            runs += 1;
            Err(7)
        };
        struct NoLock;
        impl MediaLock for NoLock {
            fn enter(&self) {}
            fn leave(&self) {}
            fn sleep(&self) {}
        }
        assert_eq!(media::acquire(&usage, &NoLock, load, || {}, true), Err(7));
        assert_eq!((runs, usage.count()), (1, 0));
    }

    #[test]
    fn a_c_text_stops_at_a_nul_and_a_texture_name_keeps_255_bytes() {
        assert_eq!(before_nul(b"ab\0cd"), b"ab");
        let mut long = terrain_texture_file(&[b'x'; 300], 1);
        long.truncate(DB_TEXTURE_NAME_ROOM - 1);
        assert_eq!(long.len(), 255);
    }

    #[test]
    fn terrain_snapshot_preserves_class_order_and_bounds_after_teardown() {
        let mut terrain = terrain_new(Default::default());
        terrain.fields.mNameID = 57;
        terrain.fields.mAmbientUnitChance = 12;
        terrain.fields.mIsAmbientsOnly = true;
        terrain.members.mUnitClasses = vec![9, 3, 9].into_boxed_slice();
        let t = publish(terrain);
        let snapshot = with_published(t, TerrainAmbient::capture);
        terrain_delete(t);
        assert_eq!((snapshot.name_id, snapshot.chance, snapshot.ambients_only), (57, 12, true));
        assert_eq!(snapshot.class(-1), None);
        assert_eq!(snapshot.class(0), Some(9));
        assert_eq!(snapshot.class(1), Some(3));
        assert_eq!(snapshot.class(2), Some(9));
        assert_eq!(snapshot.class(3), None);
    }

    #[test]
    fn a_terrain_is_made_with_its_defaults_and_freed() {
        let mut terrain = terrain_new(Default::default());
        assert_eq!(terrain.fields.mColorType, -1);
        let m = &mut terrain.members;
        assert_eq!((m.mColor.red, m.mColor.green, m.mColor.blue), (1.0, 1.0, 1.0));
        assert_eq!(m.mName.length(), 0);
        assert!(m.mTextures.get_mut().unwrap().is_empty() && m.mUnitClasses.is_empty());
        copy_name(&mut m.mName, &EeDataName(b"grass".to_vec()));
        assert_eq!(m.mName.bytes(), b"grass");
        copy_name(&mut m.mTextureName, &EeDataName(br"textures\BaseGrass_1.sst".to_vec()));
        let t = publish(terrain);
        assert_eq!(with_published(t, |o| o.fields.mColorType), -1);
        assert_eq!(with_published(t, |t| preview_name(t, &ee_sim::World::new())).as_deref(), Some("basegrass_1_1"));
        terrain_delete(t);
    }

    #[test]
    fn a_published_terrain_is_borrowed_shared_nested_and_from_two_threads() {
        let mut terrain = terrain_new(Default::default());
        terrain.fields.mRows = 2;
        let t = publish(terrain);
        // A nested borrow is the same shared terrain and sees the outer one's writes: neither is a `&mut`.
        with_published(t, |outer| {
            with_published(t, |inner| {
                assert!(std::ptr::eq(outer, inner));
                inner.members.mTextureSetID.store(5, Ordering::Relaxed);
            });
            assert_eq!(outer.members.mTextureSetID.load(Ordering::Relaxed), 5);
        });
        std::thread::scope(|s| {
            for _ in 0..2 {
                s.spawn(|| {
                    for _ in 0..250 {
                        with_published(t, |o| textures(o).push(None));
                        assert_eq!(with_published(t, |o| o.fields.mRows), 2);
                    }
                });
            }
        });
        assert_eq!(with_published(t, |o| textures(o).len()), 500);
        terrain_delete(t);
    }

    #[test]
    fn terrain_owns_ordered_ambient_ranges_including_repeated_classes() {
        let mut terrain = terrain_new(Default::default());
        let ranges = EeDataTerrainExtra { first: [7, 2, 8], last: [9, 2, 9], ..Default::default() };
        let classes = &mut terrain.members.mUnitClasses;
        *classes = ambient_classes(&ranges);
        assert_eq!(classes.as_ref(), &[7, 8, 9, 2, 8, 9]);
        *classes = ambient_classes(&EeDataTerrainExtra { first: [0, 1, 5], last: [2, 0, 4], ..Default::default() });
        assert!(classes.is_empty());
        terrain_free(*terrain);
    }
}
