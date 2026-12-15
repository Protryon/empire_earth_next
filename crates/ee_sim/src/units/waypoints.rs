//! A complex unit owns its waypoint deque and distance totals. Path changes update
//! the main goal queue before handing control to the movement action.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

#[cfg(not(test))]
use crate::units::rust_goal::GoalAction;
use std::collections::VecDeque;

use ee_base::math::um;

/// One waypoint (`EEComplexUnitWaypoint`, 20 bytes).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsWaypoint {
    /// `mLocation`
    pub location: [f32; 3],
    /// `mDistance`: the path's length up to this waypoint
    pub distance: f32,
    /// `mStartDistance`: the path's length up to the waypoint before
    pub start_distance: f32,
}

/// The deque (`std::deque<EEComplexUnitWaypoint>` until this round).
#[derive(Clone, Debug, Default)]
pub struct EeUnitsWaypoints {
    list: VecDeque<EeUnitsWaypoint>,
}

/// `kGoalHealUnit`; `kMovementSea`; `kPathSpeedScale` (0x446dbc)
#[cfg_attr(test, allow(dead_code))]
const GOAL_HEAL_UNIT: u8 = 15;
#[cfg_attr(test, allow(dead_code))]
const MOVEMENT_SEA: u8 = 4;
const PATH_SPEED_SCALE: f32 = 5.0;

/// `UMCeil`: rounds to nearest, then up when that went down.
pub fn um_ceil(v: f32) -> i32 {
    let r = um::lrintf(v);
    if (r as f32) < v {
        r.wrapping_add(1)
    } else {
        r
    }
}

/// `ShouldMoveToNextAutoWaypoint`'s waypoint limit for a far path: two region sizes, a sea unit's one (scaled by
/// its formation rank when it has one).
pub fn auto_waypoint_limit(sea: bool, region_size: i32, formation_rank: i32) -> i32 {
    if !sea {
        return region_size.wrapping_mul(2);
    }
    if formation_rank != 0 {
        um_ceil(formation_rank as f32 / PATH_SPEED_SCALE * region_size as f32)
    } else {
        region_size
    }
}

/// `SetGroupPathGoals`' skip of the path's first points near the start sector: `near(i)` whether point `i`'s
/// sector's centre is within one of the start's (at most three skipped); the points kept.
pub fn skip_near_start(path: &[[f32; 3]], near: &mut dyn FnMut(usize) -> bool) -> Vec<[f32; 3]> {
    let mut out = Vec::with_capacity(path.len());
    let mut skip = true;
    let mut skipped = 0;
    for (i, p) in path.iter().enumerate() {
        if skip {
            if skipped >= 3 {
                skip = false;
            } else if near(i) {
                skipped += 1;
            } else {
                skip = false;
            }
        }
        if !skip {
            out.push(*p);
        }
    }
    out
}

impl EeUnitsWaypoints {
    pub fn len(&self) -> usize {
        self.list.len()
    }
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
    pub fn get(&self, i: usize) -> Option<&EeUnitsWaypoint> {
        self.list.get(i)
    }
    pub fn front(&self) -> Option<&EeUnitsWaypoint> {
        self.list.front()
    }
    pub fn back(&self) -> Option<&EeUnitsWaypoint> {
        self.list.back()
    }
    pub fn push_back(&mut self, w: EeUnitsWaypoint) {
        self.list.push_back(w);
    }
    pub fn pop_front(&mut self) -> Option<EeUnitsWaypoint> {
        self.list.pop_front()
    }
    pub fn pop_back(&mut self) -> Option<EeUnitsWaypoint> {
        self.list.pop_back()
    }
    pub fn clear(&mut self) {
        self.list.clear();
    }
    pub fn locations(&self) -> Vec<[f32; 3]> {
        self.list.iter().map(|w| w.location).collect()
    }

    /// `AddWaypoint`'s element: the step from the last waypoint (or `from`, the unit's location, for the first),
    /// its length summed in the original's order.
    pub fn add(&mut self, at: [f32; 3], from: [f32; 3]) {
        let (start, origin) = match self.list.back() {
            Some(last) => (last.distance, last.location),
            None => (0.0, from),
        };
        let (dx, dy, dz) = (at[0] - origin[0], at[1] - origin[1], at[2] - origin[2]);
        let step = (dx * dx + dy * dy + dz * dz).sqrt();
        let distance = if self.list.is_empty() { step } else { start + step };
        self.list.push_back(EeUnitsWaypoint { location: at, distance, start_distance: start });
    }

    /// `GetPathStart`: the first waypoint and the remaining length.
    pub fn path_start(&self) -> Option<([f32; 3], f32)> {
        let first = self.list.front()?;
        let last = self.list.back()?;
        Some((first.location, last.distance - first.start_distance))
    }

    /// `GetSecondWaypoint`
    pub fn second(&self) -> Option<[f32; 3]> {
        self.list.get(1).map(|w| w.location)
    }
}

impl std::ops::Index<usize> for EeUnitsWaypoints {
    type Output = EeUnitsWaypoint;

    fn index(&self, i: usize) -> &EeUnitsWaypoint {
        &self.list[i]
    }
}

/// `SnapLastWaypoint`'s goal kinds: location, attack unit, build/repair, 6, load transport, load garrison.
pub fn snaps_to_goal(kind: u8) -> bool {
    !(kind == 0 || (kind > 2 && kind != 4 && (kind <= 5 || (kind > 7 && kind != 12))))
}

/// `TakePath`'s first index skipped from the end: 2 when the path's last point is on the unit's tile.
pub fn take_path_skip(tile: (i64, i64), path: &[[f32; 3]]) -> usize {
    match path.last() {
        Some(p) if path.len() > 1 && tile.0 == um::floor(p[0]) as i64 && tile.1 == um::floor(p[1]) as i64 => 2,
        _ => 1,
    }
}

/// The naval citizens' and priests' `AdjustPath`: when smoothing, every `step`-th point and both ends.
pub fn thin_path(path: &[[f32; 3]], step: i32) -> Vec<[f32; 3]> {
    let n = path.len() as i32;
    (0..n).filter(|&i| i == n - 1 || i == 0 || i % step == 0).map(|i| path[i as usize]).collect()
}

/// `EEPathManager::MergeWaypoints`: when one of the waypoints (last first) lies on a tile of `path`, the waypoints
/// after it appended.
pub fn merge(path: &mut Vec<[f32; 3]>, waypoints: &[[f32; 3]]) {
    let pts: Vec<crate::astar::path_splice::EePathPoint> =
        path.iter().map(|p| crate::astar::path_splice::EePathPoint { x: p[0], y: p[1], z: p[2] }).collect();
    let wps: Vec<crate::astar::path_splice::EePathPoint> =
        waypoints.iter().map(|p| crate::astar::path_splice::EePathPoint { x: p[0], y: p[1], z: p[2] }).collect();
    if let Some(found) = crate::astar::path_splice::merge_waypoints(&pts, &wps) {
        path.extend_from_slice(&waypoints[found + 1..]);
    }
}

enum PathRemoval {
    Next,
    All,
}

/// Removing a waypoint resets collision resolution even for a missing path.
fn take_waypoints(unit: &mut crate::world::Unit, removal: PathRemoval) -> bool {
    unit.complex.mCollisionResolutionCount = 0.;
    let Some(list) = unit.waypoints.as_deref_mut() else {
        return false;
    };
    match removal {
        PathRemoval::Next => list.pop_front().is_some(),
        PathRemoval::All => {
            list.clear();
            true
        }
    }
}

/// A path adjustment finishes before its points are appended. No callbacks
/// run between points, so distance accumulation uses one origin and one map.
enum PathEdit<'a> {
    Add { at: [f32; 3], snap: bool },
    AppendReversed(&'a [[f32; 3]]),
    SnapLast([f32; 3]),
    Remove(PathRemoval),
    ClearCollision { require_arrival: bool },
}

impl PathEdit<'_> {
    fn apply(self, unit: &mut crate::world::Unit, border: Option<(i32, i32, i32)>) -> bool {
        let m = &unit.physical_model.location.m;
        let from = [m[0][3], m[1][3], m[2][3]];
        let append = |list: &mut EeUnitsWaypoints, at: [f32; 3], snap: bool| {
            if !snap {
                if let Some((a, b, c)) = border {
                    let (x, y) = (um::floor(at[0]), um::floor(at[1]));
                    if x + y == a || y - x == c || x + y == b || x - y == c {
                        return;
                    }
                }
            }
            list.add(at, from);
        };
        match self {
            Self::Remove(removal) => return take_waypoints(unit, removal),
            Self::ClearCollision { require_arrival } => {
                if require_arrival && !unit.complex.mHasArrived {
                    return false;
                }
                unit.complex.mCollisionState = 0;
            }
            Self::Add { at, snap } => {
                if let Some(list) = unit.waypoints.as_deref_mut() {
                    append(list, at, snap);
                }
            }
            Self::AppendReversed(points) => {
                if let Some(list) = unit.waypoints.as_deref_mut() {
                    for &point in points.iter().rev() {
                        append(list, point, false);
                    }
                }
            }
            Self::SnapLast(at) => {
                let Some(list) = unit.waypoints.as_deref_mut() else { return false };
                let Some(last) = list.back() else { return false };
                if um::floor(last.location[0]) == um::floor(at[0]) && um::floor(last.location[1]) == um::floor(at[1]) {
                    // The original pops before testing the replacement against the map edge.
                    list.pop_back();
                    append(list, at, false);
                }
            }
        }
        true
    }
}

#[cfg(not(test))]
pub use game::*;

/// Scan the contiguous on-map part of the path. Stop at the first point
/// needing a closest-tile callback, which must run outside the map borrow.
fn scan_tiles(points: &[[f32; 3]], index: &mut usize, target: (i64, i64), on_map: impl Fn(i64, i64) -> bool) -> bool {
    while let Some(point) = points.get(*index) {
        let tile = (i64::from(um::floor(point[0])), i64::from(um::floor(point[1])));
        if !on_map(tile.0, tile.1) {
            break;
        }
        if tile == target {
            return true;
        }
        *index += 1;
    }
    false
}

#[derive(Clone, Copy)]
pub(crate) enum WaypointSource {
    Group(Option<u64>),
    Individual { forced: bool },
}

/// Each inserted goal may change the unit's current command. Resolve its
/// argument afresh. Group paths recheck the original goal on each insertion,
/// while individual paths retain the flag from the start of the request.
fn waypoint_flags(world: &crate::World, unit: u64, source: WaypointSource) -> (bool, bool) {
    let goals = world.goals();
    let arg = world
        .units()
        .get_by_handle(unit)
        .and_then(|u| u.complex.mGoalState)
        .and_then(|id| goals.get(id))
        .is_some_and(|g| g.b1c);
    let forced = match source {
        WaypointSource::Individual { forced } => forced,
        WaypointSource::Group(original) => matches!(
            original.and_then(|g| goals.kind_state(g)),
            Some(crate::world::goal::GoalKind::Location(l)) if l.forced_move
        ),
    };
    (arg, forced)
}

#[cfg(not(test))]
mod game {
    use super::*;
    use crate::astar::pm::{self, PathCall};
    use crate::units::goal_obj;
    use crate::units::kinds::*;
    use crate::units::rec::{self, unit_view};
    use crate::units::rust_goal::EeUnitsGoalIo;
    use crate::world::{WorldRead, WorldView};

    fn read<R>(f: impl FnOnce(&WorldRead) -> R) -> R {
        crate::units::uu_host::read(f)
    }

    /// Starting the action may change the unit's class. Resolve it afterwards.
    pub(crate) fn prepare_to_move(unit: u64) {
        crate::units::uai_fwd_view::start_action(unit, crate::units::location::ACTION_PREPARE_TO_MOVE);
        let class = crate::units::rec::unit_class_handle(unit);
        crate::units::uck_kinds::game::action_changed(class, unit);
    }

    /// Capture both facts while holding the queue. No goal callback may run inside that borrow.
    pub(crate) fn main_queue(unit: u64) -> (usize, u64) {
        crate::units::goals::with_queue(unit, 0, |q| (q.len(), q.goal(q.len().wrapping_sub(1)).unwrap_or(0)))
            .unwrap_or_default()
    }

    /// `EEComplexUnit::RefreshPath`: the unit's pending group path completed (`CompleteAutoPath` of its active
    /// group's request for it, while not done) and, with at most two waypoints left, its own (`CompletePath`).
    pub fn refresh_path(unit: u64) {
        let (pending, count) = crate::units::host_fwd::with_world_unit(unit, |world, u| {
            let path = u
                .complex
                .mActiveGroup
                .and_then(|id| world.groups().get(id))
                .map_or(0, |group| crate::units::group_obj::path_for_member(group, u.rts.mUnitID));
            let pending = crate::ids::PathRequestId::from_raw(path)
                .filter(|&id| world.path_requests.get(id).is_some_and(|request| !request.r.done));
            (pending, u.waypoints.as_deref().map_or(0, EeUnitsWaypoints::len))
        })
        .unwrap_or_default();
        let count = if let Some(request) = pending {
            let path = request.to_raw();
            pm::call(PathCall::CompleteAutoPath { request: path });
            // Completion can replace or clear the path.
            with_list(unit, |l| l.len()).unwrap_or(0)
        } else {
            count
        };
        if count <= 2 {
            pm::call(PathCall::CompletePath { unit });
        }
    }

    /// `gPathManager.IsPathDone(unit)`, `HasAutoPath(unit)`, `CancelPaths(unit, true)`
    pub fn is_path_done(unit: u64) -> bool {
        pm::call(PathCall::IsPathDone { unit }).flag()
    }
    pub fn has_auto_path(unit: u64) -> bool {
        pm::call(PathCall::HasAutoPath { unit }).flag()
    }
    pub fn cancel_paths(unit: u64) {
        pm::call(PathCall::CancelPaths { unit, auto_paths: true });
    }

    /// The path sector at a tile (`GetPathSector`: 0 off the map) and its centre.
    fn sector_at(x: i64, y: i64) -> u64 {
        let Some(r) = crate::astar::world_view::cm() else { return 0 };
        match r.sector_index(x as i32, y as i32) {
            Some(i) => {
                r.tables().tables[crate::astar::cm::EeAStarCmTable::PathSectors as usize].get(i).copied().unwrap_or(0)
            }
            None => 0,
        }
    }
    fn sector_center(h: u64) -> (i64, i64) {
        crate::astar::objects::with_sector(h, |s| (s.center.x as i64, s.center.y as i64)).unwrap_or((0, 0))
    }
    fn distance_squared(a: (i64, i64), b: (i64, i64)) -> i64 {
        let (dx, dy) = ((a.0 - b.0) as i32, (a.1 - b.1) as i32);
        i64::from(dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)))
    }

    /// `ShouldMoveToNextAutoWaypoint()`.
    pub fn next_auto(unit: u64) -> bool {
        let Some(queued) = crate::units::host_fwd::with_world_unit(unit, |world, u| {
            let goal = u.complex.mGoalState?;
            crate::units::goals::auto_waypoint_in(world.goals(), goal.to_raw())
                .then(|| u.owned_goal_queue(0).map(|q| q.len()))
        })
        .flatten() else {
            return false;
        };
        if queued.unwrap_or_default() <= 1 || !is_path_done(unit) || has_auto_path(unit) {
            return false;
        }
        // The archived region size can differ from the live influence map.
        let region_size = crate::astar::world_view::cm().map_or(5, |cm| cm.archive_region_size());
        let Some((n, back)) = with_list(unit, |l| (l.len() as i32, l.back().map(|w| w.location))) else {
            return false;
        };
        let result = n <= region_size;
        if result || n <= 0 {
            return result;
        }
        let back = back.expect("a waypoint");
        read(|t| {
            let Some(u) = unit_view(t, unit) else { return false };
            let (tx, ty) = u.tile_xy();
            let from = sector_at(tx, ty);
            if from == 0 {
                return false;
            }
            let to = sector_at(i64::from(um::floor(back[0])), i64::from(um::floor(back[1])));
            if to == 0 {
                return false;
            }
            let sea = u.class().is_some_and(|c| c.unit_class().fields.mDomains & MOVEMENT_SEA != 0);
            let rank = u.complex_fields().mFormationRank as i32;
            let limit = auto_waypoint_limit(sea, region_size, rank);
            n <= limit && distance_squared(sector_center(from), sector_center(to)) < 2
        })
    }

    /// Waypoint trigger checks may refresh the route before inspecting it.
    pub fn waypoint_step(unit: u64, check: crate::units::cls_condition::WaypointCheck) -> bool {
        use crate::units::cls_condition::WaypointCheck;
        let len = || with_list(unit, |l| l.len()).unwrap_or(0);
        let flag = match check {
            WaypointCheck::Empty => {
                let mut f = len() == 0;
                if f && (!has_auto_path(unit) || !is_path_done(unit)) {
                    refresh_path(unit);
                    f = len() == 0;
                }
                f
            }
            WaypointCheck::Next => {
                let count = len();
                if count == 0 {
                    refresh_path(unit);
                    return len() > 0;
                }
                if count == 1 {
                    refresh_path(unit);
                }
                return true;
            }
            WaypointCheck::Arrived => true,
            WaypointCheck::Last => return len() == 1 && is_path_done(unit),
        };
        if !flag {
            return false;
        }
        edit_path(unit, PathEdit::ClearCollision { require_arrival: check == WaypointCheck::Arrived })
    }

    /// `FindWaypointAtTile(x, y)`: the first waypoint on the tile (an off-map one at its closest tile).
    pub fn at_tile(unit: u64, x: i64, y: i64) -> Option<usize> {
        let points = with_list(unit, |l| l.locations())?;
        let mut i = 0;
        while i < points.len() {
            if crate::units::rec::MapSource::Active(0)
                .read(|map| scan_tiles(&points, &mut i, (x, y), |tx, ty| map.tile(tx, ty).is_some()))
                .unwrap_or(false)
            {
                return Some(i);
            }
            let point = *points.get(i)?;
            let (_, qx, qy) = crate::terrain::ground::closest_tile(point);
            if (i64::from(qx), i64::from(qy)) == (x, y) {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    /// The landing aircraft's path check: a next waypoint it cannot reach (unless
    /// an empty paratrooper bomber's) is replaced by its landing point.
    pub fn fly_check_path(unit: u64) {
        let Some((next, _)) = with_list(unit, |l| l.path_start()).flatten() else { return };
        let Some(ok) = read(|t| {
            let u = unit_view(t, unit)?;
            let bomber = u.class().is_some_and(|c| c.unit_class().fields.mIsParatrooperBomber);
            Some(!bomber || u.cargo_len() != 0)
        }) else {
            return;
        };
        if ok && !crate::units::uu_host::can_get_to(unit, next[0] as i32, next[1] as i32) {
            drop_path_safe(unit);
            let mut target = next;
            // SAFETY: a live unit, three floats
            crate::units::landing::ee_units_find_landing_point(unit, &mut target);
            add(unit, target, false);
        }
    }

    fn goal_call(stmt: GoalAction, goal: u64, unit: u64, io: Option<&mut EeUnitsGoalIo>) {
        match io {
            Some(io) => {
                goal_obj::invoke_io(goal, stmt, (unit, 0), io);
            }
            None => {
                goal_obj::invoke(goal, stmt, (unit, 0));
            }
        }
    }

    /// `EEUGRust::NewLocation(at, arg, forced, false, 0, true, 0)`: an auto-waypoint location goal.
    pub(crate) fn new_auto_waypoint(unit: u64, source: WaypointSource, at: [f32; 3]) -> u64 {
        use crate::units::location::GOAL_LOCATION;
        let (goal, forced) = goal_obj::allocate(|world| {
            let (arg, forced) = waypoint_flags(world, unit, source);
            Some((GOAL_LOCATION, arg, forced))
        })
        .expect("waypoints need no target");
        let mut io = EeUnitsGoalIo::default();
        io.i[0] = i64::from(forced);
        io.i[2] = 1;
        io.f[..3].copy_from_slice(&at);
        goal_obj::initialize(goal, GOAL_LOCATION, GoalAction::NewLocation, (0, 0), &mut io);
        goal
    }

    fn goal_kind(g: u64) -> u8 {
        if g == 0 {
            0
        } else {
            goal_obj::goal_kind_at(g as usize)
        }
    }

    fn goal_of(unit: u64) -> u64 {
        read(|t| unit_view(t, unit).map_or(0, |u| u.goal_handle()))
    }

    fn finish(unit: u64) {
        crate::units::goals::refresh_both(unit);
    }

    /// `SetGroupPathGoals(path)`: a group path given to the unit as auto-waypoint location goals (replacing its
    /// location goal, or after its pending attack), its first points near its start sector skipped, the unit set
    /// moving.
    pub fn group_path_goals(unit: u64, path: &[[f32; 3]]) {
        use crate::units::location::GOAL_LOCATION;
        let goal = goal_of(unit);
        let kind = goal_kind(goal);
        let attack = kind == 2;
        let has_location = kind == GOAL_LOCATION || kind == GOAL_HEAL_UNIT;
        let location = kind == GOAL_LOCATION;
        let (alive, start, command) = read(|t| {
            let u = unit_view(t, unit).expect("a live unit");
            let (tx, ty) = u.tile_xy();
            let alive = u.hit_points() >= 1 && !u.complex_fields().mIsDisabled && u.tile().is_some();
            (alive, sector_at(tx, ty), u.command_type())
        });
        let mut keep_attack = false;
        let mut replaced = false;
        if !alive {
            return finish(unit);
        }
        if !has_location {
            if !attack {
                if command != crate::units::location::ACTION_IDLE as u32 {
                    return finish(unit);
                }
            } else if !goal_obj::goal_b1c(goal) {
                keep_attack = true;
                if crate::units::goals::queue_len(unit, 0).unwrap_or_default() < 2 {
                    return finish(unit);
                }
            }
        } else if location {
            crate::units::goal_calls::set_group_path_state(goal, 3);
        }
        if !keep_attack {
            let (queued, back) = main_queue(unit);
            if queued == 0 {
                return finish(unit);
            }

            if goal_kind(back) == GOAL_LOCATION && crate::units::location::get(back).auto_waypoint {
                return finish(unit);
            }
        }
        if path.len() >= 2 {
            let kept = skip_near_start(path, &mut |i| {
                let s = sector_at(i64::from(um::floor(path[i][0])), i64::from(um::floor(path[i][1])));
                distance_squared(sector_center(start), sector_center(s)) < 2
            });
            for p in kept.iter().rev() {
                let g = new_auto_waypoint(unit, WaypointSource::Group(location.then_some(goal)), *p);
                if !keep_attack {
                    crate::units::goals::ee_units_unit_set_goal(unit, g, true, 0);
                    replaced = true;
                } else {
                    crate::units::goals::add_goal(unit, 0, 1, g);
                }
            }
        }
        crate::units::goals::refresh_both(unit);
        if !replaced {
            let current = goal_of(unit);
            let k = goal_kind(current);
            if !(k == GOAL_LOCATION || k == GOAL_HEAL_UNIT) {
                return finish(unit);
            }
            let at = crate::units::goal_calls::ee_units_goal_location_point_any(current);
            let (x, y) = (i64::from(um::floor(at.x)), i64::from(um::floor(at.y)));
            let tile = read(|t| unit_view(t, unit).map_or((0, 0), |u| u.tile_xy()));
            if tile == (x, y) {
                return finish(unit);
            }
            if let Some(b) = with_list(unit, |l| l.back().copied()).flatten() {
                if i64::from(um::floor(b.location[0])) == x && i64::from(um::floor(b.location[1])) == y {
                    return finish(unit);
                }
            }
            if k == GOAL_LOCATION {
                crate::units::goal_calls::set_group_path_state(current, 4);
            }
        }
        prepare_to_move(unit);
        finish(unit);
    }

    /// External callers only inspect the deque. The mutable path lives in the unit.
    pub(crate) fn with_list<R>(unit: u64, f: impl FnOnce(&EeUnitsWaypoints) -> R) -> Option<R> {
        rec::with_unit(unit, |u| u.waypoints.as_deref().map(f)).flatten()
    }

    fn edit_path(unit: u64, edit: PathEdit<'_>) -> bool {
        crate::world::game_hooks::with_world_mut(|world| {
            // The published map may differ from a newly allocated editor map.
            let border = match edit {
                PathEdit::Add { snap: false, .. } | PathEdit::AppendReversed(_) | PathEdit::SnapLast(_) => {
                    WorldView::from_world(world).and_then(|view| view.map()).map(|map| {
                        let f = &map.as_map().rts;
                        (f.mL195608, f.mL19560C, f.mL195610)
                    })
                }
                _ => None,
            };
            let Some(u) = rec::unit_mut_in(world, unit) else {
                return matches!(edit, PathEdit::ClearCollision { require_arrival: false });
            };
            edit.apply(u, border)
        })
    }

    /// `AddWaypoint(at, snap)`: off-map points are refused unless snapped (the snap's closest tile is not read).
    pub fn add(unit: u64, at: [f32; 3], snap: bool) {
        edit_path(unit, PathEdit::Add { at, snap });
    }

    /// Remove the front waypoint if present. An empty path still resets collision recovery.
    pub fn advance_waypoint(unit: u64) -> bool {
        edit_path(unit, PathEdit::Remove(PathRemoval::Next))
    }

    pub(crate) fn drop_path_safe(unit: u64) {
        edit_path(unit, PathEdit::Remove(PathRemoval::All));
    }

    /// `DropPath()`
    pub fn drop_path(unit: u64) {
        drop_path_safe(unit);
    }

    /// `SnapLastWaypoint()`: the last waypoint re-added at the goal's location when both share a tile.
    pub fn snap_last(unit: u64) {
        let Some((goal, kind)) = read(|t| {
            let u = unit_view(t, unit)?;
            let goal = u.goal_handle();
            if goal == 0 {
                return None;
            }
            let (kind, _) = u.goal()?;
            Some((goal, kind))
        }) else {
            return;
        };
        if with_list(unit, |l| l.is_empty()).unwrap_or(true) || !snaps_to_goal(kind) {
            return;
        }
        let mut io = EeUnitsGoalIo::default();
        goal_call(GoalAction::Location, goal, 0, Some(&mut io));
        let at = [io.f[0], io.f[1], io.f[2]];
        edit_path(unit, PathEdit::SnapLast(at));
    }

    /// Snap the last waypoint, then call the goal's `PathTaken(unit)` when `taken`.
    pub fn snap_and_take(unit: u64, taken: bool) {
        snap_last(unit);
        if taken {
            let goal = read(|t| unit_view(t, unit).map_or(0, |u| u.goal_handle()));
            if goal != 0 {
                goal_call(GoalAction::PathTaken, goal, unit, None);
            }
        }
    }

    /// `EEUnitClass::AdjustPath(unit, path, smooth)`: the naval classes' bodies (ee_sim::units cls_dispatch.rs).
    pub fn adjust_path(unit: u64, path: &mut Vec<[f32; 3]>, smooth: bool) {
        let Some((kinds, sphere, class)) = read(|t| {
            let u = unit_view(t, unit)?;
            let c = u.class()?;
            Some((class_kinds_of(c.category() as u32), c.unit_class().fields.mInnerCollisionSphere, c.handle()))
        }) else {
            return;
        };
        if kinds & EE_CLASS_KIND_SEA_ANIMAL != 0 {
            crate::units::ucg_sea::sea_animal_path(class, unit, path);
        } else if kinds & (EE_CLASS_KIND_NAVAL_TRANSPORT | EE_CLASS_KIND_NAVAL) != 0 {
            let kept = crate::units::uu_ffi::naval_path(unit, path, smooth);
            if smooth {
                *path = kept.iter().map(|&i| path[i as usize]).collect();
            }
        } else if smooth
            && kinds & (EE_CLASS_KIND_NAVAL_CITIZEN | EE_CLASS_KIND_NAVAL_PRIEST | EE_CLASS_KIND_SUBMERGED_NAVAL) != 0
        {
            let mut step = um::lrintf(sphere);
            if (kinds & EE_CLASS_KIND_NAVAL_CITIZEN != 0 && step < 0) || step == 0 {
                step = 1;
            }
            *path = thin_path(path, step);
        }
    }

    /// `TakePath(path, smooth)`: the class's `AdjustPath`, then the points as waypoints, last first, skipping the
    /// start (and the unit's own tile).
    pub fn take_path(unit: u64, path: &mut Vec<[f32; 3]>, smooth: bool) {
        let tile = read(|t| unit_view(t, unit).map_or((0, 0), |u| u.tile_xy()));
        let skip = take_path_skip(tile, path);
        adjust_path(unit, path, smooth);
        let end = path.len().saturating_sub(skip - 1);
        if end > 0 {
            edit_path(unit, PathEdit::AppendReversed(&path[..end]));
        }
    }
}

// ---- the complex unit's path members by unit address (EEComplexUnit's inline members)

/// `DropPath()` of the complex unit `unit`.
#[cfg(not(test))]
pub fn ee_units_waypoints_drop(unit: u64) {
    drop_path_safe(unit)
}

/// `SetGroupPathGoals(path)` of complex unit `unit`.
#[cfg(not(test))]
pub fn ee_units_waypoints_group_path_goals(unit: u64, path: &[[f32; 3]]) {
    group_path_goals(unit, path);
}

/// `FindWaypointAtTile(x, y)` of complex unit `unit`: the waypoint, if one is on the tile.
#[cfg(not(test))]
pub fn waypoint_at_tile(unit: u64, x: i32, y: i32) -> Option<EeUnitsWaypoint> {
    let i = at_tile(unit, x as i64, y as i64)?;
    with_list(unit, |l| l.get(i).copied()).flatten()
}

/// Safe read-only lookup of a complex unit's waypoint at tile `(x, y)` inside an already-held `&World`.
pub fn waypoint_at_tile_in(world: &crate::World, unit: crate::ids::UnitId, x: i32, y: i32) -> Option<EeUnitsWaypoint> {
    let list = world.units().get(unit)?.waypoints.as_deref()?;
    let map = world.map()?;
    list.list.iter().copied().find(|waypoint| {
        let [px, py, pz] = waypoint.location;
        let tile = (um::floor(px), um::floor(py));
        let at = if map.tile(i64::from(tile.0), i64::from(tile.1)).is_some() {
            tile
        } else {
            map.terrain.closest_tile_to_point(ee_base::math::types::Ge3DPoint::new(px, py, pz))
        };
        at == (x, y)
    })
}

#[cfg(test)]
#[path = "waypoints_tests.rs"]
mod tests;
