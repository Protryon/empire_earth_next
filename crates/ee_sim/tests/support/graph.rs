//! A version-one native CMRG graph for a square with two rectangular
//! sub-sectors. The column-major grid is independent for corruption tests.
use ee_sim::{
    astar::{cm::EeAStarCmTable as Table, cm_host, cm_io, continent_grid::TilePoint},
    World,
};

pub fn words(out: &mut Vec<u8>, values: &[i32]) {
    out.extend(values.iter().flat_map(|n| n.to_le_bytes()));
}

// Use the game's sparse set and hull writer for the area body. The manager
// assigns the serial separately from allocating a world-local area.
pub fn area(out: &mut Vec<u8>, table: Table, serial: u32, points: &[TilePoint]) {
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

#[derive(Clone, Copy)]
pub struct Block {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub kind: i32,
}

impl Block {
    fn points(self, side: i32, grid: &[u16]) -> Vec<TilePoint> {
        (self.x..self.x + self.width)
            .flat_map(|x| (self.y..self.y + self.height).map(move |y| TilePoint { x, y }))
            .filter(|p| grid[(p.x * side + p.y) as usize] != 0)
            .collect()
    }
}

pub fn regions(side: i32, blocks: [Block; 2], grid_ids: &[u16], recycled: bool, corners: Option<[i32; 2]>) -> Vec<u8> {
    let count = side * side;
    assert_eq!(grid_ids.len(), count as usize);
    // Zero marks an absent corner. Nonzero node IDs do not determine
    // point membership, so tests can vary those independently.
    let continent = Block { x: 0, y: 0, width: side, height: side, kind: 1 }.points(side, grid_ids);
    let mut out = b"CMRG".to_vec();
    words(&mut out, &[1, side, side]); // version, width, height
    let last_sub = if recycled { 3 } else { 2 };
    let next_path = if recycled { 5 } else { 3 };
    words(&mut out, &[0, 3, 0, next_path, last_sub, 0]); // state, serial, spare, next path, last sub, checksum
    let water = blocks.iter().all(|b| b.kind == 2);
    let tiles = continent.len() as i32;
    let (land, sea) = if water { (0, 1) } else { (1, 0) };
    // Next mass, body, space and surface IDs, then tile counts and flag width.
    words(&mut out, &[1 + land, 1 + sea, 1, 2, sea * tiles, land * tiles, 0, 0]);
    out.push(0); // clearing
    words(&mut out, &[0; 7]);
    words(&mut out, &[side, count, 1, 1, 5]); // sector side and area, columns, rows, region size
    out.push(0); // no transient tile values
    let continents: Vec<_> = grid_ids.iter().map(|&id| u16::from(id != 0)).collect();
    for grid in [&continents[..], grid_ids] {
        out.push(1);
        words(&mut out, &[count * 2]);
        out.extend(grid.iter().copied().flat_map(u16::to_ne_bytes));
    }
    out.push(0); // no flags
    out.extend(vec![0; count as usize]); // AI values

    words(&mut out, &[2]);
    out.push(0); // continent slot zero
    area(&mut out, Table::Continents, 1, &continent);
    words(&mut out, &[0, 0, 0, 2, 1, 2]); // shore, chokes, forests, path IDs
    words(&mut out, &[0; 6]); // remaining five ID lists and neighbors
    words(&mut out, &[0; 7]); // counts
    words(&mut out, &[1 + sea, 1]); // category and ID

    words(&mut out, &[0, next_path]); // no hills, then paths including the sentinel
    out.push(0);
    let paths = [(1, blocks[0]), (2, blocks[1])];
    for (id, block) in paths {
        let kind = block.kind;
        area(&mut out, Table::PathAreas, id as u32 + 1, &block.points(side, grid_ids));
        words(&mut out, &[1, 1, 1, id, kind, -1]); // sector list, continent, ID, kind, no wall
        words(&mut out, &[1, sea, land, 0]); // surface, water, land, space
    }
    if recycled {
        out.extend([0, 0]); // retired paths 3 and 4
    }
    words(&mut out, &[0, 0, 0]); // forests, chokes, rectangles
    words(&mut out, &[2]);
    out.extend([0, 1]); // sector slots
    words(&mut out, &[1, side - 1, 0, side - 1, 0, 0, 0]); // ID, bounds, center
    words(&mut out, &[1, 1, 2, 1, 2]); // neighboring continent, path IDs
    words(&mut out, &[2, 1, 1, 2, 2]); // two held sub-sectors by ID and number

    words(&mut out, &[2]);
    for (id, block) in paths {
        let kind = block.kind;
        let other = 3 - id;
        let Block { x, y, width, height, .. } = block;
        let points = block.points(side, grid_ids);
        let tiles = points.len() as i32;
        words(&mut out, &[1, x, tiles, width]); // parent, offset, tile and column counts
        for column in x..x + width {
            let mut ys = (y..y + height).filter(|&row| grid_ids[(column * side + row) as usize] != 0);
            let first = ys.next().unwrap();
            let last = ys.next_back().unwrap_or(first);
            out.push(1);
            words(&mut out, &[last - first + 1, 1, first, last]);
        }
        // Reciprocal neighbor
        words(&mut out, &[1, other]);
        // A straight edge has no diagonal link. A link with two null
        // corners would prohibit traversal even for an all-land route.
        if let Some([first, second]) = corners {
            words(&mut out, &[1, other, first, second]);
        } else {
            words(&mut out, &[0]);
        }
        let center = [x + (width - 1) / 2, y + (height - 1) / 2];
        words(&mut out, &[center[0], center[1], tiles, 1, id, id, kind, -1]);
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

/// Two land strips with a straight edge. Each has its own path identity.
pub fn install(world: &mut World, side: i32) -> std::sync::Arc<ee_sim::astar::cm::EeAStarCmRecord> {
    install_surface(world, side, false)
}

pub fn install_surface(
    world: &mut World,
    side: i32,
    water: bool,
) -> std::sync::Arc<ee_sim::astar::cm::EeAStarCmRecord> {
    use ee_sim::astar::{cm::EeAStarCmRecord, pm};
    let split = side / 2;
    let top = Block { x: 0, y: 0, width: side, height: split, kind: if water { 2 } else { 1 } };
    let bottom = Block { y: split, height: side - split, ..top };
    let grid: Vec<_> = (0..side * side).map(|i| if i % side < split { 1 } else { 2 }).collect();
    let bytes = regions(side, [top, bottom], &grid, true, None);
    let mut record = EeAStarCmRecord::new();
    let loaded = record.restore_loaded_in(world, &bytes).unwrap();
    record.finish_region_restore(loaded);
    pm::install_standalone(world, record)
}
