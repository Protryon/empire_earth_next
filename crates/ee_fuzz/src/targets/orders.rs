//! A received message after its decoding: run in a World, where its unit, class, group, player and technology numbers
//! are another machine's word.

use ee_base::net_slot::NetSlot;
use ee_game::civilization::civ_init;
use ee_sim::app::storm::{StormContinent, StormSector, StormTerrain};
use ee_sim::astar::continent_grid::TilePoint;
use ee_sim::astar::kinds::{ContinentCategory, TileKind};
use ee_sim::game_ids::TerrainType;
use ee_sim::ids::{ClassId, PlayerId, SavedUnitId, TechnologyId};
use ee_sim::message_ids::{GameMessageKind, MessageKind};
use ee_sim::netmsg::batch::TickHeader;
use ee_sim::netmsg::bodies::replay::{Cursor, LocalInputs, Message, Rules, Supplement};
use ee_sim::netmsg::ffi::{self, Incoming};
use ee_sim::netmsg::records::{self, EE_NETMSG_RECORD_BYTES};
use ee_sim::netmsg::session::players_send;
use ee_sim::unit_ids::{Domains, EEUnitCategory as Category};
use ee_sim::units::cls_answers::num_goal_queues;
use ee_sim::units::goals::grow_unit_goal_queues;
use ee_sim::units::kinds::ObjectKind;
use ee_sim::units::player::{refs_of, with_ref};
use ee_sim::units::player_objects::CivilizationFile;
use ee_sim::wide_text::WideText;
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

/// Two human players on flat land, each with a technology for each class and one unit of it (numbers 1 to 5), and
/// player 0, whom every game has.
pub fn small_world() -> WorldStore {
    let mut world = World::new();
    world.set_standalone_rate(2, 1.0);
    for (class, category) in CLASSES {
        let mut row = UnitClass::new();
        row.fields.category = category;
        row.fields.unit_type = ClassId::new(class);
        row.fields.terrain_types[0] = true;
        row.fields.domains = Domains::LAND;
        row.fields.is_complex = 1;
        world.unit_classes_mut().insert(ClassId::new(class), row);
    }
    for id in [0, 1, 2].map(seat) {
        let mut player = Box::new(Player::new());
        player.rts.player_id = id.raw().into();
        player.rts.slot = id.raw();
        player.lists = Some(Box::default());
        player.saved.resource_caps = [1000; _];
        // the texts and the events that every player of a game has, if only empty: a record holds them
        player.events.events = Some(Box::default());
        player.names.name = WideText::new();
        player.names.human_name = WideText::new();
        player.names.civilization_file = CivilizationFile::allocated();
        player.statistics.name = WideText::new();
        civ_init(&mut player.civilization);
        let tree = world.tech_mut().new_tree();
        player.objects.technologies = Some(tree);
        let epoch = world.tech_mut().prepare_epoch(tree, 0);
        for (class, _) in CLASSES {
            let node = world.tech_mut().prepare_node(epoch);
            let data = &mut world.tech_mut().node_data_mut(node).expect("a new node").fields;
            (data.id, data.makes_unit, data.unit_class) =
                (TechnologyId::new(i32::from(class) + 100), true, Some(ClassId::new(class)));
            world.tech_mut().index_database_node(epoch, 0, node);
        }
        player.objects.air_traffic = std::array::from_fn(|_| Some(world.atcs_mut().insert(Default::default())));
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
    map.rts.size = SIDE as _;
    map.rts.l195608 = 32;
    map.rts.l19560c = 94;
    map.rts.l195610 = 31;
    map.rts.f1955f4 = 1.0;
    map.terrain.create_flat_mesh(32, 32);
    map.reserve_tiles(SIDE * SIDE);
    map.reset_grid(SIDE * SIDE);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (index, _) = map.take_next_tile(0.0).expect("a reserved tile");
            map.set_grid_slot(x as _, y as _, Some(index));
            map.tile_mut(x as i64, y as i64).expect("a new tile").set_terrain_type(TerrainType::LAND);
        }
    }
    world.install_map(map);
    let links: Vec<_> = (2_u16..=129).map(|n| [n]).collect();
    let sectors: Vec<_> = (0_i32..)
        .zip(&links)
        .map(|(index, next)| {
            let at = [index / 64, index % 64];
            StormSector {
                center: at,
                location: at,
                kind: TileKind::Land,
                neighbors: if index == 127 { &[] } else { next },
            }
        })
        .collect();
    let grid: Vec<_> = (1_u16..=4096).map(|id| id.min(128)).collect();
    let continents = [StormContinent { category: ContinentCategory::Land, tiles: &[TilePoint { x: 8, y: 32 }] }];
    StormTerrain { continents: &continents, sectors: &sectors, grid: &grid }.install(world).expect("flat land");
}

fn add_unit(store: &WorldStore, owner: PlayerId, number: u16, class: ClassId) {
    let (player, unit) = store.update(|world| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = ObjectKind::ComplexUnit;
        unit.rts.player = Some(owner);
        unit.rts.unit_id = unit_id(owner, number.into());
        unit.rts.is_valid = true;
        // (the land is a diamond in the square of tiles: its middle holds them all)
        let (x, y) = (20 + 8 * i32::from(owner.raw()), 26 + 2 * i32::from(number));
        unit.rts.tile_xy = Some([x as _, y as _]);
        unit.unit.hit_points = 50;
        unit.unit.unit_class = Some(class);
        unit.complex.is_commandable = true;
        unit.waypoints = Some(Box::default());
        let queues = num_goal_queues(&world.unit_classes().get(class).expect("the class").fields);
        grow_unit_goal_queues(&mut unit, queues as usize);
        unit.physical_model.location.m[0][3] = x as f32 + 0.5;
        unit.physical_model.location.m[1][3] = y as f32 + 0.5;
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).expect("the new unit").unit.complex_unit = Some(key);
        (world.player(owner).expect("the owner").handle(), handle)
    });
    with_ref(&refs_of(store, Some(player)).expect("the owner"), |p| {
        store.update(|world| p.add_unit(store, unit, true, world))
    });
}

/// A received game message as the game takes it apart: the record's bytes, its list and its text.
struct Received<'a> {
    kind: GameMessageKind,
    fast: u8,
    fields: [u8; EE_NETMSG_RECORD_BYTES],
    list: &'a [u8],
    text: Option<&'a [u8]>,
}

/// (`ee_game::gamecpp::mrecord::new_record_from`, over the same tables.)
fn receive(data: &[u8]) -> Option<Received<'_>> {
    let kind = GameMessageKind::from_byte(*data.get(1)?)?;
    let imported = ffi::try_import(records::info(kind).class, data).ok()?;
    let mut message = Received { kind, fast: 0, fields: [0; EE_NETMSG_RECORD_BYTES], list: &[], text: None };
    let (first, members) = imported.members.split_first()?;
    if let Incoming::Fixed(bytes) = first {
        message.fast = bytes[0];
    }
    for (index, member) in (1..).zip(members) {
        let field = records::record_member(kind, index)?;
        match *member {
            Incoming::Fixed(bytes) => message.fields[field.offset..][..bytes.len()].copy_from_slice(bytes),
            Incoming::Str { offset, len } => message.text = Some(&data[offset + 4..][..len]),
            Incoming::Records { offset, count } => message.list = &data[offset..][..count * field.size],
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

/// Messages of players 1 and 2 as from machines that joined: those that the host passes on.
pub fn run_messages(data: &[u8]) {
    drop(run(data, players_send, |slot| slot % 4));
}

/// The messages that only the host sends, for a player or in its own name, and the selections they may need.
pub fn run_host_messages(data: &[u8]) {
    let sent = |kind| !players_send(kind) || kind == GameMessageKind::SelectTheseUnits.into();
    drop(run(data, sent, |slot| if slot % 4 == 3 { NetSlot::Host.raw() } else { slot % 4 }));
}

/// The small world after the orders of a seed for [`run_messages`] or [`run_host_messages`].
pub fn after_orders(data: &[u8]) -> WorldStore {
    run(data, |_| true, |slot| slot)
}

/// The messages that `pass`, one after the other, in the small world. A second goes by after each.
fn run(data: &[u8], pass: fn(MessageKind) -> bool, sender: fn(u8) -> u8) -> WorldStore {
    let store = small_world();
    let mut cursor = Cursor::default();
    let rules = Rules { ticks_per_second: 2, cheats_enabled: false, victory: None };
    for (slot, packet) in packets(data).take(32) {
        let Some(received) = receive(packet) else { continue };
        let Received { kind, fast, fields, list, text } = received;
        if !pass(kind.into()) {
            continue;
        }
        let slot = sender(slot);
        // An order for another selection than the player's last one does not run, which would be nearly all of them.
        let selects = kind == GameMessageKind::SelectTheseUnits;
        let fast = if selects { fast } else { cursor.selection.get(usize::from(slot)).copied().unwrap_or(fast) };
        let mut message = Message { slot, target: 0xff, kind: kind.into(), fast, fields, list };
        let extra = [match text {
            None => Supplement::None,
            Some(text) if kind == GameMessageKind::InGameChat => Supplement::Chat(text),
            // (no resource: the player's own name)
            Some(name) if kind == GameMessageKind::CivUpgradesPurchased => {
                Supplement::Civilization { name, resource: 0, can_buy: true, allow_custom: true }
            }
            Some(text) => Supplement::Text(text),
        }];
        let local = LocalInputs { player: Some(seat(1)), fields: &extra, dialog: None };
        let header = TickHeader { inputs: 1, ticks: 2, speed_divisor: 1 };
        // A refused message is an answer; it must only not end the process.
        let _ = cursor.play_with_local(&store, rules, header, std::slice::from_mut(&mut message), local);
    }
    store
}

/// The seeds' orders are carried out, not only taken: one of them makes a unit.
#[test]
fn the_seeds_change_the_world() {
    let units = |store: &WorldStore| store.inspect(|world| world.units().len());
    let before = units(&small_world());
    let seeds = crate::seeds::run_host_messages();
    let made = seeds.iter().filter(|seed| units(&run(seed, |_| true, |slot| slot)) > before).count();
    assert!(made > 0, "none of {}", seeds.len());
    let seeds = crate::seeds::run_messages();
    let changed = |seed: &&Vec<u8>| {
        run(seed, |_| true, |slot| slot).inspect(|world| {
            world.units().iter().any(|(_, unit)| unit.owned_goal_queue(0).is_some_and(|queue| !queue.goals.is_empty()))
        })
    };
    let moved = seeds.iter().filter(changed).count();
    assert!(moved > 0, "none of {}", seeds.len());
}
