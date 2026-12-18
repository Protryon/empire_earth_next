//! Screen picks for the editor and game. Keep the point and height values
//! needed by later calls without retaining a pointer into the terrain.

use core::ffi::c_void;

use ee_base::math::types::{Ge2DPoint, Ge3DPoint};

use crate::ui_host::game_cpp::EeScreensShimLongOut;
use crate::ui_host::scratch::geometry::{PICK_HEIGHT, PICK_POINT};

fn record_tile(tile: *mut c_void, sim_world: &ee_sim::World) {
    PICK_HEIGHT.set((!tile.is_null()).then(|| crate::gamecpp::map::tile_height(tile as usize, sim_world)));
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

/// A miss still supplies the fallback tile's centre at terrain height.
pub(crate) fn ground_point(at: Ge2DPoint, water: bool, sim_world: &ee_sim::World) -> (bool, *mut c_void, Ge3DPoint) {
    let mut tile = core::ptr::null_mut();
    let mut point = Ge3DPoint::default();
    let found = crate::gamecpp::utilities::point_unit_or_tile(&at, &mut tile, &mut point, water, sim_world);
    (found, tile, point)
}

pub(crate) fn pick_unit_or_tile(x: f32, y: f32, sim_world: &ee_sim::World) {
    let (_, tile, point) = ground_point(Ge2DPoint { x, y }, false, sim_world);
    PICK_POINT.set(point);
    record_tile(tile, sim_world);
}

pub(crate) fn ground_tile(
    at: Ge2DPoint,
    tile_x: EeScreensShimLongOut,
    tile_y: EeScreensShimLongOut,
    water: bool,
    sim_world: &ee_sim::World,
) -> (bool, *mut c_void) {
    let mut tile = core::ptr::null_mut();
    let found = crate::gamecpp::utilities::point_tile_xy(&at, &mut tile, tile_x.0, tile_y.0, water, sim_world);
    (found, tile)
}

pub(crate) fn pick_tile_xy(
    x: f32,
    y: f32,
    tile_x: EeScreensShimLongOut,
    tile_y: EeScreensShimLongOut,
    sim_world: &ee_sim::World,
) -> bool {
    let (found, tile) = ground_tile(Ge2DPoint { x, y }, tile_x, tile_y, false, sim_world);
    record_tile(tile, sim_world);
    found
}

pub(crate) fn pick_map_location(x: f32, y: f32, sim_world: &ee_sim::World) {
    let at = Ge2DPoint { x, y };
    let map = crate::sim_driver::sim_host::world_map_and_lock(sim_world).0;
    let (tile, point) = crate::gamecpp::map_more::location_at(map as usize, at, false, sim_world);
    if let Some(point) = point {
        PICK_POINT.set(point);
    }
    record_tile(core::ptr::with_exposed_provenance_mut(tile), sim_world);
}
