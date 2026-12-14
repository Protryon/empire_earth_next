use super::*;
use std::collections::BTreeMap;

/// A recording host: each statement asked (op, a, b, c), its answer from `answers` keyed by (op, a, b) (0 else);
/// `sequences` answer each ask of (op, a, b) in turn.
#[derive(Default)]
struct Mock {
    log: Vec<(i32, u64, i64, i64)>,
    answers: BTreeMap<(i32, u64, i64), i64>,
    sequences: BTreeMap<(i32, u64, i64), Vec<i64>>,
}

impl Mock {
    fn answer(mut self, op: i32, a: u64, b: i64, value: i64) -> Self {
        self.answers.insert((op, a, b), value);
        self
    }
    fn sequence(mut self, op: i32, a: u64, b: i64, values: &[i64]) -> Self {
        self.sequences.insert((op, a, b), values.to_vec());
        self
    }
    fn ops(&self) -> Vec<i32> {
        self.log.iter().map(|e| e.0).collect()
    }
    fn count(&self, op: i32) -> usize {
        self.log.iter().filter(|e| e.0 == op).count()
    }
    fn at(&self, op: i32) -> usize {
        self.log.iter().position(|e| e.0 == op).unwrap()
    }
}

impl EuHost for Mock {
    fn eu(&mut self, op: i32, unit: u64, a: u64, b: i64, c: i64) -> i64 {
        assert_eq!(unit, 1);
        self.log.push((op, a, b, c));
        if let Some(values) = self.sequences.get_mut(&(op, a, b)) {
            if !values.is_empty() {
                return values.remove(0);
            }
        }
        *self.answers.get(&(op, a, b)).unwrap_or(&0)
    }
}

#[test]
fn a_move_within_a_region_keeps_the_region() {
    let mut h = Mock::default()
        .answer(EE_UNITS_EU_TILE_X, 0, 0, 10)
        .answer(EE_UNITS_EU_TILE_Y, 0, 0, 10)
        .answer(EE_UNITS_EU_TILE, 0, 0, 77)
        .answer(EE_UNITS_EU_CLASS_TILE_SIZE, 0, 0, 1)
        .answer(EE_UNITS_EU_REGIONS_SIZE, 0, 0, 8)
        .answer(EE_UNITS_EU_HAS_MAP, 0, 0, 1)
        .answer(EE_UNITS_EU_MAP_TILE_EXISTS, 0, 11, 1)
        .answer(EE_UNITS_EU_HAS_INFLUENCE, 0, 0, 1);
    move_to(&mut h, 1, 11, 10, true);
    assert_eq!(h.count(EE_UNITS_EU_REMOVE_FROM_REGION), 0);
    assert_eq!(h.count(EE_UNITS_EU_ADD_TO_REGION), 0);
    assert_eq!(h.count(EE_UNITS_EU_REMOVE_FROM_TILE), 1);
    assert_eq!(h.count(EE_UNITS_EU_ADD_TO_TILE), 1);
    assert!(h.at(EE_UNITS_EU_SET_TILE_Y) < h.at(EE_UNITS_EU_SET_TILE_X));
    assert!(h.at(EE_UNITS_EU_SIGHT_MOVED) < h.at(EE_UNITS_EU_SET_TILE_X));
    assert_eq!(h.ops().last(), Some(&EE_UNITS_EU_RESORT));
}

#[test]
fn a_move_into_another_region_updates_the_influence() {
    let mut h = Mock::default()
        .answer(EE_UNITS_EU_TILE_X, 0, 0, 7)
        .answer(EE_UNITS_EU_TILE, 0, 0, 77)
        .answer(EE_UNITS_EU_CLASS_TILE_SIZE, 0, 0, 1)
        .answer(EE_UNITS_EU_REGIONS_SIZE, 0, 0, 8)
        .answer(EE_UNITS_EU_HAS_MAP, 0, 0, 1)
        .answer(EE_UNITS_EU_HAS_INFLUENCE, 0, 0, 1);
    move_to(&mut h, 1, 8, 0, true);
    assert_eq!(h.count(EE_UNITS_EU_INFLUENCE_REMOVE), 1);
    assert!(h.log.contains(&(EE_UNITS_EU_INFLUENCE_ADD, 0, 8, 0)));
    // the same tile: nothing
    let mut h = Mock::default().answer(EE_UNITS_EU_TILE_X, 0, 0, 3).answer(EE_UNITS_EU_TILE_Y, 0, 0, 4);
    move_to(&mut h, 1, 3, 4, true);
    assert_eq!(h.count(EE_UNITS_EU_SET_TILE_X), 0);
    // without tile updates: the tile only
    let mut h = Mock::default().answer(EE_UNITS_EU_HAS_MAP, 0, 0, 1);
    move_to(&mut h, 1, 3, 4, false);
    assert_eq!(h.count(EE_UNITS_EU_SIGHT_MOVED), 0);
    assert_eq!(*h.ops().last().unwrap(), EE_UNITS_EU_SET_TILE);
}

#[test]
fn a_simple_units_death_plays_its_effects_and_reports_it() {
    let mut h = Mock::default()
        .answer(EE_UNITS_EU_HIT_POINTS, 0, 0, 5)
        .answer(EE_UNITS_EU_HAS_DEATH_EFFECT, 0, 0, 1)
        .answer(EE_UNITS_EU_HAS_DEATH_SOUND, 0, 0, 1)
        .answer(EE_UNITS_EU_UNIT_TYPE, 0, 0, UNIT_TYPE_FARM)
        .answer(EE_UNITS_EU_CAMERA_UNIT_IS_THIS, 0, 1, 1);
    kill(&mut h, 1, true, false, true);
    assert_eq!(h.count(EE_UNITS_EU_DEATH_EFFECT), 1);
    assert!(h.at(EE_UNITS_EU_DEATH_SOUND_PARAMETERS) < h.at(EE_UNITS_EU_DEATH_SOUND_PLAY));
    assert!(h.log.contains(&(EE_UNITS_EU_SET_RESOURCE_AMOUNT, 0, 0, 0)));
    assert_eq!(h.count(EE_UNITS_EU_CLEAR_CAMERA_UNIT_B), 1);
    assert_eq!(h.count(EE_UNITS_EU_CLEAR_CAMERA_UNIT), 0);
    assert_eq!(h.log.last(), Some(&(EE_UNITS_EU_UNIT_TAKEN, 0, 1, 0)));
    // dead already: nothing more
    let mut h = Mock::default();
    kill(&mut h, 1, true, false, false);
    assert_eq!(h.ops(), [EE_UNITS_EU_TILE, EE_UNITS_EU_HIT_POINTS]);
}

#[test]
fn gathering_uses_the_current_target_and_player_records() {
    use crate::ids::{ClassId, PlayerId, StatsHandle, TilePos};
    use crate::world::{unit_class_upgrade::UnitClassUpgrade, Map, Player, Unit, UnitClass};
    let mut world = crate::World::new();
    let mine = PlayerId::new(1).unwrap();
    let theirs = PlayerId::new(2).unwrap();
    let mut p = Box::new(Player::new());
    p.rts.mPlayerID = 1;
    p.saved.mEnemies[2] = 1;
    world.set_player(mine, p);
    let mut p = Box::new(Player::new());
    p.rts.mPlayerID = 2;
    world.set_player(theirs, p);
    let mut stats = UnitClassUpgrade::new(None);
    stats.fields.mMaxHitPoints = 10;
    stats.fields.mCarryAmount = 1;
    let stats = StatsHandle::from_u64(world.register_upgrade(stats));
    let mut citizen = Unit::new(true);
    citizen.rts.mPlayer = Some(mine);
    citizen.unit.mStats = stats;

    let class = ClassId::new(2);
    let mut farm = UnitClass::new();
    farm.fields.mUnitType = UNIT_TYPE_FARM as u32;
    world.unit_classes_mut().insert(class, farm);
    let mut resource = Unit::new(true);
    resource.unit.mStats = stats;
    resource.unit.mResourceAmount = 10;
    resource.unit.mResourceType = 2;
    resource.unit.mUnitClass = Some(class);
    resource.rts.mPlayer = Some(mine);
    let (id, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    resource.unit.mComplexUnit = Some(id);
    let land = |w: &crate::World, r: &Unit| can_gather(w, &citizen, CATEGORY_LAND_CITIZEN, r, (4, 5), (true, false));
    resource.unit.mHitPoints = 10;
    assert!(!land(&world, &resource));
    world.units_mut().get_mut(id).unwrap().complex.mIsBuilt = true;
    assert!(land(&world, &resource));
    assert!(!can_gather(&world, &citizen, CATEGORY_LAND_CITIZEN, &resource, (4, 5), (false, false)));
    resource.unit.mHitPoints = 4;
    assert!(!land(&world, &resource));
    resource.unit.mUnitClass = None;
    assert!(!land(&world, &resource));
    resource.unit.mHitPoints = 0;
    assert!(land(&world, &resource));
    resource.unit.mHitPoints = 4;
    resource.rts.mPlayer = Some(theirs);
    assert!(land(&world, &resource));

    let mut map = Box::new(Map::new(1.0));
    map.rts.mSize = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (idx, _) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(0, 0, Some(idx));
    map.tile_mut(0, 0).unwrap().set_terrain_type(TERRAIN_DEEP_WATER as i32);
    world.install_map(map);
    resource.rts.mTile = Some(TilePos::new(0, 0));
    assert!(!land(&world, &resource));

    let ship = ClassId::new(3);
    let mut naval = UnitClass::new();
    naval.fields.mCategory = CATEGORY_NAVAL as u32;
    world.unit_classes_mut().insert(ship, naval);
    resource.unit.mUnitClass = Some(ship);
    resource.unit.mResourceAmount = 0;
    let sea = |r: &Unit, ignore| can_gather(&world, &citizen, CATEGORY_NAVAL_CITIZEN, r, (0, 0), (true, ignore));
    assert!(!sea(&resource, false));
    assert!(sea(&resource, true));
    resource.rts.mPlayer = Some(mine);
    assert!(!sea(&resource, true));
}

#[test]
fn the_nearest_footprint_tile_walks_the_edge() {
    // a 3-tile unit at (10, 10); this unit at (14, 11): the nearest edge tile is (12, 11), distance 4
    let other = 9;
    let mut h = Mock::default()
        .answer(EE_UNITS_EU_TILE_DISTANCE_SQUARED, other, 0, i64::from(17.0f32.to_bits()))
        .answer(EE_UNITS_EU_TILE_SIZE_OF, other, 0, 3)
        .answer(EE_UNITS_EU_TILE_X, other, 0, 10)
        .answer(EE_UNITS_EU_TILE_Y, other, 0, 10)
        .answer(EE_UNITS_EU_TILE_X, 0, 0, 14)
        .answer(EE_UNITS_EU_TILE_Y, 0, 0, 11);
    assert_eq!(nearest_footprint_tile(&mut h, 1, other), (4.0, 12, 11));
    // a one-tile unit: its tile and the plain distance
    let mut h = Mock::default().answer(EE_UNITS_EU_TILE_DISTANCE_SQUARED, other, 0, i64::from(2.0f32.to_bits()));
    assert_eq!(nearest_footprint_tile(&mut h, 1, other), (2.0, 0, 0));
}

#[test]
fn the_area_tile_of_a_large_unit_is_found_around_it() {
    let mut h = Mock::default()
        .answer(EE_UNITS_EU_CLASS_TILE_SIZE, 0, 0, 2)
        .answer(EE_UNITS_EU_TILE_X, 0, 0, 5)
        .answer(EE_UNITS_EU_TILE_Y, 0, 0, 5)
        .answer(EE_UNITS_EU_MAP_SIZE, 0, 0, 50)
        .answer(EE_UNITS_EU_MAP_SIZE, 0, 1, 50)
        .sequence(EE_UNITS_EU_CONTINENT_ID, 0, 4, &[0, 3])
        .answer(EE_UNITS_EU_CONTINENT_BY_ID, 0, 3, 80);
    assert_eq!(find_area_tile(&mut h, 1, false, 1), (4, 5));
}

#[test]
fn hit_points_set_and_an_exhausted_resource_leaves() {
    let mut h = Mock::default().answer(EE_UNITS_EU_HIT_POINTS, 0, 0, 5);
    set_hit_points(&mut h, 1, 5);
    assert_eq!(h.count(EE_UNITS_EU_SET_HIT_POINTS), 0);
    let mut h = Mock::default().answer(EE_UNITS_EU_CATEGORY, 0, 0, CATEGORY_RESOURCE);
    deplete_resource(&mut h, 1, 10);
    assert_eq!(
        h.ops(),
        [
            EE_UNITS_EU_TAKE_RESOURCE,
            EE_UNITS_EU_RESOURCE_AMOUNT,
            EE_UNITS_EU_SET_RESOURCE_AMOUNT,
            EE_UNITS_EU_CATEGORY,
            EE_UNITS_EU_CLOAKED_ENEMY,
            EE_UNITS_EU_MINIMAP_MOVE,
            EE_UNITS_EU_UNIT_TAKEN,
            EE_UNITS_EU_KILL_UNIT
        ]
    );
}

#[test]
fn movement_reads_links_before_marking_and_only_changes_coordinates() {
    let mut world = crate::World::new();
    let (id, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let u = world.units_mut().get_mut(id).unwrap();
    u.rts.mTileX = 12;
    u.rts.mTileY = -17;
    u.unit.mComplexUnit = Some(id);
    u.hidden_flags.store(2, std::sync::atomic::Ordering::Relaxed);
    let origin = MoveOrigin::read(&world, world.units().get(id).unwrap());
    assert_eq!(origin, MoveOrigin { coords: (12, -17), regions: 0, on_tile: false, complex: true });
    let u = world.units_mut().get_mut(id).unwrap();
    set_moved_coordinates(u, (i64::from(i32::MAX) + 1, -10000));
    assert_eq!((u.rts.mTileX, u.rts.mTileY), (i32::MIN, -10000));
    assert_eq!(u.hidden_flags.load(std::sync::atomic::Ordering::Relaxed), 18);
    assert_eq!(u.unit.mComplexUnit, Some(id));
    assert!(u.rts.mTile.is_none());
}
