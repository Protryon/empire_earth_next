//! Unlike weather-only routing, one path sector can own multiple sub-sectors.
//! Exercise both the sparse geometry and the direct lookup grids on restore.
use ee_sim::astar::kinds::{AreaType, MachineType};
use ee_sim::{
    astar::{
        cm::{EeAStarCmRecord, EeAStarCmTable as Table},
        cm_io, cm_query,
        continent_grid::TilePoint,
        pm,
    },
    units::tick_driver::offline::TerrainArchive,
    world::Map,
    World,
};

#[path = "support/advance_paths.rs"]
mod advance_paths;
#[path = "support/graph.rs"]
mod graph;
use graph::{area, words, Block};

fn column(x: i32) -> [TilePoint; 2] {
    [TilePoint { x, y: 0 }, TilePoint { x, y: 1 }]
}

const COLUMNS: [u16; 4] = [1, 1, 2, 2];

fn regions(grid_ids: [u16; 4], recycled: bool) -> Vec<u8> {
    let left = Block { x: 0, y: 0, width: 1, height: 2, kind: 1 };
    graph::regions(2, [left, Block { x: 1, kind: 10, ..left }], &grid_ids, recycled, Some([0, 0]))
}

fn check_queries(world: &World, terrain: &EeAStarCmRecord) {
    let continent = terrain.continent_of_id(1);
    let sector = terrain.sector_at(0, 0);
    assert!(sector.is_some());
    assert_eq!(terrain.tables().area(1), continent.map(ee_sim::ids::AreaRef::Pathing));
    assert_eq!(cm_io::area_tile_count_in(world, continent), 4);
    for x in 0..2 {
        let id = x as usize + 1;
        let path = terrain.table_at(Table::PathAreas, id);
        let sub = terrain.table_at(Table::PathSubSectors, id);
        assert!(sub.is_some());
        assert_eq!(terrain.tables().area(id as u32 + 1), path.map(ee_sim::ids::AreaRef::Pathing));
        assert_eq!(cm_io::area_tile_points_in(world, path), column(x));
        for point in column(x) {
            assert_eq!(terrain.sector_at(point.x, point.y), sector);
            assert_eq!(terrain.find_sub_sector_in(world, point), sub);
            assert_eq!(cm_query::path_area_at_in(world, terrain, point), path);
            assert_eq!(cm_query::sector_path_area_at_in(world, terrain, sector, point), path);
            assert_eq!(cm_query::continent_path_area_at_in(world, terrain, continent, point), path);
        }
    }
}

fn source_world() -> World {
    square(2)
}

fn square(side: usize) -> World {
    let mut source = World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.size = side as i32;
    map.reserve_tiles(side * side);
    map.reset_grid(side * side);
    for i in 0..side * side {
        let (index, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(i % side, i / side, Some(index));
    }
    source.install_map(map);
    source
}

/// The weather manager a test numbers so.
fn weather_key(number: usize) -> ee_sim::ids::EnvironmentHandle {
    ee_sim::ids::EnvironmentHandle::from_raw(number).expect("0 is no handle")
}

#[test]
fn a_sector_with_two_subsectors_restores_both_paths_and_recaptures_identically() {
    let mut source = source_world();
    let mut record = EeAStarCmRecord::new();
    let original = regions(COLUMNS, false);
    let loaded = record.restore_loaded_in(&mut source, &original).unwrap();
    record.finish_region_restore(loaded);
    let first = pm::install_standalone(&mut source, record);
    check_queries(&source, &first);
    let bytes = TerrainArchive::save(&source).unwrap();
    assert!(bytes.ends_with(&original));

    let mut target = World::new();
    // Otherwise both worlds number their areas alike.
    target.skip_handles(9);
    let second = TerrainArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
    for kind in [Table::Continents, Table::PathSectors, Table::PathAreas, Table::PathSubSectors] {
        assert_eq!(first.table(kind).len(), second.table(kind).len());
        for (&old, &new) in first.table(kind).iter().zip(second.table(kind)).skip(1) {
            assert_ne!(old, new);
        }
    }
    drop(first);
    drop(source);
    check_queries(&target, &second);
    assert_eq!(TerrainArchive::save(&target).unwrap(), bytes);
}

#[test]
fn recycled_ids_survive_restore_and_misfiled_tiles_reject_the_whole_installation() {
    let mut source = source_world();
    let mut record = EeAStarCmRecord::new();
    let original = regions(COLUMNS, true);
    let loaded = record.restore_loaded_in(&mut source, &original).unwrap();
    record.finish_region_restore(loaded);
    pm::install_standalone(&mut source, record);
    let bytes = TerrainArchive::save(&source).unwrap();
    assert!(bytes.ends_with(&original));

    // All IDs still name live sub-sectors. Each has two cells. Only the
    // correspondence between grid cells and sparse columns is wrong.
    let mut damaged = bytes.clone();
    let offset = bytes.len() - original.len();
    damaged[offset..].copy_from_slice(&regions([1, 2, 1, 2], true));
    let mut target = World::new();
    assert!(TerrainArchive::decode(&damaged).unwrap().install(&mut target).is_err());
    assert!(target.map().is_none() && target.areas().is_empty());

    let restored = TerrainArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
    check_queries(&target, &restored);
    assert_eq!(TerrainArchive::save(&target).unwrap(), bytes);
    let mut allocator = restored.as_ref().clone();
    assert_eq!(allocator.last_sub_sector_id, 3);
    assert_eq!(allocator.table(Table::PathSubSectors)[3], None);
    assert_eq!(allocator.new_sub_sector_id(), 3);
    assert_eq!(allocator.new_sub_sector_id(), 4);
    assert_eq!(allocator.next_path_area_id, 5);
    assert_eq!(allocator.table(Table::PathAreas)[3..], [None, None]);
    assert_eq!(allocator.new_path_area_id(), 4);
    assert_eq!(allocator.new_path_area_id(), 3);
    assert_eq!(allocator.new_path_area_id(), 5);
}

#[test]
fn full_routes_reject_inconsistent_reverse_corners_and_path_tiles() {
    let mut source = source_world();
    let mut record = EeAStarCmRecord::new();
    let original = regions(COLUMNS, false);
    let loaded = record.restore_loaded_in(&mut source, &original).unwrap();
    record.finish_region_restore(loaded);
    pm::install_standalone(&mut source, record);
    let bytes = TerrainArchive::save(&source).unwrap();

    // Both references resolve, but only one direction now lists a corner.
    let mut link = Vec::new();
    words(&mut link, &[1, 2, 1, 2, 0, 0, 0, 0, 2, 1, 1, 1, 1, -1]);
    let link_start = bytes.windows(link.len()).position(|row| row == link).unwrap();
    let mut inconsistent = bytes.clone();
    inconsistent[link_start + 16..link_start + 20].copy_from_slice(&1u32.to_le_bytes());

    // Sub-sector and continent are unchanged. Only the path area moves.
    let mut left = Vec::new();
    let mut right = Vec::new();
    area(&mut left, Table::PathAreas, 2, &column(0));
    area(&mut right, Table::PathAreas, 2, &column(1));
    let at = bytes.windows(left.len()).position(|row| row == left).unwrap();
    let mut shifted = bytes.clone();
    shifted[at..at + left.len()].copy_from_slice(&right);

    let mut target = World::new();
    for damaged in [inconsistent, shifted] {
        assert!(TerrainArchive::decode(&damaged).unwrap().install(&mut target).is_err());
        assert!(target.map().is_none() && target.areas().is_empty());
    }
    let restored = TerrainArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
    check_queries(&target, &restored);
}

#[test]
fn restored_graph_request_reaches_the_neighbor_across_a_straight_edge() {
    use ee_sim::{
        astar::request::{take_completed, EePathAsgFlags},
        world::game_hooks::WorldStore,
    };
    let mut source = source_world();
    graph::install(&mut source, 2);
    let bytes = TerrainArchive::save(&source).unwrap();
    let mut target = World::new();
    TerrainArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
    for world in [source, target] {
        let store = WorldStore::new(world);
        let request = store.update(|sim_world| {
            pm::call(
                &store,
                pm::PathCall::RequestPath {
                    from: (0, 0),
                    to: (0, 1),
                    player: ee_sim::ids::PlayerId::new(1).unwrap().into(),
                    flags: EePathAsgFlags { player: 1, flags: [true; 17] },
                    kind: MachineType::LAND,
                    revs: 500,
                    modifier: None,
                    unlimited: false,
                },
                sim_world,
            )
            .request()
            .unwrap()
        });
        let mut tick = store.update(|sim_world| pm::PathUpdate::begin(&store, sim_world).unwrap());
        assert!(store.update(|sim_world| tick.run(sim_world).is_none()), "isolated routes need no sector repair");
        let path = store.update(|world| take_completed(world, request)).unwrap();
        assert_eq!(path.last(), Some(&[0, 1]));
    }
}

fn path_map(diamond: bool) -> (World, EeAStarCmRecord) {
    let mut world = World::new();
    let mut map = Box::new(Map::new(1.));
    map.configure_dimensions(ee_sim::world::map::GridHeader { width: 2, height: 1, players: 2 });
    map.rts.b195620 = true;
    map.terrain.create_flat_mesh(2, 1);
    map.reserve_tiles(9);
    map.reset_grid(9);
    let mut ids = [0; 9];
    for y in 0..3 {
        for x in 0..3 {
            if !diamond || map.terrain.is_valid_tile(x as u32, y as u32) {
                let (index, _) = map.take_next_tile(0.).unwrap();
                map.set_grid_slot(x, y, Some(index));
                ids[x * 3 + y] = if x == 0 { 1 } else { 2 };
            }
        }
    }
    world.install_map(map);
    let left = Block { x: 0, y: 0, width: 1, height: if diamond { 2 } else { 3 }, kind: 1 };
    let right = Block { x: 1, y: 0, width: 2, height: 3, kind: 1 };
    let bytes = graph::regions(3, [left, right], &ids, false, None);
    let mut record = EeAStarCmRecord::new();
    let loaded = record.restore_loaded_in(&mut world, &bytes).unwrap();
    record.finish_region_restore(loaded);
    (world, record)
}

#[test]
fn released_lookup_grids_preserve_pending_path_hashes_and_sparse_queries() {
    use ee_sim::{app::storm::StormSchedule, astar::request::EePathAsgFlags, world::game_hooks::WorldStore};
    for diamond in [false, true] {
        let mut checkpoint = None;
        for (cached_subs, cached_continents) in [(true, true), (false, true), (false, false)] {
            let (mut source, mut record) = path_map(diamond);
            if !cached_subs {
                record.sub_sector_ids = None;
            }
            if !cached_continents {
                record.continent_ids = None;
            }
            pm::install_standalone(&mut source, record);
            let bytes = TerrainArchive::save(&source).unwrap();
            let mut target = World::new();
            let terrain = TerrainArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
            assert_eq!(terrain.sub_sector_ids.is_some(), cached_subs);
            assert_eq!(terrain.continent_ids.is_some(), cached_continents);
            assert_eq!(terrain.find_sub_sector_in(&target, TilePoint { x: 2, y: 0 }).is_none(), diamond);
            assert!(terrain.find_sub_sector_in(&target, TilePoint { x: 2, y: 1 }).is_some());
            assert_eq!(TerrainArchive::save(&target).unwrap(), bytes);

            target.set_standalone_rate(1, 1.);
            target.storms.install_manager(weather_key(1));
            let store = WorldStore::new(target);
            let request = store.update(|sim_world| {
                pm::call(
                    &store,
                    pm::PathCall::RequestPath {
                        from: (0, 1),
                        to: (2, 1),
                        player: ee_sim::ids::PlayerId::new(1).unwrap().into(),
                        flags: EePathAsgFlags { player: 1, flags: [true; 17] },
                        kind: MachineType::LAND,
                        revs: 500,
                        modifier: None,
                        unlimited: false,
                    },
                    sim_world,
                )
                .request()
                .unwrap()
            });
            let pending =
                StormSchedule::default().checkpoint_with_requests(&store, weather_key(1), &[(1, request)]).unwrap();
            assert_eq!(checkpoint.get_or_insert_with(|| pending.clone()), &pending);
        }
    }
}

#[test]
fn native_path_holes_are_allowed_only_outside_the_playable_mesh() {
    for (slot, value) in [(1, 0), (2, 1), (6, 2)] {
        let (mut world, mut record) = path_map(true);
        record.sub_sector_ids.as_mut().unwrap()[slot] = value;
        pm::install_standalone(&mut world, record);
        assert!(TerrainArchive::save(&world).is_err());
    }
}

#[test]
fn repaired_subsector_keeps_its_center_and_any_contained_land_patch() {
    use ee_sim::astar::cm_host;
    let center = TilePoint { x: 1, y: 1 };
    let edge = TilePoint { x: 1, y: 2 };
    let inside = TilePoint { x: 2, y: 2 };
    let outside = TilePoint { x: 0, y: 2 };
    for (kind, patch, mass, valid) in [
        (1, vec![edge], 1i32, true),
        (1, vec![edge], 2, true),
        (1, vec![edge, inside], 1, true),
        (1, vec![edge, inside], 2, true),
        (1, vec![edge, outside], 2, false),
        (1, vec![edge], 0, false),
        (1, vec![edge], 3, false),
        (1, vec![center], 1, false),
        (10, vec![edge], 1, false),
    ] {
        let mut source = square(3);
        let mut record = EeAStarCmRecord::new();
        let left = Block { x: 0, y: 0, width: 1, height: 3, kind: 1 };
        let mut original = graph::regions(
            3,
            [left, Block { x: 1, width: 2, kind, ..left }],
            &[1, 1, 1, 2, 2, 2, 2, 2, 2],
            false,
            None,
        );
        // A repair can leave two distinct land masses on the same surface.
        // Allocate IDs 1 and 2, then set the secondary patch's land mass.
        let mut area = Vec::new();
        words(&mut area, &[1, 1, 1, 2, kind, -1, 1, 0, 1, 0]);
        let offset = original.windows(area.len()).position(|b| b == area).unwrap() + 8 * 4;
        original[offset..offset + 4].copy_from_slice(&mass.to_le_bytes());
        // Both centers point to area 1. Area 2 keeps its own serial.
        let mut fields = Vec::new();
        words(&mut fields, &[1, 1, 6, 1, 2, 2, kind, -1]);
        let at = original.windows(fields.len()).rposition(|b| b == fields).unwrap();
        original[at + 16..at + 20].copy_from_slice(&1i32.to_le_bytes());
        let loaded = record.restore_loaded_in(&mut source, &original).unwrap();
        record.finish_region_restore(loaded);
        record.next_land_mass = 3;
        let primary: Vec<_> = (0..9).map(|i| TilePoint { x: i / 3, y: i % 3 }).filter(|p| !patch.contains(p)).collect();
        cm_host::area_create_in(&mut source, record.table_at(Table::PathAreas, 1), &primary);
        cm_host::area_create_in(&mut source, record.table_at(Table::PathAreas, 2), &patch);
        pm::install_standalone(&mut source, record);
        let bytes = TerrainArchive::save(&source);
        if !valid {
            assert!(bytes.is_err());
            continue;
        }
        let mut target = World::new();
        let bytes = bytes.unwrap();
        let rec = TerrainArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
        assert_eq!(cm_query::path_area_at_in(&target, &rec, edge), rec.table_at(Table::PathAreas, 1));
        assert_eq!(
            cm_query::sector_path_area_at_in(&target, &rec, rec.sector_at(1, 1), edge),
            rec.table_at(Table::PathAreas, 2)
        );
        assert_eq!(TerrainArchive::save(&target).unwrap(), bytes);
    }
}

#[test]
fn a_repair_can_center_the_subsector_in_the_smaller_land_area() {
    use ee_sim::astar::cm_host;
    let center = TilePoint { x: 1, y: 1 };
    let edge = TilePoint { x: 1, y: 2 };
    let across = TilePoint { x: 0, y: 2 };
    for (patch, valid) in
        [(vec![center, TilePoint { x: 2, y: 1 }], true), (vec![center, across], false), (vec![edge], false)]
    {
        let mut source = square(3);
        let mut record = EeAStarCmRecord::new();
        let left = Block { x: 0, y: 0, width: 1, height: 3, kind: 1 };
        let original =
            graph::regions(3, [left, Block { x: 1, width: 2, ..left }], &[1, 1, 1, 2, 2, 2, 2, 2, 2], false, None);
        let loaded = record.restore_loaded_in(&mut source, &original).unwrap();
        record.finish_region_restore(loaded);
        record.next_land_mass = 2;
        let other: Vec<_> = (0..9).map(|i| TilePoint { x: i / 3, y: i % 3 }).filter(|p| !patch.contains(p)).collect();
        cm_host::area_create_in(&mut source, record.table_at(Table::PathAreas, 1), &other);
        cm_host::area_create_in(&mut source, record.table_at(Table::PathAreas, 2), &patch);
        pm::install_standalone(&mut source, record);
        let bytes = TerrainArchive::save(&source);
        if !valid {
            assert!(bytes.is_err());
            continue;
        }
        let mut target = World::new();
        let bytes = bytes.unwrap();
        let rec = TerrainArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
        assert_eq!(cm_query::path_area_at_in(&target, &rec, edge), rec.table_at(Table::PathAreas, 2));
        assert_eq!(
            cm_query::sector_path_area_at_in(&target, &rec, rec.sector_at(1, 1), edge),
            rec.table_at(Table::PathAreas, 1)
        );
        assert_eq!(TerrainArchive::save(&target).unwrap(), bytes);
    }
}

#[test]
fn region_deadline_requires_the_matching_pending_tiles() {
    use ee_sim::{astar::continent_grid::TilePoint, world::game_hooks::WorldStore};
    let installed = |tile| {
        let (mut world, mut record) = path_map(true);
        if let Some((x, y)) = tile {
            record.tables_mut().add_sector_tile(1, TilePoint::new(x, y));
        }
        pm::install_standalone(&mut world, record);
        world.set_standalone_rate(1, 1.);
        world
    };
    let source = WorldStore::new(installed(Some((1, 1))));
    source.update(|world| {
        world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
            game_time: 120,
            ..world.saved_physics()
        })
    });
    source.update(|sim_world| pm::call(&source, pm::PathCall::SetRegionUpdates { on: true, now: false }, sim_world));
    let land = source.inspect(pm::land::checkpoint).unwrap();
    assert!(land.starts_with(b"LR02"));
    let mut target = World::new();
    target.set_standalone_rate(1, 1.);
    let terrain = source.inspect(TerrainArchive::save).unwrap();
    TerrainArchive::decode(&terrain).unwrap().install(&mut target).unwrap();
    pm::land::restore(&mut target, &land).unwrap();
    assert_eq!(pm::land::checkpoint(&target).unwrap(), land);
    assert!(pm::land::restore(&mut target, &land).is_err());
    let target = WorldStore::new(target);
    for store in [&source, &target] {
        advance_paths::at(store, 10_119);
        assert_eq!(store.inspect(pm::land::checkpoint).unwrap(), land);
        advance_paths::at(store, 10_120);
        assert!(store.inspect(pm::land::checkpoint).unwrap().starts_with(b"LR01"));
    }

    for tile in [None, Some((0, 0))] {
        let mut wrong = installed(tile);
        let prior = pm::land::checkpoint(&wrong).unwrap();
        assert!(prior.starts_with(b"LR01"));
        assert!(pm::land::restore(&mut wrong, &land).is_err());
        assert_eq!(pm::land::checkpoint(&wrong).unwrap(), prior);
    }
    let missing = installed(Some((0, 2)));
    assert!(TerrainArchive::save(&missing).is_err());
}

#[test]
fn native_running_block_preserves_history_repair_and_allocator_through_replay() {
    use ee_sim::astar::continent_grid::TilePoint;
    let make = |queued| {
        let (mut world, mut record) = path_map(false);
        if queued {
            record.tables_mut().add_sector_tile(1, TilePoint::new(1, 1));
        }
        pm::install_standalone(&mut world, record);
        world.set_standalone_rate(16, 1.);
        world
    };
    let mut native = Vec::new();
    // One history entry, one region with one visit count, two prune
    // deadlines, LCC, next request, repair deadline, enabled byte.
    words(&mut native, &[1, 1, 2, 14, 127, 1, 14, 1, 1, 2, 7, 300, 400, 9, 127, 801]);
    native.push(1);
    for cut in 0..native.len() {
        let mut input = &native[..cut];
        assert!(pm::RunningState::read_native(&mut input).is_err());
        assert_eq!(input.len(), cut);
    }
    native.push(97);
    let mut input = &native[..];
    let running = pm::RunningState::read_native(&mut input).unwrap();
    assert_eq!(input, &[97]);
    let mut bare = make(false);
    let before = pm::land::checkpoint(&bare).unwrap();
    assert!(running.clone().restore_native(&mut bare).is_err());
    assert_eq!(pm::land::checkpoint(&bare).unwrap(), before);
    let mut source = make(true);
    running.clone().restore_native(&mut source).unwrap();
    let checkpoint = pm::land::checkpoint(&source).unwrap();
    assert!(checkpoint.starts_with(b"LR03"));
    let mut payload = &checkpoint[12..];
    assert_eq!(pm::RunningState::read_native(&mut payload).unwrap(), running);
    let mut target = make(true);
    pm::land::restore(&mut target, &checkpoint).unwrap();
    assert_eq!(pm::land::checkpoint(&target).unwrap(), checkpoint);
    assert!(running.restore_native(&mut target).is_err());
}

#[test]
fn herd_serial_rejoins_the_installed_terrain_even_before_the_first_birth() {
    restore_herd(0);
}

#[test]
fn herd_between_departure_and_growth_keeps_the_last_count() {
    restore_herd(2);
}

fn restore_herd(young: i32) {
    use ee_data::tables::SimulationData;
    use ee_sim::{
        astar::cm_host, cp::herd::NO_UNIT, ids::PlayerId, units::tick_driver::offline::UnitArchive, world::Player,
    };
    let gaia = PlayerId::new(0).unwrap();
    let setup = |world: &mut World| {
        let mut data = SimulationData::default();
        data.animals.push((Default::default(), 0));
        world.install_data(data.into());
        let mut player = Box::new(Player::new());
        player.rts.player_id = ee_sim::ids::PlayerId::new(0).unwrap();
        world.set_player(gaia, player);
    };
    let mut source = source_world();
    setup(&mut source);
    let mut grid = EeAStarCmRecord::new();
    let loaded = grid.restore_loaded_in(&mut source, &regions(COLUMNS, false)).unwrap();
    grid.finish_region_restore(loaded);
    let stale = UnitArchive::capture(&source).unwrap();
    let (_, h) = source.areas_mut().alloc_herd(AreaType::Herd);
    cm_host::area_create_in(&mut source, h, &column(0));
    let mut area = cm_io::area_bytes(&source, h);
    area[..4].copy_from_slice(&41_u32.to_le_bytes());
    assert!(cm_io::read_area_bytes_in(&mut source, h, &area));
    let owner = ee_sim::units::obj_fields::ImageLink::to(source.player_key(gaia));
    let group = source.areas_mut().herd_fields_mut(h).unwrap();
    group.id = 7;
    group.player = owner;
    group.animal = 1;
    group.leader = NO_UNIT;
    group.target = NO_UNIT;
    group.graze_area_id = 2;
    group.max_units = 3;
    source.area_ids.herd = 8;
    source.player_mut(gaia).unwrap().lists.get_or_insert_with(Default::default).herds.push(Some(h));
    grid.last_serial = 41;
    grid.tables_mut().add_area(41, h);
    pm::install_standalone(&mut source, grid);
    assert!(TerrainArchive::save(&source).is_err());
    assert!(TerrainArchive::save_with_units(&source, &stale).is_err());
    for invalid in [-1, 4] {
        source.areas_mut().herd_fields_mut(h).unwrap().num_young = invalid;
        assert_eq!(UnitArchive::capture(&source).err(), Some("inconsistent herd record"));
    }
    source.areas_mut().herd_fields_mut(h).unwrap().num_young = young;
    let units = UnitArchive::capture(&source).unwrap();
    let bytes = TerrainArchive::save_with_units(&source, &units).unwrap();
    let saved = units.encode().unwrap();
    let mut destination = World::new();
    // Otherwise both worlds number their areas alike.
    destination.skip_handles(9);
    setup(&mut destination);
    let terrain = TerrainArchive::decode(&bytes).unwrap().install(&mut destination).unwrap();
    assert_eq!(terrain.last_serial, 41);
    assert_eq!(terrain.tables().area(41), None);
    check_queries(&destination, &terrain);
    UnitArchive::decode(&saved).unwrap().install(&mut destination).unwrap();
    let restored = destination.player(gaia).unwrap().lists.as_ref().unwrap().herds[0].unwrap();
    assert_ne!(restored, h);
    assert_eq!(destination.areas().herd_fields(restored).unwrap().num_young, young);
    assert_eq!(cm_io::area_bytes(&destination, restored), area);
    let recaptured = UnitArchive::capture(&destination).unwrap();
    assert_eq!(recaptured.encode().unwrap(), saved);
    assert_eq!(TerrainArchive::save_with_units(&destination, &recaptured).unwrap(), bytes);
}
