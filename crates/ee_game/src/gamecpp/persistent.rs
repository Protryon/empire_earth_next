//! The persistent helpers' file layer (game core lane, round 9): an `FSFile`'s typed reads and writes with the
//! overload the C++ called, each one case of EESaveLoad.cpp's `EECore9OpC` ([`super::EeGameCpp`]'s lane C section).
//! A value crosses by its address (a member's, as the C++ read into it, or a Rust local's), so the bytes in the file
//! are the C++'s own: `unsigned long` and `long` as 4 bytes on every data model (FSFile's `Read(long&)` and
//! `Write(const long&)`), `float`, `bool`, `unsigned short`, `signed char`, `unsigned char` as themselves.
//!
//! The bodies over it: [`super::persist_world`] (EEPWorldHelper.cpp), [`super::persist_save`] (EESaveLoad.cpp,
//! EEGameStateLoader.cpp), [`super::persist_parts`] (the players', header's, multiplayer, calamity and checksum chunks).

use ee_sim::world::game_hooks::SharedWorld;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ee_base::fs::spec::MemoryFile;
use ee_base::fs::{FileHandle, FsFile, FsWrite};
use ee_base::math::types::Ge3DPoint;
use ee_data::value_codecs::{point_3d_load, point_3d_save};
use ee_render::gfx::manager_obj::EeGfxEffectManager;

use super::persist_save::{
    PS_TAG_CALAMITIES, PS_TAG_CAMERA, PS_TAG_CHECKSUM, PS_TAG_EFFECTS, PS_TAG_ENVIRONMENT, PS_TAG_MAP,
    PS_TAG_MULTIPLAYER, PS_TAG_PLAYERS, PS_TAG_SCENARIO, PS_TAG_SEED, PS_TAG_WORLD,
};
use super::P;
use ee_base::fs::ResultCode as _;

/// `kErrorOK`.
pub(super) const PF_OK: i64 = 0;
/// `kErrorFailed`.
pub(super) const PF_FAILED: i64 = 9;
/// `kErrorBeyondEnd`.
pub(super) const PF_BEYOND_END: i64 = 0xa;

/// An `FSFile*` (any of its kinds: the memory file of a save, a file spec).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pf(pub FileHandle);

// (c_long/c_ulong: 32 bits on Windows, 64 on LP64)
#[allow(clippy::unnecessary_cast)]
impl Pf {
    pub(super) fn f(self) -> FileHandle {
        self.0
    }
    /// `Read(unsigned long&)`
    pub fn read_ulong(self, v: &mut u32) -> i64 {
        self.f().read_u32().store_in(v) as i64
    }
    /// `Read(long&)`
    pub fn read_long(self, v: &mut i32) -> i64 {
        self.f().read_i32().store_in(v) as i64
    }
    /// `Read(unsigned short&)`
    pub fn read_u16(self, v: &mut u16) -> i64 {
        self.f().read_u16().store_in(v) as i64
    }
    /// `Read(signed char&)`
    pub fn read_i8(self, v: &mut i8) -> i64 {
        let mut b = *v as u8;
        let r = self.f().read_u8().store_in(&mut b);
        *v = b as i8;
        r as i64
    }
    /// `Read(unsigned char&)`
    pub fn read_u8(self, v: &mut u8) -> i64 {
        self.f().read_u8().store_in(v) as i64
    }
    /// `Read(float&)`
    pub fn read_f32(self, v: &mut f32) -> i64 {
        self.f().read_f32().store_in(v) as i64
    }
    /// `Read(bool&)`
    pub fn read_bool(self, v: &mut bool) -> i64 {
        self.f().read_bool().store_in(v) as i64
    }
    /// `Read(char*, length, read)`: the result and the count read
    pub fn read_chars(self, out: &mut [u8]) -> (i64, u32) {
        match self.f().read_text(out) {
            Ok(n) => (0, n as u32),
            Err(e) => (e.code() as i64, 0),
        }
    }
    /// `Write(const unsigned long&)` (4 bytes)
    pub fn write_ulong(self, v: u32) -> i64 {
        self.f().write_i32(v as u32 as i32).code() as i64
    }
    /// `Write(const long&)` (4 bytes)
    pub fn write_long(self, v: i32) -> i64 {
        self.f().write_i32(v as i32).code() as i64
    }
    /// `Write(const unsigned short&)`
    pub fn write_u16(self, v: u16) -> i64 {
        self.f().write_u16(v).code() as i64
    }
    /// `Write(const signed char&)`
    pub fn write_i8(self, v: i8) -> i64 {
        self.f().write_u8(v as u8).code() as i64
    }
    /// `Write(const unsigned char&)`
    pub fn write_u8(self, v: u8) -> i64 {
        self.f().write_u8(v).code() as i64
    }
    /// `Write(const float&)`
    pub fn write_f32(self, v: f32) -> i64 {
        self.f().write_f32(v).code() as i64
    }
    /// `Write(const bool&)`
    pub fn write_bool(self, v: bool) -> i64 {
        self.f().write_bool(v).code() as i64
    }
    /// `Write(const char*, length, written)`: the result and the count written
    pub fn write_chars_count(self, data: &[u8]) -> (i64, u32) {
        match self.f().write_text(data) {
            Ok(n) => (0, n as u32),
            Err(e) => (e.code() as i64, 0),
        }
    }
    /// `Open(access)`
    pub fn open(self, access: i64) -> i64 {
        self.f().open(access as u32).code() as i64
    }
    /// `Close()`
    pub fn close(self) -> i64 {
        self.f().close().code() as i64
    }
    /// `GetIsOpen()`
    pub fn is_open(self) -> bool {
        self.f().is_open()
    }
}

// ------------------------------------------------------------------------- the saved-game persistents by kind
// (player/tech round 10: was EESaveLoad.cpp's EEPersistentCall, a C++ switch on the tag over these bodies)
//
// A chunk is a Rust allocation reached by its handle, only through [`chunk`]: a shared reference. What a load or
// a restore changes in it is an atomic or behind a lock.

/// `EEPTGeneric<unsigned long>` (ee/EEPersistentTemplates.h): the seed chunk.
#[repr(C)]
struct SeedChunk {
    tag: i32,
    value: AtomicU32,
}

/// `EEPTRestorable<GE3DPoint>`: the camera chunk.
#[repr(C)]
struct CameraChunk {
    tag: i32,
    value: Mutex<Ge3DPoint>,
}

/// `EEPChecksum` (EEPersistent, ESChecksum; player/tech round 13: a Rust allocation): the tag, the Rust set (owned).
#[repr(C)]
struct ChecksumChunk {
    tag: i32,
    rust: Mutex<ee_base::error::checksum::ErrorChecksum>,
}

/// `EEPTPRestorable<T>`: a chunk holding a restorable game object (the map, scenario, effects, environment; player/
/// tech round 13: a Rust allocation, the object made and deleted by its C++ class: Empire Earth.cpp's St cases).
#[repr(C)]
struct ObjectChunk {
    tag: i32,
    object: *mut c_void,
    owned: AtomicBool,
    // Borrowed map saves use the session that supplied the map.
    world_owner: Option<&'static crate::sim_world::WorldCell>,
}

/// `EEPWorldHelper` (ee/EEPWorldHelper.h): the tag, the scenario manager, the plain members (EESaveLoad.cpp's
/// static_assert pins the offsets).
#[repr(C)]
struct WorldChunk {
    tag: i32,
    scenario: AtomicUsize,
    fields: Mutex<super::persist_world::EePWorldHelperFields>,
    // Runtime owner, after the complete legacy payload. Never serialized.
    source: Option<&'static crate::sim_world::WorldCell>,
}

/// The chunks Rust allocates (player/tech round 11: were C++ `new`s): the seed (`EEPTGeneric<unsigned long>`), the
/// camera (`EEPTRestorable<GE3DPoint>`), the world (`EEPWorldHelper`; live camera when saving, empty when loading) and the
/// multiplayer (`EEPMultiplayerHelper`: its tag alone).
pub fn new_seed(value: u32) -> P {
    Box::into_raw(Box::new(SeedChunk { tag: PS_TAG_SEED as i32, value: AtomicU32::new(value) })) as P
}
pub fn new_camera(value: Ge3DPoint) -> P {
    Box::into_raw(Box::new(CameraChunk { tag: PS_TAG_CAMERA as i32, value: Mutex::new(value) })) as P
}
pub fn new_world(
    source: Option<(
        &'static crate::sim_world::WorldCell,
        &ee_sim::world::camera_targets::CameraTargets,
        &ee_sim::World,
    )>,
) -> P {
    let p = Box::into_raw(Box::new(WorldChunk {
        tag: PS_TAG_WORLD as i32,
        scenario: AtomicUsize::new(0),
        fields: Default::default(),
        source: source.map(|(owner, _, _)| owner),
    }));
    if let Some((owner, camera, sim_world)) = source {
        super::persist_world::ee_gamecpp_pwh_from_world(
            owner,
            p.cast(),
            super::records::world_handle(&sim_world.shared) as *mut c_void,
            camera,
            sim_world,
        );
    } else {
        super::persist_world::ee_gamecpp_pwh_init(p.cast());
    }
    p as P
}
pub fn new_multiplayer() -> P {
    Box::into_raw(Box::new(PS_TAG_MULTIPLAYER as i32)) as P
}

/// `new EEPChecksum(verbose)`: an empty checksum chunk.
pub fn new_checksum(verbose: bool) -> P {
    let rust = Mutex::new(ee_base::error::checksum::ErrorChecksum::new(verbose));
    Box::into_raw(Box::new(ChecksumChunk { tag: PS_TAG_CHECKSUM as i32, rust })) as P
}

/// A live chunk of this module's (or persist_parts.rs') kind `T` by its handle, shared.
fn chunk<'a, T>(p: P) -> &'a T {
    super::records::ref_of(core::ptr::with_exposed_provenance::<T>(p))
}

/// A checksum chunk's set (`static_cast<ESChecksum*>(chunk)->mRust`), for one operation.
pub fn with_checksum<R>(p: P, f: impl FnOnce(&mut ee_base::error::checksum::ErrorChecksum) -> R) -> R {
    f(&mut chunk::<ChecksumChunk>(p).rust.lock().unwrap_or_else(|e| e.into_inner()))
}

/// A world helper's scenario manager (`EEPWorldHelper::mScenarioManager`; 0: none).
pub(super) fn world_scenario(p: P) -> P {
    chunk::<WorldChunk>(p).scenario.load(Ordering::Relaxed)
}

/// Set a world helper's scenario manager.
pub(super) fn set_world_scenario(p: P, scenario: P) {
    chunk::<WorldChunk>(p).scenario.store(scenario, Ordering::Relaxed);
}

/// A world helper's plain members, for one operation.
pub(super) fn with_world_fields<R>(p: P, f: impl FnOnce(&mut super::persist_world::EePWorldHelperFields) -> R) -> R {
    f(&mut chunk::<WorldChunk>(p).fields.lock().unwrap_or_else(|e| e.into_inner()))
}

/// The delete op of the object a template chunk of tag `tag` holds.
fn delete_object_for_tag(
    tag: i64,
    object: P,
    world_owner: Option<&crate::sim_world::WorldCell>,
    sim_world: &mut ee_sim::World,
) {
    match tag {
        PS_TAG_MAP => {
            super::app_direct_ops::st_delete_map(
                world_owner.expect("owned map chunk retains its world owner"),
                object,
                sim_world,
            );
        }
        PS_TAG_SCENARIO => {
            super::app_direct_ops::st_delete_scenario(
                world_owner.expect("owned scenario chunk retains its world owner"),
                object,
                sim_world,
            );
        }
        PS_TAG_EFFECTS => {
            super::app_direct_ops::st_delete_effects(object, sim_world);
        }
        PS_TAG_ENVIRONMENT => {
            super::delete_environment(world_owner.expect("weather load destination"), object, sim_world)
        }
        _ => {}
    }
}

/// The game state and restored chunks use the same owning manager slot.
pub(super) fn new_effect_manager(
    owner: &'static crate::sim_world::WorldCell,
    session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
) -> *mut super::fx_world::EffectSlot {
    super::fx_world::new_slot(EeGfxEffectManager::new(
        owner,
        crate::graphics_owner::media().models,
        session.effect_resources().clone(),
    ))
}

/// `new EEPTPRestorable<T>(object, tag)`: a template chunk holding (and owning) `object`.
pub(super) fn new_object_chunk(owner: &'static crate::sim_world::WorldCell, tag: i64, object: P) -> P {
    object_chunk(tag, object, true, Some(owner))
}

pub(super) fn borrowed_map(object: P, owner: &'static crate::sim_world::WorldCell) -> P {
    object_chunk(PS_TAG_MAP, object, false, Some(owner))
}

pub(super) fn borrowed_scenario(object: P, owner: &'static crate::sim_world::WorldCell) -> P {
    object_chunk(PS_TAG_SCENARIO, object, false, Some(owner))
}

fn owned_map(object: P, owner: &'static crate::sim_world::WorldCell) -> P {
    object_chunk(PS_TAG_MAP, object, true, Some(owner))
}

fn object_chunk(tag: i64, object: P, owned: bool, world_owner: Option<&'static crate::sim_world::WorldCell>) -> P {
    let owned = AtomicBool::new(owned);
    Box::into_raw(Box::new(ObjectChunk { tag: tag as i32, object: object as *mut c_void, owned, world_owner })) as P
}

/// The registry is global, but the objects it constructs belong to the
/// session restoring the save. Defer manager allocation until that session
/// is available, without retaining it in the registry.
enum LoadItem {
    Ready(P),
    Scenario,
    Map,
    Effects,
    Environment,
}

impl LoadItem {
    fn create(&self, destination: LoadDestination<'_>, sim_world: &mut ee_sim::World) -> P {
        match self {
            Self::Ready(item) => *item,
            Self::Scenario => object_chunk(
                PS_TAG_SCENARIO,
                super::new_scenario_manager(destination.owner, sim_world),
                true,
                Some(destination.owner),
            ),
            Self::Map => {
                owned_map(super::map_more::map_new_empty(destination.owner, sim_world) as P, destination.owner)
            }
            Self::Effects => new_object_chunk(
                destination.owner,
                PS_TAG_EFFECTS,
                new_effect_manager(destination.owner, destination.session.clone()) as P,
            ),
            Self::Environment => new_object_chunk(
                destination.owner,
                PS_TAG_ENVIRONMENT,
                super::weather::new_manager(destination.session.environment.clone()),
            ),
        }
    }
}

static TYPES: ee_base::fs::persistent_list::PersistentList<LoadItem> =
    ee_base::fs::persistent_list::PersistentList::new();

pub(super) fn register_type(tag: i64, _sim_world: &ee_sim::World) {
    let create: fn() -> LoadItem = match tag {
        PS_TAG_SEED => || LoadItem::Ready(new_seed(0)),
        PS_TAG_CAMERA => || LoadItem::Ready(new_camera(Ge3DPoint::default())),
        PS_TAG_WORLD => || LoadItem::Ready(new_world(None)),
        PS_TAG_PLAYERS => || LoadItem::Ready(super::persist_parts::new_players(None)),
        PS_TAG_CALAMITIES => || LoadItem::Ready(super::persist_parts::new_calamities()),
        PS_TAG_CHECKSUM => || LoadItem::Ready(new_checksum(true)),
        PS_TAG_MULTIPLAYER => || LoadItem::Ready(new_multiplayer()),
        PS_TAG_MAP => || LoadItem::Map,
        PS_TAG_SCENARIO => || LoadItem::Scenario,
        PS_TAG_EFFECTS => || LoadItem::Effects,
        PS_TAG_ENVIRONMENT => || LoadItem::Environment,
        _ => return,
    };
    TYPES.register(tag as i32, create);
}

pub(super) fn unregister_types() {
    TYPES.clear();
}

const _: () = assert!(
    std::mem::offset_of!(SeedChunk, value) == size_of::<i32>()
        && std::mem::offset_of!(CameraChunk, value) == size_of::<i32>()
        && std::mem::offset_of!(ObjectChunk, object) == size_of::<usize>()
        && std::mem::offset_of!(ObjectChunk, owned) == 2 * size_of::<usize>()
);

/// A template chunk's object (`EEPTPRestorable<T>::mObject`).
fn object(p: *mut c_void) -> *mut c_void {
    chunk_object(p as P) as *mut c_void
}

/// `EEEffectManager::mRust` (its one member, at offset 0: no vtable; EESaveLoad.cpp's static_assert).
fn effects_rust(m: *mut c_void) -> Option<&'static EeGfxEffectManager> {
    super::fx_world::manager_in(m as P)
}

/// A live (or NULL) saved-game persistent's tag.
pub fn tag_of(p: P) -> i32 {
    if p == 0 {
        0
    } else {
        *chunk::<i32>(p)
    }
}

/// A seed chunk's value (`EEPTGeneric<unsigned long>::mValue`).
pub fn seed_value(p: P) -> u32 {
    chunk::<SeedChunk>(p).value.load(Ordering::Relaxed)
}

/// A camera chunk's point (`EEPTRestorable<GE3DPoint>::mValue`).
pub fn camera_value(p: P) -> Ge3DPoint {
    *chunk::<CameraChunk>(p).value.lock().unwrap_or_else(|e| e.into_inner())
}

/// A template chunk's object (`EEPTPRestorable<T>::mObject`).
pub fn chunk_object(p: P) -> P {
    chunk::<ObjectChunk>(p).object as P
}

/// A template chunk lets its object go (`mOwned = false`: its delete keeps the object).
pub fn chunk_unown(p: P) {
    chunk::<ObjectChunk>(p).owned.store(false, Ordering::Relaxed);
}

/// `EEPTGeneric<unsigned long>`'s Load or Save: the value as 4 bytes; 0xe for a short read or write.
fn seed_io(p: *mut c_void, file: FileHandle, save: bool) -> i32 {
    let seed = &chunk::<SeedChunk>(p as P).value;
    let mut bytes = seed.load(Ordering::Relaxed).to_le_bytes();
    let f = Pf(file);
    let (r, n) = if save {
        f.write_chars_count(&bytes)
    } else {
        let (r, read) = f.read_chars(&mut bytes);
        seed.store(u32::from_le_bytes(bytes), Ordering::Relaxed);
        (r, read)
    };
    if r == PF_OK && n != 4 {
        0xe
    } else {
        r as i32
    }
}

/// A load keeps its original arena and its callback-safe resources together.
#[derive(Clone, Copy)]
pub(super) struct LoadDestination<'a> {
    pub source: ee_sim::save_versions::LoadSource,
    pub owner: &'static crate::sim_world::WorldCell,
    pub session: &'a Arc<SharedWorld>,
}

/// Finish the SMSV record after releasing the borrow used by the reader.
pub(crate) fn load_scenario_manager(
    manager: ee_sim::ids::ScenarioManagerId,
    file: FileHandle,
    version: (u32, u32),
    source: ee_sim::save_versions::LoadSource,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let load = {
        let world = &mut *sim_world;
        ee_sim::scenario::entry::manager_load_for(world, manager, file, version, source)
    };
    load.finish()
}

/// `Load` (`save` false) or `Save` by kind: the persistent's own body over a file; 0 for none or an unknown tag.
fn persistent_io(
    p: *mut c_void,
    major: u32,
    minor: u32,
    file: FileHandle,
    destination: Option<LoadDestination<'_>>,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let save = destination.is_none();
    use super::fx_world::{ee_gamecpp_fw_load, ee_gamecpp_fw_save};
    use super::map_more::{ee_gamecpp_mx_load, ee_gamecpp_mx_save};
    use super::persist_parts::*;
    use super::persist_world::{ee_gamecpp_pwh_load, ee_gamecpp_pwh_save};
    use ee_render::gfx::effect_state::SaveVersion;
    use ee_sim::scenario::entry::manager_save_for;
    if p.is_null() {
        return 0;
    }
    match tag_of(p as P) as i64 {
        PS_TAG_CHECKSUM if save => pc_save(p as P, Pf(file)),
        PS_TAG_CHECKSUM => pc_load(p as P, Pf(file)),
        PS_TAG_SEED => seed_io(p, file, save),
        PS_TAG_CAMERA if save => point_3d_save(&camera_value(p as P), &mut { file }).code(),
        PS_TAG_CAMERA => point_3d_load(&mut { file })
            .map(|v| *chunk::<CameraChunk>(p as P).value.lock().unwrap_or_else(|e| e.into_inner()) = v)
            .code(),
        PS_TAG_MAP if save => {
            let chunk = super::records::ref_of(p.cast::<ObjectChunk>());
            ee_gamecpp_mx_save(chunk.world_owner.expect("map save source"), chunk.object, file, major, minor, sim_world)
        }
        PS_TAG_MAP => {
            ee_gamecpp_mx_load(destination.expect("load destination").owner, object(p), file, major, minor, sim_world)
        }
        PS_TAG_SCENARIO => {
            let chunk = super::records::ref_of(p.cast::<ObjectChunk>());
            let mid =
                ee_sim::ids::ScenarioManagerId::from_raw(chunk.object.addr() as u64).expect("live scenario manager");
            if let Some(destination) = destination {
                load_scenario_manager(mid, file, (major, minor), destination.source, sim_world)
            } else {
                {
                    let world = &mut *sim_world;
                    manager_save_for(world, mid, file, (major, minor))
                }
            }
        }
        PS_TAG_EFFECTS if save => {
            let chunk = super::records::ref_of(p.cast::<ObjectChunk>());
            ee_gamecpp_fw_save(
                chunk.world_owner.expect("effects save source"),
                effects_rust(chunk.object),
                file,
                SaveVersion::new(major, minor),
                sim_world,
            )
        }
        PS_TAG_EFFECTS => ee_gamecpp_fw_load(effects_rust(object(p)), file, SaveVersion::new(major, minor), sim_world),
        PS_TAG_ENVIRONMENT if save => {
            let chunk = super::records::ref_of(p.cast::<ObjectChunk>());
            super::weather::save(
                chunk.world_owner.expect("weather save source"),
                chunk.object as P,
                Pf(file),
                sim_world,
            )
        }
        PS_TAG_ENVIRONMENT => super::weather::load(
            destination.expect("load destination").owner,
            chunk_object(p as P),
            Pf(file),
            sim_world,
        ),
        PS_TAG_PLAYERS if save => ee_gamecpp_pph_save(p, major, minor, file, sim_world),
        PS_TAG_PLAYERS => ee_gamecpp_pph_load(destination.expect("load destination"), p, major, minor, file, sim_world),
        PS_TAG_WORLD if save => {
            let source = chunk::<WorldChunk>(p as P).source;
            ee_gamecpp_pwh_save(p, major, minor, file, source, sim_world)
        }
        PS_TAG_WORLD => ee_gamecpp_pwh_load(p, major, minor, file, destination.expect("load destination"), sim_world),
        PS_TAG_MULTIPLAYER if save => pmh_save(major, minor, Pf(file), sim_world),
        PS_TAG_MULTIPLAYER => pmh_load(major, minor, Pf(file), destination.expect("load destination"), sim_world),
        PS_TAG_CALAMITIES if save => pch_save(p as P, major, minor, Pf(file), sim_world),
        PS_TAG_CALAMITIES => pch_load(
            destination.expect("load destination").owner,
            &destination.expect("load destination").session.environment.calamities,
            p as P,
            major,
            minor,
            Pf(file),
            sim_world,
        ),
        _ => 0,
    }
}

/// `delete` by kind (a template chunk deletes its object when it owns it); nothing for NULL or an unknown tag.
///
/// # Safety
/// `p` is NULL or a live `EEPersistent` made by this module's `new_*` (or persist_parts.rs'); it is gone after the
/// call.
/// Deletes a persistent object handle.
pub(crate) fn delete_handle(p: P, sim_world: &mut ee_sim::World) {
    if p == 0 {
        return;
    }
    let tag = tag_of(p) as i64;
    match tag {
        PS_TAG_CHECKSUM => drop(super::take_boxed::<ChecksumChunk>(p)),
        PS_TAG_SEED => drop(super::take_boxed::<SeedChunk>(p)),
        PS_TAG_CAMERA => drop(super::take_boxed::<CameraChunk>(p)),
        PS_TAG_MAP | PS_TAG_SCENARIO | PS_TAG_EFFECTS | PS_TAG_ENVIRONMENT => {
            // `~EEPTPRestorable`: the object deleted when the chunk owns it
            let chunk = super::take_boxed::<ObjectChunk>(p);
            if chunk.owned.into_inner() && !chunk.object.is_null() {
                delete_object_for_tag(tag, chunk.object as P, chunk.world_owner, sim_world);
            }
        }
        PS_TAG_PLAYERS => super::persist_parts::delete_players(p),
        PS_TAG_WORLD => drop(super::take_boxed::<WorldChunk>(p)),
        PS_TAG_MULTIPLAYER => drop(super::take_boxed::<i32>(p)),
        PS_TAG_CALAMITIES => super::persist_parts::delete_calamities(p),
        _ => {}
    }
}

// ------------------------------------------------------------------------- the memory files Rust makes

/// A memory file Rust makes and frees (`new FSMemoryFile(block_size, true, block_count)`, an `FSMemoryFile` laid out
/// as [`MemoryFile`]; player/tech round 12: were EESaveLoad.cpp's PsMemFileNew/PsMemFileNew1000/PsMemFileDelete):
/// the startup volume and directory, open and empty. Freed on drop unless [`MemFile::into_handle`] gave it away.
pub struct MemFile(FileHandle);

impl MemFile {
    pub fn new(block_size: usize, block_count: usize) -> MemFile {
        Self::new_with(block_size, true, block_count)
    }

    pub fn new_with(block_size: usize, growable: bool, block_count: usize) -> MemFile {
        let state = ee_base::fs::MemoryBuffer::new(block_size, growable, block_count);
        MemFile(ee_base::fs::path_obj::new_memory_file(state))
    }

    /// The file's handle (the file stays this one's).
    pub fn handle(&self) -> FileHandle {
        self.0
    }

    /// `body` over the memory file's state.
    pub(crate) fn with_state<R>(&mut self, body: impl FnOnce(&mut ee_base::fs::MemoryBuffer) -> R) -> R {
        self.0.with(|f| body(f.as_memory_mut().expect("a memory file").state_mut()))
    }

    /// Written bytes, excluding spare capacity.
    pub(crate) fn contents(&mut self) -> Vec<u8> {
        self.with_state(|state| state.contents().to_vec())
    }

    /// `Load(inFile)`: the contents from a length-prefixed block of `file` (a C++ `FSFile*`).
    pub fn load(&mut self, mut file: FileHandle) -> i64 {
        self.with_state(|state| state.load_prefixed(&mut file)).code() as i64
    }
    /// `Save(outFile)`: the length, then the compacted contents, to `file`.
    pub fn save(&mut self, mut file: FileHandle) -> i64 {
        self.with_state(|state| state.save_prefixed(&mut file)).code() as i64
    }

    /// The file, no longer freed here (its taker frees it: [`FileHandle::free`]).
    pub fn into_handle(self) -> FileHandle {
        std::mem::ManuallyDrop::new(self).0
    }
}

impl Drop for MemFile {
    fn drop(&mut self) {
        self.0.free();
    }
}

/// Loan a chunk's contents to a scoped file. Swap the updated state back
/// before the file closes, including on error returns and unwinding.
struct ChunkFile<'a> {
    file: MemoryFile,
    payload: &'a mut ee_base::fs::MemoryBuffer,
}

impl<'a> ChunkFile<'a> {
    fn new(payload: &'a mut ee_base::fs::MemoryBuffer) -> Self {
        let mut file = MemoryFile::new(ee_base::fs::MemoryBuffer::new(1, false, 0));
        std::mem::swap(payload, file.state_mut());
        Self { file, payload }
    }

    /// `body` with the file's handle, valid until it returns.
    fn lend<R>(&mut self, body: impl FnOnce(FileHandle) -> R) -> R {
        FileHandle::lend_memory(&mut self.file, body)
    }
}

impl Drop for ChunkFile<'_> {
    fn drop(&mut self) {
        std::mem::swap(self.payload, self.file.state_mut());
    }
}

/// The borrowed file is always dropped before the chunk is finalized.
pub(super) fn save_chunk(
    chunk: &mut ee_base::fs::Chunk,
    major: u32,
    minor: u32,
    item: P,
    sim_world: &mut ee_sim::World,
) -> i32 {
    (chunk.save_persistent(major, minor, |payload| {
        let mut file = ChunkFile::new(payload);
        let status = file.lend(|file| persistent_io(item as *mut c_void, major, minor, file, None, sim_world));
        ee_base::fs::Error::check(status).map(|()| tag_of(item))
    }))
    .code()
}

pub(super) fn load_chunk(
    chunk: &mut ee_base::fs::Chunk,
    out: &mut P,
    destination: LoadDestination<'_>,
    sim_world: &mut ee_sim::World,
) -> i32 {
    load_registered_chunk(&TYPES, chunk, out, destination, sim_world)
}

fn load_registered_chunk(
    types: &ee_base::fs::persistent_list::PersistentList<LoadItem>,
    chunk: &mut ee_base::fs::Chunk,
    out: &mut P,
    destination: LoadDestination<'_>,
    sim_world: &mut ee_sim::World,
) -> i32 {
    *out = 0;
    (chunk.load_persistent(types, &mut None, |item, major, minor, payload| {
        let handle = item.create(destination, sim_world);
        let status = {
            let mut file = ChunkFile::new(payload);
            file.lend(|file| persistent_io(handle as *mut c_void, major, minor, file, Some(destination), sim_world))
        };
        // The state loader takes ownership only on success. Until then the
        // chunk still owns the staged manager and its session references.
        if status == 0 {
            *out = handle;
        } else {
            delete_handle(handle, sim_world);
        }
        ee_base::fs::Error::check(status)
    }))
    .code()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_load_discards_the_staged_manager_without_publishing_its_handle() {
        let sim_world = &mut ee_sim::World::new();
        let types = ee_base::fs::persistent_list::PersistentList::new();
        types.register(PS_TAG_ENVIRONMENT as i32, || LoadItem::Environment);
        let world = ee_sim::World::new();
        let session = &world.shared;
        let before = Arc::strong_count(&session.environment);
        let mut chunk = ee_base::fs::Chunk::new();
        chunk.tag = PS_TAG_ENVIRONMENT as i32;
        // Zero storms, then a missing manager state.
        let payload = chunk.begin_save_mut().unwrap();
        assert_eq!(payload.write(&0_u32.to_le_bytes()), Ok(4));
        assert_eq!(payload.set_position(0, 0), Ok(()));
        let mut out = 1;
        assert_eq!(
            load_registered_chunk(
                &types,
                &mut chunk,
                &mut out,
                LoadDestination {
                    source: ee_sim::save_versions::LoadSource::SavedGame,
                    owner: crate::sim_world::cell(),
                    session
                },
                sim_world
            ),
            ee_base::fs::Error::EndOfFile.code()
        );
        assert_eq!(out, 0);
        assert_eq!(Arc::strong_count(&session.environment), before);
        assert_eq!(chunk.payload().unwrap().position(), 4);
    }

    #[test]
    fn successful_load_transfers_the_chunk_to_the_caller() {
        let sim_world = &mut ee_sim::World::new();
        let types = ee_base::fs::persistent_list::PersistentList::new();
        types.register(PS_TAG_SEED as i32, || LoadItem::Ready(new_seed(0)));
        let mut chunk = ee_base::fs::Chunk::new();
        chunk.tag = PS_TAG_SEED as i32;
        let payload = chunk.begin_save_mut().unwrap();
        assert_eq!(payload.write(&0x1234_5678u32.to_le_bytes()), Ok(4));
        assert_eq!(payload.set_position(0, 0), Ok(()));
        let mut out = 0;
        assert_eq!(
            load_registered_chunk(
                &types,
                &mut chunk,
                &mut out,
                LoadDestination {
                    source: ee_sim::save_versions::LoadSource::SavedGame,
                    owner: crate::sim_world::cell(),
                    session: &ee_sim::World::new().shared
                },
                sim_world
            ),
            0
        );
        assert_ne!(out, 0);
        assert_eq!(seed_value(out), 0x1234_5678);
        delete_handle(out, sim_world);
    }

    #[test]
    fn weather_chunks_bind_to_their_load_destination() {
        let sim_world = &mut ee_sim::World::new();
        let a = ee_sim::World::new();
        let b = ee_sim::World::new();
        for session in [&a.shared, &b.shared] {
            let item = LoadItem::Environment.create(
                LoadDestination {
                    source: ee_sim::save_versions::LoadSource::SavedGame,
                    owner: crate::sim_world::cell(),
                    session,
                },
                sim_world,
            );
            assert_eq!(tag_of(item) as i64, PS_TAG_ENVIRONMENT);
            let owner = super::super::weather::owner(chunk_object(item)).unwrap();
            assert!(Arc::ptr_eq(&owner, &session.environment));
            delete_handle(item, sim_world);
        }
    }

    #[test]
    fn chunks_are_borrowed_shared_and_changed_from_two_threads() {
        let sim_world = &mut ee_sim::World::new();
        let checksum = new_checksum(false);
        let camera = new_camera(Ge3DPoint::default());
        let seed = new_seed(5);
        let world = new_world(None);
        std::thread::scope(|s| {
            for _ in 0..2 {
                s.spawn(|| {
                    for i in 0..500 {
                        with_world_fields(world, |f| f.mTownIDCounter += 1);
                        set_world_scenario(world, 7);
                        with_checksum(checksum, |set| set.push(b"tick", 1));
                        *chunk::<CameraChunk>(camera).value.lock().unwrap() = Ge3DPoint { x: i as f32, y: 0.0, z: 0.0 };
                        assert_eq!(seed_value(seed), 5);
                    }
                });
            }
        });
        // nested reads of one chunk are the same shared object
        assert!(std::ptr::eq(chunk::<SeedChunk>(seed), chunk::<SeedChunk>(seed)));
        assert_eq!(with_checksum(checksum, |set| set.entries.len()), 1000);
        assert_eq!(camera_value(camera).x, 499.0);
        assert_eq!((tag_of(checksum), tag_of(seed)), (PS_TAG_CHECKSUM as i32, PS_TAG_SEED as i32));
        assert_eq!((with_world_fields(world, |f| f.mTownIDCounter), world_scenario(world)), (1000, 7));
        assert!(with_world_fields(world, |f| f.mCheatsEnabled), "the helper's defaults");
        for p in [checksum, camera, seed, world] {
            delete_handle(p, sim_world);
        }
    }

    #[test]
    fn seed_chunk_keeps_the_tag_version_and_little_endian_payload_after_release() {
        let sim_world = &mut ee_sim::World::new();
        let mut chunk = ee_base::fs::Chunk::new();
        let seed = new_seed(0x1234_5678);
        let status = save_chunk(&mut chunk, 3, 4, seed, sim_world);
        delete_handle(seed, sim_world);
        assert_eq!(status, 0);
        assert_eq!((chunk.major, chunk.minor, chunk.tag), (3, 4, PS_TAG_SEED as i32));
        assert_eq!(chunk.chunk_size, 4);
        assert_eq!(chunk.payload().unwrap().contents(), &[0x78, 0x56, 0x34, 0x12]);
    }

    #[test]
    fn dropping_a_borrowed_file_keeps_the_chunk_open_at_the_written_position() {
        let mut payload = ee_base::fs::MemoryBuffer::new(16, true, 1);
        {
            let mut wrapper = ChunkFile::new(&mut payload);
            assert_eq!(wrapper.file.state_mut().write(b"chunk"), Ok(5));
        }
        assert_eq!(payload.position(), 5);
        assert_eq!(payload.write(b"!"), Ok(1));
        assert_eq!(payload.length(), 6);
    }

    #[test]
    fn chunk_payload_is_restored_during_unwind() {
        let mut payload = ee_base::fs::MemoryBuffer::new(16, true, 1);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut wrapper = ChunkFile::new(&mut payload);
            let _ = wrapper.file.state_mut().write(b"partial");
            panic!("interrupted");
        }));
        assert!(result.is_err());
        assert_eq!(payload.contents(), b"partial");
        assert_eq!(payload.write(b"!"), Ok(1));
        assert_eq!(payload.contents(), b"partial!");
    }

    #[test]
    fn owned_files_round_trip_the_prefixed_contents() {
        let mut source = MemFile::new(16, 1);
        let mut packed = MemFile::new(16, 1);
        let mut dest = MemFile::new(16, 1);
        assert_eq!(source.with_state(|s| s.write(b"abc")), Ok(3));
        assert_eq!(source.save(packed.0), PF_OK);
        assert_eq!(packed.with_state(|s| s.set_position(0, 0)), Ok(()));
        assert_eq!(dest.load(packed.0), PF_OK);
        assert_eq!(dest.with_state(|s| s.set_position(0, 0)), Ok(()));
        let mut bytes = [0; 3];
        assert_eq!(dest.contents(), b"abc");
        assert_eq!(dest.with_state(|s| s.read(&mut bytes)), Ok(3));
        assert_eq!(bytes, *b"abc");
    }

    #[test]
    fn the_error_codes_are_the_engines() {
        assert_eq!((PF_OK, PF_FAILED, PF_BEYOND_END), (0, 9, 10));
    }
}
