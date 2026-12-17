//! Game-owned lookups required by the path manager.

#[cfg(not(test))]
pub(crate) fn services() -> ee_sim::astar::pm::ClosestTile {
    |map, point| crate::rts::map::terrain(map as usize).closest_tile_to_point(point)
}
