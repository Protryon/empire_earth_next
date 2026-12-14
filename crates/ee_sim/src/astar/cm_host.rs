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
    objects::with_area(h, |a, tiles| {
        crate::astar::area_ops::hull_contains(a, EeHullPoint::new(x, y)) && tiles.set.contains(EePoint { x, y })
    })
    .unwrap_or(false)
}

/// The influence table's region size (`gWorld.mInfluenceTable->mRegionSize`, 0 without one).
fn region_size() -> i32 {
    crate::astar::modifier_obj::influence_region_size() as i32
}

/// `EEAIArea::AreaCreate(tiles)`: the tile set made of them, the hull and bounds rebuilt (`UpdateHull`).
pub fn area_create_safe(h: u64, points: &[EePoint]) {
    let region = region_size();
    objects::with_area(h, |a, tiles| {
        tiles.set.create(points);
        crate::astar::area_ops::update_hull_captured(a, tiles, region);
    });
}

/// `EEAIArea::AreaCreate(tiles)`: the tile set made of them, the hull and bounds rebuilt (`UpdateHull`).
pub fn area_create(h: u64, points: &[EePoint]) {
    area_create_safe(h, points);
}

/// `EEAIArea::UpdateHull()`: the hull from the tiles' extreme edge points, the bounds in the world's influence
/// table's regions (HULL 1).
pub fn update_hull(h: u64) {
    let region = region_size();
    objects::with_area(h, |a, tiles| {
        crate::astar::area_ops::update_hull_captured(a, tiles, region);
    });
}

/// `EEAIArea::AreaCreate(tiles)` for the C++ (`EEAIArea::Create` of every kind but a herd).
pub fn ee_astar_area_create_of(h: u64, points: &[EeHullPoint]) {
    let points: Vec<EePoint> = points.iter().map(|q| EePoint { x: q.x as i32, y: q.y as i32 }).collect();
    area_create_safe(h, &points);
}

/// `EEAIArea::RemoveTile(tile)` of the kind (a forest's count of the tile's wood kind drops).
pub fn remove_tile(h: u64, x: i32, y: i32) -> bool {
    let Some((removed, is_forest)) = objects::with_area(h, |a, tiles| {
        let removed = crate::astar::area_ops::remove_tile_captured(a, tiles, EeHullPoint::new(x, y));
        (removed, a.area_type == AREA_FOREST)
    }) else {
        return false;
    };
    if removed && is_forest {
        let kind = read_world(|world| crate::astar::world_view::tile_resource_kind_in(world, tile(world, x, y)));
        objects::with_forest(h, |f| f.remove_resource(kind));
    }
    removed
}

/// `EEAIGetTileKind(tile)`.
pub fn tile_kind(x: i32, y: i32) -> i32 {
    let Some((terrain, flag, units)) = read_world(|world| {
        let tl = tile(world, x, y)?;
        Some((tl.terrain_type() as i32, tl.ai_value() as i32, crate::astar::cm_passes::tile_units_in(world, &tl)))
    }) else {
        return 0;
    };
    let r = crate::astar::world_view::cm().expect("the continent manager");
    let c = r.continent_at(x, y);
    let category = objects::with_continent(c, |rec| rec.category).unwrap_or(0);
    crate::astar::tile_kind::tile_kind(category, terrain, flag, &units)
}

/// The tile's wall ID, or -1 off the map.
pub fn wall_id(x: i32, y: i32) -> i32 {
    read_world(|world| {
        tile(world, x, y)
            .map_or(-1, |tl| crate::astar::tile_kind::tile_wall_id(&crate::astar::cm_passes::tile_units_in(world, &tl)))
    })
}

/// Ten per wood unit on the tile.
pub fn resource_weight(x: i32, y: i32) -> i64 {
    read_world(|world| {
        tile(world, x, y).map_or(0, |tl| {
            10 * tl
                .units_in(world)
                .flatten()
                .filter(|u| {
                    u.class_in(world).is_some_and(|c| c.unit_class().fields.mResourceType as i64 == RESOURCE_WOOD)
                })
                .count() as i64
        })
    })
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
    if crate::astar::objects::with_area(h, |ar, _| ar.area_type) == Some(AREA_HERD) {
        #[cfg(not(test))]
        {
            let herd_pts: Vec<crate::cp::herd::EeHerdPoint> =
                tiles.iter().map(|q| crate::cp::herd::EeHerdPoint { mX: q.x as i32, mY: q.y as i32 }).collect();
            crate::cp::herd_game::herd_create(h, &herd_pts);
            return;
        }
    }
    let points: Vec<EePoint> = tiles.iter().map(|q| EePoint { x: q.x as i32, y: q.y as i32 }).collect();
    area_create(h, &points);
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
        first.install_map(map);
        assert_eq!(ai_value(&first, 0, 1), -7);
        set_ai_value(&mut first, 0, 1, 31);
        set_ai_value(&mut second, 0, 1, 99);
        assert_eq!(ai_value(&first, 0, 1), 31);
        assert_eq!(ai_value(&second, 0, 1), 0);
        assert!(tile(&first, 1, 0).is_none());
        assert!(tile(&second, 0, 1).is_none());
    }
}
