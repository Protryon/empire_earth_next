//! Exercise real world lookups on desktop and in the same wasm32 worker as the replay.

use ee_data::tables::SimulationData;
use ee_sim::geom::graphic_store::{GraphicDefinition, GraphicLibrary};
use ee_sim::ids::{GraphicObjectHandle, KeyIssuer, PlayerHandle, UnitHandle};
use ee_sim::world::{Map, Unit};
use ee_sim::World;

pub(super) fn verify() {
    verify_media();
    let mut world = World::new();
    let units = world.units_mut();
    let (id, unit) = units.insert(Box::new(Unit::new(true)), false);
    let sibling = KeyIssuer::<UnitHandle>::in_catalog(1).issue();
    let player = KeyIssuer::<PlayerHandle>::new().issue();
    assert_eq!(unit.raw(), 0x000f_0000_0000_0001);
    assert_eq!(sibling.raw(), 0x000f_0001_0000_0001);
    assert_eq!(player.raw(), 0x0010_0000_0000_0001);
    // Raw lookups can carry a key from another table. All three serials are 1.
    for foreign in [sibling, UnitHandle::from_raw(player.raw()).unwrap()] {
        assert!(units.id_of_handle(foreign).is_none());
        assert!(units.get_by_handle_mut(foreign).is_none());
        assert!(units.remove_by_handle(foreign).is_none());
    }
    assert_eq!(units.id_of_handle(unit), Some(id));
    assert!(units.remove_by_handle(unit).is_some());
    let (replacement, next) = units.insert(Box::new(Unit::new(true)), false);
    assert!(units.id_of_handle(unit).is_none());
    assert_eq!(units.id_of_handle(next), Some(replacement));

    // A tile packs a 24-bit index below the map serial. Maps 1 and 257
    // therefore give their first tiles the same low 32 bits.
    let mut first = Map::new(1.0);
    world.name_map(&mut first);
    first.reserve_tiles(1);
    let old = first.take_next_tile(0.0).unwrap().1.unwrap();
    for _ in 2..257 {
        world.name_map(&mut Map::new(1.0));
    }
    let mut current = Map::new(1.0);
    world.name_map(&mut current);
    current.reserve_tiles(1);
    let tile = current.take_next_tile(0.0).unwrap().1.unwrap();
    assert_eq!(tile.raw() - old.raw(), 1 << 32);
    assert_eq!(current.array_index_of_handle(old), None);
    assert_eq!(current.array_index_of_handle(tile), Some(0));
}

fn verify_media() {
    let library = GraphicLibrary::default();
    library.enter_catalog(|| u16::MAX);
    let mut table = library.next_table();
    let mut row = GraphicDefinition::default();
    row.fields.media_index = 7;
    let graphic = table.push(row).unwrap();
    let data = SimulationData { media: table.media(), ..Default::default() };
    let link = GraphicObjectHandle::from_media_index(&data, 0).unwrap();
    assert_eq!(link, graphic);
    assert_eq!(ee_data::keys::catalog_of(link.raw()), u16::MAX);
    assert_eq!(table.fields(link).unwrap().media_index, 7);
    assert!(table.lookup(KeyIssuer::<GraphicObjectHandle>::new().issue()).is_none());
}
