//! The tiles around a footprint, and the units on them.

use super::*;

// ---- the rings ----

/// `EEIsCornerBlocked` (0x246edc): whether both tiles hold a wall piece (each list read until its first wall, or a
/// node without a unit).
pub fn is_corner_blocked<H: UuHost + ?Sized>(
    h: &mut H,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    sim_world: &crate::World,
) -> bool {
    h.read_placement(|reader| corner_blocked_in(reader, [x1, y1], [x2, y2]), sim_world)
}

pub(in crate::units) fn corner_blocked_in(reader: &mut dyn PlacementReader, first: Tile, second: Tile) -> bool {
    let map = reader.map_handle();
    if reader.tile_handle(map, first).is_none() || reader.tile_handle(map, second).is_none() {
        return false;
    }
    let mut wall = |at| {
        reader
            .occupants(map, at)
            .into_iter()
            .map_while(|unit| unit)
            .any(|unit| reader.record(Some(unit)).class().is_wall())
    };
    let a = wall(first);
    let b = wall(second);
    a && b
}

/// The four corners of the `EEGetBlockRing` / `EEGetRingCorners` families: each unless closed by two wall pieces
/// (`(char)corners` keeps them all).
fn ring_corner_tiles(
    reader: &mut dyn PlacementReader,
    corners: i32,
    [x, y]: Tile,
    [width, height]: Tile,
    out: &mut Vec<Tile>,
) {
    let all = corners as u8 != 0;
    let bottom = y.wrapping_add(height);
    let right = x.wrapping_add(width);
    if all || !corner_blocked_in(reader, [x - 1, y], [x, y - 1]) {
        out.push([x - 1, y - 1]);
    }
    if all || !corner_blocked_in(reader, [x - 1, bottom - 1], [x, height + 1]) {
        out.push([x - 1, bottom]);
    }
    if all || !corner_blocked_in(reader, [right, y], [right - 1, y - 1]) {
        out.push([right, y - 1]);
    }
    if all || !corner_blocked_in(reader, [right - 1, bottom], [right, bottom - 1]) {
        out.push([right, bottom]);
    }
}

/// `EEGetRingCorners` (0x247021) / `EEGetCornerTiles` (the square's).
pub fn ring_corners<H: UuHost + ?Sized>(
    h: &mut H,
    corners: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    sim_world: &crate::World,
) -> Vec<Tile> {
    h.read_placement(|r| ring_corners_in(r, corners, [x, y], [width, height]), sim_world)
}

pub(crate) fn ring_corners_in(reader: &mut dyn PlacementReader, corners: i32, at: Tile, size: Tile) -> Vec<Tile> {
    let mut out = Vec::new();
    ring_corner_tiles(reader, corners, at, size, &mut out);
    out
}

/// `EEGetBlockRing` (0x246a42): the sides of the rectangle (per row its left and right tile, per column its top and
/// bottom one), then its open corners; appended to `out` when `append`.
#[allow(clippy::too_many_arguments)]
pub fn block_ring<H: UuHost + ?Sized>(
    h: &mut H,
    corners: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    out: &mut Vec<Tile>,
    append: bool,
    sim_world: &crate::World,
) {
    h.read_placement(|r| block_ring_in(r, corners, [x, y], [width, height], out, append), sim_world);
}

pub(crate) fn block_ring_in(
    reader: &mut dyn PlacementReader,
    corners: i32,
    [x, y]: Tile,
    [width, height]: Tile,
    out: &mut Vec<Tile>,
    append: bool,
) {
    if !append {
        out.clear();
    }
    let bottom = height.wrapping_add(y);
    let mut ty = y;
    while ty < bottom {
        out.push([x - 1, ty]);
        out.push([width + x, ty]);
        ty += 1;
    }
    let right = width.wrapping_add(x);
    let mut tx = x;
    while tx < right {
        out.push([tx, y - 1]);
        out.push([tx, bottom]);
        tx += 1;
    }
    ring_corner_tiles(reader, corners, [x, y], [width, height], out);
}

/// `EERemoveEdgeTiles` (0x24ba75): drops the tiles off the map or on its edge.
pub fn remove_edge_tiles<H: UuHost + ?Sized>(h: &mut H, tiles: &mut Vec<Tile>, sim_world: &crate::World) {
    let map = h.map(sim_world);
    let mut i = 0;
    while i < tiles.len() {
        let [x, y] = tiles[i];
        if h.map_tile(map, x, y, sim_world).is_none() || h.is_edge_tile(x, y, sim_world) {
            tiles.remove(i);
        } else {
            i += 1;
        }
    }
}

/// The sides then the open corners of ring `ring` around the `size` square at (`x`, `y`).
fn ring_sides_and_corners(
    reader: &mut dyn PlacementReader,
    [x, y, size]: [i32; 3],
    ring: i32,
    corners: i32,
) -> Vec<Tile> {
    let side = size + ring * 2 - 2;
    let mut tiles = square_ring(x - ring + 1, y - ring + 1, side, side);
    ring_corner_tiles(reader, corners, [x - ring + 1, y - ring + 1], [side; 2], &mut tiles);
    tiles
}

/// `EEGetRingTiles` (0x24bb36): ring `ring` around the `size` square at (`x`, `y`) (a two- or one-tile square's in
/// the C++'s fixed orders, the one-tile square's with its centre first), off-map and edge tiles dropped; ring 0 is
/// the tile itself.
pub fn ring_tiles<H: UuHost + ?Sized>(
    h: &mut H,
    x: i32,
    y: i32,
    size: i32,
    ring: i32,
    corners: i32,
    sim_world: &crate::World,
) -> Vec<Tile> {
    let mut out = Vec::new();
    if ring > 0 {
        let mut tiles = h.read_placement(|r| ring_sides_and_corners(r, [x, y, size], ring, corners), sim_world);
        if tiles.len() == 12 {
            out.extend(RING_ORDER_12.iter().map(|&i| tiles[i]));
        } else if tiles.len() == 8 {
            tiles.push([x, y]);
            out.extend(RING_ORDER_9.iter().map(|&i| tiles[i]));
        } else {
            out = tiles;
        }
    } else {
        out.push([x, y]);
    }
    remove_edge_tiles(h, &mut out, sim_world);
    out
}

/// `EEGetSortedRingTiles` (0x241299): ring `range` around the square, sorted (MSVC's `std::sort`) by the squared
/// distance from the point's truncated tile; range 0 is the tile itself.
#[allow(clippy::too_many_arguments)]
pub fn sorted_ring_tiles<H: UuHost + ?Sized>(
    h: &mut H,
    from: [f32; 3],
    x: i32,
    y: i32,
    size: i32,
    range: i32,
    corners: i32,
    sim_world: &crate::World,
) -> Vec<Tile> {
    if range <= 0 {
        return vec![[x, y]];
    }
    h.read_placement(|r| sorted_ring_tiles_in(r, from, [x, y, size], range, corners), sim_world)
}

pub(in crate::units) fn sorted_ring_tiles_in(
    reader: &mut dyn PlacementReader,
    from: [f32; 3],
    square: [i32; 3],
    range: i32,
    corners: i32,
) -> Vec<Tile> {
    if range <= 0 {
        return vec![[square[0], square[1]]];
    }
    let mut out = ring_sides_and_corners(reader, square, range, corners);
    let center = [crate::units::uu_tiles::trunc_long(from[0]), crate::units::uu_tiles::trunc_long(from[1])];
    let distance = |t: &Tile| {
        let dy = center[1].wrapping_sub(t[1]);
        let dx = center[0].wrapping_sub(t[0]);
        dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
    };
    crate::units::msvc_sort::sort_by(&mut out, |a, b| distance(a) < distance(b));
    out
}

pub(in crate::units) fn combine_rings(origin: [f32; 3], inner: Vec<Tile>, mut outer: Vec<Tile>) -> Vec<Tile> {
    // Equal distances depend on the original outer-before-inner input order.
    outer.extend(inner);
    let distance = |tile: &Tile| distance_squared_to_tile(origin, *tile);
    crate::units::msvc_sort::sort_by(&mut outer, |a, b| distance(a) < distance(b));
    outer
}
