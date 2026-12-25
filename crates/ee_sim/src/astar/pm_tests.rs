//! The path manager over a fake host: the queues, the pools, the budgets, the cancels, the saved game's layouts.

use super::*;
use crate::astar::kinds::MachineType;
use crate::ids::{MapHandle, PathRequestId, UnitHandle};
use crate::unit_ids::EEUnitGoalKind;
use crate::world::game_hooks::{GameWorld, TestOwner};
use std::collections::HashMap;
use std::sync::Mutex;

/// A machine of the fake host: it runs `runs` more times before it is done, `steps` per run.
#[derive(Clone, Debug, Default)]
struct FakeMachine {
    graph_size: i32,
    runs: i64,
    steps: i64,
    rev_limit: i64,
    max_revs: i64,
    kind: MachineType,
    found: bool,
    deleted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    TileRun,
    GraphRun,
    TileRelease,
    GraphRelease,
    ApplyGraph,
}
/// The fake world: units by id (pointer = id + 0x1000), machines by handle (>= 0x100), the calls in order.
#[derive(Default)]
pub(in crate::astar) struct Fake {
    owner: Arc<TestOwner>,
    short_runs: usize,
    snaps: usize,
    pending: Vec<Option<UnitHandle>>,
    capture: bool,
    pub(in crate::astar) records: Vec<Vec<u8>>,
    pub(in crate::astar) location: (f32, f32),
    pub(in crate::astar) dropped: u32,
    pub(in crate::astar) unit_ops: u32,

    machines: HashMap<SearchId, FakeMachine>,
    next: u64,
    log: Vec<Event>,
    calls: usize,
    refs: HashMap<UnitHandle, i64>,
    runs_per_search: i64,
    steps: i64,
    time: i64,
    waypoints: Vec<EePathPoint>,
    short_done: bool,
    load_graph_ok: bool,
    cancel_on: Option<(Event, Option<UnitHandle>)>,
    reset_on: Option<(Event, bool)>,
}

const UNIT: usize = 0x1000;

use crate::astar::{
    continent_grid::TilePoint,
    path_splice::{EePathBounds, EePathPoint},
};
type Tile = (i32, i32);
impl Fake {
    pub(in crate::astar) fn capture(waypoints: Vec<EePathPoint>, location: (f32, f32)) -> Self {
        Self { capture: true, waypoints, location, ..Default::default() }
    }

    fn new(runs: i64, steps: i64) -> Fake {
        Fake { next: 0x100, runs_per_search: runs, steps, ..Fake::default() }
    }
    fn update(&mut self, manager: &mut PathManager, sim_world: &mut crate::World) {
        self.update_at(manager, self.time as u32, sim_world);
    }

    fn update_at(&mut self, manager: &mut PathManager, time: u32, sim_world: &mut crate::World) {
        let mut work = Work::first(manager, time);
        while let Some(current) = work {
            let resume = match current.run(manager, self, sim_world) {
                std::ops::ControlFlow::Break(PathEdit::Report { unit, remaining }) => {
                    {
                        let world = &mut *sim_world;
                        crate::cp::player_ops::unit_stranded(world, unit)
                    };
                    Resume::AfterStranded(remaining)
                }
                std::ops::ControlFlow::Break(PathEdit::Rebuild(time)) => {
                    self.calls += 1;
                    manager.finish_repair(time, false);
                    return;
                }
                std::ops::ControlFlow::Continue(Some(resume)) => resume,
                std::ops::ControlFlow::Continue(None) => return,
            };
            let clock = PathClock { time: self.time as u32, ..Default::default() };
            work = {
                let world = &*sim_world;
                resume.read(world, manager, clock)
            };
        }
    }

    fn install_machine(&mut self, id: SearchId) {
        let m = FakeMachine { runs: self.runs_per_search, steps: self.steps, rev_limit: -1, ..Default::default() };
        self.machines.insert(id, m);
    }
    fn new_tile_machine(&mut self) -> TileSearchId {
        self.next += 1;
        let id = TileSearchId::fixture(self.next);
        self.install_machine(SearchId::Tile(id));
        id
    }
    fn new_graph_machine(&mut self) -> GraphSearchId {
        self.next += 1;
        let id = GraphSearchId::fixture(self.next);
        self.install_machine(SearchId::Graph(id));
        id
    }
    fn machine(&mut self, id: SearchId) -> &mut FakeMachine {
        self.machines.get_mut(&id).unwrap()
    }
    fn count(&self, event: Event) -> usize {
        self.log.iter().filter(|&&e| e == event).count()
    }
    fn note(&mut self, event: Event, sim_world: &mut crate::World) {
        self.log.push(event);
        if self.reset_on.is_some_and(|(trigger, _)| trigger == event) {
            let (_, reinstall) = self.reset_on.take().unwrap();
            let owner = self.owner.clone();
            let session: &dyn GameWorld = owner.as_ref();
            if reinstall {
                {
                    let world = &mut *sim_world;
                    {
                        world.path_manager = None;
                        install(world);
                    }
                };
                // A new arena can hand out exactly the same first machine ID.
                self.next = 0x100;
                self.refs.clear();
            }
            with_manager(
                session,
                |manager, _, sim_world| {
                    if !reinstall {
                        manager.reset(self, sim_world);
                    }
                    let graph = matches!(event, Event::GraphRun | Event::GraphRelease | Event::ApplyGraph);
                    manager.request_unit_path(self, unit(7), (0, 0), (5, 6), true, -1, graph, None, false, sim_world);
                },
                sim_world,
            )
            .unwrap();
        }
        if self.cancel_on.is_some_and(|(trigger, _)| trigger == event) {
            let (_, unit) = self.cancel_on.take().unwrap();
            let owner = self.owner.clone();
            with_manager(
                owner.as_ref(),
                |manager, _, sim_world| manager.cancel_paths(self, unit, true, sim_world),
                sim_world,
            )
            .unwrap();
        }
    }
    fn run(&mut self, h: SearchId, event: Event, sim_world: &mut crate::World) -> bool {
        self.note(event, sim_world);
        let m = self.machine(h);
        m.runs -= 1;
        m.found = m.runs > 0;
        m.found
    }
    fn reset(&mut self, h: SearchId) {
        let runs = self.runs_per_search;
        let m = self.machine(h);
        m.found = false;
        m.runs = runs;
    }
    fn progress(&self, h: SearchId) -> (i64, bool) {
        let m = &self.machines[&h];
        (m.steps, m.found)
    }
}
impl SearchSession for Fake {
    fn session(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.owner.as_ref()
    }
}
impl PathManager {
    // Replay fixtures keep their machines and walkers outside World.
    pub(super) fn free_fixture_nodes(&mut self, host: &mut dyn PathHost, sim_world: &mut crate::World) {
        for h in self.spare_paths.drain(..).rev() {
            host.delete_tile(h, sim_world);
        }
        for h in self.spare_graphs.drain(..).rev() {
            host.delete_graph(h, sim_world);
        }
        for i in (0..self.nodes.len()).rev() {
            self.release_unit(host, i as u32, sim_world);
            request::dereference(host.session(), self.nodes[i].request, sim_world);
        }
        self.pool = self.pool.wrapping_add(1);
        self.nodes.clear();
        self.free.clear();
    }
}

impl PathHost for Fake {
    fn uses_fixture_units(&self) -> bool {
        true
    }
}
fn handle(id: usize) -> UnitHandle {
    UnitHandle::fixture(UNIT + id)
}

/// The answer to a saved search whose walker or map is gone.
fn unclaimed<Id>() -> ClaimedSearch<Id> {
    ClaimedSearch { unit: None, machine: None, ready: false, bound_unit: None }
}

fn unit(id: usize) -> Option<UnitHandle> {
    Some(handle(id))
}

/// A unit's tile search: queued while it runs, the step budget and the growing step limit, finished and its machine
/// kept as a spare, the unit's reference given back.
#[test]
fn tile_search_runs_until_done() {
    let sim_world = &mut crate::World::new();
    // 32 steps a run: one run per update (a lone search under the budget runs again in the same update)
    let mut host = Fake::new(3, 32);
    let mut m = PathManager::default();
    m.request_unit_path(&mut host, unit(7), (1, 2), (5, 6), false, -1, false, None, false, sim_world);
    assert_eq!(m.paths.len(), 1);
    let n = m.paths[0];
    assert_eq!(m.node(n).tile, (5, 6));
    assert_eq!(m.node(n).passes, 1);
    assert_eq!(m.node(n).unit, 7);
    assert_eq!(host.refs[&handle(7)], 1);
    // the history counts the request at its unclamped goal; the short search ran first
    assert_eq!(m.record.history.len(), 1);
    assert_eq!(host.short_runs, 1);
    assert!(!m.is_path_done(unit(7), 7));
    assert_eq!(m.path_goal(unit(7), 7), Some((5, 6)));
    host.update(&mut m, sim_world);
    // the second run is still running: the step limit grew from 0xf to 0x10, back in the queue
    let mach = m.queued()[0].machine;
    assert_eq!(host.machines[&mach.unwrap()].rev_limit, 0x10);
    host.update(&mut m, sim_world);
    assert!(m.paths.is_empty());
    // the short search's result and the tile search's: each snaps the unit's last waypoint
    assert_eq!(host.snaps, 2);
    assert_eq!(host.refs[&handle(7)], 0);
    assert_eq!(m.spare_paths.len(), 1);
    assert!(m.is_path_done(unit(7), 7));
    // the spare machine is the next search's
    m.request_unit_path(&mut host, unit(8), (1, 2), (3, 3), false, -1, false, None, false, sim_world);
    assert_eq!(m.queued()[0].machine, mach);
}

/// The budget: searches run in turn until 32 steps are spent.
#[test]
fn update_spends_32_steps() {
    let sim_world = &mut crate::World::new();
    let mut host = Fake::new(100, 10);
    let mut m = PathManager::default();
    for id in 1..=5 {
        m.request_unit_path(&mut host, unit(id), (0, 0), (id as i32, 0), false, -1, false, None, false, sim_world);
    }
    let first: Vec<u32> = m.paths.iter().copied().collect();
    host.update(&mut m, sim_world);
    // four runs of 10 steps: the first four moved to the back in order
    let after: Vec<u32> = m.paths.iter().copied().collect();
    assert_eq!(after, [first[4], first[0], first[1], first[2], first[3]]);
    for (k, &n) in first.iter().enumerate() {
        assert_eq!(m.node(n).passes, if k < 4 { 2 } else { 1 });
    }
}

/// The short search settles a request: no tile search queued.
#[test]
fn short_path_settles() {
    let sim_world = &mut crate::World::new();
    let mut host = Fake::new(3, 1);
    host.short_done = true;
    let mut m = PathManager::default();
    m.request_unit_path(&mut host, unit(1), (0, 0), (2, 2), false, -1, false, None, false, sim_world);
    assert!(m.paths.is_empty());
    // an unlimited request skips it
    m.request_unit_path(&mut host, unit(1), (0, 0), (2, 2), true, -1, false, None, false, sim_world);
    assert_eq!(m.paths.len(), 1);
    let mach = m.queued()[0].machine;
    assert_eq!(host.machines[&mach.unwrap()].rev_limit, -1);
    // a start of -10000 asks nothing
    let calls = host.calls;
    m.request_unit_path(&mut host, unit(1), (-10000, 0), (2, 2), true, -1, false, None, false, sim_world);
    assert_eq!(host.calls, calls);
}

#[test]
fn reusing_a_node_releases_its_last_held_request_before_retaining_the_next() {
    let mut m = PathManager::default();
    let mut host = Fake::default();
    let a = request::new(host.session(), 1, 1, [0, 0], [1, 1], &[false; 17]);
    let b = request::new(host.session(), 2, 1, [0, 0], [2, 2], &[false; 17]);
    let n = (host.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| m.new_node(&mut host, Some(a), None, sim_world));
    host.session().update(|sim_world| request::dereference(host.session(), a, sim_world));
    (host.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| m.release_node(&mut host, n, sim_world));
    assert_eq!(request::references(host.session(), a), Some(1));
    assert_eq!(
        (host.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| m.new_node(
            &mut host,
            Some(b),
            None,
            sim_world
        )),
        n
    );
    assert_eq!(request::references(host.session(), a), None);
    assert_eq!(request::references(host.session(), b), Some(2));
    assert_eq!(m.node(n).request, Some(b));
    (host.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| m.free_nodes(&mut host, sim_world));
    assert_eq!(request::references(host.session(), b), Some(1));
    host.session().update(|sim_world| request::dereference(host.session(), b, sim_world));
}

/// A request's graph search: queued with its request referenced, cancelled by the request, completed at once.
#[test]
fn graph_requests() {
    let mut host = Fake::new(3, 1);
    let mut m = PathManager::default();
    let request = |m: &mut PathManager, host: &mut Fake, to| {
        let call = PathCall::RequestPath {
            player: 2,
            from: (0, 0),
            to,
            flags: Default::default(),
            kind: MachineType::LAND,
            revs: -1,
            modifier: None,
            unlimited: false,
        };
        let plan = host.session().update(|world| m.prepare_call(world, call)).unwrap();
        (host.owner.clone().as_ref() as &dyn GameWorld)
            .update(|sim_world| m.run_plan(host, plan, sim_world))
            .request()
            .unwrap()
    };
    let r = request(&mut m, &mut host, (9, 9));
    assert_eq!(request::record(host.session(), r).r.id, 0);
    assert_eq!(m.next_request_id, 1);
    assert_eq!(m.auto_paths.len(), 1);
    assert_eq!(request::references(host.session(), r), Some(2));
    // a node without a unit: `HasAutoPath(NULL)` sees it, as the C++'s handle compare did
    assert!(m.has_auto_path(None, EE_PATH_NO_UNIT));
    assert!(!m.has_auto_path(unit(3), 3));
    let r2 = request(&mut m, &mut host, (8, 8));
    (host.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| m.complete_auto_path(&mut host, r2, sim_world));
    assert_eq!(m.auto_paths.len(), 1);
    assert_eq!(host.count(Event::ApplyGraph), 1);
    (host.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| m.cancel_auto_path_request(&mut host, r, sim_world));
    assert!(m.auto_paths.is_empty());
    assert_eq!(m.spare_graphs.len(), 2);
    // the released nodes keep their requests until reused (the pool's)
    assert_eq!(request::references(host.session(), r), Some(2));
    (host.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| m.reset(&mut host, sim_world));
    for handle in [r, r2] {
        assert_eq!(request::references(host.session(), handle), Some(1));
        host.session().update(|sim_world| request::dereference(host.session(), handle, sim_world));
        assert_eq!(request::references(host.session(), handle), None);
    }
    assert_eq!(m.next_request_id, 0);
}

/// The spare pools keep 35 path machines and 25 graph machines.
#[test]
fn spare_pool_caps() {
    let sim_world = &mut crate::World::new();
    let mut host = Fake::new(100, 1);
    let mut m = PathManager::default();
    for id in 0..40 {
        m.request_unit_path(&mut host, unit(id), (0, 0), (1, 1), false, -1, false, None, false, sim_world);
    }
    m.free_paths(&mut host, sim_world);
    assert_eq!(m.spare_paths.len(), SPARE_PATH_MACHINES);
    assert_eq!(host.machines.values().filter(|x| x.deleted).count(), 40 - SPARE_PATH_MACHINES);
    m.reset(&mut host, sim_world);
    assert!(m.spare_paths.is_empty());
    assert!(host.machines.values().all(|x| x.deleted));
}

#[test]
fn released_tile_graph_and_request_storage_retire_in_one_borrow() {
    use crate::astar::{graph_search::GraphMachines, path_search::TileMachines};
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Probe {
        owner: Arc<TestOwner>,
        writes: AtomicUsize,
    }
    impl GameWorld for Probe {
        fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.writes.fetch_add(1, Ordering::Relaxed);
            self.owner.write(caller, edit);
        }
    }
    let cell = install_for_test();
    let probe = Probe { owner: cell.clone(), writes: AtomicUsize::new(0) };
    let request = request::new(cell.as_ref(), 1, 1, [1, 2], [2, 3], &[false; 17]);
    (cell.as_ref() as &dyn GameWorld)
        .update(|sim_world| {
            with_manager(
                &probe,
                |m, host, sim_world| {
                    use crate::astar::path_search::Bounded;

                    let (id, unit) = {
                        let w = &mut *sim_world;
                        let mut unit = Box::new(crate::world::Unit::new(true));
                        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
                        w.units_mut().insert(unit, false)
                    };
                    for reset in [true, false] {
                        host.prepare_bounded(Some(MapHandle::fixture(17)), sim_world);
                        host.bind_bounded(Some(unit), MachineType::LAND, None, None, sim_world);
                        assert_eq!(sim_world.units().holders(id), Some(2));
                        probe.writes.store(0, Ordering::Relaxed);
                        if reset {
                            m.reset(host, sim_world);
                        } else {
                            m.clear(host, sim_world);
                        }
                        assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                        assert_eq!(sim_world.units().holders(id), Some(1));
                        assert_eq!(sim_world.tile_searches.bounded, None);
                    }

                    let tile = host
                        .new_tile(TileSpec { map: Some(MapHandle::fixture(0x77)), kind: MachineType::LAND }, sim_world);
                    let graph = host.new_graph(MachineType::LAND, 5, sim_world);
                    m.retire_machine(host, MachineEnd::Release, SearchId::Tile(tile), None, sim_world);
                    m.retire_machine(host, MachineEnd::Release, SearchId::Graph(graph), None, sim_world);
                    m.new_node(host, Some(request), None, sim_world);
                    probe.writes.store(0, Ordering::Relaxed);
                    m.free_nodes(host, sim_world);
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                    assert!(m.spare_paths.is_empty() && m.spare_graphs.is_empty());
                    assert_eq!(request::get_in(sim_world, request).map(|r| r.references()), Some(1));
                    {
                        let w = &*sim_world;
                        assert!(w.graph_searches.get(graph).is_none());
                        assert_eq!(
                            super::super::path_search::tile_info_in(w, tile, false).machine_type,
                            MachineType::NO_WALKER
                        );
                    }

                    for queue in [Queue::Graph, Queue::Tile] {
                        let node = m.new_node(host, None, None, sim_world);
                        match queue {
                            Queue::Graph => {
                                m.node_mut(node).graph_machine = Some(host.new_graph(MachineType::LAND, 5, sim_world))
                            }
                            Queue::Tile => {
                                m.node_mut(node).path_machine = Some(host.new_tile(
                                    TileSpec { map: Some(MapHandle::fixture(0x77)), kind: MachineType::LAND },
                                    sim_world,
                                ))
                            }
                        }
                        let action = Expansion::prepare(m, queue, node, false).unwrap();
                        queue.entries(m).push_back(node);
                        m.active.push((action.pool, node));
                        m.reset(host, sim_world);
                        let replacement = m.new_node(host, None, None, sim_world);
                        assert_eq!(node, replacement);
                        m.node_mut(replacement).tile = (9, 7);
                        probe.writes.store(0, Ordering::Relaxed);
                        assert!(action.invalidated(m, host, sim_world));
                        assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                        assert!(m.spare_paths.is_empty() && m.spare_graphs.is_empty() && m.free.is_empty());
                        assert_eq!(m.node(replacement).tile, (9, 7));
                        let w = &*sim_world;
                        match action.search {
                            SearchId::Graph(id) => assert!(w.graph_searches.get(id).is_none()),
                            SearchId::Tile(id) => {
                                assert_eq!(
                                    super::super::path_search::tile_info_in(w, id, false).machine_type,
                                    MachineType::NO_WALKER
                                )
                            }
                        }
                        m.active.pop();
                        m.reset(host, sim_world);
                    }
                },
                sim_world,
            )
        })
        .unwrap();
}

/// The pending units ask again last first, then none is pending.
#[test]
fn pending_last_first() {
    let sim_world = &mut crate::World::new();
    let mut host = Fake::new(3, 1);
    let mut m = PathManager::default();
    m.pending.push(Pending { unit: 4, x: 1, y: 1 });
    m.pending.push(Pending { unit: 5, x: 2, y: 2 });
    m.request_pending_paths(&mut host, sim_world);
    assert!(m.pending.is_empty());
    let units = host.pending;
    assert_eq!(units, [unit(5), unit(4)]);
}

#[test]
fn native_pending_walkers_skip_saved_searches_before_retrying_in_reverse() {
    let sim_world = &mut crate::World::new();
    let mut world = crate::World::new();
    install(&mut world);
    let installed = world.path_manager.as_mut().unwrap();
    installed.stage_walkers((4..=7).map(|unit| Pending { unit, x: unit as i32, y: 1 })).unwrap();
    let mut map = crate::world::Map::new(1.0);
    map.rts.size = 4;
    world.install_map(Box::new(map));
    // The game's header has no map yet, as during a load.
    let header = crate::world::view_tests::FakeWorld::default();
    let records = crate::world::WorldView::fixture(&header).fixture_records();
    crate::world::game_hooks::GameSession::publish(&mut world, records);
    assert!(crate::units::world_save::restore_map(&world).is_none());
    let mut storage = crate::astar::storage::Storage::new(crate::astar::storage::StorageKind::Hashed);
    storage.init(4, 4, crate::astar::storage::GridKind::Hashed);
    let mut search = SavedSearch { unit: 5, ..Default::default() };
    search.lists.storage = storage.to_bytes();
    search.m.fields[4..].fill(4);
    // A search on a map of another size, or from beyond it, stays out.
    for edit in [|s: &mut SavedSearch| s.m.fields[6] = 5, |s: &mut SavedSearch| s.m.start = [0, 4]] {
        let mut other = search.clone();
        edit(&mut other);
        assert_ne!(LoadedPaths::Searches(vec![other]).install(&mut world), 0);
    }
    assert_eq!(LoadedPaths::Searches(vec![search]).install(&mut world), 0);
    assert_eq!(LoadedPaths::Graphs(vec![SavedGraph { unit: 6, ..Default::default() }]).install(&mut world), 0);

    let installed = world.path_manager.as_mut().unwrap();
    assert!(installed.has_pending_walkers().unwrap());
    let manager = installed.queues_mut().unwrap();
    let mut host = Fake::new(3, 1);
    manager.reset(&mut host, sim_world);
    manager.request_pending_paths(&mut host, sim_world);
    assert_eq!(host.pending, [unit(7), unit(4)]);
    assert!(!installed.has_pending_walkers().unwrap());
}

/// The region updates: scheduled now or after the delay, rebuilt when due.
#[test]
fn region_updates() {
    let sim_world = &mut crate::World::new();
    let mut host = Fake::new(3, 1);
    let mut m = PathManager::default();
    m.set_region_updates(PathClock { time: 500, ..Default::default() }, true, true);
    assert!(m.updating_regions);
    assert_eq!(m.next_region_time, 501);
    host.time = 501;
    host.update(&mut m, sim_world);
    // the fake's rebuild answers 0: not done, again in 0.1 s
    assert!(m.updating_regions);
    assert_eq!(m.next_region_time, 601);
}

#[test]
fn region_checks_reuse_opening_time_only_until_tile_callbacks_run() {
    let sim_world = &mut crate::World::new();
    let mut host = Fake::new(3, 32);
    let mut manager = PathManager::default();
    manager.set_region_updates(PathClock { time: 500, ..Default::default() }, true, true);
    host.time = 501;
    host.update_at(&mut manager, 500, sim_world);
    assert_eq!(manager.next_region_time, 501);

    manager.request_unit_path(&mut host, unit(7), (1, 2), (5, 6), true, -1, false, None, false, sim_world);
    assert!(!manager.paths.is_empty());
    host.update_at(&mut manager, 500, sim_world);
    assert_eq!(manager.next_region_time, 601);
}

#[test]
fn borrowed_pruning_preserves_loading_regions_and_skips_missing_units() {
    use crate::astar::pm_record::TileKey;
    let world = crate::World::new();
    let mut manager = PathManager::default();
    manager.record.regions.entry(17).or_default().insert(TileKey::new(1, 4), 8);
    manager.set_region_updates(PathClock { time: 50, ..Default::default() }, true, true);
    let loading = PathClock { time: 50, loading: true, ..Default::default() };
    assert!(Resume::Prune { history: false, regions: true }.read(&world, &mut manager, loading).is_none());
    assert_eq!(manager.record.regions.len(), 1);
    let prune = Resume::Prune { history: false, regions: true };
    assert!(prune.read(&world, &mut manager, PathClock::read(&world)).is_none());
    assert!(manager.record.regions.is_empty());
    let resumed = Resume::AfterStranded(vec![17].into_iter());
    let clock = PathClock { time: 51, ..Default::default() };
    assert!(matches!(resumed.read(&world, &mut manager, clock), Some(Work::Rebuild(51))));
}

#[test]
fn stranded_report_uses_the_controller_installed_after_cancellation() {
    use crate::units::player_kind::EeUnitsPlayerKindTag;
    let mut w = crate::World::new();
    let player = crate::ids::PlayerId::new(1).unwrap();
    let mut ai = Box::new(crate::world::Player::new_computer());
    ai.kind.kind = EeUnitsPlayerKindTag::Computer;
    ai.computer_mut().unwrap().fields.lists = Some(Box::default());
    w.set_player(player, ai);
    let mut obj = Box::new(crate::world::Unit::new(true));
    obj.rts.unit_id = 56;
    let (id, unit) = w.units_mut().insert(obj, false);
    install(&mut w);
    let running = w.path_manager.as_mut().unwrap().reserve().unwrap();
    let mut pending = None;
    let report = PathMutation::Schedule(PathBatch {
        report: Some(unit),
        schedule: PathSchedule {
            running: &running,
            work: &mut pending,
            scope: None,
            resume: Some(Resume::AfterStranded(vec![76].into_iter())),
        },
    });
    w.units_mut().get_mut(id).unwrap().rts.player = Some(player);
    assert!(report.advance(&mut w).is_none());
    assert_eq!(w.units().holders(id), Some(2));
    assert_eq!(w.player(player).unwrap().computer().unwrap().fields.lists().kill, [56]);
    assert!(pending.is_none());
}

#[test]
fn region_prune_reports_in_order_then_publishes_for_reentrant_repair() {
    use crate::astar::pm_record::TileKey;
    use crate::ids::{PlayerId, SavedUnitId};
    use crate::units::player_kind::EeUnitsPlayerKindTag;
    let fixture = install_for_test();
    let owner: &dyn GameWorld = fixture.as_ref();
    let player = PlayerId::new(1).unwrap();
    let ids = [17, 23].map(|n| SavedUnitId::from_parts(player, n).raw());
    let keys = owner.update(|world| {
        world.install_map(Box::new(crate::world::Map::new(1.)));
        let mut ai = Box::new(crate::world::Player::new_computer());
        ai.kind.kind = EeUnitsPlayerKindTag::Computer;
        ai.computer_mut().unwrap().fields.lists = Some(Box::default());
        let keys = ids.map(|id| {
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.player = Some(player);
            u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            u.rts.unit_id = id;
            let (key, handle) = world.units_mut().insert(u, false);
            let bucket = &mut ai.buckets[id as usize & 127];
            bucket.first = Some(handle);
            bucket.count = 1;
            key
        });
        world.set_player(player, ai);
        assert_eq!(crate::astar::pm_host::saved_unit(world, ids[0]), None);
        world.set_standalone_rate(2, 1.);
        keys
    });
    let mut tick = owner.update(|sim_world| PathUpdate::begin(owner, sim_world)).unwrap();

    // A queued machine can release or reassign this unit on cancellation.
    // The same scheduling logic must pause before notifying its controller.
    owner
        .update(|world| {
            tick.running.edit(world, |_, manager| {
                let path_machine = Some(TileSearchId::fixture(90));
                manager.nodes.push(Node { unit: ids[0], path_machine, ..Default::default() });
                manager.paths.push_back(0);
            })
        })
        .unwrap();
    let mut pending = None;
    let edit = PathMutation::Schedule(PathBatch {
        schedule: PathSchedule {
            running: &tick.running,
            work: &mut pending,
            scope: None,
            resume: Some(Resume::AfterStranded(vec![ids[0] as i32].into_iter())),
        },
        report: None,
    });
    owner.update(|world| {
        assert!(edit.advance(world).is_none());
        assert_eq!(world.units().holders(keys[0]), Some(1));
    });
    assert!(matches!(pending, Some(Work::Stranded { .. })));
    owner
        .update(|world| {
            tick.running.edit(world, |_, manager| {
                manager.paths.clear();
                manager.nodes.clear();
                manager.updating_regions = true;
                manager.next_region_time = 0;
                for id in ids {
                    manager.record.regions.entry(id as i32).or_default().insert(TileKey::new(1, 4), 8);
                }
            })
        })
        .unwrap();
    // A queue with no entries left after its search normally resumes here.
    // Both notices and the first repair must fit in this one World borrow.
    tick.work = Some(Work::Tiles(0, QueuePass::default()));
    let Some(batch) = owner.update(|sim_world| tick.run(sim_world)) else { panic!("pruning due") };
    let output = owner.update(|world| {
        let output = batch.advance(world).expect("repair started without another phase");
        assert_eq!(world.player(player).unwrap().computer().unwrap().fields.lists().kill, [ids[1], ids[0]]);
        for key in keys {
            assert_eq!(world.units().holders(key), Some(2));
        }
        output
    });
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |nested, _, _sim_world| {
                    assert!(nested.record.regions.is_empty());
                    assert!(nested.updating_regions);
                    nested.next_region_time = 88;
                },
                sim_world,
            )
        })
        .expect("published while the writer can reenter");
    let finish = output.commit().expect("finish after the final sector output");
    assert!(owner.update(|world| finish.advance(world)).is_none());
    assert!(owner.update(|sim_world| tick.run(sim_world)).is_none());
    drop(tick);
    assert_eq!(
        owner.update(|sim_world| with_manager(
            owner,
            |m, _, _sim_world| (m.next_region_time, m.updating_regions),
            sim_world
        )),
        Some((88, false))
    );
}

#[test]
fn quiet_group_request_finishes_in_the_admitting_edit() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Single(Arc<TestOwner>, AtomicUsize);
    impl GameWorld for Single {
        fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.1.fetch_add(1, Ordering::Relaxed);
            self.0.write(caller, &mut |world| {
                edit(world);
                let manager = world.path_manager.as_ref().unwrap().manager.as_ref().expect("queue remains installed");
                assert_eq!(manager.spare_graphs.len(), 1);
                assert_eq!(manager.next_request_id, 1);
            });
        }
    }
    let owner = install_for_test();
    let probe = Single(owner.clone(), AtomicUsize::new(0));
    let order = PathCall::RequestPath {
        player: 2,
        from: (0, 0),
        to: (3, 4),
        flags: Default::default(),
        kind: MachineType::LAND,
        revs: 24,
        modifier: None,
        unlimited: false,
    };
    let request = (&probe as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| call(&probe, order, sim_world))
        .request()
        .unwrap();
    assert_eq!(probe.1.load(Ordering::Relaxed), 1);
    assert!(request::is_done(owner.as_ref(), request));
    assert_eq!(request::references(owner.as_ref(), request), Some(1));
    let traced = install_for_test();
    let session: &dyn GameWorld = traced.as_ref();
    session.inspect(|w| w.shared.recording.clone()).attach(std::io::sink(), &[]).unwrap();
    let other = session.update(|sim_world| call(session, order, sim_world)).request().unwrap();
    assert_eq!(request::record(owner.as_ref(), request), request::record(session, other));
    (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| request::dereference(owner.as_ref(), request, sim_world));
    session.update(|sim_world| request::dereference(session, other, sim_world));
}

fn movement_map(world: &mut crate::World) -> Option<MapHandle> {
    movement_grid(world, 8)
}

fn movement_grid(world: &mut crate::World, size: usize) -> Option<MapHandle> {
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = size as _;
    map.rts.u19561c = 8;
    map.reserve_tiles(size * size);
    map.reset_grid(size * size);
    for x in 0..size {
        for y in 0..size {
            let (id, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(id));
        }
    }
    Some(world.install_map(map))
}

#[test]
fn short_search_keeps_pmsp_before_asrn_and_abandons_a_replacement() {
    use crate::astar::path_search::{tile_info_in, PathSearch, ShortPath};
    use crate::astar::search_note::TAG_TILE_RUN;
    const PMSP: u32 = 0x5053_4d50;
    struct Writer {
        owner: Weak<TestOwner>,
        replace_at: Option<u32>,
        tags: Arc<Mutex<Vec<u32>>>,
    }
    impl crate::app::capture::WorldWriter for Writer {
        fn write(&mut self, bytes: &[u8], world: &mut crate::World) -> std::io::Result<usize> {
            let tag = u32::from_le_bytes(bytes[..4].try_into().unwrap());
            self.tags.lock().unwrap().push(tag);
            let _owner = self.owner.upgrade().unwrap();

            assert!(world.path_manager.as_ref().unwrap().queues().is_some());
            assert_eq!(
                tile_info_in(world, TileSearchId::fixture(1), false).machine_type == MachineType::NO_WALKER,
                tag == TAG_TILE_RUN
            );
            if self.replace_at == Some(tag) {
                world.path_manager = None;
                install(world);
                world.tile_searches = Default::default();
                assert_eq!(
                    world.tile_searches.insert(PathSearch::new(true, MachineType::new(77), None)),
                    TileSearchId::fixture(1)
                );
            }
            Ok(bytes.len())
        }
    }
    let mut quiet = None;
    for (capture, replace_at) in [(false, None), (true, None), (true, Some(PMSP)), (true, Some(TAG_TILE_RUN))] {
        let cell = install_for_test();
        let owner: &dyn GameWorld = cell.as_ref();
        let map = owner.update(movement_map);
        // A prior map reset advances the pool epoch. The writer must
        // still return the same result unless it replaces this manager.
        owner
            .update(|sim_world| {
                with_manager(owner, |manager, host, sim_world| manager.reset(host, sim_world), sim_world)
            })
            .unwrap();
        let tags = Arc::new(Mutex::new(Vec::new()));
        if capture {
            let recording = owner.inspect(|world| world.shared.recording.clone());
            recording.attach_in(Writer { owner: Arc::downgrade(&cell), replace_at, tags: tags.clone() }, &[]).unwrap();
        }
        let request = ShortPath {
            unit: None,
            spec: TileSpec { map, kind: MachineType::LAND },
            tiles: [(1, 3), (6, 3)],
            queued: 0,
        };
        let result = owner
            .update(|sim_world| {
                with_manager(owner, |m, host, sim_world| m.launch_short(host, request, sim_world), sim_world)
            })
            .flatten();
        let info = owner.inspect(|world| tile_info_in(world, TileSearchId::fixture(1), true));
        if capture {
            let expected = if replace_at == Some(PMSP) { vec![PMSP] } else { vec![PMSP, TAG_TILE_RUN] };
            assert_eq!(*tags.lock().unwrap(), expected);
        }
        if replace_at.is_some() {
            assert_eq!(result, None);
            assert_eq!(info.machine_type, MachineType::new(77));
        } else if capture {
            assert_eq!(quiet, Some((result, info)));
        } else {
            assert!(result.is_some());
            quiet = Some((result, info));
        }
    }
}

#[test]
fn captured_short_search_in_a_reset_pool_continues_with_a_full_route() {
    use crate::astar::search_note::TAG_TILE_RUN;
    #[derive(Clone, Default)]
    struct Runs(Arc<Mutex<Vec<i32>>>);
    impl std::io::Write for Runs {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if u32::from_le_bytes(bytes[..4].try_into().unwrap()) == TAG_TILE_RUN {
                self.0.lock().unwrap().push(i32::from_le_bytes(bytes[8..12].try_into().unwrap()));
            }
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let owner: &dyn GameWorld = &TestOwner::default();
    let (unit, recording) = owner.update(|world| {
        movement_grid(world, 32);
        world.set_standalone_rate(2, 1.);
        let mut terrain = crate::astar::cm::EeAStarCmRecord::new();
        terrain.width = 32;
        terrain.height = 32;
        terrain.continent_ids = Some(vec![1; 32 * 32].into());
        install_standalone(world, terrain);
        let class = crate::ids::ClassId::new(1);
        let mut land = crate::world::UnitClass::new();
        land.fields.terrain_types[0] = true;
        world.unit_classes_mut().insert(class, land);
        let mut row = Box::new(crate::world::Unit::new(true));
        row.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        row.rts.unit_id = 17;
        row.unit.unit_class = Some(class);
        let (_, unit) = world.units_mut().insert(row, false);
        world.unit_ids.register(17, unit);
        (unit, world.shared.recording.clone())
    });
    let runs = Runs::default();
    recording.attach(runs.clone(), &[]).unwrap();
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    m.reset(host, sim_world);
                    assert_ne!(m.pool, 0);
                    // The short budget cannot span the route. Publishing its capture
                    // must not make this already-reset pool appear newly retired.
                    m.request_unit_path(host, Some(unit), (3, 6), (26, 29), false, -1, false, None, false, sim_world);
                },
                sim_world,
            )
        })
        .unwrap();
    assert_eq!(*runs.0.lock().unwrap(), [4, 1]);
}

#[test]
fn short_reset_drops_only_the_old_walker_and_preserves_a_nested_bounded_slot() {
    use crate::astar::path_search::{bounded_handle, tile_info_in, Bounded, ShortPath};
    use crate::astar::search_note::TAG_TILE_RUN;
    struct Reset {
        owner: Weak<TestOwner>,
        tag: u32,
    }
    impl crate::app::capture::WorldWriter for Reset {
        fn write(&mut self, bytes: &[u8], world: &mut crate::World) -> std::io::Result<usize> {
            if self.tag == u32::from_le_bytes(bytes[..4].try_into().unwrap()) {
                let owner = self.owner.upgrade().unwrap();
                with_manager(
                    owner.as_ref(),
                    |m, host, sim_world| {
                        m.reset(host, sim_world);
                        assert_eq!(
                            host.prepare_bounded(Some(MapHandle::fixture(19)), sim_world),
                            Some(TileSearchId::fixture(2))
                        );
                    },
                    world,
                )
                .unwrap();
            }
            Ok(bytes.len())
        }
    }

    for tag in [0x5053_4d50, TAG_TILE_RUN] {
        let cell = install_for_test();
        let owner: &dyn GameWorld = cell.as_ref();
        let (map, id, unit, recording) = owner.update(|world| {
            let map = movement_map(world);
            let mut row = Box::new(crate::world::Unit::new(true));
            row.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            let (id, unit) = world.units_mut().insert(row, false);
            (map, id, unit, world.shared.recording.clone())
        });
        recording.attach_in(Reset { owner: Arc::downgrade(&cell), tag }, &[]).unwrap();
        let request = ShortPath {
            unit: Some(unit),
            spec: TileSpec { map, kind: MachineType::LAND },
            tiles: [(1, 3), (6, 3)],
            queued: 0,
        };
        assert_eq!(
            owner.update(|sim_world| with_manager(
                owner,
                |m, host, sim_world| m.launch_short(host, request, sim_world),
                sim_world
            )),
            Some(None)
        );
        assert_eq!(bounded_handle(owner), Some(TileSearchId::fixture(2)));
        owner.inspect(|world| {
            assert_eq!(tile_info_in(world, TileSearchId::fixture(1), false).machine_type, MachineType::NO_WALKER);
            assert_eq!(tile_info_in(world, TileSearchId::fixture(2), false).machine_type, MachineType::BOUNDED);
            assert_eq!(world.units().holders(id), Some(1));
        });
    }
}

#[test]
fn quiet_short_search_releases_the_walker_and_the_implicit_node_after_delivery() {
    use crate::astar::path_search::{ShortPath, ShortStep};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let (map, id, unit) = owner.update(|world| {
        let map = movement_map(world);
        let mut row = Box::new(crate::world::Unit::new(true));
        row.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        row.complex.is_path_done = false;
        let (id, unit) = world.units_mut().insert(row, false);
        (map, id, unit)
    });
    let request = ShortPath {
        unit: Some(unit),
        spec: TileSpec { map, kind: MachineType::LAND },
        tiles: [(1, 3), (6, 3)],
        queued: 0,
    };
    let step = owner.update(|world| request.start(world)).continue_value().unwrap();
    assert!(matches!(step, ShortStep::Deliver(_, _)));
    assert_eq!(owner.inspect(|world| world.units().holders(id)), Some(3));
    let mut services = test_services(owner);
    assert!(owner
        .update(|sim_world| super::super::pm_bounded::try_short_path(&mut services, request, step, None, sim_world))
        .is_some());
    owner.inspect(|world| {
        assert_eq!(world.units().holders(id), Some(1));
        assert!(world.units().get(id).unwrap().complex.is_path_done);
    });
}

struct TileWriter {
    owner: Weak<TestOwner>,
    replace: bool,
}
impl crate::app::capture::WorldWriter for TileWriter {
    fn write(&mut self, bytes: &[u8], world: &mut crate::World) -> std::io::Result<usize> {
        use crate::astar::path_search::{tile_info_in, PathSearch};
        use crate::astar::search_note::TAG_TILE_RUN;
        assert_eq!(u32::from_le_bytes(bytes[..4].try_into().unwrap()), TAG_TILE_RUN);
        let _owner = self.owner.upgrade().unwrap();

        assert!(world.path_manager.as_ref().unwrap().queues().is_some());
        assert_eq!(tile_info_in(world, TileSearchId::fixture(1), false).machine_type, MachineType::NO_WALKER);
        if self.replace {
            world.path_manager = None;
            install(world);
            world.tile_searches = Default::default();
            assert_eq!(
                world.tile_searches.insert(PathSearch::new(false, MachineType::new(77), None)),
                TileSearchId::fixture(1)
            );
        }
        Ok(bytes.len())
    }
}

#[test]
fn bounded_queries_select_the_map_once_and_run_outside_the_opening_edit() {
    let sim_world = &mut crate::World::new();
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let map = owner.update(movement_map);
    let tiles = [(1, 3), (6, 3)];
    let (input, result) = owner.update(|sim_world| {
        crate::astar::pm_capture::bounded(
            owner,
            crate::astar::pm_capture::EntryPoint::FindBoundedPath,
            None,
            tiles,
            |world| (map, world.map().unwrap().key()),
            |_, _| panic!("no capture installed"),
            |_, _, capture, _sim_world| {
                assert!(capture.is_none());
                assert_eq!(_sim_world.map().unwrap().key(), map);
            },
            sim_world,
        )
    });
    assert_eq!((input, result), (map, Some(())));

    // Still return the caller's data when the manager is missing. An
    // unowned map must never be resolved on this path.
    let result = crate::astar::pm_capture::bounded(
        &TestOwner::default(),
        crate::astar::pm_capture::EntryPoint::FindBoundedPath,
        None,
        tiles,
        |_| (map, 29),
        |_, _| unreachable!(),
        |_, _, _, _sim_world| unreachable!(),
        sim_world,
    );
    assert_eq!(result, (29, None::<()>));
}

#[test]
fn bounded_readers_skip_a_replacement_after_asrn() {
    use crate::astar::{path_search::tile_info_in, pm_bounded};
    for with_margin in [true, false] {
        let cell = install_for_test();
        let owner: &dyn GameWorld = cell.as_ref();
        let map = owner.update(movement_map);
        let recording = owner.inspect(|world| world.shared.recording.clone());
        recording.attach_in(TileWriter { owner: Arc::downgrade(&cell), replace: true }, &[]).unwrap();
        let mut host = test_services(owner);
        let search = crate::astar::pm_entry::WindowSearch {
            unit: None,
            from: (1, 3),
            to: (6, 3),
            window: Default::default(),
            kind: MachineType::LAND,
            revs: 6,
            modifier: None,
            visited: false,
        };
        let route = owner.inspect(|world| pm_bounded::BoundedRoute::read(world, map, [search.from, search.to]));
        if with_margin {
            let result = owner.update(|sim_world| {
                pm_bounded::find_bounded_path(&mut host, None, route, MachineType::LAND, 6, sim_world)
            });
            assert_eq!(result, (false, Vec::new()));
        } else {
            let (path, seen) = owner.update(|sim_world| pm_bounded::find_path(&mut host, route, search, sim_world));
            assert!(seen.is_empty());
            assert!(path.is_empty());
        }
        assert_eq!(
            owner.inspect(|world| tile_info_in(world, TileSearchId::fixture(1), false).machine_type),
            MachineType::new(77)
        );
    }
}

#[test]
fn first_tile_run_matches_capture_and_keeps_a_replacement_machine() {
    use crate::astar::path_search::{tile_info_in, TileMachines};
    let mut quiet = None;
    for (capture, replace) in [(false, false), (true, false), (true, true)] {
        let cell = install_for_test();
        let owner: &dyn GameWorld = cell.as_ref();
        let map = owner.update(movement_map);
        if capture {
            let recording = owner.inspect(|w| w.shared.recording.clone());
            recording.attach_in(TileWriter { owner: Arc::downgrade(&cell), replace }, &[]).unwrap();
        }
        let result = owner.update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    let machine = host.new_tile(TileSpec { map, kind: MachineType::LAND }, sim_world);
                    let args = TileStart { unit: None, tiles: [(1, 3), (6, 3)], limit: 1, max_revs: Some(-1) };
                    m.launch_tile(host, machine, args, sim_world)
                },
                sim_world,
            )
        });
        assert_eq!(result.is_none(), replace);
        let info = owner.inspect(|w| tile_info_in(w, TileSearchId::fixture(1), true));
        if replace {
            assert_eq!(info.machine_type, MachineType::new(77));
        } else if capture {
            assert_eq!(quiet, Some((result, info)));
        } else {
            quiet = Some((result, info));
        }
    }
}

#[test]
fn first_graph_run_is_borrowed_until_capture_and_cannot_overwrite_a_replacement() {
    use crate::astar::{
        graph_search::{GraphMachines, GraphSearch},
        search_note::TAG_GRAPH_RUN,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Probe {
        owner: Arc<TestOwner>,
        writes: AtomicUsize,
    }
    impl GameWorld for Probe {
        fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.writes.fetch_add(1, Ordering::Relaxed);
            self.owner.write(caller, edit);
        }
    }
    struct Writer {
        owner: Weak<TestOwner>,
        replace: bool,
    }
    impl crate::app::capture::WorldWriter for Writer {
        fn write(&mut self, bytes: &[u8], world: &mut crate::World) -> std::io::Result<usize> {
            assert_eq!(u32::from_le_bytes(bytes[..4].try_into().unwrap()), TAG_GRAPH_RUN);
            let _owner = self.owner.upgrade().unwrap();

            assert!(world.path_manager.as_ref().unwrap().queues().is_some());
            assert!(world.graph_searches.get(GraphSearchId::fixture(1)).is_none());
            if self.replace {
                world.path_manager = None;
                install(world);
                world.graph_searches = Default::default();
                assert_eq!(
                    world.graph_searches.insert(GraphSearch::new(MachineType::new(77), 5)),
                    GraphSearchId::fixture(1)
                );
            }
            Ok(bytes.len())
        }
    }
    for (capture, replace) in [(false, false), (true, false), (true, true)] {
        let owner = install_for_test();
        let probe = Probe { owner: owner.clone(), writes: AtomicUsize::new(0) };
        if capture {
            let recording = (owner.as_ref() as &dyn GameWorld).inspect(|w| w.shared.recording.clone());
            recording.attach_in(Writer { owner: Arc::downgrade(&owner), replace }, &[]).unwrap();
        }
        let result = (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            with_manager(
                &probe,
                |m, host, sim_world| {
                    let machine = host.new_graph(MachineType::LAND, 5, sim_world);
                    let start = GraphStart {
                        target: GraphTarget { unit: None, request: None },
                        modifier: None,
                        tiles: [(1, 2), (3, 4)],
                        player: 1,
                        unlimited: false,
                    };
                    probe.writes.store(0, Ordering::Relaxed);
                    let result = m.launch_graph(host, machine, start, 24, sim_world);
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                    assert_eq!(result.is_some(), !replace);
                },
                sim_world,
            )
        });
        assert_eq!(result.is_some(), !replace);
        let info = crate::astar::graph_search::graph_search_info(owner.as_ref(), GraphSearchId::fixture(1));
        assert_eq!(info.machine_type, if replace { MachineType::new(77) } else { MachineType::LAND });
        if !replace {
            assert_eq!(info.max_revs, 24);
        }
    }
}

struct CountQueueEdits(Arc<TestOwner>, std::sync::atomic::AtomicUsize);
impl GameWorld for CountQueueEdits {
    fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
        self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.0.write(caller, edit);
    }
}

#[test]
fn forced_group_completion_leaves_the_queue_front_and_pass_count_untouched() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let probe = CountQueueEdits(cell.clone(), AtomicUsize::new(0));
    let machine = owner.update(crate::astar::graph_search::tests::group_search);
    let request = request::from_record(owner, &RequestRecord::default());
    (&probe as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| {
            with_manager(
                &probe,
                |manager, host, sim_world| {
                    let first = manager.new_node(host, None, None, sim_world);
                    let target = manager.new_node(host, Some(request), None, sim_world);
                    manager.node_mut(target).graph_machine = Some(machine);
                    manager.node_mut(target).passes = 4;
                    manager.auto_paths.extend([first, target]);
                    probe.1.store(0, Ordering::Relaxed);
                    manager.complete_auto_path(host, request, sim_world);
                    assert_eq!(probe.1.load(Ordering::Relaxed), 0);
                    assert_eq!(manager.auto_paths, [first]);
                    assert_eq!(manager.node(target).passes, 4);
                    assert_eq!(manager.free, [target]);
                    assert_eq!(request::get_in(sim_world, request).unwrap().record().path.len(), 5);
                    assert_eq!(request::get_in(sim_world, request).map(|r| r.references()), Some(2));
                },
                sim_world,
            )
        })
        .unwrap();
}

#[test]
fn quiet_group_settlement_returns_the_queues_and_request_in_one_edit() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    for complete in [false, true] {
        let cell = install_for_test();
        let owner: &dyn GameWorld = cell.as_ref();
        let probe = CountQueueEdits(cell.clone(), AtomicUsize::new(0));
        let machine = owner.update(crate::astar::graph_search::tests::group_search);
        let request = request::from_record(owner, &RequestRecord::default());
        let target = owner
            .update(|sim_world| {
                with_manager(
                    owner,
                    |m, host, sim_world| {
                        let n = m.new_node(host, Some(request), None, sim_world);
                        m.node_mut(n).graph_machine = Some(machine);
                        m.node_mut(n).passes = 4;
                        m.auto_paths.push_back(n);
                        n
                    },
                    sim_world,
                )
            })
            .unwrap();
        if complete {
            (&probe as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| call(&probe, PathCall::CompleteAutoPath { request }, sim_world));
        } else {
            (&probe as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| request::cancel_and_release(&probe, request, sim_world));
        }
        assert_eq!(probe.1.load(Ordering::Relaxed), 1);
        owner.inspect(|world| {
            let m = world.path_manager.as_ref().unwrap().queues().unwrap();
            assert!(m.auto_paths.is_empty());
            assert_eq!(m.free, [target]);
            assert_eq!(m.node(target).passes, 4);
            assert_eq!(m.spare_graphs.back(), Some(&machine));
        });
        assert_eq!(request::references(owner, request), Some(if complete { 2 } else { 1 }));
        let route = request::record(owner, request);
        assert_eq!(route.r.done, complete);
        assert_eq!(route.path.len(), if complete { 5 } else { 0 });
    }
}

#[test]
fn group_replay_only_advances_the_saved_route_with_or_without_capture() {
    use crate::world::game_hooks::WorldStore;
    for capture in [false, true] {
        let store = WorldStore::new(crate::World::new());
        store.update(install);
        let machines = store.update(crate::astar::graph_search::tests::graph_queue);
        let request = request::from_record(&store, &RequestRecord::default());
        let ids: [u32; 4] = (&store as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| {
                with_manager(
                    &store,
                    |m, host, sim_world| {
                        std::array::from_fn(|i| {
                            let n = m.new_node(host, (i == 1).then_some(request), None, sim_world);
                            m.node_mut(n).graph_machine = Some(machines[i]);
                            m.node_mut(n).passes = 1;
                            m.auto_paths.push_back(n);
                            n
                        })
                    },
                    sim_world,
                )
            })
            .unwrap();
        if capture {
            store.shared().recording.attach(std::io::sink(), &[]).unwrap();
        }
        assert!((&store as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| replay_graph(
            &store,
            request,
            Some(3),
            sim_world
        )));
        store.inspect(|world| {
            let m = world.path_manager.as_ref().unwrap().queues().unwrap();
            assert_eq!(m.auto_paths, [ids[0], ids[2], ids[3], ids[1]]);
            assert_eq!(ids.map(|id| m.node(id).passes), [1, 3, 1, 1]);
            assert_eq!(machines.map(|h| world.graph_searches.get(h).unwrap().goal().rev_limit), [15, 17, 15, 15]);
        });
    }
}

#[test]
fn completed_group_route_is_delivered_and_recycled_in_the_borrowed_pass() {
    let mut world = crate::World::new();
    let machine = crate::astar::graph_search::tests::group_search(&mut world);
    let request = request::from_record_in(&mut world, RequestRecord::default());
    let mut manager = PathManager::default();
    manager.nodes.push(Node {
        graph_machine: Some(machine),
        unit: EE_PATH_NO_UNIT,
        request: Some(request),
        passes: 1,
        ..Default::default()
    });
    manager.auto_paths.push_back(0);
    let mut pass = QueuePass::default();
    assert!(pass.advance(Queue::Graph, &mut world, &mut manager));
    assert!(pass.delivery.is_none());
    assert!(manager.auto_paths.is_empty());
    assert_eq!(manager.free, [0]);
    assert_eq!(manager.spare_graphs.back(), Some(&machine));
    assert_eq!((manager.node(0).request, manager.node(0).passes), (Some(request), 2));
    let route = request::get_in(&world, request).unwrap().record();
    assert!(route.r.done);
    assert_eq!(route.path, [[10, 0], [20, 0], [30, 0], [40, 0], [50, 0]]);
    assert_eq!(route.r.length, 100);
}

#[test]
fn quiet_and_captured_graph_passes_rotate_the_same_nodes_before_pmrq() {
    use crate::astar::search_note::TAG_GRAPH_RUN;
    const PMRQ: u32 = u32::from_le_bytes(*b"PMRQ");
    struct Writer {
        owner: Weak<TestOwner>,
        tags: Arc<Mutex<Vec<u32>>>,
    }
    impl crate::app::capture::WorldWriter for Writer {
        fn write(&mut self, bytes: &[u8], world: &mut crate::World) -> std::io::Result<usize> {
            let tag = u32::from_le_bytes(bytes[..4].try_into().unwrap());
            let _owner = self.owner.upgrade().unwrap();

            let installed = world.path_manager.as_ref().unwrap();
            if tag == TAG_GRAPH_RUN {
                let manager = installed.queues().expect("writer can reenter");
                let node = manager.node(manager.auto_paths[0]);
                assert!(world.graph_searches.get(node.graph_machine.unwrap()).is_none());
                assert!(manager.active.contains(&(manager.pool, manager.auto_paths[0])));
            } else {
                assert_eq!(tag, PMRQ);
                assert!(installed.queues().is_none());
            }
            self.tags.lock().unwrap().push(tag);
            Ok(bytes.len())
        }
    }
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Quiet<'a> {
        owner: &'a TestOwner,
        edits: AtomicUsize,
    }
    impl GameWorld for Quiet<'_> {
        fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.edits.fetch_add(1, Ordering::Relaxed);
            self.owner.write(caller, &mut |world| {
                edit(world);
                let installed = world.path_manager.as_ref().unwrap();
                assert!(installed.manager.is_some(), "a quiet pass must not detach its queues");
                assert!(installed.queues().is_none(), "the tick still owns its reservation");
            });
        }
    }
    struct Captured<'a> {
        owner: &'a TestOwner,
        machines: [GraphSearchId; 4],
        detached: Mutex<Vec<[i32; 4]>>,
    }
    impl GameWorld for Captured<'_> {
        fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.owner.write(caller, edit);
        }
        fn observe_phase(&self, world: &mut crate::World) {
            if world.path_manager.as_ref().unwrap().manager.is_none() {
                let limits = self.machines.map(|h| world.graph_searches.get(h).unwrap().goal().rev_limit);
                self.detached.lock().unwrap().push(limits);
            }
        }
    }
    let advance = |capture: bool| {
        let cell = install_for_test();
        let owner: &dyn GameWorld = cell.as_ref();
        let machines = owner.update(crate::astar::graph_search::tests::graph_queue);
        owner
            .update(|sim_world| {
                with_manager(
                    owner,
                    |manager, host, sim_world| {
                        for machine in machines {
                            let n = manager.new_node(host, None, None, sim_world);
                            manager.node_mut(n).graph_machine = Some(machine);
                            manager.auto_paths.push_back(n);
                        }
                    },
                    sim_world,
                )
            })
            .unwrap();
        let tags = Arc::new(Mutex::new(Vec::new()));
        if capture {
            let recording = owner.inspect(|w| w.shared.recording.clone());
            recording.attach_in(Writer { owner: Arc::downgrade(&cell), tags: tags.clone() }, &[]).unwrap();
            let captured = Captured { owner: cell.as_ref(), machines, detached: Mutex::default() };
            assert!((&captured as &dyn GameWorld).update(|w| PathUpdate::begin(&captured, w).unwrap().run(w).is_none()));
            assert_eq!(*tags.lock().unwrap(), [TAG_GRAPH_RUN, TAG_GRAPH_RUN, TAG_GRAPH_RUN, PMRQ]);
            // Initial take, then one edit per writer return. Every resumed
            // manager sees the larger budget without another machine edit.
            assert_eq!(
                *captured.detached.lock().unwrap(),
                [[15, 15, 15, 15], [16, 15, 15, 15], [16, 16, 15, 15], [16, 16, 16, 15],]
            );
        } else {
            let quiet = Quiet { owner: cell.as_ref(), edits: AtomicUsize::new(0) };
            let mut tick = (&quiet as &dyn GameWorld).update(|w| PathUpdate::begin(&quiet, w)).unwrap();
            assert_eq!(quiet.edits.swap(0, Ordering::Relaxed), 1);
            assert!((&quiet as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| tick.run(sim_world))
                .is_none());
            assert_eq!(quiet.edits.load(Ordering::Relaxed), 1);
        }
        let queue = owner.update(|sim_world| with_manager(owner, |m, _, _sim_world| m.queued(), sim_world)).unwrap();
        assert_eq!(
            queue.iter().map(|q| q.machine).collect::<Vec<_>>(),
            [3, 0, 1, 2].map(|i| Some(SearchId::Graph(machines[i])))
        );
        assert_eq!(queue.iter().map(|q| q.passes).collect::<Vec<_>>(), [0, 1, 1, 1]);
        queue
    };
    assert_eq!(advance(false), advance(true));
}

#[test]
fn an_idle_tick_keeps_its_own_queues_until_the_guard_returns_them() {
    let first = install_for_test();
    let second = install_for_test();
    let mut tick = (first.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| PathUpdate::begin(first.as_ref(), sim_world))
        .unwrap();
    assert!((first.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| PathUpdate::begin(first.as_ref(), sim_world))
        .is_none());
    assert!(
        (second.as_ref() as &dyn GameWorld).update(|w| PathUpdate::begin(second.as_ref(), w).unwrap().run(w).is_none())
    );
    assert!((first.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| tick.run(sim_world))
        .is_none());
    drop(tick);
    assert!((first.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| PathUpdate::begin(first.as_ref(), sim_world))
        .is_some());
}

#[test]
fn abandoning_a_reservation_inside_an_edit_keeps_the_queues() {
    let fixture = install_for_test();
    let owner: &dyn GameWorld = fixture.as_ref();
    let tick = owner.update(|sim_world| PathUpdate::begin(owner, sim_world)).unwrap();
    owner.update(|world| {
        assert!(world.path_manager.as_ref().unwrap().queues().is_none());
        drop(tick);
        let m = world.path_manager.as_mut().unwrap().queues_mut().unwrap();
        m.next_request_id = 919;
        let restore = SavedSearches::take(world).unwrap();
        assert!(world.path_manager.as_ref().unwrap().queues().is_none());
        drop(restore);
        assert_eq!(world.path_manager.as_ref().unwrap().queues().unwrap().next_request_id, 919);
    });
}

#[test]
fn sector_repair_publishes_queues_through_output_and_restores_nested_edits() {
    let fixture = install_for_test();
    let owner: &dyn GameWorld = fixture.as_ref();
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, _, _sim_world| {
                    m.updating_regions = true;
                    m.next_region_time = 0;
                },
                sim_world,
            )
        })
        .unwrap();
    let mut tick = owner.update(|sim_world| PathUpdate::begin(owner, sim_world)).unwrap();
    let Some(repair) = owner.update(|sim_world| tick.run(sim_world)) else { panic!("region repair due") };
    let output = owner.update(|world| repair.advance(world)).expect("repair output");
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, _, _sim_world| {
                    assert!(m.updating_regions);
                    m.next_region_time = 777;
                },
                sim_world,
            )
        })
        .expect("nested manager during repair");
    let finish = output.commit().expect("finish after the final sector output");
    assert!(owner.update(|world| finish.advance(world)).is_none());
    assert!(owner.update(|sim_world| with_manager(owner, |_, _, _sim_world| (), sim_world)).is_none());
    owner.inspect(|world| {
        let m = world.path_manager.as_ref().unwrap().manager.as_ref().unwrap();
        assert!(!m.updating_regions);
        assert_eq!(m.next_region_time, 777);
    });
    assert!(owner.update(|sim_world| tick.run(sim_world)).is_none());
    drop(tick);
    assert_eq!(
        owner.update(|sim_world| with_manager(owner, |m, _, _sim_world| m.next_region_time, sim_world)),
        Some(777)
    );
}

#[test]
fn sector_completion_cannot_finalize_a_replacement_installation() {
    let fixture = install_for_test();
    let owner: &dyn GameWorld = fixture.as_ref();
    owner.update(|sim_world| with_manager(owner, |m, _, _sim_world| m.updating_regions = true, sim_world)).unwrap();
    let mut tick = owner.update(|sim_world| PathUpdate::begin(owner, sim_world)).unwrap();
    let Some(repair) = owner.update(|sim_world| tick.run(sim_world)) else { panic!("repair due") };
    let finish = owner.update(|world| repair.advance(world)).unwrap().commit().unwrap();
    owner.update(|world| {
        world.path_manager = None;
        install(world);
        world.path_manager.as_mut().unwrap().queues_mut().unwrap().updating_regions = true;
        assert!(finish.advance(world).is_none());
        assert!(world.path_manager.as_ref().unwrap().queues().unwrap().updating_regions);
    });
    assert!(owner.update(|sim_world| tick.run(sim_world)).is_none());
}

/// The dump's lines.
#[test]
fn dump_lines() {
    let mut host = Fake::new(3, 2);
    let mut m = PathManager::default();
    (host.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        m.request_unit_path(&mut host, unit(7), (1, 2), (5, 6), false, -1, false, None, false, sim_world)
    });
    m.pending.push(Pending { unit: 9, x: 3, y: 4 });
    let mut world = crate::World::new();
    let mut live = Box::new(crate::world::Unit::new(true));
    live.rts.unit_id = 7;
    let (_, handle) = world.units_mut().insert(live, false);
    world.unit_ids.register(7, handle);
    let mut search = crate::astar::path_search::PathSearch::new(false, MachineType::LAND, None);
    search.m.steps = 2;
    search.m.found = true;
    let n = m.paths[0];
    m.node_mut(n).path_machine = Some(world.tile_searches.insert(search));
    install(&mut world);
    let cell = TestOwner(Mutex::new(world));
    (&cell as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| with_manager(&cell, |manager, _, _sim_world| *manager = m, sim_world))
        .unwrap();
    let owner: &dyn GameWorld = &cell;
    let (detail, s) = owner.update(|world| (dump_out_of_synch(world), dump_sim(world)));
    let detail = detail.into_text();
    assert!(detail.contains("Path for Unit: 7 to (5,6) has been queued 1 time."));
    assert_eq!(
        s,
        "PATHS 1: u7@5,6/p1/s2/f1\nAUTOPATHS 0:\nPENDING 1: u9@3,4\nPATHMANAGER history=1 regions=0 prunehistory=0 \
         pruneregions=0 nextrequest=0 nextregion=0 updating=0\nBOUNDED 0 bytes=0 hash=811c9dc5\n"
    );
}

#[test]
fn search_snapshot_keeps_queue_order_and_reserves_only_until_output_returns() {
    struct Output<'a> {
        owner: &'a dyn GameWorld,
        items: Vec<Item>,
    }
    impl FileOut for Output<'_> {
        fn put(&mut self, item: Item) {
            if self.items.is_empty() {
                assert!(self.owner.update(|world| SavedPart::Running.capture(world)).is_none());
            }
            self.items.push(item);
        }
    }
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let snapshot = owner.update(|world| {
        for id in [17, 3, 6] {
            let mut row = Box::new(crate::world::Unit::new(true));
            row.rts.unit_id = id;
            let (_, unit) = world.units_mut().insert(row, false);
            world.unit_ids.register(id, unit);
            let machine = crate::astar::path_search::PathSearch::new(
                id == 3,
                if id == 3 { MachineType::BOUNDED } else { MachineType::LAND },
                None,
            );
            let path = world.tile_searches.insert(machine);
            let m = world.path_manager.as_mut().unwrap().queues_mut().unwrap();
            let n = m.take_node();
            m.node_mut(n).unit = id;
            m.node_mut(n).path_machine = Some(path);
            m.paths.push_back(n);
        }
        SavedPart::Searches.capture(world).unwrap()
    });
    let mut output = Output { owner, items: Vec::new() };
    snapshot.write(&mut output);
    let mut items = VecDeque::from(output.items);
    let LoadedPaths::Searches(rows) = LoadedPaths::decode(SavedPart::Searches, &mut items).unwrap() else {
        unreachable!()
    };
    assert_eq!(rows.iter().map(|r| r.unit).collect::<Vec<_>>(), [17, 6]);
    assert!(items.is_empty());
    assert!(owner.update(|world| SavedPart::Running.capture(world)).is_some());
}

/// The saved layouts: the typed values in the C++ writers' order, read back.
#[test]
fn saved_layouts() {
    let mut s = SavedSearch { unit: 12, tile: [3, 4], node: [1, 0, 0, 0, 0, 0], ..SavedSearch::default() };
    s.m.fields = [1, 2, 3, 4, 5, 6, 7, 8];
    s.m.offset = [0.5, 0.25];
    s.m.continent = 3;
    s.m.flags[2] = true;
    s.lists.blocked = vec![[1, 1], [2, 2]];
    s.lists.storage = vec![9, 8, 7];
    let mut w: Vec<Item> = Vec::new();
    s.write(&mut w);
    // unit, tile 2, node 6, machine tile 2, fields 8, 2 flags, goal 6, 6 flags, blocked 1 + 4, unit tiles 1,
    // bounds 12, destination 2, l64, offsets 2, continent, 2 flags, length, bytes
    assert_eq!(w.len(), 1 + 2 + 6 + 2 + 8 + 2 + 6 + 6 + 5 + 1 + 12 + 2 + 1 + 2 + 1 + 2 + 1 + 1);
    assert_eq!(w[0], Item::U32(12));
    assert_eq!(w[w.len() - 6], Item::F32(0.25));
    assert_eq!(w[w.len() - 5], Item::U16(3));
    assert_eq!(w[w.len() - 1], Item::Bytes(vec![9, 8, 7]));
    let mut r: VecDeque<Item> = w.into_iter().collect();
    assert_eq!(SavedSearch::read(&mut r).unwrap(), s);
    assert!(r.is_empty());

    let mut g = SavedGraph { unit: -1, node: [0, 5, 6, 0, 0, 0, 0, 2, 0], ..SavedGraph::default() };
    g.request = Some(RequestRecord {
        r: EePathRequestRecord { id: 4, done: true, flags: [true; 17], ..Default::default() },
        path: vec![[1, 2]],
    });
    g.g.modifier = 1;
    g.g.weights[3] = 2.5;
    let mut w: Vec<Item> = Vec::new();
    g.write(&mut w);
    let mut r: VecDeque<Item> = w.clone().into_iter().collect();
    assert_eq!(SavedGraph::read(&mut r).unwrap(), g);
    // a storm modifier carries no influence values
    g.g.modifier = EE_PATH_MODIFIER_STORM_RAIN;
    let mut w2: Vec<Item> = Vec::new();
    g.write(&mut w2);
    assert_eq!(w.len() - w2.len(), 15 + 2 + 2 + 3);
    // empty storage: only its length
    assert_eq!(w2.last(), Some(&Item::U32(0)));

    let mut rs =
        RunningState { lcc: 3, next_request_id: 7, next_region_time: 9, updating_regions: true, ..Default::default() };
    rs.record.add_history(1, 2, 3, 4);
    let mut w: Vec<Item> = Vec::new();
    rs.write(&mut w);
    let mut r: VecDeque<Item> = w.into_iter().collect();
    assert_eq!(RunningState::read(&mut r).unwrap(), rs);
    // a short record is the file's end
    let mut r: VecDeque<Item> = vec![Item::U32(1), Item::U32(2)].into_iter().collect();
    assert_eq!(RunningState::read(&mut r), Err(EE_PATH_ERROR_BEYOND_END));
}

/// A loaded game: the searches' units ask no path again, the searches go back at the queues' front.
#[test]
fn loaded_searches_go_first() {
    let sim_world = &mut crate::World::new();
    let mut host = Fake::new(5, 1);
    let mut m = PathManager::default();
    m.request_unit_path(&mut host, unit(1), (0, 0), (1, 1), false, -1, false, None, false, sim_world);
    let s = SavedSearch { unit: 2, tile: [7, 7], ..SavedSearch::default() };
    let mut w: Vec<Item> = vec![Item::U32(1)];
    s.write(&mut w);
    m.pending.push(Pending { unit: 2, x: 7, y: 7 });
    m.pending.push(Pending { unit: 3, x: 1, y: 1 });
    let mut r: VecDeque<Item> = w.into_iter().collect();
    let mut queue = crate::world::game_hooks::LoadQueue::default();
    LoadedPaths::decode(SavedPart::Searches, &mut r).unwrap().stage(&mut m, &mut queue);
    assert!(!queue.is_empty());
    assert_eq!(m.pending, [Pending { unit: 3, x: 1, y: 1 }]);
    // the fake's map is there and its machines load: the loaded search goes first
    m.restore_searches(&mut host, sim_world);
    assert_eq!(m.paths.len(), 2);
    assert_eq!(m.node(m.paths[0]).unit, 2);
    assert_eq!(m.node(m.paths[0]).tile, (7, 7));
}

#[test]
fn restored_graphs_transfer_only_live_requests_and_retry_unmatched_owners_in_order() {
    let mut host = Fake::new(3, 1);
    host.load_graph_ok = true;
    let owner = host.owner.clone();
    let mut manager = PathManager::default();
    let got = Arc::new(Mutex::new(Vec::<(i64, Option<PathRequestId>)>::new()));
    for id in [7, 3, 1] {
        let got = got.clone();
        (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            request::await_request(
                owner.as_ref(),
                id,
                Box::new(move |_owner, h, _sim_world| {
                    if let Some(h) = h {
                        assert_eq!(request::get_in(_sim_world, h).map(|r| r.references()), Some(2));
                    }
                    got.lock().unwrap().push((id, h));
                }),
                sim_world,
            )
        });
    }
    // Two valid searches share the same saved ID. Only the first
    // transfers a reference to the waiting group. The other retains
    // just the node's reference until the pool is reset.
    let mut file = vec![Item::U32(3)];
    for (id, count) in [(3, 9), (7, 10), (7, 10)] {
        let mut search = SavedGraph {
            unit: -1,
            request: Some(RequestRecord { r: EePathRequestRecord { id, ..Default::default() }, ..Default::default() }),
            ..Default::default()
        };
        search.g.goal[14..].fill(-1);
        search.g.machine[7] = count;
        search.write(&mut file);
    }
    let mut queue = crate::world::game_hooks::LoadQueue::default();
    LoadedPaths::decode(SavedPart::GraphSearches, &mut VecDeque::from(file.clone()))
        .unwrap()
        .stage(&mut manager, &mut queue);
    assert!(!queue.is_empty());
    let staged = manager.loaded_graphs.clone();
    file.pop();
    assert!(LoadedPaths::decode(SavedPart::GraphSearches, &mut VecDeque::from(file)).is_err());
    assert_eq!(manager.loaded_graphs, staged);
    let batch = host.session().update(|world| GraphRestore::take(world, &mut manager));
    assert!(manager.loaded_graphs.is_empty());
    let [stale, live, unmatched] = [0, 1, 2].map(|i| batch.searches[i].1.unwrap());
    assert_eq!(request::references(owner.as_ref(), stale), Some(1));
    assert_eq!(request::references(owner.as_ref(), live), Some(1));
    (host.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| manager.resolve_graphs(&mut host, batch, sim_world));
    assert_eq!(*got.lock().unwrap(), vec![(7, Some(live)), (1, None), (3, None)]);
    assert_eq!(request::references(owner.as_ref(), stale), None);
    let requests: Vec<_> = manager.auto_paths.iter().map(|&id| manager.node(id).request).collect();
    assert_eq!(requests, [Some(live), Some(unmatched)]);
    assert_eq!(request::references(owner.as_ref(), unmatched), Some(1));
    (host.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| manager.reset(&mut host, sim_world));
    assert_eq!(request::references(owner.as_ref(), unmatched), None);
    assert_eq!(request::references(owner.as_ref(), live), Some(1));
    (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| request::dereference(owner.as_ref(), live, sim_world));
}

#[test]
fn unmatched_groups_share_an_edit_and_yield_only_for_a_final_release() {
    use crate::units::group_obj::PathRequest;
    use crate::world::group::Group;
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Probe(Arc<TestOwner>, AtomicUsize);
    impl GameWorld for Probe {
        fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.1.fetch_add(1, Ordering::Relaxed);
            self.0.write(caller, edit);
        }
    }
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let probe = Probe(cell.clone(), AtomicUsize::new(0));
    let [first, second, last] = owner.update(|world| {
        [2, 2, 1].map(|references| {
            let path = request::from_record_in(world, RequestRecord::default());
            world.groups_mut().alloc(Group {
                references,
                requests: [(7, PathRequest { path: Some(path), ..Default::default() })].into(),
                ..Default::default()
            })
        })
    });
    let attach = |id: crate::ids::GroupId| request::Attach::Group { group: id, key: 7 };
    (&probe as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| {
            with_manager(
                &probe,
                |manager, host, sim_world| {
                    probe.1.store(0, Ordering::Relaxed);
                    manager.attach_paths(host, [attach(first), attach(second)].into_iter(), None, sim_world);
                    assert_eq!(probe.1.load(Ordering::Relaxed), 0);
                    {
                        let world = &*sim_world;
                        for id in [first, second] {
                            let g = world.groups().get(id).unwrap();
                            assert_eq!(g.references, 1);
                            assert!(g.requests.is_empty());
                        }
                        assert_eq!(world.path_requests.len(), 1);
                    }
                    manager.attach_paths(host, std::iter::once(attach(last)), None, sim_world);
                    {
                        let world = &*sim_world;
                        assert!(world.groups().get(last).is_none());
                        assert_eq!(world.path_requests.len(), 0);
                    }
                },
                sim_world,
            )
        })
        .unwrap();
}

#[test]
fn graph_restore_leaves_waiters_in_place_until_a_manager_is_available() {
    let owner: &dyn GameWorld = &TestOwner::default();
    let called = Arc::new(Mutex::new(false));
    let observed = called.clone();
    owner.update(|sim_world| {
        request::await_request(
            owner,
            7,
            Box::new(move |owner, h, sim_world| {
                assert_eq!(h, None);
                assert!(with_manager(owner, |_, _, _sim_world| (), sim_world).is_some());
                *observed.lock().unwrap() = true;
            }),
            sim_world,
        )
    });
    assert!(owner.update(prepare_graph_restore).is_none());
    owner.update(install);
    owner
        .update(|sim_world| {
            with_manager(owner, |_, _, sim_world| assert!(prepare_graph_restore(sim_world).is_none()), sim_world)
        })
        .unwrap();
    let next = owner.update(prepare_graph_restore).unwrap();
    assert!(!*called.lock().unwrap());
    owner.update(|sim_world| next.resolve(owner, sim_world));
    assert!(*called.lock().unwrap());
    assert!(owner.update(|sim_world| with_manager(owner, |_, _, _sim_world| (), sim_world)).is_some());
}

#[test]
fn loaded_owner_can_enqueue_while_the_graph_queue_resolves() {
    let sim_world = &mut crate::World::new();
    use crate::world::game_hooks::RestoreRecord;
    let a = TestOwner(std::sync::Mutex::new(crate::World::new()));
    let b = TestOwner(std::sync::Mutex::new(crate::World::new()));
    let owner: &dyn GameWorld = &a;
    let other: &dyn GameWorld = &b;
    for session in [owner, other] {
        session.update(install);
    }
    let handle = other.update(|w| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.unit_id = 42;
        w.units_mut().insert(unit, false).1
    });
    other.update(|sim_world| restore_pending(other, Some(handle), (8, 9), sim_world));
    let run_fixups = |_sim_world: &mut crate::World| {
        for record in crate::world::game_hooks::LoadQueue::records_for(owner) {
            assert!(matches!(record, RestoreRecord::Dump(name) if name == "before resolution"));
            owner.update(|sim_world| call(owner, PathCall::AddPending { unit: 3, tile: (1, 2) }, sim_world));
        }
    };
    owner.update(|world| {
        world.fixups.queue_graphs();
        world.fixups.restore(RestoreRecord::Dump("before resolution".into()));
    });
    owner.update(|sim_world| {
        crate::astar::request::await_request(
            owner,
            27,
            Box::new(|owner, handle, sim_world| {
                assert_eq!(handle, None);
                let before = with_manager(owner, |m, _, _sim_world| m.pending.len(), sim_world);
                assert_eq!(before, Some(1));
                call(owner, PathCall::AddPending { unit: 4, tile: (5, 6) }, sim_world);
                request::await_request(
                    owner,
                    28,
                    Box::new(|owner, handle, sim_world| {
                        assert_eq!(handle, None);
                        call(owner, PathCall::AddPending { unit: 5, tile: (7, 8) }, sim_world);
                    }),
                    sim_world,
                );
            }),
            sim_world,
        )
    });
    assert_eq!(owner.update(|sim_world| with_manager(owner, |m, _, _sim_world| m.pending.len(), sim_world)), Some(0));
    run_fixups(sim_world);
    let pending = owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, _, _sim_world| m.pending.iter().map(|p| (p.unit, p.x, p.y)).collect::<Vec<_>>(),
                sim_world,
            )
        })
        .unwrap();
    assert_eq!(pending, vec![(3, 1, 2), (4, 5, 6)]);
    // Both the graph reader and its owner scheduled the first resolution.
    // The request registered from inside it must wait for the next tick.
    run_fixups(sim_world);
    assert_eq!(
        owner.update(|sim_world| with_manager(owner, |m, _, _sim_world| m.pending.last().copied(), sim_world)),
        Some(Some(Pending { unit: 5, x: 7, y: 8 }))
    );
    assert_eq!(
        other.update(|sim_world| with_manager(other, |m, _, _| m.pending.clone(), sim_world)),
        Some(vec![Pending { unit: 42, x: 8, y: 9 }])
    );
}

#[test]
fn callback_preparation_never_transfers_stale_queues_or_loses_them_on_unwind() {
    let mut world = crate::World::new();
    install(&mut world);
    let running = world.path_manager.as_mut().unwrap().reserve().unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        running.advance::<(), ()>(&mut world, |_, m| {
            m.lcc = 31;
            panic!("opening edit");
        })
    }));
    assert!(result.is_err());
    assert_eq!(running.edit(&mut world, |_, m| m.lcc), Some(31));
    let stale = running.advance(&mut world, |world, _| {
        world.path_manager = None;
        install(world);
        ControlFlow::Continue::<(), _>(())
    });
    assert!(stale.is_none());
    assert_eq!(world.path_manager.as_ref().unwrap().queues().unwrap().lcc, 0);
}

#[test]
fn empty_queues_skip_detachment_and_missing_unit_diagnostics() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let owner = install_for_test();
    let probe = CountQueueEdits(owner.clone(), AtomicUsize::new(0));
    for command in [
        PathCall::FreePaths,
        PathCall::RequestPendingPaths,
        PathCall::CompletePath { unit: Some(UnitHandle::fixture(77)) },
        PathCall::CancelPaths { unit: Some(UnitHandle::fixture(77)), auto_paths: true },
    ] {
        assert_eq!(
            (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| call(&probe, command, sim_world)),
            PathReply::Done
        );
        assert_eq!(probe.1.swap(0, Ordering::Relaxed), 1);
    }
    assert!(!owner.0.lock().unwrap().reported_missing_path_unit);
    use crate::app::capture::{record_bytes, tests::recorded_on};
    let recording = owner.0.lock().unwrap().shared.recording.clone();
    let bytes = recorded_on("empty pending paths", recording, |_| {
        assert_eq!(
            (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| call(
                &probe,
                PathCall::RequestPendingPaths,
                sim_world
            )),
            PathReply::Done
        );
        assert_eq!(probe.1.load(Ordering::Relaxed), 1);
    });
    let payload: Vec<_> = [10u32, 0, 0x2d2d_2d2d, 0, 0].into_iter().flat_map(u32::to_le_bytes).collect();
    assert_eq!(bytes, record_bytes(u32::from_le_bytes(*b"PMRQ"), &payload));
}

#[test]
fn stale_pending_capture_keeps_the_original_queue_before_discarding_it() {
    use crate::app::capture::{record_bytes, tests::recorded_on};
    let owner = install_for_test();
    let store: &dyn GameWorld = owner.as_ref();
    for unit in [7, 9] {
        assert_eq!(
            store.update(|sim_world| call(store, PathCall::AddPending { unit, tile: (1, 2) }, sim_world)),
            PathReply::Done
        );
    }
    let recording = store.inspect(|w| w.shared.recording.clone());
    let bytes = recorded_on("stale pending paths", recording, |_| {
        assert_eq!(store.update(|sim_world| call(store, PathCall::RequestPendingPaths, sim_world)), PathReply::Done);
    });
    let payload: Vec<_> =
        [10u32, 2, 7, 1, 2, 9, 1, 2, 0x2d2d_2d2d, 0, 0].into_iter().flat_map(u32::to_le_bytes).collect();
    assert_eq!(bytes, record_bytes(u32::from_le_bytes(*b"PMRQ"), &payload));
    store.inspect(|world| {
        assert!(world.path_manager.as_ref().unwrap().queues().unwrap().pending.is_empty());
        assert!(!world.reported_missing_path_unit);
    });
}

#[test]
fn unit_admission_charges_the_walker_only_after_pending_outputs() {
    let mut world = crate::World::new();
    let mut manager = PathManager::default();
    let mut walker = Box::new(crate::world::Unit::new(true));
    walker.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    walker.rts.unit_id = 7;
    let (id, unit) = world.units_mut().insert(walker, false);
    let request = |from| PathCall::RequestUnitPath {
        unit: Some(unit),
        from,
        to: (3, 4),
        unlimited: false,
        revs: -1,
        graph: false,
        modifier: None,
        arg8: false,
    };
    assert!(manager.prepare_call(&mut world, request((-10000, 1))).is_none());
    world.request_replant(7);
    assert!(matches!(manager.prepare_call(&mut world, request((1, 2))), Some(CallPlan::Callbacks(_))));
    assert_eq!(world.units().get(id).unwrap().complex.num_path_requests, 0);
    assert!(world.take_outputs().is_some());
    let Some(CallPlan::Unit { input, pending_remaining: None, .. }) = manager.prepare_call(&mut world, request((1, 2)))
    else {
        panic!("expected a prepared walker")
    };
    assert_eq!((input.unit, input.from, input.raw_to), (Some(unit), (1, 2), (3, 4)));
    assert_eq!(world.units().get(id).unwrap().complex.num_path_requests, 1);
}

#[test]
fn nested_manager_calls_restore_the_queues_on_unwind() {
    let owner = install_for_test();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            with_manager(
                owner.as_ref(),
                |m, host, sim_world| {
                    m.lcc = 7;
                    m.during_callback(
                        host,
                        |_, sim_world| {
                            with_manager(
                                owner.as_ref(),
                                |inner, _, _sim_world| {
                                    assert_eq!(inner.lcc, 7);
                                    inner.lcc = 13;
                                    panic!("host unwound");
                                },
                                sim_world,
                            );
                        },
                        sim_world,
                    );
                },
                sim_world,
            )
        });
    }));
    assert!(result.is_err());
    owner.0.clear_poison();
    assert_eq!(
        (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| with_manager(
            owner.as_ref(),
            |m, _, _sim_world| m.lcc,
            sim_world
        )),
        Some(13)
    );
}

#[test]
fn cancelling_the_running_search_leaves_the_next_unit_queued() {
    let owner = install_for_test();
    for graph in [false, true] {
        (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| {
                with_manager(
                    owner.as_ref(),
                    |m, _, sim_world| {
                        let mut host = Fake { owner: owner.clone(), ..Fake::new(3, 32) };
                        for id in [7, 8] {
                            m.request_unit_path(
                                &mut host,
                                unit(id),
                                (0, 0),
                                (3, 4),
                                true,
                                -1,
                                graph,
                                None,
                                false,
                                sim_world,
                            );
                        }
                        let before = m.queued();
                        assert_eq!(before.len(), 2);
                        let (run, release) = if graph {
                            (Event::GraphRun, Event::GraphRelease)
                        } else {
                            (Event::TileRun, Event::TileRelease)
                        };
                        host.cancel_on = Some((run, unit(7)));
                        host.update(m, sim_world);
                        assert!(host.cancel_on.is_none());
                        assert_eq!(m.queued(), [before[1]]);
                        assert_eq!(host.count(release), 1);
                        assert_eq!(host.refs[&handle(7)], 0);
                        assert_eq!(host.refs[&handle(8)], 1);
                        m.reset(&mut host, sim_world);
                    },
                    sim_world,
                )
            })
            .unwrap();
    }
}

#[test]
fn panicking_machine_unpins_the_node_before_the_next_pass() {
    let owner = install_for_test();
    let mut host = Fake { owner: owner.clone(), ..Fake::new(3, 32) };
    let id = (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| {
            with_manager(
                owner.as_ref(),
                |m, _, sim_world| {
                    m.request_unit_path(&mut host, unit(7), (0, 0), (3, 4), true, -1, false, None, false, sim_world);
                    m.queued()[0].machine
                },
                sim_world,
            )
        })
        .flatten()
        .unwrap();
    // A missing machine makes the fake host panic in the detached run.
    let machine = host.machines.remove(&id).unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| with_manager(owner.as_ref(), |m, _, sim_world| host.update(m, sim_world), sim_world))
    }));
    assert!(result.is_err());
    owner.0.clear_poison();
    host.machines.insert(id, machine);
    (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| {
            with_manager(
                owner.as_ref(),
                |m, _, sim_world| {
                    assert!(m.active.is_empty());
                    assert_eq!(m.queued()[0].passes, 1);
                    host.update(m, sim_world);
                    assert_eq!(m.queued()[0].passes, 2);
                },
                sim_world,
            )
        })
        .unwrap();
}

#[test]
fn reset_during_the_first_tile_run_does_not_queue_a_reused_node_twice() {
    for reinstall in [false, true] {
        let owner = install_for_test();
        let mut host = Fake { owner: owner.clone(), reset_on: Some((Event::TileRun, reinstall)), ..Fake::new(3, 1) };
        let result = (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            with_manager(
                owner.as_ref(),
                |manager, _, sim_world| {
                    manager.request_unit_path(
                        &mut host,
                        unit(7),
                        (0, 0),
                        (3, 4),
                        true,
                        -1,
                        false,
                        None,
                        false,
                        sim_world,
                    );
                },
                sim_world,
            )
        });
        assert_eq!(result.is_none(), reinstall);
        (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| {
                with_manager(
                    owner.as_ref(),
                    |manager, _, _sim_world| {
                        assert_eq!(manager.paths.len(), 1);
                        let replacement = manager.node(manager.paths[0]);
                        assert_eq!(replacement.tile, (5, 6));
                        assert!(!host.machines[&replacement.search(Queue::Tile).unwrap()].deleted);
                        assert_eq!(host.machines[&SearchId::Tile(TileSearchId::fixture(0x101))].deleted, !reinstall);
                        assert_eq!(host.refs[&handle(7)], 1);
                        assert!(manager.free.is_empty() && manager.spare_paths.is_empty());
                    },
                    sim_world,
                )
            })
            .unwrap();
    }
}

#[test]
fn reset_during_expansion_does_not_apply_or_release_the_replacement() {
    for trigger in [Event::TileRun, Event::GraphRun, Event::ApplyGraph, Event::TileRelease, Event::GraphRelease] {
        let owner = install_for_test();
        (owner.as_ref() as &dyn GameWorld)
            .update(|sim_world| {
                with_manager(
                    owner.as_ref(),
                    |m, _, sim_world| {
                        let mut host = Fake { owner: owner.clone(), ..Fake::new(2, 1) };
                        let graph = matches!(trigger, Event::GraphRun | Event::GraphRelease | Event::ApplyGraph);
                        m.request_unit_path(
                            &mut host,
                            unit(7),
                            (0, 0),
                            (3, 4),
                            true,
                            -1,
                            graph,
                            None,
                            false,
                            sim_world,
                        );
                        let old = m.queued()[0].machine.unwrap();
                        host.reset_on = Some((trigger, false));
                        host.update(m, sim_world);
                        assert!(host.reset_on.is_none(), "{trigger:?}");
                        assert!(m.active.is_empty());
                        assert_eq!(m.queued().len(), 1);
                        let new = m.queued()[0].machine.unwrap();
                        assert_ne!(new, old);
                        assert!(host.machines[&old].deleted);
                        assert!(!host.machines[&new].deleted);
                        assert_eq!(m.node(0).passes, 1);
                        assert_eq!(m.node(0).tile, (5, 6));
                        assert_eq!(host.refs[&handle(7)], 1);
                        assert!(m.free.is_empty() && m.spare_paths.is_empty() && m.spare_graphs.is_empty());
                        m.reset(&mut host, sim_world);
                        assert_eq!(host.refs[&handle(7)], 0);
                    },
                    sim_world,
                )
            })
            .unwrap();
    }
}

#[test]
fn reinstall_during_graph_run_abandons_old_handle_even_when_reused() {
    let owner = install_for_test();
    let mut host = Fake { owner: owner.clone(), ..Fake::new(2, 1) };
    let mut old = None;
    let result = (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        with_manager(
            owner.as_ref(),
            |m, _, sim_world| {
                m.request_unit_path(&mut host, unit(7), (0, 0), (3, 4), true, -1, true, None, false, sim_world);
                old = m.queued()[0].machine;
                host.reset_on = Some((Event::GraphRun, true));
                host.update(m, sim_world);
                assert!(m.retired());
                assert!(m.active.is_empty());
            },
            sim_world,
        )
    });
    assert!(result.is_none());
    (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| {
            with_manager(
                owner.as_ref(),
                |m, _, _sim_world| {
                    assert!(!m.retired());
                    assert_eq!(m.queued()[0].machine, old);
                    assert_eq!(m.node(0).passes, 1);
                    assert_eq!(host.count(Event::ApplyGraph), 0);
                    assert_eq!(host.count(Event::GraphRelease), 0);
                    assert!(!host.machines[&old.unwrap()].deleted);
                    assert_eq!(host.refs[&handle(7)], 1);
                },
                sim_world,
            )
        })
        .unwrap();
}

#[test]
fn cancellation_during_release_does_not_free_a_machine_twice() {
    let owner = install_for_test();
    (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| {
            with_manager(
                owner.as_ref(),
                |m, _, sim_world| {
                    let mut host = Fake { owner: owner.clone(), ..Fake::new(3, 32) };
                    for id in [7, 8] {
                        m.request_unit_path(
                            &mut host,
                            unit(id),
                            (0, 0),
                            (3, 4),
                            true,
                            -1,
                            false,
                            None,
                            false,
                            sim_world,
                        );
                    }
                    let before = m.queued();
                    host.cancel_on = Some((Event::TileRelease, unit(7)));
                    m.cancel_paths(&mut host, unit(7), false, sim_world);
                    assert_eq!(host.count(Event::TileRelease), 1);
                    assert_eq!(m.queued(), [before[1]]);
                    assert_eq!(m.spare_paths.len(), 1);
                    assert_eq!(m.free.len(), 1);
                },
                sim_world,
            )
        })
        .unwrap();
}

fn install_for_test() -> Arc<TestOwner> {
    let mut world = crate::World::new();
    install(&mut world);
    Arc::new(TestOwner(Mutex::new(world)))
}

#[test]
fn two_worlds_install_independent_path_queues_and_keep_their_first_service() {
    let mut first = crate::World::new();
    let mut second = crate::World::new();
    install(&mut first);
    first.path_manager.as_mut().unwrap().queues_mut().unwrap().lcc = 751;
    install(&mut first);
    install(&mut second);
    let a = first.path_manager.as_ref().unwrap();
    let b = second.path_manager.as_ref().unwrap();
    assert_eq!(a.queues().unwrap().lcc, 751);
    assert_eq!(b.queues().unwrap().lcc, 0);
    assert!(Arc::ptr_eq(&a.recording, &first.shared.recording));
    assert!(Arc::ptr_eq(&b.recording, &second.shared.recording));
}

fn test_services(owner: &dyn GameWorld) -> PathServices<'_> {
    PathServices { owner, recording: owner.inspect(|w| w.shared.recording.clone()) }
}

#[test]
fn cancelling_still_releases_the_request_when_the_manager_is_missing_or_busy() {
    let owner: &dyn GameWorld = &TestOwner::default();
    let cancel = |sim_world: &mut crate::World| {
        let handle = request::from_record_in(sim_world, RequestRecord::default());
        request::cancel_and_release(owner, handle, sim_world);
        assert_eq!(request::get_in(sim_world, handle).map(request::PathRequest::references), None);
    };
    owner.update(cancel);
    owner.update(install);
    owner.update(|sim_world| with_manager(owner, |_, _, sim_world| cancel(sim_world), sim_world)).unwrap();
    owner.update(cancel);
}

#[test]
fn tile_delivery_publishes_only_after_completing_a_live_failed_search() {
    use crate::astar::path_search::TileMachines;
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Probe {
        cell: Arc<TestOwner>,
        unit: UnitHandle,
        writes: AtomicUsize,
    }
    impl GameWorld for Probe {
        fn read(&self, caller: &'static std::panic::Location<'static>, inspect: &mut dyn FnMut(&crate::World)) {
            self.cell.read(caller, inspect);
        }
        fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.cell.write(caller, edit);
            self.writes.fetch_add(1, Ordering::Relaxed);
            let owner: &dyn GameWorld = self.cell.as_ref();
            owner.inspect(|world| {
                if world.path_manager.as_ref().unwrap().queues().is_some() {
                    let row = world.units().get_by_handle(self.unit).unwrap();
                    assert!(row.complex.is_path_done);
                    assert!(row.complex.bounded_path_tiles.is_empty());
                }
            });
        }
    }
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let unit = owner.update(|world| {
        let mut row = Box::new(crate::world::Unit::new(true));
        row.rts.unit_id = 17;
        row.complex.is_path_done = false;
        row.complex.bounded_path_tiles.push(Default::default());
        let (_, handle) = world.units_mut().insert(row, false);
        world.unit_ids.register(17, handle);
        handle
    });
    let probe = Probe { cell: cell.clone(), unit, writes: AtomicUsize::new(0) };
    (&probe as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| {
            with_manager(
                &probe,
                |m, host, sim_world| {
                    let machine = host
                        .new_tile(TileSpec { map: Some(MapHandle::fixture(0x77)), kind: MachineType::LAND }, sim_world);
                    let node = m.new_node(host, None, None, sim_world);
                    m.node_mut(node).path_machine = Some(machine);
                    probe.writes.store(0, Ordering::Relaxed);
                    m.finish_path(host, node, sim_world);
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                    assert!(!sim_world.units().get_by_handle(unit).unwrap().complex.is_path_done);
                    m.release_node(host, node, sim_world);
                    let live = m.new_node(host, None, Some(unit), sim_world);
                    m.node_mut(live).path_machine = Some(machine);
                    m.finish_path(host, live, sim_world);
                    assert!(sim_world.units().get_by_handle(unit).unwrap().complex.is_path_done);
                },
                sim_world,
            )
        })
        .unwrap();
}

#[test]
fn completion_returns_the_position_before_any_detour_or_snap() {
    use crate::astar::path_search::{Bounded, TileResult, TileWalker};
    let owner: &dyn GameWorld = &TestOwner::default();
    let (id, handle) = owner.update(|world| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.tile_xy = Some([17, 21]);
        unit.complex.is_path_done = false;
        unit.complex.bounded_path_tiles.push(Default::default());
        world.units_mut().insert(unit, false)
    });
    let mut services = test_services(owner);
    let machine = owner.update(|sim_world| services.prepare_bounded(Some(MapHandle::fixture(17)), sim_world)).unwrap();
    let Some(TileResult::Failed { position, .. }) =
        owner.update(|sim_world| services.tile_result(machine, TileWalker::Short(Some(handle)), sim_world))
    else {
        panic!("unrun search must fail")
    };
    assert_eq!(position.tile, (17, 21));
    owner.update(|world| {
        let unit = world.units_mut().remove(id).unwrap().unit;
        assert!(unit.complex.is_path_done);
        assert!(unit.complex.bounded_path_tiles.is_empty());
    });
    assert!(owner.update(|sim_world| services.tile_result(machine, TileWalker::Held(17), sim_world)).is_none());
    owner.update(|sim_world| services.free_bounded(sim_world));
}

#[test]
fn equal_search_and_request_handles_are_isolated_by_session() {
    use crate::astar::{
        graph_search::{graph_search_info, GraphMachines},
        path_search::{bounded_handle, Bounded},
    };
    let a = TestOwner(std::sync::Mutex::new(crate::World::new()));
    let b = TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut first = test_services(&a);
    let mut second = test_services(&b);
    let graph = first.owner.update(|sim_world| first.new_graph(MachineType::LAND, 6, sim_world));
    assert_eq!(graph, second.owner.update(|sim_world| second.new_graph(MachineType::WATER, 6, sim_world)));
    let bounded = first.owner.update(|sim_world| first.prepare_bounded(Some(MapHandle::fixture(17)), sim_world));
    assert_eq!(bounded_handle(second.owner), None);
    assert_eq!(
        bounded,
        second.owner.update(|sim_world| second.prepare_bounded(Some(MapHandle::fixture(23)), sim_world))
    );
    let path = request::new(first.owner, 7, 2, [0, 0], [1, 1], &[true; 17]);
    assert_eq!(path, request::from_record(second.owner, &request::record(first.owner, path)));
    request::set_path(second.owner, path, &[(1, 1)], 1);
    assert!(!request::is_done(first.owner, path));
    first.owner.update(|sim_world| first.free_bounded(sim_world));
    first.owner.update(|sim_world| first.delete_graph(graph, sim_world));
    first.owner.update(|sim_world| request::dereference(first.owner, path, sim_world));
    assert_eq!(bounded_handle(second.owner), bounded);
    assert_eq!(graph_search_info(second.owner, graph).machine_type, MachineType::WATER);
    assert_eq!(request::path_tiles(second.owner, path), vec![[1, 1]]);
    second.owner.update(|sim_world| second.free_bounded(sim_world));
    second.owner.update(|sim_world| second.delete_graph(graph, sim_world));
    second.owner.update(|sim_world| request::dereference(second.owner, path, sim_world));
}

#[test]
fn final_machine_release_exposes_no_spare_and_reclaims_only_the_original_pool() {
    use crate::astar::graph_search::{GraphMachines, GraphSearch};
    use std::sync::atomic::{AtomicBool, Ordering};
    #[derive(Clone, Copy, PartialEq)]
    enum DuringRelease {
        Keep,
        Reset,
        Replace,
    }
    struct Probe {
        cell: Arc<TestOwner>,
        armed: AtomicBool,
        action: DuringRelease,
    }
    impl GameWorld for Probe {
        fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.cell.write(caller, edit);
        }
        fn observe_phase(&self, sim_world: &mut crate::World) {
            if !self.armed.swap(false, Ordering::Relaxed) {
                return;
            }
            let owner: &dyn GameWorld = self.cell.as_ref();
            {
                let world = &*sim_world;
                let queues = world.path_manager.as_ref().unwrap().queues().expect("released for destructor");
                assert!(queues.auto_paths.is_empty() && queues.spare_graphs.is_empty());
                assert!(world.graph_searches.get(GraphSearchId::fixture(1)).is_none());
            }
            match self.action {
                DuringRelease::Keep => {}
                DuringRelease::Reset => {
                    with_manager(owner, |m, h, sim_world| m.reset(h, sim_world), sim_world).unwrap()
                }
                DuringRelease::Replace => {
                    let world = sim_world;
                    world.path_manager = None;
                    install(world);
                    world.graph_searches = Default::default();
                    assert_eq!(
                        world.graph_searches.insert(GraphSearch::new(MachineType::new(77), 5)),
                        GraphSearchId::fixture(1)
                    );
                }
            }
        }
    }
    for action in [DuringRelease::Keep, DuringRelease::Reset, DuringRelease::Replace] {
        let cell = install_for_test();
        let owner: &dyn GameWorld = cell.as_ref();
        let probe = Probe { cell: cell.clone(), armed: AtomicBool::new(false), action };
        let (id, unit) =
            owner.update(|world| world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false));
        let result = (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            with_manager(
                &probe,
                |m, host, sim_world| {
                    let graph = host.new_graph(MachineType::LAND, 5, sim_world);
                    let start = GraphStart {
                        target: GraphTarget { unit: Some(unit), request: None },
                        modifier: None,
                        tiles: [(1, 2), (3, 4)],
                        player: 1,
                        unlimited: false,
                    };
                    host.start_graph(graph, start, 8, sim_world);
                    assert_eq!(sim_world.units_mut().release_holder(id), Some(1));
                    let node = m.new_node(host, None, None, sim_world);
                    m.node_mut(node).graph_machine = Some(graph);
                    m.auto_paths.push_back(node);
                    probe.armed.store(true, Ordering::Relaxed);
                    m.dequeue(host, Queue::Graph, 0, sim_world);
                    assert!(!probe.armed.load(Ordering::Relaxed));
                },
                sim_world,
            )
        });
        assert_eq!(result.is_none(), action == DuringRelease::Replace);
        owner.inspect(|world| {
            let queues = world.path_manager.as_ref().unwrap().queues().unwrap();
            assert_eq!(queues.spare_graphs.len(), usize::from(action == DuringRelease::Keep));
            assert_eq!(queues.free.len(), usize::from(action == DuringRelease::Keep));
            let machine = world.graph_searches.get(GraphSearchId::fixture(1));
            match action {
                DuringRelease::Keep => assert_eq!(machine.unwrap().goal().unit, None),
                DuringRelease::Reset => assert!(machine.is_none()),
                DuringRelease::Replace => assert_eq!(machine.unwrap().machine_type, MachineType::new(77)),
            }
        });
    }
}

#[test]
fn pool_destructor_observes_its_request_and_cannot_retire_reused_nodes() {
    use std::sync::atomic::{AtomicBool, Ordering};
    struct Probe {
        cell: Arc<TestOwner>,
        armed: AtomicBool,
        request: PathRequestId,
        reset: bool,
    }
    impl GameWorld for Probe {
        fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.cell.write(caller, edit);
        }
        fn observe_phase(&self, sim_world: &mut crate::World) {
            if !self.armed.swap(false, Ordering::Relaxed) {
                return;
            }
            let owner: &dyn GameWorld = self.cell.as_ref();
            // Reverse traversal released the later request. The walker's
            // own reference and the earlier one survive until it returns.
            assert_eq!(request::get_in(sim_world, self.request).map(|r| r.references()), Some(3));
            with_manager(
                owner,
                |manager, host, sim_world| {
                    assert_eq!(manager.node(1).unit, EE_PATH_NO_UNIT);
                    assert_eq!(manager.node(1).request, Some(self.request));
                    assert_eq!(manager.node(2).request, None);
                    if self.reset {
                        manager.reset(host, sim_world);
                        assert_eq!(manager.new_node(host, Some(self.request), None, sim_world), 0);
                    }
                },
                sim_world,
            )
            .unwrap();
        }
    }
    for reset in [false, true] {
        let cell = install_for_test();
        let owner: &dyn GameWorld = cell.as_ref();
        let request = request::new(owner, 7, 1, [1, 2], [3, 4], &[false; 17]);
        let (id, unit) = owner.update(|world| {
            let mut row = Box::new(crate::world::Unit::new(false));
            row.rts.unit_id = 17;
            let (id, handle) = world.units_mut().insert(row, false);
            world.unit_ids.register(17, handle);
            (id, handle)
        });
        let probe = Probe { cell: cell.clone(), armed: AtomicBool::new(false), request, reset };
        (&probe as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| {
                with_manager(
                    &probe,
                    |manager, host, sim_world| {
                        for walker in [None, Some(unit), None] {
                            manager.new_node(host, Some(request), walker, sim_world);
                        }
                        assert_eq!(sim_world.units_mut().release_holder(id), Some(1));
                        probe.armed.store(true, Ordering::Relaxed);
                        manager.free_nodes(host, sim_world);
                        assert!(!probe.armed.load(Ordering::Relaxed));
                        assert_eq!(manager.nodes.len(), usize::from(reset));
                        assert_eq!(manager.pool, 1);
                        assert_eq!(
                            request::get_in(sim_world, request).map(|r| r.references()),
                            Some(if reset { 2 } else { 1 })
                        );
                    },
                    sim_world,
                )
            })
            .unwrap();
    }
}

#[test]
fn graph_binding_and_pool_retirement_share_each_uninterrupted_edit() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Probe {
        owner: Arc<TestOwner>,
        writes: AtomicUsize,
    }
    impl GameWorld for Probe {
        fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.writes.fetch_add(1, Ordering::Relaxed);
            self.owner.write(caller, edit);
        }
    }

    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let (key, unit) = owner.update(|world| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.unit_id = 17;
        let (key, handle) = world.units_mut().insert(u, false);
        world.unit_ids.register(17, handle);
        (key, handle)
    });
    let request = request::new(owner, 1, 1, [0, 0], [1, 1], &[false; 17]);
    let probe = Probe { owner: cell.clone(), writes: AtomicUsize::new(0) };
    owner
        .update(|sim_world| {
            with_manager(
                &probe,
                |manager, host, sim_world| {
                    probe.writes.store(0, Ordering::Relaxed);
                    let n = manager.new_node(host, Some(request), Some(unit), sim_world);
                    assert_eq!(manager.node(n).unit, 17);
                    assert_eq!(request::get_in(sim_world, request).map(|r| r.references()), Some(2));
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                    assert_eq!(sim_world.units().holders(key), Some(2));
                    probe.writes.store(0, Ordering::Relaxed);
                    manager.release_node(host, n, sim_world);
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                    assert_eq!(sim_world.units().holders(key), Some(1));
                    // Graph goal and queue node both hold the walker. Neither
                    // destructor nor publication is necessary while its owner remains.
                    use crate::astar::{graph_search::GraphMachines, path_search::TileMachines};
                    let graph = host.new_graph(MachineType::LAND, 5, sim_world);
                    host.start_graph(
                        graph,
                        GraphStart {
                            target: GraphTarget { unit: Some(unit), request: None },
                            modifier: None,
                            tiles: [(1, 2), (4, 5)],
                            player: 1,
                            unlimited: false,
                        },
                        16,
                        sim_world,
                    );
                    let graph_node = manager.new_node(host, Some(request), Some(unit), sim_world);
                    manager.node_mut(graph_node).graph_machine = Some(graph);
                    manager.auto_paths.push_back(graph_node);
                    assert_eq!(sim_world.units().holders(key), Some(3));
                    probe.writes.store(0, Ordering::Relaxed);
                    manager.dequeue(host, Queue::Graph, 0, sim_world);
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                    assert_eq!(sim_world.units().holders(key), Some(1));
                    assert_eq!(manager.spare_graphs.back(), Some(&graph));
                    assert_eq!(manager.free.last(), Some(&graph_node));
                    assert_eq!(sim_world.graph_searches.get(graph).unwrap().goal().unit, None);

                    let tile = host
                        .new_tile(TileSpec { map: Some(MapHandle::fixture(0x77)), kind: MachineType::LAND }, sim_world);
                    let tile_node = manager.new_node(host, Some(request), Some(unit), sim_world);
                    manager.node_mut(tile_node).path_machine = Some(tile);
                    manager.paths.push_back(tile_node);
                    probe.writes.store(0, Ordering::Relaxed);
                    manager.dequeue(host, Queue::Tile, 0, sim_world);
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                    assert_eq!(sim_world.units().holders(key), Some(1));
                    assert_eq!(manager.spare_paths.back(), Some(&tile));
                    assert_eq!(manager.free.last(), Some(&tile_node));

                    for walker in [Some(unit), None, Some(unit)] {
                        manager.new_node(host, Some(request), walker, sim_world);
                    }
                    assert_eq!(sim_world.units().holders(key), Some(3));
                    assert_eq!(request::get_in(sim_world, request).map(|r| r.references()), Some(4));
                    probe.writes.store(0, Ordering::Relaxed);
                    manager.free_nodes(host, sim_world);
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                    assert_eq!(sim_world.units().holders(key), Some(1));
                    assert_eq!(request::get_in(sim_world, request).map(|r| r.references()), Some(1));
                },
                sim_world,
            )
        })
        .unwrap();
    owner.update(|sim_world| request::dereference(owner, request, sim_world));
}

#[test]
fn waypoint_probes_distinguish_pending_tile_and_automatic_paths() {
    use crate::units::step::UnitStep;
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let unit = owner.update(|world| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.unit_id = 17;
        world.units_mut().insert(u, false).1
    });
    let read = |world: &mut crate::World| {
        let mut step = UnitStep::for_tick(world, unit);
        [WaypointProbe::Empty, WaypointProbe::Advance, WaypointProbe::Last].map(|probe| probe.check(&mut step))
    };
    assert_eq!(owner.update(read), [Some(false), Some(true), Some(true)]);
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |manager, host, sim_world| {
                    assert_eq!(read(sim_world), [None; 3]);
                    let graph = manager.new_node(host, None, None, sim_world);
                    manager.node_mut(graph).unit = 17;
                    manager.auto_paths.push_back(graph);
                },
                sim_world,
            )
        })
        .unwrap();
    assert_eq!(owner.update(read), [Some(true), Some(false), Some(true)]);
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |manager, host, sim_world| {
                    let tile = manager.new_node(host, None, None, sim_world);
                    manager.node_mut(tile).unit = 17;
                    manager.paths.push_back(tile);
                },
                sim_world,
            )
        })
        .unwrap();
    assert_eq!(owner.update(read), [Some(false); 3]);
}

#[test]
fn synchronous_replies_leave_the_installed_queues_in_place() {
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    for (operation, expected) in [
        (PathCall::HasAutoPath { unit: None }, PathReply::Flag(false)),
        (PathCall::IsPathDone { unit: None }, PathReply::Flag(true)),
        (PathCall::PathGoal { unit: None }, PathReply::Goal(None)),
        (PathCall::SetRegionUpdates { on: true, now: true }, PathReply::Done),
        (PathCall::AddPending { unit: 17, tile: (6, 2) }, PathReply::Done),
    ] {
        let result = owner.update(|sim_world| run_call(owner, |_| Some((operation, ())), sim_world)).unwrap();
        assert_eq!(result.reply, expected);
        assert!(result.running.is_none());
        assert!(owner.update(|sim_world| with_manager(owner, |_, _, _sim_world| (), sim_world)).is_some());
    }
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, _, sim_world| {
                    assert_eq!(m.pending, [Pending { unit: 17, x: 6, y: 2 }]);
                    assert!(m.updating_regions);
                    assert_eq!(m.next_region_time, 1);
                    call_then::<(), _>(
                        owner,
                        |_| panic!("busy manager should skip inputs"),
                        |_, reply| assert!(reply.is_none()),
                        sim_world,
                    );
                },
                sim_world,
            )
        })
        .unwrap();
}

#[test]
fn initial_idle_cancellation_keeps_the_capture_and_reserves_the_warning_for_stale_handles() {
    use crate::app::capture::{record_bytes, tests::recorded_on};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let (id, unit) = owner.update(|world| {
        let mut new = Box::new(crate::world::Unit::new(true));
        new.rts.unit_id = crate::units::store::EE_UNIT_ID_UNLISTED;
        world.units_mut().insert(new, false)
    });
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    let tile = m.new_node(host, None, None, sim_world);
                    m.node_mut(tile).unit = 17;
                    m.node_mut(tile).path_machine = Some(TileSearchId::fixture(90));
                    m.paths.push_back(tile);
                    let graph = m.new_node(host, None, None, sim_world);
                    m.auto_paths.push_back(graph);
                },
                sim_world,
            )
        })
        .unwrap();
    let cancel = PathCall::CancelPaths { unit: Some(unit), auto_paths: true };
    let quiet = owner.update(|sim_world| run_call(owner, |_| Some((cancel, ())), sim_world)).unwrap();
    assert_eq!(quiet.reply, PathReply::Done);
    assert!(quiet.running.is_none());
    let recording = owner.inspect(|w| w.shared.recording.clone());
    let bytes = recorded_on("initial idle", recording, |_| {
        assert_eq!(owner.update(|sim_world| call(owner, cancel, sim_world)), PathReply::Done);
    });
    // PMRQ preserves the cancellation, both queues and zero removed entries.
    let mut words = vec![7, u32::MAX, 1, 0x2d2d_2d2d, 2];
    words.extend([0, 17, 0, 0, 0, u32::MAX, 0, 0, 0, 0, 0, 0]); // tile
    words.extend([1, u32::MAX, 0, 0, 0, u32::MAX, 0, 0, 0, 0, 0, 0]); // graph
    words.push(0);
    let payload = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    assert_eq!(bytes, record_bytes(0x5152_4d50, &payload));
    owner.update(|world| {
        assert!(!world.reported_missing_path_unit);
        world.units_mut().remove(id);
    });
    assert_eq!(owner.update(|sim_world| call(owner, cancel, sim_world)), PathReply::Done);
    assert!(owner.inspect(|world| world.reported_missing_path_unit));
}

#[test]
fn wall_rebuild_scheduling_only_waits_for_observable_boundaries() {
    use crate::app::capture::tests::recorded_on;
    use crate::astar::{
        cm_capture::{Kind, Query},
        cm_unit::schedule_wall,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    let clock = |world: &crate::World| {
        let manager = world.path_manager.as_ref().unwrap().queues().unwrap();
        manager.updating_regions.then_some(manager.next_region_time)
    };
    let prepare = |world: &mut crate::World| Some((Query::in_world(world, Kind::UpdateWallUnit), Some(true)));
    let cell = install_for_test();
    let probe = QueueProbe { owner: cell.clone(), writes: AtomicUsize::new(0) };
    (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| schedule_wall(&probe, prepare, sim_world));
    assert_eq!(clock(&cell.0.lock().unwrap()), Some(1));
    assert_eq!(probe.writes.swap(0, Ordering::Relaxed), 1);

    let recording = cell.0.lock().unwrap().shared.recording.clone();
    let bytes = recorded_on("wall update", recording, |_| {
        (&probe as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| schedule_wall(&probe, prepare, sim_world))
    });
    assert_eq!(&bytes[..4], b"PMRQ");
    let next = 8 + u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    assert_eq!(&bytes[next..next + 4], b"CNTQ");
    assert_eq!(probe.writes.swap(0, Ordering::Relaxed), 1);
}

#[test]
fn quiet_answer_uses_the_opening_edit_but_pending_delivery_precedes_the_consumer() {
    use crate::world::game_hooks::{Access, LocalHost, WorldStore};
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Probe {
        store: WorldStore,
        edits: AtomicUsize,
    }
    impl GameWorld for Probe {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            self.edits.fetch_add(1, Ordering::Relaxed);
            Access::Connected(self)
        }
    }
    impl LocalHost for Probe {
        fn store(&self) -> &WorldStore {
            &self.store
        }
        fn deliver_in(&self, _: Vec<crate::world::outputs::Output>, world: &mut crate::World) {
            let manager = world.path_manager.as_mut().unwrap().queues_mut().unwrap();
            assert!(!manager.updating_regions, "wall clock scheduled before output");
            manager.lcc = 17;
        }
    }
    let probe = Probe { store: WorldStore::default(), edits: AtomicUsize::new(0) };
    probe.store.update(install);
    let query = || {
        (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            call_then(
                &probe,
                |world| (PathCall::PathGoal { unit: None }, world.path_manager.as_ref().unwrap().queues().unwrap().lcc),
                |world, reply| {
                    let (PathReply::Goal(None), before) = reply.unwrap() else { panic!("unexpected path") };
                    (before, world.path_manager.as_ref().unwrap().queues().unwrap().lcc)
                },
                sim_world,
            )
        })
    };
    let original = probe.store.inspect(|world| world.path_manager.as_ref().unwrap().queues().unwrap().lcc);
    assert_eq!(query(), (original, original));
    assert_eq!(probe.edits.swap(0, Ordering::Relaxed), 1);
    probe.store.update(|world| world.request_replant(7));
    assert_eq!(query(), (original, 17));
    assert_eq!(probe.edits.load(Ordering::Relaxed), 2);

    use crate::astar::{
        cm_capture::{Kind, Query},
        cm_unit::schedule_wall,
    };
    probe.store.update(|world| world.request_replant(7));
    (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        schedule_wall(&probe, |world| Some((Query::in_world(world, Kind::UpdateWallUnit), Some(true))), sim_world)
    });
    assert!(probe.store.inspect(|world| world.path_manager.as_ref().unwrap().queues().unwrap().updating_regions));
}

struct QueueProbe {
    owner: Arc<TestOwner>,
    writes: std::sync::atomic::AtomicUsize,
}
impl GameWorld for QueueProbe {
    fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
        self.writes.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.owner.write(caller, edit);
    }
}

#[test]
fn detour_selects_terrain_in_the_machine_edit_and_refreshes_extent_with_the_walker() {
    use crate::astar::{path_search::Bounded, pm_host::PathUnits};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let map = owner.update(movement_map);
    let mut host = test_services(owner);
    let probe = QueueProbe { owner: cell.clone(), writes: AtomicUsize::new(0) };
    // This owner rejects separate read calls.
    let mut bounded = PathServices { owner: &probe, recording: host.recording.clone() };
    assert_eq!((&probe as &dyn GameWorld).update(|sim_world| bounded.prepare_detour(sim_world)), map);
    assert_eq!(probe.writes.load(Ordering::Relaxed), 1);
    assert_eq!(owner.update(|sim_world| host.path_position(UnitHandle::fixture(1), None, sim_world)).extent, 8);
    owner.update(|world| movement_grid(world, 4));
    assert_eq!(owner.update(|sim_world| host.path_position(UnitHandle::fixture(1), None, sim_world)).extent, 4);
}

#[test]
fn unbound_results_reset_the_machine_in_the_result_edit() {
    use crate::astar::path_search::{Bounded, BoundedBudget};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let map = owner.update(movement_map);
    let mut host = test_services(owner);
    let machine = owner.update(|sim_world| host.prepare_bounded(map, sim_world)).unwrap();
    let probe = QueueProbe { owner: cell.clone(), writes: AtomicUsize::new(0) };
    let mut bounded = PathServices { owner: &probe, recording: host.recording.clone() };
    for kind in 0..3 {
        owner.update(|sim_world| host.bounded_window(map, [(1, 1), (2, 3)], BoundedBudget::Short(10), sim_world));
        probe.writes.store(0, Ordering::Relaxed);
        match kind {
            0 => assert_eq!(
                (&probe as &dyn GameWorld).update(|sim_world| bounded.short_result(machine, None, sim_world)).1,
                (2, 3)
            ),
            1 => assert!((&probe as &dyn GameWorld)
                .update(|sim_world| bounded.bounded_path(true, sim_world))
                .0
                .is_empty()),
            _ => assert_eq!(
                (&probe as &dyn GameWorld).update(|sim_world| bounded.finish_bounded(machine, sim_world)).1,
                (2, 3)
            ),
        }
        assert_eq!(probe.writes.load(Ordering::Relaxed), 1);
        assert_eq!(owner.inspect(|world| crate::astar::path_search::tile_info_in(world, machine, false).max_revs), -1);
    }
}

#[test]
fn deferred_node_resolution_shares_graph_delivery_cancellation_and_release_edits() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let (key, handle) = owner.update(|world| {
        let mut row = Box::new(crate::world::Unit::new(true));
        row.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        row.rts.unit_id = 17;
        let (key, handle) = world.units_mut().insert(row, false);
        assert_eq!(world.units_mut().add_holder(key), Some(2));
        world.unit_ids.register(7, handle);
        assert!(world.unit_ids.unregister(7, handle));
        (key, handle)
    });
    let probe = QueueProbe { owner: cell.clone(), writes: AtomicUsize::new(0) };
    owner
        .update(|sim_world| {
            with_manager(
                &probe,
                |m, host, sim_world| {
                    let n = m.take_node();
                    m.node_mut(n).unit = 7;
                    probe.writes.store(0, Ordering::Relaxed);
                    // Even an absent graph must return the retained walker for resumption.
                    let (end, unit) = m.finish_graph(
                        host,
                        GraphSearchId::fixture(90),
                        GraphTarget { unit: None, request: None },
                        7,
                        sim_world,
                    );
                    assert!(matches!(end, MachineEnd::Release));
                    assert_eq!(unit, Some(handle));
                    assert_eq!(probe.writes.swap(0, Ordering::Relaxed), 0);

                    // The retained registry slot can differ from the current unit ID.
                    // Pin the active graph so cancellation does not retire its machine.
                    let graph = m.take_node();
                    m.node_mut(graph).unit = 17;
                    m.auto_paths.push_back(graph);
                    m.active.push((m.pool, graph));
                    m.cancel_node_auto_path(host, n, sim_world);
                    assert!(m.auto_paths.is_empty());
                    assert_eq!(probe.writes.swap(0, Ordering::Relaxed), 0);
                    m.active.pop();
                    m.node_mut(graph).unit = EE_PATH_NO_UNIT;
                    m.release_unit(host, n, sim_world);
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                },
                sim_world,
            )
        })
        .unwrap();
    assert_eq!(owner.inspect(|world| world.units().holders(key)), Some(1));
}

#[test]
fn empty_waypoint_refresh_and_collision_reset_share_the_queue_edit() {
    use crate::units::{cls_condition::WaypointCheck, waypoints::waypoint_step};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let (key, unit) = owner.update(|world| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.unit_id = 17;
        u.complex.collision_state = 2;
        u.waypoints = Some(Box::default());
        world.units_mut().insert(u, false)
    });
    let probe = QueueProbe { owner: cell.clone(), writes: AtomicUsize::new(0) };
    assert!((&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| waypoint_step(
        &probe,
        unit,
        WaypointCheck::Empty,
        sim_world
    )));
    assert_eq!(probe.writes.load(Ordering::Relaxed), 1);
    assert_eq!(owner.inspect(|world| world.units().get(key).unwrap().complex.collision_state), 0);

    // A busy manager supplies no answer. The original pending check
    // still needs to finish against the unit that survived the call.
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |_, _, sim_world| {
                    assert!(!waypoint_step(&probe, unit, WaypointCheck::Next, sim_world));
                },
                sim_world,
            )
        })
        .unwrap();
}

#[test]
fn captured_queue_queries_finish_with_their_opening_world_borrow() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let unit = owner.update(|world| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.unit_id = 17;
        world.shared.recording.attach(std::io::sink(), &[]).unwrap();
        world.units_mut().insert(u, false).1
    });
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    let n = m.new_node(host, None, None, sim_world);
                    m.node_mut(n).unit = 17;
                    m.node_mut(n).tile = (9, 4);
                    m.paths.push_back(n);
                    let graph = m.new_node(host, None, None, sim_world);
                    m.auto_paths.push_back(graph);
                },
                sim_world,
            )
        })
        .unwrap();
    let probe = QueueProbe { owner: cell, writes: AtomicUsize::new(0) };
    for (call_kind, reply) in [
        (PathCall::PathGoal { unit: Some(unit) }, PathReply::Goal(Some((9, 4)))),
        (PathCall::IsPathDone { unit: Some(unit) }, PathReply::Flag(false)),
        (PathCall::HasAutoPath { unit: None }, PathReply::Flag(true)),
        (PathCall::HasAutoPath { unit: Some(unit) }, PathReply::Flag(false)),
        (PathCall::SetRegionUpdates { on: true, now: true }, PathReply::Done),
        (PathCall::AddPending { unit: 17, tile: (6, 2) }, PathReply::Done),
    ] {
        assert_eq!(
            (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| call(&probe, call_kind, sim_world)),
            reply
        );
        assert_eq!(probe.writes.swap(0, Ordering::Relaxed), 1);
    }
    assert!(!probe.owner.0.lock().unwrap().reported_missing_path_unit);

    // Unit 17 has no player bucket. Discard its stale entry in the opening edit.
    assert_eq!(
        (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| call(
            &probe,
            PathCall::RequestPendingPaths,
            sim_world
        )),
        PathReply::Done
    );
    assert_eq!(probe.writes.swap(0, Ordering::Relaxed), 1);

    // With no saved walker left, both PMRQ snapshots fit in the opening edit.
    assert_eq!(
        (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| call(
            &probe,
            PathCall::RequestPendingPaths,
            sim_world
        )),
        PathReply::Done
    );
    assert_eq!(probe.writes.swap(0, Ordering::Relaxed), 1);
    // The arbitrary fixture callback still detaches and restores the manager.
    assert_eq!(
        (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| with_manager(
            &probe,
            |m, _, _sim_world| m.paths.len(),
            sim_world
        )),
        Some(1)
    );
    assert_eq!(probe.writes.load(Ordering::Relaxed), 1);
}

#[test]
fn stale_capture_does_not_release_a_reused_request_in_a_new_session() {
    let fixture = install_for_test();
    let owner: &dyn GameWorld = fixture.as_ref();
    let request = request::new(owner, 4, 1, [1, 2], [2, 1], &[false; 17]);
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    let n = m.new_node(host, Some(request), None, sim_world);
                    m.auto_paths.push_back(n);
                },
                sim_world,
            )
        })
        .unwrap();
    owner.inspect(|w| w.shared.recording.clone()).attach(std::io::sink(), &[]).unwrap();
    let result =
        owner.update(|sim_world| run_call(owner, |_| Some((PathCall::PathGoal { unit: None }, ())), sim_world));
    assert!(result.is_some());
    assert_eq!(request::references(owner, request), Some(3));
    owner.update(|world| {
        *world = crate::World::new();
        install(world);
    });
    let replacement = request::new(owner, 5, 1, [1, 2], [2, 1], &[false; 17]);
    assert_eq!(replacement, request);
    owner.update(|sim_world| retire_call(owner, result, |_, reply| assert!(reply.is_none()), sim_world));
    assert_eq!(request::references(owner, replacement), Some(1));
}

#[test]
fn opening_snapshot_retains_the_queue_until_the_writer_returns() {
    struct Probe {
        cell: Weak<TestOwner>,
        request: PathRequestId,
        counts: Arc<Mutex<Vec<u32>>>,
    }
    impl crate::app::capture::WorldWriter for Probe {
        fn write(&mut self, bytes: &[u8], world: &mut crate::World) -> std::io::Result<usize> {
            let _cell = self.cell.upgrade().unwrap();

            assert!(world.path_manager.as_ref().unwrap().queues().is_none());
            let refs = request::get_in(world, self.request).unwrap().references();
            self.counts.lock().unwrap().push(refs);
            Ok(bytes.len())
        }
    }
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let handle = request::new(owner, 4, 1, [1, 2], [2, 1], &[false; 17]);
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    let n = m.new_node(host, Some(handle), None, sim_world);
                    m.auto_paths.push_back(n);
                },
                sim_world,
            )
        })
        .unwrap();
    assert_eq!(request::references(owner, handle), Some(2));
    let counts = Arc::new(Mutex::new(Vec::new()));
    let recording = owner.inspect(|w| w.shared.recording.clone());
    recording.attach_in(Probe { cell: Arc::downgrade(&cell), request: handle, counts: counts.clone() }, &[]).unwrap();
    let (reply, before) = owner.update(|sim_world| {
        call_then(
            owner,
            |world| (PathCall::PathGoal { unit: None }, request::get_in(world, handle).unwrap().references()),
            |world, result| {
                assert_eq!(request::get_in(world, handle).unwrap().references(), 2);
                assert!(world.path_manager.as_ref().unwrap().queues().is_some());
                result.unwrap()
            },
            sim_world,
        )
    });
    assert!(matches!(reply, PathReply::Goal(None)));
    assert_eq!(before, 2);
    assert_eq!(*counts.lock().unwrap(), [3]);
    assert_eq!(request::references(owner, handle), Some(2));
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    m.auto_paths.clear();
                    m.free_nodes(host, sim_world);
                },
                sim_world,
            )
        })
        .unwrap();
    owner.update(|sim_world| request::dereference(owner, handle, sim_world));
    assert_eq!(request::references(owner, handle), None);
}

#[test]
fn order_edits_survive_absent_and_busy_queues() {
    let owner: &dyn GameWorld = &TestOwner::default();
    let goal = owner.update(|w| w.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0));
    let issue = |sim_world: &mut crate::World| {
        issue_order(
            owner,
            |w| {
                crate::units::goal_obj::goal_add_path_attempts_in(w, goal, 1);
                Some(PathCall::PathGoal { unit: None })
            },
            |w| assert!(w.goals().get(goal).unwrap().path_attempts > 0),
            sim_world,
        )
    };
    owner.update(|sim_world| issue(sim_world));
    owner.update(|w| {
        assert_eq!(w.goals().get(goal).unwrap().path_attempts, 1);
        install(w);
    });
    let queues = owner.update(|sim_world| prepare_path(owner, |_, _, _| (), sim_world)).unwrap();
    owner.update(|world| issue(world));
    assert!(owner.update(|sim_world| prepare_path(owner, |_, _, _| (), sim_world)).unwrap().queues.is_none());
    drop(queues);
    owner.update(|world| issue(world));
    assert_eq!(owner.inspect(|w| w.goals().get(goal).unwrap().path_attempts), 3);
}

#[test]
fn stationary_order_commits_edits_and_returns_the_queues_before_cleanup() {
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let goal = owner.update(|w| w.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0));
    owner.update(|sim_world| {
        issue_order(
            owner,
            |world| {
                crate::units::goal_obj::goal_add_path_attempts_in(world, goal, 1);
                None
            },
            |world| {
                assert!(world.path_manager.as_ref().unwrap().queues().is_some());
                assert_eq!(world.goals().get(goal).unwrap().path_attempts, 1);
            },
            sim_world,
        )
    });
}

#[test]
fn bounded_searches_use_the_manager_session_recording() {
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let recording = owner.inspect(|world| world.shared.recording.clone());
    let unrelated = crate::World::new();
    let Prepared { host, queues } = owner.update(|sim_world| prepare_path(owner, |_, _, _| (), sim_world)).unwrap();
    assert!(std::sync::Arc::ptr_eq(&recording, &host.recording));
    assert!(!std::sync::Arc::ptr_eq(&unrelated.shared.recording, &host.recording));
    let (sample, busy) = owner.update(|sim_world| {
        prepare_path_with_input(
            owner,
            |world| world.shared.recording.clone(),
            |_, _, _, _| panic!("busy queues have no opening snapshot"),
            sim_world,
        )
    });
    assert!(Arc::ptr_eq(&sample, &host.recording));
    let busy = busy.unwrap();
    assert!(busy.queues.is_none());
    assert!(Arc::ptr_eq(&busy.host.recording, &host.recording));
    drop(queues);
    assert!(owner.update(|sim_world| with_manager(owner, |_, _, _sim_world| (), sim_world)).is_some());
}

#[test]
fn alternate_map_endpoints_use_the_owning_world_and_the_requested_mesh() {
    let owner: &dyn GameWorld = &TestOwner::default();
    let tiles = [(-2, 4), (30, 35)];
    let (editor, expected) = owner.update(|world| {
        let mut alternate = Box::new(crate::world::Map::new(1.0));
        alternate.terrain.create_flat_mesh(6, 6);
        let expected = tiles.map(|p| alternate.terrain.closest_tile_to_point(crate::astar::pm_apply::tile_center(p)));
        let editor = Some(world.install_map(alternate));
        let mut current = Box::new(crate::world::Map::new(1.0));
        current.terrain.create_flat_mesh(12, 12);
        world.install_map(current);
        (editor, expected)
    });
    assert_eq!(
        owner.inspect(|world| Endpoints::read(world, editor, tiles)),
        Endpoints { map: editor, tiles: expected }
    );
    assert_ne!(owner.inspect(|world| Endpoints::read(world, None, tiles)).tiles, expected);
}

#[test]
#[should_panic(expected = "path map does not belong to this session")]
fn foreign_map_is_rejected_without_dereferencing_its_handle() {
    let mut other = crate::World::new();
    let foreign = Some(other.install_map(Box::new(crate::world::Map::new(1.0))));
    Endpoints::read(&crate::World::new(), foreign, [(0, 0); 2]);
}

#[test]
fn failed_restore_bindings_leave_spares_and_retired_units_untouched() {
    let sim_world = &mut crate::World::new();
    use crate::astar::{graph_search::GraphMachines, path_search::TileMachines};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let mut services = test_services(owner);
    let map = owner.update(movement_map);
    let tile = services.new_tile(TileSpec { map, kind: MachineType::LAND }, sim_world);
    let graph = services.new_graph(MachineType::LAND, 1, sim_world);
    let mut tiles = VecDeque::from([tile]);
    let mut graphs = VecDeque::from([graph]);
    let (key, handle) = owner.update(|world| {
        let mut row = Box::new(crate::world::Unit::new(true));
        row.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        row.rts.unit_id = 17;
        let (key, handle) = world.units_mut().insert(row, false);
        world.unit_ids.register(17, handle);
        assert!(world.unit_ids.unregister(17, handle));
        (key, handle)
    });
    let previous = request::new(owner, 1, 1, [0, 0], [1, 1], &[false; 17]);
    let next = request::new(owner, 2, 1, [0, 0], [2, 2], &[false; 17]);
    let binding = Some(request::NodeRequests { previous: Some(previous), next: Some(next) });
    let saved = SavedSearch { unit: 17, ..Default::default() };
    assert_eq!(services.claim_tile(&mut tiles, TileClaim::Saved(&saved, binding), sim_world), unclaimed());
    let mut row = SavedGraph::default();
    row.g.machine[7] = 1;
    row.g.goal[15..].fill(-1);
    for (walker, goal) in [(17, -1), (-1, 17)] {
        row.unit = walker;
        row.g.goal[14] = goal;
        assert_eq!(services.claim_graph(&mut graphs, GraphClaim::Saved(&row, binding), sim_world), unclaimed());
    }
    assert_eq!(tiles, [tile]);
    assert_eq!(graphs, [graph]);
    for handle in [previous, next] {
        assert_eq!(request::references(owner, handle), Some(1));
        request::dereference(owner, handle, sim_world);
    }
    owner.update(|world| {
        assert_eq!(world.units().holders(key), Some(1));
        assert!(!world.unit_ids.unregister(17, handle));
    });
}

#[test]
fn retired_queues_cannot_acquire_a_walker_in_a_replacement_manager() {
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let (mut old, key, unit) = owner.update(|world| {
        let mut previous = world.path_manager.take().unwrap();
        install(world);
        let mut row = Box::new(crate::world::Unit::new(true));
        row.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        row.rts.unit_id = 17;
        let (key, unit) = world.units_mut().insert(row, false);
        (previous.manager.take().unwrap(), key, unit)
    });
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |_, host, sim_world| {
                    let requests = request::NodeRequests::default();
                    assert_eq!(old.path_unit_id(host, Some(unit), Some(requests), sim_world), EE_PATH_NO_UNIT);
                    let origin = PathOrigin::Explicit { from: (1, 1), to: (2, 2), graph: false };
                    assert!(old.begin_unit_path(host, PathWalker::Handle(Some(unit)), origin, sim_world).is_none());
                },
                sim_world,
            )
        })
        .unwrap();
    owner.inspect(|world| {
        assert_eq!(world.units().holders(key), Some(1));
        assert_eq!(world.units().get(key).unwrap().complex.num_path_requests, 0);
    });
}

/// A trained unit asks for its first path before its player gives it an ID. A search that does not finish at once
/// must still deliver to it, be found by its ID, and release it when it is cancelled first.
#[test]
fn a_search_started_before_the_unit_has_an_id_still_belongs_to_it() {
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let (key, handle) = owner.update(|world| {
        let mut row = Box::new(crate::world::Unit::new(true));
        row.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        row.rts.unit_id = EE_PATH_NO_UNIT;
        world.units_mut().insert(row, false)
    });
    let search = |named: bool| {
        owner
            .update(|sim_world| {
                with_manager(
                    owner,
                    |m, host, sim_world| {
                        let n = m.new_node(host, None, Some(handle), sim_world);
                        m.auto_paths.push_back(n);
                        assert!(m.has_auto_path(Some(handle), EE_PATH_NO_UNIT));
                        assert!(!m.has_auto_path(None, EE_PATH_NO_UNIT), "a group's search has no walker");
                        if !named {
                            // Delivery and cancellation may also run before registration.
                            let (end, unit) = m.finish_graph(
                                host,
                                GraphSearchId::fixture(90),
                                m.node(n).graph_target(),
                                m.node(n).unit,
                                sim_world,
                            );
                            assert!(matches!(end, MachineEnd::Release));
                            assert_eq!(unit, Some(handle));
                            let group = m.new_node(host, None, None, sim_world);
                            m.auto_paths.push_front(group);
                            m.active.push((m.pool, n));
                            m.cancel_node_auto_path(host, n, sim_world);
                            assert_eq!(m.auto_paths, [group]);
                            m.active.pop();
                            m.auto_paths.clear();
                            m.release_node(host, group, sim_world);
                            m.release_node(host, n, sim_world);
                        }
                        n
                    },
                    sim_world,
                )
            })
            .unwrap()
    };
    search(false);
    assert_eq!(owner.inspect(|world| world.units().holders(key)), Some(1));

    let n = search(true);
    owner.update(|world| {
        assert_eq!(world.units().holders(key), Some(2));
        world.units_mut().get_mut(key).unwrap().rts.unit_id = 7;
        world.unit_ids.register(7, handle);
        world.path_manager.as_mut().unwrap().name_walker(handle, 7);
    });
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    assert!(m.has_auto_path(Some(handle), 7));
                    let held = m.node(n).unit;
                    let (end, unit) = m.finish_graph(
                        host,
                        GraphSearchId::fixture(90),
                        GraphTarget { unit: None, request: None },
                        held,
                        sim_world,
                    );
                    assert!(matches!(end, MachineEnd::Release));
                    assert_eq!(unit, Some(handle));
                    m.auto_paths.clear();
                    m.release_node(host, n, sim_world);
                },
                sim_world,
            )
        })
        .unwrap();
    assert_eq!(owner.inspect(|world| world.units().holders(key)), Some(1));
}

#[test]
fn queued_paths_keep_a_deferred_unit_that_new_searches_cannot_bind() {
    let sim_world = &mut crate::World::new();
    use crate::astar::pm_host::PathUnits;
    let owner: &dyn GameWorld = &TestOwner::default();
    let mut services = test_services(owner);
    owner.update(|world| {
        world.unit_ids.register(7, Some(UnitHandle::fixture(0x1100)));
        assert!(world.unit_ids.unregister(7, Some(UnitHandle::fixture(0x1100))));
    });
    assert_eq!(services.held_unit(7), Some(UnitHandle::fixture(0x1100)));
    assert_eq!(owner.inspect(|world| crate::astar::pm_host::saved_unit(world, 7)), None);
    let seed = owner.inspect(|world| world.gameplay_seed());
    assert!(services.begin_unit_path(PathWalker::Saved(7), PathOrigin::Pending { to: (2, 3) }, sim_world).is_none());
    assert_eq!(owner.inspect(|world| world.gameplay_seed()), seed);
    owner.update(|world| assert!(!world.unit_ids.unregister(7, Some(UnitHandle::fixture(0x1100)))));
    assert_eq!(services.held_unit(7), None);
}

#[test]
fn automatic_routes_keep_the_old_path_until_a_live_waypoint_is_available() {
    use crate::astar::pm_host::PathUnits;
    use crate::units::location::EeUnitsLocationGoal;
    use crate::units::waypoints::{EeUnitsWaypoint, EeUnitsWaypoints};
    let owner: &dyn GameWorld = &TestOwner::default();
    let mut services = test_services(owner);
    let unit = owner.update(|world| {
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.size = 4;
        map.rts.u19561c = 4;
        map.reserve_tiles(16);
        map.reset_grid(16);
        for (x, y) in [(1, 2), (2, 3)] {
            let (id, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(id));
        }
        world.install_map(map);
        let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
        let waypoint = EeUnitsLocationGoal { location: [2.75, 3.25, 0.], auto_waypoint: true, ..Default::default() };
        world.goals_mut().set_kind_state(goal, crate::world::GoalKind::Location(waypoint));
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.rts.tile_xy = Some([1, 2]);
        unit.complex.goal_state = Some(goal);
        let mut path = Box::<EeUnitsWaypoints>::default();
        path.push_back(EeUnitsWaypoint { location: [1., 2., 0.], distance: 1., start_distance: 0. });
        unit.waypoints = Some(path);
        world.units_mut().insert(unit, false).1
    });
    assert!(owner
        .update(|sim_world| services.begin_unit_path(
            PathWalker::Handle(Some(unit)),
            PathOrigin::AutoWaypoint,
            sim_world
        ))
        .is_none());
    assert_eq!(owner.update(|sim_world| services.path_position(unit, None, sim_world)).count, 1);
    owner.update(|world| {
        world.units_mut().get_by_handle_mut(unit).unwrap().rts.tile = Some(crate::ids::TilePos::new(1, 2));
    });
    let route = owner
        .update(|sim_world| {
            services.begin_unit_path(PathWalker::Handle(Some(unit)), PathOrigin::AutoWaypoint, sim_world)
        })
        .unwrap();
    assert_eq!((route.from, route.raw_to), ((1, 2), (2, 3)));
    assert!(matches!(route.search, UnitSearch::Tile(_)));
    assert_eq!(owner.update(|sim_world| services.path_position(unit, None, sim_world)).count, 0);
    assert_eq!(owner.inspect(|w| w.units().get_by_handle(unit).unwrap().complex.num_path_requests), 1);
}

#[test]
fn request_endpoints_resolve_the_current_map_before_clamping() {
    let sim_world = &mut crate::World::new();
    use crate::astar::pm_host::PathUnits;
    let owner: &dyn GameWorld = &TestOwner::default();
    let mut services = test_services(owner);
    let tiles = [(1, 2), (2, 3)];
    assert_eq!(owner.inspect(|world| Endpoints::read(world, None, tiles)), Endpoints { map: None, tiles });
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 4;
    map.rts.u19561c = 4;
    map.reserve_tiles(16);
    map.reset_grid(16);
    for (x, y) in tiles {
        let (idx, _) = map.take_next_tile(2.5).unwrap();
        map.set_grid_slot(x as usize, y as usize, Some(idx));
    }
    let handle = Some(owner.update(|world| world.install_map(map)));
    assert_eq!(owner.inspect(|world| Endpoints::read(world, None, tiles)), Endpoints { map: handle, tiles });
    assert_eq!(owner.inspect(|world| Endpoints::read(world, handle, tiles)), Endpoints { map: handle, tiles });
    let origin = PathOrigin::Explicit { from: tiles[0], to: tiles[1], graph: true };
    let bound =
        owner.update(|sim_world| services.begin_unit_path(PathWalker::Handle(None), origin, sim_world)).unwrap();
    assert_eq!(bound.endpoints, Endpoints { map: handle, tiles });
    assert!(matches!(bound.search, UnitSearch::Graph { player: 0, count: 1 }));
    let tile = owner
        .update(|sim_world| {
            services.begin_unit_path(
                PathWalker::Handle(None),
                PathOrigin::Explicit { from: tiles[0], to: tiles[1], graph: false },
                sim_world,
            )
        })
        .unwrap();
    assert_eq!(tile.endpoints, bound.endpoints);
    assert!(matches!(tile.search, UnitSearch::Tile(request) if request.to == tiles[1] && request.history.is_none()));
    owner.update(|world| world.remove_map(handle));
    let resumed = services
        .begin_unit_path(
            PathWalker::Handle(None),
            PathOrigin::AfterGraph { endpoints: bound.endpoints, attempt: GraphAttempt::Failed },
            sim_world,
        )
        .unwrap();
    assert_eq!(resumed.endpoints, bound.endpoints);
    assert!(matches!(resumed.search, UnitSearch::Tile(request) if request.to == tiles[1]));
    let unbound =
        owner.update(|sim_world| services.begin_unit_path(PathWalker::Handle(None), origin, sim_world)).unwrap();
    assert_eq!(unbound.endpoints, Endpoints { map: None, tiles });
    let pending = owner
        .update(|sim_world| {
            services.begin_unit_path(PathWalker::Handle(None), PathOrigin::Pending { to: tiles[1] }, sim_world)
        })
        .unwrap();
    assert_eq!(pending.endpoints.tiles, [(0, 0), tiles[1]]);
    assert!(matches!(pending.search, UnitSearch::Tile(_)));
}

impl crate::astar::path_search::Bounded for Fake {
    fn prepare_bounded(&mut self, _: Option<MapHandle>, _sim_world: &mut crate::World) -> Option<TileSearchId> {
        self.calls += 1;
        Some(TileSearchId::fixture(1))
    }
    fn prepare_detour(&mut self, sim_world: &mut crate::World) -> Option<MapHandle> {
        self.prepare_bounded(Some(MapHandle::fixture(0x77)), sim_world);
        Some(MapHandle::fixture(0x77))
    }
    fn free_bounded(&mut self, _sim_world: &mut crate::World) {
        self.calls += 1;
    }
    fn bind_bounded(
        &mut self,
        _: Option<UnitHandle>,
        _: MachineType,
        _: Option<crate::astar::modifier_obj::TilePlan>,
        _: Option<crate::astar::path_search::MarginWindow>,
        _sim_world: &mut crate::World,
    ) {
        self.calls += 1;
    }
    fn bounded_window(
        &mut self,
        _: Option<MapHandle>,
        _: [Tile; 2],
        budget: crate::astar::path_search::BoundedBudget,
        _sim_world: &mut crate::World,
    ) -> (i32, i32) {
        use crate::astar::path_search::BoundedBudget;
        self.calls += 1;
        let limit = match budget {
            BoundedBudget::Short(revs) => revs,
            BoundedBudget::Find { requested, .. } if requested > 0 => requested.min(200) as i32,
            BoundedBudget::Find { .. } => 0,
        };
        (limit, 0)
    }
    fn run_bounded(&mut self, _: Option<EePathBounds>, _sim_world: &mut crate::World) -> bool {
        self.calls += 1;
        self.short_runs += 1;
        true
    }
    fn short_result(
        &mut self,
        _: TileSearchId,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> (bool, Tile) {
        if unit.is_some() {
            self.unit_ops += 1;
        }
        self.calls += 1;
        (self.short_done, (0, 0))
    }
    fn reset_bounded(&mut self, _sim_world: &mut crate::World) {
        self.calls += 1;
    }
    fn bounded_path(&mut self, _: bool, _sim_world: &mut crate::World) -> (Vec<TilePoint>, Vec<TilePoint>) {
        self.calls += 1;
        (Vec::new(), Vec::new())
    }
    fn finish_bounded(&mut self, _: TileSearchId, _sim_world: &mut crate::World) -> (Vec<EePathPoint>, Tile) {
        self.calls += 1;
        (Vec::new(), (0, 0))
    }
    fn run_detour(
        &mut self,
        _: TileSearchId,
        _: EePathBounds,
        _: UnitHandle,
        _: [Tile; 2],
        _sim_world: &mut crate::World,
    ) -> bool {
        self.calls += 1;
        false
    }
    fn detour_points(&mut self, _sim_world: &mut crate::World) -> Vec<EePathPoint> {
        self.calls += 1;
        Vec::new()
    }
    fn tile_result(
        &mut self,
        _: TileSearchId,
        walker: crate::astar::path_search::TileWalker,
        sim_world: &mut crate::World,
    ) -> Option<crate::astar::path_search::TileResult> {
        use crate::astar::{
            path_search::{TileResult, TileWalker},
            pm_host::PathUnits,
        };
        self.calls += 1;
        let unit = match walker {
            TileWalker::Short(unit) => unit,
            TileWalker::Held(EE_PATH_NO_UNIT) => None,
            TileWalker::Held(id) => self.held_unit(id),
        }?;
        self.unit_ops += 1;
        Some(TileResult::Failed { unit, points: Vec::new(), position: self.path_position(unit, None, sim_world) })
    }
}

impl crate::astar::pm_host::PathUnits for Fake {
    fn path_unit_id(
        &mut self,
        unit: Option<UnitHandle>,
        binding: Option<request::NodeRequests>,
        sim_world: &mut crate::World,
    ) -> u32 {
        if let Some(requests) = binding {
            requests.apply(sim_world);
            let Some(unit) = unit else { return EE_PATH_NO_UNIT };
            self.unit_reference(unit, true, sim_world);
        }
        self.calls += 1;
        (unit.expect("a fixture unit").raw() - UNIT) as u32
    }
    fn held_unit(&mut self, id: u32) -> Option<UnitHandle> {
        self.calls += 1;
        unit(id as usize)
    }
    fn unit_reference(&mut self, unit: UnitHandle, add: bool, _sim_world: &mut crate::World) {
        self.calls += 1;
        *self.refs.entry(unit).or_default() += if add { 1 } else { -1 };
    }
    fn recording(&mut self) -> bool {
        self.calls += 1;
        self.capture
    }
    fn commit_record(&mut self, tag: u32, bytes: &[u8], _world: &mut crate::World) {
        self.calls += 1;
        assert_eq!(tag, 0x5053_4d50);
        self.records.push(bytes.to_vec());
    }
    fn path_position(
        &mut self,
        _: UnitHandle,
        points: Option<&mut Vec<EePathPoint>>,
        _sim_world: &crate::World,
    ) -> crate::astar::pm_host::PathPosition {
        if let Some(out) = points {
            out.extend_from_slice(&self.waypoints);
        }
        self.calls += 1;
        crate::astar::pm_host::PathPosition {
            extent: 0,
            tile: (0, 0),
            location: self.location,
            count: self.waypoints.len(),
            first: self.waypoints.first().map(|p| (p.x, p.y)),
        }
    }
    fn deliver_path(
        &mut self,
        _: UnitHandle,
        delivery: crate::astar::pm_host::PathDelivery<'_>,
        _sim_world: &mut crate::World,
    ) {
        use crate::astar::pm_host::PathDelivery;
        if matches!(delivery, PathDelivery::Detour { replace: true, .. } | PathDelivery::Discard) {
            self.calls += 1;
            self.dropped += 1;
            self.waypoints.clear();
            if matches!(delivery, PathDelivery::Discard) {
                return;
            }
        }
        if !matches!(delivery, PathDelivery::AfterReset) {
            self.calls += 1;
            self.unit_ops += 1;
        }
        if matches!(delivery, PathDelivery::Found(_)) {
            self.unit_ops += 1;
        }
        if !matches!(delivery, PathDelivery::Detour { .. }) {
            self.calls += 1;
            self.unit_ops += 1;
            self.snaps += 1;
        }
    }
    fn begin_unit_path(
        &mut self,
        walker: PathWalker,
        origin: PathOrigin,
        sim_world: &mut crate::World,
    ) -> Option<UnitStart> {
        let unit = match walker {
            PathWalker::Handle(h) => h,
            PathWalker::Saved(id) => unit(id as usize),
        };
        let mut resumed = None;
        let (from, to, graph) = match origin {
            PathOrigin::AfterGraph { endpoints, attempt } => {
                resumed = Some((endpoints, attempt));
                (endpoints.tiles[0], endpoints.tiles[1], false)
            }
            PathOrigin::AutoWaypoint => {
                self.calls += 1;
                return None;
            }
            PathOrigin::Pending { to } => {
                self.calls += 1;
                self.pending.push(unit);
                ((0, 0), to, false)
            }
            PathOrigin::Explicit { from, to, graph } => (from, to, graph),
        };
        let (endpoints, attempt) = resumed
            .unwrap_or((Endpoints { map: Some(MapHandle::fixture(0x77)), tiles: [from, to] }, GraphAttempt::Skipped));
        let search = if graph {
            UnitSearch::Graph { player: 1, count: 10 }
        } else {
            self.calls += 1;
            let waypoint_count = if unit.is_none() { 0 } else { self.waypoints.len() };
            if attempt != GraphAttempt::Skipped && waypoint_count != 0 {
                return None;
            }
            let id = if unit.is_none() { EE_PATH_NO_UNIT } else { self.path_unit_id(unit, None, sim_world) };
            UnitSearch::Tile(TileRequest {
                to,
                kind: MachineType::LAND,
                history: Some((id, self.time as u32)),
                walker: Some(id),
                waypoint_count,
            })
        };
        Some(UnitStart { unit, from, raw_to: to, endpoints, search })
    }
}
impl crate::astar::path_search::TileMachines for Fake {
    fn claim_tile(
        &mut self,
        spares: &mut VecDeque<TileSearchId>,
        source: TileClaim<'_>,
        sim_world: &mut crate::World,
    ) -> ClaimedSearch<TileSearchId> {
        let (spec, walker) = match source {
            TileClaim::Fresh(spec) => (spec, None),
            TileClaim::Saved(s, _) => (
                TileSpec { map: Some(MapHandle::fixture(0x77)), kind: MachineType::new(s.m.fields[0]) },
                unit(s.unit as usize),
            ),
            TileClaim::Fixture(..) => unreachable!(),
        };
        self.calls += 1;
        let h = match spares.pop_back() {
            Some(h) if spec.map == Some(MapHandle::fixture(0x77)) => h,
            Some(h) => {
                self.delete_tile(h, sim_world);
                self.new_tile_machine()
            }
            None => self.new_tile_machine(),
        };
        self.machine(SearchId::Tile(h)).kind = spec.kind;
        ClaimedSearch { unit: walker, machine: Some(h), ready: true, bound_unit: None }
    }
    fn delete_tile(&mut self, h: TileSearchId, _sim_world: &mut crate::World) {
        self.calls += 1;
        self.machine(SearchId::Tile(h)).deleted = true;
    }
    fn run_tile(&mut self, h: TileSearchId, complete: bool, sim_world: &mut crate::World) -> (bool, i64) {
        self.calls += 1;
        if complete {
            self.machine(SearchId::Tile(h)).rev_limit = -1;
        }
        let running = self.run(SearchId::Tile(h), Event::TileRun, sim_world);
        (running, self.progress(SearchId::Tile(h)).0)
    }
    fn grow_tile_limit(&mut self, h: TileSearchId, _sim_world: &mut crate::World) {
        self.calls += 1;
        let m = self.machine(SearchId::Tile(h));
        if (m.rev_limit as u32) < STEP_BUDGET as u32 {
            m.rev_limit += 1;
        }
    }
    fn release_tile(&mut self, h: TileSearchId, _: bool, sim_world: &mut crate::World) {
        self.calls += 1;
        self.note(Event::TileRelease, sim_world);
        self.reset(SearchId::Tile(h));
    }
    fn start_tile(&mut self, h: TileSearchId, args: TileStart, sim_world: &mut crate::World) -> bool {
        let TileStart { limit, max_revs, .. } = args;
        self.calls += 1;
        let m = self.machine(SearchId::Tile(h));
        m.rev_limit = limit.into();
        m.max_revs = max_revs.unwrap_or_else(|| crate::astar::path_splice::path_revs(10, true, true)).into();
        self.run_tile(h, false, sim_world).0
    }
}
impl crate::astar::graph_search::GraphMachines for Fake {
    fn claim_graph(
        &mut self,
        spares: &mut VecDeque<GraphSearchId>,
        source: GraphClaim<'_>,
        sim_world: &mut crate::World,
    ) -> ClaimedSearch<GraphSearchId> {
        let (spec, walker, ready) = match source {
            GraphClaim::Fresh(spec) => (spec, None, true),
            GraphClaim::Saved(s, _) => {
                let walker = if s.unit == -1 { None } else { unit(s.unit as u32 as usize) };
                if s.g.machine[7] != 10 || s.g.goal[15..=16] != [-1, -1] {
                    return ClaimedSearch { unit: walker, machine: None, ready: false, bound_unit: None };
                }
                (GraphSpec { kind: MachineType::new(s.g.machine[2]), count: 10 }, walker, self.load_graph_ok)
            }
            GraphClaim::Fixture(..) => unreachable!(),
        };
        self.calls += 1;
        let h = loop {
            let Some(h) = spares.pop_back() else {
                break self.new_graph_machine();
            };
            if self.machines[&SearchId::Graph(h)].graph_size == spec.count {
                break h;
            }
            self.delete_graph(h, sim_world);
        };
        self.machine(SearchId::Graph(h)).graph_size = spec.count;
        self.machine(SearchId::Graph(h)).kind = spec.kind;
        ClaimedSearch { unit: walker, machine: Some(h), ready, bound_unit: None }
    }
    fn delete_graph(&mut self, h: GraphSearchId, _sim_world: &mut crate::World) {
        self.calls += 1;
        self.machine(SearchId::Graph(h)).deleted = true;
    }
    fn run_graph(&mut self, h: GraphSearchId, run: GraphRun, sim_world: &mut crate::World) -> (bool, i64) {
        self.calls += 1;
        match run {
            GraphRun::Start(limit) => self.machine(SearchId::Graph(h)).max_revs = limit.into(),
            GraphRun::Complete => self.machine(SearchId::Graph(h)).rev_limit = -1,
            GraphRun::Resume => {}
        }
        let running = self.run(SearchId::Graph(h), Event::GraphRun, sim_world);
        (running, self.progress(SearchId::Graph(h)).0)
    }
    fn grow_graph_limit(&mut self, h: GraphSearchId, _sim_world: &mut crate::World) {
        self.calls += 1;
        let m = self.machine(SearchId::Graph(h));
        if (m.rev_limit as u32) < STEP_BUDGET as u32 {
            m.rev_limit += 1;
        }
    }
    fn reset_graph(&mut self, h: GraphSearchId, _sim_world: &mut crate::World) {
        self.calls += 1;
        self.reset(SearchId::Graph(h));
    }
    fn release_graph(&mut self, h: GraphSearchId, sim_world: &mut crate::World) {
        self.calls += 1;
        self.note(Event::GraphRelease, sim_world);
        self.reset(SearchId::Graph(h));
    }
    fn start_graph(
        &mut self,
        h: GraphSearchId,
        args: GraphStart,
        requested: i64,
        _sim_world: &mut crate::World,
    ) -> ([Tile; 2], crate::astar::graph_search::GraphBudget) {
        self.calls += 1;
        if !args.unlimited {
            self.machine(SearchId::Graph(h)).rev_limit = 0xf;
        }
        let limit =
            if requested > 0 { requested as i32 } else { crate::astar::path_splice::graph_revs(10, true, false) };
        (args.tiles, crate::astar::graph_search::GraphBudget::Fixed(limit))
    }
    fn apply_graph(&mut self, _: GraphSearchId, _: GraphTarget, sim_world: &mut crate::World) -> bool {
        self.calls += 1;
        self.note(Event::ApplyGraph, sim_world);
        false
    }
}

#[test]
fn offline_region_deadlines_follow_the_admitted_clock_only() {
    let mut world = crate::World::new();
    let mut staged = crate::World::new();
    for w in [&mut world, &mut staged] {
        w.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
            game_time: 42_000,
            ..w.saved_physics()
        });
    }
    staged.set_physics_rate(4, 1.5);
    world.set_standalone_rate(4, 1.5);
    let mut manager = PathManager::default();
    manager.set_region_updates(PathClock::read(&world), true, false);
    assert_eq!(manager.next_region_time, 57_000);
    world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
        game_time: 56_999,
        ..world.saved_physics()
    });
    assert!(Work::first(&manager, PathClock::read(&world).time).is_none());
    world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
        game_time: 57_000,
        ..world.saved_physics()
    });
    assert!(matches!(Work::first(&manager, PathClock::read(&world).time), Some(Work::Rebuild(57_000))));
    assert_eq!(PathClock::read(&staged).time, 0);
}
