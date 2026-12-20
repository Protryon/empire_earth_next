//! Save chunk registration, ownership and typed I/O. File tags and scalar widths follow
//! the existing save format. Only the file boundary and the legacy chunk allocator
//! need the numeric type tags.

use ee_render::gfx::effect_state::SaveVersion;
use ee_sim::world::game_hooks::SharedWorld;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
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
use super::persist_world::SavedWorld;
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

/// Only these chunks hold an object that may transfer into the running world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ObjectKind {
    Map,
    Scenario,
    Effects,
    Environment,
}

pub(super) struct ObjectChunk {
    kind: ObjectKind,
    object: P,
    owned: AtomicBool,
    world_owner: &'static crate::sim_world::WorldCell,
}

impl ObjectKind {
    fn allocate(self, owner: &'static crate::sim_world::WorldCell, object: P, owned: bool) -> P {
        register(SaveChunk::Object(ObjectChunk {
            kind: self,
            object,
            owned: AtomicBool::new(owned),
            world_owner: owner,
        }))
    }

    pub(super) fn borrowed(self, owner: &'static crate::sim_world::WorldCell, object: P) -> P {
        self.allocate(owner, object, false)
    }

    pub(super) fn owned(self, owner: &'static crate::sim_world::WorldCell, object: P) -> P {
        self.allocate(owner, object, true)
    }
}

impl ObjectChunk {
    fn release(self, world: &mut ee_sim::World) {
        if !self.owned.into_inner() || self.object == 0 {
            return;
        }
        match self.kind {
            ObjectKind::Map => super::app_direct_ops::st_delete_map(self.world_owner, self.object, world),
            ObjectKind::Scenario => super::app_direct_ops::st_delete_scenario(self.world_owner, self.object, world),
            ObjectKind::Effects => super::app_direct_ops::st_delete_effects(self.object, world),
            ObjectKind::Environment => super::delete_environment(self.world_owner, self.object, world),
        }
    }
}

pub(super) struct WorldChunk {
    snapshot: Mutex<SavedWorld>,
    source: Option<&'static crate::sim_world::WorldCell>,
}

impl WorldChunk {
    fn snapshot(&self) -> std::sync::MutexGuard<'_, SavedWorld> {
        self.snapshot.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

pub(super) fn take_world(handle: P) -> SavedWorld {
    std::mem::take(&mut *chunk(handle).world().snapshot())
}

/// The chunks Rust allocates (player/tech round 11: were C++ `new`s): the seed (`EEPTGeneric<unsigned long>`), the
/// camera (`EEPTRestorable<GE3DPoint>`), the world (`EEPWorldHelper`; live camera when saving, empty when loading) and the
/// multiplayer chunk with its session worker.
pub fn new_seed(value: u32) -> P {
    register(SaveChunk::Seed(AtomicU32::new(value)))
}
pub fn new_camera(value: Ge3DPoint) -> P {
    register(SaveChunk::Camera(Mutex::new(value)))
}
pub fn new_world(
    source: Option<(
        &'static crate::sim_world::WorldCell,
        &ee_sim::world::camera_targets::CameraTargets,
        &ee_sim::World,
    )>,
) -> P {
    let (snapshot, source) = match source {
        Some((owner, camera, world)) => (SavedWorld::capture(camera.zoom(), world), Some(owner)),
        None => (SavedWorld::default(), None),
    };
    register(SaveChunk::World(Box::new(WorldChunk { snapshot: Mutex::new(snapshot), source })))
}

pub(super) fn new_multiplayer(physics: Option<crate::physics::Physics>) -> P {
    register(SaveChunk::Multiplayer(physics))
}

/// `new EEPChecksum(verbose)`: an empty checksum chunk.
pub fn new_checksum(verbose: bool) -> P {
    let rust = Mutex::new(ee_base::error::checksum::ErrorChecksum::new(verbose));
    register(SaveChunk::Checksum(rust))
}

/// The payload determines its kind. Only the file format uses integer tags.
pub(super) enum SaveChunk {
    Seed(AtomicU32),
    Camera(Mutex<Ge3DPoint>),
    Checksum(Mutex<ee_base::error::checksum::ErrorChecksum>),
    Object(ObjectChunk),
    World(Box<WorldChunk>),
    Players(super::persist_parts::PlayerChunk),
    Calamities(Mutex<super::persist_parts::PchRecord>),
    Multiplayer(Option<crate::physics::Physics>),
}

impl SaveChunk {
    fn kind(&self) -> ChunkKind {
        match self {
            Self::Seed(_) => ChunkKind::Seed,
            Self::Camera(_) => ChunkKind::Camera,
            Self::Checksum(_) => ChunkKind::Checksum,
            Self::Object(o) => ChunkKind::Object(o.kind),
            Self::World(_) => ChunkKind::World,
            Self::Players(_) => ChunkKind::Players,
            Self::Calamities(_) => ChunkKind::Calamities,
            Self::Multiplayer(_) => ChunkKind::Multiplayer,
        }
    }
    fn object(&self) -> &ObjectChunk {
        let Self::Object(o) = self else { panic!("expected object") };
        o
    }
    fn world(&self) -> &WorldChunk {
        let Self::World(w) = self else { panic!("expected world") };
        w
    }
    pub(super) fn players(&self) -> &super::persist_parts::PlayerChunk {
        let Self::Players(p) = self else { panic!("expected players") };
        p
    }
}

static CHUNKS: super::slots::Slots<SaveChunk> = super::slots::Slots::new();
pub(super) fn register(value: SaveChunk) -> P {
    CHUNKS.insert(value)
}
pub(super) fn chunk(p: P) -> Arc<SaveChunk> {
    CHUNKS.get(p).expect("live save chunk")
}

pub(super) fn retire(p: P, kind: ChunkKind) {
    if let Some(c) = CHUNKS.remove(p) {
        assert_eq!(c.kind(), kind);
    }
}
/// A checksum chunk's set (`static_cast<ESChecksum*>(chunk)->mRust`), for one operation.
pub fn with_checksum<R>(p: P, f: impl FnOnce(&mut ee_base::error::checksum::ErrorChecksum) -> R) -> R {
    let SaveChunk::Checksum(set) = &*chunk(p) else { panic!("expected checksum") };
    let mut guard = set.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

/// New games and loads both transfer an owning manager slot into the game record.
pub(super) fn new_effect_manager(owner: &'static crate::sim_world::WorldCell, session: &SharedWorld) -> P {
    super::fx_world::new_slot(EeGfxEffectManager::new(owner, owner.graphics(), session.effect_resources().clone()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ChunkKind {
    Checksum,
    Seed,
    Camera,
    Object(ObjectKind),
    Players,
    World,
    Multiplayer,
    Calamities,
}

// The registry stores only constructors for kinds. Allocation uses the destination
// session after we release the registry lock.
type KindConstructor = (i64, fn() -> ChunkKind);
const KINDS: &[KindConstructor] = &[
    (PS_TAG_CHECKSUM, || ChunkKind::Checksum),
    (PS_TAG_SEED, || ChunkKind::Seed),
    (PS_TAG_MAP, || ChunkKind::Object(ObjectKind::Map)),
    (PS_TAG_CAMERA, || ChunkKind::Camera),
    (PS_TAG_PLAYERS, || ChunkKind::Players),
    (PS_TAG_SCENARIO, || ChunkKind::Object(ObjectKind::Scenario)),
    (PS_TAG_WORLD, || ChunkKind::World),
    (PS_TAG_MULTIPLAYER, || ChunkKind::Multiplayer),
    (PS_TAG_EFFECTS, || ChunkKind::Object(ObjectKind::Effects)),
    (PS_TAG_CALAMITIES, || ChunkKind::Calamities),
    (PS_TAG_ENVIRONMENT, || ChunkKind::Object(ObjectKind::Environment)),
];

static TYPES: ee_base::fs::persistent_list::PersistentList<ChunkKind> =
    ee_base::fs::persistent_list::PersistentList::new();

pub(super) fn register_types() {
    for &(tag, kind) in KINDS {
        TYPES.register(tag as i32, kind);
    }
}

impl ChunkKind {
    pub(super) fn of(item: P) -> Option<Self> {
        CHUNKS.get(item).map(|c| c.kind())
    }
    fn wire_tag(self) -> i32 {
        KINDS.iter().find(|(_, make)| make() == self).expect("registered save kind").0 as i32
    }

    fn create(self, destination: LoadDestination<'_>, world: &mut ee_sim::World) -> P {
        match self {
            Self::Checksum => new_checksum(true),
            Self::Seed => new_seed(0),
            Self::Camera => new_camera(Ge3DPoint::default()),
            Self::Players => super::persist_parts::new_players(None),
            Self::World => new_world(None),
            Self::Multiplayer => new_multiplayer(None),
            Self::Calamities => super::persist_parts::new_calamities(),
            Self::Object(kind) => {
                let owner = destination.owner;
                let object = match kind {
                    ObjectKind::Scenario => super::new_scenario_manager(owner, world),
                    ObjectKind::Map => super::map_more::map_new_empty(owner, world),
                    ObjectKind::Effects => new_effect_manager(owner, destination.session),
                    ObjectKind::Environment => super::weather::new_manager(destination.session.environment.clone()),
                };
                kind.owned(owner, object)
            }
        }
    }
}

pub(super) fn unregister_types() {
    TYPES.clear();
}

/// A live (or NULL) saved-game persistent's tag.
pub fn tag_of(p: P) -> i32 {
    ChunkKind::of(p).map_or(0, ChunkKind::wire_tag)
}

/// A seed chunk's value (`EEPTGeneric<unsigned long>::mValue`).
pub fn seed_value(p: P) -> u32 {
    let SaveChunk::Seed(v) = &*chunk(p) else { panic!("expected seed") };
    v.load(Ordering::Relaxed)
}

/// A camera chunk's point (`EEPTRestorable<GE3DPoint>::mValue`).
pub fn camera_value(p: P) -> Ge3DPoint {
    let SaveChunk::Camera(v) = &*chunk(p) else { panic!("expected camera") };
    let point = *v.lock().unwrap_or_else(|e| e.into_inner());
    point
}

/// A template chunk's object (`EEPTPRestorable<T>::mObject`).
pub fn chunk_object(p: P) -> P {
    chunk(p).object().object
}

/// A template chunk lets its object go (`mOwned = false`: its delete keeps the object).
pub fn chunk_unown(p: P) {
    chunk(p).object().owned.store(false, Ordering::Relaxed);
}

/// The file format treats a short seed read or write as error 0xe.
fn seed_status((status, count): (i64, u32)) -> i32 {
    if status == PF_OK && count != 4 {
        0xe
    } else {
        status as i32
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

fn scenario(object: P) -> ee_sim::ids::ScenarioManagerId {
    ee_sim::ids::ScenarioManagerId::from_raw(object as u64).expect("live scenario manager")
}

impl SaveChunk {
    fn save(&self, p: P, major: u32, minor: u32, mut file: FileHandle, world: &mut ee_sim::World) -> i32 {
        use super::{fx_world, map_more, persist_parts as parts, persist_world, weather};
        match self {
            Self::Checksum(_) => parts::pc_save(p, Pf(file)),
            Self::Seed(seed) => seed_status(Pf(file).write_chars_count(&seed.load(Ordering::Relaxed).to_le_bytes())),
            Self::Camera(camera) => {
                let point = *camera.lock().unwrap_or_else(|e| e.into_inner());
                point_3d_save(&point, &mut file).code()
            }
            Self::Players(_) => parts::save_players(p, major, minor, file, world),
            Self::World(chunk) => {
                let saved = chunk.snapshot().clone();
                persist_world::save(&saved, major, minor, file, chunk.source, world)
            }
            Self::Multiplayer(physics) => parts::pmh_save(physics.as_ref(), major, minor, Pf(file), world),
            Self::Calamities(_) => parts::pch_save(p, major, minor, Pf(file), world),
            Self::Object(chunk) => {
                let owner = chunk.world_owner;
                let object = chunk.object;
                match chunk.kind {
                    ObjectKind::Map => map_more::save(owner, object, file, major, minor, world),
                    ObjectKind::Scenario => {
                        ee_sim::scenario::entry::manager_save_for(world, scenario(object), file, (major, minor))
                    }
                    ObjectKind::Effects => fx_world::save_effects(
                        owner,
                        fx_world::manager_in(object).as_deref(),
                        file,
                        SaveVersion::new(major, minor),
                        world,
                    ),
                    ObjectKind::Environment => weather::save(owner, object, Pf(file), world),
                }
            }
        }
    }

    fn load(
        &self,
        p: P,
        major: u32,
        minor: u32,
        mut file: FileHandle,
        destination: LoadDestination<'_>,
        world: &mut ee_sim::World,
    ) -> i32 {
        use super::{fx_world, map_more, persist_parts as parts, persist_world, weather};
        match self {
            Self::Checksum(_) => parts::pc_load(p, Pf(file)),
            Self::Seed(seed) => {
                let mut bytes = seed.load(Ordering::Relaxed).to_le_bytes();
                let result = Pf(file).read_chars(&mut bytes);
                seed.store(u32::from_le_bytes(bytes), Ordering::Relaxed);
                seed_status(result)
            }
            Self::Camera(camera) => {
                point_3d_load(&mut file).map(|v| *camera.lock().unwrap_or_else(|e| e.into_inner()) = v).code()
            }
            Self::Players(_) => parts::load_players(destination, p, major, minor, file, world),
            Self::World(chunk) => {
                let mut saved = chunk.snapshot().clone();
                let status = persist_world::load(&mut saved, major, minor, file, destination, world);
                *chunk.snapshot() = saved;
                status
            }
            Self::Multiplayer(_) => parts::pmh_load(major, minor, Pf(file), destination, world),
            Self::Calamities(_) => parts::pch_load(
                destination.owner,
                &destination.session.environment.calamities,
                p,
                major,
                minor,
                Pf(file),
                world,
            ),
            Self::Object(chunk) => {
                let object = chunk.object;
                match chunk.kind {
                    ObjectKind::Map => map_more::load(destination.owner, object, file, major, minor, world),
                    ObjectKind::Scenario => {
                        load_scenario_manager(scenario(object), file, (major, minor), destination.source, world)
                    }
                    ObjectKind::Effects => fx_world::load_effects(
                        fx_world::manager_in(object).as_deref(),
                        file,
                        SaveVersion::new(major, minor),
                        world,
                    ),
                    ObjectKind::Environment => weather::load(destination.owner, object, Pf(file), world),
                }
            }
        }
    }
}

/// Release a live persistent exactly once. Null and unrecognized tags are ignored.
pub(crate) fn delete_handle(p: P, world: &mut ee_sim::World) {
    let Some(value) = CHUNKS.remove(p) else { return };
    // Only object chunks can require explicit teardown in the destination world.
    if matches!(&*value, SaveChunk::Object(_)) {
        let SaveChunk::Object(object) = Arc::try_unwrap(value).unwrap_or_else(|_| panic!("object still in use")) else {
            unreachable!()
        };
        object.release(world);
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
        let Some(value) = CHUNKS.get(item) else { return Ok(0) };
        let mut file = ChunkFile::new(payload);
        let status = file.lend(|file| value.save(item, major, minor, file, sim_world));
        ee_base::fs::Error::check(status).map(|()| value.kind().wire_tag())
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
    types: &ee_base::fs::persistent_list::PersistentList<ChunkKind>,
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
            file.lend(|file| self::chunk(handle).load(handle, major, minor, file, destination, sim_world))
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
    fn every_chunk_variant_has_a_unique_wire_tag_and_retires_its_handle() {
        let mut world = ee_sim::World::new();
        let owner = crate::sim_world::cell();
        let mut tags = std::collections::BTreeSet::new();
        for &(tag, kind) in KINDS {
            assert!(tags.insert(tag));
            let handle = match kind() {
                ChunkKind::Object(object) => {
                    let h = object.borrowed(owner, 0);
                    assert!(!chunk(h).object().owned.load(Ordering::Relaxed));
                    h
                }
                ChunkKind::Seed => new_seed(7),
                ChunkKind::Camera => new_camera(Ge3DPoint::default()),
                ChunkKind::World => new_world(None),
                ChunkKind::Multiplayer => new_multiplayer(None),
                ChunkKind::Players => super::super::persist_parts::new_players(None),
                ChunkKind::Calamities => super::super::persist_parts::new_calamities(),
                ChunkKind::Checksum => new_checksum(true),
            };
            assert_eq!(i64::from(tag_of(handle)), tag);
            assert_eq!(ChunkKind::of(handle), Some(kind()));
            delete_handle(handle, &mut world);
            assert_eq!(ChunkKind::of(handle), None);
        }
        assert_eq!(tags.into_iter().collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12]);
        assert_eq!(ChunkKind::of(0), None);
    }

    #[test]
    fn failed_load_discards_the_staged_manager_without_publishing_its_handle() {
        let sim_world = &mut ee_sim::World::new();
        let types = ee_base::fs::persistent_list::PersistentList::new();
        types.register(PS_TAG_ENVIRONMENT as i32, || ChunkKind::Object(ObjectKind::Environment));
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
        types.register(PS_TAG_SEED as i32, || ChunkKind::Seed);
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
            let item = ChunkKind::Object(ObjectKind::Environment).create(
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
    fn simultaneous_world_chunks_keep_their_own_teams_until_launch() {
        use ee_sim::app::teams_ffi as teams;

        let mut source = ee_sim::World::new();
        let mut destination = ee_sim::World::new();
        let mut chunks = Vec::new();
        // The former address table discarded the first snapshot on the ninth insertion.
        for player in 1..=12 {
            teams::clear_in(&mut source);
            teams::append_in(&mut source, vec![vec![player]]);
            let handle = new_world(None);
            chunk(handle).world().snapshot().teams = teams::snapshot_with_wonders(&source, 0).teams;
            chunks.push(handle);
        }
        teams::clear_in(&mut source);
        for (index, handle) in chunks.into_iter().enumerate() {
            let saved = take_world(handle);
            assert!(take_world(handle).teams.is_empty());
            delete_handle(handle, &mut source);
            let launch = Arc::unwrap_or_clone(saved.teams);
            assert_eq!(launch, [vec![index as u32 + 1]]);
            teams::append_in(&mut destination, launch);
        }
        assert!(teams::all_in(&source).is_empty());
        assert_eq!(teams::all_in(&destination).len(), 12);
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
                        chunk(world).world().snapshot().fields.mTownIDCounter += 1;
                        with_checksum(checksum, |set| set.push(b"tick", 1));
                        let SaveChunk::Camera(point) = &*chunk(camera) else { unreachable!() };
                        *point.lock().unwrap() = Ge3DPoint { x: i as f32, y: 0.0, z: 0.0 };
                        assert_eq!(seed_value(seed), 5);
                    }
                });
            }
        });
        // nested reads of one chunk are the same shared object
        assert!(Arc::ptr_eq(&chunk(seed), &chunk(seed)));
        assert_eq!(with_checksum(checksum, |set| set.entries.len()), 1000);
        assert_eq!(camera_value(camera).x, 499.0);
        assert_eq!((tag_of(checksum), tag_of(seed)), (PS_TAG_CHECKSUM as i32, PS_TAG_SEED as i32));
        let fields = take_world(world).fields;
        assert_eq!(fields.mTownIDCounter, 1000);
        assert!(fields.mCheatsEnabled, "the helper's defaults");
        for p in [checksum, camera, seed, world] {
            delete_handle(p, sim_world);
        }
    }

    #[test]
    fn released_chunk_keys_cannot_read_or_delete_another_save() {
        let mut world = ee_sim::World::new();
        let old = new_seed(7);
        let retained = chunk(old);
        delete_handle(old, &mut world);
        let live = new_seed(17);
        assert_ne!(old, live);
        assert_eq!(tag_of(old), 0);
        let SaveChunk::Seed(v) = &*retained else { unreachable!() };
        assert_eq!(v.load(Ordering::Relaxed), 7);
        delete_handle(old, &mut world);
        assert_eq!(seed_value(live), 17);
        delete_handle(live, &mut world);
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
