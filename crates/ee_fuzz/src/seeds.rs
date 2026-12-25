//! The inputs the mutator starts from, written by hand or by our own encoders. Never add retail game data or
//! anything made from it (the project's rule), the committed `data/db` included.

use crate::targets::{data::documents, network::class};
use ee_base::codec::compression;
use ee_base::fs::field_io::BufferIo;
use ee_base::fs::{Archive, Chunk, FatEntry, FsWrite, MemoryBuffer};
use ee_data::generated::specs_gen::TABLES;
use ee_data::spec::{Table, Type};
use ee_sim::ai::lua_value::{self, OwnedKey, Value};
use ee_sim::ai::next_save;
use ee_sim::ai::units_save::{self, EeAiUnitsMark, EeAiUnitsRemembered, UnitEventKind, UnitsEvent, UnitsSave};
use ee_sim::astar::continent_grid::TilePoint;
use ee_sim::astar::graph::{GraphKind, GraphStorage};
use ee_sim::astar::pm::{FileOut, Item, RunningState};
use ee_sim::astar::storage::{Storage, StorageKind};
use ee_sim::ids::{AreaHandle, PlayerId, SavedUnitId};
use ee_sim::message_ids::{EngineMessageKind, GameMessageKind, MessageKind};
use ee_sim::netmsg::codec::Input;
use ee_sim::netmsg::ffi::{self, Member, Outgoing};
use ee_sim::netmsg::records::EE_NETMSG_RECORD_BYTES;
use ee_sim::netmsg::schema::Kind;
use ee_sim::netmsg::session::players_send;
use ee_sim::save_versions::{SaveFeature, SaveVersion};
use ee_sim::units::kinds::ObjectKind;
use ee_sim::units::tick_driver::offline::{MatchArchive, MatchSections, MatchUnits, Roster, Seat, Server};
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::world::Unit;
use ee_sim::World;

// ------------------------------------------------------------------------------------------------- network

/// One message of a type, every member filled with small values.
fn message(kind: MessageKind, inputs: &[Vec<u8>]) -> Vec<u8> {
    let layout = class(kind);
    let filler: Vec<u8> = (0..0x401).map(|i| (i % 7) as u8).collect();
    let members = layout.fields.iter().enumerate().map(|(i, field)| match field.kind {
        Kind::WStr => Member::Str(b"player"),
        Kind::Records8(size) | Kind::Records32(size) => Member::Records { size, bytes: &filler[..2 * size as usize] },
        // as many bytes as the u8 before it says
        Kind::Blob => Member::Blob(&filler[..5]),
        Kind::Inputs => {
            Member::Inputs(inputs.iter().map(|bytes| Input { size: bytes.len(), bytes: Some(bytes) }).collect())
        }
        fixed => {
            let size = fixed.fixed_size().expect("a fixed member");
            let before_blob = matches!(layout.fields.get(i + 1), Some(next) if next.kind == Kind::Blob);
            Member::Fixed(if before_blob { &[5] } else { &filler[1..1 + size] })
        }
    });
    let message = Outgoing { header: [0, kind.byte(), 0xff, 1], members: members.collect() };
    let mut out = vec![0; ffi::export_size(layout, &message) as usize];
    ffi::export(layout, &message, &mut out);
    out
}

/// Every message type once; the ticks with inputs, one of them a tick itself.
pub fn netmsg() -> Vec<Vec<u8>> {
    use EngineMessageKind::{
        AddPlayerResponse, ClientDisconnectionNotification, CommunicationsTick, CommunicationsTickResponse,
    };
    let plain = vec![vec![0, AddPlayerResponse.byte(), 0xff, 1]];
    let types =
        GameMessageKind::ALL.map(MessageKind::from).into_iter().chain(EngineMessageKind::ALL.map(MessageKind::from));
    let mut seeds: Vec<Vec<u8>> = types.map(|kind| message(kind, &[])).collect();
    let nested: [MessageKind; 3] =
        [GameMessageKind::AttackUnit.into(), ClientDisconnectionNotification.into(), CommunicationsTick.into()];
    let nested = nested.map(|kind| message(kind, &plain));
    seeds.extend([CommunicationsTick, CommunicationsTickResponse].map(|kind| message(kind.into(), &nested)));
    seeds
}

pub fn unit_lists() -> Vec<Vec<u8>> {
    let lists: [&[u32]; 4] = [&[], &[1, 2, 3], &[0x101, 0x102, 0x1_0001, 0x2_0005], &[7; 63]];
    let mut seeds = Vec::new();
    for ids in lists {
        let mut packed = [0u8; 256];
        let size = ffi::compress_units(ids, 1, &mut packed);
        seeds.push([&[size][..], &packed[..usize::from(size)]].concat());
    }
    seeds
}

/// A box selection (its packed units: the owner, then two runs) and an unload.
pub fn commands() -> Vec<Vec<u8>> {
    [
        (GameMessageKind::SelectUnits, &b"\x01\x02\x05\x06\x81\x12\x34\x07"[..]),
        (GameMessageKind::ImmediateCargoUnload, b""),
    ]
    .map(|(kind, list)| [&[1, kind.byte()], &[1; EE_NETMSG_RECORD_BYTES][..], list].concat())
    .to_vec()
}

/// A `.cem` model with a part, and one alone: two materials that share a vertex, two frames, two levels of detail and
/// a tag point.
pub fn mod_models() -> Vec<Vec<u8>> {
    vec![[cem(1), cem(0)].concat(), cem(0)]
}

fn cem(parts: u32) -> Vec<u8> {
    fn words(out: &mut Vec<u8>, words: &[u32]) {
        out.extend(words.iter().flat_map(|w| w.to_le_bytes()));
    }
    fn floats(out: &mut Vec<u8>, floats: &[f32]) {
        out.extend(floats.iter().flat_map(|f| f.to_le_bytes()));
    }
    fn string(out: &mut Vec<u8>, text: &str) {
        words(out, &[text.len() as u32 + 1]);
        out.extend([text.as_bytes(), &[0]].concat());
    }
    let mut out = b"SSMF\x02\0\0\0".to_vec();
    words(&mut out, &[2, 4, 1, 2, 2, parts, 2]);
    string(&mut out, "bear");
    floats(&mut out, &[0.5, 0.0, 0.25]);
    words(&mut out, &[2, 0, 1, 2, 0, 1, 0, 1, 0, 1, 2]);
    for (name, ranges, vertices) in [("a", [0, 1, 0, 1], [0, 3]), ("b", [1, 1, 1, 0], [2, 2])] {
        string(&mut out, name);
        words(&mut out, &[0]);
        words(&mut out, &ranges);
        words(&mut out, &vertices);
        string(&mut out, "fur");
    }
    string(&mut out, "attack");
    for frame in [0.0, 0.5] {
        floats(&mut out, &[1.5]);
        for v in [0.0, 1.0, 2.0, 3.0] {
            floats(&mut out, &[v, v + frame, frame, 0.0, 0.0, 1.0, 0.25 * v, 0.75]);
        }
        floats(&mut out, &[frame, 1.0, 2.0]);
        floats(&mut out, &[1.0, 0.0, 0.0, frame, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        floats(&mut out, &[0.0; 6]);
    }
    out
}

/// A `.tga` picture of 24 and of 32 bits, and a `.sst` texture of both.
pub fn mod_textures() -> Vec<Vec<u8>> {
    let picture = |bits: u8, order: u8| {
        let head = [1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 2, 0, bits, order, b'i'];
        [&head[..], &[7; 24][..3 * 2 * usize::from(bits / 8)]].concat()
    };
    let (rgb, rgba) = (picture(24, 0), picture(32, 0x38));
    let head = [0, 1, 2, 0, 0, 0, 8, 0, 0, 0, 4, 0, 0, 0];
    let texture = [&head[..], &[0], &rgb, &[0], &rgba].concat();
    vec![rgb, rgba, texture]
}

/// A calamity in play and its contagion.
pub fn save_calamities() -> Vec<Vec<u8>> {
    vec![crate::targets::players::saved_calamities()]
}

/// A scenario for every action of an effect and every kind of condition.
pub fn save_scenario() -> Vec<Vec<u8>> {
    crate::targets::scenarios::saved_scenarios()
}

/// A new human player's record and a computer player's, then those of a player with units.
pub fn save_player() -> Vec<Vec<u8>> {
    use crate::targets::players::{saved, saved_with_units};
    let new = [false, true].map(|computer| [&[computer.into()], &saved(computer)[..]].concat());
    new.into_iter().chain(saved_with_units().iter().map(|record| [&[0], &record[..]].concat())).collect()
}

/// Every message of the game that a player who joined sends, with that player's units selected. Its members are filled
/// in five ways: a small number, a unit of the sender's, one of the other player's, a class, and a place on the map.
pub fn run_messages() -> Vec<Vec<u8>> {
    messages_of(players_send)
}

/// The same for the messages that only the host sends.
pub fn run_host_messages() -> Vec<Vec<u8>> {
    messages_of(|kind| !players_send(kind))
}

fn messages_of(sent: fn(MessageKind) -> bool) -> Vec<Vec<u8>> {
    use crate::targets::orders::{unit_id, CLASSES};
    let me = PlayerId::new(1).expect("a player's number");
    let other = PlayerId::new(2).expect("a player's number");
    let mine: Vec<u8> = (1..=CLASSES.len() as u32).flat_map(|n| unit_id(me, n).to_le_bytes()).collect();
    let select = GameMessageKind::SelectTheseUnits;
    let select = filled(select, [1, 0, 0, 0], &mine);
    let fillings = [1, unit_id(me, 1), unit_id(other, 2), CLASSES[1].0.into(), 8.5_f32.to_bits()];
    let mut seeds = Vec::new();
    for kind in GameMessageKind::ALL.into_iter().filter(|&kind| sent(kind.into())) {
        for filling in fillings {
            let order = filled(kind, filling.to_le_bytes(), &mine);
            seeds.push(wire(&[(1, &select), (1, &order), (2, &order)]));
        }
    }
    seeds
}

/// A message with every member of four bytes the same, and `list` where it has one.
fn filled(kind: GameMessageKind, member: [u8; 4], list: &[u8]) -> Vec<u8> {
    let layout = class(kind.into());
    let words = member.repeat(16);
    let members = layout.fields.iter().enumerate().map(|(i, field)| match field.kind {
        Kind::WStr => Member::Str(b"player"),
        Kind::Records8(size) | Kind::Records32(size) => {
            let size_of_one = size as usize;
            Member::Records { size, bytes: &list[..list.len() / size_of_one * size_of_one] }
        }
        Kind::Blob => Member::Blob(&list[..5]),
        Kind::Inputs => Member::Inputs(Vec::new()),
        fixed => {
            let size = fixed.fixed_size().expect("a fixed member");
            let before_blob = matches!(layout.fields.get(i + 1), Some(next) if next.kind == Kind::Blob);
            Member::Fixed(if before_blob { &[5] } else { &words[..size] })
        }
    });
    let message = Outgoing { header: [0, kind.byte(), 0xff, 1], members: members.collect() };
    let mut out = vec![0; ffi::export_size(layout, &message) as usize];
    ffi::export(layout, &message, &mut out);
    out
}

/// Datagrams from senders: `[sender][length][bytes]`.
fn wire(packets: &[(u8, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (sender, bytes) in packets {
        out.push(*sender);
        out.extend((bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(bytes);
    }
    out
}

pub fn tcp_datagrams() -> Vec<Vec<u8>> {
    // key 0 leaves the bytes as they are
    let connect = [0, 0x22, 0xff, 1, 5, 6, 7];
    let reconnect = [0, 0x37, 0xff, 1];
    let tick = [0, 0x26, 0xff, 1, 1, 0, 0, 0];
    vec![
        wire(&[(1, &connect), (1, &tick), (2, &reconnect), (3, &tick)]),
        wire(&[(1, &[]), (2, &[9]), (0, &connect)]),
        wire(&[(1, &[77; 0x200]), (1, &[3; 0x201])]),
    ]
}

pub fn discovery() -> Vec<Vec<u8>> {
    let announce = concat!(
        r#"{"game":{"id":"game_0001","name":"Game","host":{"id":"user_0001","name":"Host","presence":"in_game"},"#,
        r#""players":1,"maxPlayers":2,"status":"open","passwordProtected":false},"#,
        r#""options":{"mapType":3,"startEpoch":1},"lobbyPort":40000}"#
    );
    vec![[b"EELD\x01\x01", announce.as_bytes()].concat(), b"EELD\x01\x02\x9c\x40".to_vec(), b"EELD\x01\x03".to_vec()]
}

// --------------------------------------------------------------------------------------------- saved games

fn words(out: &mut Vec<u8>, values: &[u32]) {
    out.extend(values.iter().flat_map(|v| v.to_le_bytes()));
}

fn text(out: &mut Vec<u8>, bytes: &[u8]) {
    words(out, &[bytes.len() as u32 + 1]);
    out.extend_from_slice(bytes);
    out.push(0);
}

fn packed(input: &[u8], level: u32) -> Vec<u8> {
    let mut out = vec![0; input.len() * 2 + 64];
    let length = compression::compress(input, &mut out, level).expect("a plain input and room for it");
    out.truncate(length as usize);
    out
}

pub fn compression() -> Vec<Vec<u8>> {
    let repeated = b"Empire Earth, ".repeat(40);
    let mixed: Vec<u8> = (0..3000u32).map(|i| (i.wrapping_mul(i) >> 5) as u8).collect();
    let mut seeds = Vec::new();
    for level in [0x400, 0x800, 0x1000] {
        seeds.push(packed(&repeated, level));
        seeds.push(packed(&mixed, level));
    }
    // a level byte and plain bytes, for the way there and back
    seeds.push([&[0], &repeated[..]].concat());
    seeds.push([&[2], &mixed[..]].concat());
    seeds
}

fn put_chunk(out: &mut MemoryBuffer, version: (u32, u32), tag: i32, body: &[u8]) {
    let mut chunk = Chunk::new();
    chunk.begin_save_mut().expect("a new chunk").write_bytes(body).expect("a memory file");
    chunk.finish_save(version.0, version.1, tag);
    chunk.save_to_file(out).expect("a memory file");
}

pub fn chunk() -> Vec<Vec<u8>> {
    [&[1u8, 2, 3, 4][..], &[7; 2000]]
        .map(|body| {
            let mut out = MemoryBuffer::new(1024, true, 1);
            put_chunk(&mut out, (0, 293), 12, body);
            out.contents().to_vec()
        })
        .to_vec()
}

pub fn archive() -> Vec<Vec<u8>> {
    let members = [(&b"a.txt"[..], b"plain".to_vec()), (b"b.bin", packed(&[9; 300], 0x1000))];
    let mut archive = Archive::new();
    for (name, data) in &members {
        archive.fat_insert(name, FatEntry { start: 0, end: 0, length: data.len() as i32 });
    }
    archive.set_tag(b"author", b"us");
    archive.set_file_offsets(12 + archive.fat_size() + archive.tags_size());
    let mut out = MemoryBuffer::new(1024, true, 1);
    archive.write_header(&mut out).expect("a memory file");
    archive.write_fat(&mut out).expect("a memory file");
    archive.write_tags(&mut out).expect("a memory file");
    for (_, data) in &members {
        out.write_bytes(data).expect("a memory file");
    }
    vec![out.contents().to_vec()]
}

fn header(minor: u32) -> Vec<u8> {
    let mut out = Vec::new();
    text(&mut out, b"save");
    text(&mut out, b"description");
    words(&mut out, &[0, minor]);
    text(&mut out, b"names");
    text(&mut out, b"date");
    words(&mut out, &[0]);
    for slot in 0..16 {
        words(&mut out, &[2]);
        text(&mut out, b"computer");
        words(&mut out, &[0, slot, 0, 0, 5]);
        out.extend([0, 1, 0]);
        words(&mut out, &[7]);
    }
    words(&mut out, &[3, 0, 1, 2, 0, 14, 3, 1200, 0, 2]);
    out.extend([1, 0, 0, 0, 1, 0, 1, 0]);
    text(&mut out, b"");
    text(&mut out, b"");
    out.extend([0; 5]);
    text(&mut out, b"map");
    if SaveVersion::minor(minor).has(SaveFeature::LockDifficulty) {
        out.push(1);
    }
    // two players at most, then the sections
    words(&mut out, &[2, 11, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12]);
    for _ in 0..7 {
        text(&mut out, b"sound");
    }
    words(&mut out, &[77]);
    if SaveVersion::minor(minor).has(SaveFeature::Rows) {
        text(&mut out, b"dbobjects\n 32 citizen\n");
    }
    out
}

pub fn save_header() -> Vec<Vec<u8>> {
    vec![header(283), header(293), header(294), header(SaveVersion::CURRENT.minor)]
}

struct Bytes(Vec<u8>);

impl FileOut for Bytes {
    fn put(&mut self, item: Item) {
        match item {
            Item::U32(v) => self.0.extend(v.to_le_bytes()),
            Item::I32(v) => self.0.extend(v.to_le_bytes()),
            Item::U16(v) => self.0.extend(v.to_le_bytes()),
            Item::F32(v) => self.0.extend(v.to_le_bytes()),
            Item::Bool(v) => self.0.push(v.into()),
            Item::Bytes(v) => self.0.extend(v),
        }
    }
}

fn start(minor: u32) -> Vec<u8> {
    let mut out = Vec::new();
    // two teams, the settings (speed 1.0 at byte 17)
    words(&mut out, &[2, 1, 0, 1, 1]);
    let mut settings = [0u8; 32];
    settings[17..21].copy_from_slice(&1f32.to_le_bytes());
    out.extend(settings);
    if SaveVersion::minor(minor).has(SaveFeature::PendingReplants) {
        words(&mut out, &[1, 0x0100_0009]);
    }
    // the unit order and the stepped lists, one forest of one tile, the computer players' schedule
    words(&mut out, &[1, 0x0100_0004, 1, 0x0100_0004, 0, 0, 1, 50, 1, 0, 0, 1, 200]);
    let mut paths = Bytes(out);
    RunningState::default().write(&mut paths);
    paths.0
}

pub fn save_start() -> Vec<Vec<u8>> {
    vec![start(283), start(293)]
}

/// The world section after its start, for two players (the layout of `native_roster.rs`'s own test).
fn roster(minor: u32) -> Vec<u8> {
    let mut out = Vec::new();
    // one area owner, one tile and one region; ten experiment arrays, one value in the first
    words(&mut out, &[1, 9, 0, 0, 0, 1, 22, 1, 9, 1, 3, 1, 9, 1, 77]);
    words(&mut out, &[0; 9]);
    // two players with one town
    words(&mut out, &[123, 2, 0, 1, 10, 0]);
    words(&mut out, &[0; 8]);
    out.extend([0, 1]);
    words(&mut out, &[1, 4]);
    out.extend(b"CMRG");
    // one dead unit
    words(&mut out, &[1, 12, 4, 0, 0, 1, 2]);
    out.push(1);
    words(&mut out, &[0; 18]);
    out.push(1);
    if SaveVersion::minor(minor).has(SaveFeature::GhostScale) {
        words(&mut out, &[2f32.to_bits()]);
    }
    words(&mut out, &[5]);
    out.extend(b"CMRG!");
    // claims, a danger zone, two players' unit order
    words(&mut out, &[1, 4, 1, 250, 2, 0, 1, 10, 11, 12, 2, 1, 9, 2, 0x100_0004, 0x100_0001]);
    // no tile searches, one group with a path request
    words(&mut out, &[0, 2, 0, 0, 1, 1, 0x100_0004]);
    out.push(1);
    words(&mut out, &[8, 0, 0, 77, 0, 0, 0]);
    words(&mut out, &[0; 17]);
    out.extend([0; 4]);
    words(&mut out, &[1, 11, 1, 0x100_0004, 1]);
    out.extend([0; 17]);
    words(&mut out, &[0, 2, 3, 4, 5, 1, 91, 2]);
    out.push(0);
    words(&mut out, &[1]);
    out.extend([0; 17]);
    words(&mut out, &[2, 2, 3, 4, 5, 0, 0, 2, 0, 4, 101, 11, 101, u32::MAX]);
    out
}

pub fn save_roster() -> Vec<Vec<u8>> {
    [283, 293]
        .map(|minor| {
            let mut out = Vec::new();
            words(&mut out, &[2, 2, 1]);
            out.extend(roster(minor));
            out
        })
        .to_vec()
}

/// A flat map's section and its tile types.
fn terrain(width: i32, height: i32) -> (Vec<u8>, Vec<u8>) {
    let side = width + height;
    let rows = ee_sim::units::map_save::diamond_rows(side, height);
    let mut map = Vec::new();
    words(&mut map, &[width as u32, height as u32, 2]);
    for &(left, right) in &rows {
        for _ in left..=right {
            // the height, one word of visibility, no images
            words(&mut map, &[1f32.to_bits(), 3, 0]);
        }
    }
    let mut field = ee_sim::terrain::TerrainField::new(1);
    field.create_flat_mesh(width, height);
    let mut mesh = BufferIo::writer();
    field.save(&mut mesh).expect("a memory file");
    map.extend(mesh.bytes);
    words(&mut map, &[1, 2, 3]);

    let mut types = Vec::new();
    words(&mut types, &[side as u32]);
    for y in 0..side {
        for x in 0..side {
            let (left, right) = rows[y as usize];
            words(&mut types, &[1, if (left..=right).contains(&x) { 4 } else { u32::MAX }]);
        }
    }
    // one chat line, the two flags
    words(&mut types, &[1, 0]);
    text(&mut types, b"player");
    words(&mut types, &[0; 3]);
    text(&mut types, b"hello");
    words(&mut types, &[9]);
    types.extend([0, 1]);
    (map, types)
}

pub fn save_terrain() -> Vec<Vec<u8>> {
    [(1, 1), (3, 3), (6, 4)]
        .map(|(width, height)| {
            let (map, types) = terrain(width, height);
            [&(map.len() as u32).to_le_bytes()[..], &map, &types].concat()
        })
        .to_vec()
}

pub fn save_file() -> Vec<Vec<u8>> {
    [283, 293, 294]
        .map(|minor| {
            let (map, types) = terrain(2, 2);
            let mut checksum = vec![0];
            words(&mut checksum, &[1]);
            text(&mut checksum, b"all");
            words(&mut checksum, &[5]);
            let camera = [1f32, 2., 3.].map(f32::to_le_bytes).concat();
            let mut players = Vec::new();
            words(&mut players, &[2, 2, 1, 0]);
            let world = [start(minor), roster(minor), types].concat();
            let sections = [
                (1, checksum),
                (2, 7u32.to_le_bytes().to_vec()),
                (3, camera),
                (4, map),
                (5, players),
                (6, vec![0; 64]),
                (7, world),
                (8, vec![1; 700]),
                (10, vec![0; 8]),
                (11, vec![0; 8]),
                (12, vec![0; 8]),
            ];
            let mut out = MemoryBuffer::new(4096, true, 1);
            out.write_bytes(&header(minor)).expect("a memory file");
            for (tag, body) in sections {
                put_chunk(&mut out, (0, minor), tag, &body);
            }
            [&(out.contents().len() as u32).to_le_bytes()[..], out.contents()].concat()
        })
        .to_vec()
}

pub fn save_regions() -> Vec<Vec<u8>> {
    vec![vec![0; 4], [&9u32.to_le_bytes()[..], b"CMRG\x01\0\0\0\x07"].concat()]
}

pub fn path_storage() -> Vec<Vec<u8>> {
    [StorageKind::Hashed, StorageKind::Bounded, StorageKind::Terrain]
        .map(|kind| {
            let mut storage = Storage::new(kind);
            for i in 0..5 {
                storage.new_node(TilePoint { x: i, y: i + 1 });
            }
            storage.to_bytes()
        })
        .to_vec()
}

pub fn graph_storage() -> Vec<Vec<u8>> {
    [GraphKind::Hashed, GraphKind::Terrain]
        .map(|kind| {
            let mut storage = GraphStorage::new(kind);
            for i in 0..5 {
                storage.new_node(TilePoint { x: i, y: i + 1 }, AreaHandle::from_raw(9), i + 2);
            }
            storage.to_bytes()
        })
        .to_vec()
}

pub fn save_effects() -> Vec<Vec<u8>> {
    // the last handle, no effects, one handle to destroy
    let mut out = Vec::new();
    words(&mut out, &[9, 0, 1, 7]);
    vec![vec![0; 12], out]
}

/// `[block][bytes]`: a script's memory, the two states of a computer player, and the checkpoint of none.
pub fn ai_blocks() -> Vec<Vec<u8>> {
    let mut memory = Vec::new();
    let list = Value::Array(vec![Value::Bool(true), Value::Int(-1)]);
    let pairs = vec![(OwnedKey::Int(2), Value::Str(b"x".to_vec())), (OwnedKey::Str(b"b".to_vec()), list)];
    lua_value::encode(&Value::Map(pairs), &mut memory);
    let next = next_save::NextSave {
        epoch: 3,
        events: vec![next_save::StrategyEvent::from_record(ee_sim::ai::names::StrategyEventKind::ProductionLost, 7, 2)],
        results: vec![next_save::OrderResult { verb: b"train".to_vec(), code: 1, reason: -1, count: 4 }],
        memory: memory.clone(),
        spots: vec![next_save::EeAiNextSpot { player: 2, x: 3, y: 4, time: 5, unit: 0 }],
        ..Default::default()
    };
    let units = UnitsSave {
        held: vec![3, 9],
        events: vec![UnitsEvent { kind: UnitEventKind::Died, unit: 5, other: 6, unit_type: 7, amount: -1, time: 1000 }],
        forward: vec![[4, 8, 600]],
        memory: vec![EeAiUnitsRemembered { id: 40, player: 2, unit_type: 3, building: 1, ..Default::default() }],
        hurt: vec![[65537, 99]],
        marks: vec![EeAiUnitsMark { x: 1, y: 2, r: 3, value: 4, until: 5 }],
        trades: vec![[1, 2, 3, 4]],
        ..Default::default()
    };
    [(0, memory), (1, next_save::encode(&next)), (2, units_save::encode(&units))]
        .map(|(block, bytes)| [&[block][..], &bytes].concat())
        .to_vec()
}

/// A turn without inputs, and a tape of it (`ee_sim::units::tick_driver::offline` has the layouts).
pub fn input_batches() -> Vec<Vec<u8>> {
    let mut batch = b"EEIB\x01".to_vec();
    words(&mut batch, &[0]);
    batch.extend([1, 1]);
    words(&mut batch, &[10]);
    batch.extend([0, 0xff]);
    words(&mut batch, &[0]);
    let mut tape = b"EEIT\x01".to_vec();
    words(&mut tape, &[0, batch.len() as u32]);
    tape.extend(&batch);
    words(&mut tape, &[0, 0]);
    vec![batch, tape]
}

/// One player with one unit, between two turns; with and without the player's progress.
pub fn match_archive() -> Vec<Vec<u8>> {
    let me = PlayerId::new(1).expect("a player's number");
    let mut world = World::new();
    let mut seat = Seat::human(me);
    seat.next_unit = 77;
    Roster { seats: vec![seat], teams: vec![vec![me]] }.install(&mut world).expect("one seat");
    let mut unit = Box::new(Unit::new(false));
    unit.rts.object_kind = ObjectKind::Unit;
    unit.rts.unit_id = SavedUnitId::from_parts(me, 1).raw();
    unit.rts.player = Some(me);
    unit.unit.hit_points = 50;
    let (_, handle) = world.units_mut().insert(unit, false);
    let player = world.player_mut(me).expect("the seat's player");
    player.rts.unit_count = 1;
    player.objects.first_unit = Some(handle);
    player.objects.last_unit = player.objects.first_unit;
    player.buckets[1].first = Some(handle);
    player.buckets[1].count = 1;
    world.set_standalone_rate(4, 1.);
    world.restore_gameplay_seed(741);
    world.start_offline_projectiles();
    drop(world.take_outputs());
    let mut server = Server { time_of_day: 0.25, yaw: 0.75, ..Default::default() };
    server.cursor.selection[1] = 9;
    let store = WorldStore::new(world);
    let sections = || MatchSections { terrain: false, units: MatchUnits::All, round: None, ai: false };
    vec![
        MatchArchive::save_with_progress(&store, &server, sections()).expect("a small match"),
        MatchArchive::save(&store, &server, sections()).expect("a small match"),
    ]
}

pub fn civ_file() -> Vec<Vec<u8>> {
    let mut old = Vec::new();
    words(&mut old, &[5]);
    old.extend(b"Rome\0");
    words(&mut old, &[3, 1, 2, 3]);
    let keyed = "eedata: civilization\nformat: 3\nname: \"Rome\"\nupgrades:\n  - speed.1\n  - \"range.2\"\n";
    vec![old, keyed.into()]
}

// ----------------------------------------------------------------------------------------------- data text

pub fn yaml() -> Vec<Vec<u8>> {
    [
        concat!(
            "%YAML 1.2\n---\needata: test\nformat: 3\nrecords:\n",
            "  - id: one\n    value: 1.5\n  - {id: two, list: [1, 0x2, -3]}\n"
        ),
        concat!(
            "a: &x {b: 1}\nc: 'single ''quote'\nd: \"esc \\x41 \\u00e9\"\n",
            "e: |\n  block\n  text\nf: >-\n  folded\n  text\n"
        ),
        "eedata: civilization\nname: Rome\nupgrades: [a.1, b.2] # note\n",
        "- 1\n- - 2\n  - 3\n- ~\n",
    ]
    .map(|s| s.as_bytes().to_vec())
    .to_vec()
}

pub fn csv() -> Vec<Vec<u8>> {
    [
        "#eedata dbtest\n#format 3\n# note\n\nrow,id,value\n0,one,1.5\n1,\"two, \"\"quoted\"\"\",-2\n",
        "\u{feff}a,b\r\n1,2\r\n\r\n\"3\n4\",5\r\n",
    ]
    .map(|s| s.as_bytes().to_vec())
    .to_vec()
}

pub fn numbers() -> Vec<Vec<u8>> {
    [
        "0",
        "-128",
        "0xff",
        "4294967295",
        " 12\t",
        "true",
        "1.5e-7",
        "-.5",
        ".inf",
        "3.4028235e38",
        "0x7fc00001",
        "1e-46",
        "plain \"text\" \\ \u{e9}\n\t\u{85}\u{2028}",
    ]
    .map(|s| s.as_bytes().to_vec())
    .to_vec()
}

/// The id of a table's row 0.
fn first_id(table: &Table) -> &'static str {
    // dbtechtree has its own rows and the epochs' in one list of ids
    let other = if table.name == "epochs" { "age" } else { "one" };
    table.row_names.iter().find(|r| r.row == 0).map_or(other, |r| r.name)
}

/// The texts beside the one under test: every other table's own seed (one row).
pub fn beside(name: &str) -> Option<Vec<u8>> {
    static TEXTS: std::sync::LazyLock<Vec<Vec<u8>>> =
        std::sync::LazyLock::new(|| TABLES.iter().map(|t| table_text(t).into_bytes()).collect());
    TABLES.iter().position(|t| t.name == name).map(|at| TEXTS[at].clone())
}

/// A table's text with one row, every column zero (or the least it may be, or a plain name).
fn table_text(table: &Table) -> String {
    let least: Vec<String> =
        table.record.fields.iter().map(|f| table.least_of(f.name).unwrap_or(0).to_string()).collect();
    let mut columns: Vec<(String, &str)> = Vec::new();
    if table.container == ee_data::spec::Container::Techtree {
        let epochs = TABLES.iter().find(|t| t.name == "epochs").expect("the epochs table");
        columns.push(("epoch".into(), first_id(epochs)));
    }
    // an epoch's row is its place
    if table.name != "epochs" {
        columns.push(("row".into(), "0"));
    }
    columns.push(("id".into(), first_id(table)));
    for (field, least) in table.record.fields.iter().zip(&least) {
        let apart = [table.epoch_flags, table.levels_field].contains(&Some(field.name));
        if apart || table.find_ref(field.name).is_some() {
            continue;
        }
        let name = field.name;
        match field.ty {
            Type::Str => columns.push((name.into(), "name")),
            Type::PairF32 => {
                columns.extend((0..field.count * 2).map(|k| (format!("{name}[{}][{}]", k / 2, k % 2), "0")))
            }
            // an epoch's key is 0
            _ if table.name == "dbtechtree" && name == "mID" => columns.push((name.into(), "1")),
            _ if field.count == 1 => columns.push((name.into(), least)),
            _ => columns.extend((0..field.count).map(|k| (format!("{name}[{k}]"), "0"))),
        }
    }
    let name = table.name;
    if table.yaml {
        let mut out = format!("eedata: {name}\nformat: 3\nrecords:\n");
        for (i, (column, value)) in columns.iter().filter(|c| !c.0.contains('[')).enumerate() {
            out += &format!("  {} {column}: {value}\n", if i == 0 { '-' } else { ' ' });
        }
        return out;
    }
    let names: Vec<&str> = columns.iter().map(|c| c.0.as_str()).collect();
    let values: Vec<&str> = columns.iter().map(|c| c.1).collect();
    format!("#eedata {name}\n#format 3\n{}\n{}\n", names.join(","), values.join(","))
}

pub fn db_tables() -> Vec<Vec<u8>> {
    TABLES.iter().enumerate().map(|(i, table)| [&[i as u8], table_text(table).as_bytes()].concat()).collect()
}

const COMBAT: &str = "\
damage: {minimum: 2, fanatic_factor: 1.5, elevation_step: 0.5, ally_factor: 0, trample_damage: 3}
elevation:
  attackers: [land]
  targets: [land, building]
morale: {positive_factor: 0.5, negative_factor: 0.25, buildings: [@dbobjects]}
ticks: {regeneration: 7, power_regeneration: 9}
";
const GAME_OPTIONS: &str = "\
map_sizes:
  - {id: little, name: 1, tiles: 40, script_size: 0}
  - {id: big, name: 2, tiles: 90, script_size: 5}
map_size_default: big
speeds:
  - {id: only, name: 3, factor: 1.25}
speed_default: only
difficulties:
  - {id: plain, name: 4, ai_level: 1, damage_scale_human_target: 1, ai_cheats: [cost, reveal]}
unit_limit: {minimum: 10, maximum: 100, step: 5, default: 50}
wonders_for_victory: {maximum: 4, default: 2}
defeat_without_recovery: true
";
const CIV_BUILDER: &str = "\
attributes:
  - {id: sharp, level: 1, name: 5, applies: [{stat: attack}, {stat: attack, mode: add, only_category: land}]}
  - {id: gather, level: 2, name: 6, applies: [{stat: gather_time, slot: 3, mode: multiply}]}
  - id: gift
    level: 3
    applies:
      - {stat: power, power: @dbcivpowers}
powers_category: {id: gifts, name: 7, cost: 10, level_value: 1.5}
";
const CIV_POWERS: &str = "\
powers:
  - power: @dbcivpowers
    effects:
      - {do: research_if_researched, if_researched: @dbtechtree, tech: @dbtechtree}
      - {do: load_sound, sound: @dbsounds}
      - {do: load_effect, effect: @dbgfxeffects}
      - {do: pulse_sight, unit_type: @dbobjects}
      - do: enable_camouflage
";
const PERSONALITIES: &str = "\
personalities:
  - id: calm
    epoch_pressure: {start: 0.25, full: 0.5, stone_span: 10, safe_bonus: 0}
    economy:
      surplus: 100
      floor: {food: 0.5, iron: 0.25}
      demand_split: false
    military: {standing_army: 0.5, militia: true, prehistoric_army: 2}
  - id: wild
assign: [wild, calm]
";
const CIVILIZATIONS: &str = "\
records:
  - {row: 0, id: first, levels: [{attribute: attack, value: 0.5, bonus: 0.25}]}
  - {id: second}
";
const EPOCHS: &str = "\
records:
  - {id: dawn, music: [@dbmusic]}
  - id: noon
    citizen: {high_tech_tools: true, removal_effects: [@dbgfxeffects], removal_sound: @dbsounds, removal_thunder_every: 3}
";

/// `[document][text]`; `@table` in the texts above is the id of that table's row in [`beside`].
pub fn rules() -> Vec<Vec<u8>> {
    let mut bodies = vec![
        ("combat", COMBAT),
        ("gameoptions", GAME_OPTIONS),
        ("civbuilder", CIV_BUILDER),
        ("civpowers", CIV_POWERS),
        ("aipersonalities", PERSONALITIES),
        ("dbcivilization", CIVILIZATIONS),
        ("epochs", EPOCHS),
    ];
    bodies.extend(documents().map(|name| (name, "")));
    let index = |name: &str| documents().position(|d| d == name).expect("a document") as u8;
    let with_ids =
        |body: &str| TABLES.iter().fold(body.to_string(), |text, t| text.replace(&format!("@{}", t.name), first_id(t)));
    bodies
        .into_iter()
        .map(|(name, body)| {
            let text = format!("eedata: {name}\nformat: 3\n{}", with_ids(body));
            [&[index(name)][..], text.as_bytes()].concat()
        })
        .collect()
}

// -------------------------------------------------------------------------------------------------- media

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    // the reader does not check it
    out.extend([0; 4]);
}

/// A PNG of `raw` scan lines in one stored block; `kind` its bit depth, colour type and interlacing.
fn png_file(size: (u32, u32), raw: &[u8], kind: [u8; 3], extra: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = [size.0.to_be_bytes(), size.1.to_be_bytes()].concat();
    let [depth, color, interlace] = kind;
    header.extend([depth, color, 0, 0, interlace]);
    png_chunk(&mut out, b"IHDR", &header);
    for (kind, data) in extra {
        png_chunk(&mut out, kind, data);
    }
    let length = raw.len() as u16;
    let mut idat = vec![0x78, 0x01, 1];
    idat.extend(length.to_le_bytes());
    idat.extend((!length).to_le_bytes());
    idat.extend_from_slice(raw);
    let (mut a, mut b) = (1u32, 0u32);
    for &v in raw {
        a = (a + u32::from(v)) % 65521;
        b = (b + a) % 65521;
    }
    idat.extend((b << 16 | a).to_be_bytes());
    png_chunk(&mut out, b"IDAT", &idat);
    png_chunk(&mut out, b"IEND", b"");
    out
}

pub fn png() -> Vec<Vec<u8>> {
    let rgb = [0, 1, 2, 3, 4, 5, 6, 0, 7, 8, 9, 10, 11, 12];
    vec![
        png_file((2, 2), &rgb, [8, 2, 0], &[]),
        png_file((1, 1), &[0, 1, 2, 3, 200], [8, 6, 0], &[(b"tEXt", b"ee:surface\x0064x128")]),
        png_file((2, 1), &[0, 0, 1], [8, 3, 0], &[(b"PLTE", &[10, 20, 30, 40, 50, 60]), (b"tRNS", &[128])]),
        png_file((2, 1), &[0, 0xf1], [4, 0, 0], &[]),
        png_file((1, 1), &[0, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc], [16, 2, 0], &[]),
        png_file((1, 1), &[0, 1, 2, 3, 4], [8, 6, 1], &[]),
        png_file((2, 3), &[1, 10, 5, 2, 1, 1, 3, 2, 2], [8, 0, 0], &[]),
    ]
}

fn base64(data: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        for k in 0..4 {
            let digit = DIGITS[(n >> (18 - 6 * k) & 63) as usize] as char;
            out.push(if k <= c.len() { digit } else { '=' });
        }
    }
    out
}

/// One triangle with a morph target, a tag point and a material. `uri`: the buffer's member; `extension`: the
/// mesh node's.
fn triangle(uri: &str, extension: &str) -> String {
    let mut nodes = String::from(r#"{"name":"axes","matrix":[1,0,0,0,0,0,-1,0,0,1,0,0,0,0,0,1],"children":[1]},"#);
    nodes += &format!(r#"{{"name":"box.001","mesh":0,"children":[2]{extension}}},"#);
    nodes += r#"{"name":"tag","translation":[1.5,2.5,3.5]}"#;
    let view = |offset: u32, length: u32| format!(r#"{{"buffer":0,"byteOffset":{offset},"byteLength":{length}}}"#);
    let views = [view(0, 36), view(36, 36), view(72, 24), view(96, 36), view(132, 6)].join(",");
    let accessor = |view: u32, component: u32, kind: &str| {
        format!(r#"{{"bufferView":{view},"componentType":{component},"count":3,"type":"{kind}"}}"#)
    };
    let accessors = [
        accessor(0, 5126, "VEC3"),
        accessor(1, 5126, "VEC3"),
        accessor(2, 5126, "VEC2"),
        accessor(3, 5126, "VEC3"),
        accessor(4, 5123, "SCALAR"),
    ]
    .join(",");
    let primitive = concat!(
        r#"{"attributes":{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2},"indices":4,"material":0,"#,
        r#""targets":[{"POSITION":3}]}"#
    );
    let material = concat!(
        r#"{"name":"m","pbrMetallicRoughness":{"baseColorTexture":{"index":0}},"#,
        r#""extras":{"ee_textureIndex":7}}"#
    );
    [
        r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":["#,
        &nodes,
        r#"],"meshes":[{"primitives":["#,
        primitive,
        r#"]}],"materials":["#,
        material,
        r#"],"textures":[{"source":0}],"images":[{"uri":"tex.png"}],"accessors":["#,
        &accessors,
        r#"],"bufferViews":["#,
        &views,
        r#"],"buffers":[{"byteLength":138"#,
        uri,
        "}]}",
    ]
    .concat()
}

fn triangle_bytes() -> Vec<u8> {
    let positions = [0.0f32, 0., 0., 1., 0., 0., 0., 1., 0.];
    let normals = [0.0f32, 0., 1., 0., 0., 1., 0., 0., 1.];
    let texture = [0.0f32, 0., 1., 0., 0., 1.];
    // the second frame's moves
    let moves = [0.1f32, 0., 0., 0., 0., 0., 0., 0., 0.];
    let floats = [&positions[..], &normals, &texture, &moves].concat();
    let mut out: Vec<u8> = floats.iter().flat_map(|v| v.to_le_bytes()).collect();
    out.extend([0, 0, 1, 0, 2, 0]);
    out
}

/// Small pictures of a fixed pattern: colour and grey, baseline with restarts and progressive.
pub fn jpeg() -> Vec<Vec<u8>> {
    use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
    [
        (ColorType::Rgb, SamplingFactor::F_2_2, false),
        (ColorType::Rgb, SamplingFactor::F_1_1, true),
        (ColorType::Rgb, SamplingFactor::F_2_1, false),
        (ColorType::Luma, SamplingFactor::F_1_1, false),
        (ColorType::Luma, SamplingFactor::F_1_1, true),
    ]
    .map(|(color, sampling, progressive)| {
        let mut out = Vec::new();
        let mut encoder = Encoder::new(&mut out, 60);
        encoder.set_sampling_factor(sampling);
        encoder.set_progressive(progressive);
        if !progressive {
            encoder.set_restart_interval(2);
        }
        let samples = if matches!(color, ColorType::Luma) { 1 } else { 3 };
        let pixels: Vec<u8> = (0..21 * 18 * samples).map(|i| (i * i / 7) as u8).collect();
        encoder.encode(&pixels, 21, 18, color).expect("a picture");
        out
    })
    .to_vec()
}

pub fn gltf() -> Vec<Vec<u8>> {
    let uri = format!(r#","uri":"data:application/octet-stream;base64,{}""#, base64(&triangle_bytes()));
    let extension = r#","extensions":{"EE_model":{"radii":[6.5,6.5],"vertexStarts":[0],"lod0Ranges":[[0,1]]}}"#;
    let sparse = concat!(
        r#"{"asset":{"version":"2.0"},"nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"#,
        r#""accessors":[{"componentType":5126,"count":3,"type":"VEC3","sparse":{"count":1,"#,
        r#""indices":{"bufferView":0,"componentType":5121},"values":{"bufferView":1}}}],"#,
        r#""bufferViews":[{"buffer":0,"byteLength":1},{"buffer":0,"byteOffset":4,"byteLength":12}],"#,
        r#""buffers":[{"byteLength":16,"uri":"data:;base64,AAAAAAAAgD8AAIA/AACAPw=="}]}"#
    );
    vec![triangle(&uri, "").into_bytes(), triangle(&uri, extension).into_bytes(), sparse.into()]
}

pub fn glb() -> Vec<Vec<u8>> {
    let mut json = triangle("", "").into_bytes();
    json.resize(json.len().next_multiple_of(4), b' ');
    let mut bin = triangle_bytes();
    bin.resize(bin.len().next_multiple_of(4), 0);
    let mut out = b"glTF".to_vec();
    words(&mut out, &[2, (12 + 8 + json.len() + 8 + bin.len()) as u32, json.len() as u32]);
    out.extend(b"JSON");
    out.extend(json);
    words(&mut out, &[bin.len() as u32]);
    out.extend(b"BIN\0");
    out.extend(bin);
    vec![out]
}

// -------------------------------------------------------------------------------------------------- lobby

pub fn lobby_json() -> Vec<Vec<u8>> {
    const USER: &str = r#"{"id":"user_0001","name":"Player","presence":"online"}"#;
    const GAME: &str = concat!(
        r#"{"id":"game_0001","name":"Game","host":{"id":"user_0001","name":"Player","presence":"online"},"#,
        r#""players":1,"maxPlayers":2,"status":"open","passwordProtected":false}"#
    );
    const TIME: &str = "2026-12-09T10:00:00Z";
    let staging = concat!(
        r#"{"game":GAME,"slots":[{"index":0,"kind":"human","user":USER}],"#,
        r#""settings":{"file":null,"fileName":null},"revision":1"#
    );
    let samples = [
        r#"{"type":"chat","roomId":"room_0001","line":{"from":USER,"text":"hi","at":"TIME","scope":"room"}}"#.into(),
        r#"{"type":"presence","user":USER}"#.into(),
        r#"{"type":"room_updated","room":{"id":"room_0001","name":"Lobby","members":2,"passwordProtected":true}}"#
            .into(),
        r#"{"type":"game_listed","game":GAME}"#.into(),
        format!(r#"{{"type":"staging","staging":{staging}}}}}"#),
        // a staging room and a slot's patch in one object: both types read it
        format!(r#"{staging},"kind":"computer","team":2,"civilization":null}}"#),
        r#"{"type":"removed_from_game","gameId":"game_0001","reason":"host_left"}"#.into(),
        concat!(
            r#"{"type":"launch","launch":{"gameId":"game_0001","ticket":"t","#,
            r#""relay":"wss://lobby.example.org/relay","peer":1}}"#
        )
        .into(),
        r#"{"gameId":"game_0001","peer":0,"direct":{"host":"192.168.1.20","gamePort":33334,"transferPort":33335}}"#
            .into(),
        r#"{"type":"session_ended","reason":"banned"}"#.into(),
        concat!(
            r#"{"accessToken":"a","expiresIn":60,"refreshToken":"r","account":{"id":"user_0001","name":"Player","#,
            r#""email":"player@example.org","emailVerified":true,"created":"2026-01-02T03:04:05.678+01:00"}}"#
        )
        .into(),
        r#"{"grant":"password","name":"Player","password":"not a secret","clientVersion":"1.0"}"#.into(),
        r#"{"name":"Player","password":"not a secret","email":"player@example.org","acceptTermsVersion":1}"#.into(),
        concat!(
            r#"{"name":"Game","password":"p","maxPlayers":4,"identity":{"build":"59bdf152c","data":"d4t4"},"#,
            r#""settings":{"file":null}}"#
        )
        .into(),
        r#"{"userId":"user_0001","reason":"cheating","detail":"text"}"#.into(),
        concat!(
            r#"{"name":"Server","apiVersion":"1.0","minClientVersion":"1.0","#,
            r#""news":[{"title":"t","body":"b","published":"TIME"}]}"#
        )
        .into(),
        r#"{"type":"about:blank","title":"Not found","status":404,"code":"not_found"}"#.into(),
        r#"{"server":"https://lobby.example.org","allow_insecure_loopback":true,"ca_file":""}"#.into(),
        r#"{"text":"hello","teamOnly":true}"#.to_string(),
    ];
    samples.map(|s| s.replace("GAME", GAME).replace("USER", USER).replace("TIME", TIME).into_bytes()).to_vec()
}

pub fn relay_frame() -> Vec<Vec<u8>> {
    use ee_lobby_api::relay::{Channel, Control, Frame};
    let frames = [
        Frame::new(Channel::Game, 1, vec![0, 0x26, 0xff, 1]),
        Frame::new(Channel::Transfer, 0, vec![7; 40]),
        Frame::control(2, Control::PeerJoined),
        Frame::control(2, Control::KeepAlive),
    ];
    frames.map(|f| f.encode().expect("a small frame")).to_vec()
}
