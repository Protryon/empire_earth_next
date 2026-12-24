//! Placement and displacement on an installed map without a published game.
use ee_sim::game_ids::TerrainType;
use ee_sim::unit_ids::Domains;
use ee_sim::{
    ids::ClassId,
    units::uu_reads::VolcanoSite,
    world::{Map, Unit, UnitClass},
    World,
};

#[test]
fn volcano_clears_to_the_first_traversable_empty_tile_and_rechecks_occupancy() {
    let mut world = World::new();
    let class = ClassId::new(1);
    let mut row = UnitClass::new();
    row.fields.category = ee_sim::unit_ids::EEUnitCategory::kUnitCategoryLand;
    row.fields.domains = Domains::LAND;
    row.fields.tile_size = 1;
    row.fields.terrain_types[0] = true;
    row.fields.terrain_types[1] = false;
    world.unit_classes_mut().insert(class, row);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind.value = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.unit_class = Some(class);
    unit.unit.hit_points = 1;
    unit.physical_model.location.m[2][3] = 9.;
    let (key, actor) = world.units_mut().insert(unit, false);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);

    let mut map = Box::new(Map::new(1.));
    map.rts.size = 8;
    map.reserve_tiles(3);
    map.reset_grid(64);
    map.terrain.create_flat_mesh(4, 4);
    for x in 2..=4 {
        let (slot, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(x, 3, Some(slot));
    }
    map.tile_mut(3, 3).unwrap().add_unit_raw(actor);
    map.tile_mut(2, 3).unwrap().set_terrain_type(TerrainType::DEEP_WATER);
    for x in 4..=5 {
        for y in 3..=4 {
            map.terrain.set_z(x, y, 4.);
        }
    }
    world.install_map(map);
    let site = VolcanoSite::new([3, 3], 1);
    let mut ring = Vec::new();
    assert!(site.displacement(&mut world, Some(actor), &mut ring).is_none());

    world.set_standalone_rate(2, 1.);
    let mut parts = Vec::new();
    site.collect_units(&world, &mut parts);
    assert_eq!(parts, [actor]);
    let escape = site.displacement(&mut world, Some(parts[0]), &mut ring).unwrap();
    assert_eq!(escape.unit, Some(actor));
    assert!(escape.reset_path);
    assert_eq!(escape.point, [4.5, 3.5, 4.]);

    world.map_mut().unwrap().tile_mut(4, 3).unwrap().add_unit_raw(actor);
    assert!(site.displacement(&mut world, Some(actor), &mut ring).is_none());
}
