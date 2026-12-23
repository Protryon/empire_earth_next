//! Restore a complete match on fresh terrain. The owner lists, x chain,
//! tile lists and region lists must all refer to destination allocations.
use ee_sim::ids::UnitHandle;
use ee_sim::{
    app::storm::{StormContinent, StormSector, StormTerrain},
    astar::continent_grid::TilePoint,
    ids::{PlayerId, SavedUnitId, TileNodeHandle, TilePos},
    units::{
        kinds::EE_OBJECT_UNIT,
        placement::link_in,
        tick_driver::offline::{MatchArchive, MatchSections, MatchUnits, Roster, Seat, Server, TerrainArchive},
    },
    world::{game_hooks::WorldStore, Map, Unit},
    World,
};

fn player(n: u8) -> PlayerId {
    PlayerId::new(n).unwrap()
}

fn generated(occupied: bool) -> WorldStore {
    let mut world = World::new();
    world.set_standalone_rate(4, 1.);
    world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
        mCurrentTick: 171,
        ..world.saved_physics()
    });
    world.restore_gameplay_seed(544);
    world.start_offline_projectiles();
    let seats = [1, 2].map(|n| {
        let mut seat = Seat::human(player(n));
        seat.next_unit = 35;
        seat
    });
    Roster { seats: seats.into(), teams: vec![] }.install(&mut world).unwrap();
    let mut map = Box::new(Map::new(1.));
    map.rts.mSize = 4;
    map.reserve_tiles(16);
    map.reset_grid(16);
    for i in 0..16 {
        let (index, _) = map.take_next_tile(i as f32).unwrap();
        map.set_grid_slot(i % 4, i / 4, Some(index));
    }
    map.init_unit_regions(2, 2);
    world.install_map(map);
    StormTerrain {
        continents: &[StormContinent { category: 1, tiles: &[TilePoint { x: 2, y: 1 }] }],
        sectors: &[StormSector { center: [2, 1], location: [2, 1], kind: 1, neighbors: &[] }],
        grid: &[1; 16],
    }
    .install(&mut world)
    .unwrap();
    if occupied {
        // Opposite to the destination allocation order. Tile insertion
        // prepends, so the tile and x chain must remain independent.
        let mut previous = ee_sim::world::unit::Before::Head;
        for n in [2, 1] {
            let owner = player(n);
            let id = SavedUnitId::from_parts(owner, 34);
            let mut unit = Box::new(Unit::new(false));
            unit.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
            unit.rts.mPlayer = Some(owner);
            unit.rts.mUnitID = id.raw();
            unit.rts.mIsValid = true;
            unit.rts.mTile = Some(TilePos::new(2, 1));
            unit.rts.mTileX = 2;
            unit.rts.mTileY = 1;
            unit.unit.mHitPoints = 12 + i32::from(n);
            let (key, handle) = world.units_mut().insert(unit, false);
            world.units_mut().register_saved_id(id, key);
            let u = world.units_mut().get_mut(key).unwrap();
            u.rts.mTileNode = TileNodeHandle::from_u64(key.to_raw());
            u.tile_node = Some(Default::default());
            let seat = world.player_mut(owner).unwrap();
            seat.rts.mUnitCount = 1;
            seat.objects.mFirstUnit = ee_sim::ids::UnitHandle::from_u64(handle);
            seat.objects.mLastUnit = seat.objects.mFirstUnit;
            seat.buckets[34].first = ee_sim::ids::UnitHandle::from_u64(handle);
            seat.buckets[34].count = 1;
            let unit = UnitHandle::from_u64(handle).unwrap();
            link_in(&mut world, unit, previous);
            previous = ee_sim::world::unit::Before::Unit(unit);
            world.units_mut().add_holder(key);
            let map = world.map_mut().unwrap();
            map.tile_mut(2, 1).unwrap().add_unit_raw(UnitHandle::from_u64(handle).unwrap());
            map.unit_regions_mut().unwrap().add(1, 0, None);
        }
    }
    drop(world.take_outputs());
    WorldStore::new(world)
}

fn sections(units: MatchUnits) -> MatchSections<'static> {
    MatchSections { units, round: None, ai: false, terrain: true }
}

#[test]
fn occupied_match_rebinds_two_seats_and_land_routes_before_resuming() {
    let source = generated(true);
    let bytes = MatchArchive::save(&source, &Server::default(), sections(MatchUnits::All)).unwrap();
    let mut archive = MatchArchive::decode(&bytes).unwrap();
    let mut world = World::new();
    assert!(archive.install_terrain_and_units(&mut world).is_err());
    assert!(world.map().is_none());
    archive.roster.install(&mut world).unwrap();
    archive.install_terrain_and_units(&mut world).unwrap();
    let [one, two] = [1, 2].map(|n| {
        let key = world.units().id_by_saved(SavedUnitId::from_parts(player(n), 34)).unwrap();
        let unit = world.units().get(key).unwrap();
        assert_eq!(unit.unit.mHitPoints, 12 + i32::from(n));
        assert_eq!(world.units().holders(key), Some(2));
        assert_eq!(unit.rts.mTile, Some(TilePos::new(2, 1)));
        unit.as_handle()
    });
    assert_eq!(world.units().first_placed().unwrap().as_handle(), two);
    let map = world.map().unwrap();
    let tile = map.tile(2, 1).unwrap();
    assert_eq!(tile.height(), 6.);
    assert_eq!(tile.units(), ee_sim::ids::UnitHandle::list(vec![one, two]));
    assert_eq!(map.unit_regions_ref().unwrap().region(1, 0).unwrap().as_slice(), &[None, None]);
    let target = WorldStore::new(world);
    let resumed = archive.restore_turn(&target, None).unwrap();
    assert_eq!(target.inspect(|world| world.gameplay_seed()), 544);
    assert_eq!(target.inspect(|world| world.saved_physics()).mCurrentTick, 171);
    assert_eq!(MatchArchive::save(&target, &resumed, sections(MatchUnits::All)).unwrap(), bytes);
}

#[test]
fn absent_placement_must_not_advance_clock_or_rng() {
    let source = generated(true);
    let bytes = MatchArchive::save(&source, &Server::default(), sections(MatchUnits::All)).unwrap();
    let mut archive = MatchArchive::decode(&bytes).unwrap();
    let target = WorldStore::new(World::new());
    target.update(|world| world.set_standalone_rate(2, 1.));
    target.update(|world| world.restore_gameplay_seed(999));
    let before = target.inspect(World::checkpoint_clock).unwrap();
    assert!(archive.restore_turn(&target, None).is_err());
    target.update(|world| {
        archive.roster.install(world).unwrap();
        archive.terrain.take().unwrap().install(world).unwrap();
    });
    assert!(archive.restore_turn(&target, None).is_err());
    assert_eq!(target.inspect(World::checkpoint_clock).unwrap(), before);
    target.update(|world| archive.units.as_ref().unwrap().install(world)).unwrap();
    archive.restore_turn(&target, None).unwrap();
    assert_eq!(target.inspect(|world| world.gameplay_seed()), 544);
}

#[test]
fn occupied_maps_cannot_be_detached_from_their_full_unit_section() {
    let source = generated(true);
    let save = |store: &WorldStore, units| MatchArchive::save(store, &Server::default(), sections(units));
    assert!(source.inspect(TerrainArchive::save).is_err());
    assert!(save(&source, MatchUnits::External).is_err());
    assert!(save(&source, MatchUnits::Player(player(1))).is_err());
    let full = save(&source, MatchUnits::All).unwrap();
    let empty = save(&generated(false), MatchUnits::All).unwrap();
    // Swap the final length-prefixed map, leaving the other five sections intact.
    let cut = |bytes: &[u8]| {
        let mut at = 5;
        for _ in 0..5 {
            let len = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
            at += 4 + len as usize;
        }
        at
    };
    for (a, b) in [(&full, &empty), (&empty, &full)] {
        let swapped = [&a[..cut(a)], &b[cut(b)..]].concat();
        assert!(MatchArchive::decode(&swapped).is_err());
    }
}

#[test]
fn standalone_population_rules_are_available_before_restoring_the_occupied_turn() {
    use ee_sim::units::player_econ::PopulationRules;
    let source = generated(true);
    let limits = PopulationRules { player_limit: 63, deathmatch: false, lobby_difficulty: 1, wonders_to_win: 2 };
    source.update(|world| world.population_rules = Some(limits));
    let bytes = MatchArchive::save(&source, &Server::default(), sections(MatchUnits::All)).unwrap();
    let mut archive = MatchArchive::decode(&bytes).unwrap();
    let mut world = World::new();
    archive.roster.install(&mut world).unwrap();
    archive.install_terrain_and_units(&mut world).unwrap();
    assert_eq!(world.population_rules, Some(limits));
    assert!(world.standalone_options.is_none());
    let target = WorldStore::new(world);
    let resumed = archive.restore_turn(&target, None).unwrap();
    assert_eq!(MatchArchive::save(&target, &resumed, sections(MatchUnits::All)).unwrap(), bytes);
}
