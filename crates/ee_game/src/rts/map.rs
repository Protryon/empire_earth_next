//! `RTSMap`'s own bodies (LLE round 8, from `src/RTS Engine/Map/RTSMap.cpp`; Phase 3 WP-C: backed by
//! `ee_sim::world::Map` owned by `ee_sim::World`): the construction and teardown and `Create` (the
//! tile grid's diamond of tiles and the flat mesh). Simulation code (the oracle and the editor).

use ee_sim::ids::{HandleKey, MapHandle};
use ee_sim::terrain::mesh::tile_row_bounds;
use ee_sim::world::map::GridHeader;
use ee_sim::world::Map;

pub(crate) fn read_terrain<R>(
    handle: impl HandleKey<MapHandle>,
    read: impl FnOnce(&ee_sim::terrain::TerrainField) -> R,
    sim_world: &ee_sim::World,
) -> R {
    crate::gamecpp::global_objects::with_map(handle, |map| read(&map.terrain), sim_world)
}
/// Create the tile diamond and flat mesh under one exclusive map borrow.
pub fn create(m: &mut Map, grid: GridHeader, create_tiles: bool) {
    let GridHeader { width, height, .. } = grid;
    m.configure_dimensions(grid);
    m.rts.b195620 = true;
    m.rts.f1955f8 = 84.0;
    m.rts.f1955fc = 42.0;
    let size = m.rts.size;
    let count = size.wrapping_mul(size);
    m.reserve_tiles(count as usize);
    m.reset_grid(count as usize);
    if create_tiles {
        // reset_grid cleared every corner. Only the diamond consumes
        // tile IDs, in the same row order as a native load.
        for (y, (left, right)) in tile_row_bounds(size, height).enumerate() {
            for x in left.max(0)..=right.min(size - 1) {
                let slot = m.take_next_tile(0.0).map(|(index, _)| index);
                m.set_grid_slot(x as usize, y, slot);
            }
        }
    }
    m.terrain.create_flat_mesh(width, height);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_makes_the_diamond_of_tiles() {
        let mut m = Map::new(1.0);
        ee_sim::World::new().name_map(&mut m);
        create(&mut m, GridHeader { width: 2, height: 3, players: 4 }, true);
        assert_eq!(m.rts.size, 5);
        assert_eq!((m.rts.l195608, m.rts.l195614, m.rts.l195610, m.rts.u19561c, m.rts.l19560c), (2, 2, 3, 4, 6));
        assert!(m.rts.b195620);
        assert_eq!(m.grid_len(), 25);
        assert_eq!(m.tile_array_len(), 25);
        assert_eq!(m.fields.next_tile, 17);
        let mut dense = 0;
        for y in 0..5 {
            for x in 0..5 {
                assert_eq!(m.tile(x, y).is_some(), m.terrain.is_valid_tile(x as u32, y as u32));
                if let Some(tile) = m.tile(x, y) {
                    assert_eq!(m.array_index_of_handle(tile.key()), Some(dense));
                    dense += 1;
                }
            }
        }
        assert_eq!(dense, 17);
        let rows: Vec<String> =
            (0..5).map(|y| (0..5).map(|x| if m.tile(x, y).is_some() { '#' } else { '.' }).collect()).collect();
        assert_eq!(rows, ["..##.", ".####", "#####", "####.", ".##.."]);
        // A load replaces the grid but defers filling it until tile records arrive.
        create(&mut m, GridHeader { width: 1, height: 1, players: 4 }, false);
        assert_eq!(m.fields.next_tile, 0);
        assert_eq!(m.tile_array_len(), 4);
        assert!(m.tile(0, 0).is_none());
        assert_eq!(m.grid_len(), 4);
        m.clear_tiles();
        assert_eq!(m.grid_len(), 0);
    }

    #[test]
    fn long_narrow_maps_use_the_same_tile_indices_as_the_saved_grid() {
        let mut map = Map::new(1.0);
        ee_sim::World::new().name_map(&mut map);
        for (width, height) in [(1, 1), (1, 7), (9, 1), (7, 3), (4, 4)] {
            let grid = GridHeader { width, height, players: 3 };
            create(&mut map, grid, true);
            let mut next = 0;
            for y in 0..width + height {
                // The two diagonals clip opposite pairs of corners.
                let lo = (height - 1 - y).max(y - height);
                let hi = (height + y).min(2 * width + height - 1 - y);
                for x in 0..width + height {
                    let actual = map.tile(x.into(), y.into()).and_then(|tile| map.array_index_of_handle(tile.key()));
                    let expected = (lo..=hi).contains(&x).then(|| {
                        let i = next;
                        next += 1;
                        i
                    });
                    assert_eq!(actual, expected, "{width} by {height} at {x}, {y}");
                }
            }
            assert_eq!(map.fields.next_tile, next);
        }
    }
}
