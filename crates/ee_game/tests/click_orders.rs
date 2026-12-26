//! A right click with units selected, down to the order in the message the simulation gets, through the game's own
//! host. Only the unit under the pointer is given.

use ee_base::math::types::Ge2DPoint;
use ee_game::sim_world::WorldCell;
use ee_game::test_fixture::{right_click, seat_players, OrderAt};
use ee_sim::game_ids::ResourceType;
use ee_sim::ids::{ClassId, PlayerId, SavedUnitId, TilePos, UnitHandle, UnitId};
use ee_sim::netmsg::bodies::Order;
use ee_sim::unit_ids::{EEUnitCategory, UnitKinds};
use ee_sim::units::obj_fields::{DoppelgangerObj, ImageLink};
use ee_sim::world::unit::Unit;
use ee_sim::world::unit_class::UnitClass;
use ee_sim::world::unit_class_upgrade::UnitClassUpgrade;
use ee_sim::world::{Map, Player};
use ee_sim::World;

const SIZE: usize = 8;
const NATURE: u8 = 0;
const ME: u8 = 1;
const ENEMY: u8 = 2;
const POINT: Ge2DPoint = Ge2DPoint { x: 5.5, y: 5.25 };
const SHIFT: u32 = 1;
/// Units on foot walk through a forest.
const FOREST: u32 = 1 << 14;

/// What every player knows of every tile (two players a word).
const SEEN: u32 = 0x0002_0002;
const EXPLORED: u32 = 0x0001_0001;
const DARK: u32 = 0;

/// A unit to put on the map.
struct Thing {
    player: u8,
    category: EEUnitCategory,
    hit_points: i32,
    /// The resource's kind and what is left of it.
    resource: (ResourceType, i32),
    /// The kind of resource the class takes, 0 for none.
    stores: ResourceType,
    /// Only a plain resource is not a complex unit.
    complex: bool,
}

const SOLDIER: Thing = Thing {
    player: ME,
    category: EEUnitCategory::kUnitCategoryLand,
    hit_points: 50,
    resource: (ResourceType::NONE, 0),
    stores: ResourceType::NONE,
    complex: true,
};
const CITIZEN: Thing = Thing { category: EEUnitCategory::kUnitCategoryLandCitizen, ..SOLDIER };
const BARRACKS: Thing = Thing { category: EEUnitCategory::kUnitCategoryBuilding, ..SOLDIER };
const TOWN_CENTER: Thing = Thing { stores: ResourceType::ANY, ..BARRACKS };
const TRANSPORT: Thing = Thing { category: EEUnitCategory::kUnitCategoryLandTransport, ..SOLDIER };
const TREE: Thing = Thing {
    player: NATURE,
    category: EEUnitCategory::kUnitCategoryResource,
    hit_points: 0,
    resource: (ResourceType::WOOD, 500),
    stores: ResourceType::NONE,
    complex: false,
};

fn id(player: u8) -> PlayerId {
    PlayerId::new(player).unwrap()
}

/// Three players on a small map. The local one is at war with the others.
fn start(owner: &WorldCell, w: &mut World) {
    w.world_record.current_player = ME.into();
    let players = [NATURE, ME, ENEMY].map(|player| {
        let mut record = Box::new(Player::new());
        record.rts.player_id = PlayerId::from_index(player as usize).unwrap();
        record.rts.save_vis_map = true;
        if player == ME {
            record.saved.enemies[usize::from(NATURE)] = 1;
            record.saved.enemies[usize::from(ENEMY)] = 1;
        }
        record
    });
    seat_players(owner, players, w);
    let mut map = Box::new(Map::new(1.0));
    map.rts.size = SIZE as _;
    map.reserve_tiles(SIZE * SIZE);
    map.reset_grid(SIZE * SIZE);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (tile, _) = map.take_next_tile(0.0).unwrap();
            map.set_grid_slot(x, y, Some(tile));
            map.tile_mut(x as i64, y as i64).unwrap().resize_visibility(2);
        }
    }
    w.rts_record.map = Some(w.install_map(map));
    see(w, SEEN);
}

fn see(w: &mut World, sight: u32) {
    let map = w.map_mut().unwrap();
    for y in 0..SIZE {
        for x in 0..SIZE {
            map.tile_mut(x as i64, y as i64).unwrap().set_visibility_word(0, sight);
        }
    }
}

/// What the player saw last where the units are.
fn remember(w: &mut World, player: u8, unit: UnitHandle) {
    let mut image = DoppelgangerObj::default();
    image.base.player = ImageLink::to(w.player_key(id(player)));
    image.base.unit = ImageLink::Live(unit);
    let image = w.register_doppelganger(image);
    w.map_mut().unwrap().tile_mut(5, 5).unwrap().add_doppelganger(image);
}

/// The unit under the pointer, and its id.
fn put(w: &mut World, thing: &Thing) -> (UnitHandle, SavedUnitId) {
    let number = 1 + w.units().iter().count() as u16;
    let class = ClassId::new(number);
    let mut record = UnitClass::new();
    record.fields.category = thing.category;
    record.fields.resource_type = thing.stores;
    record.fields.is_tree = !thing.complex;
    record.fields.can_set_rally_point = thing.category == EEUnitCategory::kUnitCategoryBuilding;
    w.unit_classes_mut().insert(class, record);
    let mut stats = UnitClassUpgrade::new(Some(class));
    stats.fields.max_hit_points = 50;
    stats.fields.carry_amount = 10;
    stats.fields.terrain_mask = FOREST;
    let stats = w.register_upgrade(stats);
    let mut unit = Box::new(Unit::new(thing.complex));
    unit.rts.is_valid = true;
    unit.rts.object_kind = if thing.complex {
        ee_sim::units::kinds::ObjectKind::ComplexUnit
    } else {
        ee_sim::units::kinds::ObjectKind::Unit
    };
    unit.rts.unit_id = 100 + u32::from(number);
    unit.rts.player = PlayerId::new(thing.player);
    unit.rts.tile_xy = Some([5, 5]);
    unit.rts.tile = Some(TilePos::new(5, 5));
    unit.rts.tile_node = Some(UnitId::from_parts(1, u32::MAX));
    unit.unit.unit_class = Some(class);
    unit.unit.stats = Some(stats);
    unit.unit.hit_points = thing.hit_points;
    (unit.unit.resource_type, unit.unit.resource_amount) = thing.resource;
    unit.complex.is_built = true;
    let (key, handle) = w.units_mut().insert(unit, false);
    if thing.complex {
        w.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    }
    (handle, SavedUnitId::new(100 + u32::from(number)))
}

/// Four of them in the local player's hand.
fn select(w: &mut World, thing: &Thing, kind: UnitKinds) {
    let units: Vec<UnitHandle> = (0..4).map(|_| put(w, thing).0).collect();
    let group = ee_sim::units::group_obj::detached(w, &units);
    w.groups_mut().get_mut(group).unwrap().kind_flags = kind;
    w.player_mut(id(ME)).unwrap().objects.selected_group = Some(group);
}

fn click(owner: &'static WorldCell, w: &mut World, unit: Option<UnitHandle>, modifiers: u32) -> Order {
    right_click(owner, OrderAt::Map(unit), POINT, modifiers, w).expect("a click with units selected is never lost")
}

fn walks_to(order: Order, at: (f32, f32)) {
    assert!(matches!(order, Order::PathTo { x, y, .. } if (x, y) == at), "{order:?}, not a walk to {at:?}");
}

#[test]
fn a_right_click_gives_the_order_for_what_it_points_at() {
    let (owner, _session) = ee_game::init_with_owner(|_| {});
    owner.command(|w| {
        start(owner, w);

        select(w, &CITIZEN, UnitKinds::CITIZEN);
        let (tree, tree_id) = put(w, &TREE);
        let (damaged, damaged_id) = put(w, &Thing { hit_points: 20, ..BARRACKS });
        let (building, building_id) = put(w, &TOWN_CENTER);
        let (enemy, enemy_id) = put(w, &Thing { player: ENEMY, ..SOLDIER });
        let (transport, transport_id) = put(w, &TRANSPORT);
        for (modifiers, queued) in [(0, false), (SHIFT, true)] {
            for (unit, order) in [
                (tree, Order::Gather { target: tree_id, queued }),
                (damaged, Order::Repair { target: damaged_id, queued }),
                (building, Order::DropoffResource { target: building_id }),
                (enemy, Order::AttackUnit { target: enemy_id, queued, convert: false }),
                (transport, Order::LoadTransport { transport: transport_id, passenger: None }),
            ] {
                assert_eq!(click(owner, w, Some(unit), modifiers), order);
            }
        }
        walks_to(click(owner, w, None, 0), (POINT.x, POINT.y));
        let mini_map = right_click(owner, OrderAt::MiniMap, POINT, 0, w).unwrap();
        walks_to(mini_map, (5.5, 5.5));

        // out of sight only what the player remembers is there; in the dark not even that
        see(w, EXPLORED);
        remember(w, ENEMY, tree);
        walks_to(click(owner, w, Some(tree), 0), (POINT.x, POINT.y));
        remember(w, ME, tree);
        remember(w, ENEMY, building);
        assert_eq!(click(owner, w, Some(tree), 0), Order::Gather { target: tree_id, queued: false });
        see(w, DARK);
        walks_to(click(owner, w, Some(tree), 0), (POINT.x, POINT.y));
        see(w, SEEN);

        select(w, &SOLDIER, UnitKinds::MILITARY);
        let attack = Order::AttackUnit { target: enemy_id, queued: false, convert: false };
        assert_eq!(click(owner, w, Some(enemy), 0), attack);
        walks_to(click(owner, w, Some(tree), 0), (POINT.x, POINT.y));

        // a building in hand gets a rally point
        select(w, &BARRACKS, UnitKinds::BUILDING);
        let rally = click(owner, w, None, 0);
        assert!(matches!(rally, Order::SetRallyGoal { x: 5.5, y: 5.25, target: None, .. }), "{rally:?}");
    });
}
