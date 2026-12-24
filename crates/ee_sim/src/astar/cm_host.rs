//! Map and area operations for the continent manager.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::astar::continent_grid::TilePoint;
use crate::astar::hull::EeHullPoint;
use crate::astar::objects::{self, AreaKey};
use crate::game_ids::TerrainType;
use crate::ids::AreaRef;
use crate::world::{MapView, TileView};

const AREA_FOREST: i32 = 3;
const RESOURCE_WOOD: i64 = 3;

fn tile(world: &crate::World, x: i32, y: i32) -> Option<TileView<'_>> {
    MapView::from_world(world)?.tile(i64::from(x), i64::from(y))
}

pub(crate) fn contains_in(world: &crate::World, h: impl AreaKey, p: TilePoint) -> bool {
    super::area_ops::area_contains_in(world, h, p, super::area_ops::GeometryCapture::TopLevel)
}

pub fn area_create_in(world: &mut crate::World, h: impl AreaKey, points: &[TilePoint]) {
    objects::rebuild_hull_in(world, h, Some(points));
}

pub(crate) fn remove_tile_in(world: &mut crate::World, h: impl AreaKey, p: EeHullPoint) -> bool {
    let area = h.find(world.areas(), world.towns());
    let Some(area_type) = objects::remove_tile_in(world, area, p) else {
        return false;
    };
    if area_type == AREA_FOREST {
        let wood = crate::astar::world_view::tile_resource_kind_in(world, tile(world, p.x, p.y));
        if let Some(forest) = world.areas_mut().forest_mut(area.and_then(AreaRef::pathing)) {
            forest.rec.remove_resource(wood);
        }
    }
    true
}

/// `EEAIGetTileKind(tile)` in `world` against `r`.
pub(crate) fn tile_kind_in(world: &crate::World, r: &crate::astar::cm::EeAStarCmRecord, p: TilePoint) -> i32 {
    let Some(tl) = tile(world, p.x, p.y) else {
        return 0;
    };
    let c = r.continent_at_in(world, p);
    let category = world.areas().continent(c).map_or(0, |o| o.rec.category);
    crate::astar::tile_kind::tile_kind(
        category,
        tl.terrain_type(),
        tl.ai_value() as i32,
        &crate::astar::cm_passes::tile_units_in(world, &tl),
    )
}

pub(crate) fn wall_id_in(world: &crate::World, p: TilePoint) -> i32 {
    tile(world, p.x, p.y)
        .map_or(-1, |tl| crate::astar::tile_kind::tile_wall_id(&crate::astar::cm_passes::tile_units_in(world, &tl)))
}

/// Collect the active map's terrain and (land pass only) wood weights.
/// This uses the active map, even when the fill's published RTS map differs.
/// No capture, random draw or other callback occurs during this scan.
pub(super) fn tile_inputs(world: &crate::World, size: i64, terrain: &mut [Option<TerrainType>], weights: &mut [i32]) {
    let map = MapView::from_world(world);
    for x in (0..size).rev() {
        for y in (0..size).rev() {
            let at = (x * size + y) as usize;
            let tile = map.as_ref().and_then(|m| m.tile(x, y));
            terrain[at] = tile.map(|tile| tile.terrain_type());
            if let Some(weight) = weights.get_mut(at) {
                *weight = tile.map_or(0, |tile| {
                    let wood = tile
                        .units_in(world)
                        .flatten()
                        .filter(|u| {
                            u.class_in(world)
                                .is_some_and(|c| c.unit_class().fields.resource_type as i64 == RESOURCE_WOOD)
                        })
                        .count();
                    (10 * wood as i64) as i32
                });
            }
        }
    }
}

pub(crate) fn map_size_in(world: &crate::World) -> i64 {
    MapView::from_world(world).map_or(-1, |m| m.size())
}
pub(crate) fn has_tile_in(world: &crate::World, p: TilePoint) -> bool {
    tile(world, p.x, p.y).is_some()
}
pub(crate) fn terrain_in(world: &crate::World, p: TilePoint) -> Option<TerrainType> {
    tile(world, p.x, p.y).map(|t| t.terrain_type()).filter(|t| t.raw() >= 0)
}
pub(crate) fn ai_value(world: &crate::World, x: i32, y: i32) -> i8 {
    tile(world, x, y).map_or(0, |t| t.ai_value())
}
pub(crate) fn set_ai_value(world: &mut crate::World, x: i32, y: i32, value: i8) {
    if let Some(tile) = world.map_mut().and_then(|m| m.tile_mut(i64::from(x), i64::from(y))) {
        tile.set_ai_value(value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_lookup_uses_only_the_supplied_world() {
        let mut first = crate::World::new();
        let mut second = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.size = 2;
        map.reserve_tiles(1);
        map.reset_grid(4);
        let (index, _) = map.take_next_tile(0.0).unwrap();
        map.set_grid_slot(0, 1, Some(index));
        map.tile_mut(0, 1).unwrap().set_ai_value(-7);
        map.tile_mut(0, 1).unwrap().set_terrain_type(TerrainType::new(3));
        first.install_map(map);
        let mut terrain = [Some(TerrainType::LAND); 4];
        let mut wood = [-1; 4];
        tile_inputs(&first, 2, &mut terrain, &mut wood);
        assert_eq!(terrain, [None, Some(TerrainType::new(3)), None, None]);
        assert_eq!(wood, [0; 4]);
        tile_inputs(&second, 2, &mut terrain, &mut []);
        assert_eq!(terrain, [None; 4]);
        assert_eq!(ai_value(&first, 0, 1), -7);
        set_ai_value(&mut first, 0, 1, 31);
        set_ai_value(&mut second, 0, 1, 99);
        assert_eq!(ai_value(&first, 0, 1), 31);
        assert_eq!(ai_value(&second, 0, 1), 0);
        assert!(tile(&first, 1, 0).is_none());
        assert!(tile(&second, 0, 1).is_none());
    }
}
