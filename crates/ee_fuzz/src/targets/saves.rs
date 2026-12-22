//! Saved games and the containers they come in: the PK01 compression, a save chunk, the archive's tables, the
//! standalone reader's sections (`ee_sim::units::world_save`), the path finder's storages, the computer players'
//! blocks, a headless match and a civilization file.
//!
//! The readers driven through the live game's file and world (`units::player_save`, `cp::save`, `astar::pm`) are not
//! here: they need a loaded world.

use ee_base::codec::compression;
use ee_base::fs::{Archive, Chunk, FatEntry, MemoryBuffer};
use ee_sim::ai::units_save::{self, EeAiUnitsLimits};
use ee_sim::ai::{lua_value, next_save, next_value, units_state};
use ee_sim::astar::graph::GraphKind;
use ee_sim::astar::graph::GraphStorage;
use ee_sim::astar::storage::{Storage, StorageKind};
use ee_sim::ids::AreaHandle;
use ee_sim::units::tick_driver::offline::{AiCheckpoint, InputTape, MatchArchive, RestoredBatch};
use ee_sim::units::world_save::{NativeChunks, NativeHeader, NativeRoster, NativeSeats, NativeStart, NativeTerrain};
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::World;

/// A file in memory over a copy of `data`.
fn open(data: &[u8]) -> MemoryBuffer {
    let mut file = MemoryBuffer::over(data.into(), 1024, true);
    file.rewind();
    file
}

/// The PK01 codec both ways, with the buffer its readers make.
pub fn compression(data: &[u8]) {
    if compression::is_compressed(data) {
        let Ok(mut out) = compression::output_buffer(data) else { return };
        if let Ok(length) = compression::decompress(data, &mut out) {
            assert!(length as usize <= out.len());
        }
        return;
    }
    // an empty input is refused on the way back (the original's codec)
    let Some((&level, input)) = data.split_first() else { return };
    if input.is_empty() || compression::is_compressed(input) {
        return;
    }
    let level = [0x400, 0x800, 0x1000][usize::from(level % 3)];
    let mut packed = vec![0; input.len() * 2 + 64];
    let length = compression::compress(input, &mut packed, level).expect("a plain input and room for it");
    let packed = &packed[..length as usize];
    let mut back = compression::output_buffer(packed).expect("a size it can expand to");
    assert_eq!(compression::decompress(packed, &mut back), Ok(input.len() as u32));
    assert!(back == input, "a compressed block");
}

/// The live loader's chunk: header, payload, decompression.
pub fn chunk(data: &[u8]) {
    let mut chunk = Chunk::new();
    if chunk.load_from_file(&mut open(data)).is_ok() {
        assert!(chunk.payload().is_some());
    }
}

/// An archive's header, file table, tags and members.
pub fn archive(data: &[u8]) {
    let mut archive = Archive::new();
    let mut input = open(data);
    if archive.read_header(&mut input).is_err() {
        return;
    }
    let _ = archive.read_fat(&mut input).and_then(|()| archive.read_tags(&mut input));
    let mut entries: Vec<FatEntry> = Vec::new();
    archive.for_each_fat(|_, entry| entries.push(entry));
    for entry in entries.into_iter().take(16) {
        let _ = Archive::read_member(data, entry);
    }
    archive.set_file_offsets(12);
}

/// The options and section list at the start of a save.
pub fn header(data: &[u8]) {
    let mut rest = data;
    match NativeHeader::read(&mut rest) {
        Ok(header) => assert!(header.tags.len() * 4 <= data.len()),
        Err(_) => assert_eq!(rest.len(), data.len(), "an error leaves the input alone"),
    }
}

fn read_save(data: &[u8]) {
    if let Ok(save) = NativeChunks::read(data) {
        save.terrain_types().expect("checked by the reader");
    }
}

/// A whole save, as it is and with its length word corrected (or every change of length would end there).
pub fn save_file(data: &[u8]) {
    read_save(data);
    if data.len() > 4 {
        let mut whole = data.to_vec();
        whole[..4].copy_from_slice(&(data.len() as u32 - 4).to_le_bytes());
        read_save(&whole);
    }
}

/// The world section's first part.
pub fn start(data: &[u8]) {
    for version in [(0, 283), ee_sim::save_versions::CURRENT] {
        let mut rest = data;
        if NativeStart::read(&mut rest, version).is_err() {
            assert_eq!(rest.len(), data.len(), "an error leaves the input alone");
        }
    }
}

/// The world section's second part, for two players.
pub fn roster(data: &[u8]) {
    let mut words = data.get(..12).unwrap_or_default();
    let seats = NativeSeats::read(&mut words).ok();
    let players = seats.map_or(&[][..], |_| &data[12..]);
    let Some(seats) = seats else { return };
    for version in [(0, 283), ee_sim::save_versions::CURRENT] {
        let mut rest = players;
        if NativeRoster::read(&mut rest, version, seats).is_err() {
            assert_eq!(rest.len(), players.len(), "an error leaves the input alone");
        }
    }
}

/// The map section and the tile types: `[map section's length, u32][map section][tile types]`.
pub fn terrain(data: &[u8]) {
    let Some((&length, rest)) = data.split_first_chunk() else { return };
    let (map, types) = rest.split_at((u32::from_le_bytes(length) as usize).min(rest.len()));
    let _ = NativeTerrain::from_suffix(map, types);
}

/// The continent regions' block: a length, then the bytes; what loads saves to the same bytes.
pub fn regions(data: &[u8]) {
    let Ok(block) = ee_sim::astar::cm_file::load(&mut open(data)) else { return };
    let mut out = MemoryBuffer::new(1024, true, 1);
    ee_sim::astar::cm_file::save(&mut out, &block).expect("a memory file");
    assert!(data.starts_with(out.contents()), "a second trip");
}

/// A tile search's nodes: what reads writes bytes that read to the same.
pub fn path_storage(data: &[u8]) {
    for kind in [StorageKind::Hashed, StorageKind::Bounded, StorageKind::Terrain] {
        if let Some(storage) = Storage::from_bytes(kind, data) {
            let bytes = storage.to_bytes();
            let again = Storage::from_bytes(kind, &bytes).expect("written bytes read back");
            assert!(again.to_bytes() == bytes, "a second trip");
        }
    }
}

/// An area search's nodes, likewise.
pub fn graph_storage(data: &[u8]) {
    for kind in [GraphKind::Hashed, GraphKind::Terrain] {
        if let Some(storage) =
            GraphStorage::from_bytes(kind, data, &mut |index| AreaHandle::from_raw(index as u32 as usize))
        {
            let bytes = storage.to_bytes();
            let again =
                GraphStorage::from_bytes(kind, &bytes, &mut |index| AreaHandle::from_raw(index as u32 as usize));
            assert!(again.expect("written bytes read back").to_bytes() == bytes, "a second trip");
        }
    }
}

/// A player's `.civ` file, the keyed text and the older binary form.
pub fn civ_file(data: &[u8]) {
    let tables = ee_sim::tech::civ::CivTables::default();
    let rules = ee_data::rules::Rules::default();
    let civ = ee_sim::tech::civ_file::read_file(&tables, &rules, data, b"test.civ");
    assert!(civ.upgrades.len() <= data.len());
}

/// The saved effects of a save's last sections, in a world without units.
pub fn effects(data: &[u8]) {
    for version in [(0, 283), ee_sim::save_versions::CURRENT] {
        let _ = World::new().restore_native_effects(data, version);
    }
}

/// The limits `ee_sim::ai::units_state` reads its block with.
pub const UNITS_LIMITS: EeAiUnitsLimits = EeAiUnitsLimits {
    max_events: units_state::MAX_EVENTS as i32,
    max_remembered: units_state::MAX_REMEMBERED as i32,
    max_trades: units_state::MAX_TRADES as i32,
    event_kind_min: units_state::EV_ATTACKED,
    event_kind_max: units_state::EV_FLARE,
};

/// A computer player's blocks: `[block][bytes]`. What reads writes bytes that read to the same.
pub fn ai_blocks(data: &[u8]) {
    let Some((&block, bytes)) = data.split_first() else { return };
    match block % 4 {
        0 => {
            // a script's memory has one form only
            let mut end = 0;
            if let Ok(value) = lua_value::decode(bytes, &mut end) {
                let mut again = Vec::new();
                lua_value::encode(&value, &mut again);
                assert!(again == bytes[..end], "a script's memory");
            }
        }
        1 => {
            if let Some(state) = next_save::decode(bytes, next_value::MAX_ORDERS) {
                let again = next_save::decode(&next_save::encode(&state), next_value::MAX_ORDERS);
                assert_eq!(again, Some(state), "a second trip");
            }
        }
        2 => {
            if let Some(state) = units_save::decode(bytes, &UNITS_LIMITS) {
                let again = units_save::decode(&units_save::encode(&state), &UNITS_LIMITS);
                assert_eq!(again.map(|s| units_save::encode(&s)), Some(units_save::encode(&state)), "a second trip");
            }
        }
        _ => {
            let _ = AiCheckpoint::decode(bytes);
        }
    }
}

/// An admitted turn's inputs, and a tape of them.
pub fn input_batches(data: &[u8]) {
    let _ = RestoredBatch::restore(data);
    let _ = InputTape::at_save(data, 0);
}

/// A headless match's archive, installed in a new world.
pub fn match_archive(data: &[u8]) {
    let _ = install_match(data);
}

pub fn install_match(data: &[u8]) -> Result<(), &'static str> {
    let archive = MatchArchive::decode(data)?;
    let mut world = World::new();
    archive.roster.install(&mut world)?;
    archive.install_rules(&mut world);
    archive.install_progress(&mut world)?;
    if let Some(units) = &archive.units {
        units.install(&mut world)?;
    }
    archive.restore_turn(&WorldStore::new(world), None).map(drop)
}
