//! Unlike weather-only routing, one path sector can own multiple sub-sectors.
//! Exercise both the sparse geometry and the direct lookup grids on restore.
use ee_sim::{
    astar::{
        cm::{EeAStarCmRecord, EeAStarCmTable as Table},
        cm_host, cm_io, cm_query,
        continent_grid::TilePoint,
        pm,
    },
    units::tick_driver::offline::TerrainArchive,
    world::Map,
    World,
};

fn words(out: &mut Vec<u8>, values: &[i32]) {
    out.extend(values.iter().flat_map(|n| n.to_le_bytes()));
}

fn column(x: i32) -> [TilePoint; 2] {
    [TilePoint { x, y: 0 }, TilePoint { x, y: 1 }]
}

// Use the game's sparse set and hull writer for the area body. The manager
// assigns the serial separately from allocating a world-local area.
fn area(out: &mut Vec<u8>, table: Table, serial: u32, points: &[TilePoint]) {
    let mut world = World::new();
    let (_, handle) = world.areas_mut().alloc(table);
    cm_host::area_create_in(&mut world, handle, points);
    let mut bytes = cm_io::area_bytes(&world, handle);
    bytes[..4].copy_from_slice(&serial.to_le_bytes());
    // BuildRegions assigns area types independently of the manager table.
    let kind: i32 = match table {
        Table::Continents => 1,
        Table::PathAreas => 10,
        _ => unreachable!(),
    };
    bytes[4..8].copy_from_slice(&kind.to_le_bytes());
    out.push(1);
    out.extend(bytes);
}

const COLUMNS: [u16; 4] = [1, 1, 2, 2];

/// A version-one CMRG save for one land continent. The left column is
/// land, the right shore. Each column owns one path area and sub-sector.
/// Keep the fixture independent of the private manager mutation APIs.
fn regions(grid_ids: [u16; 4], recycled: bool) -> Vec<u8> {
    let mut out = b"CMRG".to_vec();
    words(&mut out, &[1, 2, 2]); // version, width, height
    let last_sub = if recycled { 3 } else { 2 };
    let next_path = if recycled { 5 } else { 3 };
    words(&mut out, &[0, 3, 0, next_path, last_sub, 0]); // state, serial, spare, next path, last sub, checksum
    words(&mut out, &[2, 1, 1, 2, 0, 4, 0, 0]); // region counters, tile counts, flag width
    out.push(0); // clearing
    words(&mut out, &[0; 7]);
    words(&mut out, &[2, 4, 1, 1, 5]); // sector side and area, columns, rows, region size
    out.push(0); // no transient tile values
    for grid in [[1u16; 4], grid_ids] {
        out.push(1);
        words(&mut out, &[8]);
        out.extend(grid.into_iter().flat_map(u16::to_ne_bytes));
    }
    out.push(0); // no flags
    out.extend([0; 4]); // AI values

    words(&mut out, &[2]);
    out.push(0); // continent slot zero
    area(&mut out, Table::Continents, 1, &[column(0), column(1)].concat());
    words(&mut out, &[0, 0, 0, 2, 1, 2]); // shore, chokes, forests, path IDs
    words(&mut out, &[0; 6]); // remaining five ID lists and neighbors
    words(&mut out, &[0; 7]); // counts
    words(&mut out, &[1, 1]); // category and ID

    words(&mut out, &[0, next_path]); // no hills, then paths including the sentinel
    out.push(0);
    let paths = [(1, 1), (2, 10)];
    for (id, kind) in paths {
        area(&mut out, Table::PathAreas, id as u32 + 1, &column(id - 1));
        words(&mut out, &[1, 1, 1, id, kind, -1]); // sector list, continent, ID, kind, no wall
        words(&mut out, &[1, 0, 1, 0]); // surface, water, land, space
    }
    if recycled {
        out.extend([0, 0]); // retired paths 3 and 4
    }
    words(&mut out, &[0, 0, 0]); // forests, chokes, rectangles
    words(&mut out, &[2]);
    out.extend([0, 1]); // sector slots
    words(&mut out, &[1, 1, 0, 1, 0, 0, 0]); // ID, bounds, center
    words(&mut out, &[1, 1, 2, 1, 2]); // neighboring continent, path IDs
    words(&mut out, &[2, 1, 1, 2, 2]); // two held sub-sectors by ID and number

    words(&mut out, &[2]);
    for (id, kind) in paths {
        let x = id - 1;
        let other = 3 - id;
        words(&mut out, &[1, x, 2, 1]); // parent sector, sparse offset, tiles, columns
        out.push(1);
        words(&mut out, &[2, 1, 0, 1]); // column of two tiles in a single inclusive run
        words(&mut out, &[1, other, 1, other, 0, 0]); // reciprocal neighbor and straight link
        words(&mut out, &[x, 0, 2, 1, id, id, kind, -1]); // location, count, continent, path, ID, kind, player
        out.push(0); // current
    }
    if recycled {
        words(&mut out, &[4, 0, 1, 2, 0]); // empty slot at ID 3
    } else {
        words(&mut out, &[3, 0, 1, 2]); // sub-sector numbers by ID
    }
    words(&mut out, &[0, 0]); // both shores
    if recycled {
        words(&mut out, &[1, 3, 2, 3, 4]); // one sub-sector and two paths, most recent last
    } else {
        words(&mut out, &[0, 0]);
    }
    words(&mut out, &[0]); // queued sector tiles
    words(&mut out, &[3]); // serial table entries
    for (serial, owner, index) in [(1, 1, 1), (2, 3, 1), (3, 3, 2)] {
        words(&mut out, &[serial, owner, index, -1, serial]);
    }
    out
}

fn check_queries(world: &World, terrain: &EeAStarCmRecord) {
    let continent = terrain.continent_of_id(1);
    let sector = terrain.sector_at(0, 0);
    assert_ne!(sector, 0);
    assert_eq!(terrain.tables().area(1), continent);
    assert_eq!(cm_io::area_tile_count_in(world, continent), 4);
    for x in 0..2 {
        let id = x as usize + 1;
        let path = terrain.table_at(Table::PathAreas, id);
        let sub = terrain.table_at(Table::PathSubSectors, id);
        assert_ne!(sub, 0);
        assert_eq!(terrain.tables().area(id as u32 + 1), path);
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
    let mut source = World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.mSize = 2;
    map.reserve_tiles(4);
    map.reset_grid(4);
    for i in 0..4 {
        let (index, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(i % 2, i / 2, Some(index));
    }
    source.install_map(map);
    source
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
    assert_eq!(allocator.table(Table::PathSubSectors)[3], 0);
    assert_eq!(allocator.new_sub_sector_id(), 3);
    assert_eq!(allocator.new_sub_sector_id(), 4);
    assert_eq!(allocator.next_path_area_id, 5);
    assert_eq!(allocator.table(Table::PathAreas)[3..], [0, 0]);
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
