//! Screen picks for the editor and game. Keep the point and height values
//! needed by later calls without retaining a pointer into the terrain.

use ee_base::math::types::{Ge2DPoint, Ge3DPoint};

use crate::gamecpp::utilities::{point_tile_xy, point_unit_or_tile};
use crate::ui_host::game_cpp::EeScreensShimLongOut;
use crate::ui_host::scratch::geometry::{PICK_HEIGHT, PICK_POINT};

fn record_tile(tile: Option<&ee_sim::world::Tile>) {
    PICK_HEIGHT.set(tile.map(|t| t.height()));
}

pub(crate) fn shim_tile_clear() {
    PICK_HEIGHT.set(None);
}
pub(crate) fn shim_tile_exists() -> bool {
    PICK_HEIGHT.get().is_some()
}
pub(crate) fn shim_point_clear() {
    PICK_POINT.set(Ge3DPoint::default());
}
pub(crate) fn shim_point_x() -> f32 {
    PICK_POINT.get().x
}
pub(crate) fn shim_point_y() -> f32 {
    PICK_POINT.get().y
}

pub(crate) fn pick_unit_or_tile(x: f32, y: f32, sim_world: &ee_sim::World) {
    let pick = point_unit_or_tile(Ge2DPoint { x, y }, false, sim_world);
    PICK_POINT.set(pick.position);
    record_tile(pick.tile);
}

pub(crate) fn pick_tile_xy(
    x: f32,
    y: f32,
    tile_x: EeScreensShimLongOut,
    tile_y: EeScreensShimLongOut,
    sim_world: &ee_sim::World,
) -> bool {
    let pick = point_tile_xy(Ge2DPoint { x, y }, false, sim_world);
    [*tile_x.0, *tile_y.0] = pick.position;
    record_tile(pick.tile);
    pick.hit
}

pub(crate) fn pick_map_location(x: f32, y: f32, sim_world: &ee_sim::World) {
    let at = Ge2DPoint { x, y };
    let map = crate::sim_driver::sim_host::world_map_and_lock(sim_world).0;
    let (tile, point) = crate::gamecpp::map_more::location_at(map as usize, at, false, sim_world);
    if let Some(point) = point {
        PICK_POINT.set(point);
    }
    record_tile(sim_world.tile_by_handle(tile as u64));
}
