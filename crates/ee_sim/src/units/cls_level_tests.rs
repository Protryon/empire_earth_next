use super::*;
use crate::ids::{ClassId, MapHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitCategory;
use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Map, UnitClass, WorldView};

fn installed(unit_type: u64, size: i32) -> (World, Option<UnitClassHandle>, Option<MapHandle>) {
    let mut world = World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.mSize = 32;
    map.terrain.create_flat_mesh(16, 16);
    map.reserve_tiles(25);
    map.reset_grid(32 * 32);
    for y in 14..19 {
        for x in 14..19 {
            map.terrain.set_z(x, y, 1.);
            let (index, _) = map.take_next_tile(1.).unwrap();
            map.set_grid_slot(x as usize, y as usize, Some(index));
        }
    }
    let mesh = world.install_map(map);
    let mut class = UnitClass::new();
    class.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding;
    class.fields.mUnitType = unit_type as u32;
    class.fields.mTileSize = size;
    let class = world.unit_classes_mut().insert(ClassId::new(1), class);
    world.shared.camera.set_following(true);
    (world, Some(class), Some(mesh))
}

fn fixture(unit_type: u64, size: i32) -> (Box<FakeWorld>, World, Option<UnitClassHandle>, Option<MapHandle>) {
    let (mut world, class, mesh) = installed(unit_type, size);
    let mut header = Box::new(FakeWorld::default());
    header.rts.mMap = mesh;
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    (header, world, class, mesh)
}

#[test]
fn standalone_construction_levels_gate_terrain_only_after_startup() {
    use crate::units::cls_building::tiles_level;
    let (mut world, class, _) = installed(0x40, 2);
    world.map_mut().unwrap().terrain.set_z(16, 16, 0.25);
    let mut z = 9.;
    level_ground(&mut world, class, None, 16, 16, &mut z);
    assert_eq!(z, 9.);
    assert_eq!(world.map().unwrap().terrain.z(17, 17), 1.);
    world.set_standalone_rate(2, 1.);
    let tiles = [[16, 16], [17, 16]];
    assert!(!tiles_level(&world, &tiles));
    level_ground(&mut world, class, None, 16, 16, &mut z);
    assert_eq!(z, 0.25 + BUILDING_Z_OFFSET);
    assert!(tiles_level(&world, &tiles));
    let map = world.map().unwrap();
    assert_eq!(map.terrain.z(17, 17), 0.25);
    assert_eq!(map.tile(17, 17).unwrap().height(), 0.25);
    assert_eq!(map.tile(18, 17).unwrap().height(), 1.);
    assert!(MapSource::Published.select(&world).is_none());
}

#[test]
fn standalone_runway_uses_origin_height_and_heading() {
    let (mut world, _, _) = installed(0x42, 1);
    world.set_standalone_rate(2, 1.);
    world.map_mut().unwrap().tile_mut(16, 17).unwrap().set_height(0.75);
    level_runway(&mut world, [16, 17], 1, 1);
    let map = world.map().unwrap();
    assert_eq!(map.terrain.z(17, 18), 0.75);
    assert_eq!(map.tile(16, 14).unwrap().height(), 0.75);
    assert_eq!(map.tile(17, 14).unwrap().height(), 1.);
}

#[test]
fn a_granary_takes_the_average_and_a_large_building_the_lowest_corner() {
    let (_header, mut world, class, mesh) = fixture(T_GRANARY, 1);
    world.map_mut().unwrap().terrain.set_z(16, 16, 3.);
    let mut z = 9.;
    level_ground(&mut world, class, mesh, 16, 16, &mut z);
    assert_eq!(z, 6. / 4. + 0.01);
    assert!(world.shared.camera.following());
    let (_header, mut world, class, mesh) = fixture(0x40, 2);
    let map = world.map_mut().unwrap();
    map.terrain.set_z(17, 17, 0.25);
    map.terrain.set_z(18, 18, -1.);
    map.tile_mut(16, 17).unwrap().set_height(-2.);
    level_ground(&mut world, class, mesh, 16, 16, &mut z);
    assert_eq!(z, 0.01 + 0.25);
    let map = world.map().unwrap();
    assert_eq!(map.terrain.z(16, 16), 0.25);
    assert_eq!(map.terrain.z(18, 18), -1.);
    assert_eq!(map.tile(17, 17).unwrap().height(), 0.25);
    assert_eq!(map.tile(16, 17).unwrap().height(), -2.);
    assert_eq!(map.tile(18, 18).unwrap().height(), 1.);
    assert!(!world.shared.camera.following());
}

#[test]
fn small_buildings_and_space_heights() {
    let (_header, mut world, class, mesh) = fixture(0x40, 1);
    world.map_mut().unwrap().terrain.set_z(16, 16, 0.5);
    let mut z = 9.;
    level_ground(&mut world, class, mesh, 16, 16, &mut z);
    assert_eq!(z, 0.5);
    let (_header, mut world, class, mesh) = fixture(T_SPACE_TURRET, 1);
    world.unit_classes_mut().by_handle_mut(class).unwrap().fields.mCategory = EEUnitCategory::kUnitCategoryAmbient;
    z = 1.;
    level_ground(&mut world, class, mesh, 16, 16, &mut z);
    assert_eq!(z, 1.7);
    z = 1.;
    level_ground(&mut world, class, mesh, 30, 16, &mut z);
    assert_eq!(z, 1.);
}

#[test]
fn inactive_editor_mesh_does_not_change_tiles_on_either_map() {
    let (_header, mut world, class, mesh) = fixture(0x40, 2);
    world.map_mut().unwrap().terrain.set_z(17, 17, 0.25);
    world.install_map(Box::new(Map::new(1.)));
    let mut z = 0.;
    level_ground(&mut world, class, mesh, 16, 16, &mut z);
    let editor = world.map_by_handle(mesh).unwrap();
    assert_eq!(editor.terrain.z(16, 16), 0.25);
    assert_eq!(editor.tile(16, 16).unwrap().height(), 1.);
}

#[test]
fn a_runway_on_an_inactive_published_map_levels_its_terrain_to_zero_and_no_tile() {
    let (_header, mut world, _, mesh) = fixture(0x42, 1);
    world.map_mut().unwrap().tile_mut(16, 17).unwrap().set_height(0.75);
    world.install_map(Box::new(Map::new(1.)));
    level_runway(&mut world, [16, 17], 1, 1);
    let published = world.map_by_handle(mesh).unwrap();
    for (x, y) in [(16, 14), (17, 14), (16, 18), (17, 18)] {
        assert_eq!(published.terrain.z(x, y), 0., "corner {x} {y}");
    }
    assert_eq!(published.terrain.z(18, 17), 1.);
    assert_eq!(published.tile(16, 17).unwrap().height(), 0.75);
    assert_eq!(published.tile(16, 14).unwrap().height(), 1.);
}

#[test]
fn a_runway_on_a_slope_takes_the_height_of_its_first_tile_along_its_whole_length() {
    let (_header, mut world, _, _) = fixture(0x42, 1);
    for y in 14..19 {
        for x in 14..19 {
            let map = world.map_mut().unwrap();
            map.terrain.set_z(x, y, y as f32 / 8.);
            map.tile_mut(i64::from(x), i64::from(y)).unwrap().set_height(y as f32 / 8.);
        }
    }
    level_runway(&mut world, [15, 14], 1, 0);
    let map = world.map().unwrap();
    for y in 14..18 {
        assert_eq!(map.tile(15, y).unwrap().height(), 14. / 8., "tile {y}");
        assert_eq!(map.tile(16, y).unwrap().height(), y as f32 / 8., "tile beside {y}");
    }
    for y in 14..19 {
        assert_eq!([map.terrain.z(15, y), map.terrain.z(16, y)], [14. / 8.; 2], "corners {y}");
        assert_eq!(map.terrain.z(17, y), y as f32 / 8., "corner beside {y}");
    }
}

struct Construction<'a> {
    world: &'a World,
    runway: UnitClassHandle,
    log: Vec<String>,
}

impl RunwayHost for Construction<'_> {
    fn create_unit(
        &mut self,
        class: Option<UnitClassHandle>,
        x: i64,
        y: i64,
        player: i64,
        foundation: bool,
        creator: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        assert_eq!(class, Some(self.runway));
        assert_eq!(player, 3);
        assert!(!foundation);
        assert!(self.world.shared.camera.following());
        self.log.push(format!("create {x} {y} after {}", UnitHandle::opt_u64(creator)));
        UnitHandle::from_u64(100 + self.log.len() as u64)
    }
    fn finish(&mut self, chain: RunwayChain, _sim_world: &mut crate::World) {
        assert!(self.world.shared.camera.following());
        for (unit, other) in chain.links() {
            self.log.push(format!("link {} {}", UnitHandle::opt_u64(unit), UnitHandle::opt_u64(other)));
        }
        for unit in chain.parts {
            self.log.push(format!("facing {} {}", UnitHandle::opt_u64(unit), chain.heading));
        }
    }
}

#[test]
fn runway_uses_the_airport_footprint_then_builds_with_the_dispatch_spacing() {
    let sim_world = &mut crate::World::new();
    let (_header, mut world, class, _) = fixture(0x42, 2);
    let mut airport = UnitClass::new();
    airport.fields.mTileSize = 1;
    world.unit_classes_mut().insert(ClassId::new(2), airport);
    let runway = world.unit_classes_mut().insert(ClassId::new(T_AIRPORT_RUNWAY as u16), UnitClass::new());
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.mUnitClass = Some(ClassId::new(2));
    unit.complex.mFacing = 1;
    unit.rts.mTileX = 16;
    unit.rts.mTileY = 17;
    let (_, unit) = world.units_mut().insert(unit, true);
    world.map_mut().unwrap().tile_mut(16, 17).unwrap().set_height(0.75);
    let plan = prepare_runways(&mut world, class, UnitHandle::from_u64(unit));
    let map = world.map().unwrap();
    assert_eq!(map.terrain.z(16, 14), 0.75);
    assert_eq!(map.terrain.z(17, 18), 0.75);
    assert_eq!(map.tile(16, 14).unwrap().height(), 0.75);
    assert_eq!(map.tile(17, 14).unwrap().height(), 1.);
    let mut host = Construction { world: &world, runway, log: vec![] };
    plan.create(&mut host, 3, false, sim_world);
    assert_eq!(
        host.log,
        [
            format!("create 16 15 after {unit}").as_str(),
            "create 16 13 after 101",
            "create 16 11 after 102",
            "link 103 102",
            "link 102 101",
            format!("link 101 {unit}").as_str(),
            "facing 101 1",
            "facing 102 1",
            "facing 103 1"
        ]
    );
    assert!(!world.shared.camera.following());
}

#[test]
fn editor_levelling_uses_the_placed_units_own_class_and_tile() {
    let (_header, mut world, _, mesh) = fixture(T_GRANARY, 1);
    world.map_mut().unwrap().terrain.set_z(16, 16, 3.);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mTileX = 16;
    unit.rts.mTileY = 16;
    unit.unit.mUnitClass = Some(ClassId::new(1));
    let (id, handle) = world.units_mut().insert(unit, false);
    let mut z = 9.;
    LevelSite::Placed(UnitHandle::from_u64(handle)).level(&mut world, mesh, &mut z);
    assert_eq!(z, 6. / 4. + 0.01);
    world.units_mut().remove(id);
    z = 9.;
    LevelSite::Placed(UnitHandle::from_u64(handle)).level(&mut world, mesh, &mut z);
    assert_eq!(z, 9.);
}

/// A unit in the hand lies off the map, so its preview levels the tile it is asked for.
#[test]
fn a_preview_levels_the_asked_tile_by_the_class_of_the_complex_unit() {
    let (_header, mut world, _, mesh) = fixture(0x40, 2);
    let mut unit = Box::new(crate::world::Unit::new(true));
    (unit.rts.mTileX, unit.rts.mTileY) = (-10000, -10000);
    unit.unit.mUnitClass = Some(ClassId::new(1));
    let (complex, _) = world.units_mut().insert(unit, false);
    let mut part = Box::new(crate::world::Unit::new(false));
    part.unit.mComplexUnit = Some(complex);
    let (_, part) = world.units_mut().insert_unit(part, false);
    world.unit_ids.register(7, part);
    world.map_mut().unwrap().terrain.set_z(17, 17, 0.25);
    let mut z = 9.;
    LevelSite::Preview { id: 8, tile: [16, 16] }.level(&mut world, mesh, &mut z);
    assert_eq!((z, world.map().unwrap().terrain.z(16, 16)), (9., 1.), "no such unit");
    LevelSite::Preview { id: 7, tile: [16, 16] }.level(&mut world, mesh, &mut z);
    assert_eq!(z, 0.25 + BUILDING_Z_OFFSET);
    let map = world.map().unwrap();
    assert_eq!([map.terrain.z(16, 16), map.terrain.z(18, 18), map.terrain.z(15, 16)], [0.25, 0.25, 1.]);
    assert_eq!(map.tile(17, 17).unwrap().height(), 0.25);
}

#[test]
fn runway_links_retain_neighbors_once_even_when_rebuilt() {
    let mut world = World::new();
    let [airport, a, b, c] =
        std::array::from_fn(|_| world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true).1);
    let chain = RunwayChain {
        airport: UnitHandle::from_u64(airport),
        parts: [UnitHandle::from_u64(a), UnitHandle::from_u64(b), UnitHandle::from_u64(c)],
        heading: 3,
    };
    let id = world.units().id_of_handle(b).unwrap();
    let before = world.units().holders(id).unwrap();
    assert!(chain.construction().advance(&mut world).is_none());
    assert_eq!(world.units().holders(id), Some(before + 2));
    for (part, previous) in chain.links() {
        let u = world.units().get_by_handle(part).unwrap();
        assert_eq!(u.complex.mPreviousPart, world.units().id_of_handle(previous));
        assert_eq!(u.complex.mFacing, 3);
        assert_eq!(world.units().get_by_handle(previous).unwrap().complex.mNextPart, world.units().id_of_handle(part));
    }
    assert!(chain.construction().advance(&mut world).is_none());
    assert_eq!(world.units().holders(id), Some(before + 2));
}

#[test]
fn runway_faces_parts_only_after_resuming_a_final_release() {
    let mut world = World::new();
    let [airport, a, b, c, old] =
        std::array::from_fn(|_| world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true).1);
    let chain = RunwayChain {
        airport: UnitHandle::from_u64(airport),
        parts: [UnitHandle::from_u64(a), UnitHandle::from_u64(b), UnitHandle::from_u64(c)],
        heading: 3,
    };
    let old_id = world.units().id_of_handle(old);
    world.units_mut().get_by_handle_mut(b).unwrap().complex.mPreviousPart = old_id;
    let mut construction = chain.construction();
    assert_eq!(construction.advance(&mut world).unwrap().unit, UnitHandle::from_u64(old));
    let c_unit = world.units().get_by_handle(c).unwrap();
    assert_eq!(c_unit.complex.mPreviousPart, world.units().id_of_handle(b));
    assert_ne!(c_unit.complex.mFacing, 3);
    assert!(construction.advance(&mut world).is_none());
    assert_eq!(world.units().get_by_handle(c).unwrap().complex.mFacing, 3);
    assert_eq!(world.units().holders(world.units().id_of_handle(c).unwrap()), Some(2));
}
