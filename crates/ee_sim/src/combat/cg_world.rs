//! Combat geometry, visibility and mobile target positions.
use crate::units::uu_tiles::Tile;

fn combine_rings(origin: [f32; 3], inner: Vec<Tile>, mut outer: Vec<Tile>) -> Vec<Tile> {
    // Equal distances depend on the original outer-before-inner input order.
    outer.extend(inner);
    let distance = |tile: &Tile| crate::units::uu::distance_squared_to_tile(origin, *tile);
    crate::units::msvc_sort::sort_by(&mut outer, |a, b| distance(a) < distance(b));
    outer
}

#[cfg(not(test))]
pub(super) use game::*;
#[cfg(not(test))]
mod game {
    use super::combine_rings;
    use crate::combat::world::Obstruction;
    use crate::combat::world_views::{read_unit, read_world};
    use crate::world::view::{TileView, UnitView};
    use ee_base::math::types::Ge3DPoint;

    pub(crate) fn obstruction(unit: u64, target: u64) -> Option<Obstruction> {
        let (mut blocker, mut x, mut y) = (0, 0, 0);
        if crate::units::uu_line::game::ee_units_lf_line_blocked(unit, target, &mut blocker, &mut x, &mut y) == 0 {
            return None;
        }
        Some(if blocker == 0 { Obstruction::Terrain([x, y]) } else { Obstruction::Unit(blocker) })
    }
    pub(crate) fn path_start(unit: u64) -> Ge3DPoint {
        let [x, y, z] = read_unit(unit, |u| u.waypoints.as_deref()?.path_start().map(|(point, _)| point))
            .flatten()
            .unwrap_or_default();
        Ge3DPoint { x, y, z }
    }
    pub(crate) fn wall_spot(unit: u64, target: u64, point: &mut Ge3DPoint) -> bool {
        let mut p = [point.x, point.y, point.z];
        let found = crate::units::uu_ffi::wall_spot(unit, target, &mut p);
        *point = Ge3DPoint::new(p[0], p[1], p[2]);
        found
    }
    pub(crate) fn firing_ring(origin: [f32; 3], unit: u64, target: u64, range: i32, point: &mut Ge3DPoint) -> bool {
        let ((x, y), size) = read_world(|w| {
            let u = UnitView::from_world_handle(w, target)?;
            Some((u.tile_xy(), u.class_in(w).map_or(0, |k| k.tile_size())))
        })
        .unwrap_or_default();
        let ring = |r| crate::units::uu_ffi::sorted_ring_tiles(origin, x as i32, y as i32, size as i32, r, 0);
        let tiles = combine_rings(origin, ring(range), ring(range.wrapping_add(1)));
        let mut p = [point.x, point.y, point.z];
        let found = crate::units::uu_ffi::pick_tile_near(&tiles, unit, target, false, &mut p);
        *point = Ge3DPoint::new(p[0], p[1], p[2]);
        found
    }
    pub(crate) fn sees_tile(player: u64, [x, y]: [i32; 2], explored: bool) -> bool {
        let tile = crate::units::cu_view::map_tile(i64::from(x), i64::from(y)) as u64;
        if tile == 0 {
            return false;
        }
        if explored {
            return crate::units::cu_view::tile_seen(tile, player, 1);
        }
        read_world(|w| {
            let id = w.player_by_handle(player).map_or(0, |p| p.rts.mPlayerID as usize);
            TileView::from_world_handle(w, tile).is_some_and(|k| k.visibility(id) > 1)
        })
    }
    pub(crate) fn hit_position(target: u64) -> Ge3DPoint {
        let [x, y, z] = read_world(|w| {
            let u = UnitView::from_world_handle(w, target)?;
            if u.is_complex() {
                return Some(u.location_in(w));
            }
            let (x, y) = u.tile_xy();
            Some(crate::units::unit_geom::tile_position(x, y, u.tile_in(w).map_or(0., |t| t.height())))
        })
        .unwrap_or_default();
        Ge3DPoint { x, y, z }
    }
}

#[test]
fn firing_ring_joins_the_rings_and_sorts_by_distance() {
    let tiles = combine_rings([10., 10., 0.], vec![[20, 20], [11, 10]], vec![[30, 30], [10, 12]]);
    assert_eq!(tiles, [[11, 10], [10, 12], [20, 20], [30, 30]]);
}
