//! A complex unit owns its waypoint deque and distance totals. Path changes update
//! the main goal queue before handing control to the movement action.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::astar::pm::{PathCall, WaypointProbe};
use crate::astar::pm_host::PathDelivery;
use crate::ids::GoalId;
use crate::units::{
    goal_obj::{GoalCall, GoalLink},
    rust_goal::GoalAction,
    step::UnitStep,
};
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

/// Removing an interior waypoint is safe only if travel continues along
/// the same straight line. Keep reversals and ambiguous zero-length legs.
pub(super) fn straight_through(path: &[[f32; 3]], i: usize) -> bool {
    let [a, b, c] = [path[i - 1], path[i], path[i + 1]];
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (ex, ey) = (c[0] - b[0], c[1] - b[1]);
    dx * ey == dy * ex && dx * ex + dy * ey > 0.0
}

// Ships pushed sideways by another hull can miss a waypoint tile and
// turn back across their group. Only advance a nearby intermediate leg
// when the next point is directly accessible, including both corners.
fn clear_leg(from: (i32, i32), to: (i32, i32), mut clear: impl FnMut([i32; 2]) -> bool) -> bool {
    let (sx, sy) = from;
    let (tx, ty) = to;
    if sx.abs_diff(tx).max(sy.abs_diff(ty)) > 8 {
        return false;
    }
    (sx.min(tx)..=sx.max(tx)).all(|x| (sy.min(ty)..=sy.max(ty)).all(|y| (x, y) == from || clear([x, y])))
}

pub(super) fn near_fleet_waypoint(world: &crate::World, handle: u64, unit: &crate::world::Unit, distance: f32) -> bool {
    let Some(path) = unit.waypoints.as_deref() else { return false };
    let Some(next) = path.get(1) else { return false };
    let Some(view) = crate::world::UnitView::from_world_handle(world, handle) else { return false };
    if view.active_group_handle() == 0
        || view.goal_in(world).is_none_or(|g| g.0 != super::location::GOAL_LOCATION)
        || super::location::get_in(world, view.goal_id()).auto_waypoint
    {
        return false;
    }
    if distance > 1.5 {
        // Space placement permits overlapping hulls. Sea replays split
        // more often with this longer lookahead, so retain the short
        // approach there.
        if view.class_in(world).is_none_or(|class| class.domains() != super::group::EE_MOVEMENT_SPACE) {
            return false;
        }
        // Aim farther along straight runs instead of steering sideways
        // toward each tile center after a teammate nudges us off course.
        let Some(third) = path.get(2) else { return false };
        if !straight_through(&[path[0].location, next.location, third.location], 1) {
            return false;
        }
    }
    let [tx, ty, _] = next.location.map(um::floor);
    let from = (unit.rts.mTileX, unit.rts.mTileY);
    let mut reader = super::uu_cases::View(world);
    clear_leg(from, (tx, ty), |pt| super::uu::can_stand_at(&mut reader, pt, handle))
}

// A clipped search can end on the last navigable row. Look for a
// complete, short escape around the edge. Never install a partial route.
fn edge_route(
    start: [i32; 2],
    end: [i32; 2],
    tolerance: u32,
    mut open: impl FnMut([i32; 2]) -> bool,
) -> Option<Vec<[i32; 2]>> {
    use std::cmp::Reverse;
    use std::collections::{BTreeMap, BinaryHeap};
    let gap = |[x, y]: [i32; 2]| x.abs_diff(end[0]) + y.abs_diff(end[1]);
    let mut parents = BTreeMap::from([(start, start)]);
    let mut queue = BinaryHeap::from([Reverse((gap(start), start))]);
    while let Some(Reverse((remaining, [x, y]))) = queue.pop() {
        if remaining <= tolerance {
            let mut path = vec![];
            let mut cur = [x, y];
            while cur != start {
                path.push(cur);
                cur = parents[&cur];
            }
            path.reverse();
            return Some(path);
        }
        if parents.len() >= 192 {
            break;
        }
        for next in [[x + 1, y], [x - 1, y], [x, y + 1], [x, y - 1]] {
            if !parents.contains_key(&next) && open(next) {
                parents.insert(next, [x, y]);
                queue.push(Reverse((gap(next), next)));
            }
        }
    }
    None
}

/// Skip at most three nearby points, stopping at the first shared turn
/// so members in adjacent sectors still follow the same detour.
pub fn skip_near_start(path: &[[f32; 3]], near: &mut dyn FnMut(usize) -> bool) -> Vec<[f32; 3]> {
    let mut skip = 0;
    while skip < path.len().min(3) && near(skip) {
        if skip > 0 && skip + 1 < path.len() && !straight_through(path, skip) {
            break;
        }
        skip += 1;
    }
    path[skip..].to_vec()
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

/// The naval citizens' and priests' `AdjustPath`: when smoothing, keep bends, both ends and every `step`-th point.
pub fn thin_path(path: &[[f32; 3]], step: i32) -> Vec<[f32; 3]> {
    let n = path.len() as i32;
    (0..n)
        .filter(|&i| i == n - 1 || i == 0 || i % step == 0 || !straight_through(path, i as usize))
        .map(|i| path[i as usize])
        .collect()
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

enum CollisionReset {
    Arrived,
    Empty { refreshed: bool },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FleetRecovery {
    BlockedRoute,
    FailedStart,
}

/// A path adjustment finishes before its points are appended. No callbacks
/// run between points, so distance accumulation uses one origin and one map.
enum PathEdit<'a> {
    Add { at: [f32; 3], snap: bool },
    AppendReversed(&'a [[f32; 3]]),
    SnapLast([f32; 3]),
    Remove(PathRemoval),
    ClearCollision(CollisionReset),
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
            Self::ClearCollision(condition) => {
                let ready = match condition {
                    CollisionReset::Arrived => unit.complex.mHasArrived,
                    CollisionReset::Empty { refreshed } => {
                        !refreshed || unit.waypoints.as_deref().is_none_or(EeUnitsWaypoints::is_empty)
                    }
                };
                if !ready {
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

struct Swimming {
    unit: crate::ids::UnitId,
    depth: super::ucg_sea::SeaDepth,
    skip: usize,
    path: Vec<[f32; 3]>,
}

impl Swimming {
    fn resume(mut self, world: &mut crate::World, delivery: PathDelivery<'_>, draw: f32) -> Snap {
        let mut step = UnitStep::retained(world, self.unit);
        if step.key.is_none() {
            return Snap::Ready(None);
        }
        if let Err(wait) = self.depth.advance(step.world, &mut self.path, Some(draw)) {
            return Snap::Depth(self, wait);
        }
        step.append_route(&self.path, self.skip);
        step.finish_delivery(delivery)
    }
}

/// A depth observer may replace the session, even reusing the same unit key.
/// Validate its draw in the edit that advances the route. Location callbacks
/// deliberately resume on the current goal instead.
fn publish_route(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    delivery: PathDelivery<'_>,
    sim_world: &mut crate::World,
) -> Option<GoalCall> {
    use crate::world::game_hooks::DrawStep::{Done, Wait};
    use std::ops::ControlFlow::{Break, Continue};
    let mut location = None;
    loop {
        let result = owner.draw_phase(
            |world, resumed: Option<(Swimming, f32)>| {
                let snap = if let Some((route, draw)) = resumed {
                    route.resume(world, delivery, draw)
                } else if let Some(at) = location.take() {
                    let taken = !matches!(delivery, PathDelivery::Found(_));
                    Snap::Ready(UnitStep::for_tick(world, unit).finish_snap(at, taken))
                } else {
                    UnitStep::for_tick(world, unit).publish_path(delivery)
                };
                match snap {
                    Snap::Depth(route, wait) => Wait(route, wait),
                    Snap::Location(call) => Done(Some(Continue(call))),
                    Snap::Ready(call) => Done(Some(Break(call))),
                }
            },
            sim_world,
        )?;
        match result {
            Break(call) => return call,
            Continue(call) => location = Some(call.point_for_owner(owner, [0.; 3], sim_world)),
        }
    }
}

enum Snap {
    Depth(Swimming, crate::world::game_hooks::PendingDraw),
    Location(GoalCall),
    Ready(Option<GoalCall>),
}

impl Snap {
    fn prepare(step: UnitStep<'_>, taken: bool) -> Self {
        let Some(u) = step.world.units().get_by_handle(step.handle) else { return Self::Ready(None) };
        let link = GoalLink::read(step.world, u.complex.mGoalState);
        if link.record.is_some_and(|g| snaps_to_goal(g.kind)) && u.waypoints.as_deref().is_some_and(|l| !l.is_empty()) {
            match link.stored_location() {
                Some(at) => Self::Ready(step.finish_snap(at, taken)),
                None => Self::Location(link.prepare(GoalAction::Location)),
            }
        } else {
            Self::Ready((taken && link.id.is_some()).then(|| link.prepare(GoalAction::PathTaken)))
        }
    }
}

impl UnitStep<'_> {
    pub(super) fn next_flight_waypoint(&mut self) {
        if let Some(u) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) {
            u.complex.mCollisionResolutionCount = 0.;
            if let Some(list) = u.waypoints.as_deref_mut() {
                list.pop_front();
            }
        }
    }

    /// The landing search intentionally repeats the initial probe after
    /// dropping the old path. Both probes produce continent query records.
    #[cfg(not(test))]
    pub(super) fn fly_check_path(&mut self) {
        let Some(mut next) = self.flight_target() else { return };
        let tile = (next[0] as i32, next[1] as i32);
        if !crate::astar::cm_unit::can_get_to_in(self.world, self.handle, tile) {
            self.drop_path();
            self.landing_point(&mut next);
            self.append_waypoint(next, false);
        }
    }

    fn flight_target(&self) -> Option<[f32; 3]> {
        let unit = self.world.units().get(self.key?)?;
        let (next, _) = unit.waypoints.as_deref()?.path_start()?;
        let view = crate::world::UnitView::from_world_handle(self.world, self.handle)?;
        if view.class_in(self.world).is_some_and(|c| c.unit_class().fields.mIsParatrooperBomber)
            && view.cargo_len() == 0
        {
            return None;
        }
        Some(next)
    }

    pub(crate) fn drop_path(&mut self) {
        self.edit_path(PathEdit::Remove(PathRemoval::All));
    }

    pub(super) fn append_waypoint(&mut self, at: [f32; 3], snap: bool) {
        self.edit_path(PathEdit::Add { at, snap });
    }

    pub(super) fn advance_waypoint(&mut self, blocked: bool) {
        if blocked {
            if let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) {
                unit.complex.mCollisionState = 2;
            }
        }
        let continuation = if blocked { None } else { self.ship_continuation() };
        self.edit_path(PathEdit::Remove(PathRemoval::Next));
        if let Some(points) = continuation {
            for point in points {
                self.append_waypoint(point, false);
            }
            if let Some(u) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) {
                u.complex.mHasArrived = false;
            }
        }
    }

    // A nearest-tile fallback can end well before a ship's location goal.
    // Use a clear line nearby and a connected route for longer gaps.
    // Leave automatic legs, pending searches and deliberate stops alone.
    fn ship_continuation(&self) -> Option<Vec<[f32; 3]>> {
        use super::group::{EE_MOVEMENT_SEA, EE_MOVEMENT_SPACE};
        let u = self.world.units().get(self.key?)?;
        let path = u.waypoints.as_deref()?;
        if path.len() != 1 || !u.complex.mHasArrived {
            return None;
        }
        let view = crate::world::UnitView::from_world_handle(self.world, self.handle)?;
        if !matches!(view.class_in(self.world)?.domains(), EE_MOVEMENT_SEA | EE_MOVEMENT_SPACE)
            || view.goal_in(self.world)?.0 != super::location::GOAL_LOCATION
        {
            return None;
        }
        let goal = super::location::get_in(self.world, view.goal_id());
        let [x, y, _] = goal.location;
        let (tx, ty) = (um::floor(x), um::floor(y));
        let (sx, sy) = (u.rts.mTileX, u.rts.mTileY);
        let [wx, wy, _] = path.front()?.location;
        let (dx, dy) = (sx.abs_diff(tx), sy.abs_diff(ty));
        if goal.auto_waypoint || dx.max(dy) > 48 || crate::astar::pm::pending_route(self) {
            return None;
        }
        // Physics can finish a fallback just across a tile boundary. Only
        // recover a close miss of that waypoint, outside the berth radius.
        if (sx, sy) != (um::floor(wx), um::floor(wy)) || dx.max(dy) < 2 {
            u.complex.mActiveGroup?;
            let m = &u.physical_model.location.m;
            let (px, py) = (m[0][3], m[1][3]);
            let distance_sq = |a: f32, b: f32| (px - a) * (px - a) + (py - b) * (py - b);
            if distance_sq(wx, wy) > 1.0 || distance_sq(x, y) <= 1.5 * 1.5 {
                return None;
            }
        }
        if dx.max(dy) > 16 {
            return self.escape_points(FleetRecovery::BlockedRoute);
        }
        // Finish a short forward approach without turning back into the fleet.
        if dx.max(dy) < 2 || dx * dx + dy * dy == 4 {
            let heading = super::pm::forward(&u.physical_model.location);
            let ahead = heading.x * (tx - sx) as f32 + heading.y * (ty - sy) as f32;
            if ahead < 0.5 * dx.max(dy) as f32 {
                return None;
            }
        }
        let line = crate::combat::geometry::tile_line(sx, sy, tx, ty, true, true);
        let clear = |x, y| {
            super::uu::can_stand_at(
                &mut super::uu_cases::View(self.world),
                [x, y],
                crate::ids::UnitHandle::opt_u64(self.handle),
            )
        };
        let mut points = Vec::new();
        for pair in line.windows(2) {
            let [(a, b), (x, y)] = [pair[0], pair[1]];
            if !clear(x, y) || (x != a && y != b && (!clear(a, y) || !clear(x, b))) {
                return None;
            }
            points.push([x as f32 + 0.5, y as f32 + 0.5, goal.location[2]]);
        }
        *points.last_mut()? = goal.location;
        Some(points)
    }

    fn edit_path(&mut self, edit: PathEdit<'_>) -> bool {
        // The published map may differ from a newly allocated editor map.
        let border = match edit {
            PathEdit::Add { snap: false, .. } | PathEdit::AppendReversed(_) | PathEdit::SnapLast(_) => {
                super::rec::order_map(self.world).map(|map| {
                    let f = &map.as_map().rts;
                    (f.mL195608, f.mL19560C, f.mL195610)
                })
            }
            _ => None,
        };
        let Some(u) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) else {
            return matches!(edit, PathEdit::ClearCollision(CollisionReset::Empty { .. }));
        };
        edit.apply(u, border)
    }

    // On the last collision retry the old approach line may exclude
    // every exit. Recheck live occupancy along a short cardinal route
    // to the assigned berth. Never restart the same blocked first leg.
    pub(super) fn fleet_escape(&mut self) -> bool {
        self.recover_fleet(FleetRecovery::BlockedRoute)
    }

    fn recover_fleet(&mut self, reason: FleetRecovery) -> bool {
        let Some(points) = self.escape_points(reason) else { return false };
        self.drop_path();
        for point in points {
            self.append_waypoint(point, false);
        }
        if let Some(u) = self.world.units_mut().get_by_handle_mut(self.handle) {
            u.complex.mHasArrived = false;
            u.complex.mCollisionState = 1;
        }
        true
    }

    fn escape_points(&self, reason: FleetRecovery) -> Option<Vec<[f32; 3]>> {
        use super::group::{EE_MOVEMENT_SEA, EE_MOVEMENT_SPACE};
        let u = self.world.units().get(self.key?)?;
        u.complex.mActiveGroup?;
        let view = crate::world::UnitView::from_world_handle(self.world, self.handle)?;
        let domain = view.class_in(self.world)?.domains();
        if !matches!(domain, EE_MOVEMENT_SEA | EE_MOVEMENT_SPACE)
            || view.goal_in(self.world)?.0 != super::location::GOAL_LOCATION
        {
            return None;
        }
        let goal = super::location::get_in(self.world, view.goal_id());
        let [tx, ty, _] = goal.location.map(um::floor);
        let start = [u.rts.mTileX, u.rts.mTileY];
        let distance = start[0].abs_diff(tx).max(start[1].abs_diff(ty));
        if goal.auto_waypoint || !(2..=48).contains(&distance) {
            return None;
        }
        let map = self.world.map()?;
        // A ship already at rest can drift into a teammate's assigned tile.
        // Recover a distant approach up to a free cardinal neighbour. Keep
        // the original goal and the exact berth check for close manoeuvres.
        let teammate = |&id: &u64| {
            let peer = self.world.units().get_by_handle(id)?;
            (peer.rts.mPlayer.is_some()
                && peer.rts.mPlayer == u.rts.mPlayer
                && peer.complex.mIsCollidable != 0
                && peer.unit.mUnitClass.and_then(|c| self.world.class(c)).is_some_and(|c| c.fields.mDomains == domain))
            .then_some(peer)
        };
        if reason == FleetRecovery::FailedStart {
            // A failed nearest-tile search can return just the ship's own
            // tile. Only restart a stopped ship near another friendly hull.
            // A moving ship may still be clearing the previous obstruction.
            let path = u.waypoints.as_deref()?;
            let [x, y, _] = path.front()?.location.map(um::floor);
            if !u.complex.mHasArrived
                || u.complex.mVelocity != 0.0
                || distance <= 3
                || path.len() != 1
                || [x, y] != start
                || crate::astar::pm::pending_route(self)
                || !u
                    .contacts()
                    .iter()
                    .filter(|&&id| id != crate::ids::UnitHandle::opt_u64(self.handle))
                    .filter_map(teammate)
                    .any(|p| p.rts.mTileX.abs_diff(x).max(p.rts.mTileY.abs_diff(y)) <= 3)
            {
                return None;
            }
        }
        let occupied = distance > 3
            && map.tile(tx.into(), ty.into()).is_some_and(|t| t.units().iter().any(|id| teammate(id).is_some()));
        let path = edge_route(start, [tx, ty], u32::from(occupied), |[x, y]| {
            !crate::terrain::ground::is_edge_tile(&map.rts, x, y)
                && map.tile(x.into(), y.into()).is_some_and(|t| {
                    t.units().iter().all(|&id| {
                        id == crate::ids::UnitHandle::opt_u64(self.handle)
                            || self.world.units().get_by_handle(id).is_none_or(|peer| peer.complex.mIsCollidable == 0)
                    })
                })
                && super::uu::can_stand_at(
                    &mut super::uu_cases::View(self.world),
                    [x, y],
                    crate::ids::UnitHandle::opt_u64(self.handle),
                )
        })?;
        if let Some(front) = u.waypoints.as_deref().and_then(|w| w.front()) {
            let [x, y, _] = front.location.map(um::floor);
            if path.first() == Some(&[x, y]) {
                return None;
            }
        }
        let mut points: Vec<_> =
            path.into_iter().map(|[x, y]| [x as f32 + 0.5, y as f32 + 0.5, goal.location[2]]).collect();
        if !occupied {
            *points.last_mut()? = goal.location;
        }
        Some(thin_path(&points, 4))
    }

    // Resolve short berth offsets before steering all the way to a
    // fallback and having to reverse. Retain bends near obstacles.
    fn fleet_finish(&self, at: [f32; 3]) -> Option<Vec<[f32; 3]>> {
        use super::group::{EE_MOVEMENT_SEA, EE_MOVEMENT_SPACE};
        let u = self.world.units().get(self.key?)?;
        let path = u.waypoints.as_deref()?;
        let [wx, wy, _] = path.back()?.location.map(um::floor);
        let [tx, ty, _] = at.map(um::floor);
        let (dx, dy) = (wx.abs_diff(tx), wy.abs_diff(ty));
        if dx.max(dy) < 2 || dx.max(dy) > 48 {
            return None;
        }
        let view = crate::world::UnitView::from_world_handle(self.world, self.handle)?;
        if view.active_group_handle() == 0
            || !matches!(view.class_in(self.world)?.domains(), EE_MOVEMENT_SEA | EE_MOVEMENT_SPACE)
            || view.goal_in(self.world)?.0 != super::location::GOAL_LOCATION
            || super::location::get_in(self.world, view.goal_id()).auto_waypoint
        {
            return None;
        }
        let start = [u.rts.mTileX, u.rts.mTileY];
        let map = self.world.map()?;
        let open = |[x, y]: [i32; 2]| {
            !crate::terrain::ground::is_edge_tile(&map.rts, x, y)
                && super::uu::can_stand_at(
                    &mut super::uu_cases::View(self.world),
                    [x, y],
                    crate::ids::UnitHandle::opt_u64(self.handle),
                )
        };
        if dx * dx + dy * dy == 4 {
            let from = if path.len() > 1 {
                let [x, y, _] = path.get(path.len() - 2)?.location.map(um::floor);
                [x, y]
            } else {
                start
            };
            // A shortcut through another moving hull would trade a stop
            // for a crossing. Keep the original route in crowded lanes.
            let clear = |[x, y]: [i32; 2]| {
                open([x, y])
                    && map.tile(x.into(), y.into()).is_some_and(|tile| {
                        !tile.units().iter().any(|&id| {
                            id != crate::ids::UnitHandle::opt_u64(self.handle)
                                && self
                                    .world
                                    .units()
                                    .get_by_handle(id)
                                    .is_some_and(|peer| peer.complex.mIsCollidable != 0)
                        })
                    })
            };
            if from == [wx, wy] {
                return None;
            }
            if clear_leg((from[0], from[1]), (tx, ty), clear) {
                return Some(vec![at]);
            }
            // At a concave shore the rectangle to the berth can include
            // land. Approach through the intervening tile if both legs
            // are clear and the final turn does not double back.
            let mid = [(wx + tx) / 2, (wy + ty) / 2];
            let forward = (mid[0] - from[0]) * (tx - mid[0]) + (mid[1] - from[1]) * (ty - mid[1]);
            if forward >= 0 && clear([tx, ty]) && clear_leg((from[0], from[1]), (mid[0], mid[1]), clear) {
                return Some(vec![[mid[0] as f32 + 0.5, mid[1] as f32 + 0.5, at[2]], at]);
            }
            return None;
        }
        if dx.max(dy) <= 3 {
            return None;
        }
        let adjacent_edge = [[wx + 1, wy], [wx - 1, wy], [wx, wy + 1], [wx, wy - 1]]
            .iter()
            .any(|&[x, y]| crate::terrain::ground::is_edge_tile(&map.rts, x, y));
        if !adjacent_edge {
            return None;
        }
        // Preserve the approach up to the last navigable tile. The
        // remainder of a group path can be clipped before the ship
        // reaches that tile, so do not wait for a second order.
        let route = edge_route([wx, wy], [tx, ty], 0, open)?;
        let mut points: Vec<_> = route.into_iter().map(|[x, y]| [x as f32 + 0.5, y as f32 + 0.5, at[2]]).collect();
        *points.last_mut()? = at;
        let mut tail = thin_path(&points, 4);
        if path.len() != 1 || start != [wx, wy] {
            tail.insert(0, path.back()?.location);
        }
        Some(tail)
    }

    fn finish_snap(mut self, at: [f32; 3], taken: bool) -> Option<GoalCall> {
        if let Some(points) = self.fleet_finish(at) {
            self.world.units_mut().get_mut(self.key?)?.waypoints.as_deref_mut()?.pop_back();
            for point in points {
                self.append_waypoint(point, false);
            }
        } else {
            self.edit_path(PathEdit::SnapLast(at));
        }
        if !taken {
            return None;
        }
        let id = self.world.units().get(self.key?)?.complex.mGoalState?;
        Some(GoalLink::read(self.world, Some(id)).prepare(GoalAction::PathTaken))
    }
}

#[cfg(not(test))]
pub use game::*;

/// Discard the current waypoint and subsequent points within the blocked
/// area. Leave the first escape point at the front for normal movement.
pub fn advance_outside(unit: &mut crate::world::Unit, [left, top, right, bottom]: [f32; 4]) -> Option<[f32; 3]> {
    if unit.waypoints.as_deref()?.is_empty() {
        return None;
    }
    while take_waypoints(unit, PathRemoval::Next) {
        let [x, y, z] = unit.waypoints.as_deref()?.front()?.location;
        if !(x >= left && x <= right && y >= top && y <= bottom) {
            return Some([x, y, z]);
        }
    }
    None
}

#[derive(Clone, Copy)]
pub(crate) enum WaypointSource {
    Group(Option<GoalId>),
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

/// Resolve the live queue flag and allocate its location together. The
/// caller must publish the goal before preparing the following waypoint.
pub(crate) fn auto_waypoint_in(world: &mut crate::World, unit: u64, source: WaypointSource, at: [f32; 3]) -> GoalId {
    let (arg, forced_move) = waypoint_flags(world, unit, source);
    let record = crate::units::location::EeUnitsLocationGoal {
        location: at,
        forced_move,
        auto_waypoint: true,
        ..Default::default()
    };
    crate::units::goal_obj::GoalSeed::Location(record).insert_in(world, arg).expect("waypoints need no target")
}

/// Group route insertion can invoke order callbacks. Plan from the old
/// queue, release the owner for insertion, then inspect the resulting front.
struct GroupPath<'a> {
    path: &'a [[f32; 3]],
}

struct Route {
    keep_attack: bool,
    original: Option<GoalId>,
    points: Vec<[f32; 3]>,
}

fn sector_at(
    world: &crate::World,
    map: Option<&crate::astar::cm::EeAStarCmRecord>,
    x: i64,
    y: i64,
) -> Option<crate::ids::AreaHandle> {
    let r = map?;
    // The installed graph may have irregular sectors described only by
    // its tile-to-subsector grid. Use the same parents as the path search.
    if r.sector_size == 0 && r.sub_sector_ids.is_some() {
        let point = crate::astar::continent_grid::TilePoint { x: x as i32, y: y as i32 };
        return world.areas().sub(r.sub_sector_at_in(world, point)).and_then(|s| s.sector);
    }
    r.sector_at(x as i32, y as i32)
}
fn sector_center(world: &crate::World, h: Option<crate::ids::AreaHandle>) -> (i64, i64) {
    world.areas().sector(h).map_or((0, 0), |s| (s.center.x as i64, s.center.y as i64))
}
fn distance_squared(a: (i64, i64), b: (i64, i64)) -> i64 {
    let (dx, dy) = ((a.0 - b.0) as i32, (a.1 - b.1) as i32);
    i64::from(dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)))
}

impl crate::units::dop_records::RecordUpdate for GroupPath<'_> {
    type Output = Option<Route>;
    fn apply(self, world: &mut crate::World, unit: u64) -> Option<Route> {
        use crate::units::location::{PathEdit, GOAL_LOCATION};
        let view = crate::world::UnitView::from_world_handle(world, unit).expect("a live unit");
        let (tx, ty) = view.tile_xy();
        if view.hit_points() < 1 || view.complex_fields().mIsDisabled || view.tile_in(world).is_none() {
            return None;
        }
        let goal = view.goal_id();
        let base = world.goals().get(goal);
        let kind = base.map_or(0, |g| g.kind);
        let attack = kind == crate::combat::goal_dispatch::GOAL_ATTACK_UNIT;
        let keep_attack = attack && base.is_some_and(|g| !g.b1c);
        let original = goal.filter(|_| kind == GOAL_LOCATION);
        if !attack
            && original.is_none()
            && kind != GOAL_HEAL_UNIT
            && view.command_type() != crate::units::location::ACTION_IDLE as u32
        {
            return None;
        }
        if let Some(goal) = original {
            PathEdit::GroupState(3).apply_in(world.goals_mut(), goal);
        }
        let q = world.units().get_by_handle(unit)?.owned_goal_queue(0)?;
        if keep_attack {
            if q.len() < 2 {
                return None;
            }
        } else if crate::units::goals::auto_waypoint_in(world.goals(), *q.goals.last()?) {
            return None;
        }
        let points = if self.path.len() >= 2 {
            let map = crate::astar::world_view::search_terrain(world);
            let center = sector_center(world, sector_at(world, map, tx, ty));
            skip_near_start(self.path, &mut |i| {
                let p = self.path[i];
                let sector = sector_at(world, map, i64::from(um::floor(p[0])), i64::from(um::floor(p[1])));
                distance_squared(center, sector_center(world, sector)) < 2
            })
        } else {
            Vec::new()
        };
        Some(Route { keep_attack, original, points })
    }
}

struct ResumeRoute {
    replaced: bool,
}
impl crate::units::dop_records::RecordUpdate for ResumeRoute {
    type Output = bool;
    fn apply(self, world: &mut crate::World, unit: u64) -> bool {
        use crate::units::location::{movement_of, PathEdit, GOAL_LOCATION};
        let current = crate::units::goals::refresh_both_in(world, unit);
        if self.replaced {
            return true;
        }
        let Some(record) = world.goals().get(current) else { return false };
        let Some(order) = movement_of(record) else { return false };
        let tile = |p: [f32; 3]| (um::floor(p[0]), um::floor(p[1]));
        let target = tile(order.location);
        let Some(u) = world.units().get_by_handle(unit) else { return false };
        if (u.rts.mTileX as i64, u.rts.mTileY as i64) == (i64::from(target.0), i64::from(target.1))
            || u.waypoints.as_deref().and_then(EeUnitsWaypoints::back).is_some_and(|p| tile(p.location) == target)
        {
            return false;
        }
        if record.kind == GOAL_LOCATION {
            PathEdit::GroupState(4).apply_in(world.goals_mut(), current);
        }
        true
    }
}

/// Hold only route data across goal callbacks. The initial edit includes
/// planning and the first goal, and the last edit refreshes the live queue.
enum GroupDelivery<'a> {
    Start(&'a [[f32; 3]]),
    Following { route: Route, replaced: bool },
}

#[derive(Debug, PartialEq)]
enum Delivery {
    Goal { goal: Option<GoalId>, keep_attack: bool },
    Move,
    Done,
}

impl crate::units::dop_records::RecordUpdate for &mut GroupDelivery<'_> {
    type Output = Delivery;
    fn apply(self, world: &mut crate::World, unit: u64) -> Delivery {
        if let GroupDelivery::Start(path) = self {
            let Some(route) = (GroupPath { path }).apply(world, unit) else {
                crate::units::goals::refresh_both_in(world, unit);
                return Delivery::Done;
            };
            let replaced = !route.keep_attack && !route.points.is_empty();
            *self = GroupDelivery::Following { route, replaced };
        }
        let GroupDelivery::Following { route, replaced } = self else { unreachable!() };
        if let Some(at) = route.points.pop() {
            let goal = auto_waypoint_in(world, unit, WaypointSource::Group(route.original), at);
            Delivery::Goal { goal: Some(goal), keep_attack: route.keep_attack }
        } else if (ResumeRoute { replaced: *replaced }).apply(world, unit) {
            Delivery::Move
        } else {
            Delivery::Done
        }
    }
}

impl UnitStep<'_> {
    fn publish_path(mut self, delivery: PathDelivery<'_>) -> Snap {
        let points = match delivery {
            PathDelivery::Found(points) | PathDelivery::Failed(points) => points,
            PathDelivery::Detour { points, replace } => {
                if replace {
                    self.drop_path();
                }
                points
            }
            PathDelivery::AfterReset => return Snap::prepare(self, true),
            PathDelivery::Discard => {
                self.drop_path();
                return Snap::Ready(None);
            }
        };
        let mut path = points.iter().map(|p| [p.x, p.y, p.z]).collect();
        let found = matches!(delivery, PathDelivery::Found(_));
        if let Some((route, wait)) = self.take_route(&mut path, !found) {
            return Snap::Depth(route, wait);
        }
        if matches!(delivery, PathDelivery::Failed([_])) {
            self.recover_fleet(FleetRecovery::FailedStart);
        }
        self.finish_delivery(delivery)
    }

    fn finish_delivery(self, delivery: PathDelivery<'_>) -> Snap {
        let found = matches!(delivery, PathDelivery::Found(_));
        if found {
            if let Some(u) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) {
                crate::astar::pm_apply::complete_path(u);
            }
        }
        if matches!(delivery, PathDelivery::Detour { .. }) {
            return Snap::Ready(None);
        }
        Snap::prepare(self, !found)
    }

    /// Compute the skip before class adjustment, then install the route
    /// using the same terrain, random stream and unit generation.
    fn take_route(
        &mut self,
        path: &mut Vec<[f32; 3]>,
        smooth: bool,
    ) -> Option<(Swimming, crate::world::game_hooks::PendingDraw)> {
        use crate::units::kinds::*;
        let view = crate::world::UnitView::from_world_handle(self.world, self.handle);
        let skip = take_path_skip(view.map_or((0, 0), |u| u.tile_xy()), path);
        if let Some(class) = view.and_then(|u| u.class_in(self.world)) {
            let kinds = class_kinds_of(class.category() as u32);
            if kinds & EE_CLASS_KIND_SEA_ANIMAL != 0 {
                let depth =
                    self.world.units().get_by_handle(self.handle).map_or(0., |u| u.physical_model.location.m[2][3]);
                let mut depth = super::ucg_sea::SeaDepth::new(depth, class.unit_class().fields.mUnitType, path.len());
                if let Err(wait) = depth.advance(self.world, path, None) {
                    let route = Swimming { unit: self.key?, depth, skip, path: std::mem::take(path) };
                    return Some((route, wait));
                }
            } else if kinds & (EE_CLASS_KIND_NAVAL_TRANSPORT | EE_CLASS_KIND_NAVAL) != 0 {
                super::uu_place::adjust_naval_path(
                    self.world,
                    crate::ids::UnitHandle::opt_u64(self.handle),
                    path,
                    smooth,
                );
            } else if smooth
                && kinds & (EE_CLASS_KIND_NAVAL_CITIZEN | EE_CLASS_KIND_NAVAL_PRIEST | EE_CLASS_KIND_SUBMERGED_NAVAL)
                    != 0
            {
                let mut step = um::lrintf(class.unit_class().fields.mInnerCollisionSphere);
                if (kinds & EE_CLASS_KIND_NAVAL_CITIZEN != 0 && step < 0) || step == 0 {
                    step = 1;
                }
                *path = thin_path(path, step);
            }
        }
        self.append_route(path, skip);
        None
    }

    fn append_route(&mut self, path: &[[f32; 3]], skip: usize) {
        let end = path.len().saturating_sub(skip - 1);
        if end > 0 {
            self.edit_path(PathEdit::AppendReversed(&path[..end]));
        }
    }
}

/// A refresh completes the group's path first. Keep the original presence
/// for Next, but test the replaced list for Empty.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Refresh {
    Empty,
    Next { had_point: bool },
}

#[derive(Debug, PartialEq)]
enum WaypointResult {
    Answer(bool),
    Last,
    Wait(PathCall, AfterPath),
}

#[derive(Debug, PartialEq)]
enum AfterPath {
    CheckAuto,
    CheckRoute,
    Auto,
    Done,
    Group(Refresh),
    Unit(Refresh),
}

pub(super) fn auto_waypoint_queued(world: &crate::World, unit: u64) -> bool {
    let Some(u) = crate::units::rec::unit_in(world, unit) else { return false };
    u.complex.mGoalState.is_some_and(|goal| super::goals::auto_waypoint_in(world.goals(), goal))
        && u.owned_goal_queue(0).is_some_and(|q| q.len() > 1)
}

pub(crate) fn list_in(world: &crate::World, unit: u64) -> Option<&EeUnitsWaypoints> {
    crate::units::rec::unit_in(world, unit)?.waypoints.as_deref()
}

fn can_advance(world: &crate::World, unit: u64) -> bool {
    let Some(list) = list_in(world, unit) else {
        return false;
    };
    // The archived region size can differ from the live influence map.
    let manager = crate::astar::world_view::search_terrain(world);
    let region_size = manager.map_or(5, |cm| cm.archive_region_size());
    let n = list.len() as i32;
    if n <= region_size || n <= 0 {
        return n <= region_size;
    }
    let back = list.back().expect("a waypoint").location;
    let Some(u) = crate::world::UnitView::from_world_handle(world, unit) else { return false };
    let (tx, ty) = u.tile_xy();
    let from = sector_at(world, manager, tx, ty);
    let to = sector_at(world, manager, i64::from(um::floor(back[0])), i64::from(um::floor(back[1])));
    if from.is_none() || to.is_none() {
        return false;
    }
    let sea = u.class_in(world).is_some_and(|c| c.unit_class().fields.mDomains & MOVEMENT_SEA != 0);
    let rank = u.complex_fields().mFormationRank as i32;
    let limit = auto_waypoint_limit(sea, region_size, rank);
    n <= limit && distance_squared(sector_center(world, from), sector_center(world, to)) < 2
}

impl UnitStep<'_> {
    fn waypoint_count(&self) -> usize {
        self.key
            .and_then(|id| self.world.units().get(id))
            .and_then(|u| u.waypoints.as_deref())
            .map_or(0, EeUnitsWaypoints::len)
    }

    fn check_waypoints(mut self, check: crate::units::cls_condition::WaypointCheck) -> WaypointResult {
        use crate::units::cls_condition::WaypointCheck;
        use WaypointResult::{Answer, Last, Wait};
        match check {
            WaypointCheck::Advance => {
                if !auto_waypoint_queued(self.world, crate::ids::UnitHandle::opt_u64(self.handle)) {
                    return Answer(false);
                }
                match WaypointProbe::Advance.check(&mut self) {
                    Some(ready) => {
                        Answer(ready && can_advance(self.world, crate::ids::UnitHandle::opt_u64(self.handle)))
                    }
                    None => Wait(PathCall::IsPathDone { unit: self.handle }, AfterPath::CheckAuto),
                }
            }
            WaypointCheck::Empty if self.waypoint_count() == 0 => match WaypointProbe::Empty.check(&mut self) {
                Some(ready) => AfterPath::Done.resume(self, ready),
                None => Wait(PathCall::HasAutoPath { unit: self.handle }, AfterPath::Auto),
            },
            WaypointCheck::Last if self.waypoint_count() == 1 => {
                WaypointProbe::Last.check(&mut self).map_or(Last, Answer)
            }
            WaypointCheck::Last | WaypointCheck::Empty => Answer(false),
            WaypointCheck::Arrived => Answer(self.edit_path(PathEdit::ClearCollision(CollisionReset::Arrived))),
            WaypointCheck::Next => match self.waypoint_count() {
                count @ 0..=1 => Refresh::Next { had_point: count != 0 }.begin(self),
                _ => Answer(true),
            },
        }
    }
}

impl Refresh {
    fn begin(self, step: UnitStep<'_>) -> WaypointResult {
        let world = &*step.world;
        let request = step
            .key
            .and_then(|id| world.units().get(id))
            .and_then(|u| {
                let group = world.groups().get(u.complex.mActiveGroup?)?;
                crate::ids::PathRequestId::from_raw(super::group_obj::path_for_member(group, u.rts.mUnitID))
            })
            .filter(|&id| world.path_requests.get(id).is_some_and(|r| !r.r.done));
        if let Some(id) = request {
            WaypointResult::Wait(PathCall::CompleteAutoPath { request: id.to_raw() }, AfterPath::Group(self))
        } else {
            self.after_group(step)
        }
    }

    fn after_group(self, step: UnitStep<'_>) -> WaypointResult {
        if step.waypoint_count() <= 2 {
            WaypointResult::Wait(PathCall::CompletePath { unit: step.handle }, AfterPath::Unit(self))
        } else {
            self.finish(step)
        }
    }

    fn finish(self, mut step: UnitStep<'_>) -> WaypointResult {
        WaypointResult::Answer(match self {
            Self::Next { had_point } => had_point || step.waypoint_count() > 0,
            Self::Empty => step.edit_path(PathEdit::ClearCollision(CollisionReset::Empty { refreshed: true })),
        })
    }
}

impl AfterPath {
    fn resume(self, mut step: UnitStep<'_>, flag: bool) -> WaypointResult {
        match self {
            // A recorded probe may replace the waypoint list. Only sample
            // the final route after both path replies have been published.
            Self::CheckAuto if flag => {
                WaypointResult::Wait(PathCall::HasAutoPath { unit: step.handle }, Self::CheckRoute)
            }
            Self::CheckAuto => WaypointResult::Answer(false),
            Self::CheckRoute => {
                WaypointResult::Answer(!flag && can_advance(step.world, crate::ids::UnitHandle::opt_u64(step.handle)))
            }
            Self::Auto if flag => WaypointResult::Wait(PathCall::IsPathDone { unit: step.handle }, Self::Done),
            Self::Done if flag => WaypointResult::Answer(
                step.edit_path(PathEdit::ClearCollision(CollisionReset::Empty { refreshed: false })),
            ),
            Self::Auto | Self::Done => Refresh::Empty.begin(step),
            Self::Group(refresh) => refresh.after_group(step),
            Self::Unit(refresh) => refresh.finish(step),
        }
    }
}

/// Resume on the route that survived completion callbacks, recording,
/// and release of the path manager's capture references.
pub fn waypoint_step(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    check: crate::units::cls_condition::WaypointCheck,
    sim_world: &mut crate::World,
) -> bool {
    use crate::astar::pm;
    use std::ops::ControlFlow::{Break, Continue};
    let mut pending = None;
    loop {
        let result = pm::consume_call(
            owner,
            |world| {
                // Open the first request alongside the unit check unless
                // queued outputs could replace the manager before it runs.
                let result = match pending.take() {
                    Some(request) => request,
                    None => {
                        let result = UnitStep::for_tick(world, unit).check_waypoints(check);
                        if world.has_outputs() {
                            return Break(result);
                        }
                        result
                    }
                };
                match result {
                    WaypointResult::Wait(call, after) => Continue((Some((call, ())), after)),
                    other => Break(other),
                }
            },
            |world, answer, after| {
                after.resume(UnitStep::for_tick(world, unit), answer.is_some_and(|(r, ())| r.flag()))
            },
            sim_world,
        );
        match result {
            WaypointResult::Answer(value) => return value,
            WaypointResult::Last => {
                return pm::call(
                    owner,
                    PathCall::IsPathDone { unit: crate::ids::UnitHandle::from_u64(unit) },
                    sim_world,
                )
                .flag()
            }
            wait @ WaypointResult::Wait(..) => pending = Some(wait),
        }
    }
}

#[cfg(not(test))]
mod game {
    use super::*;
    use crate::astar::pm;
    use crate::units::dop_records::RecordUpdate;

    pub fn cancel_paths(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, sim_world: &mut crate::World) {
        pm::call(
            owner,
            PathCall::CancelPaths { unit: crate::ids::UnitHandle::from_u64(unit), auto_paths: true },
            sim_world,
        );
    }

    /// `SetGroupPathGoals(path)`: a group path given to the unit as auto-waypoint location goals (replacing its
    /// location goal, or after its pending attack), its first points near its start sector skipped, the unit set
    /// moving.
    pub fn group_path_goals(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        path: &[[f32; 3]],
        sim_world: &mut crate::World,
    ) {
        use crate::units::goals::{self, QueueEntry};
        let mut delivery = GroupDelivery::Start(path);
        loop {
            match delivery.commit_in(owner, unit, sim_world) {
                Delivery::Goal { goal, keep_attack } => {
                    let entry = QueueEntry { index: 0, goal };
                    if keep_attack {
                        goals::add_goal_in(owner, unit, entry, 1, sim_world);
                    } else {
                        goals::unit_set_goal_in(owner, unit, entry, true, sim_world);
                    }
                }
                Delivery::Move => {
                    crate::units::cu_body::prepare_to_move_in(owner, crate::ids::UnitHandle::from_u64(unit), sim_world);
                    goals::refresh_both_for(owner, unit, sim_world);
                    return;
                }
                Delivery::Done => return,
            }
        }
    }

    pub fn drop_path(world: &mut crate::World, unit: u64) {
        UnitStep::for_tick(world, unit).drop_path();
    }

    /// Kill cancels the searches before clearing any route left by callbacks.
    pub fn cancel_and_drop(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, sim_world: &mut crate::World) {
        pm::call_then(
            owner,
            |_| (PathCall::CancelPaths { unit: crate::ids::UnitHandle::from_u64(unit), auto_paths: true }, ()),
            |world, _| drop_path(world, unit),
            sim_world,
        );
    }

    /// Publish the path and prepare the goal callback together. Resolving a
    /// location may replace the path or the goal before the snap.
    pub(crate) fn deliver_path(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        delivery: PathDelivery<'_>,
        sim_world: &mut crate::World,
    ) {
        if let Some(call) = publish_route(owner, unit, delivery, sim_world) {
            call.invoke_in(
                owner,
                crate::units::rust_goal::GoalArgs::Unit(crate::ids::UnitHandle::from_u64(unit)),
                sim_world,
            );
        }
    }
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
