//! The path requests (`EEAutoPathRequest`, a C++ class of EEPathManager.cpp until the paths lane's round 2): a
//! player's graph path request between two tiles with its walker flags, its found path (the sub sectors' tiles),
//! its summed length and whether it is done. A request is a Rust record behind the `EEAutoPathRequest*` handle the
//! C++ keeps (an opaque type: ee/EEAutoPathRequest.h), reference counted as the `UReferenceCounter` was (one
//! reference at creation, freed at the last `Dereference`).
//!
//! Also the owners waiting for a loaded request (`EEAwaitAutoPathRequest`: the saved game's graph searches give
//! their requests back at the loaded game's first tick) and the request's saved record (`EESaveAutoPathRequest`,
//! `EELoadAutoPathRequest`; save 0.277).

use std::collections::BTreeMap;

use crate::astar::pm::{EePathRequestRecord, RequestRecord};
use crate::ids::{PathRequestId, UnitHandle};
use crate::world::game_hooks::GameWorld;

/// `EECPASGFlags`' layout (ee/EECPASGFlags.h): the player and the 17 walker flags.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EePathAsgFlags {
    pub player: i32,
    pub flags: [bool; 17],
}

/// A request: its reference count and its fields (the saved record's) and path.
#[derive(Debug)]
pub struct PathRequest {
    refs: u32,
    pub r: EePathRequestRecord,
    pub path: Vec<[i32; 2]>,
}

#[cfg(test)]
fn with_request<R>(owner: &dyn GameWorld, id: PathRequestId, f: impl FnOnce(&PathRequest) -> R) -> Option<R> {
    owner.inspect(|w| get_in(w, id).map(f))
}

pub(crate) fn get_in(world: &crate::World, id: PathRequestId) -> Option<&PathRequest> {
    world.path_requests.get(id)
}

pub(super) fn reference_in(world: &mut crate::World, id: impl Into<Option<PathRequestId>>) {
    if let Some(q) = id.into().and_then(|id| world.path_requests.get_mut(id)) {
        q.refs = q.refs.wrapping_add(1);
    }
}

/// Release a request from the arena that owns the caller's route list.
/// Removing a path only drops its record and tiles. It cannot invoke callbacks.
pub(crate) fn release_in(world: &mut crate::World, id: impl Into<Option<PathRequestId>>) {
    let Some(id) = id.into() else { return };
    let Some(q) = world.path_requests.get_mut(id) else { return };
    q.refs = q.refs.wrapping_sub(1);
    if q.refs == 0 {
        world.path_requests.remove(id);
    }
}

/// Consume a completed route's caller reference. A still-running request
/// remains installed. Other owners retain their own view of the path.
pub fn take_completed(world: &mut crate::World, id: PathRequestId) -> Option<Vec<[i32; 2]>> {
    let path = world.path_requests.get_mut(id)?;
    if !path.r.done {
        return None;
    }
    let tiles = if path.refs == 1 { std::mem::take(&mut path.path) } else { path.path.clone() };
    release_in(world, id);
    Some(tiles)
}

/// `new EEAutoPathRequest(id, player, from, to, flags)`: not done, no path; the flags' player 0 (the copy
/// constructor's) -> its key (one reference, the caller's).
#[cfg(test)]
pub fn new(
    owner: &dyn GameWorld,
    id: i32,
    player: i32,
    from: [i32; 2],
    to: [i32; 2],
    flags: &[bool; 17],
) -> PathRequestId {
    owner.update(|world| new_graph(world, id, player, from, to, flags).0)
}

/// Bind the new request to the current generation of the sub-sector table.
pub(super) fn new_graph(
    world: &mut crate::World,
    id: i32,
    player: i32,
    from: [i32; 2],
    to: [i32; 2],
    flags: &[bool; 17],
) -> (PathRequestId, i32) {
    let r = EePathRequestRecord { from, to, player, id, length: 0, done: false, flags_player: 0, flags: *flags };
    let handle = from_record_in(world, RequestRecord { r, path: Vec::new() });
    (handle, (super::pm_host::sub_sectors_in(world).len() + 1) as i32)
}

/// A loaded request from its saved record (every field) -> its key (one reference, the caller's).
#[cfg(test)]
pub fn from_record(owner: &dyn GameWorld, rr: &RequestRecord) -> PathRequestId {
    owner.update(|world| from_record_in(world, rr.clone()))
}

/// Transfer saved points to their destination arena only after a complete read.
pub(crate) fn from_record_in(world: &mut crate::World, rr: RequestRecord) -> PathRequestId {
    let req = PathRequest { refs: 1, r: rr.r, path: rr.path };
    world.path_requests.insert(req)
}

impl PathRequest {
    pub(crate) fn references(&self) -> u32 {
        self.refs
    }

    pub(crate) fn record(&self) -> RequestRecord {
        RequestRecord { r: self.r, path: self.path.clone() }
    }
}

/// The request's saved record (`EERequestRecordOf`).
#[cfg(test)]
pub fn record(owner: &dyn GameWorld, id: PathRequestId) -> RequestRecord {
    with_request(owner, id, PathRequest::record).expect("live path request handle")
}

/// Retire one queue generation in order and publish its replacement in
/// the same edit. Duplicate handles represent independent references.
pub(super) fn release_then<R>(
    owner: &dyn GameWorld,
    previous: impl IntoIterator<Item = PathRequestId>,
    publish: impl FnOnce(&mut crate::World) -> R,
    sim_world: &mut crate::World,
) -> R {
    owner.update_in(sim_world, |world| {
        for h in previous {
            release_in(world, h);
        }
        publish(world)
    })
}

/// Request references change alongside a node's walker, after the old
/// walker's final release has returned. Even equal handles release first.
#[derive(Clone, Copy, Default)]
pub struct NodeRequests {
    pub previous: Option<PathRequestId>,
    pub next: Option<PathRequestId>,
}

impl NodeRequests {
    /// A restored node and its machine own independent walker references.
    /// Keep missing-ID diagnostics on the existing release-and-bind path.
    pub(super) fn bind_saved(self, world: &mut crate::World, walker: Option<UnitHandle>) -> Option<u32> {
        use super::pm::EE_PATH_NO_UNIT;
        let Some(walker) = walker else {
            self.apply(world);
            return Some(EE_PATH_NO_UNIT);
        };
        let key = world.units().id_of_handle(walker)?;
        let id = world.units().get(key)?.rts.mUnitID;
        if id == EE_PATH_NO_UNIT {
            return None;
        }
        self.apply(world);
        world.units_mut().add_holder(key);
        Some(id)
    }

    pub(super) fn apply(self, world: &mut crate::World) {
        release_in(world, self.previous);
        reference_in(world, self.next);
    }
}

#[cfg(test)]
pub(super) fn replace_reference(
    owner: &dyn GameWorld,
    previous: impl Into<Option<PathRequestId>>,
    next: impl Into<Option<PathRequestId>>,
) {
    let requests = NodeRequests { previous: previous.into(), next: next.into() };
    owner.update(|world| requests.apply(world));
}

pub(super) fn release_many(
    owner: &dyn GameWorld,
    requests: impl IntoIterator<Item = PathRequestId>,
    sim_world: &mut crate::World,
) {
    let mut pending = requests.into_iter().peekable();
    if pending.peek().is_some() {
        release_then(owner, pending, |_| (), sim_world);
    }
}

/// `Dereference()`: freed at the last reference.
pub fn dereference(owner: &dyn GameWorld, id: impl Into<Option<PathRequestId>>, sim_world: &mut crate::World) {
    release_many(owner, id.into(), sim_world);
}

/// A found graph path's tiles, its summed length; done (`RequestUnitPaths`' request half).
pub(super) fn set_path_in(world: &mut crate::World, id: PathRequestId, tiles: &[(i32, i32)], length: i32) {
    if let Some(q) = world.path_requests.get_mut(id) {
        q.path.clear();
        q.path.extend(tiles.iter().map(|t| [t.0, t.1]));
        q.r.length = length;
        q.r.done = true;
    }
}

#[cfg(test)]
pub fn set_path(owner: &dyn GameWorld, id: PathRequestId, tiles: &[(i32, i32)], length: i32) {
    owner.update(|world| set_path_in(world, id, tiles, length));
}

// ---- the owners waiting for their loaded requests

/// The restored owner holds a reference until the search resolves or fails.
pub(crate) enum Attach {
    Group {
        group: crate::ids::GroupId,
        key: i64,
    },
    Wall {
        state: crate::ai::units_state::UnitsStateId,
        handle: i64,
        placeholder: PathRequestId,
    },
    #[cfg(test)]
    Observe(Observer),
}

#[cfg(test)]
pub(crate) type Observer = Box<dyn FnOnce(&dyn GameWorld, Option<PathRequestId>, &mut crate::World) + Send + Sync>;

impl std::fmt::Debug for Attach {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Group { group, key } => f.debug_struct("Group").field("group", group).field("key", key).finish(),
            Self::Wall { state, handle, placeholder } => f
                .debug_struct("Wall")
                .field("state", state)
                .field("handle", handle)
                .field("placeholder", placeholder)
                .finish(),
            #[cfg(test)]
            Self::Observe(_) => f.write_str("Observe"),
        }
    }
}

impl Attach {
    pub(crate) fn resolve_in(
        self,
        world: &mut crate::World,
        request: Option<PathRequestId>,
    ) -> Option<crate::units::group_obj::RestorePause> {
        use crate::units::group_obj;
        match self {
            Self::Group { group, key } => group_obj::path_resolved(world, group, key, request),
            Self::Wall { state, handle, placeholder } => {
                // The script may have abandoned this plan, or the player
                // may have gone away, while the manager was being restored.
                let release = match world.ai_units_states_mut().get_mut(state) {
                    Some(s) if s.routes.get(&handle) == Some(&placeholder) => {
                        match request {
                            Some(request) => s.routes.insert(handle, request),
                            None => s.routes.remove(&handle),
                        };
                        Some(placeholder)
                    }
                    _ => request,
                };
                release_in(world, release);
                None
            }
            #[cfg(test)]
            Self::Observe(observer) => Some(group_obj::RestorePause::Observe(observer, request)),
        }
    }
}

#[cfg(test)]
pub(super) fn resolve(
    owner: &dyn GameWorld,
    attach: Attach,
    request: Option<PathRequestId>,
    sim_world: &mut crate::World,
) {
    if let Some(pause) = {
        let world = &mut *sim_world;
        attach.resolve_in(world, request)
    } {
        pause.run(owner, sim_world);
    }
}

#[derive(Debug, Default)]
pub(crate) struct Waits {
    awaited: BTreeMap<i64, Attach>,
}

/// Remove a duplicate before notifying it. The displaced group can reenter
/// pathfinding and must see the ID absent until registration resumes.
pub(crate) fn displace(world: &mut crate::World, id: i64) -> Option<Attach> {
    world.path_waits.awaited.remove(&id)
}

pub(crate) fn has_waiter(world: &crate::World, id: i64) -> bool {
    world.path_waits.awaited.contains_key(&id)
}

pub(crate) fn register(world: &mut crate::World, id: i64, owner: Attach) {
    world.path_waits.awaited.insert(id, owner);
    world.fixups.queue_graphs();
}

#[cfg(test)]
pub(super) fn await_request(owner: &dyn GameWorld, id: i64, attach: Observer, sim_world: &mut crate::World) {
    let pause =
        owner.update_in(sim_world, |world| displace(world, id).and_then(|previous| previous.resolve_in(world, None)));
    if let Some(pause) = pause {
        pause.run(owner, sim_world);
    }
    owner.update_in(sim_world, |world| register(world, id, Attach::Observe(attach)));
}

pub(crate) fn begin_resolve(world: &mut crate::World) -> BTreeMap<i64, Attach> {
    std::mem::take(&mut world.path_waits.awaited)
}

#[cfg(test)]
pub(super) fn references(owner: &dyn GameWorld, id: PathRequestId) -> Option<u32> {
    with_request(owner, id, |q| q.refs)
}

// ---- the request's readers

/// `mIsDone` (false for a request that is gone).
#[cfg(test)]
pub fn is_done(owner: &dyn GameWorld, id: PathRequestId) -> bool {
    with_request(owner, id, |q| q.r.done).unwrap_or(false)
}

/// The request's finished path tiles (`mPath`).
#[cfg(test)]
pub fn path_tiles(owner: &dyn GameWorld, id: PathRequestId) -> Vec<[i32; 2]> {
    with_request(owner, id, |q| q.path.clone()).unwrap_or_default()
}

// ---- the game's manager's calls for a request (pm.rs `call`)

/// `gPathManager.RequestPath(player, from, to, flags, kind, revs, modifier, unlimited)` -> the request (one
/// reference, the caller's), or `None` when the manager takes no request now.
#[allow(clippy::too_many_arguments)]
pub fn request_path(
    owner: &dyn GameWorld,
    player: i64,
    from: (i64, i64),
    to: (i64, i64),
    flags: &EePathAsgFlags,
    kind: i64,
    revs: i64,
    modifier: Option<super::modifier_obj::GraphPlanner>,
    unlimited: bool,
    sim_world: &mut crate::World,
) -> Option<PathRequestId> {
    crate::astar::pm::call(
        owner,
        crate::astar::pm::PathCall::RequestPath {
            player,
            from: (from.0 as i32, from.1 as i32),
            to: (to.0 as i32, to.1 as i32),
            flags: *flags,
            kind,
            revs,
            modifier,
            unlimited,
        },
        sim_world,
    )
    .request()
}

/// `gPathManager.CancelAutoPathRequest(request)` then `request->Dereference()`.
pub fn cancel_and_release(owner: &dyn GameWorld, id: PathRequestId, sim_world: &mut crate::World) {
    super::pm::call_then(
        owner,
        |_| (super::pm::PathCall::CancelAutoPathRequest { request: id }, ()),
        |world, _| release_in(world, id),
        sim_world,
    );
}

/// The goal host's reach test (EEUGRust.cpp's `PATH_REACHABLE`): unit `unit`'s player's request from `from` to `to`
/// with the unit class's terrain flags (`RequestPath(player, from, to, flags, 1, 10, NULL, 1)`); whether its path's
/// last tile is in `to`'s sub sector, or in a neighbour whose links to it are blocked for the flags. The request is
/// released before the exploration goal falls back to comparing path areas.
#[cfg(not(test))]
pub(crate) fn probe_exploration(
    owner: &dyn GameWorld,
    candidate: crate::units::explore::Candidate,
    sim_world: &mut crate::World,
) -> crate::units::explore::TileOutcome {
    use crate::astar::pm_host::sub_sector_at;
    use crate::units::explore::TileOutcome;
    use std::ops::ControlFlow;
    let (unit, from, to) = (candidate.unit, candidate.from, candidate.to);
    super::pm::consume_call(
        owner,
        |world| {
            // Filtering and stand-on capture precede the queue availability
            // check. Busy queues still fall back to the area comparison.
            candidate.admit(world)?;
            let input = world.path_manager.as_ref().and_then(|m| m.queues()).map(|_| {
                let u = crate::world::UnitView::from_world_handle(world, unit).expect("a live unit");
                let flags =
                    EePathAsgFlags { player: 0, flags: crate::units::gather_spot::unit_terrain_flags_in(world, unit) };
                let player = u.player_in(world).map_or(0, |p| i64::from(p.id()));
                (
                    super::pm::PathCall::RequestPath {
                        player,
                        from,
                        to,
                        flags,
                        kind: 1,
                        revs: 10,
                        modifier: None,
                        unlimited: true,
                    },
                    flags,
                )
            });
            ControlFlow::Continue((input, ()))
        },
        |w, result, ()| {
            let (path, flags) = result.map(|(reply, flags)| (reply.request(), flags)).unwrap_or_default();
            let last = path.and_then(|id| w.path_requests.get(id)).and_then(|r| r.path.last()).copied();
            let reachable = last.is_some_and(|last| {
                let first = sub_sector_at(w, (last[0], last[1]));
                let second = sub_sector_at(w, to);
                first == second
                    || (first.is_some()
                        && second.is_some()
                        && w.areas().sub(first).is_some_and(|s| s.lists.neighbors.contains(&second))
                        && crate::astar::modifier_obj::sub_sector_links_blocked(w.areas(), first, second, &flags.flags))
            });
            release_in(w, path);
            if reachable || crate::units::explore::same_area(w, from, to) {
                TileOutcome::Reachable
            } else {
                TileOutcome::Blocked
            }
        },
        sim_world,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restored_wall_requests_follow_their_original_owner() {
        let mut world = crate::World::new();
        let state = world.ai_units_states_mut().insert(crate::ai::units_state::UnitsState::default());
        let make_pending = |world: &mut crate::World| {
            let placeholder = from_record_in(world, RequestRecord::default());
            world.ai_units_states_mut().get_mut(state).unwrap().routes.insert(3, placeholder);
            register(world, 7, Attach::Wall { state, handle: 3, placeholder });
            assert!(has_waiter(world, 7));
            let attach = begin_resolve(world).remove(&7).unwrap();
            assert!(!has_waiter(world, 7));
            (placeholder, attach)
        };

        let (placeholder, waiting) = make_pending(&mut world);
        let live = from_record_in(&mut world, RequestRecord::default());
        assert!(waiting.resolve_in(&mut world, Some(live)).is_none());
        assert!(get_in(&world, placeholder).is_none());
        let handle = world.ai_units_states_mut().get_mut(state).unwrap().routes.remove(&3).unwrap();
        assert_eq!(handle, live);
        set_path_in(&mut world, live, &[(1, 2), (3, 4)], 3);
        assert_eq!(take_completed(&mut world, handle), Some(vec![[1, 2], [3, 4]]));
        assert!(get_in(&world, live).is_none());

        // A failed search must not leave Lua waiting on an orphan.
        let (placeholder, waiting) = make_pending(&mut world);
        assert!(waiting.resolve_in(&mut world, None).is_none());
        assert!(get_in(&world, placeholder).is_none());
        assert!(world.ai_units_states().get(state).unwrap().routes.is_empty());

        // A newly loaded plan can reuse the Lua number before a stale
        // attachment resolves. Its request must survive that callback.
        let (abandoned, waiting) = make_pending(&mut world);
        release_in(&mut world, abandoned);
        let (replacement, current) = make_pending(&mut world);
        let stale = from_record_in(&mut world, RequestRecord::default());
        assert!(waiting.resolve_in(&mut world, Some(stale)).is_none());
        assert!(get_in(&world, stale).is_none());
        assert_eq!(world.ai_units_states().get(state).unwrap().routes[&3], replacement);
        assert_eq!(get_in(&world, replacement).unwrap().refs, 1);
        assert!(current.resolve_in(&mut world, None).is_none());
        assert!(get_in(&world, replacement).is_none());
    }

    #[test]
    fn restoring_a_walker_only_exchanges_requests_for_a_live_handle() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mUnitID = 17;
        let (key, walker) = world.units_mut().insert_unit(unit, false);
        let previous = from_record_in(&mut world, RequestRecord::default());
        let next = from_record_in(&mut world, RequestRecord::default());
        let binding = NodeRequests { previous: Some(previous), next: Some(next) };
        assert_eq!(binding.bind_saved(&mut world, UnitHandle::from_raw(usize::MAX)), None);
        assert_eq!(get_in(&world, previous).unwrap().refs, 1);
        assert_eq!(get_in(&world, next).unwrap().refs, 1);
        assert_eq!(binding.bind_saved(&mut world, Some(walker)), Some(17));
        assert_eq!(world.units().holders(key), Some(2));
        assert!(get_in(&world, previous).is_none());
        assert_eq!(get_in(&world, next).unwrap().refs, 2);
    }

    #[test]
    fn taking_a_route_waits_for_completion_and_only_releases_the_callers_reference() {
        let mut world = crate::World::new();
        let handle = from_record_in(&mut world, RequestRecord::default());
        assert_eq!(take_completed(&mut world, handle), None);
        reference_in(&mut world, handle);
        set_path_in(&mut world, handle, &[(3, 4), (8, 1)], 6);
        assert_eq!(take_completed(&mut world, handle), Some(vec![[3, 4], [8, 1]]));
        assert_eq!(get_in(&world, handle).unwrap().refs, 1);
        assert_eq!(take_completed(&mut world, handle), Some(vec![[3, 4], [8, 1]]));
        assert!(get_in(&world, handle).is_none());
        assert_eq!(take_completed(&mut world, handle), None);
    }

    #[test]
    fn a_new_request_is_not_done_and_its_flags_player_is_zero() {
        let sim_world = &mut crate::World::new();
        let session: &dyn GameWorld = &crate::world::game_hooks::TestOwner::default();
        let mut f = [false; 17];
        f[3] = true;
        let h = new(session, 7, 2, [1, 2], [3, 4], &f);
        let rr = record(session, h);
        assert_eq!(rr.r.id, 7);
        assert_eq!(rr.r.player, 2);
        assert_eq!(rr.r.from, [1, 2]);
        assert_eq!(rr.r.to, [3, 4]);
        assert_eq!(rr.r.flags_player, 0);
        assert!(rr.r.flags[3] && !rr.r.flags[2]);
        assert!(!rr.r.done && rr.path.is_empty() && rr.r.length == 0);
        dereference(session, h, sim_world);
    }

    #[test]
    fn releasing_player_routes_rejects_removed_requests_and_retains_shared_paths() {
        let sim_world = &mut crate::World::new();
        let session: &dyn GameWorld = &crate::world::game_hooks::TestOwner::default();
        let shared = new(session, 1, 1, [0, 0], [1, 1], &[true; 17]);
        let unique = new(session, 2, 1, [0, 0], [1, 1], &[true; 17]);
        replace_reference(session, None, shared);
        session.update(|world| {
            release_in(world, unique);
            release_in(world, unique);
            release_in(world, None);
            release_in(world, shared);
        });
        assert_eq!(references(session, shared), Some(1));
        assert_eq!(references(session, unique), None);
        dereference(session, shared, sim_world);
    }

    #[test]
    fn retiring_capture_counts_repeated_handles_and_ignores_stale_ones() {
        let owner: &dyn GameWorld = &crate::world::game_hooks::TestOwner::default();
        let shared = from_record(owner, &RequestRecord::default());
        let old = from_record(owner, &RequestRecord::default());
        replace_reference(owner, None, shared);
        replace_reference(owner, None, shared);
        owner.update(|sim_world| release_many(owner, [shared, shared], sim_world));
        assert_eq!(references(owner, shared), Some(1));
        owner.update(|sim_world| release_many(owner, [old, shared, old], sim_world));
        owner.inspect(|world| {
            assert!(get_in(world, old).is_none());
            assert!(get_in(world, shared).is_none());
        });
    }

    #[test]
    fn replacing_a_request_moves_only_the_node_reference() {
        let sim_world = &mut crate::World::new();
        let owner: &dyn GameWorld = &crate::world::game_hooks::TestOwner::default();
        let old = new(owner, 1, 1, [0, 0], [1, 1], &[true; 17]);
        let next = new(owner, 2, 1, [0, 0], [2, 2], &[true; 17]);
        replace_reference(owner, None, old);
        replace_reference(owner, old, next);
        assert_eq!(references(owner, old), Some(1));
        assert_eq!(references(owner, next), Some(2));
        replace_reference(owner, next, None);
        assert_eq!(references(owner, next), Some(1));
        dereference(owner, old, sim_world);
        dereference(owner, next, sim_world);
    }

    #[test]
    fn the_path_set_marks_it_done_and_the_tiles_read_back() {
        let session: &dyn GameWorld = &crate::world::game_hooks::TestOwner::default();
        let h = new(session, 1, 1, [0, 0], [9, 9], &[true; 17]);
        replace_reference(session, None, h);
        set_path(session, h, &[(1, 1), (5, 6), (9, 9)], 42);
        assert!(is_done(session, h));
        assert_eq!(path_tiles(session, h), vec![[1, 1], [5, 6], [9, 9]]);
        assert_eq!(record(session, h).r.length, 42);
        session.update(|sim_world| dereference(session, h, sim_world));
        // still one reference
        assert_eq!(with_request(session, h, |q| q.refs), Some(1));
        session.update(|sim_world| dereference(session, h, sim_world));
    }

    #[test]
    fn a_loaded_request_keeps_every_field() {
        let sim_world = &mut crate::World::new();
        let session: &dyn GameWorld = &crate::world::game_hooks::TestOwner::default();
        let rr = RequestRecord {
            r: EePathRequestRecord {
                from: [1, 2],
                to: [3, 4],
                player: 5,
                id: 6,
                length: 7,
                done: true,
                flags_player: 8,
                flags: [true; 17],
            },
            path: vec![[1, 2], [3, 4]],
        };
        let h = from_record(session, &rr);
        assert_eq!(record(session, h), rr);
        dereference(session, h, sim_world);
    }

    #[test]
    fn queued_resolution_is_local_to_each_world() {
        let mut first = crate::World::new();
        register(&mut first, 7, Attach::Group { group: crate::ids::GroupId::from_parts(3, 1), key: 17 });
        let second = crate::World::new();
        assert!(second.fixups.is_empty());
        assert!(!first.fixups.is_empty());
        assert!(second.path_waits.awaited.is_empty());
        assert!(first.path_waits.awaited.contains_key(&7));
    }

    #[test]
    fn duplicate_request_survives_a_reentrant_registration_for_the_same_id() {
        let session: &dyn GameWorld = &crate::world::game_hooks::TestOwner::default();
        session.update(|sim_world| {
            await_request(
                session,
                9,
                Box::new(|owner, request, sim_world| {
                    assert_eq!(request, None);
                    assert!(!sim_world.path_waits.awaited.contains_key(&9));
                    await_request(owner, 9, Box::new(|_, _, _| panic!("reentrant owner was superseded")), sim_world);
                }),
                sim_world,
            )
        });
        let live = PathRequestId::from_parts(91, 1);
        session.update(|sim_world| {
            await_request(session, 9, Box::new(move |_, request, _| assert_eq!(request, Some(live))), sim_world)
        });
        let mut waiting = session.update(begin_resolve);
        session.update(|sim_world| resolve(session, waiting.remove(&9).unwrap(), Some(live), sim_world));
        assert!(waiting.is_empty());
    }

    #[test]
    fn the_waits_resolve_in_id_order_and_a_second_owner_replaces_the_first() {
        use std::sync::{Arc, Mutex};
        let session: &dyn GameWorld = &crate::world::game_hooks::TestOwner::default();
        let got = Arc::new(Mutex::new(Vec::<(i64, Option<PathRequestId>)>::new()));
        let mk = |tag: i64| -> Observer {
            let g = got.clone();
            Box::new(move |_owner, r, _sim_world| {
                // A real owner re-enters the world to attach its request.
                {
                    let world = _sim_world;
                    assert!(!world.path_waits.awaited.contains_key(&30));
                }
                g.lock().unwrap().push((tag, r));
            })
        };
        session.update(|sim_world| await_request(session, 30, mk(1), sim_world));
        session.update(|sim_world| await_request(session, 10, mk(2), sim_world));
        session.update(|sim_world| await_request(session, 30, mk(3), sim_world));
        assert_eq!(*got.lock().unwrap(), vec![(1, None)]);
        let mut waiting = session.update(begin_resolve);
        assert!(waiting.contains_key(&30));
        assert!(!waiting.contains_key(&20));
        let live = Some(PathRequestId::from_parts(0x55, 1));
        session.update(|sim_world| resolve(session, waiting.remove(&30).unwrap(), live, sim_world));
        for attach in waiting.into_values() {
            session.update(|sim_world| resolve(session, attach, None, sim_world));
        }
        assert_eq!(*got.lock().unwrap(), vec![(1, None), (3, live), (2, None)]);
    }
}
