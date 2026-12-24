//! Screen picks for the editor.

use ee_base::math::types::Ge2DPoint;

use crate::editor::editor_paint::{PointPick, TilePick};
use crate::gamecpp::utilities::{point_tile_xy, point_unit_or_tile};
use crate::ui_host::obj_direct::game_camera;

pub(crate) fn pick_unit_or_tile(x: f32, y: f32, sim_world: &ee_sim::World) -> PointPick {
    let pick = point_unit_or_tile(&game_camera(), Ge2DPoint { x, y }, false, sim_world);
    PointPick { point: [pick.position.x, pick.position.y], height: pick.tile.map(|tile| tile.height()) }
}

pub(crate) fn pick_tile_xy(x: f32, y: f32, sim_world: &ee_sim::World) -> TilePick {
    let pick = point_tile_xy(&game_camera(), Ge2DPoint { x, y }, false, sim_world);
    TilePick { tile: pick.hit.then_some(pick.position), height: pick.tile.map(|tile| tile.height()) }
}

pub(crate) fn pick_map_location(x: f32, y: f32, sim_world: &ee_sim::World) -> PointPick {
    let map = crate::sim_driver::sim_host::world_map_and_lock(sim_world).0;
    let (tile, point) =
        crate::gamecpp::map_more::location_at(&game_camera(), map, Ge2DPoint { x, y }, false, sim_world);
    let point = point.unwrap_or_default();
    PointPick { point: [point.x, point.y], height: sim_world.tile_by_handle(tile).map(|tile| tile.height()) }
}
