//! Orders with a place outside the map. The map is a diamond in a square grid, so much of the grid is outside too.
use ee_data::known;
use ee_sim::game_ids::TerrainType;
use ee_sim::ids::TechnologyId;
use ee_sim::ids::{ClassId, PlayerId, SavedUnitId};
use ee_sim::message_ids::EEMessageID as M;
use ee_sim::netmsg::batch::TickHeader;
use ee_sim::netmsg::bodies::replay::{Cursor, Message, Rules};
use ee_sim::netmsg::bodies::Record;
use ee_sim::netmsg::records::{record_member, EE_NETMSG_RECORD_BYTES};
use ee_sim::unit_ids::{Domains, EEUnitCategory as Category};
use ee_sim::units::cls_answers::num_goal_queues;
use ee_sim::units::goals::grow_unit_goal_queues;
use ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
use ee_sim::units::player::{refs_of, with_ref};
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::world::{Map, Player, Unit, UnitClass};
use ee_sim::World;
use std::rc::Rc;

const SIDE: i32 = 64;
const CLASSES: [(ClassId, Category); 12] = [
    (ClassId::new(17), Category::kUnitCategoryLandCitizen),
    (ClassId::new(18), Category::kUnitCategoryBuilding),
    (ClassId::new(19), Category::kUnitCategoryLand),
    (ClassId::new(20), Category::kUnitCategoryNavalTransport),
    (ClassId::new(21), Category::kUnitCategoryAirplane),
    (ClassId::new(22), Category::kUnitCategorySubmergedNaval),
    (ClassId::new(23), Category::kUnitCategoryHelicopter),
    (ClassId::new(24), Category::kUnitCategoryLandPriest),
    (ClassId::new(25), Category::kUnitCategoryNaval),
    (ClassId::new(26), Category::kUnitCategorySeaAnimal),
    (ClassId::new(27), Category::kUnitCategoryAmbient),
    (ClassId::new(28), Category::kUnitCategorySpaceship),
];

fn seat(number: u8) -> PlayerId {
    PlayerId::new(number).unwrap()
}

fn world() -> Rc<WorldStore> {
    let mut world = World::new();
    world.set_standalone_rate(2, 1.0);
    let point = (known::unit::PATHPOINT, Category::kUnitCategoryAmbient);
    for (class, category) in CLASSES.into_iter().chain([point]) {
        let mut row = UnitClass::new();
        row.fields.category = category;
        row.fields.unit_type = class;
        row.fields.terrain_types[0] = true;
        row.fields.domains = Domains::LAND;
        row.fields.is_complex = 1;
        world.unit_classes_mut().insert(class, row);
    }
    for id in [0, 1, 2].map(seat) {
        let mut player = Box::new(Player::new());
        player.rts.player_id = id.raw().into();
        player.rts.slot = id.raw();
        player.lists = Some(Box::default());
        player.saved.resource_caps = [1000; _];
        let tree = world.tech_mut().new_tree();
        player.objects.technologies = Some(tree);
        let epoch = world.tech_mut().prepare_epoch(tree, 0);
        for (class, _) in CLASSES {
            let node = world.tech_mut().prepare_node(epoch);
            let data = &mut world.tech_mut().node_data_mut(node).unwrap().fields;
            (data.id, data.makes_unit, data.unit_class) =
                (TechnologyId::new(i32::from(class.raw()) + 100), true, class.raw().into());
            world.tech_mut().index_database_node(epoch, 0, node);
        }
        world.set_player(id, player);
        world.initialize_player_groups(id);
    }
    let mut map = Box::new(Map::new(1.0));
    map.rts.size = SIDE as _;
    map.rts.l195608 = 32;
    map.rts.l19560c = 94;
    map.rts.l195610 = 31;
    map.rts.f1955f4 = 1.0;
    map.terrain.create_flat_mesh(32, 32);
    map.reserve_tiles((SIDE * SIDE) as usize);
    map.reset_grid((SIDE * SIDE) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            if map.terrain.is_valid_tile(x as u32, y as u32) {
                let (index, _) = map.take_next_tile(0.0).unwrap();
                map.set_grid_slot(x as _, y as _, Some(index));
                map.tile_mut(x as i64, y as i64).unwrap().set_terrain_type(TerrainType::LAND);
            }
        }
    }
    world.install_map(map);
    let store = Rc::new(WorldStore::new(world));
    for id in [1, 2].map(seat) {
        for (number, (class, _)) in (1..).zip(CLASSES) {
            let (player, unit) = store.update(|world| {
                let mut unit = Box::new(Unit::new(true));
                unit.rts.object_kind.value = EE_OBJECT_COMPLEX_UNIT;
                unit.rts.player = Some(id);
                unit.rts.unit_id = SavedUnitId::from_parts(id, number).raw();
                unit.rts.is_valid = true;
                let (x, y) = (24 + number as i32, 26 + 6 * i32::from(id.raw()));
                assert!(world.map().unwrap().tile(x.into(), y.into()).is_some());
                (unit.rts.tile_x, unit.rts.tile_y) = (x, y);
                unit.unit.hit_points = 50;
                unit.unit.unit_class = Some(class);
                unit.complex.is_commandable = true;
                unit.waypoints = Some(Box::default());
                let queues = num_goal_queues(&world.unit_classes().get(class).unwrap().fields);
                grow_unit_goal_queues(&mut unit, queues as usize);
                unit.physical_model.location.m[0][3] = x as f32 + 0.5;
                unit.physical_model.location.m[1][3] = y as f32 + 0.5;
                let (key, handle) = world.units_mut().insert(unit, false);
                world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
                (world.player(id).unwrap().key(), handle)
            });
            with_ref(&refs_of(&*store, player).unwrap(), |p| {
                store.update(|world| p.add_unit(&*store, unit, true, world))
            });
        }
    }
    store
}

struct Order(Message<'static>);

impl Order {
    fn new(kind: M) -> Self {
        Self(Message {
            slot: 1,
            target: 0xff,
            kind: kind as u8,
            fast: 1,
            fields: [0; EE_NETMSG_RECORD_BYTES],
            list: &[],
        })
    }
    fn long(mut self, index: u32, value: i32) -> Self {
        Record::new(self.0.kind, &mut self.0.fields).set_i32(index, value);
        self
    }
    fn float(mut self, index: u32, value: f32) -> Self {
        Record::new(self.0.kind, &mut self.0.fields).set_f32(index, value);
        self
    }
    fn byte(mut self, index: u32, value: u8) -> Self {
        self.0.fields[record_member(self.0.kind, index).offset as usize] = value;
        self
    }
    fn point(mut self, index: u32, [x, y]: [f32; 2]) -> Self {
        let at = record_member(self.0.kind, index).offset as usize;
        self.0.fields[at..at + 4].copy_from_slice(&x.to_le_bytes());
        self.0.fields[at + 4..at + 8].copy_from_slice(&y.to_le_bytes());
        self
    }
}

/// Every order with a place, at `at`, for a unit of class number `n` (from 1) and its technology.
fn orders(at: [f32; 2], n: usize) -> Vec<Order> {
    let [x, y] = at;
    let unit = SavedUnitId::from_parts(seat(1), n as u32).raw() as i32;
    let class = i32::from(CLASSES[n - 1].0.raw());
    let technology = class + 100;
    let inside = [32.5, 32.5];
    let mut out = vec![
        Order::new(M::kMessageAddPatrolPoint).point(1, at),
        Order::new(M::kMessageAttackGround).float(1, x).float(2, y),
        Order::new(M::kMessagePathTo).float(2, x).float(3, y),
        Order::new(M::kMessageBuildUnit).point(1, at).long(2, technology),
        Order::new(M::kMessageUnloadTransport).long(2, x as i32).long(3, y as i32),
        Order::new(M::kMessageSetRallyGoal).point(1, at).long(2, -1).long(3, unit),
        Order::new(M::kMessageHackANewUnit).long(1, class).point(2, at).byte(3, 1),
        Order::new(M::kMessageBuildWall).point(1, at).point(2, inside).long(3, technology).long(4, 1),
        Order::new(M::kMessageBuildWall).point(1, inside).point(2, at).long(3, technology).long(4, 1),
        Order::new(M::kMessageScrambleAircraft).long(1, x as i32).long(2, y as i32).long(3, unit),
        Order::new(M::kMessageCastCalamity).long(1, unit).long(2, -1).long(3, x as i32).long(4, y as i32).long(5, 200),
    ];
    for command in [10, 9, 8, 15, 20] {
        out.push(Order::new(M::kMessageSetAirportCommand).point(1, at).long(2, command).long(3, -1));
    }
    for direction in 0..4 {
        out.push(Order::new(M::kMessageBuildGate).point(1, at).long(2, technology).long(3, direction).long(4, 1));
    }
    out
}

/// Such an order changes nothing that a later step stumbles over: the game goes on, whoever gets it.
#[test]
fn an_order_with_a_place_outside_the_map_stops_no_game() {
    let rules = Rules { ticks_per_second: 2, cheats_enabled: false, victory: None };
    let all = (1..=CLASSES.len() as u32).flat_map(|n| SavedUnitId::from_parts(seat(1), n).raw().to_le_bytes());
    let all: &[u8] = all.collect::<Vec<_>>().leak();
    // beside the grid, in a corner of it that the diamond leaves out, as far as an order may name; last a place inside
    let places = [[-1.0, -1.0], [-0.5, 40.0], [0.5, 0.5], [63.5, 5.0], [16384.0, -16384.0], [32.5, 32.5]];
    let mut stopped = Vec::new();
    for at in places {
        for (n, (_, category)) in (1..).zip(CLASSES) {
            for (index, order) in orders(at, n).into_iter().enumerate() {
                let kind = order.0.kind;
                let played = std::panic::catch_unwind(|| {
                    let mut select = Order::new(M::kMessageSelectTheseUnits).0;
                    select.list = all;
                    let header = TickHeader { inputs: 2, ticks: 6, speed_divisor: 1 };
                    Cursor::default().play(&world(), rules, header, &mut [select, order.0]).unwrap();
                });
                if played.is_err() {
                    stopped.push(format!("message {kind:#x} (order {index}) at {at:?} for {category:?}"));
                }
            }
        }
    }
    assert!(stopped.is_empty(), "{}:\n{}", stopped.len(), stopped.join("\n"));
}

/// Players 0 to 2 are there. A new unit for one of them comes into the game, and one for another player does not. A
/// unit of the world's own classes is Gaia's, whoever the order names.
#[test]
fn a_new_unit_for_a_player_who_is_not_there_stops_no_game() {
    let rules = Rules { ticks_per_second: 2, cheats_enabled: false, victory: None };
    let mut wrong = Vec::new();
    for (class, category) in CLASSES {
        for (player, there) in [(0, true), (1, true), (2, true), (3, false), (9, false), (u8::MAX, false)] {
            let made = std::panic::catch_unwind(|| {
                let world = world();
                let units = world.inspect(|world| world.units().len());
                let select = Order::new(M::kMessageSelectTheseUnits).0;
                let unit = Order::new(M::kMessageHackANewUnit).long(1, class.raw().into()).point(2, [32.5, 32.5]);
                let header = TickHeader { inputs: 2, ticks: 0, speed_divisor: 1 };
                Cursor::default().play(&world, rules, header, &mut [select, unit.byte(3, player).0]).unwrap();
                world.inspect(|world| world.units().len()) - units
            });
            let comes = there || category == Category::kUnitCategoryAmbient;
            if made.as_ref().ok() != Some(&usize::from(comes)) {
                wrong.push(format!("{category:?} for player {player}: {made:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}
