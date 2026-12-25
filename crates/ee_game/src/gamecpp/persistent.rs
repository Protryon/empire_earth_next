//! The chunks of a saved game and their typed I/O. File tags and scalar widths follow the existing save format. A save
//! owns the list of its chunks, a load one chunk at a time, so nothing here is shared or locked.

use ee_sim::ids::{EffectManagerHandle, EnvironmentHandle};
use ee_sim::save_versions::SaveVersion;
use ee_sim::tech::calamity_helper::CalamityHelper;
use ee_sim::world::game_hooks::SharedWorld;
use std::sync::Arc;

use ee_base::error::checksum::ErrorChecksum;
use ee_base::fs::spec::MemoryFile;
use ee_base::fs::{self, Error, FsFile, FsWrite, GameFile};
use ee_base::math::types::Ge3DPoint;
use ee_data::value_codecs::{point_3d_load, point_3d_save};
use ee_sim::game_ids::EEPersistentTag;

use super::fx_world;
use super::persist_world::SavedWorld;

// ------------------------------------------------------------------------- the saved-game persistents by kind
// (player/tech round 10: was EESaveLoad.cpp's EEPersistentCall, a C++ switch on the tag over these bodies)

/// The chunks whose object a load hands to the staged game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ObjectKind {
    Map,
    Scenario,
    Effects,
    Environment,
}

/// Such an object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SavedObject {
    Map(ee_sim::ids::MapHandle),
    Scenario(ee_sim::ids::ScenarioManagerId),
    Effects(Option<EffectManagerHandle>),
    Environment(EnvironmentHandle),
}

pub(crate) struct ObjectChunk {
    pub(super) object: SavedObject,
    /// A load's object, until the staged game takes it. A save only borrows the world's.
    owned: bool,
    world_owner: &'static crate::sim_world::WorldCell,
}

impl SavedObject {
    pub(super) fn borrowed(self, owner: &'static crate::sim_world::WorldCell) -> SaveChunk {
        SaveChunk::Object(ObjectChunk { object: self, owned: false, world_owner: owner })
    }

    pub(super) fn owned(self, owner: &'static crate::sim_world::WorldCell) -> SaveChunk {
        SaveChunk::Object(ObjectChunk { object: self, owned: true, world_owner: owner })
    }

    fn kind(self) -> ObjectKind {
        match self {
            Self::Map(_) => ObjectKind::Map,
            Self::Scenario(_) => ObjectKind::Scenario,
            Self::Effects(_) => ObjectKind::Effects,
            Self::Environment(_) => ObjectKind::Environment,
        }
    }
}

impl ObjectChunk {
    fn release(self, world: &mut ee_sim::World) {
        if !self.owned {
            return;
        }
        match self.object {
            SavedObject::Map(map) => super::app_direct_ops::st_delete_map(self.world_owner, map, world),
            SavedObject::Scenario(manager) => super::delete_scenario(manager, world),
            SavedObject::Effects(None) => {}
            SavedObject::Effects(Some(manager)) => fx_world::delete_manager(self.world_owner, manager, world),
            SavedObject::Environment(manager) => super::delete_environment(self.world_owner, manager, world),
        }
    }
}

/// The world's record: a save's copy of it with its session, or what a load read.
#[derive(Default)]
pub(crate) struct WorldChunk {
    pub(super) snapshot: SavedWorld,
    source: Option<&'static crate::sim_world::WorldCell>,
}

/// One chunk of a saved game. The payload determines its kind. Only the file format uses integer tags.
pub(crate) enum SaveChunk {
    Checksum(ErrorChecksum),
    Seed(u32),
    Camera(Ge3DPoint),
    Object(ObjectChunk),
    Players(super::persist_parts::PlayerChunk),
    World(Box<WorldChunk>),
    /// The session's worker, for a save.
    Multiplayer(Option<crate::physics::Physics>),
    /// What a load read. A save writes the world's own.
    Calamities(Option<Box<CalamityHelper>>),
}

/// The world as a save writes it, with the live camera.
pub(super) fn save_world(
    owner: &'static crate::sim_world::WorldCell,
    camera: &ee_render::camera::GameCamera,
    world: &ee_sim::World,
) -> SaveChunk {
    let snapshot = SavedWorld::capture(camera.zoom(), world);
    SaveChunk::World(Box::new(WorldChunk { snapshot, source: Some(owner) }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChunkKind {
    Checksum,
    Seed,
    Camera,
    Object(ObjectKind),
    Players,
    World,
    Multiplayer,
    Calamities,
}

const KINDS: &[(EEPersistentTag, ChunkKind)] = &[
    (EEPersistentTag::kPersistentChecksum, ChunkKind::Checksum),
    (EEPersistentTag::kPersistentSeed, ChunkKind::Seed),
    (EEPersistentTag::kPersistentMap, ChunkKind::Object(ObjectKind::Map)),
    (EEPersistentTag::kPersistentCamera, ChunkKind::Camera),
    (EEPersistentTag::kPersistentPlayers, ChunkKind::Players),
    (EEPersistentTag::kPersistentScenario, ChunkKind::Object(ObjectKind::Scenario)),
    (EEPersistentTag::kPersistentWorld, ChunkKind::World),
    (EEPersistentTag::kPersistentMultiplayer, ChunkKind::Multiplayer),
    (EEPersistentTag::kPersistentEffects, ChunkKind::Object(ObjectKind::Effects)),
    (EEPersistentTag::kPersistentCalamities, ChunkKind::Calamities),
    (EEPersistentTag::kPersistentEnvironment, ChunkKind::Object(ObjectKind::Environment)),
];

impl ChunkKind {
    fn of_tag(tag: i32) -> Option<Self> {
        KINDS.iter().find(|&&(known, _)| known as i32 == tag).map(|&(_, kind)| kind)
    }

    fn wire_tag(self) -> i32 {
        KINDS.iter().find(|(_, kind)| *kind == self).expect("a kind with a tag").0 as i32
    }

    /// An empty chunk for a load to fill.
    fn create(self, destination: LoadDestination<'_>, world: &mut ee_sim::World) -> SaveChunk {
        match self {
            Self::Checksum => SaveChunk::Checksum(ErrorChecksum::new(true)),
            Self::Seed => SaveChunk::Seed(0),
            Self::Camera => SaveChunk::Camera(Ge3DPoint::default()),
            Self::Players => SaveChunk::Players(super::persist_parts::PlayerChunk::for_loading()),
            Self::World => SaveChunk::World(Box::default()),
            Self::Multiplayer => SaveChunk::Multiplayer(None),
            Self::Calamities => SaveChunk::Calamities(Some(Box::new(CalamityHelper::new(None)))),
            Self::Object(kind) => {
                let owner = destination.owner;
                let object = match kind {
                    ObjectKind::Scenario => SavedObject::Scenario(ee_sim::scenario::entry::create_manager(world)),
                    ObjectKind::Map => SavedObject::Map(super::map_more::map_new_empty(owner, world)),
                    ObjectKind::Effects => {
                        SavedObject::Effects(Some(fx_world::new_manager(owner, destination.session)))
                    }
                    ObjectKind::Environment => {
                        let environment = destination.session.environment.clone();
                        SavedObject::Environment(super::weather::new_manager(environment, world))
                    }
                };
                object.owned(owner)
            }
        }
    }
}

/// The file format treats a short seed read or write as an error of its own (0xe).
fn whole_seed(count: usize) -> fs::Result<()> {
    if count == 4 {
        Ok(())
    } else {
        Err(Error::BadPath)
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
    file: &mut GameFile,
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

impl SaveChunk {
    fn kind(&self) -> ChunkKind {
        match self {
            Self::Checksum(_) => ChunkKind::Checksum,
            Self::Seed(_) => ChunkKind::Seed,
            Self::Camera(_) => ChunkKind::Camera,
            Self::Object(chunk) => ChunkKind::Object(chunk.object.kind()),
            Self::Players(_) => ChunkKind::Players,
            Self::World(_) => ChunkKind::World,
            Self::Multiplayer(_) => ChunkKind::Multiplayer,
            Self::Calamities(_) => ChunkKind::Calamities,
        }
    }

    /// Its tag in the file.
    pub(crate) fn tag(&self) -> i32 {
        self.kind().wire_tag()
    }

    /// Its end: an object that no game took is deleted in `world`.
    pub(crate) fn release(self, world: &mut ee_sim::World) {
        if let Self::Object(chunk) = self {
            chunk.release(world);
        }
    }

    fn save(&self, version: SaveVersion, file: &mut GameFile, world: &mut ee_sim::World) -> fs::Result<()> {
        use super::{map_more, persist_parts as parts, persist_world, weather};
        match self {
            Self::Checksum(set) => parts::save_checksum(set, file),
            Self::Seed(seed) => file.write_text(&seed.to_le_bytes()).and_then(whole_seed),
            Self::Camera(point) => point_3d_save(point, file),
            Self::Players(players) => parts::save_players(players, version, file, world),
            Self::World(chunk) => persist_world::save(&chunk.snapshot, version, file, chunk.source, world),
            Self::Multiplayer(physics) => parts::pmh_save(physics.as_ref(), version, file, world),
            Self::Calamities(_) => parts::pch_save(version, file, world),
            Self::Object(chunk) => {
                let owner = chunk.world_owner;
                match chunk.object {
                    SavedObject::Map(object) => map_more::save(owner, object, file, world),
                    SavedObject::Scenario(object) => Error::check(ee_sim::scenario::entry::manager_save_for(
                        world,
                        object,
                        file,
                        (version.major, version.minor),
                    )),
                    SavedObject::Effects(object) => fx_world::save_effects(
                        owner,
                        object.and_then(|object| fx_world::manager(owner, object)).as_deref(),
                        file,
                        version,
                        world,
                    ),
                    SavedObject::Environment(manager) => weather::save(owner, manager, file, world),
                }
            }
        }
    }

    fn load(
        &mut self,
        version: SaveVersion,
        file: &mut GameFile,
        destination: LoadDestination<'_>,
        world: &mut ee_sim::World,
    ) -> fs::Result<()> {
        use super::{map_more, persist_parts as parts, persist_world, weather};
        match self {
            Self::Checksum(set) => parts::load_checksum(set, file),
            Self::Seed(seed) => {
                let mut bytes = seed.to_le_bytes();
                let result = file.read_text(&mut bytes);
                *seed = u32::from_le_bytes(bytes);
                result.and_then(whole_seed)
            }
            Self::Camera(point) => point_3d_load(file).map(|v| *point = v),
            Self::Players(players) => parts::load_players(destination, players, version, file, world),
            Self::World(chunk) => persist_world::load(&mut chunk.snapshot, version, file, destination, world),
            Self::Multiplayer(_) => parts::pmh_load(version, file, destination, world),
            Self::Calamities(helper) => {
                let helper = helper.as_mut().expect("a chunk made for loading");
                parts::pch_load(destination.owner, helper, version, file, world)
            }
            Self::Object(chunk) => match chunk.object {
                SavedObject::Map(object) => map_more::load(destination.owner, object, file, version, world),
                SavedObject::Scenario(object) => Error::check(load_scenario_manager(
                    object,
                    file,
                    (version.major, version.minor),
                    destination.source,
                    world,
                )),
                SavedObject::Effects(object) => fx_world::load_effects(
                    object.and_then(|object| fx_world::manager(destination.owner, object)).as_deref(),
                    file,
                    version,
                    world,
                ),
                SavedObject::Environment(manager) => weather::load(destination.owner, manager, file, world),
            },
        }
    }
}

// ------------------------------------------------------------------------- the memory files Rust makes

/// A memory file Rust makes and frees (`new FSMemoryFile(block_size, true, block_count)`, an `FSMemoryFile` laid out
/// as [`MemoryFile`]; player/tech round 12: were EESaveLoad.cpp's PsMemFileNew/PsMemFileNew1000/PsMemFileDelete):
/// the startup volume and directory, open and empty.
pub struct MemFile(MemoryFile);

impl std::fmt::Debug for MemFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemFile").finish_non_exhaustive()
    }
}

impl MemFile {
    pub fn new(block_size: usize, block_count: usize) -> MemFile {
        let state = fs::MemoryBuffer::new(block_size, true, block_count);
        MemFile(MemoryFile::new(state))
    }

    pub fn file(&mut self) -> &mut GameFile {
        GameFile::of_memory(&mut self.0)
    }

    /// `body` over the memory file's state.
    pub(crate) fn with_state<R>(&mut self, body: impl FnOnce(&mut fs::MemoryBuffer) -> R) -> R {
        body(self.0.state_mut())
    }

    /// Written bytes, excluding spare capacity.
    pub(crate) fn contents(&mut self) -> Vec<u8> {
        self.with_state(|state| state.contents().to_vec())
    }

    /// `Load(inFile)`: the contents from a length-prefixed block of `file`.
    pub fn load(&mut self, file: &mut dyn FsFile) -> fs::Result<()> {
        self.with_state(|state| state.load_prefixed(file))
    }
    /// `Save(outFile)`: the length, then the compacted contents, to `file`.
    pub fn save(&mut self, file: &mut dyn FsWrite) -> fs::Result<()> {
        self.with_state(|state| state.save_prefixed(file))
    }
}

/// A file with room for `room` bytes more: a write that does not fit fails and writes nothing.
#[cfg(test)]
pub(crate) struct FullFile {
    pub(crate) room: usize,
    pub(crate) written: Vec<u8>,
}

#[cfg(test)]
impl FsWrite for FullFile {
    fn write_bytes(&mut self, data: &[u8]) -> fs::Result<usize> {
        self.room = self.room.checked_sub(data.len()).ok_or(fs::Error::Failed)?;
        self.written.extend_from_slice(data);
        Ok(data.len())
    }
}

/// Loan a chunk's contents to a scoped file. Swap the updated state back
/// before the file closes, including on error returns and unwinding.
struct ChunkFile<'a> {
    file: MemoryFile,
    payload: &'a mut fs::MemoryBuffer,
}

impl<'a> ChunkFile<'a> {
    fn new(payload: &'a mut fs::MemoryBuffer) -> Self {
        let mut file = MemoryFile::new(fs::MemoryBuffer::new(1, false, 0));
        std::mem::swap(payload, file.state_mut());
        Self { file, payload }
    }

    fn file(&mut self) -> &mut GameFile {
        GameFile::of_memory(&mut self.file)
    }
}

impl Drop for ChunkFile<'_> {
    fn drop(&mut self) {
        std::mem::swap(self.payload, self.file.state_mut());
    }
}

/// The borrowed file is always dropped before the chunk is finalized.
pub(super) fn save_chunk(
    chunk: &mut fs::Chunk,
    version: SaveVersion,
    item: &SaveChunk,
    sim_world: &mut ee_sim::World,
) -> fs::Result<()> {
    chunk.save_persistent(version.major, version.minor, |payload| {
        let mut file = ChunkFile::new(payload);
        item.save(version, file.file(), sim_world).map(|()| item.tag())
    })
}

/// The chunk's payload as a value. A failed load deletes what it had made.
pub(super) fn load_chunk(
    chunk: &mut fs::Chunk,
    destination: LoadDestination<'_>,
    sim_world: &mut ee_sim::World,
) -> fs::Result<SaveChunk> {
    chunk.load_persistent(|tag, major, minor, payload| {
        let kind = ChunkKind::of_tag(tag).ok_or(fs::Error::NotFound)?;
        let mut item = kind.create(destination, sim_world);
        let loaded = {
            let mut file = ChunkFile::new(payload);
            item.load(SaveVersion::new(major, minor), file.file(), destination, sim_world)
        };
        match loaded {
            Ok(()) => Ok(item),
            Err(error) => {
                item.release(sim_world);
                Err(error)
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_chunk_kind_has_its_own_tag_and_is_made_from_it() {
        let world = &mut ee_sim::World::new();
        let session = ee_sim::World::new().shared.clone();
        let destination = LoadDestination {
            source: ee_sim::save_versions::LoadSource::SavedGame,
            owner: crate::sim_world::cell(),
            session: &session,
        };
        let mut tags = std::collections::BTreeSet::new();
        for &(tag, kind) in KINDS {
            assert!(tags.insert(tag as i32));
            assert_eq!(ChunkKind::of_tag(tag as i32), Some(kind));
            let chunk = match kind {
                ChunkKind::Object(object) => {
                    let saved = match object {
                        ObjectKind::Map => SavedObject::Map(ee_sim::ids::MapHandle::from_raw(1).unwrap()),
                        ObjectKind::Scenario => SavedObject::Scenario(ee_sim::scenario::entry::create_manager(world)),
                        ObjectKind::Effects => SavedObject::Effects(None),
                        ObjectKind::Environment => SavedObject::Environment(EnvironmentHandle::from_raw(1).unwrap()),
                    };
                    saved.borrowed(destination.owner)
                }
                _ => kind.create(destination, world),
            };
            assert_eq!((chunk.kind(), chunk.tag()), (kind, tag as i32));
            chunk.release(world);
        }
        assert_eq!(tags.into_iter().collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12]);
        assert_eq!((ChunkKind::of_tag(0), ChunkKind::of_tag(9)), (None, None));
    }

    /// A chunk of `tag` whose payload is `words`, back at its start.
    fn stored(tag: i32, words: &[u32]) -> fs::Chunk {
        let mut chunk = fs::Chunk::new();
        chunk.tag = tag;
        let payload = chunk.begin_save_mut().unwrap();
        for word in words {
            assert_eq!(payload.write(&word.to_le_bytes()), Ok(4));
        }
        assert_eq!(payload.set_position(0, 0), Ok(()));
        chunk
    }

    #[test]
    fn a_failed_load_deletes_the_manager_it_had_made() {
        let sim_world = &mut ee_sim::World::new();
        let world = ee_sim::World::new();
        let session = &world.shared;
        let destination = LoadDestination {
            source: ee_sim::save_versions::LoadSource::SavedGame,
            owner: crate::sim_world::cell(),
            session,
        };
        let before = Arc::strong_count(&session.environment);
        // Zero storms, then a missing manager state.
        let mut chunk = stored(EEPersistentTag::kPersistentEnvironment as i32, &[0]);
        let loaded = load_chunk(&mut chunk, destination, sim_world);
        assert_eq!(loaded.err(), Some(fs::Error::EndOfFile));
        assert_eq!(Arc::strong_count(&session.environment), before);
        assert_eq!(chunk.payload().unwrap().position(), 4);
        let unknown = load_chunk(&mut stored(9, &[0]), destination, sim_world);
        assert_eq!(unknown.err(), Some(fs::Error::NotFound));
    }

    /// Each manager keeps the session's effect resources.
    #[test]
    fn loads_that_are_given_up_leave_no_effect_manager() {
        let owner: &'static crate::sim_world::WorldCell = Box::leak(Box::new(crate::sim_world::WorldCell::isolated()));
        let session = &owner.shared();
        let destination = LoadDestination { source: ee_sim::save_versions::LoadSource::SavedGame, owner, session };
        let before = Arc::strong_count(session.effect_resources());
        let world = &mut ee_sim::World::new();
        for _ in 0..3 {
            // a file that ends in the chunk
            let mut chunk = stored(EEPersistentTag::kPersistentEffects as i32, &[]);
            assert_eq!(load_chunk(&mut chunk, destination, world).err(), Some(fs::Error::EndOfFile));
            assert_eq!(Arc::strong_count(session.effect_resources()), before);
            // a later chunk that fails, when the staged game has its manager already
            let manager = fx_world::new_manager(owner, session);
            world.staged_game.fields.effect_manager = Some(manager);
            assert_eq!(Arc::strong_count(session.effect_resources()), before + 1);
            super::super::state::clear(owner, world);
            assert!(fx_world::manager(owner, manager).is_none());
            assert_eq!(Arc::strong_count(session.effect_resources()), before);
        }
    }

    #[test]
    fn a_seed_is_read_back() {
        let sim_world = &mut ee_sim::World::new();
        let destination = LoadDestination {
            source: ee_sim::save_versions::LoadSource::SavedGame,
            owner: crate::sim_world::cell(),
            session: &ee_sim::World::new().shared,
        };
        let loaded =
            load_chunk(&mut stored(EEPersistentTag::kPersistentSeed as i32, &[0x1234_5678]), destination, sim_world);
        assert!(matches!(loaded, Ok(SaveChunk::Seed(0x1234_5678))));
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
            assert_eq!(item.tag(), EEPersistentTag::kPersistentEnvironment as i32);
            let SaveChunk::Object(object) = &item else { unreachable!() };
            let SavedObject::Environment(manager) = object.object else { unreachable!() };
            let owner = super::super::weather::owner(manager, sim_world).unwrap();
            assert!(Arc::ptr_eq(&owner, &session.environment));
            item.release(sim_world);
        }
    }

    #[test]
    fn simultaneous_world_chunks_keep_their_own_teams_until_launch() {
        use ee_sim::app::teams_ffi as teams;

        let mut source = ee_sim::World::new();
        let mut destination = ee_sim::World::new();
        let mut chunks = Vec::new();
        // The former address table discarded the first snapshot on the ninth insertion.
        for player in (1..=12).filter_map(ee_sim::ids::PlayerId::new) {
            teams::clear_in(&mut source);
            teams::append_in(&mut source, vec![vec![player]]);
            let mut chunk = WorldChunk::default();
            assert!(chunk.snapshot.fields.cheats_enabled, "the helper's defaults");
            chunk.snapshot.teams = teams::snapshot_with_wonders(&source, 0).teams;
            chunks.push(chunk);
        }
        teams::clear_in(&mut source);
        for (index, chunk) in chunks.into_iter().enumerate() {
            let launch = Arc::unwrap_or_clone(chunk.snapshot.teams);
            assert_eq!(launch, [vec![ee_sim::ids::PlayerId::from_index(index + 1).unwrap()]]);
            teams::append_in(&mut destination, launch);
        }
        assert!(teams::all_in(&source).is_empty());
        assert_eq!(teams::all_in(&destination).len(), 12);
    }

    #[test]
    fn seed_chunk_keeps_the_tag_version_and_little_endian_payload() {
        let sim_world = &mut ee_sim::World::new();
        let mut chunk = fs::Chunk::new();
        assert_eq!(save_chunk(&mut chunk, SaveVersion::new(3, 4), &SaveChunk::Seed(0x1234_5678), sim_world), Ok(()));
        assert_eq!((chunk.major, chunk.minor, chunk.tag), (3, 4, EEPersistentTag::kPersistentSeed as i32));
        assert_eq!(chunk.chunk_size, 4);
        assert_eq!(chunk.payload().unwrap().contents(), &[0x78, 0x56, 0x34, 0x12]);
    }

    #[test]
    fn dropping_a_borrowed_file_keeps_the_chunk_open_at_the_written_position() {
        let mut payload = fs::MemoryBuffer::new(16, true, 1);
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
        let mut payload = fs::MemoryBuffer::new(16, true, 1);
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
        assert_eq!(source.save(packed.file()), Ok(()));
        assert_eq!(packed.with_state(|s| s.set_position(0, 0)), Ok(()));
        assert_eq!(dest.load(packed.file()), Ok(()));
        assert_eq!(dest.with_state(|s| s.set_position(0, 0)), Ok(()));
        let mut bytes = [0; 3];
        assert_eq!(dest.contents(), b"abc");
        assert_eq!(dest.with_state(|s| s.read(&mut bytes)), Ok(3));
        assert_eq!(bytes, *b"abc");
    }
}
