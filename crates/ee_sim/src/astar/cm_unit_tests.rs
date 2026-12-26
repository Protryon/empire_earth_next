use super::*;
use crate::game_ids::TerrainType;
use ee_data::known;
use ReachDecision::{AssignPlanet, Done, Footprint};

/// The two tiles share one surface region across different continents.
/// The water and space IDs differ so a wrong region kind is detectable.
fn reach_world() -> crate::World {
    use crate::astar::cm::EeAStarCmTable as Table;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 2;
    map.reserve_tiles(2);
    map.reset_grid(4);
    for y in 0..2 {
        let (idx, _) = map.take_next_tile(0.0).unwrap();
        map.set_grid_slot(0, y, Some(idx));
    }
    world.install_map(map);
    let (id, area) = world.areas_mut().alloc(Table::PathAreas);
    let rec = &mut world.areas_mut().path_area_mut(id).unwrap().rec;
    rec.id = 1;
    rec.surface_region = 3;
    rec.land_mass = 8;
    rec.water_body = 4;
    rec.space_region = 5;
    let (_, sub) = world.areas_mut().alloc(Table::PathSubSectors);
    let rec = &mut world.areas_mut().sub_mut(sub).unwrap().rec;
    rec.path_area_id = 1;
    rec.is_stale = false;
    let (_, first) = world.areas_mut().alloc(Table::Continents);
    let (_, second) = world.areas_mut().alloc(Table::Continents);
    {
        let r = crate::astar::world_view::install_manager(&mut world);
        r.width = 2;
        r.height = 2;
        r.continent_ids = Some(vec![1, 2, 1, 2].into());
        r.sub_sector_ids = Some(vec![1, 1, 0, 0].into());
        let tables = &mut r.tables_mut().tables;
        tables[Table::Continents as usize] = vec![None, Some(first), Some(second)];
        tables[Table::PathSubSectors as usize] = vec![None, Some(sub)];
        tables[Table::PathAreas as usize] = vec![None, Some(area)];
    }
    world
}

fn land() -> ReachInput {
    ReachInput {
        id: 41,
        reach: Reach {
            domains: Domains::LAND,
            can_space: false,
            complex: Some((EEUnitCategory::kUnitCategoryResource, Domains::LAND, ClassId::new(1))),
        },
        tile: (0, 0),
        complex: Some(UnitHandle::fixture(0x1234)),
        complex_tile: (0, 0),
        planet: 0,
        space_map: false,
    }
}

#[test]
fn escape_candidates_use_the_borrowed_region_grid() {
    use crate::units::landing::AheadTile;
    let w = reach_world();
    assert_eq!(AheadTile::Origin(0, 1).read(&w), Some(8));
    assert_eq!(AheadTile::Candidate(0, 1).read(&w), Some(8));
    assert_eq!(AheadTile::Candidate(2, 0).read(&w), None);
    assert_eq!(AheadTile::Candidate(-1, 1).read(&w), None);
}

#[test]
fn off_the_grid_is_never_reachable() {
    let w = reach_world();
    let mut input = land();
    assert_eq!(input.decide(&crate::World::new(), (0, 0)), Done(false));
    assert_eq!(input.decide(&w, (-1, 0)), Done(false));
    input.tile = (2, 0);
    assert_eq!(input.decide(&w, (0, 0)), Done(false));
}

#[test]
fn the_same_continent_is_reachable_unless_air_blocked() {
    let w = reach_world();
    let mut input = land();
    assert_eq!(input.decide(&w, (1, 0)), Done(true));
    assert_eq!(input.decide(&w, (0, 1)), Done(false));
    input.reach = Reach {
        domains: Domains::AIR,
        can_space: false,
        complex: Some((EEUnitCategory::kUnitCategoryAirplane, Domains::AIR, ClassId::new(9))),
    };
    assert_eq!(input.decide(&w, (0, 0)), Done(true));
    input.reach.complex = None;
    assert_eq!(input.decide(&w, (0, 0)), Done(false));
}

#[test]
fn planet_ships_always_and_airports_by_planet() {
    let w = reach_world();
    let mut input = land();
    input.space_map = true;
    input.reach.complex = Some((EEUnitCategory::kUnitCategoryPlanetSpaceship, Domains::SPACE, ClassId::new(1)));
    assert_eq!(input.decide(&w, (0, 1)), Done(true));
    input.reach.complex = Some((EEUnitCategory::kUnitCategoryTorpedo, Domains::LAND, known::unit::B_AIRPORT));
    assert_eq!(input.decide(&w, (0, 1)), Done(true));
    input.reach.domains = Domains::AIR;
    assert_eq!(input.decide(&w, (0, 1)), Done(true));
    input.complex_tile = (1, 0);
    assert_eq!(input.decide(&w, (0, 1)), Done(false));
    input.reach.complex = Some((EEUnitCategory::kUnitCategoryAirplane, Domains::AIR, ClassId::new(9)));
    assert_eq!(input.decide(&w, (0, 0)), AssignPlanet(input.complex));
    input.planet = 3;
    assert_eq!(input.decide(&w, (0, 1)), Done(true));
    input.planet = 8;
    assert_eq!(input.decide(&w, (0, 1)), Done(false));
    input.reach.can_space = true;
    assert_eq!(input.decide(&w, (0, 1)), Done(true));
}

#[test]
fn ships_and_spaceships_by_their_footprints_region() {
    let w = reach_world();
    let mut input = land();
    input.reach.complex = Some((EEUnitCategory::kUnitCategoryResource, Domains::SEA, ClassId::new(2)));
    assert_eq!(input.decide(&w, (0, 0)), Done(true));
    assert_eq!(input.decide(&w, (0, 1)), Footprint { unit: input.complex, kind: PathRegion::WaterBody });
    assert!(region_matches(&w, 4, (0, 1), PathRegion::WaterBody));
    assert!(!region_matches(&w, 7, (0, 1), PathRegion::WaterBody));
    assert!(!region_matches(&w, 0, (1, 1), PathRegion::WaterBody));
    input.reach.complex = Some((EEUnitCategory::kUnitCategoryResource, Domains::SPACE, ClassId::new(2)));
    assert_eq!(input.decide(&w, (0, 1)), Footprint { unit: input.complex, kind: PathRegion::Space });
    assert!(region_matches(&w, 5, (0, 1), PathRegion::Space));
}

#[test]
fn borrowed_region_checks_use_the_footprint_and_persist_a_planet_even_on_mismatch() {
    let mut world = reach_world();
    let tiles = [[1, 1], [0, 0]];
    assert_eq!(footprint_region_in(&world, &tiles, PathRegion::WaterBody), 4);
    assert!(footprint_matches(&world, &tiles, (0, 1), PathRegion::WaterBody));
    assert!(!footprint_matches(&world, &tiles, (1, 0), PathRegion::Space));
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    assert!(!assign_and_check(&mut world, Some(unit), (0, 1)));
    assert_eq!(world.units().get(id).unwrap().complex.planet_id, 1);
}

#[test]
fn footprint_queries_leave_the_outer_reach_capture_in_charge() {
    use crate::app::capture::{record_bytes, tests::recorded_on};
    use crate::astar::cm_capture::{Kind, Query, CNTQ};
    let world = reach_world();
    let bytes = recorded_on("footprint reach", world.shared.recording.clone(), |_| {
        let mut query = Query::in_world(&world, Kind::CanGetTo);
        query.i(41);
        query.tile(TilePoint::new(0, 1));
        let result = footprint_matches(&world, &[[1, 1], [0, 0]], (0, 1), PathRegion::WaterBody);
        query.i(i64::from(result));
    });
    let payload: Vec<_> = [Kind::CanGetTo as i32, 41, 0, 1, 1].into_iter().flat_map(i32::to_le_bytes).collect();
    assert_eq!(bytes, record_bytes(CNTQ, &payload));
}

#[test]
fn the_footprints_first_region() {
    let mut visited = Vec::new();
    let first = first_region([0, 0, 3, 4].into_iter().inspect(|&id| visited.push(id)));
    assert_eq!(first, 3);
    assert_eq!(visited, [0, 0, 3, 4]);
    assert_eq!(first_region([0, 0]), 0);
    assert_eq!(first_region([]), 0);
}

#[test]
fn reach_inputs_use_the_part_and_its_owner_in_the_supplied_world() {
    use crate::ids::ClassId;
    use crate::world::{Unit, UnitClass};
    let mut w = crate::World::new();
    let mut part_class = UnitClass::new();
    part_class.fields.domains = Domains::AIR;
    part_class.fields.terrain_types[TerrainType::SPACE.index()] = true;
    let mut owner_class = UnitClass::new();
    owner_class.fields.domains = Domains::SEA;
    owner_class.fields.category = EEUnitCategory::kUnitCategoryHelicopter;
    owner_class.fields.unit_type = ClassId::new(43);
    w.unit_classes_mut().insert(ClassId::new(0), part_class);
    w.unit_classes_mut().insert(ClassId::new(1), owner_class);
    let mut owner = Box::new(Unit::new(true));
    owner.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    owner.rts.tile_xy.get_or_insert_default()[0] = 9;
    owner.complex.planet_id = 37;
    owner.unit.unit_class = Some(ClassId::new(1));
    let (owner_id, owner_handle) = w.units_mut().insert(owner, false);
    let mut part = Box::new(Unit::new(false));
    part.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    part.rts.unit_id = 41;
    part.rts.tile_xy.get_or_insert_default()[1] = 7;
    part.unit.unit_class = Some(ClassId::new(0));
    part.unit.complex_unit = Some(owner_id);
    let handle = Some(w.units_mut().insert(part, false).1);
    let input = ReachInput::read(&w, handle).unwrap();
    assert_eq!(input.id, 41);
    assert_eq!(input.tile, (0, 7));
    assert_eq!(input.complex, Some(owner_handle));
    assert_eq!(input.complex_tile, (9, 0));
    assert_eq!(input.planet, 37);
    assert!(!input.space_map);
    assert_eq!(
        input.reach,
        Reach {
            domains: Domains::AIR,
            can_space: true,
            complex: Some((EEUnitCategory::kUnitCategoryHelicopter, Domains::SEA, ClassId::new(43)))
        }
    );
    assert_eq!(connection_flags(&w, handle), (41, 8));
    let other = crate::World::new();
    assert!(ReachInput::read(&other, handle).is_none());
    assert_eq!(connection_flags(&other, handle), (-1, 0));
}

#[test]
fn region_queries_capture_the_original_kind_and_selected_id() {
    use crate::app::capture::{record_bytes, tests::recorded_on};
    use crate::astar::cm_capture::{Kind, CNTQ};
    for (region, code, expected) in [
        (PathRegion::WaterBody, 1, 4),
        (PathRegion::LandMass, 2, 8),
        (PathRegion::Space, 3, 5),
        (PathRegion::Surface, 4, 3),
    ] {
        let world = reach_world();
        let grid = RegionGrid::in_world(&world).unwrap();
        let bytes = recorded_on("path region", world.shared.recording.clone(), |_| {
            assert_eq!(grid.region((0, 1), region), expected);
        });
        let payload: Vec<_> =
            [Kind::Continent as i32, 0, 1, code, i32::from(expected)].into_iter().flat_map(i32::to_le_bytes).collect();
        assert_eq!(bytes, record_bytes(CNTQ, &payload));
    }
}
