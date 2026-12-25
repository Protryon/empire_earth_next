//! The path manager over a fake host: the queues, the pools, the budgets, the cancels, the saved game's layouts.

#[path = "pm_tests/calls.rs"]
mod calls;
#[path = "pm_tests/cancels.rs"]
mod cancels;
#[path = "pm_tests/fake.rs"]
mod fake;
#[path = "pm_tests/regions.rs"]
mod regions;
#[path = "pm_tests/restores.rs"]
mod restores;
#[path = "pm_tests/tile_runs.rs"]
mod tile_runs;

use super::*;
use crate::astar::kinds::MachineType;
use crate::ids::{MapHandle, PathRequestId, UnitHandle};
use crate::unit_ids::EEUnitGoalKind;
use crate::world::game_hooks::{GameWorld, TestOwner};
use std::collections::HashMap;
use std::sync::Mutex;

use tile_runs::movement_grid;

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
            player: crate::ids::PlayerId::new(2).unwrap().into(),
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
    m.pending.push(Pending { unit: SavedUnitId::new(4), tile: (1, 1) });
    m.pending.push(Pending { unit: SavedUnitId::new(5), tile: (2, 2) });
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
    installed
        .stage_walkers((4..=7).map(|unit| Pending { unit: SavedUnitId::new(unit), tile: (unit as i32, 1) }))
        .unwrap();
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
        player: crate::ids::PlayerId::new(2).unwrap().into(),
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
                        player: crate::ids::PlayerId::new(1).unwrap().into(),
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

#[test]
fn stale_pending_capture_keeps_the_original_queue_before_discarding_it() {
    use crate::app::capture::{record_bytes, tests::recorded_on};
    let owner = install_for_test();
    let store: &dyn GameWorld = owner.as_ref();
    for unit in [7, 9] {
        assert_eq!(
            store.update(|sim_world| call(
                store,
                PathCall::AddPending(Pending { unit: SavedUnitId::new(unit), tile: (1, 2) }),
                sim_world
            )),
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
                        player: crate::ids::PlayerId::new(1).unwrap().into(),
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
    assert_eq!(owner.inspect(|world| crate::astar::pm_host::saved_unit(world, SavedUnitId::new(7))), None);
    let seed = owner.inspect(|world| world.gameplay_seed());
    assert!(services
        .begin_unit_path(PathWalker::Saved(SavedUnitId::new(7)), PathOrigin::Pending { to: (2, 3) }, sim_world)
        .is_none());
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
    assert!(matches!(bound.search, UnitSearch::Graph { player: crate::ids::PlayerId::GAIA, count: 1 }));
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
