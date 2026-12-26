//! Finish placement before the native server can make a query.
use crate::{world::game_hooks::WorldStore, World};
use std::rc::Rc;

/// Publish a complete placement snapshot before any startup effect or AI
/// order can issue a path query. A newly allocated unit can already have a
/// tile and node when that query runs, before placement adds its influence.
pub(super) fn session_store(world: &mut World) -> Result<Rc<WorldStore>, &'static str> {
    crate::cp::influence::EeCpInfluence::ensure_installed(world).ok_or("missing native influence grid")?;
    Ok(Rc::new(WorldStore::new(std::mem::take(world))))
}

#[test]
fn first_query_during_placement_counts_the_new_unit_once() {
    use crate::{
        cp::influence::{EeCpInfluence, InfluenceChange},
        ids::{ClassId, PlayerId, TilePos},
        units::kinds::ObjectKind,
        world::{Map, Player, Unit, UnitClass},
    };

    let mut world = World::new();
    let owner = PlayerId::new(2).unwrap();
    let mut player = Box::new(Player::new());
    player.rts.player_id = owner;
    world.set_player(owner, player);
    let class = ClassId::new(4);
    let mut row = UnitClass::new();
    row.fields.influence = 250;
    world.unit_classes_mut().insert(class, row);
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 9;
    map.reserve_tiles(1);
    map.reset_grid(9 * 9);
    let (tile, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(2, 2, Some(tile));
    map.init_unit_regions(3, 3);
    world.install_map(map);

    let allocate = |world: &mut World| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = ObjectKind::ComplexUnit;
        unit.rts.is_valid = true;
        unit.rts.player = Some(owner);
        unit.unit.unit_class = Some(class);
        unit.rts.tile = Some(TilePos::new(2, 2));
        unit.rts.tile_xy = Some([2, 2]);
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().rts.tile_node = Some(key);
        handle
    };
    allocate(&mut world);
    let store = session_store(&mut world).unwrap();
    store.update(|world| {
        let incoming = allocate(world);
        EeCpInfluence::ensure_installed(world).unwrap();
        let value = |w: &World| w.map().unwrap().standalone_influence.as_ref().unwrap().value(2, [0, 0]);
        assert_eq!(value(world), 250);
        assert!(InfluenceChange::Place.apply_in(world, incoming));
        assert_eq!(value(world), 500);
        assert!(world.map().unwrap().standalone_influence.as_ref().unwrap().matches_placement(world));
    });
}
