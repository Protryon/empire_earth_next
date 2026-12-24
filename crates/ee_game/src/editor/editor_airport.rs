//! The ground under an airport that the editor puts down.

use ee_sim::ids::UnitHandle;
use ee_sim::units::cls_level::LevelSite;
use ee_sim::World;

use crate::gamecpp::records::{with_unit_in, with_unit_mut_in};

/// Turn an airport and its runway to the quarter it faces, and level the ground under each piece of the runway.
/// `z`, or the height of the last piece.
pub(super) fn align_airport(airport: Option<UnitHandle>, mut z: f32, world: &mut World) -> f32 {
    let turn = |unit: Option<UnitHandle>, facing: u32, world: &mut World| {
        with_unit_mut_in(unit, |unit| unit.complex.mFacing = facing, world);
    };
    let (tile, mut next) =
        with_unit_in(airport, |unit| ([unit.rts.mTileX, unit.rts.mTileY], unit.complex.mNextPart), world);
    let facing = ee_sim::units::ucn_noted::facing_quarter_in(world, tile[0], tile[1]) as u32;
    turn(airport, facing, world);
    let mesh = world.rts_record.mMap;
    while let Some(part) = next {
        let part = world.units().key_of(part);
        if part.is_none() {
            break;
        }
        turn(part, facing, world);
        LevelSite::Placed(part).level(world, mesh, &mut z);
        next = with_unit_in(part, |unit| unit.complex.mNextPart, world);
    }
    z
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::ids::{ClassId, MapHandle};
    use ee_sim::unit_ids::EEUnitCategory;
    use ee_sim::unit_ids::EEUnitTypeID::{kUnitTypeAirport, kUnitTypeAirportRunway};
    use ee_sim::world::{game_hooks::GameSession, view::PublishedWorld, Map, Unit, UnitClass};

    /// A world with a map of 32 by 32 tiles, all at the height 1, and the classes of an airport and its runway.
    fn world() -> (World, MapHandle) {
        let mut world = World::new();
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 32;
        map.terrain.create_flat_mesh(16, 16);
        map.reserve_tiles(32 * 32);
        map.reset_grid(32 * 32);
        for y in 0..32 {
            for x in 0..32 {
                let tile = map.take_next_tile(1.).map(|(index, _)| index);
                map.set_grid_slot(x as usize, y as usize, tile);
            }
        }
        // the mesh is a diamond: each row has points for a part of the map's width only
        for y in 4..=13 {
            for x in 11..=20 {
                map.terrain.set_z(x, y, 1.);
            }
        }
        let map = world.install_map(map);
        for kind in [kUnitTypeAirport, kUnitTypeAirportRunway] {
            let mut class = UnitClass::new();
            class.fields.mUnitType = kind as u32;
            class.fields.mCategory = EEUnitCategory::kUnitCategoryBuilding as u32;
            class.fields.mTileSize = 2;
            world.unit_classes_mut().insert(ClassId::new(kind as u16), class);
        }
        let rts = ee_sim::records::EeRtsWorldFields { mMap: Some(map), ..Default::default() };
        let standalone = PublishedWorld::standalone(rts, Default::default(), Default::default(), Default::default());
        GameSession::publish(&mut world, standalone);
        world.rts_record.mMap = Some(map);
        (world, map)
    }

    /// An airport at (13, 4), which faces the middle of the map, and its runway behind it, one piece after another.
    fn airport(world: &mut World) -> [UnitHandle; 4] {
        let mut next = None;
        let mut units = [10, 8, 6, 4].map(|y| {
            let kind = if y == 4 { kUnitTypeAirport } else { kUnitTypeAirportRunway };
            let mut unit = Box::new(Unit::new(true));
            unit.unit.mUnitClass = Some(ClassId::new(kind as u16));
            (unit.rts.mTileX, unit.rts.mTileY) = (13, y);
            unit.complex.mFacing = 3;
            unit.complex.mNextPart = next;
            let (id, unit) = world.units_mut().insert_unit(unit, false);
            next = Some(id);
            unit
        });
        units.reverse();
        units
    }

    #[test]
    fn a_placed_airport_faces_the_middle_and_levels_the_ground_of_every_runway_piece() {
        let (mut world, map) = world();
        let units = airport(&mut world);
        // one low corner under the airport and in each piece
        for (y, height) in [(5, 0.125), (7, 0.75), (9, 0.5), (11, 0.25)] {
            world.map_mut().unwrap().terrain.set_z(14, y, height);
        }
        let z = align_airport(Some(units[0]), 9., &mut world);
        for unit in units {
            assert_eq!(world.units().get_by_handle(unit).unwrap().complex.mFacing, 0);
        }
        // the last piece's height, a little above the ground
        assert_eq!(z, 0.25 + 0.01);
        let map = world.map_by_handle(map).unwrap();
        let heights = |y: i64| map.tile(13, y).unwrap().height();
        // the airport's own ground is another step's
        assert_eq!([4, 5].map(heights), [1.; 2]);
        assert_eq!([map.terrain.z(13, 4), map.terrain.z(14, 5)], [1., 0.125]);
        assert_eq!([6, 7, 8, 9, 10, 11].map(heights), [0.75, 0.75, 0.5, 0.5, 0.25, 0.25]);
        // two pieces share a row of corners, and the later one sets it
        assert_eq!([6, 7, 8, 9, 10, 11, 12].map(|y| map.terrain.z(13, y)), [0.75, 0.75, 0.5, 0.5, 0.25, 0.25, 0.25]);
        assert_eq!(map.tile(15, 8).unwrap().height(), 1.);
    }

    #[test]
    fn an_airport_without_a_runway_only_turns_and_keeps_the_height() {
        let (mut world, map) = world();
        let [first, ..] = airport(&mut world);
        world.units_mut().get_by_handle_mut(first).unwrap().complex.mNextPart = None;
        world.map_mut().unwrap().terrain.set_z(14, 7, 0.75);
        assert_eq!(align_airport(Some(first), 9., &mut world), 9.);
        assert_eq!(world.units().get_by_handle(first).unwrap().complex.mFacing, 0);
        assert_eq!(world.map_by_handle(map).unwrap().tile(13, 6).unwrap().height(), 1.);
    }
}
