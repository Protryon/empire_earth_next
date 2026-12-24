//! A received message after its decoding: run in a World, where its unit, class, group, player and technology numbers
//! are another machine's word.

use ee_sim::app::storm::{StormContinent, StormSector, StormTerrain};
use ee_sim::astar::continent_grid::TilePoint;
use ee_sim::ids::{ClassId, PlayerHandle, PlayerId, SavedUnitId};
use ee_sim::message_ids::EEMessageID;
use ee_sim::netmsg::batch::TickHeader;
use ee_sim::netmsg::bodies::replay::{Cursor, LocalInputs, Message, Rules, Supplement};
use ee_sim::netmsg::ffi::{self, Incoming};
use ee_sim::netmsg::records::{self, EE_NETMSG_RECORD_BYTES};
use ee_sim::unit_ids::EEUnitCategory as Category;
use ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
use ee_sim::units::player::{refs_of, with_ref};
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::world::{Map, Player, Unit, UnitClass};
use ee_sim::World;

const SIDE: usize = 64;
/// The classes there are: a citizen, a building, a soldier, a ship that carries units, a plane.
pub const CLASSES: [(u16, Category); 5] = [
    (17, Category::kUnitCategoryLandCitizen),
    (18, Category::kUnitCategoryBuilding),
    (19, Category::kUnitCategoryLand),
    (20, Category::kUnitCategoryNavalTransport),
    (21, Category::kUnitCategoryAirplane),
];

/// Unit `number` of the player.
pub fn unit_id(player: PlayerId, number: u32) -> u32 {
    SavedUnitId::from_parts(player, number).raw()
}

fn seat(number: u8) -> PlayerId {
    PlayerId::new(number).expect("a seat")
}

/// Two human players on flat land, each with a technology for each class and one unit of it (numbers 1 to 5).
pub fn small_world() -> WorldStore {
    let mut world = World::new();
    world.set_standalone_rate(2, 1.0);
    for (class, category) in CLASSES {
        let mut row = UnitClass::new();
        row.fields.mCategory = category as u32;
        row.fields.mUnitType = class.into();
        row.fields.mTerrainTypes[0] = true;
        row.fields.mDomains = 2;
        world.unit_classes_mut().insert(ClassId::new(class), row);
    }
    for id in [1, 2].map(seat) {
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = id.raw().into();
        player.rts.mSlot = id.raw();
        player.lists = Some(Box::default());
        player.saved.mResourceCaps = [1000; _];
        let tree = world.tech_mut().new_tree();
        player.objects.mTechnologies = Some(tree);
        let epoch = world.tech_mut().prepare_epoch(tree, 0);
        for (class, _) in CLASSES {
            let node = world.tech_mut().prepare_node(epoch);
            let data = &mut world.tech_mut().node_data_mut(node).expect("a new node").fields;
            (data.mID, data.mMakesUnit, data.mUnitClass) = (i32::from(class) + 100, true, class.into());
            world.tech_mut().index_database_node(epoch, 0, node);
        }
        world.set_player(id, player);
        world.initialize_player_groups(id);
    }
    land(&mut world);
    let store = WorldStore::new(world);
    for id in [1, 2].map(seat) {
        for (number, (class, _)) in (1_u16..).zip(CLASSES) {
            add_unit(&store, id, number, ClassId::new(class));
        }
    }
    store
}

fn land(world: &mut World) {
    let mut map = Box::new(Map::new(1.0));
    map.rts.mSize = SIDE as _;
    map.rts.mL195608 = 32;
    map.rts.mL19560C = 94;
    map.rts.mL195610 = 31;
    map.rts.mF1955F4 = 1.0;
    map.terrain.create_flat_mesh(32, 32);
    map.reserve_tiles(SIDE * SIDE);
    map.reset_grid(SIDE * SIDE);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (index, _) = map.take_next_tile(0.0).expect("a reserved tile");
            map.set_grid_slot(x as _, y as _, Some(index));
            map.tile_mut(x as i64, y as i64).expect("a new tile").set_terrain_type(0);
        }
    }
    world.install_map(map);
    let links: Vec<_> = (2_u16..=129).map(|n| [n]).collect();
    let sectors: Vec<_> = (0_i32..)
        .zip(&links)
        .map(|(index, next)| {
            let at = [index / 64, index % 64];
            StormSector { center: at, location: at, kind: 1, neighbors: if index == 127 { &[] } else { next } }
        })
        .collect();
    let grid: Vec<_> = (1_u16..=4096).map(|id| id.min(128)).collect();
    let continents = [StormContinent { category: 1, tiles: &[TilePoint { x: 8, y: 32 }] }];
    StormTerrain { continents: &continents, sectors: &sectors, grid: &grid }.install(world).expect("flat land");
}

fn add_unit(store: &WorldStore, owner: PlayerId, number: u16, class: ClassId) {
    let (player, unit) = store.update(|world| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mPlayer = Some(owner);
        unit.rts.mUnitID = unit_id(owner, number.into());
        unit.rts.mIsValid = true;
        // (the land is a diamond in the square of tiles: its middle holds them all)
        let (x, y) = (20 + 8 * i32::from(owner.raw()), 26 + 2 * i32::from(number));
        (unit.rts.mTileX, unit.rts.mTileY) = (x as _, y as _);
        unit.unit.mHitPoints = 50;
        unit.unit.mUnitClass = Some(class);
        unit.complex.mIsCommandable = true;
        unit.waypoints = Some(Box::default());
        unit.physical_model.location.m[0][3] = x as f32 + 0.5;
        unit.physical_model.location.m[1][3] = y as f32 + 0.5;
        let (key, handle) = world.units_mut().insert_unit(unit, false);
        world.units_mut().get_mut(key).expect("the new unit").unit.mComplexUnit = Some(key);
        (world.player(owner).expect("the owner").as_handle(), handle)
    });
    with_ref(&refs_of(store, PlayerHandle::from_u64(player)).expect("the owner"), |p| {
        store.update(|world| p.add_unit(store, unit, true, world))
    });
}

/// A received game message as the game takes it apart: the record's bytes, its list and its text.
struct Received<'a> {
    kind: u8,
    fast: u8,
    fields: [u8; EE_NETMSG_RECORD_BYTES],
    list: &'a [u8],
    text: Option<&'a [u8]>,
}

/// (`ee_game::gamecpp::mrecord::new_record_from`, over the same tables.)
fn receive(data: &[u8]) -> Option<Received<'_>> {
    let kind = *data.get(1)?;
    let class = records::ee_netmsg_record_class(kind);
    if class == u32::MAX {
        return None;
    }
    let imported = ffi::try_import(class, data).ok()?;
    let mut message = Received { kind, fast: 0, fields: [0; EE_NETMSG_RECORD_BYTES], list: &[], text: None };
    for (index, member) in (0..).zip(&imported.members) {
        let field = records::ee_netmsg_record_field(class, index);
        match *member {
            Incoming::Fixed(bytes) if index == 0 => message.fast = bytes[0],
            Incoming::Fixed(bytes) => message.fields[field.offset as usize..][..bytes.len()].copy_from_slice(bytes),
            Incoming::Str { offset, len } => message.text = Some(&data[offset + 4..][..len]),
            Incoming::Records { offset, count } => message.list = &data[offset..][..count * field.size as usize],
            Incoming::Blob { bytes, .. } => message.list = bytes,
            Incoming::Inputs { .. } => {}
        }
    }
    Some(message)
}

/// `[slot][length, u16 little-endian][message]`, repeated.
fn packets(mut data: &[u8]) -> impl Iterator<Item = (u8, &[u8])> {
    std::iter::from_fn(move || {
        let (&[slot, low, high], rest) = data.split_first_chunk()?;
        let (packet, tail) = rest.split_at(usize::from(u16::from_le_bytes([low, high])).min(rest.len()));
        data = tail;
        Some((slot, packet))
    })
}

/// Received messages of players 1 and 2, one after the other, in the small world.
pub fn run_messages(data: &[u8]) {
    let store = small_world();
    let mut cursor = Cursor::default();
    let rules = Rules { ticks_per_second: 2, cheats_enabled: false, victory: None };
    for (slot, packet) in packets(data).take(32) {
        let Some(received) = receive(packet) else { continue };
        let Received { kind, fast, fields, list, text } = received;
        let mut message = Message { slot: slot % 4, target: 0xff, kind, fast, fields, list };
        let extra = [match text {
            None => Supplement::None,
            Some(text) if kind == EEMessageID::kMessageInGameChat as u8 => Supplement::Chat(text),
            // (no resource: the player's own name)
            Some(name) if kind == EEMessageID::kMessageCivUpgradesPurchased as u8 => {
                Supplement::Civilization { name, resource: 0, can_buy: true, allow_custom: true }
            }
            Some(text) => Supplement::Text(text),
        }];
        let local = LocalInputs { player: Some(seat(1)), fields: &extra, dialog: None };
        let header = TickHeader { inputs: 1, ticks: 0, speed_divisor: 1 };
        // A refused message is an answer; it must only not end the process.
        let _ = cursor.play_with_local(&store, rules, header, std::slice::from_mut(&mut message), local);
    }
}
