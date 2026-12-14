//! The path manager's host operations on a unit, its goals and a request (the paths lane's round 1; were
//! EEPathManager.cpp's host cases and `RequestUnitPaths`): a found graph path given to the unit (location goals) or
//! to the request (its tiles and length), the request count, the path-done flag, the capture's unit facts and
//! `ClampTile`. Queue changes are complete before the class receives its action notification.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

pub(super) fn tile_center((x, y): (i32, i32)) -> ee_base::math::types::Ge3DPoint {
    ee_base::math::types::Ge3DPoint { x: x as f32 + 0.5, y: y as f32 + 0.5, z: 0.0 }
}

pub(super) fn clamp(map: &crate::world::Map, tile: (i32, i32)) -> (i32, i32) {
    if map.tile(i64::from(tile.0), i64::from(tile.1)).is_some() {
        tile
    } else {
        map.terrain.closest_tile_to_point(tile_center(tile))
    }
}

/// `kGoalLocation`, `kGoalAttackUnit`
#[cfg_attr(test, allow(dead_code))]
const GOAL_LOCATION: u8 = 1;
#[cfg_attr(test, allow(dead_code))]
const GOAL_ATTACK_UNIT: u8 = 2;

/// A found graph path's request part: the tiles from the goal's end (the path's last sub sector first) and the
/// summed distance (`UMAbs` of each tile's offsets from the last, the start's offsets from it first).
pub fn request_path(locations: &[(i32, i32)], from: Option<(i32, i32)>) -> (Vec<(i32, i32)>, i32) {
    let mut tiles = Vec::new();
    let mut distance = 0i32;
    let mut last = (0, 0);
    if let Some(&l) = locations.last() {
        last = l;
        tiles.push(l);
        if let Some(f) = from {
            distance = f.0.wrapping_sub(l.0).wrapping_abs().wrapping_add(f.1.wrapping_sub(l.1).wrapping_abs());
        }
    }
    let n = locations.len() as i64;
    let mut i = n - 2;
    while i >= 0 {
        let t = locations[i as usize];
        tiles.push(t);
        distance = distance.wrapping_add(
            t.0.wrapping_sub(last.0).wrapping_abs().wrapping_add(t.1.wrapping_sub(last.1).wrapping_abs()),
        );
        i -= 1;
    }
    (tiles, distance)
}

/// How many location goals `RequestUnitPaths` gives a unit for a path of `n` sub sectors (`(long)n - 2`, none below).
pub fn unit_goal_count(n: usize) -> usize {
    (n as i64 - 2).max(0) as usize
}

fn complete_path(unit: &mut crate::world::Unit) {
    unit.complex.mIsPathDone = true;
    unit.complex.mBoundedPathTiles.clear();
}

#[cfg(not(test))]
pub use game::*;

#[cfg(not(test))]
mod game {

    use super::*;
    use crate::astar::cm::EeAStarCmTable;
    use crate::astar::pm::EePathIo;
    use crate::astar::world_view::{read_unit, unit_id_in, unit_view, write_world};
    use crate::units::waypoints as wp;
    use crate::units::{goal_obj, goals};
    use crate::world::WorldRead;

    fn token() -> WorldRead {
        // SAFETY: the manager's calls run on the simulation thread, which holds the world
        crate::astar::world_view::token()
    }

    /// Sub sector `id`'s location (`GetPathSubSector(id)->GetLocation()`).
    fn sub_location(id: i32) -> (i32, i32) {
        let r = crate::astar::world_view::cm().expect("the continent manager");
        let h = r.tables().tables[EeAStarCmTable::PathSubSectors as usize][id as u16 as usize];
        let l = crate::astar::objects::with_sub(h, |s, _| s.location).unwrap_or_default();
        (l.x as i32, l.y as i32)
    }

    fn goal_of(unit: u64) -> u64 {
        let t = token();
        unit_view(&t, unit).map_or(0, |u| u.goal_handle())
    }

    /// `EEPathManager::RequestUnitPaths(unit, request, path, from)`: the found graph path's sub sector ids `path` (the
    /// goal's first) given to the unit as location goals (before a pending attack, or replacing its goal), or to the
    /// request as tiles.
    pub fn request_unit_paths(unit: u64, request: u64, path: &[i32], from: u64) {
        if unit != 0 {
            let goal = goal_of(unit);
            let kind = if goal != 0 { goal_obj::goal_kind_at(goal as usize) } else { 0 };
            let location = goal != 0 && kind == GOAL_LOCATION;
            if goal != 0 {
                goal_obj::goal_set_b1d(goal, true);
            }
            let forced = !location || crate::units::location::get(goal).forced_move;
            let (queued, back) = wp::main_queue(unit);
            let attack = !location && goal != 0 && kind == GOAL_ATTACK_UNIT && !goal_obj::goal_b1c(goal);
            if attack {
                if queued <= 1 {
                    return;
                }
            } else {
                if queued == 0 {
                    return;
                }
                if goal_obj::goal_kind_at(back as usize) == GOAL_LOCATION
                    && crate::units::location::get(back).auto_waypoint
                {
                    return;
                }
            }
            let on_tile = read_unit(unit, |u| u.rts.mTile.is_some()).unwrap_or(false);
            if path.len() > 1 && on_tile {
                let mut set = false;
                for &id in &path[..unit_goal_count(path.len())] {
                    let tile = sub_location(id);
                    let current = goal_of(unit);
                    let arg = current != 0 && goal_obj::goal_b1c(current);
                    let g = wp::new_auto_waypoint([tile.0 as f32 + 0.5, tile.1 as f32 + 0.5, 0.0], arg, forced);
                    if !attack {
                        goals::ee_units_unit_set_goal(unit, g, true, 0);
                        set = true;
                    } else {
                        goals::add_goal(unit, 0, 1, g);
                        goals::refresh_both(unit);
                    }
                }
                goals::refresh_both(unit);
                if set {
                    wp::prepare_to_move(unit);
                }
            }
        } else if request != 0 {
            let locations: Vec<(i32, i32)> = path.iter().map(|&id| sub_location(id)).collect();
            let start = crate::astar::objects::with_sub(from, |s, _| (s.location.x as i32, s.location.y as i32));
            let (tiles, length) = request_path(&locations, start);
            crate::astar::request::set_path(request, &tiles, length);
        }
    }

    /// Count every request, including detached units and parts omitted from the history.
    pub fn count_request(unit: u64) -> i64 {
        write_world(|w| {
            let Some(id) = unit_id_in(w, unit) else {
                return 0;
            };
            let Some(u) = w.units_mut().get_mut(id) else {
                return 0;
            };
            u.complex.mNumPathRequests = u.complex.mNumPathRequests.wrapping_add(1);
            if u.complex.mIsDetachedFromAI || u.complex.mPreviousPart.is_some() {
                return 0;
            }
            let owner = u.rts.mPlayer;
            let player = w.player_by_handle(crate::units::rec::player_handle_in(w, owner));
            i64::from(player.is_none_or(|p| !p.is_human() || p.raw_id() == 0))
        })
    }

    pub fn path_done(unit: u64) {
        write_world(|w| {
            if let Some(u) = unit_id_in(w, unit).and_then(|id| w.units_mut().get_mut(id)) {
                super::complete_path(u);
            }
        })
    }

    /// `EE_PATH_UNIT_CAPTURE` (TEST ONLY): whether the goal is a location goal and its place's float bits in
    /// `io.i[1..3]`; the first goal queue's length.
    pub fn capture_facts(unit: u64, io: &mut EePathIo) -> i64 {
        let goal = goal_of(unit);
        let location = goal != 0 && goal_obj::goal_kind_at(goal as usize) == GOAL_LOCATION;
        io.i[0] = i64::from(location);
        if location {
            let at = crate::units::location::get(goal).location;
            io.i[1] = i64::from(at[0].to_bits());
            io.i[2] = i64::from(at[1].to_bits());
        }
        goals::queue_len(unit, 0).unwrap_or_default() as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completed_path_discards_its_bounded_tiles() {
        let mut u = crate::world::Unit::new(true);
        u.complex.mIsPathDone = false;
        u.complex.mBoundedPathTiles.push(Default::default());
        complete_path(&mut u);
        assert!(u.complex.mIsPathDone);
        assert!(u.complex.mBoundedPathTiles.is_empty());
    }

    #[test]
    fn the_request_path_is_last_first_with_the_distances_from_the_last() {
        // the ids' locations, the goal's first: the path runs from the last back to the first
        let l = [(10, 10), (7, 9), (3, 2)];
        let (tiles, d) = request_path(&l, Some((1, 1)));
        assert_eq!(tiles, vec![(3, 2), (7, 9), (10, 10)]);
        // |1-3|+|1-2| = 3, then each from the last (3, 2): (4 + 7) + (7 + 8)
        assert_eq!(d, 3 + 11 + 15);
        let (tiles, d) = request_path(&l, None);
        assert_eq!((tiles.len(), d), (3, 26));
        assert_eq!(request_path(&[], Some((5, 5))), (vec![], 0));
        assert_eq!(request_path(&[(4, 4)], Some((5, 6))), (vec![(4, 4)], 3));
    }

    #[test]
    fn a_unit_gets_a_goal_per_sub_sector_but_the_last_two() {
        assert_eq!(unit_goal_count(0), 0);
        assert_eq!(unit_goal_count(1), 0);
        assert_eq!(unit_goal_count(2), 0);
        assert_eq!(unit_goal_count(5), 3);
    }
}
