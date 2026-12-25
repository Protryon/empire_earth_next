//! TEST ONLY (docs/RUST_PLAN.md R5b.1, tools/sim_capture.py): the path manager's record PMRQ (was
//! `EEPathRequestCapture` of EEPathManager.cpp; AI Thread cluster round 6), one per outermost call of its entry
//! points (the units', the AI's, the storm's, the physics tick's): a u32 kind, the inputs, the result, then the
//! queued searches after the call (per search: the queue, unit, goal tile, passes, request id, the machine's type,
//! revs, steps, found, step and rev limits) and every unit and request whose search left the queues during the call
//! with what it got (a unit's waypoints, path-done flag, request count, bounded tiles, goals; a request's path,
//! length and done flag). An Update that leaves nothing and finds nothing queued writes no record.
//!
//! The record reads only the manager's queues and the objects, so it is the same over any implementation of them.
//! Each caller keeps its own scope. Manager calls open theirs in `pm::call`. The two bounded
//! searches open theirs through `bounded`. Only the outermost records.

use crate::ids::{MapHandle, PathRequestId, UnitHandle};
use crate::world::game_hooks::GameWorld;
use std::sync::{Arc, Weak};

use super::pm_host::unit_id_in;
use crate::app::capture_record::Record;
use crate::astar::pm::*;
use crate::astar::request;

/// "PMRQ"
const TAG: u32 = 0x5152_4d50;

/// The entry point a record is about, its first word.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum EntryPoint {
    Path = 1,
    UnitPath = 2,
    FindPath = 3,
    FindBoundedPath = 4,
    CompletePath = 5,
    CompleteAutoPath = 6,
    CancelPaths = 7,
    CancelRequest = 8,
    Update = 9,
    PendingPaths = 10,
    RegionUpdates = 11,
    IsPathDone = 12,
    HasAutoPath = 13,
    PathGoal = 14,
    Reset = 15,
}

/// A queued search as the record writes it.
#[derive(Clone, Copy, Debug, Default)]
struct Entry {
    words: [i32; 12],
    request: Option<PathRequestId>,
}

impl Entry {
    /// `operator==`: the queue, unit, tile and request.
    fn same(&self, o: &Entry) -> bool {
        self.words[..4] == o.words[..4] && self.request == o.request
    }
}

/// Only the outer manager operation owns a record. Nested callbacks
/// receive no record, even when the queues become temporarily available.
pub(crate) struct Scope<'a> {
    installation: Weak<()>,
    // held for the scope's length (no callback reads it any more)
    #[allow(dead_code)]
    owner: &'a dyn GameWorld,
    active: Option<Arc<()>>,
    emit: bool,
    entry: EntryPoint,
    rec: Record,
    before: Vec<Entry>,
    pins: Arc<()>,
}

/// The requests that open scopes keep alive, with a mark each scope holds. A
/// scope dropped before it released them (an unwinding edit) leaves its entry
/// here for the next operation. Replacing the manager drops the whole list,
/// so a stale entry never touches a reused request index.
#[derive(Debug, Default)]
pub(super) struct Captured(Vec<(Weak<()>, Vec<PathRequestId>)>);

impl Captured {
    fn pin(&mut self, requests: Vec<PathRequestId>) -> Arc<()> {
        let scope = Arc::new(());
        if !requests.is_empty() {
            self.0.push((Arc::downgrade(&scope), requests));
        }
        scope
    }

    /// The requests whose scope is gone, to release now.
    pub(super) fn abandoned(&mut self) -> Vec<PathRequestId> {
        self.0.extract_if(.., |(scope, _)| scope.strong_count() == 0).flat_map(|(_, requests)| requests).collect()
    }
}

impl Scope<'_> {
    pub(super) fn release(&mut self, world: &mut crate::World) {
        if self.installation.strong_count() != 0 {
            for request in self.take_requests() {
                request::release_in(world, request);
            }
            self.settle(world);
        }
    }

    /// The caller has released this scope's requests.
    pub(super) fn settle(&self, world: &mut crate::World) {
        if let Some(installed) = &mut world.path_manager {
            installed.captured.0.retain(|(scope, _)| !std::ptr::eq(scope.as_ptr(), Arc::as_ptr(&self.pins)));
        }
    }

    /// Transfer the held queue references to the caller's final edit.
    /// An unwinding edit leaves them to [`Captured::abandoned`].
    pub(super) fn take_requests(&mut self) -> impl Iterator<Item = PathRequestId> + 'static {
        std::mem::take(&mut self.before).into_iter().filter_map(|e| e.request)
    }
}

fn entries(world: &crate::World, m: &PathManager) -> Vec<Entry> {
    let mut out = Vec::new();
    for q in m.queued() {
        let mut w = [0i32; 12];
        w[0] = q.queue as i32;
        w[1] = q.unit as i32;
        w[2] = q.x;
        w[3] = q.y;
        w[4] = q.passes;
        w[5] = q.request.map_or(-1, |id| request::get_in(world, id).expect("queued path request").r.id);
        match q.machine {
            None => {}
            Some(SearchId::Tile(id)) => {
                let i = crate::astar::path_search::tile_info_in(world, id, false);
                w[6..12].copy_from_slice(&[
                    i.machine_type.raw(),
                    i.revs,
                    i.steps,
                    i32::from(i.found),
                    i.max_revs,
                    i.rev_limit,
                ]);
            }
            Some(SearchId::Graph(id)) => {
                let i = crate::astar::graph_search::graph_info_in(world, id);
                w[6..12].copy_from_slice(&[
                    i.machine_type.raw(),
                    i.revs,
                    i.steps,
                    i32::from(i.found),
                    i.max_revs,
                    i.rev_limit,
                ]);
            }
        }
        out.push(Entry { words: w, request: q.request });
    }
    out
}

/// Resolve the held unit, waypoints and current goal as one snapshot.
fn write_unit(rec: &mut Record, world: &crate::World, id: u32) {
    let unit = if id == u32::MAX { None } else { super::pm_host::resolve(world, id) };
    rec.u32(if unit.is_some() { id } else { u32::MAX });
    let Some(unit) = unit else {
        return;
    };
    if let Some(path) = world.units().get_by_handle(unit).and_then(|u| u.waypoints.as_deref()) {
        rec.u32(path.len() as u32);
        for [x, y, z] in path.locations() {
            rec.f32(x);
            rec.f32(y);
            rec.f32(z);
        }
    } else {
        rec.u32(0);
    }
    let Some(facts) = super::pm_apply::capture_facts_in(world, unit) else {
        return;
    };
    rec.u32(u32::from(facts.done));
    rec.i32(facts.requests);
    rec.u32(facts.bounded);
    rec.u32(facts.queued);
    rec.i32(facts.kind);
    let (x, y) = facts.xy;
    rec.f32(x);
    rec.f32(y);
}

/// `Request(request)`: its id, path, length and done flag (-1 alone for none).
fn write_request(world: &crate::World, rec: &mut Record, request: Option<PathRequestId>) {
    let Some(request) = request else {
        rec.i32(-1);
        return;
    };
    let r = request::get_in(world, request).expect("live path request handle");
    rec.i32(r.r.id);
    rec.u32(r.path.len() as u32);
    for t in &r.path {
        rec.i32(t[0]);
        rec.i32(t[1]);
    }
    rec.i32(r.r.length);
    rec.u32(u32::from(r.r.done));
}

fn open<'a>(
    world: &mut crate::World,
    owner: &'a dyn GameWorld,
    m: &PathManager,
    entry: EntryPoint,
    inputs: impl FnOnce(&crate::World, &mut Record),
) -> Option<Scope<'a>> {
    let installed = world.path_manager.as_mut()?;
    let (active, recording) = installed.begin_capture()?;
    let installation = installed.generation();
    let mut rec = Record::for_recording(TAG, recording);
    rec.u32(entry as u32);
    // Capture inputs and retain the same queue generation until the closing
    // snapshot. No capture output or host callback runs during this borrow.
    let before = entries(world, m);
    inputs(world, &mut rec);
    let requests: Vec<_> = before.iter().filter_map(|e| e.request).collect();
    for &request in &requests {
        request::reference_in(world, request);
    }
    let pins = world.path_manager.as_mut()?.captured.pin(requests);
    Some(Scope { installation, pins, owner, active: Some(active), emit: false, entry, rec, before })
}

pub(super) fn open_update<'a>(
    world: &mut crate::World,
    m: &PathManager,
    owner: &'a dyn GameWorld,
) -> Option<Scope<'a>> {
    open(world, owner, m, EntryPoint::Update, |_, _| {})
}

impl Scope<'_> {
    /// Snapshot the final queue state under the operation's last borrow.
    /// The scope retains the old requests until the writer returns.
    pub(super) fn finish(&mut self, world: &crate::World, m: &PathManager, result: Option<(&PathCall, &PathReply)>) {
        drop(self.active.take());
        self.emit = close_in(world, self, m, result);
    }

    pub(super) fn commit(&self, world: &mut crate::World) {
        if self.emit {
            self.rec.commit_in(world);
        }
    }
}

/// Serialize one queue generation while it is still borrowed. Only the
/// caller may commit it, after all world and queue borrows have ended.
fn close_in(world: &crate::World, s: &mut Scope<'_>, m: &PathManager, result: Option<(&PathCall, &PathReply)>) -> bool {
    if let Some((c, reply)) = result {
        let r = &mut s.rec;
        match (c, *reply) {
            (PathCall::HasAutoPath { .. } | PathCall::IsPathDone { .. }, PathReply::Flag(f)) => r.u32(u32::from(f)),
            (PathCall::PathGoal { .. }, PathReply::Goal(goal)) => {
                let (x, y) = goal.unwrap_or((0, 0));
                r.u32(u32::from(goal.is_none()));
                r.i32(x);
                r.i32(y);
            }
            (PathCall::RequestPath { .. }, PathReply::Request(request)) => write_request(world, r, request),
            _ => {}
        }
    }
    let after = entries(world, m);
    let left: Vec<Entry> = s.before.iter().filter(|b| !after.iter().any(|a| a.same(b))).copied().collect();
    if s.entry != EntryPoint::Update || !s.before.is_empty() || !after.is_empty() {
        s.rec.u32(0x2d2d_2d2d);
        s.rec.u32(after.len() as u32);
        for e in &after {
            for w in e.words {
                s.rec.i32(w);
            }
        }
        s.rec.u32(left.len() as u32);
        for e in &left {
            for w in e.words {
                s.rec.i32(w);
            }
            write_unit(&mut s.rec, world, e.words[1] as u32);
            if e.request.is_some() {
                write_request(world, &mut s.rec, e.request);
            }
        }
        true
    } else {
        false
    }
}

/// Begin the outer call's record before yielding to its implementation.
pub(crate) fn open_call<'a>(
    world: &mut crate::World,
    m: &PathManager,
    owner: &'a dyn GameWorld,
    c: &PathCall,
) -> Option<Scope<'a>> {
    use PathCall as C;
    let entry = match c {
        C::Reset => EntryPoint::Reset,
        C::RequestPendingPaths => EntryPoint::PendingPaths,
        C::SetRegionUpdates { .. } => EntryPoint::RegionUpdates,
        C::CancelPaths { .. } => EntryPoint::CancelPaths,
        C::CancelAutoPathRequest { .. } => EntryPoint::CancelRequest,
        C::CompletePath { .. } => EntryPoint::CompletePath,
        C::CompleteAutoPath { .. } => EntryPoint::CompleteAutoPath,
        C::HasAutoPath { .. } => EntryPoint::HasAutoPath,
        C::IsPathDone { .. } => EntryPoint::IsPathDone,
        C::PathGoal { .. } => EntryPoint::PathGoal,
        C::RequestPath { .. } => EntryPoint::Path,
        C::RequestUnitPath { .. } => EntryPoint::UnitPath,
        _ => return None,
    };
    open(world, owner, m, entry, |world, rec| {
        let tile = |r: &mut Record, t: (i32, i32)| {
            r.i32(t.0);
            r.i32(t.1);
        };
        match *c {
            C::RequestPendingPaths => {
                rec.u32(m.pending.len() as u32);
                for p in &m.pending {
                    rec.u32(p.unit.raw());
                    rec.i32(p.tile.0);
                    rec.i32(p.tile.1);
                }
            }
            C::SetRegionUpdates { on, now } => {
                rec.u32(u32::from(on));
                rec.u32(u32::from(now));
                rec.u32(u32::from(m.updating_regions));
                rec.u32(m.next_region_time);
            }
            C::CancelPaths { unit, auto_paths } => {
                rec.u32(unit_id_in(world, unit));
                rec.u32(u32::from(auto_paths));
            }
            C::CancelAutoPathRequest { request } | C::CompleteAutoPath { request } => {
                write_request(world, rec, Some(request))
            }
            C::CompletePath { unit } => {
                let id = unit_id_in(world, unit);
                rec.u32(id);
                write_unit(rec, world, id);
            }
            C::HasAutoPath { unit } | C::IsPathDone { unit } | C::PathGoal { unit } => rec.u32(unit_id_in(world, unit)),
            C::RequestPath { player, from, to, flags, kind, revs, modifier, unlimited } => {
                rec.u32(player as u32);
                tile(rec, from);
                tile(rec, to);
                rec.i32(i64::from(flags.player) as i32);
                for b in flags.flags {
                    rec.u32(u32::from(b));
                }
                rec.i32(kind.raw());
                rec.i32(revs as i32);
                rec.u32(u32::from(modifier.is_some()));
                rec.u32(u32::from(unlimited));
            }
            C::RequestUnitPath { unit, from, to, unlimited, revs, graph, modifier, arg8 } => {
                let id = unit_id_in(world, unit);
                rec.u32(id);
                tile(rec, from);
                tile(rec, to);
                rec.u32(u32::from(unlimited));
                rec.i32(revs as i32);
                rec.u32(u32::from(graph));
                rec.u32(u32::from(modifier.is_some()));
                rec.u32(u32::from(arg8));
                write_unit(rec, world, id);
            }
            _ => {}
        }
    })
}

/// Keep the scope local while the manager remains available to callbacks.
#[allow(clippy::too_many_arguments)]
pub(super) fn bounded<I, R>(
    owner: &dyn GameWorld,
    entry: EntryPoint,
    unit: Option<UnitHandle>,
    tiles: [(i32, i32); 2],
    select_map: impl FnOnce(&crate::World) -> (Option<MapHandle>, I),
    inputs: impl FnOnce(u32, &mut Record),
    search: impl FnOnce(&mut dyn PathHost, super::pm_bounded::BoundedRoute, Option<&mut Record>, &mut crate::World) -> R,
    sim_world: &mut crate::World,
) -> (I, Option<R>) {
    let ((route, input), prepared) = prepare_path_with_input(
        owner,
        |world| {
            let (map, input) = select_map(world);
            let route = world.path_manager.as_ref().map(|_| super::pm_bounded::BoundedRoute::read(world, map, tiles));
            (route, input)
        },
        |world, m, _, _| open(world, owner, m, entry, |world, rec| inputs(unit_id_in(world, unit), rec)),
        sim_world,
    );
    let (Some(route), Some(Prepared { mut host, queues })) = (route, prepared) else {
        return (input, None);
    };
    let Some(mut scope) = queues.and_then(|(_, scope)| scope) else {
        return (input, Some(search(&mut host, route, None, sim_world)));
    };
    let result = search(&mut host, route, Some(&mut scope.rec), sim_world);
    if scope.installation.strong_count() == 0 {
        return (input, Some(result));
    }
    // Reacquiring the queue and taking its closing snapshot are one edit.
    // Keep it unavailable until the writer and release of retained requests finish.
    if let Some((_, _running, ())) =
        prepare_path(owner, |world, m, _| scope.finish(world, m, None), sim_world).and_then(Prepared::into_manager)
    {
        scope.commit(sim_world);
        scope.release(sim_world);
    }
    (input, Some(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_match_by_queue_unit_tile_and_request() {
        let a =
            Entry { words: [0, 7, 3, 4, 1, 9, 2, 5, 6, 1, 8, 8], request: Some(PathRequestId::from_parts(0x10, 1)) };
        let mut b = a;
        b.words[4..].copy_from_slice(&[9, 9, 9, 9, 9, 9, 9, 9]);
        assert!(a.same(&b), "the search's progress is not its identity");
        b.request = Some(PathRequestId::from_parts(0x20, 1));
        assert!(!a.same(&b));
        let mut c = a;
        c.words[2] = 5;
        assert!(!a.same(&c));
    }

    fn close(mut scope: Scope<'_>, m: &PathManager, result: Option<(&PathCall, &PathReply)>) {
        let owner = scope.owner;
        owner.inspect(|world| scope.finish(world, m, result));
        owner.update(|world| scope.commit(world));
    }

    #[test]
    fn complete_path_captures_a_held_unit_and_its_waypoints_in_wire_order() {
        use crate::app::capture::{record_bytes, tests::recorded_on};
        use crate::units::waypoints::{EeUnitsWaypoint, EeUnitsWaypoints};
        let owner: &dyn GameWorld = &crate::world::game_hooks::TestOwner::default();
        let unit = owner.update(|world| {
            install(world);
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.unit_id = 7;
            u.complex.num_path_requests = 3;
            u.complex.is_path_done = true;
            let mut path = Box::<EeUnitsWaypoints>::default();
            path.push_back(EeUnitsWaypoint { location: [1.25, -2., 0.], distance: 1., start_distance: 0. });
            u.waypoints = Some(path);
            let (_, handle) = world.units_mut().insert(u, false);
            world.unit_ids.register(7, handle);
            assert!(world.unit_ids.unregister(7, handle));
            handle
        });
        let m = PathManager::default();
        let recording = owner.inspect(|world| world.shared.recording.clone());
        let bytes = recorded_on("path", recording, |_| {
            let call = PathCall::CompletePath { unit: Some(unit) };
            let scope = owner.update(|world| open_call(world, &m, owner, &call)).unwrap();
            close(scope, &m, Some((&call, &PathReply::Done)));
        });
        let words = [
            EntryPoint::CompletePath as u32,
            7,
            7,
            1,
            1.25f32.to_bits(),
            (-2f32).to_bits(),
            0,
            1,
            3,
            0,
            0,
            u32::MAX,
            0,
            0,
            0x2d2d_2d2d,
            0,
            0,
        ];
        let payload = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        assert_eq!(bytes, record_bytes(TAG, &payload));
    }

    #[test]
    fn manager_callbacks_are_suppressed_only_for_their_own_installation() {
        use crate::app::capture::{record_bytes, tests::recorded_on};
        use crate::world::game_hooks::TestOwner;
        let owner: &dyn GameWorld = &TestOwner::default();
        let other: &dyn GameWorld = &TestOwner::default();
        owner.update(install);
        other.update(install);
        let m = PathManager::default();
        let mut inner = Vec::new();
        let bytes = recorded_on("outer", owner.inspect(|w| w.shared.recording.clone()), |_| {
            assert!(owner.update(|world| open_call(world, &m, owner, &PathCall::Clear)).is_none());
            let reset = || owner.update(|world| open_call(world, &m, owner, &PathCall::Reset));
            let scope = reset().unwrap();
            assert!(reset().is_none());
            inner = recorded_on("other", other.inspect(|w| w.shared.recording.clone()), |_| {
                let own = other.update(|world| open_call(world, &m, other, &PathCall::Reset)).unwrap();
                close(own, &m, Some((&PathCall::Reset, &PathReply::Done)));
            });
            assert!(owner.update(|world| open_update(world, &m, owner)).is_none());
            close(scope, &m, Some((&PathCall::Reset, &PathReply::Done)));

            // The sink survives replacement. A stale guard must neither
            // suppress a fresh command nor release the fresh scope on drop.
            let stale = reset().unwrap();
            owner.update(|world| {
                world.path_manager = None;
                install(world);
            });
            let fresh = reset().unwrap();
            drop(stale);
            assert!(reset().is_none());
            drop(fresh);
            assert!(reset().is_some());
        });
        let payload =
            [EntryPoint::Reset as u32, 0x2d2d_2d2d, 0, 0].into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        assert_eq!(bytes, record_bytes(TAG, &payload));
        assert_eq!(inner, bytes);
    }
}
