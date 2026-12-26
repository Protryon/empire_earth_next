//! Unpacking uses the supplied map and camera policy without a game host.
use ee_sim::ids::RecordedPlayer;
use ee_sim::ids::{ClassId, PlayerId};
use ee_sim::netmsg::bodies::PlacementMap;
use ee_sim::units::uu_body::Replacement;
use ee_sim::world::{Map, Unit, UnitClass};
use ee_sim::World;

#[test]
fn editor_override_still_checks_neighbors_and_does_not_leak_into_normal_placement() {
    let mut world = World::new();
    let mut map = Box::new(Map::new(1.0));
    map.rts.size = 3;
    map.reserve_tiles(9);
    map.reset_grid(9);
    for y in 0..3 {
        for x in 0..3 {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(index));
        }
    }
    world.install_map(map);
    // This type may ignore terrain in the editor, but never a missing neighbor.
    let mut class = UnitClass::new();
    class.fields.unit_type = ClassId::new(0x167);
    class.fields.tile_size = 1;
    class.fields.terrain_types.fill(false);
    let class = world.unit_classes_mut().insert(ClassId::new(0x167), class);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.tile_xy = Some([1, 1]);
    let (_, unit) = world.units_mut().insert(unit, false);
    let request = Replacement { unit: Some(unit), class: Some(class), player: RecordedPlayer::from(PlayerId::GAIA) };
    assert!(!PlacementMap::Published.can_unpack(&world, None, &request, true));
    assert!(PlacementMap::Active.can_unpack(&world, None, &request, true));
    world.shared.camera.set_free(true);
    assert!(!PlacementMap::Active.can_unpack(&world, None, &request, false));
    world.map_mut().unwrap().set_grid_slot(1, 2, None);
    assert!(!PlacementMap::Active.can_unpack(&world, None, &request, true));
}
