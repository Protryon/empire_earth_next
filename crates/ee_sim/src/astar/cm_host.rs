//! Map and area operations for the continent manager.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::astar::continent_grid::EePoint;
use crate::astar::hull::EeHullPoint;
use crate::astar::objects;
use crate::astar::world_view::read_world;
use crate::world::{MapView, TileView};

const AREA_FOREST: i32 = 3;
const AREA_HERD: i32 = 9;
const RESOURCE_WOOD: i64 = 3;

fn tile(world: &crate::World, x: i32, y: i32) -> Option<TileView<'_>> {
    MapView::from_world(world)?.tile(i64::from(x), i64::from(y))
}

/// `EEAIArea::Contains(tile)`: the hull (its HULL record), then the tile set.
pub fn contains(h: u64, x: i32, y: i32) -> bool {
    read_world(|world| super::area_ops::area_contains_in(world, h, EePoint { x, y }))
}

pub fn area_create_in(world: &mut crate::World, h: u64, points: &[EePoint]) {
    objects::rebuild_hull_in(world, h, Some(points));
}

pub fn update_hull_in(world: &mut crate::World, h: u64) {
    objects::rebuild_hull_in(world, h, None);
}

/// `EEAIArea::AreaCreate(tiles)`: the tile set made of them, the hull and bounds rebuilt (`UpdateHull`).
pub fn area_create_safe(h: u64, points: &[EePoint]) {
    objects::rebuild_hull(h, Some(points));
}

/// `EEAIArea::AreaCreate(tiles)`: the tile set made of them, the hull and bounds rebuilt (`UpdateHull`).
pub fn area_create(h: u64, points: &[EePoint]) {
    area_create_safe(h, points);
}

/// `EEAIArea::UpdateHull()`: the hull from the tiles' extreme edge points, the bounds in the world's influence
/// table's regions (HULL 1).
pub fn update_hull(h: u64) {
    objects::rebuild_hull(h, None);
}

/// `EEAIArea::AreaCreate(tiles)` for the C++ (`EEAIArea::Create` of every kind but a herd).
pub fn ee_astar_area_create_of(h: u64, points: &[EeHullPoint]) {
    let points: Vec<EePoint> = points.iter().map(|q| EePoint { x: q.x as i32, y: q.y as i32 }).collect();
    area_create_safe(h, &points);
}

pub(crate) fn remove_tile_in(world: &mut crate::World, h: u64, p: EeHullPoint) -> bool {
    let Some(area_type) = objects::remove_tile_in(world, h, p) else {
        return false;
    };
    if area_type == AREA_FOREST {
        let wood = crate::astar::world_view::tile_resource_kind_in(world, tile(world, p.x, p.y));
        if let Some(forest) = world.areas_mut().forest_mut(h) {
            forest.rec.remove_resource(wood);
        }
    }
    true
}

/// `EEAIArea::RemoveTile(tile)` of the kind (a forest's count of the tile's wood kind drops).
pub fn remove_tile(h: u64, x: i32, y: i32) -> bool {
    crate::astar::world_view::write_world(|world| remove_tile_in(world, h, EeHullPoint::new(x, y)))
}

/// `EEAIGetTileKind(tile)`.
pub fn tile_kind(x: i32, y: i32) -> i32 {
    let Some((category, terrain, flag, units)) = crate::astar::world_view::with_manager(|world, manager| {
        let tl = tile(world, x, y)?;
        let r = manager.record().expect("the continent manager");
        let c = r.continent_at_in(world, EePoint { x, y });
        let category = world.areas().continent(c).map_or(0, |o| o.rec.category);
        Some((
            category,
            tl.terrain_type() as i32,
            tl.ai_value() as i32,
            crate::astar::cm_passes::tile_units_in(world, &tl),
        ))
    }) else {
        return 0;
    };
    crate::astar::tile_kind::tile_kind(category, terrain, flag, &units)
}

/// The tile's wall ID, or -1 off the map.
pub fn wall_id(x: i32, y: i32) -> i32 {
    read_world(|world| {
        tile(world, x, y)
            .map_or(-1, |tl| crate::astar::tile_kind::tile_wall_id(&crate::astar::cm_passes::tile_units_in(world, &tl)))
    })
}

/// Collect the active map's terrain and (land pass only) wood weights.
/// This uses the active map, even when the fill's published RTS map differs.
/// No capture, random draw or other callback occurs during this scan.
pub(super) fn tile_inputs(world: &crate::World, size: i64, terrain: &mut [i32], weights: &mut [i32]) {
    let map = MapView::from_world(world);
    for x in (0..size).rev() {
        for y in (0..size).rev() {
            let at = (x * size + y) as usize;
            let tile = map.as_ref().and_then(|m| m.tile(x, y));
            terrain[at] = tile.map_or(-1, |tile| tile.terrain_type() as i32);
            if let Some(weight) = weights.get_mut(at) {
                *weight = tile.map_or(0, |tile| {
                    let wood = tile
                        .units_in(world)
                        .flatten()
                        .filter(|u| {
                            u.class_in(world)
                                .is_some_and(|c| c.unit_class().fields.mResourceType as i64 == RESOURCE_WOOD)
                        })
                        .count();
                    (10 * wood as i64) as i32
                });
            }
        }
    }
}

pub(crate) fn map_size() -> i64 {
    read_world(|world| MapView::from_world(world).map_or(-1, |m| m.size()))
}
pub(crate) fn has_tile(x: i32, y: i32) -> bool {
    read_world(|world| tile(world, x, y).is_some())
}
pub(crate) fn terrain(x: i32, y: i32) -> i64 {
    read_world(|world| tile(world, x, y).map_or(-1, |t| t.terrain_type()))
}
pub(crate) fn ai_value(world: &crate::World, x: i32, y: i32) -> i8 {
    tile(world, x, y).map_or(0, |t| t.ai_value())
}
pub(crate) fn set_ai_value(world: &mut crate::World, x: i32, y: i32, value: i8) {
    if let Some(tile) = world.map_mut().and_then(|m| m.tile_mut(i64::from(x), i64::from(y))) {
        tile.set_ai_value(value);
    }
}

/// Typed entry for `EEAIArea::Create(tiles)` called from `cm_repair::create`.
pub(crate) fn area_create_tiles(h: u64, tiles: &[EeHullPoint]) {
    if read_world(|w| objects::area_ref_in(w.areas(), w.towns(), h).map(|ar| ar.area.area_type)) == Some(AREA_HERD) {
        #[cfg(not(test))]
        {
            let herd_pts: Vec<crate::cp::herd::EeHerdPoint> =
                tiles.iter().map(|q| crate::cp::herd::EeHerdPoint { mX: q.x as i32, mY: q.y as i32 }).collect();
            crate::cp::herd_game::herd_create(h, &herd_pts);
            return;
        }
    }
    let points: Vec<EePoint> = tiles.iter().map(|q| EePoint { x: q.x as i32, y: q.y as i32 }).collect();
    crate::astar::world_view::write_world(|w| area_create_in(w, h, &points));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_lookup_uses_only_the_supplied_world() {
        let mut first = crate::World::new();
        let mut second = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.mSize = 2;
        map.reserve_tiles(1);
        map.reset_grid(4);
        let (index, _) = map.take_next_tile(0.0).unwrap();
        map.set_grid_slot(0, 1, Some(index));
        map.tile_mut(0, 1).unwrap().set_ai_value(-7);
        map.tile_mut(0, 1).unwrap().set_terrain_type(3);
        first.install_map(map);
        let mut terrain = [0; 4];
        let mut wood = [-1; 4];
        tile_inputs(&first, 2, &mut terrain, &mut wood);
        assert_eq!(terrain, [-1, 3, -1, -1]);
        assert_eq!(wood, [0; 4]);
        tile_inputs(&second, 2, &mut terrain, &mut []);
        assert_eq!(terrain, [-1; 4]);
        assert_eq!(ai_value(&first, 0, 1), -7);
        set_ai_value(&mut first, 0, 1, 31);
        set_ai_value(&mut second, 0, 1, 99);
        assert_eq!(ai_value(&first, 0, 1), 31);
        assert_eq!(ai_value(&second, 0, 1), 0);
        assert!(tile(&first, 1, 0).is_none());
        assert!(tile(&second, 0, 1).is_none());
    }
}
