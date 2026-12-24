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

pub(crate) fn complete_path(unit: &mut crate::world::Unit) {
    unit.complex.is_path_done = true;
    unit.complex.bounded_path_tiles.clear();
}

#[derive(Debug, Eq, PartialEq)]
struct UnitPath {
    attack: bool,
    forced: bool,
}

/// Mark the request even if the queue or tile prevents accepting the path.
/// Release the unit and goal arena before any goal initialization or action callback.
fn prepare_unit_path(world: &mut crate::World, unit: UnitHandle) -> Option<UnitPath> {
    use crate::world::goal::GoalKind;
    let u = world.units().get_by_handle(unit)?;
    let on_tile = u.rts.tile.is_some();
    let queue = u.owned_goal_queue(0);
    let queued = queue.map_or(0, |q| q.len());
    let back = queue.and_then(|q| q.goals.last().copied());
    let (attack, forced) = match u.complex.goal_state.and_then(|id| world.goals_mut().get_mut(id)) {
        Some(goal) => {
            goal.b1d = true;
            let forced = goal.kind != EEUnitGoalKind::kGoalLocation
                || matches!(&goal.state,GoalKind::Location(l) if l.forced_move);
            (goal.kind == EEUnitGoalKind::kGoalAttackUnit && !goal.b1c, forced)
        }
        None => (false, true),
    };
    if !on_tile
        || queued == 0
        || (attack && queued <= 1)
        || (!attack && crate::units::goals::auto_waypoint_in(world.goals(), back?))
    {
        return None;
    }
    Some(UnitPath { attack, forced })
}

/// A PMRQ record must describe one unit generation and its current goal.
/// Snapshot these together with the waypoints under the capture read.
#[derive(Debug, PartialEq)]
pub(super) struct PathCapture {
    pub done: bool,
    pub requests: i32,
    pub bounded: u32,
    pub queued: u32,
    /// The goal's kind; -1 for none, 0 when the goal is gone.
    pub kind: i32,
    pub xy: (f32, f32),
}

pub(super) fn capture_facts_in(world: &crate::World, unit: UnitHandle) -> Option<PathCapture> {
    let u = world.units().get_by_handle(unit)?;
    let queued = u.owned_goal_queue(0).map_or(0, |queue| queue.len() as u32);
    use crate::world::goal::{Goal, GoalKind};
    let xy = match u.complex.goal_state.and_then(|id| world.goals().get(id)) {
        Some(Goal { kind: EEUnitGoalKind::kGoalLocation, state: GoalKind::Location(l), .. }) => {
            (l.location[0], l.location[1])
        }
        _ => (0.0, 0.0),
    };
    let kind = u.complex.goal_state.map_or(-1, |id| world.goals().kind(id).map_or(0, |kind| kind as i32));
    Some(PathCapture {
        done: u.complex.is_path_done,
        requests: u.complex.num_path_requests,
        bounded: u.complex.bounded_path_tiles.len() as u32,
        queued,
        kind,
        xy,
    })
}

use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable};
use crate::unit_ids::EEUnitGoalKind;
/// Sub sector `id`'s location (`GetPathSubSector(id)->GetLocation()`) in `world`.
fn sub_location_in(world: &crate::World, r: &EeAStarCmRecord, id: i32) -> Option<(i32, i32)> {
    let &handle = r.tables().tables[EeAStarCmTable::PathSubSectors as usize].get(id as u16 as usize)?;
    crate::astar::objects::inspect_sub_in(world, handle, |s, _| (s.location.x as i32, s.location.y as i32))
}

/// A request has no unit callbacks. Publish its tiles and length in the
/// same World edit as the finished graph search. If the graph was replaced
/// or is incomplete, complete the wait with no route instead of inventing
/// a waypoint at the origin.
pub(super) fn finish_request_in(
    world: &mut crate::World,
    request: PathRequestId,
    path: &[i32],
    from: Option<crate::ids::AreaHandle>,
) -> bool {
    let manager = crate::astar::world_view::search_terrain(world);
    let mut locations = Vec::with_capacity(path.len());
    for &id in path {
        let Some(tile) = manager.and_then(|r| sub_location_in(world, r, id)) else {
            crate::astar::request::set_path_in(world, request, &[], 0);
            return false;
        };
        locations.push(tile);
    }
    let start = crate::astar::objects::inspect_sub_in(world, from, |s, _| (s.location.x as i32, s.location.y as i32));
    let (tiles, length) = request_path(&locations, start);
    crate::astar::request::set_path_in(world, request, &tiles, length);
    true
}

use crate::ids::{PathRequestId, UnitHandle};
use crate::units::{goals, waypoints as wp};

/// A unit's command is fixed when accepting its graph path. A callback
/// can change the sector table or the goal queue before the next point.
pub(super) struct UnitRoute {
    unit: UnitHandle,
    command: UnitPath,
    ids: std::vec::IntoIter<i32>,
    refresh: bool,
    delivered: bool,
}

pub(super) enum RouteAction {
    Insert(goals::QueueEntry),
    Set(goals::QueueEntry),
    PrepareMove,
}

impl RouteAction {
    pub(super) fn deliver(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) {
        match self {
            Self::Insert(entry) => goals::add_goal_in(owner, unit, entry, 1, sim_world),
            Self::Set(entry) => goals::unit_set_goal_in(owner, unit, entry, true, sim_world),
            Self::PrepareMove => {
                #[cfg(not(test))]
                crate::units::cu_body::prepare_to_move_in(owner, Some(unit), sim_world);
            }
        }
    }
}

impl UnitRoute {
    pub(super) fn begin(world: &mut crate::World, unit: UnitHandle, mut path: Vec<i32>) -> Option<Self> {
        let command = prepare_unit_path(world, unit)?;
        let refresh = path.len() > 1;
        path.truncate(unit_goal_count(path.len()));
        Some(Self { unit, command, ids: path.into_iter(), refresh, delivered: false })
    }

    /// Finish the prior insertion and allocate the next goal together.
    /// The final link refresh precedes the move notification.
    pub(super) fn next(&mut self, world: &mut crate::World) -> Option<RouteAction> {
        if self.delivered && self.command.attack {
            goals::refresh_both_in(world, self.unit);
        }
        if let Some(id) = self.ids.next() {
            let manager = crate::astar::world_view::search_terrain(world);
            let tile = sub_location_in(world, manager?, id)?;
            let goal = wp::auto_waypoint_in(
                world,
                self.unit,
                wp::WaypointSource::Individual { forced: self.command.forced },
                [tile.0 as f32 + 0.5, tile.1 as f32 + 0.5, 0.0],
            );
            self.delivered = true;
            let entry = goals::QueueEntry { index: 0, goal: Some(goal) };
            return Some(if self.command.attack { RouteAction::Insert(entry) } else { RouteAction::Set(entry) });
        }
        if std::mem::take(&mut self.refresh) {
            goals::refresh_both_in(world, self.unit);
        }
        (std::mem::take(&mut self.delivered) && !self.command.attack).then_some(RouteAction::PrepareMove)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_sub_sector_finishes_the_wait_without_a_partial_route() {
        use crate::astar::{pm::RequestRecord, request};
        let mut world = crate::World::new();
        let mut manager = EeAStarCmRecord::new();
        assert_eq!(sub_location_in(&world, &manager, 0), None);
        manager.tables_mut().tables[EeAStarCmTable::PathSubSectors as usize].push(None);
        assert_eq!(sub_location_in(&world, &manager, 0), None);
        let handle = request::from_record_in(&mut world, RequestRecord::default());
        assert!(!finish_request_in(&mut world, handle, &[0], None));
        assert_eq!(request::take_completed(&mut world, handle), Some(vec![]));
    }

    #[test]
    fn accepting_a_path_marks_the_current_goal_even_when_rejected() {
        use crate::units::goals::EeUnitsGoalQueue;
        use crate::units::location::EeUnitsLocationGoal;
        use crate::world::goal::GoalKind;
        let mut world = crate::World::new();
        let original = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
        let attack = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
        let mut location = EeUnitsLocationGoal { location: [1.25, -2.5, 4.0], forced_move: true, ..Default::default() };
        world.goals_mut().set_kind_state(original, GoalKind::Location(location));
        let mut u = Box::new(crate::world::Unit::new(true));
        u.complex.goal_state = Some(original);
        let (id, handle) = world.units_mut().insert(u, false);
        assert_eq!(prepare_unit_path(&mut world, handle), None);
        assert!(world.goals().get(original).unwrap().b1d);
        let u = world.units_mut().get_mut(id).unwrap();
        u.rts.tile = Some(crate::ids::TilePos::new(0, 0));
        u.push_owned_goal_queue(Box::new(EeUnitsGoalQueue {
            unit: Some(handle),
            goals: vec![Some(original)],
            ..Default::default()
        }));
        let captured = capture_facts_in(&world, handle).unwrap();
        assert_eq!((captured.queued, captured.kind, captured.xy), (1, 1, (1.25, -2.5)));
        assert_eq!(prepare_unit_path(&mut world, handle), Some(UnitPath { attack: false, forced: true }));
        location.auto_waypoint = true;
        world.goals_mut().set_kind_state(original, GoalKind::Location(location));
        assert_eq!(prepare_unit_path(&mut world, handle), None);
        world.units_mut().get_mut(id).unwrap().complex.goal_state = Some(attack);
        assert_eq!(prepare_unit_path(&mut world, handle), None);
        world.units_mut().get_mut(id).unwrap().owned_goal_queue_mut(0).unwrap().goals.insert(0, Some(attack));
        assert_eq!(prepare_unit_path(&mut world, handle), Some(UnitPath { attack: true, forced: true }));
        let captured = capture_facts_in(&world, handle).unwrap();
        assert_eq!((captured.queued, captured.kind, captured.xy), (2, 2, (0.0, 0.0)));
        world.goals_mut().get_mut(attack).unwrap().b1c = true;
        assert_eq!(prepare_unit_path(&mut world, handle), None);
    }

    #[test]
    fn path_capture_keeps_absent_and_stale_goals_distinct() {
        let mut world = crate::World::new();
        let mut u = Box::new(crate::world::Unit::new(true));
        u.complex.is_path_done = true;
        u.complex.num_path_requests = -2;
        u.complex.bounded_path_tiles.push(Default::default());
        let (id, handle) = world.units_mut().insert(u, false);
        assert_eq!(capture_facts_in(&world, UnitHandle::fixture(1)), None);
        let facts = capture_facts_in(&world, handle).unwrap();
        assert_eq!((facts.done, facts.requests, facts.bounded, facts.kind), (true, -2, 1, -1));
        let other = crate::World::new().goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
        world.units_mut().get_mut(id).unwrap().complex.goal_state = Some(other);
        assert_eq!(capture_facts_in(&world, handle).unwrap().kind, 0);
    }

    #[test]
    fn completed_path_discards_its_bounded_tiles() {
        let mut u = crate::world::Unit::new(true);
        u.complex.is_path_done = false;
        u.complex.bounded_path_tiles.push(Default::default());
        complete_path(&mut u);
        assert!(u.complex.is_path_done);
        assert!(u.complex.bounded_path_tiles.is_empty());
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
