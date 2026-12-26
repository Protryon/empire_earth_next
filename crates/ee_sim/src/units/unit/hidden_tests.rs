//! The hidden walk over a mock map: the original's tiles, order, phases and writes.

use super::*;
use crate::game_ids::ResourceType;
use crate::ids::UnitHandle;
use crate::unit_ids::Domains;
use std::collections::BTreeMap;

const MOVED: u8 = 0x10;
const HIDDEN: u8 = 0x20;
fn bits(bits: u8) -> HiddenFlags {
    HiddenFlags::from_bits(bits)
}

#[derive(Default)]
struct Mock {
    cinematic: bool,
    time: i32,
    tiles: BTreeMap<(i64, i64), Vec<u64>>,
    facts: BTreeMap<u64, HiddenFacts>,
    flags: BTreeMap<u64, HiddenFlags>,
    /// the tiles read, in order
    read: std::cell::RefCell<Vec<(i64, i64)>>,
}

impl HiddenHost for Mock {
    fn in_cinematic(&self) -> bool {
        self.cinematic
    }
    fn game_time(&self) -> i32 {
        self.time
    }
    fn tile_units(&self, x: i64, y: i64) -> Option<Vec<UnitHandle>> {
        self.read.borrow_mut().push((x, y));
        if x < 0 || y < 0 {
            return None;
        }
        Some(self.tiles.get(&(x, y)).into_iter().flatten().map(|&unit| part(unit as usize)).collect())
    }
    fn facts(&self, unit: UnitHandle) -> HiddenFacts {
        self.facts.get(&unit.raw_u64()).copied().unwrap_or_default()
    }
    fn flags(&self, unit: UnitHandle) -> HiddenFlags {
        self.flags.get(&unit.raw_u64()).copied().unwrap_or_default()
    }
    fn set_flags(&mut self, unit: UnitHandle, flags: HiddenFlags) {
        self.flags.insert(unit.raw_u64(), flags);
    }
}

fn part(tag: usize) -> UnitHandle {
    UnitHandle::fixture(tag)
}

fn complex_me(x: i32, y: i32) -> HiddenSelf {
    HiddenSelf {
        complex: true,
        footprint: Some(TileSquare::new([x, y], 1)),
        can_be_hidden: true,
        seen_by_local: true,
        ..Default::default()
    }
}

#[test]
fn check_tiles_order() {
    let visited = |side| {
        let mut seen = Vec::new();
        assert!(!occluded(TileSquare::new([5, 6], side), |x, y| {
            seen.push((x, y));
            false
        }));
        seen
    };
    assert_eq!(visited(1), [(4, 6), (4, 7), (5, 7), (5, 6)]);
    assert_eq!(visited(0), visited(1));
    assert_eq!(visited(2), [(5, 8), (6, 8), (4, 6), (4, 7), (4, 8), (5, 6)]);
}

#[test]
fn edge_probe_stops_on_the_first_blocker() {
    let mut seen = Vec::new();
    let square = TileSquare::new([i32::MAX, i32::MIN], 3);
    assert!(occluded(square, |x, y| {
        seen.push((x, y));
        x > i64::from(i32::MAX)
    }));
    let (x, y) = (i64::from(i32::MAX), i64::from(i32::MIN) + 3);
    assert_eq!(seen, [(x, y), (x + 1, y)]);
}

#[test]
fn moved_unit_hides_the_obstacles_around_it() {
    let mut m = Mock { time: 4999, ..Default::default() };
    // a tree north of the unit (obstacle) with a two-part complex chain; a soldier east (no obstacle)
    m.tiles.insert((3, 3), vec![1]);
    m.tiles.insert((3, 2), vec![10]);
    m.tiles.insert((4, 3), vec![20]);
    m.facts.insert(10, HiddenFacts { obstacle: true, complex: Some(part(11)), ..Default::default() });
    m.facts.insert(11, HiddenFacts { next_part: Some(part(12)), ..Default::default() });
    m.facts.insert(12, HiddenFacts::default());
    m.facts.insert(20, HiddenFacts::default());
    m.flags.insert(1, bits(MOVED | 0x40));
    m.flags.insert(10, bits(0x01));
    let hidden = update_hidden(&mut m, part(1), &complex_me(3, 3));
    // phase ((4999 + 2) / 1000) % 3 = 2
    assert_eq!(m.flags[&10].bits(), HIDDEN | 2);
    assert_eq!(m.flags.get(&11), None, "the chain starts at the complex unit's next part");
    assert_eq!(m.flags[&12].bits(), HIDDEN | 2);
    assert_eq!(m.flags.get(&20), None);
    assert_eq!(m.flags[&1].bits(), 0x40, "the moved bit cleared, the others kept");
    assert!(!hidden);
    assert_eq!(*m.read.borrow(), vec![(3, 3), (3, 2), (4, 2), (4, 3)]);
}

#[test]
fn still_unit_clears_its_hidden_bit_and_cinematics_leave_it() {
    let mut m = Mock::default();
    m.flags.insert(1, bits(HIDDEN | 1));
    assert!(!update_hidden(&mut m, part(1), &complex_me(3, 3)));
    assert_eq!(m.flags[&1].bits(), 1);
    m.cinematic = true;
    m.flags.insert(1, bits(HIDDEN | MOVED));
    assert!(update_hidden(&mut m, part(1), &complex_me(3, 3)));
    assert_eq!(m.flags[&1].bits(), HIDDEN | MOVED);
}

#[test]
fn cloaked_enemy_rechecks_behind_obstacles_in_phase() {
    let mut m = Mock::default();
    let me = HiddenSelf { cloaked: true, seen_by_local: false, next_part: Some(part(5)), ..complex_me(3, 3) };
    // a live unit that can be hidden on the west tile (read last of the four, so first)
    m.tiles.insert((2, 3), vec![30]);
    m.facts.insert(30, HiddenFacts { complex: Some(part(31)), ..Default::default() });
    m.facts.insert(31, HiddenFacts { can_be_hidden: true, hit_points: 5, ..Default::default() });
    m.facts.insert(5, HiddenFacts::default());
    // not due at game time 0: the phase 1 is ahead of (0 / 1000) % 3
    m.time = 0;
    m.flags.insert(1, bits(HIDDEN | 1));
    assert!(update_hidden(&mut m, part(1), &me), "phase 1 > 0: not due, still hidden");
    assert!(m.read.borrow().is_empty());
    m.time = 1000;
    assert!(update_hidden(&mut m, part(1), &me));
    // (1000 + 2) / 1000 % 3 = 1
    assert_eq!(m.flags[&1].bits(), HIDDEN | 1);
    assert_eq!(m.flags[&5].bits(), HIDDEN | 1, "the parts follow");
    assert_eq!(*m.read.borrow(), vec![(2, 3)]);
    // nothing around: cleared
    m.tiles.clear();
    m.read.borrow_mut().clear();
    assert!(!update_hidden(&mut m, part(1), &me));
    assert_eq!(m.flags[&1].bits(), 0);
    assert_eq!(*m.read.borrow(), vec![(2, 3), (2, 4), (3, 4), (3, 3)]);
}

#[test]
fn simple_unit_hidden_by_a_moving_object_or_an_unowned_food_source() {
    let mut m = Mock { time: 3000, ..Default::default() };
    let me = HiddenSelf { footprint: Some(TileSquare::new([3, 3], 1)), foundation: false, ..Default::default() };
    m.flags.insert(1, bits(HIDDEN));
    // a moving object (no complex unit, no obstacle)
    m.tiles.insert((3, 4), vec![40]);
    m.facts.insert(40, HiddenFacts { max_velocity: 1.0, ..Default::default() });
    assert!(update_hidden(&mut m, part(1), &me));
    // (3000 + 2) / 1000 % 3 = 0
    assert_eq!(m.flags[&1].bits(), HIDDEN);
    // a dead food source of player 0 that is no citizen still hides; a citizen's does not
    m.time = 4000;
    m.facts.insert(40, HiddenFacts { complex: Some(part(41)), ..Default::default() });
    m.facts.insert(
        41,
        HiddenFacts {
            complex: Some(part(41)),
            can_be_hidden: true,
            resource_type: ResourceType::FOOD,
            resource_amount: 3,
            ..Default::default()
        },
    );
    assert!(update_hidden(&mut m, part(1), &me));
    assert_eq!(m.flags[&1].bits(), HIDDEN | 1);
    m.time = 5000;
    m.facts.get_mut(&41).unwrap().category = EEUnitCategory::kUnitCategoryLandCitizen;
    assert!(!update_hidden(&mut m, part(1), &me));
    assert_eq!(m.flags[&1].bits(), 0);
    // a cinematic clears it
    m.cinematic = true;
    m.flags.insert(1, bits(HIDDEN | 2));
    assert!(!update_hidden(&mut m, part(1), &me));
    assert_eq!(m.flags[&1].bits(), 2);
}

#[test]
fn foundations_are_never_reported_hidden() {
    let mut m = Mock::default();
    let me = HiddenSelf { foundation: true, can_be_hidden: false, ..complex_me(3, 3) };
    m.flags.insert(1, bits(HIDDEN | 2));
    assert!(!update_hidden(&mut m, part(1), &me));
    assert_eq!(m.flags[&1].bits(), HIDDEN | 2, "not due at phase 0");
}

#[test]
fn obstacle_movement_uses_the_standalone_map_only_after_admission() {
    use crate::units::{eu_body::write_position, kinds::ObjectKind};
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Map, Unit, UnitClass};
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let mut obstacle = UnitClass::new();
    obstacle.fields.is_obstacle = true;
    obstacle.fields.domains = Domains::NONE;
    obstacle.fields.max_velocity = 0.;
    obstacle.fields.is_projectile = false;
    obstacle.fields.tile_size = 1;
    world.unit_classes_mut().insert(class, obstacle);
    let mut item = Box::new(Unit::new(true));
    item.rts.object_kind = ObjectKind::ComplexUnit;
    item.unit.unit_class = Some(class);
    item.complex.can_be_hidden = false;
    let (_, moving) = world.units_mut().insert(item, false);
    let mut blocker = Box::new(Unit::new(true));
    blocker.rts.object_kind = ObjectKind::ComplexUnit;
    blocker.complex.can_be_hidden = true;
    blocker.unit.hit_points = 5;
    let (key, other) = world.units_mut().insert(blocker, false);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 3;
    map.reserve_tiles(2);
    map.reset_grid(9);
    for y in [1, 2] {
        let (slot, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(1, y, Some(slot));
    }
    map.tile_mut(1, 2).unwrap().add_unit_raw(other);
    world.install_map(map);
    let check = |world: &mut crate::World| {
        let view = UnitView::from_world_handle(world, moving).unwrap();
        view.set_hidden_flags(HiddenFlags::HIDDEN);
        let linked = write_position(world, moving, Some((1, 1)));
        let flags = UnitView::from_world_handle(world, moving).unwrap().hidden_flags();
        (linked, flags.hidden())
    };
    assert_eq!(check(&mut world), (None, false));
    world.set_standalone_rate(20, 1.);
    assert_eq!(check(&mut world), (Some(true), true));
    world.units_mut().get_mut(key).unwrap().unit.hit_points = 0;
    assert_eq!(check(&mut world), (Some(true), false));
    world.units_mut().get_mut(key).unwrap().unit.hit_points = 5;
    let header = FakeWorld::default();
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    assert_eq!(check(&mut world), (None, false));
}

/// The checksum of the state and the recordings hold the bits.
#[test]
fn the_flags_keep_their_bits() {
    assert_eq!([HiddenFlags::default(), HiddenFlags::MOVED, HiddenFlags::HIDDEN].map(HiddenFlags::bits), [0, 16, 32]);
    // each bit that is not the hidden one or the phase stays as it was
    assert_eq!(bits(0x53).hidden_in(2).bits(), 0x72);
    assert_eq!(bits(0x73).without(HiddenFlags::HIDDEN), bits(0x53));
    let cell = HiddenCell::default();
    cell.set(bits(0x21));
    cell.mark_moved();
    assert_eq!(cell.get(), bits(0x31));
}
