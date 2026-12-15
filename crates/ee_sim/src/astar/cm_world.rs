//! Draw forest and area points from the physics stream in simulation order.
#![cfg(not(test))]
#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::astar::cm_io;

use ee_base::random::RandomStream;

/// `EEAIForest::RegrowTrees`: when the tile is in the forest, `count` trees (unit type 0x147) at random forest
/// tiles within `radius` of it (11 tries each, else the tile), flagged as regrowing -> whether it is in the forest.
pub fn ee_astar_forest_regrow(forest: u64, x: i32, y: i32, radius: i32, count: i32, random: &RandomStream) -> bool {
    if !cm_io::contains(forest, x, y) {
        return false;
    }
    // U2DRectangle: Set((x, y)), then Grow(radius, true)
    let (left, top) = ((x - radius).max(0), (y - radius).max(0));
    let (right, bottom) = (x + radius, y + radius);
    for _ in 0..count.max(0) {
        let mut point = (x, y);
        let mut found = false;
        let mut tries = 10;
        while tries >= 0 && !found {
            let ty = random.generate_int(top, bottom);
            let tx = random.generate_int(left, right);
            point = (tx, ty);
            found = cm_io::contains(forest, tx, ty);
            tries -= 1;
        }
        if !found {
            point = (x, y);
        }
        const TYPE_RES_EAGLE: u16 = 0x147;
        let tile = [point.0, point.1];
        let unit = crate::units::uck_dispatch::game::create_from_slot(crate::ids::ClassId::new(TYPE_RES_EAGLE), tile, 0)
            .unwrap_or_else(|| crate::units::uck_dispatch::game::create_unit(0, 0, tile, 0, false))
            as u64;
        crate::astar::world_view::write_world(|world| {
            let Some(link) = world.units().get_by_handle(unit).and_then(|u| u.unit.mComplexUnit) else { return };
            if let Some(complex) = world.units_mut().get_mut(link) {
                complex.complex.mIsRegrowing = true;
            }
        });
    }
    true
}

/// Draw from the area first. Only rectangles try the shuffled on-map fallback.
/// Both random draws happen after releasing the world.
pub(crate) fn ee_astar_area_random_point(
    area: u64,
    set: Option<ee_base::sparse::set::SparseArray>,
    on_map: bool,
    random: &RandomStream,
) -> crate::astar::hull::EeHullPoint {
    use crate::astar::cm_inline::{area_random_point, rect_candidates, rect_on_map_point};
    let first = area_random_point(set, || random.generate());
    if on_map {
        let tiles = crate::world::game_hooks::with_world(|world| rect_candidates(world, area, first));
        if let Some(p) = rect_on_map_point(tiles, |min, max| random.generate_int(min, max)) {
            return crate::astar::hull::EeHullPoint::new(p.x, p.y);
        }
    }
    first
}
