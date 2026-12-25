//! The path manager's bounded searches and a finished tile search's result (EEPathManager.cpp), the C++ bodies in
//! their order over the manager's host: `TryShortPath` (the short search before a tile search), `FindPath` (the
//! wall manager's and the storm's bounded path), `FindBoundedPath` (`EEUnitClass`'s), `FinishPath` with
//! `FinishFoundPath` and `FinishFailedPath` (the path found so far joined through a short detour), and the
//! splicing between them: `TrimPath`, `AppendWaypoints`, `JoinPaths`, `RunBoundedPath` (the decisions are
//! `path_splice.rs`'s). The PMSP records (TEST ONLY) are written here in the C++'s layout and committed through
//! the host. The bounded machine, its goal and modifiers, the units and the C++ vectors stay the host's.

use crate::astar::kinds::MachineType;
use crate::astar::path_search::{BoundedBudget, ShortPath, ShortStep, TileResult, TileWalker};
use crate::astar::path_splice::{
    append_waypoints, bounds_around, detour_join_count, join_paths, trim_index, um_floor, EePathBounds, EePathPoint,
};
use crate::astar::pm::PathHost;
use crate::astar::pm_host::PathDelivery;
use crate::astar::search_pool::TileSearchId;
use crate::ids::{MapHandle, UnitHandle};

const PMSP: u32 = 0x5053_4d50;

/// What a PMSP record is about, its first word.
#[derive(Clone, Copy)]
enum Splice {
    Trim = 1,
    Append = 2,
    Join = 3,
    Detour = 4,
    ShortPath = 5,
    FailedBounds = 6,
}

/// A PMSP record (TEST ONLY): kept only while the capture is on.
struct Record {
    on: bool,
    data: Vec<u8>,
}

impl Record {
    fn new(host: &mut dyn PathHost, on: bool) -> Record {
        Record { on: on && host.recording(), data: Vec::new() }
    }
    fn splice(&mut self, splice: Splice) {
        self.u32(splice as u32);
    }
    fn u32(&mut self, v: u32) {
        self.data.extend_from_slice(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.data.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.data.extend_from_slice(&v.to_bits().to_le_bytes());
    }
    /// `EEPathCapturePoints` / `EEPathCaptureWaypoints`: the count, then x, y, z
    fn points(&mut self, p: &[EePathPoint]) {
        self.u32(p.len() as u32);
        for q in p {
            self.f32(q.x);
            self.f32(q.y);
            self.f32(q.z);
        }
    }
    /// `EEPathCaptureBounds`: top, left, bottom, right
    fn bounds(&mut self, b: &EePathBounds) {
        for v in [b.top, b.left, b.bottom, b.right] {
            self.i32(v);
        }
    }
    fn commit(self, host: &mut dyn PathHost, sim_world: &mut crate::World) {
        if self.on {
            host.commit_record(PMSP, &self.data, sim_world);
        }
    }
}

/// `TrimPath`: the path cut from its last point on the unit's tile on (the part walked), the unit's path dropped.
pub fn trim_path(
    host: &mut dyn PathHost,
    unit: UnitHandle,
    path: &mut Vec<EePathPoint>,
    sim_world: &mut crate::World,
) -> bool {
    let position = host.path_position(unit, None, sim_world);
    trim_at(host, unit, path, position, sim_world)
}
fn trim_at(
    host: &mut dyn PathHost,
    unit: UnitHandle,
    path: &mut Vec<EePathPoint>,
    position: crate::astar::pm_host::PathPosition,
    sim_world: &mut crate::World,
) -> bool {
    let waypoints = position.count;
    let (x, y) = position.location;
    let mut rec = Record::new(host, true);
    if rec.on {
        rec.splice(Splice::Trim);
        rec.u32(waypoints as u32);
        rec.f32(x);
        rec.f32(y);
        rec.points(path);
    }
    let mut result = false;
    if let Some(cut) = trim_index(path, waypoints, x, y) {
        result = true;
        path.truncate(cut);
        host.deliver_path(unit, PathDelivery::Discard, sim_world);
    }
    if rec.on {
        rec.u32(result as u32);
        rec.u32(path.len() as u32);
    }
    rec.commit(host, sim_world);
    result
}

/// `AppendWaypoints`: unless `TrimPath` cuts the path, the unit's waypoints after it, then its path dropped.
pub fn append_unit_waypoints(
    host: &mut dyn PathHost,
    unit: UnitHandle,
    path: &mut Vec<EePathPoint>,
    sim_world: &mut crate::World,
) {
    let mut rec = Record::new(host, true);
    let mut waypoints = Vec::new();
    let position = host.path_position(unit, Some(&mut waypoints), sim_world);
    if rec.on {
        rec.splice(Splice::Append);
        rec.points(path);
        rec.points(&waypoints);
    }
    if trim_at(host, unit, path, position, sim_world) {
        if rec.on {
            rec.u32(1);
        }
        rec.commit(host, sim_world);
        return;
    }
    append_waypoints(path, &waypoints);
    if rec.on {
        rec.u32(0);
        rec.points(path);
    }
    rec.commit(host, sim_world);
    if !path.is_empty() {
        host.deliver_path(unit, PathDelivery::Discard, sim_world);
    }
}

/// `JoinPaths` (its out path always given here): the path up to its point `count` from the end, then the detour.
fn join(
    host: &mut dyn PathHost,
    path: &[EePathPoint],
    detour: &[EePathPoint],
    out: &mut Vec<EePathPoint>,
    count: usize,
    sim_world: &mut crate::World,
) -> bool {
    let mut rec = Record::new(host, true);
    if rec.on {
        rec.splice(Splice::Join);
        rec.points(path);
        rec.points(detour);
        rec.i32(count as i32);
    }
    let mut result = false;
    if !detour.is_empty() {
        if let Some(joined) = join_paths(path, detour, count) {
            out.extend(joined);
            result = true;
        }
    }
    if rec.on {
        rec.u32(result as u32);
        rec.points(out);
    }
    rec.commit(host, sim_world);
    result
}

/// `FinishPath`: a failed path unless the goal accepted the nearest tile and did not take it. No unit (a request's
/// search): nothing to apply.
pub fn finish_path(host: &mut dyn PathHost, machine: TileSearchId, walker: TileWalker, sim_world: &mut crate::World) {
    if let Some(result) = host.tile_result(machine, walker, sim_world) {
        deliver(host, machine, result, sim_world);
    }
}

pub(super) fn deliver(
    host: &mut dyn PathHost,
    machine: TileSearchId,
    result: TileResult,
    sim_world: &mut crate::World,
) {
    match result {
        TileResult::Found { unit, points } => host.deliver_path(unit, PathDelivery::Found(&points), sim_world),
        TileResult::Failed { unit, points, position } => {
            finish_failed_path(host, machine, unit, points, position, sim_world)
        }
    }
}

/// Join a failed search through a bounded detour or append the remaining waypoints.
fn finish_failed_path(
    host: &mut dyn PathHost,
    machine: TileSearchId,
    unit: UnitHandle,
    mut path: Vec<EePathPoint>,
    mut position: super::pm_host::PathPosition,
    sim_world: &mut crate::World,
) {
    let mut joined = Vec::new();
    let waypoints = position.count;
    if path.len() > waypoints && waypoints > 0 {
        let from = position.tile;
        let p = path[path.len() - waypoints];
        let to = (um_floor(p.x), um_floor(p.y));
        let (dx, dy) = (from.0.wrapping_sub(to.0), from.1.wrapping_sub(to.1));
        if dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) <= 2 {
            trim_path(host, unit, &mut path, sim_world);
            position = host.path_position(unit, None, sim_world);
        }
    }
    let detour_wanted = position.first.is_some_and(|(x, y)| {
        if path.len() > 4 {
            true
        } else if path.is_empty() {
            false
        } else {
            let t = position.tile;
            um_floor(x).wrapping_sub(t.0).wrapping_abs() > 1 || um_floor(y).wrapping_sub(t.1).wrapping_abs() > 1
        }
    });
    if !detour_wanted {
        append_unit_waypoints(host, unit, &mut path, sim_world);
        host.deliver_path(unit, PathDelivery::Failed(&path), sim_world);
    } else {
        let map = host.prepare_detour(sim_world);
        let count = path.len().min(10);
        let p = path[path.len() - count];
        let to = (um_floor(p.x), um_floor(p.y));
        // Cleanup may have moved the walker or replaced the terrain.
        let current = host.path_position(unit, None, sim_world);
        let from = current.tile;
        let size = if map.is_none() { 0 } else { current.extent };
        let bounds = bounds_around(from, 26, size);
        let mut rec = Record::new(host, true);
        if rec.on {
            rec.splice(Splice::FailedBounds);
            rec.i32(from.0);
            rec.i32(from.1);
            rec.i32(size);
            rec.bounds(&bounds);
        }
        rec.commit(host, sim_world);
        let mut done = false;
        // one detour list: the goal's GetPoints appends, so a second call after a failed join doubles it, as in
        // the C++
        let mut detour: Vec<EePathPoint> = Vec::new();
        // RunBoundedPath(50)
        if host.run_detour(machine, bounds, unit, [from, to], sim_world) {
            detour.extend(host.detour_points(sim_world));
            done = join(host, &path, &detour, &mut joined, count, sim_world);
        }
        if !done && !path.is_empty() {
            detour.extend(host.detour_points(sim_world));
            if !detour.is_empty() {
                let index = detour_join_count(&path, &detour);
                let mut rec = Record::new(host, true);
                if rec.on {
                    rec.splice(Splice::Detour);
                    rec.points(&path);
                    rec.points(&detour);
                    rec.i32(index.map_or(-1, |i| i as i32));
                }
                rec.commit(host, sim_world);
                if let Some(index) = index {
                    done = join(host, &path, &detour, &mut joined, index, sim_world);
                }
            }
            if !done {
                append_unit_waypoints(host, unit, &mut path, sim_world);
                host.deliver_path(unit, PathDelivery::Detour { points: &path, replace: false }, sim_world);
            }
        }
        if done {
            host.deliver_path(unit, PathDelivery::Detour { points: &joined, replace: true }, sim_world);
        }
        host.reset_bounded(sim_world);
        host.deliver_path(unit, PathDelivery::AfterReset, sim_world);
    }
}

/// `TryShortPath`: a short bounded search toward `to` (a few steps, more with the queue and the distance), its
/// result given to the unit; `to` becomes the tile reached. The goal's took-nearest flag.
pub(super) fn try_short_path(
    host: &mut dyn PathHost,
    request: ShortPath,
    step: ShortStep,
    lifetimes: Option<(&std::sync::Weak<()>, &std::sync::Weak<()>)>,
    sim_world: &mut crate::World,
) -> Option<(bool, (i32, i32))> {
    let retired = || lifetimes.is_some_and(|(manager, _)| manager.strong_count() == 0);
    let cleared = || lifetimes.is_some_and(|(_, slot)| slot.strong_count() == 0);
    let ShortPath { unit, spec, tiles: [from, to], queued } = request;
    // A reset normally drops the goal itself. During ASRN the machine
    // was detached, so the callback could retire only its slot. Its
    // original handle is still private and must be discarded first.
    let abort = |sim_world: &mut crate::World, host: &mut dyn PathHost, detached: Option<TileSearchId>| {
        if retired() {
            return true;
        }
        if !cleared() {
            return false;
        }
        if let Some(machine) = detached {
            host.delete_tile(machine, sim_world);
        }
        if let Some(unit) = unit.filter(|_| !retired()) {
            host.unit_reference(unit, false, sim_world);
        }
        true
    };
    let machine = match step {
        ShortStep::Start => {
            let machine = host.prepare_bounded(spec.map, sim_world);
            if retired() || cleared() {
                return None;
            }
            let machine = machine?;
            host.bind_bounded(unit, spec.kind, None, None, sim_world);
            if retired() || cleared() {
                return None;
            }
            if let Some(unit) = unit {
                host.unit_reference(unit, true, sim_world);
            }
            let revs = request.revs();
            let (_, size) = host.bounded_window(spec.map, [from, to], BoundedBudget::Short(revs), sim_world);
            let bounds = bounds_around(from, revs.wrapping_add(1), size);
            let mut rec = Record::new(host, true);
            if rec.on {
                rec.splice(Splice::ShortPath);
                for v in [queued, from.0, from.1, to.0, to.1, size, revs] {
                    rec.i32(v);
                }
                rec.bounds(&bounds);
            }
            rec.commit(host, sim_world);
            if abort(sim_world, host, None) {
                return None;
            }
            if !host.run_bounded(Some(bounds), sim_world) || abort(sim_world, host, Some(machine)) {
                return None;
            }
            finish_path(host, machine, TileWalker::Short(unit), sim_world);
            machine
        }
        ShortStep::Deliver(machine, result) => {
            deliver(host, machine, result, sim_world);
            machine
        }
    };
    if abort(sim_world, host, None) {
        return None;
    }
    let result = host.short_result(machine, unit, sim_world);
    if retired() {
        return None;
    }
    if let Some(unit) = unit {
        host.unit_reference(unit, false, sim_world);
    }
    Some(result)
}

/// Keep the requested map (or none) for machine reuse.
/// The clamped endpoints drive the search, but its window still grows
/// from the original start, even when it lies outside the map.
pub(super) struct BoundedRoute {
    map: Option<MapHandle>,
    raw_from: (i32, i32),
    tiles: [(i32, i32); 2],
}

impl BoundedRoute {
    pub(super) fn read(world: &crate::World, map: Option<MapHandle>, tiles: [(i32, i32); 2]) -> Self {
        Self { map, raw_from: tiles[0], tiles: super::pm::Endpoints::read(world, map, tiles).tiles }
    }
}

/// Search the admitted route, deriving an empty window from the original
/// start. Return the path and optional visited tiles before resetting the machine.
pub(super) fn find_path(
    host: &mut dyn PathHost,
    route: BoundedRoute,
    search: super::pm_entry::WindowSearch,
    sim_world: &mut crate::World,
) -> (Vec<crate::astar::continent_grid::TilePoint>, Vec<crate::astar::continent_grid::TilePoint>) {
    let super::pm_entry::WindowSearch { unit, window, kind, revs, modifier, visited, .. } = search;
    let mut b = [window.bottom, window.left, window.right, window.top];
    let revs = i64::from(revs);
    let BoundedRoute { map, raw_from, tiles: [from, to] } = route;
    host.prepare_bounded(map, sim_world);
    host.bind_bounded(unit, kind, modifier, None, sim_world);
    let (revs, size) = host.bounded_window(map, [from, to], BoundedBudget::Find { unit, requested: revs }, sim_world);
    // the window grows from the unclamped start (bottom, left, right, top)
    if b[1] == b[2] || b[0] == b[3] {
        b[3] = raw_from.1.wrapping_sub(revs).wrapping_sub(1);
        if b[3] <= 0 {
            b[3] = 0;
        }
        b[1] = raw_from.0.wrapping_sub(revs).wrapping_sub(1);
        if b[1] <= 0 {
            b[1] = 0;
        }
        let last = size.wrapping_sub(1);
        b[2] = raw_from.0.wrapping_add(1).wrapping_add(revs);
        if b[2] >= last {
            b[2] = last;
        }
        b[0] = raw_from.1.wrapping_add(1).wrapping_add(revs);
        if b[0] >= last {
            b[0] = last;
        }
    }
    if !host.run_bounded(Some(EePathBounds { top: b[3], left: b[1], bottom: b[0], right: b[2] }), sim_world) {
        return Default::default();
    }
    host.bounded_path(visited, sim_world)
}

/// `FindBoundedPath`: a bounded search within `margin` tiles of `from`; when it reaches `to`, its path (start
/// first). Returns the path and whether it reached `to`.
pub(super) fn find_bounded_path(
    host: &mut dyn PathHost,
    unit: Option<UnitHandle>,
    route: BoundedRoute,
    kind: MachineType,
    margin: i32,
    sim_world: &mut crate::World,
) -> (bool, Vec<EePathPoint>) {
    let BoundedRoute { map, raw_from, tiles: [from, to] } = route;
    host.prepare_bounded(map, sim_world);
    let Some(machine) = host.prepare_bounded(map, sim_world) else { return (false, Vec::new()) };
    let window = super::path_search::MarginWindow { map, raw_from, limit: margin, tiles: [from, to] };
    host.bind_bounded(unit, kind, None, Some(window), sim_world);
    if !host.run_bounded(None, sim_world) {
        return (false, Vec::new());
    }
    let (path, tile) = host.finish_bounded(machine, sim_world);
    let reached = tile == to;
    let out: Vec<EePathPoint> = if reached { path.iter().rev().copied().collect() } else { Vec::new() };
    (reached, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::astar::pm::tests::Fake;
    fn p(x: f32, y: f32) -> EePathPoint {
        EePathPoint { x, y, z: 0.0 }
    }

    fn word(b: &[u8], k: usize) -> u32 {
        u32::from_le_bytes([b[4 * k], b[4 * k + 1], b[4 * k + 2], b[4 * k + 3]])
    }

    /// TrimPath's record: kind, waypoints, location, the path, then the result and the length; the unit's path
    /// dropped when cut.
    #[test]
    fn trim_records_and_cuts() {
        let sim_world = &mut crate::World::new();
        let mut host = Fake::capture(vec![p(9.5, 9.5)], (2.7, 2.1));
        let mut path = vec![p(1.5, 1.5), p(2.5, 2.5), p(2.2, 2.9), p(5.5, 5.5)];
        assert!(trim_path(&mut host, UnitHandle::fixture(1), &mut path, sim_world));
        assert_eq!(path.len(), 2);
        assert_eq!(host.dropped, 1);
        let r = &host.records[0];
        assert_eq!(word(r, 0), Splice::Trim as u32);
        assert_eq!(word(r, 1), 1);
        assert_eq!(f32::from_bits(word(r, 2)), 2.7);
        assert_eq!(word(r, 4), 4);
        assert_eq!(r.len(), 4 * (5 + 12 + 2));
        assert_eq!(word(r, 17), 1);
        assert_eq!(word(r, 18), 2);
    }

    /// AppendWaypoints: TrimPath's record first, then its own; the waypoints after the path, the unit's path
    /// dropped.
    #[test]
    fn append_after_no_trim() {
        let sim_world = &mut crate::World::new();
        let mut host = Fake::capture(vec![p(7.5, 7.5), p(8.5, 8.5)], (0.5, 0.5));
        let mut path = vec![p(1.5, 1.5)];
        append_unit_waypoints(&mut host, UnitHandle::fixture(1), &mut path, sim_world);
        assert_eq!(path, vec![p(1.5, 1.5), p(8.5, 8.5), p(7.5, 7.5)]);
        assert_eq!(host.dropped, 1);
        assert_eq!(host.records.len(), 2);
        assert_eq!(word(&host.records[0], 0), Splice::Trim as u32);
        let r = &host.records[1];
        assert_eq!(word(r, 0), Splice::Append as u32);
        // kind, the path (1 point), the waypoints (2), the trim flag, the path after (3)
        assert_eq!(r.len(), 4 * (1 + 4 + 7 + 1 + 10));
        assert_eq!(word(r, 12), 0);
    }

    /// JoinPaths' record and result.
    #[test]
    fn join_records() {
        let mut host = Fake::capture(Vec::new(), (0.0, 0.0));
        let path = [p(0.5, 0.5), p(1.5, 1.5), p(2.5, 2.5)];
        let mut out = Vec::new();
        assert!(join(&mut host, &path, &[p(1.9, 1.1), p(4.5, 4.5)], &mut out, 2, &mut crate::World::new()));
        assert_eq!(out, vec![p(0.5, 0.5), p(1.9, 1.1), p(4.5, 4.5)]);
        let r = &host.records[0];
        assert_eq!(word(r, 0), Splice::Join as u32);
        assert_eq!(word(r, 1 + 10 + 7), 2);
        assert_eq!(word(r, 1 + 10 + 7 + 1), 1);
        assert!(!join(&mut host, &path, &[], &mut Vec::new(), 1, &mut crate::World::new()));
    }

    /// A request's search has no unit: FinishPath applies nothing to one (the original's node held a pointer; a
    /// dead unit's id resolves to 0 in the port, so 0 reaches here).
    #[test]
    fn a_unit_less_finish_applies_nothing() {
        let sim_world = &mut crate::World::new();
        let mut host = Fake::capture(vec![p(1.5, 1.5)], (0.0, 0.0));
        finish_path(&mut host, TileSearchId::fixture(9), TileWalker::Short(None), sim_world);
        assert_eq!(host.unit_ops, 0);
        assert_eq!(host.dropped, 0);
        assert!(host.records.is_empty());
    }
}
