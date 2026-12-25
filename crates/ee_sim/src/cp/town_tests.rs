//! The town over a fake world: buildings by address, the tile set and hull as a list.

use crate::astar::kinds::ContinentCategory;
use crate::ids::{ClassId, PlayerHandle, TownHandle, UnitHandle};
use std::collections::BTreeMap;

use super::town::*;

const PLAYER: PlayerHandle = PlayerHandle::fixture(0x7000);
const A: UnitHandle = UnitHandle::fixture(0x100);
const B: UnitHandle = UnitHandle::fixture(0x200);
const C: UnitHandle = UnitHandle::fixture(0x300);

#[derive(Default)]
struct World {
    units: BTreeMap<UnitHandle, EeTownUnit>,
    tiles: Vec<Point>,
    patrol_points: usize,
    created: usize,
    /// the connected continents: (id, category, the closest points' separation)
    continents: Vec<(u16, ContinentCategory, i32)>,
    closest_asked: usize,
}

impl World {
    fn building(&mut self, p: UnitHandle, x: i32, y: i32, influence: i32, unit_type: ClassId, wall: bool) {
        let u = EeTownUnit {
            influence: influence as _,
            wall,
            unit_type: unit_type as _,
            area_x: x as _,
            area_y: y as _,
            player: Some(PLAYER),
            ..Default::default()
        };
        self.units.insert(p, u);
    }
}
impl TownHost for World {
    fn unit(&self, unit: UnitHandle) -> EeTownUnit {
        self.units[&unit]
    }
    fn is_town_unit(&self, _: UnitHandle) -> bool {
        true
    }
    fn has_tiles(&self) -> bool {
        !self.tiles.is_empty()
    }
    fn hull_contains(&self, p: Point) -> bool {
        self.tiles.contains(&p)
    }
    fn hull_points(&self) -> Vec<Point> {
        self.tiles.clone()
    }
    fn insert_tile(&mut self, p: Point) {
        if !self.contains_tile(p) {
            self.tiles.push(p)
        }
    }
    fn contains_tile(&self, p: Point) -> bool {
        self.tiles.contains(&p)
    }
    fn remove_tile(&mut self, p: Point) {
        self.tiles.retain(|&q| q != p)
    }
    fn tiles(&self, _: Option<TownHandle>) -> Vec<Point> {
        self.tiles.clone()
    }
    fn create(&mut self, _: &[Point]) {
        self.created += 1;
    }
    fn set_hull(&mut self, _: &[Point]) {
        self.created += 1;
    }
    fn clear_hull(&mut self) {}
    fn closest_hull(&self, _: Point) -> Point {
        self.tiles.first().copied().unwrap_or_default()
    }
    fn continent_at(&self, _: Point) -> u16 {
        1
    }
    fn connected(&self, _: u16) -> Vec<u16> {
        self.continents.iter().map(|c| c.0).collect()
    }
    fn category(&self, id: u16) -> Option<ContinentCategory> {
        self.continents.iter().find(|c| c.0 == id).map(|c| c.1)
    }
    fn closest_points(&mut self, id: u16) -> Option<(Point, Point)> {
        let d = self.continents.iter().find(|c| c.0 == id)?.2;
        self.closest_asked += 1;
        Some(((0, 0), (d, 0)))
    }
    fn find_patrol(&mut self, _: &mut EeTownFields) {}
    fn new_patrol(&mut self, f: &mut EeTownFields) {
        f.patrol_group = crate::ids::PatrolGroupId::from_raw(0x1_0000_0001);
    }
    fn set_patrol(&mut self, _: &EeTownFields, points: &[Point]) {
        self.patrol_points = points.len();
    }
    fn drop_patrol(&mut self, f: &mut EeTownFields) {
        f.patrol_group = None;
    }
    fn flags(&self) -> (bool, bool) {
        (false, false)
    }
}

fn fields() -> EeTownFields {
    EeTownFields { player: Some(PLAYER), ..Default::default() }
}

#[test]
fn a_town_checks_the_owner_before_accepting_its_first_unit() {
    let mut w = World::default();
    w.building(A, 1, 2, 10, ClassId::new(0x24), false);
    let mut f = EeTownFields::default();
    assert!(!Town::new(&mut w, &mut f).can_take(A));
    f = fields();
    assert!(Town::new(&mut w, &mut f).can_take(A));
}

#[test]
fn buildings_count_and_walls_count_a_tenth() {
    let mut w = World::default();
    w.building(A, 10, 10, 50, ClassId::new(0x24), false);
    w.building(B, 11, 10, 25, ClassId::new(0x30), true);
    w.building(C, 40, 40, 10, ClassId::new(0x30), false);
    let mut f = fields();
    let mut t = Town::new(&mut w, &mut f);
    t.reset();
    assert!(t.add_unit(A));
    assert!(t.add_unit(B));
    // too far from the hull for CanTake (the reach is 256 squared tiles; AddUnit itself takes any once there are tiles)
    assert!(!t.can_take(C));
    assert_eq!((f.num_units, f.num_docks, f.num_walls, f.l80, f.value), (2, 1, 1, 1, 52));
    assert_eq!((f.continent, f.reach), (1, 0x100));
    // the second tile made a hull of two points: a patrol group with them
    assert!(f.patrol_group.is_some());
    assert_eq!(w.patrol_points, 2);
}

#[test]
fn a_removal_counts_down_to_zero_at_least() {
    let mut w = World::default();
    w.building(A, 10, 10, 50, ClassId::new(0x42), false);
    let mut f = fields();
    let mut t = Town::new(&mut w, &mut f);
    t.reset();
    t.add_unit(A);
    assert_eq!(f.num_airports, 1);
    let mut t = Town::new(&mut w, &mut f);
    assert!(t.remove_unit(A));
    // an empty town takes any building: its tile is not there, the counters stay at 0
    assert!(!t.remove_unit(A));
    assert_eq!((f.num_airports, f.num_units, f.l80, f.value), (0, 0, 0, 0));
    assert!(w.tiles.is_empty());
}

#[test]
fn a_merge_adds_the_counters_and_tiles() {
    let mut w = World::default();
    let mut f = EeTownFields { num_units: 2, value: 10, ..Default::default() };
    let o = EeTownFields { num_units: 3, value: 5, num_docks: 1, ..Default::default() };
    w.tiles = vec![(1, 1), (2, 2)];
    Town::new(&mut w, &mut f).merge(TownHandle::fixture(0x900), &o);
    assert_eq!((f.num_units, f.value, f.num_docks), (5, 15, 1));
}

#[test]
fn near_water_asks_the_water_and_space_continents_only() {
    // from the last: a cliff (3: not asked), a space continent 9 tiles off, a water continent 11 tiles off
    let mut w = World {
        tiles: vec![(1, 1)],
        continents: vec![
            (2, ContinentCategory::Water, 11),
            (3, ContinentCategory::Space, 9),
            (4, ContinentCategory::Cliff, 1),
        ],
        ..Default::default()
    };
    let mut f = EeTownFields { continent: 1, ..Default::default() };
    assert!(!Town::new(&mut w, &mut f).update_near_water());
    assert_eq!((f.near_water, f.near_map_edge, w.closest_asked), (false, true, 2));
}

/// A town body's copy is merged back member by member: what the body changed lands, and a member written in place
/// meanwhile by nested code (the patrol group's holders) is kept.
#[test]
fn a_bodys_changes_merge_over_a_nested_write() {
    let before = EeTownFields { num_units: 3, ..Default::default() };
    let mut after = before;
    after.num_units = 4;
    let mut stored = before;
    stored.patrol_group = crate::ids::PatrolGroupId::from_raw(0x1_0000_0001);
    let nested = stored.patrol_group;
    stored.merge_changed(&before, after);
    assert_eq!((stored.num_units, stored.patrol_group), (4, nested));
}
