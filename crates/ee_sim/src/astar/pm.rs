//! The path manager (`EEPathManager`, EEPathManager.cpp), whole but for the bounded searches: the searches in
//! progress (the nodes, `mPaths` and `mAutoPaths`), the spare machines, the units waiting for the map (`mPending`),
//! the counters, the request record (`pm_record.rs`), and every decision over them as the C++ bodies in their order:
//!
//! - the queues: `Update`, `UpdateAutoPaths`, `UpdatePaths` (with the prunes of the record), `CancelPaths`,
//!   `CancelAutoPaths`, `CancelAutoPathRequest`, `CancelAutoPath`, `CompletePath`, `CompleteAutoPath`,
//!   `HasAutoPath`, `IsPathDone`, `GetPathGoal`, `FindPath(unit)`, `FreePaths`, `FreeMachines`, `Reset`, `Clear`;
//! - the machines' pools: `NewPathMachine`, `NewGraphMachine`, `ReleasePathMachine`, `ReleaseGraphMachine`;
//! - the requests: `RequestPath`, `RequestGroupPath`, `StartGraphPath`, `RequestUnitPath`, `FinishGraphPath`,
//!   `SetGraphRevs`, `SetPathRevs`, `RequestPendingPaths`, `SetRegionUpdates`, `UpdateRegions`;
//! - the saved game's parts (save 0.256, 0.276, 0.277, 0.278; their layouts unchanged): `SaveRunningState`,
//!   `LoadRunningState`, `SaveSearches`, `LoadSearches`, `SaveGraphSearches`, `LoadGraphSearches` and the loaded
//!   game's first tick (the searches back in their queues), a request's record;
//! - the dump of EE-SIM (`DumpSim`'s lines but the bounded machine's).
//!
//! Tile and graph searches live in the world. The manager owns the queues and
//! calls typed search and unit methods through `PathHost`. Nodes store unit IDs
//! so a referenced unit can still be resolved while its search is pending.
//!
//! The nodes are a slab with the queues of their indices, so a call back into the manager while a node is out of
//! its queue's front (the original's hazard) sees what the C++ saw. `long` is the Windows build's `i32`, the game
//! time `unsigned long` (`u32`). No random draw, no float but the host's.

use super::search_pool::{GraphSearchId, TileSearchId};
use crate::astar::kinds::MachineType;
use crate::astar::request;
use crate::ids::{MapHandle, PathRequestId, UnitHandle};
use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::{Arc, Weak};

use ee_base::fs::{FsFile, FsWrite, GameFile};

use crate::astar::pm_record::PathRecord;

/// `EEUnitHandle::kNone`: no unit.
pub const EE_PATH_NO_UNIT: u32 = 0xffff_ffff;
/// The spare machines kept (`ReleasePathMachine`, `ReleaseGraphMachine`).
const SPARE_PATH_MACHINES: usize = 0x23;
const SPARE_GRAPH_MACHINES: usize = 0x19;
/// A search's first step budget per pass, and the one it grows to (`UpdatePaths`).
const STEP_LIMIT: i64 = 0xf;
pub(super) const STEP_BUDGET: i64 = 0x20;

use crate::astar::graph_search::{GraphClaim, GraphRun, GraphSpec, GraphStart, GraphTarget};
use crate::astar::path_search::{TileClaim, TileSpec, TileStart};
/// Time-related values sampled at one boundary. Refresh after callbacks
/// that can advance or change the simulation.
#[derive(Clone, Copy, Debug, Default)]
pub struct PathClock {
    pub time: u32,
    pub loading: bool,
    pub speed: f32,
}

impl PathClock {
    pub(super) fn read(world: &crate::World) -> Self {
        if let Some(w) = crate::world::WorldView::from_world(world) {
            return Self { time: w.game_time() as u32, speed: w.game_speed(), loading: w.loading_saved_game() };
        }
        world.standalone_time_and_speed().map_or_else(Self::default, |(time, speed)| Self {
            time,
            speed,
            loading: false,
        })
    }
}

/// The search map and the two endpoint tiles in that map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endpoints {
    pub map: Option<MapHandle>,
    pub tiles: [(i32, i32); 2],
}

/// Outcome of the optional graph pass before a unit tile search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphAttempt {
    Skipped,
    Started,
    Failed,
}

pub struct TileRequest {
    pub waypoint_count: usize,
    /// Available even when the unit is omitted from path history.
    pub walker: Option<u32>,
    pub to: (i32, i32),
    pub kind: MachineType,
    /// Accepted request's unit id and time, sampled before cancellation.
    pub history: Option<(u32, u32)>,
}

/// Saved requests name the walker in the player bucket. A live route can
/// retain a different generation with the same unit number.
#[derive(Clone, Copy)]
pub enum PathWalker {
    Handle(Option<UnitHandle>),
    Saved(u32),
}

/// Pending requests recover their origin and graph policy after dropping the old path.
#[derive(Clone, Copy, Debug)]
pub enum PathOrigin {
    Pending {
        to: (i32, i32),
    },
    AutoWaypoint,
    /// Keep the map and clamped tiles chosen before the graph callback.
    AfterGraph {
        endpoints: Endpoints,
        attempt: GraphAttempt,
    },
    Explicit {
        from: (i32, i32),
        to: (i32, i32),
        graph: bool,
    },
}

struct PathOptions {
    unlimited: bool,
    revs: i64,
    modifier: Option<super::modifier_obj::GraphPlanner>,
    arg8: bool,
}

impl PathOptions {
    const RESUME: Self = Self { unlimited: false, revs: -1, modifier: None, arg8: false };
}

pub struct UnitStart {
    pub unit: Option<UnitHandle>,
    pub from: (i32, i32),
    pub raw_to: (i32, i32),
    pub endpoints: Endpoints,
    pub search: UnitSearch,
}

pub enum UnitSearch {
    Tile(TileRequest),
    Graph { player: i32, count: i32 },
}

/// Missing bindings leave the spare pool untouched (no machine).
/// Invalid storage returns an unbound machine for normal retirement.
/// A failed graph restore still needs its walker to request again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClaimedSearch<Id> {
    pub unit: Option<UnitHandle>,
    pub machine: Option<Id>,
    pub ready: bool,
    /// The node holder was retained with the machine. None keeps the
    /// ordinary release path for a slot with a still-live walker.
    pub bound_unit: Option<u32>,
}

/// Identity of the world that owns a host's search machines and requests.
/// Implementations retain the same owner across reentrant callbacks.
pub trait SearchSession {
    fn session(&self) -> &dyn crate::world::game_hooks::GameWorld;
}
pub trait PathHost:
    SearchSession
    + crate::astar::path_search::TileMachines
    + crate::astar::graph_search::GraphMachines
    + crate::astar::path_search::Bounded
    + crate::astar::pm_host::PathUnits
{
    #[cfg(test)]
    fn uses_fixture_units(&self) -> bool {
        false
    }
}

/// `EEPathManagerNode`: a search in progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Node {
    pub l04: i32,
    pub tile: (i32, i32),
    /// an `EEPathMachine` (`EEAIAStarMachineBase*`)
    pub path_machine: Option<TileSearchId>,
    pub graph_machine: Option<GraphSearchId>,
    /// referenced
    pub request: Option<PathRequestId>,
    /// referenced; [`EE_PATH_NO_UNIT`] for none
    pub unit: u32,
    /// The handle of a referenced walker that has no ID yet: a trained unit asks for its first path before
    /// its player registers it ([`Installed::name_walker`]).
    pub(super) unnamed: Option<UnitHandle>,
    pub l20: i32,
    pub l24: i32,
    pub l28: i32,
    pub l2c: i32,
    pub passes: i32,
    pub l34: i32,
}

impl Node {
    fn reset_search(&mut self) {
        *self = Self {
            l04: self.l04,
            l34: self.l34,
            request: self.request,
            unit: self.unit,
            unnamed: self.unnamed,
            ..Default::default()
        };
    }

    fn search(&self, queue: Queue) -> Option<SearchId> {
        match queue {
            Queue::Tile => self.path_machine.map(SearchId::Tile),
            Queue::Graph => self.graph_machine.map(SearchId::Graph),
        }
    }

    fn graph_target(&self) -> GraphTarget {
        GraphTarget { unit: self.unnamed, request: self.request }
    }

    /// Hold `unit`, by its handle as long as it has no ID.
    fn attach(&mut self, unit: Option<UnitHandle>, id: u32) {
        self.unit = id;
        self.unnamed = unit.filter(|_| id == EE_PATH_NO_UNIT);
    }

    /// The walker this node stops holding: its ID and, without one, its handle.
    fn detach(&mut self) -> Option<(u32, Option<UnitHandle>)> {
        let held = (std::mem::replace(&mut self.unit, EE_PATH_NO_UNIT), self.unnamed.take());
        (held != (EE_PATH_NO_UNIT, None)).then_some(held)
    }
}

/// `EEPathManagerPending`: a unit asking its path again when the map is there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pending {
    pub unit: u32,
    pub x: i32,
    pub y: i32,
}

/// A queued search as the capture and the dumps see it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EePathQueued {
    /// 0 `mPaths`, 1 `mAutoPaths`
    pub queue: u32,
    pub unit: u32,
    pub x: i32,
    pub y: i32,
    pub passes: i32,
    pub machine: Option<SearchId>,
    pub request: Option<PathRequestId>,
}

/// The manager.
#[derive(Debug, Default)]
pub struct PathManager {
    /// Only the installation keeps its generation alive. Replay managers have none.
    pub(super) installation: Option<Weak<()>>,
    pool: u64,
    nodes: Vec<Node>,
    /// Nested cancellation unlinks these nodes immediately. Their callers
    /// still own the machines until the host finishes using them.
    active: Vec<(u64, u32)>,
    free: Vec<u32>,
    pub paths: VecDeque<u32>,
    pub auto_paths: VecDeque<u32>,
    spare_paths: VecDeque<TileSearchId>,
    spare_graphs: VecDeque<GraphSearchId>,
    pub pending: Vec<Pending>,
    pub record: PathRecord,
    pub lcc: i32,
    pub next_request_id: i32,
    pub next_region_time: u32,
    pub updating_regions: bool,
    loaded_running: Option<RunningState>,
    loaded_searches: Vec<SavedSearch>,
    loaded_graphs: Vec<SavedGraph>,
}

/// A search of either kind. Each kind has its own pool, queue and spares.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SearchId {
    Tile(TileSearchId),
    Graph(GraphSearchId),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Queue {
    Tile,
    Graph,
}

/// A zero return from release_holder leaves the last holder in place.
/// The detached machine's existing release driver will run the destructor.
pub(super) fn release_machine_holder(world: &mut crate::World, walker: UnitHandle) -> bool {
    let Some(id) = world.units().id_of_handle(walker) else { return true };
    world.units_mut().release_holder(id) != Some(0)
}

enum MachineEnd {
    Release,
    Discard,
    FinishRequest(Option<PathRequestId>),
}

enum ReleasedSearch {
    Tile(TileSearchId, Box<super::path_search::PathSearch>),
    Graph(GraphSearchId, Box<super::graph_search::GraphSearch>),
}

enum Retirement {
    Machine(crate::units::FinalRelease, ReleasedSearch),
    Node(u32, crate::units::FinalRelease),
}

fn finish_walker(last: crate::units::FinalRelease, host: &mut dyn PathHost, sim_world: &mut crate::World) {
    #[cfg(not(test))]
    last.finish(host.session(), sim_world);
    #[cfg(test)]
    {
        let _ = last;
        host.session().observe_phase(sim_world);
    }
}

impl Queue {
    fn room(self, manager: &PathManager) -> bool {
        match self {
            Self::Tile => manager.spare_paths.len() < SPARE_PATH_MACHINES,
            Self::Graph => manager.spare_graphs.len() < SPARE_GRAPH_MACHINES,
        }
    }

    fn entries(self, manager: &mut PathManager) -> &mut VecDeque<u32> {
        match self {
            Self::Tile => &mut manager.paths,
            Self::Graph => &mut manager.auto_paths,
        }
    }
}

impl SearchId {
    fn queue(self) -> Queue {
        match self {
            Self::Tile(_) => Queue::Tile,
            Self::Graph(_) => Queue::Graph,
        }
    }

    fn cache(self, manager: &mut PathManager) {
        match self {
            Self::Tile(id) => manager.spare_paths.push_back(id),
            Self::Graph(id) => manager.spare_graphs.push_back(id),
        }
    }

    fn release(self, host: &mut dyn PathHost, keep: bool, sim_world: &mut crate::World) {
        match self {
            Self::Tile(id) => host.release_tile(id, keep, sim_world),
            Self::Graph(id) if keep => host.release_graph(id, sim_world),
            Self::Graph(id) => host.delete_graph(id, sim_world),
        }
    }

    fn delete(self, host: &mut dyn PathHost, sim_world: &mut crate::World) {
        match self {
            Self::Tile(id) => host.delete_tile(id, sim_world),
            Self::Graph(id) => host.delete_graph(id, sim_world),
        }
    }
}

/// One detached machine action. The host never needs a reference to a
/// manager or node, even for a forced completion or restored graph.
#[derive(Clone, Copy)]
struct Expansion {
    search: SearchId,
    node: u32,
    pool: u64,
    complete: bool,
}

impl Expansion {
    fn prepare(m: &PathManager, queue: Queue, node: u32, complete: bool) -> Option<Self> {
        if m.retired() || m.active.contains(&(m.pool, node)) {
            return None;
        }
        Some(Self { search: m.node(node).search(queue)?, node, pool: m.pool, complete })
    }

    fn advance(self, world: &mut crate::World) -> Option<(bool, i64)> {
        match self.search {
            SearchId::Graph(id) => super::graph_search::GraphSearch::resume_queued(world, id, self.complete),
            SearchId::Tile(id) => super::path_search::PathSearch::resume_queued(world, id, self.complete),
        }
    }

    fn run(self, host: &mut dyn PathHost, sim_world: &mut crate::World) -> (bool, i64) {
        match self.search {
            SearchId::Tile(id) => host.run_tile(id, self.complete, sim_world),
            SearchId::Graph(id) => {
                host.run_graph(id, if self.complete { GraphRun::Complete } else { GraphRun::Resume }, sim_world)
            }
        }
    }

    fn queued(self, m: &mut PathManager) -> bool {
        !m.retired() && m.pool == self.pool && self.search.queue().entries(m).contains(&self.node)
    }

    /// A capture can cancel the search, clear its pool or replace the
    /// installation. Never grow the limit of a newly queued machine.
    fn grow_after_run(self, world: &mut crate::World, manager: &mut PathManager) {
        if !self.queued(manager) {
            return;
        }
        if manager.node(self.node).search(self.search.queue()) != Some(self.search) {
            return;
        }
        match self.search {
            SearchId::Graph(id) => {
                if let Some(search) = world.graph_searches.get_mut(id) {
                    search.grow_limit();
                }
            }
            SearchId::Tile(id) => world.tile_searches.grow_limit(id),
        }
    }

    /// Reset unlinked the machine but could not destroy it during its run.
    /// A replacement installation has a different arena, possibly with the
    /// very same numeric handle. Never release into that arena.
    fn invalidated(self, m: &mut PathManager, host: &mut dyn PathHost, sim_world: &mut crate::World) -> bool {
        if m.retired() {
            return true;
        }
        if m.pool == self.pool {
            return false;
        }
        m.retire_machine(host, MachineEnd::Discard, self.search, None, sim_world);
        true
    }

    fn resume(self, m: &mut PathManager, host: &mut dyn PathHost, running: bool, sim_world: &mut crate::World) -> bool {
        if self.invalidated(m, host, sim_world) {
            return false;
        }
        let n = self.node;
        if !self.complete {
            let node = m.node_mut(n);
            node.passes = node.passes.wrapping_add(1);
        }
        let rotate = running && !self.complete;
        #[cfg(test)]
        if rotate && host.uses_fixture_units() && self.queued(m) {
            match self.search {
                SearchId::Tile(id) => host.grow_tile_limit(id, sim_world),
                SearchId::Graph(id) => host.grow_graph_limit(id, sim_world),
            }
        }
        let mut end = MachineEnd::Release;
        if !rotate && self.queued(m) {
            if let SearchId::Graph(machine) = self.search {
                let target = m.node(n).graph_target();
                let (retirement, unit) = m.finish_graph(host, machine, target, m.node(n).unit, sim_world);
                end = retirement;
                if unit.is_some() && self.queued(m) {
                    m.resume_unit_path(host, PathWalker::Handle(unit), PathOrigin::AutoWaypoint, sim_world);
                }
            } else {
                m.finish_path(host, n, sim_world);
                if self.complete && self.queued(m) {
                    m.cancel_node_auto_path(host, n, sim_world);
                }
            }
            if self.invalidated(m, host, sim_world) {
                return false;
            }
        }
        let entries = self.search.queue().entries(m);
        if let Some(index) = entries.iter().position(|&id| id == n) {
            entries.remove(index);
            if rotate {
                entries.push_back(n);
                return true;
            }
        }
        m.recycle(host, self.search.queue(), end, n, sim_world);
        false
    }
}

/// A pass spends one budget even if it switches from uninterrupted
/// expansion to a writer or delivery. The last search may overshoot.
#[derive(Default)]
struct QueuePass {
    spent: i64,
    delivery: Option<Expansion>,
}

impl QueuePass {
    fn next(&self, queue: Queue, m: &mut PathManager) -> Option<Expansion> {
        if self.spent >= STEP_BUDGET {
            return None;
        }
        let node = *queue.entries(m).front()?;
        Expansion::prepare(m, queue, node, false)
    }

    /// No output or user code can run here. When a writer is active,
    /// leave its machine untouched for expansion with published queues.
    fn advance(&mut self, queue: Queue, world: &mut crate::World, m: &mut PathManager) -> bool {
        while let Some(action) = self.next(queue, m) {
            let Some((running, steps)) = action.advance(world) else { return false };
            self.spent = self.spent.wrapping_add(steps);
            if !running {
                if queue == Queue::Graph && m.finish_queued_request(world, action) {
                    continue;
                }
                self.delivery = Some(action);
                return false;
            }
            let node = m.node_mut(action.node);
            node.passes = node.passes.wrapping_add(1);
            queue.entries(m).rotate_left(1);
        }
        true
    }

    fn run(self, queue: Queue, m: &mut PathManager, host: &mut dyn PathHost, sim_world: &mut crate::World) -> bool {
        let mut pass = self;
        if let Some(action) = pass.delivery.take() {
            // Apply even if this search crossed the budget. Keep the node
            // pinned until all synchronous callbacks have returned.
            m.active.push((action.pool, action.node));
            let guard = ActiveSearch(m);
            action.resume(guard.0, host, false, sim_world);
            if guard.0.pool != action.pool || guard.0.retired() {
                return false;
            }
        }
        while let Some(action) = pass.next(queue, m) {
            let (steps, _) = m.expand(host, action, sim_world);
            pass.spent = pass.spent.wrapping_add(steps);
            if m.pool != action.pool || m.retired() {
                return false;
            }
        }
        !m.retired()
    }
}

/// Pop the active node even if the detached machine unwinds.
struct ActiveSearch<'a>(&'a mut PathManager);
impl Drop for ActiveSearch<'_> {
    fn drop(&mut self) {
        self.0.active.pop();
    }
}

impl PathManager {
    pub fn node(&self, n: u32) -> &Node {
        &self.nodes[n as usize]
    }

    fn node_mut(&mut self, n: u32) -> &mut Node {
        &mut self.nodes[n as usize]
    }

    /// Resolve the unit and acquire any queue references only if this
    /// manager survived the preceding release. Keep the queues detached.
    pub(super) fn path_unit_id(
        &mut self,
        host: &mut dyn PathHost,
        unit: Option<UnitHandle>,
        binding: Option<request::NodeRequests>,
        sim_world: &mut crate::World,
    ) -> u32 {
        if unit.is_none() && binding.is_none() {
            return EE_PATH_NO_UNIT;
        }
        #[cfg(test)]
        if host.uses_fixture_units() {
            return host.path_unit_id(unit, binding, sim_world);
        }
        let generation = self.installation.clone();
        let mut saved = Weak::new();
        let destination = Destination::callback(generation.as_ref(), &mut saved);
        let mut result = None;
        self.publish(
            host.session(),
            destination,
            |world, _| {
                result = Some(super::pm_host::bind_unit(world, unit, binding));
                None::<()>
            },
            sim_world,
        );
        let Some((id, missing)) = result else {
            return EE_PATH_NO_UNIT;
        };
        missing.emit();
        id
    }

    /// Graph completion can reenter. Admit the next tile request only
    /// against the generation that still owns this queue.
    pub(super) fn begin_unit_path(
        &mut self,
        host: &mut dyn PathHost,
        walker: PathWalker,
        origin: PathOrigin,
        sim_world: &mut crate::World,
    ) -> Option<UnitStart> {
        #[cfg(test)]
        if host.uses_fixture_units() {
            return host.begin_unit_path(walker, origin, sim_world);
        }
        let generation = self.installation.clone();
        let mut saved = Weak::new();
        let destination = Destination::callback(generation.as_ref(), &mut saved);
        let mut admitted = None;
        self.publish(
            host.session(),
            destination,
            |world, _| {
                admitted = UnitStart::admit(world, walker, origin);
                None::<()>
            },
            sim_world,
        );
        let (start, missing) = admitted?;
        missing.emit();
        Some(start)
    }

    /// Whether node `n` holds `unit` (whose id is `id`): `(*it)->mUnit == inUnit`.
    fn holds(&self, n: u32, unit: Option<UnitHandle>, id: u32) -> bool {
        let node = self.node(n);
        node.unit == id && (id != EE_PATH_NO_UNIT || unit == node.unnamed)
    }

    fn live_generation(&self, _host: &dyn PathHost) -> Option<Weak<()>> {
        #[cfg(test)]
        if _host.uses_fixture_units() {
            return None;
        }
        self.installation.clone()
    }

    fn release_unit(&mut self, host: &mut dyn PathHost, n: u32, sim_world: &mut crate::World) {
        let Some((id, unnamed)) = self.node_mut(n).detach() else { return };
        #[cfg(test)]
        if host.uses_fixture_units() {
            if let Some(unit) = unnamed.or_else(|| host.held_unit(id)) {
                host.unit_reference(unit, false, sim_world);
            }
            return;
        }
        // The last reference alone can require a destructor. Resolve even
        // a deferred walker in the edit that releases the node's holder.
        let generation = self.installation.clone();
        let mut saved = Weak::new();
        let destination = Destination::callback(generation.as_ref(), &mut saved);
        let release = self.publish(
            host.session(),
            destination,
            |world, _| {
                let unit = super::pm_host::resolve_walker(world, id, unnamed);
                crate::units::FinalRelease::take(world, unit)
            },
            sim_world,
        );
        if let Some(last) = release {
            match generation {
                Some(generation) => self.resume_after(
                    host,
                    generation,
                    saved,
                    |host, sim_world| finish_walker(last, host, sim_world),
                    sim_world,
                ),
                None => finish_walker(last, host, sim_world),
            }
        }
    }

    /// Tile delivery can change the registry. Resolve the retained walker
    /// after returning, and match its current ID against the live queue.
    fn cancel_node_auto_path(&mut self, host: &mut dyn PathHost, node: u32, sim_world: &mut crate::World) {
        let held = self.node(node).unit;
        if held == EE_PATH_NO_UNIT {
            return self.cancel_auto_paths(host, self.node(node).unnamed, sim_world);
        }
        #[cfg(test)]
        if host.uses_fixture_units() {
            let unit = host.held_unit(held);
            return self.cancel_auto_paths(host, unit, sim_world);
        }
        if self.auto_paths.is_empty() {
            return;
        }
        let generation = self.installation.clone();
        let mut saved = Weak::new();
        let destination = Destination::callback(generation.as_ref(), &mut saved);
        let mut index = None;
        let mut missing = super::pm_host::MissingUnit::default();
        self.publish(
            host.session(),
            destination,
            |world, manager| {
                let unit = super::pm_host::resolve(world, held);
                let id = super::pm_host::unit_id_in(world, unit);
                if id == EE_PATH_NO_UNIT {
                    missing = super::pm_host::MissingUnit::record(world, unit);
                }
                index = manager.find_in(&manager.auto_paths, unit, id);
                None::<()>
            },
            sim_world,
        );
        missing.emit();
        if let Some(index) = index {
            self.dequeue(host, Queue::Graph, index, sim_world);
        }
    }

    fn take_node(&mut self) -> u32 {
        match self.free.pop() {
            Some(n) => n,
            None => {
                self.nodes.push(Node { unit: EE_PATH_NO_UNIT, ..Node::default() });
                (self.nodes.len() - 1) as u32
            }
        }
    }

    /// Reuse a node, keeping mL04/mL34. The old unit's destructor can reenter.
    /// Only then retire the previous request and retain the new one together.
    fn new_node(
        &mut self,
        host: &mut dyn PathHost,
        request: Option<PathRequestId>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> u32 {
        let n = self.take_node();
        self.release_unit(host, n, sim_world);
        let previous = self.node(n).request;
        if previous.is_some() || request.is_some() || unit.is_some() {
            let binding = request::NodeRequests { previous, next: request };
            let id = self.path_unit_id(host, unit, Some(binding), sim_world);
            let node = self.node_mut(n);
            node.attach(unit, id);
            node.request = request;
        }
        self.node_mut(n).reset_search();
        n
    }

    /// `ReleaseNode`: its unit released, back to the pool (its request stays until the node's reuse).
    fn release_node(&mut self, host: &mut dyn PathHost, n: u32, sim_world: &mut crate::World) {
        let pool = self.pool;
        self.release_unit(host, n, sim_world);
        if self.pool == pool && !self.retired() {
            self.free.push(n);
        }
    }

    /// Release the original spares before walking the nodes. Any machines
    /// cached by a reentrant destructor belong to the next pool.
    fn retire_spares(&mut self, world: &mut crate::World) {
        for h in self.spare_paths.drain(..).rev() {
            world.tile_searches.retire_spare(h);
        }
        for h in self.spare_graphs.drain(..).rev() {
            if let Some((_, machine)) = world.graph_searches.take(h) {
                debug_assert_eq!(machine.goal().unit, None);
            }
        }
    }

    /// `mNodePool.Release()`: each walker precedes its own request. Keep
    /// that request visible through a final release, then resume backwards
    /// only if the callback left both the installation and pool intact.
    fn free_nodes(&mut self, host: &mut dyn PathHost, sim_world: &mut crate::World) {
        #[cfg(test)]
        if self.live_generation(host).is_none() {
            self.free_fixture_nodes(host, sim_world);
            return;
        }
        let pool = self.pool;
        let mut end = self
            .nodes
            .iter()
            .rposition(|node| node.unit != EE_PATH_NO_UNIT || node.unnamed.is_some() || node.request.is_some())
            .map_or(0, |i| i + 1);
        let mut spares = !self.spare_paths.is_empty() || !self.spare_graphs.is_empty();
        while spares || end != 0 {
            let generation = self.installation.clone().expect("installed path manager");
            let mut saved = Weak::new();
            let destination = Destination::Callback { generation: &generation, saved: &mut saved };
            let release = self.publish(
                host.session(),
                destination,
                |world, manager| {
                    if std::mem::take(&mut spares) {
                        manager.retire_spares(world);
                    }
                    while end != 0 {
                        let node = &mut manager.nodes[end - 1];
                        if let Some((id, unnamed)) = node.detach() {
                            let unit = super::pm_host::resolve_walker(world, id, unnamed);
                            if let Some(last) = crate::units::FinalRelease::take(world, unit) {
                                return Some(last);
                            }
                        }
                        request::release_in(world, node.request.take());
                        end -= 1;
                    }
                    None
                },
                sim_world,
            );
            let Some(last) = release else { break };
            self.resume_after(
                host,
                generation,
                saved,
                |host, sim_world| finish_walker(last, host, sim_world),
                sim_world,
            );
            if self.pool != pool || self.retired() {
                return;
            }
        }
        self.pool = self.pool.wrapping_add(1);
        self.nodes.clear();
        self.free.clear();
    }

    // ---- the machines' pools

    /// Reuse the newest compatible graph storage. The graph pool discards
    /// stale counts while it owns the same borrow as allocation.
    fn new_graph_machine(
        &mut self,
        host: &mut dyn PathHost,
        spec: GraphSpec,
        sim_world: &mut crate::World,
    ) -> GraphSearchId {
        host.claim_graph(&mut self.spare_graphs, GraphClaim::Fresh(spec), sim_world)
            .machine
            .expect("a new graph search")
    }

    /// Only the newest tile machine is considered, even when its map changed.
    fn new_path_machine(
        &mut self,
        host: &mut dyn PathHost,
        kind: MachineType,
        map: Option<MapHandle>,
        sim_world: &mut crate::World,
    ) -> TileSearchId {
        host.claim_tile(&mut self.spare_paths, TileClaim::Fresh(TileSpec { map, kind }), sim_world)
            .machine
            .expect("a new tile search")
    }

    fn retire_in(
        &mut self,
        world: &mut crate::World,
        end: MachineEnd,
        search: SearchId,
        node: Option<u32>,
        keep: bool,
    ) -> Option<Retirement> {
        let last = match search {
            SearchId::Tile(id) => super::path_search::Searches::retire(world, id, keep)
                .map(|(last, search)| Retirement::Machine(last, ReleasedSearch::Tile(id, search))),
            SearchId::Graph(id) => {
                if let MachineEnd::FinishRequest(request) = end {
                    super::graph_search::GraphSearch::finish_request(world, id, request);
                }
                super::graph_search::GraphSearch::retire(world, id, keep)
                    .map(|(last, search)| Retirement::Machine(last, ReleasedSearch::Graph(id, search)))
            }
        };
        if last.is_some() {
            return last;
        }
        if keep {
            search.cache(self);
        }
        let n = node?;
        if let Some((id, unnamed)) = self.node_mut(n).detach() {
            let unit = super::pm_host::resolve_walker(world, id, unnamed);
            if let Some(last) = crate::units::FinalRelease::take(world, unit) {
                return Some(Retirement::Node(n, last));
            }
        }
        self.free.push(n);
        None
    }

    /// A machine and its node usually retain the same walker. Release
    /// those holders in order, making the spare visible before a possible
    /// node destructor. The request remains attached until node reuse.
    fn retire_machine(
        &mut self,
        host: &mut dyn PathHost,
        end: MachineEnd,
        search: SearchId,
        node: Option<u32>,
        sim_world: &mut crate::World,
    ) {
        let pool = self.pool;
        // An invalidated search belongs to the previous pool. Even free
        // space in the current pool cannot make it a compatible spare.
        let discard = matches!(end, MachineEnd::Discard);
        let keep = !discard && search.queue().room(self);
        if let Some(generation) = self.live_generation(host) {
            let mut saved = Weak::new();
            let destination = Destination::Callback { generation: &generation, saved: &mut saved };
            let pending = self.publish(
                host.session(),
                destination,
                |world, manager| manager.retire_in(world, end, search, node, keep),
                sim_world,
            );
            match pending {
                None => return,
                Some(Retirement::Node(n, last)) => {
                    self.resume_after(
                        host,
                        generation,
                        saved,
                        |host, sim_world| finish_walker(last, host, sim_world),
                        sim_world,
                    );
                    if self.pool == pool && !self.retired() {
                        self.free.push(n);
                    }
                    return;
                }
                Some(Retirement::Machine(last, search)) => {
                    let result = catch_unwind(AssertUnwindSafe(|| finish_walker(last, host, sim_world)));
                    let after = (result.is_ok() && keep).then_some(AfterCallback::Spare { pool, search });
                    self.reclaim(host, generation, saved, after, sim_world);
                    resumed(result);
                }
            }
        } else {
            // A standalone manager outside an installation has no queues
            // to publish. Test hosts can still simulate nested callbacks.
            self.during_callback(
                host,
                |host, sim_world| {
                    if discard {
                        search.delete(host, sim_world);
                    } else {
                        search.release(host, keep, sim_world);
                    }
                },
                sim_world,
            );
            if discard || self.retired() {
                return;
            }
            if keep && self.pool == pool {
                search.cache(self);
            } else if keep || search.queue() == Queue::Tile {
                // Release already cleared the walker, even on a reset.
                search.delete(host, sim_world);
            }
        }
        if let Some(n) = node {
            if self.pool == pool && !self.retired() {
                self.release_node(host, n, sim_world);
            }
        }
    }

    /// Detach before invoking release callbacks: a nested cancellation
    /// must never find this node again, or remove its successor.
    fn dequeue(&mut self, host: &mut dyn PathHost, queue: Queue, index: usize, sim_world: &mut crate::World) {
        let n = queue.entries(self).remove(index).unwrap();
        if !self.active.contains(&(self.pool, n)) {
            self.recycle(host, queue, MachineEnd::Release, n, sim_world);
        }
    }

    fn recycle(
        &mut self,
        host: &mut dyn PathHost,
        queue: Queue,
        end: MachineEnd,
        n: u32,
        sim_world: &mut crate::World,
    ) {
        let search = self.node(n).search(queue).expect("a queued node has a search");
        self.retire_machine(host, end, search, Some(n), sim_world);
    }

    /// `FreePaths`
    pub fn free_paths(&mut self, host: &mut dyn PathHost, sim_world: &mut crate::World) {
        for queue in [Queue::Tile, Queue::Graph] {
            while !queue.entries(self).is_empty() {
                self.dequeue(host, queue, 0, sim_world);
            }
        }
    }

    // ---- the queries

    fn find_in(&self, queue: &VecDeque<u32>, unit: Option<UnitHandle>, id: u32) -> Option<usize> {
        queue.iter().position(|&n| self.holds(n, unit, id))
    }

    /// `HasAutoPath`
    fn has_auto_path(&self, unit: Option<UnitHandle>, id: u32) -> bool {
        if self.auto_paths.is_empty() {
            return false;
        }
        self.find_in(&self.auto_paths, unit, id).is_some()
    }

    /// `IsPathDone`
    fn is_path_done(&self, unit: Option<UnitHandle>, id: u32) -> bool {
        if self.paths.is_empty() || unit.is_none() {
            return true;
        }
        self.find_in(&self.paths, unit, id).is_none()
    }

    /// `GetPathGoal`: the goal tile of the unit's queued tile search (the C++ answered false and the tile with one
    /// queued, else true).
    fn path_goal(&self, unit: Option<UnitHandle>, id: u32) -> Option<(i32, i32)> {
        if self.paths.is_empty() || unit.is_none() {
            return None;
        }
        self.find_in(&self.paths, unit, id).map(|i| self.node(self.paths[i]).tile)
    }

    /// `FindPath(EEComplexUnit*)`: the unit's queued tile search.
    fn find_path(
        &mut self,
        host: &mut dyn PathHost,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<u32> {
        if self.paths.is_empty() || unit.is_none() {
            return None;
        }
        let id = self.path_unit_id(host, unit, None, sim_world);
        self.find_in(&self.paths, unit, id).map(|i| self.paths[i])
    }

    /// The queued searches, `mPaths` then `mAutoPaths`.
    pub fn queued(&self) -> Vec<EePathQueued> {
        let mut out = Vec::new();
        for (queue, kind, list) in [(0u32, Queue::Tile, &self.paths), (1, Queue::Graph, &self.auto_paths)] {
            for &n in list {
                let node = self.node(n);
                out.push(EePathQueued {
                    queue,
                    unit: node.unit,
                    x: node.tile.0,
                    y: node.tile.1,
                    passes: node.passes,
                    machine: node.search(kind),
                    request: node.request,
                });
            }
        }
        out
    }

    // ---- the cancels

    /// `CancelAutoPaths`
    pub fn cancel_auto_paths(
        &mut self,
        host: &mut dyn PathHost,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        if self.auto_paths.is_empty() {
            return;
        }
        let id = self.path_unit_id(host, unit, None, sim_world);
        if let Some(i) = self.find_in(&self.auto_paths, unit, id) {
            self.dequeue(host, Queue::Graph, i, sim_world);
        }
    }

    /// `CancelAutoPathRequest`
    pub fn cancel_auto_path_request(
        &mut self,
        host: &mut dyn PathHost,
        request: PathRequestId,
        sim_world: &mut crate::World,
    ) {
        if self.auto_paths.is_empty() {
            return;
        }
        if let Some(i) = self.auto_paths.iter().position(|&n| self.node(n).request == Some(request)) {
            self.dequeue(host, Queue::Graph, i, sim_world);
        }
    }

    /// `CancelPaths`
    pub fn cancel_paths(
        &mut self,
        host: &mut dyn PathHost,
        unit: Option<UnitHandle>,
        auto_paths: bool,
        sim_world: &mut crate::World,
    ) {
        if auto_paths {
            self.cancel_auto_paths(host, unit, sim_world);
        }
        self.cancel_tile(host, unit, None, sim_world);
    }

    fn cancel_tile(
        &mut self,
        host: &mut dyn PathHost,
        unit: Option<UnitHandle>,
        walker: Option<u32>,
        sim_world: &mut crate::World,
    ) -> bool {
        if self.paths.is_empty() {
            return false;
        }
        let id = walker.unwrap_or_else(|| self.path_unit_id(host, unit, None, sim_world));
        let Some(i) = self.find_in(&self.paths, unit, id) else { return false };
        self.dequeue(host, Queue::Tile, i, sim_world);
        true
    }

    /// `CancelAutoPath`: the unit's graph search finished at once, applied and dropped.
    fn cancel_auto_path(&mut self, host: &mut dyn PathHost, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        if self.auto_paths.is_empty() {
            return;
        }
        let id = self.path_unit_id(host, unit, None, sim_world);
        if let Some(i) = self.find_in(&self.auto_paths, unit, id) {
            self.complete_search(host, Queue::Graph, self.auto_paths[i], sim_world);
        }
    }

    /// `CompleteAutoPath`
    pub fn complete_auto_path(
        &mut self,
        host: &mut dyn PathHost,
        request: PathRequestId,
        sim_world: &mut crate::World,
    ) {
        if self.auto_paths.is_empty() {
            return;
        }
        if let Some(i) = self.auto_paths.iter().position(|&n| self.node(n).request == Some(request)) {
            self.complete_search(host, Queue::Graph, self.auto_paths[i], sim_world);
        }
    }

    /// `CompletePath`: the unit's graph search, then its tile search, finished at once.
    pub fn complete_path(&mut self, host: &mut dyn PathHost, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        if !self.auto_paths.is_empty() {
            let pool = self.pool;
            self.cancel_auto_path(host, unit, sim_world);
            if self.pool != pool || self.retired() {
                return;
            }
        }
        let Some(n) = self.find_path(host, unit, sim_world) else {
            return;
        };
        self.complete_search(host, Queue::Tile, n, sim_world);
    }

    // ---- the requests

    /// `FinishPath` on the node's machine and unit (pm_bounded.rs).
    fn finish_path(&mut self, host: &mut dyn PathHost, n: u32, sim_world: &mut crate::World) {
        use super::path_search::{TileResult, TileWalker};
        let machine = self.node(n).path_machine.expect("a started tile search");
        let Node { unit: id, unnamed, .. } = *self.node(n);
        let walker = if unnamed.is_some() { TileWalker::Short(unnamed) } else { TileWalker::Held(id) };
        let Some(generation) = self.live_generation(host) else {
            self.during_callback(
                host,
                |host, sim_world| super::pm_bounded::finish_path(host, machine, walker, sim_world),
                sim_world,
            );
            return;
        };
        let mut saved = Weak::new();
        let destination = Destination::Callback { generation: &generation, saved: &mut saved };
        // A missing walker consumes the path cursor without yielding the queues.
        // A failed search marks the path complete before any detour can reenter.
        if let Some(result) =
            self.publish(host.session(), destination, |world, _| TileResult::held(world, machine, walker), sim_world)
        {
            self.resume_after(
                host,
                generation,
                saved,
                |host, sim_world| super::pm_bounded::deliver(host, machine, result, sim_world),
                sim_world,
            );
        }
    }

    /// Only unit paths can insert goals and reenter. A group request can
    /// be completed in the same borrow that releases its search.
    fn finish_graph(
        &mut self,
        host: &mut dyn PathHost,
        machine: GraphSearchId,
        mut target: GraphTarget,
        held: u32,
        sim_world: &mut crate::World,
    ) -> (MachineEnd, Option<UnitHandle>) {
        let release = MachineEnd::Release;
        #[cfg(test)]
        if host.uses_fixture_units() {
            if held != EE_PATH_NO_UNIT {
                target.unit = host.held_unit(held);
            }
            self.during_callback(host, |host, sim_world| host.apply_graph(machine, target, sim_world), sim_world);
            return (release, target.unit);
        }
        let generation = self.installation.clone();
        if held == EE_PATH_NO_UNIT && target.unit.is_none() && generation.is_some() {
            return (MachineEnd::FinishRequest(target.request), None);
        }
        let mut saved = Weak::new();
        let destination = Destination::callback(generation.as_ref(), &mut saved);
        let delivery = self.publish(
            host.session(),
            destination,
            |world, _| {
                if held != EE_PATH_NO_UNIT {
                    target.unit = super::pm_host::resolve(world, held);
                }
                if target.unit.is_none() && generation.is_some() {
                    return None;
                }
                super::graph_search::GraphDelivery::prepare(world, machine, target)
            },
            sim_world,
        );
        if target.unit.is_none() && generation.is_some() {
            return (MachineEnd::FinishRequest(target.request), None);
        }
        if let Some((delivery, action)) = delivery {
            match generation {
                Some(generation) => self.resume_after(
                    host,
                    generation,
                    saved,
                    |host, sim_world| delivery.run(host.session(), action, sim_world),
                    sim_world,
                ),
                None => delivery.run(host.session(), action, sim_world),
            };
        }
        (release, target.unit)
    }

    /// The graph queue is already borrowed by a quiet pass. Even a group
    /// request can restore a separate goal walker, so check both holders
    /// before skipping the detached destructor path.
    fn finish_queued_request(&mut self, world: &mut crate::World, action: Expansion) -> bool {
        if !self.group_only(world, action.node) {
            return false;
        }
        let node = self.node_mut(action.node);
        if !action.complete {
            node.passes = node.passes.wrapping_add(1);
        }
        let end = MachineEnd::FinishRequest(node.request);
        // Forced completion and replay can select an interior node.
        let index = self.auto_paths.iter().position(|&n| n == action.node).expect("queued graph");
        self.auto_paths.remove(index);
        let pending = self.retire_in(world, end, action.search, Some(action.node), Queue::Graph.room(self));
        debug_assert!(pending.is_none());
        true
    }

    /// Cancellation precedes this edit and can change history, endpoints
    /// or the installation itself. Publish only for an actual trace.
    fn launch_graph(
        &mut self,
        host: &mut dyn PathHost,
        machine: GraphSearchId,
        start: GraphStart,
        revs: i64,
        sim_world: &mut crate::World,
    ) -> Option<((i32, i32), bool)> {
        use super::graph_search::{FirstRun, GraphSearch};
        #[cfg(test)]
        if host.uses_fixture_units() {
            let ([_, to], budget) = host.start_graph(machine, start, revs, sim_world);
            let limit = budget.limit(to, &self.record);
            let running = self
                .during_callback(
                    host,
                    |host, sim_world| host.run_graph(machine, GraphRun::Start(limit), sim_world),
                    sim_world,
                )
                .0;
            return Some((to, running));
        }
        let generation = self.installation.clone()?;
        let mut saved = Weak::new();
        let destination = Destination::Callback { generation: &generation, saved: &mut saved };
        let mut answer = None;
        let trace = self.publish(
            host.session(),
            destination,
            |world, m| {
                let FirstRun { to, running, trace } = GraphSearch::launch(world, machine, start, revs, &m.record)?;
                answer = Some((to, running));
                trace
            },
            sim_world,
        );
        if let Some(trace) = trace {
            let result = catch_unwind(AssertUnwindSafe(|| trace.emit(sim_world)));
            let (after, panic) = match result {
                Ok(search) => (Some(AfterCallback::Graph { machine, search }), None),
                Err(panic) => (None, Some(panic)),
            };
            self.reclaim(host, generation, saved, after, sim_world);
            if let Some(panic) = panic {
                resume_unwind(panic);
            }
        }
        if self.retired() {
            None
        } else {
            answer
        }
    }

    fn launch_short(
        &mut self,
        host: &mut dyn PathHost,
        request: super::path_search::ShortPath,
        sim_world: &mut crate::World,
    ) -> Option<(bool, (i32, i32))> {
        use super::path_search::ShortStep;
        use super::pm_bounded::try_short_path;
        let Some(generation) = self.live_generation(host) else {
            return self.during_callback(
                host,
                |host, sim_world| try_short_path(host, request, ShortStep::Start, None, sim_world),
                sim_world,
            );
        };
        let mut saved = Weak::new();
        let destination = Destination::Callback { generation: &generation, saved: &mut saved };
        // Publication moves the manager into the world until the callback returns.
        let pool = self.pool;
        let mut quiet = None;
        let step = self.publish(
            host.session(),
            destination,
            |world, _| match request.start(world) {
                ControlFlow::Break(result) => {
                    quiet = Some(result);
                    None
                }
                ControlFlow::Continue(step) => Some((step, world.tile_searches.short_lifetime())),
            },
            sim_world,
        );
        let Some((step, lifetime)) = step else { return quiet };
        let result = self.resume_after(
            host,
            generation.clone(),
            saved,
            |host, sim_world| try_short_path(host, request, step, Some((&generation, &lifetime)), sim_world),
            sim_world,
        );
        if self.retired() || self.pool != pool {
            None
        } else {
            result
        }
    }

    fn launch_tile(
        &mut self,
        host: &mut dyn PathHost,
        machine: TileSearchId,
        args: TileStart,
        sim_world: &mut crate::World,
    ) -> bool {
        let Some(generation) = self.live_generation(host) else {
            return self.during_callback(host, |host, sim_world| host.start_tile(machine, args, sim_world), sim_world);
        };
        let mut saved = Weak::new();
        let destination = Destination::Callback { generation: &generation, saved: &mut saved };
        let mut answer = None;
        let writer = self.publish(
            host.session(),
            destination,
            |world, _| {
                answer = args.run_quiet(world, machine);
                answer.is_none().then_some(())
            },
            sim_world,
        );
        if writer.is_some() {
            self.resume_after(
                host,
                generation,
                saved,
                |host, sim_world| host.start_tile(machine, args, sim_world),
                sim_world,
            )
        } else {
            answer.unwrap_or(false)
        }
    }

    /// `StartGraphPath`: queued while it runs (true), else applied and freed at once (false).
    fn start_graph_path(
        &mut self,
        host: &mut dyn PathHost,
        start: GraphStart,
        spec: GraphSpec,
        revs: i64,
        sim_world: &mut crate::World,
    ) -> bool {
        let GraphTarget { unit, request } = start.target;
        let machine = self.new_graph_machine(host, spec, sim_world);
        if unit.is_some() {
            self.cancel_auto_paths(host, unit, sim_world);
        }
        let Some((to, started)) = self.launch_graph(host, machine, start, revs, sim_world) else { return false };
        if started {
            let n = self.new_node(host, request, unit, sim_world);
            let node = self.node_mut(n);
            node.graph_machine = Some(machine);
            node.tile = to;
            node.passes = 1;
            self.auto_paths.push_back(n);
        } else {
            let (end, _) = self.finish_graph(host, machine, start.target, EE_PATH_NO_UNIT, sim_world);
            self.retire_machine(host, end, SearchId::Graph(machine), None, sim_world);
        }
        started
    }

    /// `RequestUnitPath`
    #[allow(clippy::too_many_arguments)]
    pub fn request_unit_path(
        &mut self,
        host: &mut dyn PathHost,
        unit: Option<UnitHandle>,
        from: (i32, i32),
        to: (i32, i32),
        unlimited: bool,
        revs: i64,
        use_graph: bool,
        modifier: Option<super::modifier_obj::GraphPlanner>,
        arg8: bool,
        sim_world: &mut crate::World,
    ) {
        if from.0 == -10000 || from.1 == -10000 {
            return;
        }
        let Some(input) = self.begin_unit_path(
            host,
            PathWalker::Handle(unit),
            PathOrigin::Explicit { from, to, graph: use_graph },
            sim_world,
        ) else {
            return;
        };
        self.start_unit_path(host, input, PathOptions { unlimited, revs, modifier, arg8 }, sim_world);
    }

    fn start_unit_path(
        &mut self,
        host: &mut dyn PathHost,
        input: UnitStart,
        options: PathOptions,
        sim_world: &mut crate::World,
    ) {
        let unit = input.unit;
        let PathOptions { unlimited, revs, modifier, arg8 } = options;
        let Endpoints { map, tiles: [mut from, to] } = input.endpoints;
        let (request, graph) = match input.search {
            UnitSearch::Tile(request) => (request, GraphAttempt::Skipped),
            UnitSearch::Graph { player, count } => {
                // The graph uses the raw start. Tile searches use the clamped start.
                let start = GraphStart {
                    target: GraphTarget { unit, request: None },
                    modifier,
                    tiles: [input.from, to],
                    player,
                    unlimited,
                };
                let started =
                    self.start_graph_path(host, start, GraphSpec { kind: MachineType::LAND, count }, -1, sim_world);
                let attempt = if started { GraphAttempt::Started } else { GraphAttempt::Failed };
                // Graph callbacks can replace both the unit's goal and its path.
                let origin = PathOrigin::AfterGraph { endpoints: input.endpoints, attempt };
                let Some(UnitStart { search: UnitSearch::Tile(request), .. }) =
                    self.begin_unit_path(host, PathWalker::Handle(unit), origin, sim_world)
                else {
                    return;
                };
                (request, attempt)
            }
        };
        let to = request.to;
        let kind = request.kind;
        if let Some((id, time)) = request.history {
            self.record.add_history(id as i32, input.raw_to.0, input.raw_to.1, time);
        }
        // Only a dequeue can release the walker and change the route since admission.
        let cancelled = self.cancel_tile(host, unit, request.walker, sim_world);
        if !unlimited
            && (!arg8
                || unit.is_none_or(|unit| {
                    if cancelled {
                        host.path_position(unit, None, sim_world).count < 7
                    } else {
                        request.waypoint_count < 7
                    }
                }))
        {
            let short = super::path_search::ShortPath {
                unit,
                spec: TileSpec { map, kind },
                tiles: [from, to],
                queued: self.paths.len() as i32,
            };
            let Some((false, reached)) = self.launch_short(host, short, sim_world) else { return };
            from = reached;
        }
        if graph != GraphAttempt::Started {
            let n = self.new_node(host, None, None, sim_world);
            let machine = self.new_path_machine(host, kind, map, sim_world);
            let limit = if unlimited { -1 } else { STEP_LIMIT };
            let max_revs = (revs > 0).then_some(revs as i32);
            // Machine allocation can reenter, so only now retain the walker.
            self.release_unit(host, n, sim_world);
            if unit.is_some() {
                let id = self.path_unit_id(host, unit, Some(request::NodeRequests::default()), sim_world);
                self.node_mut(n).attach(unit, id);
            }
            let node = self.node_mut(n);
            node.path_machine = Some(machine);
            node.tile = to;
            // The initial search has not joined the queue yet. A nested
            // reset may reuse its node while a trace or path is delivered.
            let Some(start) = Expansion::prepare(self, Queue::Tile, n, false) else { return };
            let args = TileStart { unit, tiles: [from, to], limit: limit as i32, max_revs };
            let running = self.launch_tile(host, machine, args, sim_world);
            if start.invalidated(self, host, sim_world) {
                return;
            }
            if running {
                self.node_mut(n).passes = 1;
                self.paths.push_back(n);
            } else {
                self.finish_path(host, n, sim_world);
                if !start.invalidated(self, host, sim_world) {
                    // Retirement already resets the machine before caching it.
                    self.retire_machine(host, MachineEnd::Release, start.search, Some(n), sim_world);
                }
            }
        }
    }

    /// `RequestPendingPath`: one unit's path asked again.
    pub fn request_pending_path(
        &mut self,
        host: &mut dyn PathHost,
        unit: Option<UnitHandle>,
        tile: (i32, i32),
        sim_world: &mut crate::World,
    ) {
        self.resume_unit_path(host, PathWalker::Handle(unit), PathOrigin::Pending { to: tile }, sim_world);
    }

    fn resume_unit_path(
        &mut self,
        host: &mut dyn PathHost,
        walker: PathWalker,
        origin: PathOrigin,
        sim_world: &mut crate::World,
    ) {
        let Some(input) = self.begin_unit_path(host, walker, origin, sim_world) else { return };
        self.start_unit_path(host, input, PathOptions::RESUME, sim_world);
    }

    /// `RequestPendingPaths`: last first, then none is pending.
    pub fn request_pending_paths(&mut self, host: &mut dyn PathHost, sim_world: &mut crate::World) {
        self.resume_pending(host, self.pending.len(), sim_world);
    }

    fn resume_pending(&mut self, host: &mut dyn PathHost, remaining: usize, sim_world: &mut crate::World) {
        for i in (0..remaining).rev() {
            let p = self.pending[i];
            self.resume_unit_path(host, PathWalker::Saved(p.unit), PathOrigin::Pending { to: (p.x, p.y) }, sim_world);
        }
        self.pending.clear();
    }

    // ---- the updates

    fn retired(&self) -> bool {
        self.installation.as_ref().is_some_and(|w| w.strong_count() == 0)
    }

    /// Keep a cancelled node pinned through application. The only action
    /// needed on unwind is local stack cleanup, after the callback has returned the queues.
    fn expand(&mut self, host: &mut dyn PathHost, action: Expansion, sim_world: &mut crate::World) -> (i64, bool) {
        self.active.push((action.pool, action.node));
        let guard = ActiveSearch(self);
        let (running, steps) = if let Some(generation) = guard.0.installation.clone() {
            let mut saved = Weak::new();
            let destination = Destination::Callback { generation: &generation, saved: &mut saved };
            // The scheduling borrow ended at an earlier delivery, or a
            // caller requested this one search out of order. Continue
            // quietly unless setup or a writer needs the live queues.
            let mut quiet = None;
            let publish = guard.0.publish(
                host.session(),
                destination,
                |world, m| {
                    #[cfg(test)]
                    if host.uses_fixture_units() {
                        return Some(());
                    }
                    let Some((running, steps)) = action.advance(world) else { return Some(()) };
                    let finished = (!running || action.complete)
                        && action.search.queue() == Queue::Graph
                        && m.finish_queued_request(world, action);
                    quiet = Some((running, steps, finished));
                    None
                },
                sim_world,
            );
            if let Some((running, steps, finished)) = quiet {
                if finished {
                    return (steps, false);
                }
                (running, steps)
            } else if publish.is_some() {
                let result = catch_unwind(AssertUnwindSafe(|| action.run(host, sim_world)));
                let growth = (!action.complete && matches!(result, Ok((true, _)))).then_some(action);
                #[cfg(test)]
                let growth = growth.filter(|_| !host.uses_fixture_units());
                guard.0.reclaim(host, generation, saved, growth.map(AfterCallback::Grow), sim_world);
                resumed(result)
            } else {
                return (0, false);
            }
        } else {
            action.run(host, sim_world)
        };
        let rotated = action.resume(guard.0, host, running, sim_world);
        (steps, rotated)
    }

    fn complete_search(&mut self, host: &mut dyn PathHost, queue: Queue, node: u32, sim_world: &mut crate::World) {
        if let Some(action) = Expansion::prepare(self, queue, node, true) {
            self.expand(host, action, sim_world);
        }
    }

    /// `SetRegionUpdates`
    fn set_region_updates(&mut self, clock: PathClock, on: bool, now: bool) {
        if self.updating_regions == on {
            return;
        }
        if on {
            let delay = if now { 1 } else { ee_base::math::um::lrintf(clock.speed * 10000.0) as u32 };
            self.next_region_time = clock.time.wrapping_add(delay);
        }
        self.updating_regions = on;
    }

    /// The bounded walker goes first. Its destructor may modify either
    /// queue, so only start draining paths after the callback has returned.
    fn retire_searches(&mut self, host: &mut dyn PathHost, sim_world: &mut crate::World) {
        if let Some(generation) = self.live_generation(host) {
            let mut saved = Weak::new();
            let destination = Destination::Callback { generation: &generation, saved: &mut saved };
            let pending = self.publish(
                host.session(),
                destination,
                |world, _| super::path_search::Searches::retire_bounded(world),
                sim_world,
            );
            if let Some((last, machine)) = pending {
                self.resume_after(
                    host,
                    generation,
                    saved,
                    |host, sim_world| {
                        finish_walker(last, host, sim_world);
                        drop(machine);
                    },
                    sim_world,
                );
            }
        } else {
            host.free_bounded(sim_world);
        }
        if !self.retired() {
            self.free_paths(host, sim_world);
        }
    }

    /// `Reset`
    fn reset(&mut self, host: &mut dyn PathHost, sim_world: &mut crate::World) {
        self.retire_searches(host, sim_world);
        self.record = PathRecord::default();
        self.free_nodes(host, sim_world);
        self.lcc = 0;
        self.next_request_id = 0;
        self.updating_regions = false;
        self.next_region_time = 0;
    }

    /// `Clear` (keeps the prune timers)
    fn clear(&mut self, host: &mut dyn PathHost, sim_world: &mut crate::World) {
        self.retire_searches(host, sim_world);
        let (h, r) = (self.record.next_history_prune, self.record.next_region_prune);
        self.record = PathRecord { next_history_prune: h, next_region_prune: r, ..PathRecord::default() };
        self.free_nodes(host, sim_world);
        // Each search releases its own node pool.
    }

    /// `DumpSim`'s lines but the bounded machine's (EE-SIM, TEST ONLY).
    pub fn dump(&self, world: &crate::World) -> String {
        use std::fmt::Write;
        let mut s = String::new();
        for (name, list, queue) in
            [("PATHS", &self.paths, Queue::Tile), ("\nAUTOPATHS", &self.auto_paths, Queue::Graph)]
        {
            let _ = write!(s, "{} {}:", name, list.len());
            for &n in list {
                let node = *self.node(n);
                let unit = if super::pm_host::resolve(world, node.unit).is_some() { node.unit } else { 0 };
                let (steps, found) = match node.search(queue) {
                    None => (-1, false),
                    Some(SearchId::Graph(id)) => {
                        let info = super::graph_search::graph_info_in(world, id);
                        (info.steps, info.found)
                    }
                    Some(SearchId::Tile(id)) => {
                        let info = super::path_search::tile_info_in(world, id, false);
                        (info.steps, info.found)
                    }
                };
                let found = i32::from(found);
                let _ = write!(s, " u{}@{},{}/p{}/s{}/f{}", unit, node.tile.0, node.tile.1, node.passes, steps, found);
            }
        }
        let _ = write!(s, "\nPENDING {}:", self.pending.len());
        for p in &self.pending {
            let _ = write!(s, " u{}@{},{}", p.unit, p.x, p.y);
        }
        let _ = writeln!(
            s,
            "\nPATHMANAGER history={} regions={} prunehistory={} pruneregions={} nextrequest={} nextregion={} updating={}",
            self.record.history.len(),
            self.record.regions.len(),
            self.record.next_history_prune,
            self.record.next_region_prune,
            self.next_request_id,
            self.next_region_time,
            self.updating_regions as i32
        );
        s
    }
}

#[path = "pm_land.rs"]
pub mod land;

// ---- the saved game

/// One typed value of the file (the layouts below are these in order).
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    U32(u32),
    I32(i32),
    U16(u16),
    Bool(bool),
    F32(f32),
    Bytes(Vec<u8>),
}

/// A typed writer (the saved game's file, or a test's list).
pub trait FileOut {
    fn put(&mut self, item: Item);
}

impl FileOut for Vec<Item> {
    fn put(&mut self, item: Item) {
        self.push(item);
    }
}

/// A typed reader: `Err(code)` for the file's error.
pub trait FileIn {
    fn u32(&mut self) -> Result<u32, i32>;
    fn i32(&mut self) -> Result<i32, i32>;
    fn u16(&mut self) -> Result<u16, i32>;
    fn bool(&mut self) -> Result<bool, i32>;
    fn f32(&mut self) -> Result<f32, i32>;
    fn bytes(&mut self, len: usize) -> Result<Vec<u8>, i32>;
}

/// A saved game's file: each typed value as the bytes of its C++ type (the memory and disk
/// files' typed calls write `sizeof(T)` bytes of the value, as these do); a read answers the file's status.
pub struct CFile<'f>(pub &'f mut GameFile);

impl CFile<'_> {
    fn get<const N: usize>(&mut self) -> Result<[u8; N], i32> {
        let mut b = [0u8; N];
        FsFile::read_bytes(self.0, &mut b).map(|_| b).map_err(|e| e.code())
    }
}

impl FileOut for CFile<'_> {
    fn put(&mut self, item: Item) {
        let _ = match item {
            Item::U32(v) => self.0.write_u32(v),
            Item::I32(v) => self.0.write_u32(v as u32),
            Item::U16(v) => self.0.write_bytes(&v.to_le_bytes()).map(drop),
            Item::Bool(v) => self.0.write_bytes(&[u8::from(v)]).map(drop),
            Item::F32(v) => self.0.write_u32(v.to_bits()),
            Item::Bytes(b) => self.0.write_bytes(&b).map(drop),
        };
    }
}

impl FileIn for CFile<'_> {
    fn u32(&mut self) -> Result<u32, i32> {
        self.0.read_u32().map_err(|e| e.code())
    }
    fn i32(&mut self) -> Result<i32, i32> {
        self.u32().map(|v| v as i32)
    }
    fn u16(&mut self) -> Result<u16, i32> {
        self.get::<2>().map(u16::from_le_bytes)
    }
    fn bool(&mut self) -> Result<bool, i32> {
        self.get::<1>().map(|b| b[0] != 0)
    }
    fn f32(&mut self) -> Result<f32, i32> {
        self.u32().map(f32::from_bits)
    }
    fn bytes(&mut self, len: usize) -> Result<Vec<u8>, i32> {
        super::cm_file::read_sized(self.0, len).map_err(|e| e.code())?.ok_or(1)
    }
}

/// A list of items read back (the tests).
impl FileIn for VecDeque<Item> {
    fn u32(&mut self) -> Result<u32, i32> {
        match self.pop_front() {
            Some(Item::U32(v)) => Ok(v),
            _ => Err(-1),
        }
    }
    fn i32(&mut self) -> Result<i32, i32> {
        match self.pop_front() {
            Some(Item::I32(v)) => Ok(v),
            _ => Err(-1),
        }
    }
    fn u16(&mut self) -> Result<u16, i32> {
        match self.pop_front() {
            Some(Item::U16(v)) => Ok(v),
            _ => Err(-1),
        }
    }
    fn bool(&mut self) -> Result<bool, i32> {
        match self.pop_front() {
            Some(Item::Bool(v)) => Ok(v),
            _ => Err(-1),
        }
    }
    fn f32(&mut self) -> Result<f32, i32> {
        match self.pop_front() {
            Some(Item::F32(v)) => Ok(v),
            _ => Err(-1),
        }
    }
    fn bytes(&mut self, len: usize) -> Result<Vec<u8>, i32> {
        match self.pop_front() {
            Some(Item::Bytes(v)) if v.len() == len => Ok(v),
            _ => Err(-1),
        }
    }
}

fn put_points(w: &mut dyn FileOut, points: &[[i32; 2]]) {
    w.put(Item::U32(points.len() as u32));
    for p in points {
        w.put(Item::I32(p[0]));
        w.put(Item::I32(p[1]));
    }
}

fn get_points(r: &mut dyn FileIn) -> Result<Vec<[i32; 2]>, i32> {
    let count = r.u32()?;
    let mut out = Vec::new();
    for _ in 0..count {
        out.push([r.i32()?, r.i32()?]);
    }
    Ok(out)
}

fn put_bytes(w: &mut dyn FileOut, bytes: &[u8]) {
    w.put(Item::U32(bytes.len() as u32));
    if !bytes.is_empty() {
        w.put(Item::Bytes(bytes.to_vec()));
    }
}

fn get_bytes(r: &mut dyn FileIn) -> Result<Vec<u8>, i32> {
    let len = r.u32()? as usize;
    if len == 0 {
        Ok(Vec::new())
    } else {
        r.bytes(len)
    }
}

/// The running state of `SaveRunningState`: the record, then `mLCC`, `mNextRequestID`, `mNextRegionTime`,
/// `mIsUpdatingRegions`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunningState {
    pub record: PathRecord,
    pub lcc: i32,
    pub next_request_id: i32,
    pub next_region_time: u32,
    pub updating_regions: bool,
}

impl RunningState {
    pub fn write(&self, w: &mut dyn FileOut) {
        for v in self.record.save_words() {
            w.put(Item::U32(v));
        }
        w.put(Item::I32(self.lcc));
        w.put(Item::I32(self.next_request_id));
        w.put(Item::U32(self.next_region_time));
        w.put(Item::Bool(self.updating_regions));
    }

    pub fn read(r: &mut dyn FileIn) -> Result<RunningState, i32> {
        // (a failed read inside the record is the original's kErrorBeyondEnd, whatever the file said)
        let record = PathRecord::load_words(|| r.u32().ok()).ok_or(EE_PATH_ERROR_BEYOND_END)?;
        Ok(RunningState {
            record,
            lcc: r.i32()?,
            next_request_id: r.i32()?,
            next_region_time: r.u32()?,
            updating_regions: r.bool()?,
        })
    }
}

/// `kErrorBeyondEnd`, `LoadRunningState`'s answer for a short record.
pub const EE_PATH_ERROR_BEYOND_END: i32 = 0xa;

/// A path request as the saved game holds it (save 0.277, `EESaveAutoPathRequest`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EePathRequestRecord {
    pub from: [i32; 2],
    pub to: [i32; 2],
    pub player: i32,
    pub id: i32,
    pub length: i32,
    pub done: bool,
    pub flags_player: i32,
    pub flags: [bool; 17],
}

/// A request's record and its path.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RequestRecord {
    pub r: EePathRequestRecord,
    pub path: Vec<[i32; 2]>,
}

impl RequestRecord {
    pub fn write(&self, w: &mut dyn FileOut) {
        let r = &self.r;
        for v in [r.from[0], r.from[1], r.to[0], r.to[1], r.player, r.id, r.length] {
            w.put(Item::I32(v));
        }
        w.put(Item::Bool(r.done));
        w.put(Item::I32(r.flags_player));
        for f in r.flags {
            w.put(Item::Bool(f));
        }
        put_points(w, &self.path);
    }

    pub fn read(rd: &mut dyn FileIn) -> Result<RequestRecord, i32> {
        let mut r = EePathRequestRecord {
            from: [rd.i32()?, rd.i32()?],
            to: [rd.i32()?, rd.i32()?],
            player: rd.i32()?,
            id: rd.i32()?,
            length: rd.i32()?,
            done: rd.bool()?,
            flags_player: rd.i32()?,
            ..EePathRequestRecord::default()
        };
        for f in r.flags.iter_mut() {
            *f = rd.bool()?;
        }
        Ok(RequestRecord { r, path: get_points(rd)? })
    }
}

/// A tile search's machine and goal as the saved game holds them (save 0.276; the C++ fills and applies it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EePathSavedMachine {
    pub tile: [i32; 2],
    /// `kind`, `mRevs`, `mNumRuns`, `mSteps`, `mMapWidth`, `mMapHeight`, the storage's `mWidth`, `height`
    pub fields: [i32; 8],
    pub check_corners: bool,
    pub found: bool,
    pub start: [i32; 2],
    pub goal: [i32; 2],
    pub rev_limit: i32,
    pub max_revs: i32,
    /// `mSearchFailed`, `mB29`, `mAcceptNearest`, `mB2B`, `mB2C`, `mTookNearest`
    pub flags: [bool; 6],
    /// `mBounds24`, `mGoalBounds`, `mStartBounds`: bottom, left, right, top
    pub bounds: [[i32; 4]; 3],
    pub destination: [i32; 2],
    pub l64: i32,
    pub offset: [f32; 2],
    pub continent: u16,
    pub bounded: bool,
    pub avoid_units: bool,
}

/// The lists a saved search carries beside its record (the C++ fills them through `ee_path_saved_*`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EePathSavedLists {
    pub blocked: Vec<[i32; 2]>,
    pub unit_tiles: Vec<[i32; 2]>,
    pub storage: Vec<u8>,
}

/// A unit's tile search as saved (`SaveSearches`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedSearch {
    pub unit: u32,
    pub tile: [i32; 2],
    /// `mPasses`, `mL04`, `l20`, `l24`, `l28`, `l2c`
    pub node: [i32; 6],
    pub m: EePathSavedMachine,
    pub lists: EePathSavedLists,
}

impl SavedSearch {
    pub(super) fn from_node(node: &Node) -> Self {
        Self {
            unit: node.unit,
            tile: [node.tile.0, node.tile.1],
            node: [node.passes, node.l04, node.l20, node.l24, node.l28, node.l2c],
            ..Self::default()
        }
    }

    pub fn write(&self, w: &mut dyn FileOut) {
        let m = &self.m;
        w.put(Item::U32(self.unit));
        w.put(Item::I32(self.tile[0]));
        w.put(Item::I32(self.tile[1]));
        for v in self.node {
            w.put(Item::I32(v));
        }
        w.put(Item::I32(m.tile[0]));
        w.put(Item::I32(m.tile[1]));
        for v in m.fields {
            w.put(Item::I32(v));
        }
        w.put(Item::Bool(m.check_corners));
        w.put(Item::Bool(m.found));
        for v in [m.start[0], m.start[1], m.goal[0], m.goal[1], m.rev_limit, m.max_revs] {
            w.put(Item::I32(v));
        }
        for f in m.flags {
            w.put(Item::Bool(f));
        }
        put_points(w, &self.lists.blocked);
        put_points(w, &self.lists.unit_tiles);
        for b in m.bounds {
            for v in b {
                w.put(Item::I32(v));
            }
        }
        w.put(Item::I32(m.destination[0]));
        w.put(Item::I32(m.destination[1]));
        w.put(Item::I32(m.l64));
        w.put(Item::F32(m.offset[0]));
        w.put(Item::F32(m.offset[1]));
        w.put(Item::U16(m.continent));
        w.put(Item::Bool(m.bounded));
        w.put(Item::Bool(m.avoid_units));
        put_bytes(w, &self.lists.storage);
    }

    pub fn read(r: &mut dyn FileIn) -> Result<SavedSearch, i32> {
        let mut s = SavedSearch { unit: r.u32()?, tile: [r.i32()?, r.i32()?], ..SavedSearch::default() };
        for v in s.node.iter_mut() {
            *v = r.i32()?;
        }
        let m = &mut s.m;
        m.tile = [r.i32()?, r.i32()?];
        for v in m.fields.iter_mut() {
            *v = r.i32()?;
        }
        m.check_corners = r.bool()?;
        m.found = r.bool()?;
        m.start = [r.i32()?, r.i32()?];
        m.goal = [r.i32()?, r.i32()?];
        m.rev_limit = r.i32()?;
        m.max_revs = r.i32()?;
        for f in m.flags.iter_mut() {
            *f = r.bool()?;
        }
        s.lists.blocked = get_points(r)?;
        s.lists.unit_tiles = get_points(r)?;
        let m = &mut s.m;
        for b in m.bounds.iter_mut() {
            for v in b.iter_mut() {
                *v = r.i32()?;
            }
        }
        m.destination = [r.i32()?, r.i32()?];
        m.l64 = r.i32()?;
        m.offset = [r.f32()?, r.f32()?];
        m.continent = r.u16()?;
        m.bounded = r.bool()?;
        m.avoid_units = r.bool()?;
        s.lists.storage = get_bytes(r)?;
        Ok(s)
    }
}

/// The graph search's modifier kinds (`EEGraphModifierKind`; 3..8, the deleted sub groups' route planners, unused).
pub const EE_PATH_MODIFIER_NONE: i32 = 0;
pub const EE_PATH_MODIFIER_STORM_RAIN: i32 = 9;
pub const EE_PATH_MODIFIER_STORM_SNOW: i32 = 10;

/// A graph search's machine, goal and modifier as the saved game holds them (save 0.278).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EePathSavedGraph {
    /// `tile`'s x, y, `kind`, `mRevs`, `mNumRuns`, `mSteps`, `mSector`, `mNodeCount`, `count`
    pub machine: [i32; 9],
    pub found: bool,
    /// start x, y, goal x, y, `mPoint38`, `mPoint40`, `player_id`, `mRevLimit`, `mMaxRevs`, `mGoalSector`,
    /// `mStartSector`, `mL70`, the goal unit's id (-1 none), the from and to sub sectors (-1 none)
    pub goal: [i32; 17],
    /// `mSearchFailed`, `mB31`, `mAcceptNearest`, `mB33`, `mB34`, `mTookNearest`
    pub flags: [bool; 6],
    pub path_flags_player: i32,
    pub path_flags: [bool; 17],
    pub modifier: i32,
    pub weights: [f32; 15],
    pub modifier_player: u32,
    pub modifier_enemy: u32,
    pub continents: [u16; 2],
    pub any_continent: bool,
    pub avoid_friendly_blockers: bool,
    pub sub_group: bool,
}

impl EePathSavedGraph {
    fn has_influence(&self) -> bool {
        self.modifier != EE_PATH_MODIFIER_NONE
            && self.modifier != EE_PATH_MODIFIER_STORM_RAIN
            && self.modifier != EE_PATH_MODIFIER_STORM_SNOW
    }
}

/// A graph search as saved (`SaveGraphSearches`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedGraph {
    /// -1 none
    pub unit: i32,
    pub request: Option<RequestRecord>,
    /// `mL04`, tile x, y, `l20`, `l24`, `l28`, `l2c`, `mPasses`, `mL34`
    pub node: [i32; 9],
    pub g: EePathSavedGraph,
    pub storage: Vec<u8>,
}

impl SavedGraph {
    pub fn write(&self, w: &mut dyn FileOut) {
        let g = &self.g;
        w.put(Item::I32(self.unit));
        w.put(Item::Bool(self.request.is_some()));
        if let Some(r) = &self.request {
            r.write(w);
        }
        for v in self.node {
            w.put(Item::I32(v));
        }
        for v in g.machine {
            w.put(Item::I32(v));
        }
        w.put(Item::Bool(g.found));
        for v in g.goal {
            w.put(Item::I32(v));
        }
        for f in g.flags {
            w.put(Item::Bool(f));
        }
        w.put(Item::I32(g.path_flags_player));
        for f in g.path_flags {
            w.put(Item::Bool(f));
        }
        w.put(Item::I32(g.modifier));
        if g.has_influence() {
            for v in g.weights {
                w.put(Item::F32(v));
            }
            w.put(Item::U32(g.modifier_player));
            w.put(Item::U32(g.modifier_enemy));
            w.put(Item::U16(g.continents[0]));
            w.put(Item::U16(g.continents[1]));
            w.put(Item::Bool(g.any_continent));
            w.put(Item::Bool(g.avoid_friendly_blockers));
            w.put(Item::Bool(g.sub_group));
        }
        put_bytes(w, &self.storage);
    }

    /// The search read (the caller makes its request's object).
    pub fn read(r: &mut dyn FileIn) -> Result<SavedGraph, i32> {
        let unit = r.i32()?;
        let request = if r.bool()? { Some(RequestRecord::read(r)?) } else { None };
        let mut s = SavedGraph { unit, request, ..SavedGraph::default() };
        {
            for v in s.node.iter_mut() {
                *v = r.i32()?;
            }
            let g = &mut s.g;
            for v in g.machine.iter_mut() {
                *v = r.i32()?;
            }
            g.found = r.bool()?;
            for v in g.goal.iter_mut() {
                *v = r.i32()?;
            }
            for f in g.flags.iter_mut() {
                *f = r.bool()?;
            }
            g.path_flags_player = r.i32()?;
            for f in g.path_flags.iter_mut() {
                *f = r.bool()?;
            }
            g.modifier = r.i32()?;
            if g.has_influence() {
                for v in g.weights.iter_mut() {
                    *v = r.f32()?;
                }
                g.modifier_player = r.u32()?;
                g.modifier_enemy = r.u32()?;
                g.continents = [r.u16()?, r.u16()?];
                g.any_continent = r.bool()?;
                g.avoid_friendly_blockers = r.bool()?;
                g.sub_group = r.bool()?;
            }
            s.storage = get_bytes(r)?;
        }
        Ok(s)
    }
}

impl PathManager {
    /// `SaveRunningState`
    fn running_state(&self) -> RunningState {
        RunningState {
            record: self.record.clone(),
            lcc: self.lcc,
            next_request_id: self.next_request_id,
            next_region_time: self.next_region_time,
            updating_regions: self.updating_regions,
        }
    }

    pub fn save_running(&self, w: &mut dyn FileOut) {
        self.running_state().write(w);
    }

    /// The loaded running state put back (the first tick).
    pub fn apply_running(&mut self) {
        if let Some(s) = self.loaded_running.take() {
            self.record = s.record;
            self.lcc = s.lcc;
            self.next_request_id = s.next_request_id;
            self.next_region_time = s.next_region_time;
            self.updating_regions = s.updating_regions;
        }
    }

    /// The units the loaded searches hold ask no path again (their unit's load put them in `mPending`).
    fn drop_pending(&mut self, units: impl Iterator<Item = u32> + Clone) {
        for id in units {
            for p in (0..self.pending.len()).rev() {
                if self.pending[p].unit == id {
                    self.pending.remove(p);
                }
            }
        }
    }

    /// The queues are private until a callback runs. A free slot without
    /// a walker needs no destructor, so its old request can be exchanged
    /// at the end of a successful load. Failed loads leave the slot alone.
    fn saved_binding(&self, next: Option<PathRequestId>) -> Option<request::NodeRequests> {
        let previous = match self.free.last() {
            Some(&n) if self.node(n).unit != EE_PATH_NO_UNIT => return None,
            Some(&n) => self.node(n).request,
            None => None,
        };
        Some(request::NodeRequests { previous, next })
    }

    fn restored_node<Id>(
        &mut self,
        host: &mut dyn PathHost,
        request: Option<PathRequestId>,
        claim: ClaimedSearch<Id>,
        sim_world: &mut crate::World,
    ) -> u32 {
        let Some(id) = claim.bound_unit else {
            return self.new_node(host, request, claim.unit, sim_world);
        };
        let n = self.take_node();
        let node = self.node_mut(n);
        debug_assert_eq!(node.unit, EE_PATH_NO_UNIT);
        node.unit = id;
        node.request = request;
        node.reset_search();
        n
    }

    /// The loaded tile searches back at the queue's front (the loaded game's first tick).
    pub fn restore_searches(&mut self, host: &mut dyn PathHost, sim_world: &mut crate::World) {
        let searches = std::mem::take(&mut self.loaded_searches);
        let mut restored = Vec::new();
        for s in &searches {
            let source = TileClaim::Saved(s, self.saved_binding(None));
            let claim = host.claim_tile(&mut self.spare_paths, source, sim_world);
            if !claim.ready {
                if let Some(machine) = claim.machine {
                    self.retire_machine(host, MachineEnd::Release, SearchId::Tile(machine), None, sim_world);
                }
                continue;
            }
            let n = self.restored_node(host, None, claim, sim_world);
            let node = self.node_mut(n);
            node.path_machine = claim.machine;
            node.tile = (s.tile[0], s.tile[1]);
            [node.passes, node.l04, node.l20, node.l24, node.l28, node.l2c] = s.node;
            restored.push(n);
        }
        for n in restored.into_iter().rev() {
            self.paths.push_front(n);
        }
    }

    /// Consume owners in order until a final group release requires the
    /// live queues. The remaining waits are local to this restore, so
    /// registrations made during a destructor belong to the next tick.
    fn attach_paths(
        &mut self,
        host: &mut dyn PathHost,
        owners: impl Iterator<Item = request::Attach>,
        request: Option<PathRequestId>,
        sim_world: &mut crate::World,
    ) {
        #[cfg(test)]
        if self.installation.is_none() {
            for attach in owners {
                request::resolve(host.session(), attach, request, sim_world);
            }
            return;
        }
        let mut owners = owners.peekable();
        while owners.peek().is_some() {
            let generation = self.installation.clone().expect("installed restore");
            let mut saved = Weak::new();
            let destination = Destination::Callback { generation: &generation, saved: &mut saved };
            let pause = self.publish(
                host.session(),
                destination,
                |world, _| owners.find_map(|owner| owner.resolve_in(world, request)),
                sim_world,
            );
            let Some(pause) = pause else { return };
            self.resume_after(
                host,
                generation,
                saved,
                |host, sim_world| pause.run(host.session(), sim_world),
                sim_world,
            );
            if self.retired() {
                return;
            }
        }
    }

    /// The loaded game's first tick (after the owners' own fix-ups): each loaded graph search back at the queue's
    /// front, its request given to the owner that waited for it; the owners whose search could not be rebuilt ask
    /// again.
    fn resolve_graphs(&mut self, host: &mut dyn PathHost, batch: GraphRestore, sim_world: &mut crate::World) {
        let GraphRestore { searches, mut waiting } = batch;
        let mut restored = Vec::new();
        for (s, request) in searches {
            let request_id = if request.is_some() { s.request.as_ref().map_or(0, |r| r.r.id) } else { 0 };
            // A successful node can take the load's reference directly.
            // Only retain another when the waiter will receive the first.
            let waiting_id = i64::from(request_id);
            let shared = request.is_some() && waiting.contains_key(&waiting_id);
            let retain = request.filter(|_| shared);
            let source = GraphClaim::Saved(&s, self.saved_binding(retain));
            let claim = host.claim_graph(&mut self.spare_graphs, source, sim_world);
            let ClaimedSearch { unit, machine, ready: ok, .. } = claim;
            if ok {
                let n = self.restored_node(host, retain, claim, sim_world);
                let node = self.node_mut(n);
                node.request = request;
                node.graph_machine = machine;
                let v = s.node;
                node.l04 = v[0];
                node.tile = (v[1], v[2]);
                node.l20 = v[3];
                node.l24 = v[4];
                node.l28 = v[5];
                node.l2c = v[6];
                node.passes = v[7];
                node.l34 = v[8];
                restored.push(n);
            } else if let Some(machine) = machine {
                self.retire_machine(host, MachineEnd::Release, SearchId::Graph(machine), None, sim_world);
            }
            if unit.is_some() && !ok {
                // (as the load did before 0.278)
                self.request_pending_path(host, unit, (s.node[1], s.node[2]), sim_world);
            }
            // A retry can replace the arena and reuse this request handle.
            if self.retired() {
                return;
            }
            if !ok && request.is_some() {
                // Preserve the load's reference through the retry callback.
                request::dereference(host.session(), request, sim_world);
            } else if ok && shared {
                let attach = waiting.remove(&waiting_id).expect("waiting owner");
                self.attach_paths(host, std::iter::once(attach), request, sim_world);
                if self.retired() {
                    return;
                }
            }
        }
        for n in restored.into_iter().rev() {
            self.auto_paths.push_front(n);
        }
        self.attach_paths(host, waiting.into_values(), None, sim_world);
    }
}

// ---- the game's manager

/// Borrow the active session only while processing this operation.
pub struct PathServices<'a> {
    pub(super) owner: &'a dyn crate::world::game_hooks::GameWorld,
    pub(super) recording: Arc<crate::app::capture::Recording>,
}

impl SearchSession for PathServices<'_> {
    fn session(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.owner
    }
}
impl PathHost for PathServices<'_> {}

impl Endpoints {
    pub(super) fn on_map(map: &crate::world::Map, tiles: [(i32, i32); 2]) -> Self {
        Self { map: map.key(), tiles: tiles.map(|tile| crate::astar::pm_apply::clamp(map, tile)) }
    }

    pub(super) fn read(world: &crate::World, map: Option<MapHandle>, tiles: [(i32, i32); 2]) -> Self {
        use crate::units::rec::MapSource;
        let source = if map.is_none() { MapSource::Active(None) } else { MapSource::Installed(map) };
        source
            .select(world)
            .map(|selected| {
                if world.map().is_some_and(|active| std::ptr::eq(active, selected)) {
                    return Endpoints::on_map(selected, tiles);
                }
                // An inactive editor map uses terrain planes even when the
                // corresponding tile exists in the simulation grid.
                Endpoints {
                    map,
                    tiles: tiles.map(|tile| selected.terrain.closest_tile_to_point(super::pm_apply::tile_center(tile))),
                }
            })
            .unwrap_or_else(|| {
                assert_eq!(map, None, "path map does not belong to this session");
                Endpoints { map, tiles }
            })
    }
}
/// World owns both the queues and their availability. Only the operation
/// that started this phase holds a strong reservation. Dropping it cannot
/// touch World, including when a load or tick is abandoned inside an edit.
#[derive(Debug)]
pub(crate) struct Installed {
    generation: Arc<()>,
    reserved: Weak<()>,
    capture: Weak<()>,
    pub(super) captured: super::pm_capture::Captured,
    manager: Option<PathManager>,
    pub(super) terrain: Option<Arc<super::cm::EeAStarCmRecord>>,
    recording: Arc<crate::app::capture::Recording>,
}

impl Installed {
    pub(super) fn generation(&self) -> Weak<()> {
        Arc::downgrade(&self.generation)
    }

    /// A yielded operation keeps its PMRQ scope even while callbacks
    /// borrow the queues. Dropping it cannot affect a replacement manager.
    pub(super) fn begin_capture(&mut self) -> Option<(Arc<()>, Arc<crate::app::capture::Recording>)> {
        if !self.recording.active() || self.capture.strong_count() != 0 {
            return None;
        }
        let active = Arc::new(());
        self.capture = Arc::downgrade(&active);
        Some((active, self.recording.clone()))
    }

    pub(super) fn queues(&self) -> Option<&PathManager> {
        if self.reserved.strong_count() != 0 {
            return None;
        }
        self.manager.as_ref()
    }

    fn queues_mut(&mut self) -> Option<&mut PathManager> {
        if self.reserved.strong_count() != 0 {
            return None;
        }
        self.manager.as_mut()
    }

    /// The player registered `unit` as `id`: the searches it started before that deliver to it by ID from now on.
    pub(crate) fn name_walker(&mut self, unit: UnitHandle, id: u32) {
        if let Some(manager) = self.queues_mut() {
            for node in manager.nodes.iter_mut().filter(|node| node.unnamed == Some(unit)) {
                node.attach(Some(unit), id);
            }
        }
    }

    /// Unit files precede the global tile and graph sections. Keep their
    /// file order here so the normal search loaders can suppress retries.
    pub(crate) fn stage_walkers(&mut self, walkers: impl Iterator<Item = Pending>) -> Result<(), &'static str> {
        let manager = self.queues_mut().ok_or("native path queues unavailable")?;
        manager.pending.extend(walkers);
        Ok(())
    }

    pub(crate) fn has_pending_walkers(&self) -> Result<bool, &'static str> {
        Ok(!self.queues().ok_or("native path queues unavailable")?.pending.is_empty())
    }

    fn reserve(&mut self) -> Option<Running> {
        self.queues()?;
        let token = Arc::new(());
        self.reserved = Arc::downgrade(&token);
        Some(Running { token, generation: Arc::downgrade(&self.generation) })
    }

    /// Future group replies use the manager's next ID as their map key.
    /// Restored handles may be different, but they must never reuse an
    /// outstanding saved key.
    #[cfg(not(test))]
    pub(crate) fn request_cursor(&self) -> Option<i32> {
        Some(self.queues()?.next_request_id)
    }

    #[cfg(not(test))]
    pub(crate) fn restore_request_cursor(&mut self, next: i32) -> bool {
        let Some(manager) = self.queues_mut() else {
            return false;
        };
        if manager.next_request_id > next {
            return false;
        }
        manager.next_request_id = next;
        true
    }

    /// Queue order is part of the next update's shared expansion budget.
    pub(crate) fn checkpoint_graphs(
        &self,
        world: &crate::World,
        external: &[(u32, PathRequestId)],
        land_saved: bool,
    ) -> Option<Vec<Node>> {
        let m = self.queues()?;
        if !m.active.is_empty()
            || (!land_saved && (!m.paths.is_empty() || m.updating_regions))
            || !m.pending.is_empty()
            || m.loaded_running.is_some()
            || !m.loaded_graphs.is_empty()
            || !m.loaded_searches.is_empty()
        {
            return None;
        }
        // Recycled nodes retain a reference until reuse. A completed
        // result can therefore have one caller and one pool reference.
        for &(_, handle) in external {
            let held = m.nodes.iter().any(|node| node.request == Some(handle));
            if request::get_in(world, handle)?.references() != 1 + u32::from(held) {
                return None;
            }
        }
        m.auto_paths
            .iter()
            .map(|&n| {
                let node = *m.node(n);
                (node.unit == EE_PATH_NO_UNIT && node.unnamed.is_none() && node.request.is_some()).then_some(node)
            })
            .collect()
    }
}

/// Restore an unconsumed result without advancing any graph queue. Allocate
/// its new request ID and arena handle against the same installed manager.
pub(crate) fn restore_completed(
    owner: &crate::world::game_hooks::WorldStore,
    mut record: RequestRecord,
    sim_world: &mut crate::World,
) -> Option<PathRequestId> {
    let (_, _, handle) = prepare_path(
        owner,
        |world, manager, _| {
            record.r.id = manager.next_request_id;
            manager.next_request_id = manager.next_request_id.wrapping_add(1);
            request::from_record_in(world, record)
        },
        sim_world,
    )?
    .into_manager()?;
    Some(handle)
}

/// A group route has no walker to release. Keep its queue installed
/// through completion, cancellation and replay unless ASRN needs a writer.
impl PathManager {
    fn group_only(&self, world: &crate::World, node: u32) -> bool {
        let entry = self.node(node);
        entry.unit == EE_PATH_NO_UNIT
            && entry.unnamed.is_none()
            && entry
                .graph_machine
                .and_then(|id| world.graph_searches.get(id))
                .is_some_and(|search| search.goal().unit.is_none())
    }

    /// No part of the command is consumed on fallback. A pinned search
    /// owns its own retirement, so nested cancellation only unlinks it.
    fn settle_group(&mut self, world: &mut crate::World, request: PathRequestId, complete: bool) -> bool {
        let Some(index) = self.auto_paths.iter().position(|&n| self.node(n).request == Some(request)) else {
            return true;
        };
        let node = self.auto_paths[index];
        if self.active.contains(&(self.pool, node)) {
            if !complete {
                self.auto_paths.remove(index);
            }
            return true;
        }
        if !self.group_only(world, node) {
            return false;
        }
        if complete {
            let Some(action) = Expansion::prepare(self, Queue::Graph, node, true) else { return false };
            if action.advance(world).is_none() {
                return false;
            }
            return self.finish_queued_request(world, action);
        }
        let search = self.node(node).search(Queue::Graph).expect("a queued node has a search");
        self.auto_paths.remove(index);
        let pending = self.retire_in(world, MachineEnd::Release, search, Some(node), Queue::Graph.room(self));
        debug_assert!(pending.is_none());
        true
    }

    /// Resume only this saved route. Each pass grows its normal limit and
    /// moves it behind peers, without spending any other route's budget.
    fn replay_group(
        &mut self,
        world: &mut crate::World,
        request: PathRequestId,
        pending: Option<i32>,
    ) -> std::ops::ControlFlow<bool, u32> {
        use std::ops::ControlFlow::{Break, Continue};
        let Some(mut index) = self.auto_paths.iter().position(|&n| self.node(n).request == Some(request)) else {
            return Break(pending.is_none());
        };
        let n = self.auto_paths[index];
        while Some(self.node(n).passes) != pending {
            let Some(action) = Expansion::prepare(self, Queue::Graph, n, false) else { return Break(false) };
            if !self.group_only(world, n) {
                return Continue(n);
            }
            let Some((running, _)) = action.advance(world) else { return Continue(n) };
            if !running {
                let finished = self.finish_queued_request(world, action);
                debug_assert!(finished);
                return Break(pending.is_none());
            }
            let node = self.node_mut(n);
            node.passes = node.passes.wrapping_add(1);
            if index + 1 != self.auto_paths.len() {
                self.auto_paths.remove(index);
                index = self.auto_paths.len();
                self.auto_paths.push_back(n);
            }
        }
        Break(true)
    }
}

/// A completed request can still be waiting for the next weather sweep.
/// Retain the original reservation across any captured continuation.
pub(crate) fn replay_graph(
    owner: &crate::world::game_hooks::WorldStore,
    request: PathRequestId,
    pending: Option<i32>,
    sim_world: &mut crate::World,
) -> bool {
    use std::ops::ControlFlow::{Break, Continue};
    let (n, action) =
        match Detached::prepare(owner, Claim::New, |world, m| m.replay_group(world, request, pending), sim_world) {
            Some(Continue(next)) => next,
            Some(Break(done)) => return done,
            None => return false,
        };
    action
        .run(
            |m, host, sim_world| loop {
                let Some(action) = Expansion::prepare(m, Queue::Graph, n, false) else {
                    return false;
                };
                let (_, rotated) = m.expand(host, action, sim_world);
                if m.retired() || m.pool != action.pool {
                    return false;
                }
                if !rotated {
                    return pending.is_none();
                }
                if Some(m.node(n).passes) == pending {
                    return true;
                }
            },
            sim_world,
        )
        .unwrap_or(false)
}

/// Keep the existing queues when this world is already initialized.
pub fn install(world: &mut crate::World) {
    install_paths(world, None);
}

/// Install the path queues and the continent tables belonging to this map.
pub fn install_standalone(
    world: &mut crate::World,
    mut terrain: super::cm::EeAStarCmRecord,
) -> Arc<super::cm::EeAStarCmRecord> {
    assert!(world.path_manager.is_none(), "path manager already installed");
    let size = world.map().expect("standalone paths require an installed map").rts.size as u32;
    assert_eq!((terrain.width, terrain.height), (size, size));
    terrain.tables_mut().recording = Some(world.shared.recording.clone());
    let terrain = Arc::new(terrain);
    install_paths(world, Some(terrain.clone()));
    terrain
}

fn install_paths(world: &mut crate::World, terrain: Option<Arc<super::cm::EeAStarCmRecord>>) {
    world.path_manager.get_or_insert_with(|| {
        let generation = Arc::new(());
        Installed {
            terrain,
            recording: world.shared.recording.clone(),
            manager: Some(PathManager { installation: Some(Arc::downgrade(&generation)), ..Default::default() }),
            reserved: Weak::new(),
            capture: Weak::new(),
            captured: Default::default(),
            generation,
        }
    });
}

/// A reservation carries no simulation data. The manager remains installed
/// between a tick's phases, during deferred load fixups and through PMRQ IO.
#[derive(Clone)]
pub(super) struct Running {
    generation: Weak<()>,
    token: Arc<()>,
}

fn resumed<R>(result: std::thread::Result<R>) -> R {
    match result {
        Ok(r) => r,
        Err(panic) => resume_unwind(panic),
    }
}

impl Running {
    fn same_installation(&self, installed: &Installed) -> bool {
        self.generation.ptr_eq(&Arc::downgrade(&installed.generation))
    }

    fn owns(&self, installed: &Installed) -> bool {
        self.same_installation(installed) && installed.reserved.ptr_eq(&Arc::downgrade(&self.token))
    }

    /// Run the borrowed phase once. A completed operation or a panic
    /// returns the queues before the edit ends. Only a pending callback
    /// may carry them out, and only for the original installation.
    fn advance<B, C>(
        &self,
        world: &mut crate::World,
        body: impl FnOnce(&mut crate::World, &mut PathManager) -> ControlFlow<B, C>,
    ) -> Option<ControlFlow<B, (C, PathManager)>> {
        use ControlFlow::{Break, Continue};
        let installed = world.path_manager.as_mut().filter(|i| self.owns(i))?;
        let mut manager = installed.manager.take()?;
        let result = catch_unwind(AssertUnwindSafe(|| body(world, &mut manager)));
        let destination = world.path_manager.as_mut().filter(|i| self.owns(i));
        let answer = match result {
            Ok(Continue(next)) => return destination.map(|_| Continue((next, manager))),
            Ok(Break(value)) => Ok(value),
            Err(panic) => Err(panic),
        };
        if let Some(installed) = destination {
            debug_assert!(installed.manager.is_none());
            installed.manager = Some(manager);
        }
        Some(Break(resumed(answer)))
    }

    fn edit<T>(
        &self,
        world: &mut crate::World,
        body: impl FnOnce(&mut crate::World, &mut PathManager) -> T,
    ) -> Option<T> {
        self.advance(world, |world, m| ControlFlow::Break::<_, ()>(body(world, m)))?.break_value()
    }
}

enum AfterCallback {
    Grow(Expansion),
    Spare { pool: u64, search: ReleasedSearch },
    Graph { machine: GraphSearchId, search: Box<super::graph_search::GraphSearch> },
}

#[derive(Clone, Copy)]
enum Claim<'a> {
    New,
    Resume(&'a Running),
    Reclaim(&'a Running),
}

/// Only immediate actions take the queues past the opening edit. The tick
/// and the load queue hold reservations without detaching any state.
struct Detached<'a> {
    running: Running,
    manager: PathManager,
    host: PathServices<'a>,
}

impl<'a> Detached<'a> {
    fn prepare<B, C>(
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        claim: Claim<'_>,
        body: impl FnOnce(&mut crate::World, &mut PathManager) -> ControlFlow<B, C>,
        sim_world: &mut crate::World,
    ) -> Option<ControlFlow<B, (C, Self)>> {
        let ControlFlow::Continue(((), prepared)) = open_path(
            owner,
            claim,
            |_| ControlFlow::Continue::<std::convert::Infallible, _>(()),
            |world, running, _, _| running.advance(world, body),
            sim_world,
        );
        let (host, running, outcome) = prepared?.into_manager()?;
        #[cfg(test)]
        if outcome.is_continue() {
            owner.observe_phase(sim_world);
        }
        Some(outcome.map_continue(|(next, manager)| (next, Self { host, running, manager })))
    }

    fn begin(
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        claim: Claim<'_>,
        after: Option<AfterCallback>,
        sim_world: &mut crate::World,
    ) -> Option<Self> {
        let ControlFlow::Continue(((), action)) = Self::prepare(
            owner,
            claim,
            |world, manager| {
                match after {
                    Some(AfterCallback::Grow(action)) => action.grow_after_run(world, manager),
                    Some(AfterCallback::Graph { machine, search }) => world.graph_searches.restore(machine, *search),
                    // Reset clears the old pool even without a new installation.
                    Some(AfterCallback::Spare { pool, search }) if manager.pool == pool => match search {
                        ReleasedSearch::Graph(machine, mut graph) => {
                            graph.reset_spare();
                            world.graph_searches.restore(machine, *graph);
                            manager.spare_graphs.push_back(machine);
                        }
                        ReleasedSearch::Tile(machine, tile) => {
                            world.tile_searches.restore_spare(machine, *tile);
                            manager.spare_paths.push_back(machine);
                        }
                    },
                    Some(AfterCallback::Spare { .. }) | None => {}
                }
                ControlFlow::Continue::<std::convert::Infallible, _>(())
            },
            sim_world,
        )?;
        Some(action)
    }

    fn run<T>(
        self,
        body: impl FnOnce(&mut PathManager, &mut PathServices<'a>, &mut crate::World) -> T,
        sim_world: &mut crate::World,
    ) -> Option<T> {
        self.run_then(body, |_, _, result| result, sim_world)
    }

    /// Restore before returning a reply or propagating a panic. Installations
    /// that changed during a host action cannot receive its queued work.
    fn run_then<T, R>(
        self,
        body: impl FnOnce(&mut PathManager, &mut PathServices<'a>, &mut crate::World) -> T,
        finish: impl FnOnce(&mut crate::World, &mut PathManager, T) -> R,
        sim_world: &mut crate::World,
    ) -> Option<R> {
        let Self { running, mut manager, mut host } = self;
        let destination = Destination::Finish(&running);
        match catch_unwind(AssertUnwindSafe(|| body(&mut manager, &mut host, sim_world))) {
            Ok(value) => manager
                .publish(
                    host.owner,
                    destination,
                    |world, m| Some(catch_unwind(AssertUnwindSafe(|| finish(world, m, value)))),
                    sim_world,
                )
                .map(resumed),
            Err(panic) => {
                let _ = manager.publish(host.owner, destination, |_, _| Some(()), sim_world);
                resume_unwind(panic)
            }
        }
    }
}

enum Destination<'a> {
    Detached,
    Finish(&'a Running),
    Callback { generation: &'a Weak<()>, saved: &'a mut Weak<()> },
}

impl<'a> Destination<'a> {
    fn callback(generation: Option<&'a Weak<()>>, saved: &'a mut Weak<()>) -> Self {
        match generation {
            Some(generation) => Self::Callback { generation, saved },
            None => Self::Detached,
        }
    }

    fn accepts(&self, installed: &Installed) -> bool {
        installed.manager.is_none()
            && match self {
                Self::Detached => false,
                Self::Finish(running) => running.owns(installed),
                Self::Callback { generation, .. } => generation.ptr_eq(&Arc::downgrade(&installed.generation)),
            }
    }
}

impl PathManager {
    /// Closing a command preserves its reservation for capture. Only a
    /// callback temporarily yields it. Preparation can also consume all
    /// remaining work in place, without publishing or reclaiming anything.
    fn publish<T>(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        destination: Destination<'_>,
        prepare: impl FnOnce(&mut crate::World, &mut Self) -> Option<T>,
        sim_world: &mut crate::World,
    ) -> Option<T> {
        owner.update_in(sim_world, |world| {
            if matches!(destination, Destination::Detached) {
                debug_assert!(self.installation.is_none());
                return prepare(world, self);
            }
            if !destination.accepts(world.path_manager.as_ref()?) {
                return None;
            }
            let value = prepare(world, self)?;
            // A command's closing edit may replace the installation. Preserve
            // its result (including a panic) without restoring stale queues.
            if let Some(installed) = world.path_manager.as_mut().filter(|i| destination.accepts(i)) {
                if let Destination::Callback { saved, .. } = destination {
                    *saved = std::mem::take(&mut installed.reserved);
                }
                installed.manager = Some(std::mem::take(self));
            }
            Some(value)
        })
    }

    /// A nested search sees the live queues, including the current pin.
    fn suspend(&mut self, host: &dyn PathHost, sim_world: &mut crate::World) -> Option<(Weak<()>, Weak<()>)> {
        let generation = self.installation.clone()?;
        let mut saved = Weak::new();
        let destination = Destination::Callback { generation: &generation, saved: &mut saved };
        self.publish(host.session(), destination, |_, _| Some(()), sim_world)?;
        Some((generation, saved))
    }

    fn during_callback<T>(
        &mut self,
        host: &mut dyn PathHost,
        body: impl FnOnce(&mut dyn PathHost, &mut crate::World) -> T,
        sim_world: &mut crate::World,
    ) -> T {
        let Some((generation, saved)) = self.suspend(host, sim_world) else { return body(host, sim_world) };
        self.resume_after(host, generation, saved, body, sim_world)
    }

    fn resume_after<T>(
        &mut self,
        host: &mut dyn PathHost,
        generation: Weak<()>,
        saved: Weak<()>,
        body: impl FnOnce(&mut dyn PathHost, &mut crate::World) -> T,
        sim_world: &mut crate::World,
    ) -> T {
        let result = catch_unwind(AssertUnwindSafe(|| body(host, sim_world)));
        self.reclaim(host, generation, saved, None, sim_world);
        resumed(result)
    }

    /// Reopen the caller's own reservation only after nested work finishes.
    /// A replaced manager leaves the old operation retired.
    fn reclaim(
        &mut self,
        host: &dyn PathHost,
        generation: Weak<()>,
        saved: Weak<()>,
        after: Option<AfterCallback>,
        sim_world: &mut crate::World,
    ) {
        let running = Running { generation, token: saved.upgrade().expect("live path reservation") };
        if let Some(action) = Detached::begin(host.session(), Claim::Reclaim(&running), after, sim_world) {
            *self = action.manager;
        } else {
            self.installation = Some(running.generation);
        }
    }
}

/// Detached fixture operations can model arbitrary callbacks.
#[cfg(test)]
pub(crate) fn with_manager<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    body: impl FnOnce(&mut PathManager, &mut PathServices, &mut crate::World) -> R,
    sim_world: &mut crate::World,
) -> Option<R> {
    Detached::begin(owner, Claim::New, None, sim_world)?.run(body, sim_world)
}

/// A first-tick path operation takes the manager while the world is
/// borrowed. Any lookup or callback happens after releasing that borrow.
pub(crate) struct SavedSearches {
    running: Running,
    graphs: Option<GraphRestore>,
}

pub(crate) fn apply_saved_running(world: &mut crate::World) {
    if let Some(installed) = &mut world.path_manager {
        if let Some(manager) = installed.queues_mut() {
            manager.apply_running();
        }
    }
}

impl SavedSearches {
    pub(crate) fn take(world: &mut crate::World) -> Option<Box<Self>> {
        let installed = world.path_manager.as_mut()?;
        let running = installed.reserve()?;
        Some(Box::new(Self { running, graphs: None }))
    }

    pub(crate) fn resolve(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        let Some(action) = Detached::begin(owner, Claim::Resume(&self.running), None, sim_world) else {
            return;
        };
        action.run(
            |m, host, sim_world| match self.graphs {
                Some(waiting) => m.resolve_graphs(host, waiting, sim_world),
                None => m.restore_searches(host, sim_world),
            },
            sim_world,
        );
    }
}

/// The manager and waiting owners are taken from one generation.
/// Allocate the load's request references only now, in file order, before
/// the first search can release a unit or notify an owner.
struct GraphRestore {
    searches: Vec<(SavedGraph, Option<PathRequestId>)>,
    waiting: std::collections::BTreeMap<i64, request::Attach>,
}

impl GraphRestore {
    fn take(world: &mut crate::World, manager: &mut PathManager) -> Self {
        let searches = std::mem::take(&mut manager.loaded_graphs)
            .into_iter()
            .map(|mut search| {
                let request = search.request.as_mut().map(|r| {
                    request::from_record_in(world, RequestRecord { r: r.r, path: std::mem::take(&mut r.path) })
                });
                (search, request)
            })
            .collect();
        Self { searches, waiting: request::begin_resolve(world) }
    }
}

/// Leave waiting owners in place if the manager is absent or busy.
pub(crate) fn prepare_graph_restore(world: &mut crate::World) -> Option<Box<SavedSearches>> {
    let mut searches = SavedSearches::take(world)?;
    searches.graphs = searches.running.edit(world, GraphRestore::take);
    Some(searches)
}

/// A tick releases the World for searches and for each reentrant unit
/// notification. Only this outer guard holds services and capture cleanup.
pub struct PathUpdate<'a> {
    scope: Option<super::pm_capture::Scope<'a>>,
    running: Running,
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    work: Option<Work>,
}

enum Work {
    Graphs(QueuePass),
    Tiles(u32, QueuePass),
    Stranded { unit: UnitHandle, remaining: std::vec::IntoIter<i32> },
    Rebuild(u32),
}

/// Reconsider only the work downstream of a callback. A changed clock,
/// roster or queue must be observed before deciding what happens next.
enum Resume {
    AfterGraphs,
    Prune { history: bool, regions: bool },
    AfterStranded(std::vec::IntoIter<i32>),
}

enum PathEdit {
    Report { unit: UnitHandle, remaining: std::vec::IntoIter<i32> },
    Rebuild(u32),
}

type WorkResult = std::ops::ControlFlow<PathEdit, Option<Resume>>;

impl Work {
    fn first(m: &PathManager, time: u32) -> Option<Self> {
        if m.auto_paths.is_empty() {
            Self::tiles(m, time)
        } else {
            Some(Self::Graphs(QueuePass::default()))
        }
    }

    fn tiles(m: &PathManager, time: u32) -> Option<Self> {
        if m.paths.is_empty() {
            Self::regions(m, time)
        } else {
            Some(Self::Tiles(time, QueuePass::default()))
        }
    }

    fn can_repair(m: &PathManager) -> bool {
        m.updating_regions && m.auto_paths.is_empty()
    }

    fn regions(m: &PathManager, time: u32) -> Option<Self> {
        (Self::can_repair(m) && m.next_region_time <= time).then_some(Self::Rebuild(time))
    }

    fn after_graphs(m: &PathManager) -> Option<Resume> {
        (!m.paths.is_empty() || Self::can_repair(m)).then_some(Resume::AfterGraphs)
    }

    fn after_tiles(m: &mut PathManager, time: u32) -> Option<Resume> {
        let (history, regions) = m.record.due(time);
        (history || regions || Self::can_repair(m)).then_some(Resume::Prune { history, regions })
    }

    /// A pass which reaches its budget or empties its queue has no host
    /// continuation. Keep both scheduling and capture closure in this edit.
    fn advance(&mut self, world: &mut crate::World, m: &mut PathManager) -> Option<WorkResult> {
        use std::ops::ControlFlow::{Break, Continue};
        match self {
            Self::Graphs(pass) => pass.advance(Queue::Graph, world, m).then(|| Continue(Self::after_graphs(m))),
            Self::Tiles(time, pass) => {
                pass.advance(Queue::Tile, world, m).then(|| Continue(Self::after_tiles(m, *time)))
            }
            Self::Rebuild(time) => Some(Break(PathEdit::Rebuild(*time))),
            Self::Stranded { .. } => None,
        }
    }

    fn run(self, m: &mut PathManager, host: &mut dyn PathHost, sim_world: &mut crate::World) -> WorkResult {
        use std::ops::ControlFlow::{Break, Continue};
        Continue(match self {
            Self::Graphs(pass) => {
                if !pass.run(Queue::Graph, m, host, sim_world) {
                    return Continue(None);
                }
                Self::after_graphs(m)
            }
            Self::Tiles(time, pass) => {
                if !pass.run(Queue::Tile, m, host, sim_world) {
                    return Continue(None);
                }
                Self::after_tiles(m, time)
            }
            Self::Stranded { unit, remaining } => {
                m.cancel_paths(host, Some(unit), true, sim_world);
                return Break(PathEdit::Report { unit, remaining });
            }
            Self::Rebuild(time) => return Break(PathEdit::Rebuild(time)),
        })
    }
}

impl PathManager {
    fn finish_repair(&mut self, time: u32, done: bool) {
        if done {
            self.updating_regions = false;
        } else {
            self.next_region_time = time.wrapping_add(100);
        }
    }
}

impl Resume {
    fn read(self, world: &crate::World, m: &mut PathManager, clock: PathClock) -> Option<Work> {
        let mut remaining = match self {
            Self::AfterGraphs => return Work::tiles(m, clock.time),
            Self::Prune { history, regions } => {
                if history {
                    m.record.prune_history(clock.time, clock.loading);
                }
                if !regions {
                    return Work::regions(m, clock.time);
                }
                m.record.prune_regions(clock.loading).into_iter()
            }
            Self::AfterStranded(ids) => ids,
        };
        for id in remaining.by_ref() {
            if let Some(unit) = super::pm_host::saved_unit(world, id as u32) {
                return Some(Work::Stranded { unit, remaining });
            }
        }
        Work::regions(m, clock.time)
    }
}

/// Sector captures can reenter the manager. Release the reservation in
/// the opening edit, then finish in the same installation after the writer.
#[must_use]
pub struct SectorRepair<'a, 'owner> {
    running: &'a Running,
    scope: Option<&'a mut super::pm_capture::Scope<'owner>>,
    time: u32,
    phase: std::ops::ControlFlow<bool, super::cm_passes::Repair>,
}

#[must_use]
pub struct SectorOutput<'a, 'owner> {
    running: &'a Running,
    scope: Option<&'a mut super::pm_capture::Scope<'owner>>,
    time: u32,
    output: super::cm_passes::RepairOutput,
}

impl<'a, 'owner> SectorRepair<'a, 'owner> {
    fn start(running: &'a Running, time: u32, scope: Option<&'a mut super::pm_capture::Scope<'owner>>) -> Self {
        Self { running, time, scope, phase: std::ops::ControlFlow::Continue(Default::default()) }
    }

    fn advance(self, world: &mut crate::World) -> Option<SectorOutput<'a, 'owner>> {
        use std::ops::ControlFlow::{Break, Continue};
        let installed = world.path_manager.as_mut()?;
        if !self.running.same_installation(installed) {
            return None;
        }
        if self.running.owns(installed) {
            installed.reserved = Weak::new();
        }
        match self.phase {
            Continue(repair) => {
                installed.queues()?;
                Some(SectorOutput {
                    running: self.running,
                    scope: self.scope,
                    time: self.time,
                    output: repair.advance(world),
                })
            }
            Break(done) => {
                installed.queues_mut()?.finish_repair(self.time, done);
                installed.reserved = Arc::downgrade(&self.running.token);
                if let Some(scope) = self.scope {
                    scope.finish(world, world.path_manager.as_ref()?.manager.as_ref()?, None);
                }
                None
            }
        }
    }
}

impl<'a, 'owner> SectorOutput<'a, 'owner> {
    /// Only the writer runs here. The driver's next edit either resumes the
    /// flood or commits the result against the live, possibly changed queues.
    pub fn commit(self) -> Option<SectorRepair<'a, 'owner>> {
        let phase = self.output.commit();
        (self.running.generation.strong_count() != 0).then_some(SectorRepair {
            running: self.running,
            scope: self.scope,
            time: self.time,
            phase,
        })
    }
}

#[must_use]
struct PathSchedule<'a, 'owner> {
    running: &'a Running,
    work: &'a mut Option<Work>,
    scope: Option<&'a mut super::pm_capture::Scope<'owner>>,
    resume: Option<Resume>,
}

impl PathSchedule<'_, '_> {
    fn publish(&mut self, world: &crate::World, m: &PathManager, next: Option<Work>) {
        *self.work = next;
        if self.work.is_none() {
            if let Some(scope) = self.scope.take() {
                scope.finish(world, m, None);
            }
        }
    }
}

#[must_use]
pub enum PathMutation<'a, 'owner> {
    Schedule(PathBatch<'a, 'owner>),
    Repair(SectorRepair<'a, 'owner>),
}

pub struct PathBatch<'a, 'owner> {
    schedule: PathSchedule<'a, 'owner>,
    report: Option<UnitHandle>,
}

impl<'a, 'owner> PathMutation<'a, 'owner> {
    pub fn advance(self, world: &mut crate::World) -> Option<SectorOutput<'a, 'owner>> {
        let PathBatch { mut schedule, mut report } = match self {
            Self::Repair(repair) => return repair.advance(world),
            Self::Schedule(batch) => batch,
        };
        let running = schedule.running;
        let time = running.edit(world, |world, m| loop {
            if let Some(unit) = report.take() {
                crate::cp::player_ops::unit_stranded(world, unit);
            }
            let next = schedule.resume.take().and_then(|resume| resume.read(world, m, PathClock::read(world)));
            match next {
                Some(Work::Stranded { unit, remaining }) if m.paths.is_empty() && m.auto_paths.is_empty() => {
                    report = Some(unit);
                    schedule.resume = Some(Resume::AfterStranded(remaining));
                }
                Some(Work::Rebuild(time)) => break Some(time),
                next => {
                    schedule.publish(world, m, next);
                    break None;
                }
            }
        })??;
        SectorRepair::start(running, time, schedule.scope).advance(world)
    }
}

impl<'a> PathUpdate<'a> {
    pub fn begin(owner: &'a dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) -> Option<Self> {
        let (_, running, (scope, work)) = prepare_path_in_stage(
            owner,
            |world, m, host| {
                let mut scope = super::pm_capture::open_update(world, m, host.owner);
                let time = if m.auto_paths.is_empty() && (!m.paths.is_empty() || m.updating_regions) {
                    PathClock::read(world).time
                } else {
                    0
                };
                let work = Work::first(m, time);
                if work.is_none() {
                    if let Some(s) = scope.as_mut() {
                        s.finish(world, m, None);
                    }
                }
                (scope, work)
            },
            sim_world,
        )?
        .into_manager()?;
        Some(Self { scope, running, owner, work })
    }

    /// Quiet passes and detached actions share the same closing decisions.
    /// Recheck the clock only after a callback may have changed it.
    fn run_work(&mut self, mut work: Work, sim_world: &mut crate::World) -> Option<WorkResult> {
        use std::ops::ControlFlow::{Break, Continue};
        let mut finish = |world: &mut crate::World, m: &mut PathManager, result: WorkResult| {
            match result {
                Continue(Some(Resume::AfterGraphs)) => {
                    self.work = Work::tiles(m, PathClock::read(world).time);
                }
                Continue(Some(Resume::Prune { history: true, regions: false })) if !Work::can_repair(m) => {
                    let clock = PathClock::read(world);
                    m.record.prune_history(clock.time, clock.loading);
                }
                Continue(None) => {}
                other => return other,
            }
            if self.work.is_none() {
                if let Some(scope) = &mut self.scope {
                    scope.finish(world, m, None);
                }
            }
            Continue(None)
        };
        let outcome = Detached::prepare(
            self.owner,
            Claim::Resume(&self.running),
            |world, m| match work.advance(world, m) {
                Some(result) => Break(finish(world, m, result)),
                None => Continue(()),
            },
            sim_world,
        )?;
        match outcome {
            Break(result) => Some(result),
            Continue(((), action)) => {
                action.run_then(|m, host, sim_world| work.run(m, host, sim_world), finish, sim_world)
            }
        }
    }

    /// Only a sector repair or a stranded-unit report needs the caller
    /// to open a separate mutable phase.
    pub fn run(&mut self, sim_world: &mut crate::World) -> Option<PathMutation<'_, 'a>> {
        use std::ops::ControlFlow::{Break, Continue};
        if self.running.generation.strong_count() == 0 {
            self.scope = None;
            return None;
        }
        while let Some(work) = self.work.take() {
            let result = self.run_work(work, sim_world);
            let (report, resume) = match result {
                Some(Continue(None)) => continue,
                Some(Continue(resume)) => (None, resume),
                Some(Break(PathEdit::Report { unit, remaining })) => {
                    (Some(unit), Some(Resume::AfterStranded(remaining)))
                }
                Some(Break(PathEdit::Rebuild(time))) => {
                    return Some(PathMutation::Repair(SectorRepair::start(&self.running, time, self.scope.as_mut())));
                }
                None => {
                    self.scope = None;
                    return None;
                }
            };
            let schedule =
                PathSchedule { running: &self.running, work: &mut self.work, scope: self.scope.as_mut(), resume };
            return Some(PathMutation::Schedule(PathBatch { schedule, report }));
        }
        if let Some(mut scope) = self.scope.take() {
            scope.commit(sim_world);
            scope.release(sim_world);
        }
        None
    }
}

/// Bounded searches can use the installed services even when another
/// operation has the queues. They give the queues back before searching.
pub(super) struct Prepared<'a, T> {
    pub(super) host: PathServices<'a>,
    pub(super) queues: Option<(Running, T)>,
}

impl<'a, T> Prepared<'a, T> {
    pub(super) fn into_manager(self) -> Option<(PathServices<'a>, Running, T)> {
        let (running, inputs) = self.queues?;
        Some((self.host, running, inputs))
    }
}

/// Bind the opening queue phase to the current installation and recording.
pub(super) fn prepare_path<'a, T>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    prepare: impl FnOnce(&mut crate::World, &mut PathManager, &PathServices<'a>) -> T,
    sim_world: &mut crate::World,
) -> Option<Prepared<'a, T>> {
    prepare_path_with_input(owner, |_| (), |world, manager, host, _| prepare(world, manager, host), sim_world).1
}

/// [`prepare_path`] for the tick's path stage ([`open_path_in_stage`]).
fn prepare_path_in_stage<'a, T>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    prepare: impl FnOnce(&mut crate::World, &mut PathManager, &PathServices<'a>) -> T,
    sim_world: &mut crate::World,
) -> Option<Prepared<'a, T>> {
    let std::ops::ControlFlow::Continue(((), prepared)) = open_path_in_stage(
        owner,
        Claim::New,
        |_| std::ops::ControlFlow::Continue::<std::convert::Infallible, _>(()),
        |world, running, host, _| running.edit(world, |world, m| prepare(world, m, host)),
        sim_world,
    );
    prepared
}

/// Resolve search inputs and apply order edits before checking availability.
/// A unit attempts its path even when an outer call owns the queues, and
/// bounded callers still need the selected map when there is no manager.
pub(super) fn prepare_path_with_input<'a, I, T>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    begin: impl FnOnce(&mut crate::World) -> I,
    prepare: impl FnOnce(&mut crate::World, &mut PathManager, &PathServices<'a>, &I) -> T,
    sim_world: &mut crate::World,
) -> (I, Option<Prepared<'a, T>>) {
    let std::ops::ControlFlow::Continue(result) = open_path(
        owner,
        Claim::New,
        |world| std::ops::ControlFlow::Continue::<std::convert::Infallible, _>(begin(world)),
        |world, running, host, input| running.edit(world, |world, m| prepare(world, m, host, input)),
        sim_world,
    );
    result
}

/// A synchronous answer can finish in this edit, before detaching a
/// manager or constructing services. Callback work uses the same borrow
/// to bind its inputs to the generation it takes.
fn open_path<'a, B, I, T>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    claim: Claim<'_>,
    begin: impl FnOnce(&mut crate::World) -> std::ops::ControlFlow<B, I>,
    prepare: impl FnOnce(&mut crate::World, &Running, &PathServices<'a>, &I) -> Option<T>,
    sim_world: &mut crate::World,
) -> std::ops::ControlFlow<B, (I, Option<Prepared<'a, T>>)> {
    owner.update_in(sim_world, |world| open_path_in_stage(owner, claim, begin, prepare, world))
}

/// [`open_path`] for the tick's path stage, which presents its outputs itself when it ends: an earlier delivery would
/// give a notice queued by the first one a wave before the area interval.
fn open_path_in_stage<'a, B, I, T>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    claim: Claim<'_>,
    begin: impl FnOnce(&mut crate::World) -> std::ops::ControlFlow<B, I>,
    prepare: impl FnOnce(&mut crate::World, &Running, &PathServices<'a>, &I) -> Option<T>,
    world: &mut crate::World,
) -> std::ops::ControlFlow<B, (I, Option<Prepared<'a, T>>)> {
    use std::ops::ControlFlow::Continue;
    // A dropped capture cannot borrow World during unwinding. Retire
    // its pins before the next operation on this installation.
    if let Some(installed) = &mut world.path_manager {
        for request in installed.captured.abandoned() {
            request::release_in(world, request);
        }
    }
    let input = begin(world)?;
    let Some(installed) = world.path_manager.as_mut() else {
        return Continue((input, None));
    };
    let host = PathServices { owner, recording: installed.recording.clone() };
    let reservation = match claim {
        Claim::New => installed.reserve(),
        Claim::Resume(previous) => previous.owns(installed).then(|| previous.clone()),
        Claim::Reclaim(running) => running.same_installation(installed).then(|| {
            assert!(installed.manager.is_some(), "nested path operation returned its queues");
            installed.reserved = Arc::downgrade(&running.token);
            running.clone()
        }),
    };
    let queues = reservation.and_then(|running| {
        let inputs = prepare(world, &running, &host, &input)?;
        Some((running, inputs))
    });
    Continue((input, Some(Prepared { host, queues })))
}

/// One of the manager's calls with its inputs (the C++ `EEPathManager` entry points): tiles as `(x, y)`, units,
/// requests by handle, flags and route planners by value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathCall {
    Reset,
    Clear,
    FreePaths,
    RequestPendingPaths,
    SetRegionUpdates {
        on: bool,
        now: bool,
    },
    CancelPaths {
        unit: Option<UnitHandle>,
        auto_paths: bool,
    },
    CancelAutoPathRequest {
        request: PathRequestId,
    },
    CompletePath {
        unit: Option<UnitHandle>,
    },
    CompleteAutoPath {
        request: PathRequestId,
    },
    HasAutoPath {
        unit: Option<UnitHandle>,
    },
    IsPathDone {
        unit: Option<UnitHandle>,
    },
    /// `GetPathGoal`
    PathGoal {
        unit: Option<UnitHandle>,
    },
    /// `RequestPath`: `flags` an `EECPASGFlags`
    RequestPath {
        player: i64,
        from: (i32, i32),
        to: (i32, i32),
        flags: crate::astar::request::EePathAsgFlags,
        kind: MachineType,
        revs: i64,
        modifier: Option<super::modifier_obj::GraphPlanner>,
        unlimited: bool,
    },
    RequestUnitPath {
        unit: Option<UnitHandle>,
        from: (i32, i32),
        to: (i32, i32),
        unlimited: bool,
        revs: i64,
        graph: bool,
        modifier: Option<super::modifier_obj::GraphPlanner>,
        arg8: bool,
    },
    /// `AddPending`: unit id `unit` waits for the map to ask its path to `tile`
    AddPending {
        unit: u32,
        tile: (i32, i32),
    },
}

/// A call's answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathReply {
    Done,
    /// `HasAutoPath`, `IsPathDone`
    Flag(bool),
    /// `GetPathGoal`: the goal tile of the unit's queued tile search
    Goal(Option<(i32, i32)>),
    /// `RequestPath`: the request (one reference, the caller's)
    Request(Option<PathRequestId>),
}

impl PathReply {
    /// The answer of `HasAutoPath` or `IsPathDone` (false for the others).
    pub fn flag(self) -> bool {
        matches!(self, PathReply::Flag(true))
    }

    /// The request of `RequestPath` (`None` for the others).
    pub fn request(self) -> Option<PathRequestId> {
        match self {
            PathReply::Request(r) => r,
            _ => None,
        }
    }
}

/// Only the inputs needed by operations which cannot call out. The unit
/// lookup precedes the queue borrow. An empty queue never claims a warning.
#[derive(Clone, Copy)]
enum QueueOp {
    NoWork,
    HasAutoPath(Option<UnitHandle>, u32),
    IsPathDone(Option<UnitHandle>, u32),
    PathGoal(Option<UnitHandle>, u32),
    SetRegionUpdates { on: bool, now: bool, clock: PathClock },
    AddPending(Pending),
}

impl QueueOp {
    fn read(world: &crate::World, call: PathCall) -> Option<Self> {
        let id = |unit| super::pm_host::unit_id_in(world, unit);
        let queues = world.path_manager.as_ref().and_then(Installed::queues);
        Some(match call {
            // Empty queues need neither unit lookups nor release callbacks.
            // Captured calls still open and finish their normal PMRQ scope.
            PathCall::FreePaths | PathCall::CompletePath { .. }
                if queues.is_some_and(|m| m.paths.is_empty() && m.auto_paths.is_empty()) =>
            {
                Self::NoWork
            }
            PathCall::RequestPendingPaths if queues.is_some_and(|m| m.pending.is_empty()) => Self::NoWork,
            PathCall::CancelPaths { auto_paths, .. }
                if queues.is_some_and(|m| m.paths.is_empty() && (!auto_paths || m.auto_paths.is_empty())) =>
            {
                Self::NoWork
            }
            // Initial idle can cancel paths before the new unit joins the
            // roster. A nonnull unlisted unit cannot match any node (holds).
            // Keep stale handles on the normal diagnostic path, and still
            // let PMRQ record the original cancellation and its queue snapshot.
            PathCall::CancelPaths { unit, .. }
                if world
                    .units()
                    .get_by_handle(unit)
                    .is_some_and(|u| u.rts.unit_id == crate::units::store::EE_UNIT_ID_UNLISTED) =>
            {
                Self::NoWork
            }
            PathCall::HasAutoPath { unit } => Self::HasAutoPath(unit, id(unit)),
            PathCall::IsPathDone { unit } => Self::IsPathDone(unit, id(unit)),
            PathCall::PathGoal { unit } => Self::PathGoal(unit, id(unit)),
            PathCall::SetRegionUpdates { on, now } => Self::SetRegionUpdates {
                on,
                now,
                clock: if on { PathClock::read(world) } else { PathClock::default() },
            },
            PathCall::AddPending { unit, tile } => Self::AddPending(Pending { unit, x: tile.0, y: tile.1 }),
            _ => return None,
        })
    }

    fn apply(self, m: &mut PathManager) -> (PathReply, Option<UnitHandle>) {
        let missing = |unit: Option<UnitHandle>, id, empty: bool| unit.filter(|_| !empty && id == EE_PATH_NO_UNIT);
        match self {
            Self::NoWork => (PathReply::Done, None),
            Self::HasAutoPath(unit, id) => {
                (PathReply::Flag(m.has_auto_path(unit, id)), missing(unit, id, m.auto_paths.is_empty()))
            }
            Self::IsPathDone(unit, id) => {
                (PathReply::Flag(m.is_path_done(unit, id)), missing(unit, id, m.paths.is_empty()))
            }
            Self::PathGoal(unit, id) => (PathReply::Goal(m.path_goal(unit, id)), missing(unit, id, m.paths.is_empty())),
            Self::SetRegionUpdates { on, now, clock } => {
                m.set_region_updates(clock, on, now);
                (PathReply::Done, None)
            }
            Self::AddPending(pending) => {
                m.pending.push(pending);
                (PathReply::Done, None)
            }
        }
    }
}

/// The same short-circuit order as the corresponding PMRQ calls.
pub(crate) enum WaypointProbe {
    Last,
    Empty,
    Advance,
}

/// A partial path must not be extended while the manager is still
/// computing its continuation. This read must also work during capture.
pub(crate) fn pending_route(step: &crate::units::step::UnitStep<'_>) -> bool {
    let unit = step.handle;
    step.world
        .path_manager
        .as_ref()
        .and_then(|m| m.queues())
        .is_some_and(|m| !m.is_path_done(unit, step.id) || m.has_auto_path(unit, step.id))
}

impl WaypointProbe {
    /// Only use the caller's live identity. Captures and missing-unit
    /// diagnostics must still leave the world before calling their writers.
    pub(crate) fn check(self, step: &mut crate::units::step::UnitStep<'_>) -> Option<bool> {
        if step.capture || step.key.is_none() || step.id == EE_PATH_NO_UNIT {
            return None;
        }
        let manager = step.world.path_manager.as_mut()?.queues_mut()?;
        let unit = step.handle;
        let done = QueueOp::IsPathDone(unit, step.id);
        let auto = QueueOp::HasAutoPath(unit, step.id);
        Some(match self {
            Self::Last => done.apply(manager).0.flag(),
            Self::Empty => auto.apply(manager).0.flag() && done.apply(manager).0.flag(),
            Self::Advance => done.apply(manager).0.flag() && !auto.apply(manager).0.flag(),
        })
    }
}

/// A request is allocated with its queue ID and graph dimensions before
/// starting a search. Other callbacks can replace the queues only afterwards.
enum CallPlan {
    Graph {
        start: GraphStart,
        spec: GraphSpec,
        revs: i64,
    },
    Unit {
        input: UnitStart,
        options: PathOptions,
        missing: super::pm_host::MissingUnit,
        pending_remaining: Option<usize>,
    },
    Callbacks(PathCall),
}

impl PathManager {
    fn prepare_call(&mut self, world: &mut crate::World, c: PathCall) -> Option<CallPlan> {
        use crate::units::step::UnitStep;
        use PathCall as C;
        Some(match c {
            // When outputs can change the walker, sample only after delivery.
            C::RequestUnitPath { unit, from, to, unlimited, revs, graph, modifier, arg8 } if !world.has_outputs() => {
                let (input, missing) =
                    UnitStart::prepare(UnitStep::for_tick(world, unit), PathOrigin::Explicit { from, to, graph })?;
                let options = PathOptions { unlimited, revs, modifier, arg8 };
                CallPlan::Unit { input, options, missing, pending_remaining: None }
            }
            C::RequestPendingPaths if !world.has_outputs() => {
                // Walk backwards up to the first search. Its callbacks may replace
                // any remaining walker, so defer resolving the rest until it returns.
                for (i, p) in self.pending.iter().enumerate().rev() {
                    let Some(unit) = super::pm_host::saved_unit(world, p.unit) else { continue };
                    let origin = PathOrigin::Pending { to: (p.x, p.y) };
                    if let Some((input, missing)) = UnitStart::prepare(UnitStep::for_tick(world, unit), origin) {
                        return Some(CallPlan::Unit {
                            input,
                            options: PathOptions::RESUME,
                            missing,
                            pending_remaining: Some(i),
                        });
                    }
                }
                self.pending.clear();
                return None;
            }
            C::RequestPath { player, from, to, flags, kind, revs, modifier, unlimited } => {
                let player = player as i32;
                let (request, count) =
                    request::new_graph(world, self.next_request_id, player, from.into(), to.into(), &flags.flags);
                self.next_request_id = self.next_request_id.wrapping_add(1);
                let start = GraphStart {
                    target: GraphTarget { unit: None, request: Some(request) },
                    modifier,
                    tiles: [from, to],
                    player,
                    unlimited,
                };
                CallPlan::Graph { start, spec: GraphSpec { kind, count }, revs }
            }
            _ => CallPlan::Callbacks(c),
        })
    }

    /// Every free node released its walker before entering the pool.
    /// A group can replace its request and reset the other fields without
    /// any unit callbacks, preserving the two words retained on reuse.
    fn admit_group(&mut self, world: &mut crate::World, plan: &CallPlan) -> Option<PathReply> {
        let &CallPlan::Graph { start, spec, revs } = plan else { return None };
        if self.free.last().is_some_and(|&n| self.node(n).unit != EE_PATH_NO_UNIT) {
            return None;
        }
        let request = start.target.request;
        let (machine, to, running) = super::graph_search::GraphSearch::quiet_group(
            world,
            &mut self.spare_graphs,
            spec,
            start,
            revs,
            &self.record,
        )?;
        if running {
            let n = self.take_node();
            let node = self.node_mut(n);
            request::NodeRequests { previous: node.request, next: request }.apply(world);
            node.reset_search();
            node.request = request;
            node.graph_machine = Some(machine);
            node.tile = to;
            node.passes = 1;
            self.auto_paths.push_back(n);
        } else {
            let (end, search) = (MachineEnd::FinishRequest(request), SearchId::Graph(machine));
            let pending = self.retire_in(world, end, search, None, Queue::Graph.room(self));
            debug_assert!(pending.is_none());
        }
        Some(PathReply::Request(request))
    }

    /// Execute searches and other callbacks after the opening borrow.
    fn run_plan(&mut self, host: &mut dyn PathHost, plan: CallPlan, sim_world: &mut crate::World) -> PathReply {
        use PathCall as C;
        let c = match plan {
            CallPlan::Graph { start, spec, revs } => {
                self.start_graph_path(host, start, spec, revs, sim_world);
                return PathReply::Request(start.target.request);
            }
            CallPlan::Unit { input, options, missing, pending_remaining } => {
                missing.emit();
                self.start_unit_path(host, input, options, sim_world);
                if let Some(remaining) = pending_remaining {
                    self.resume_pending(host, remaining, sim_world);
                }
                return PathReply::Done;
            }
            CallPlan::Callbacks(c) => c,
        };
        match c {
            C::Reset => self.reset(host, sim_world),
            C::Clear => self.clear(host, sim_world),
            C::FreePaths => self.free_paths(host, sim_world),
            C::RequestPendingPaths => self.request_pending_paths(host, sim_world),
            C::CancelPaths { unit, auto_paths } => self.cancel_paths(host, unit, auto_paths, sim_world),
            C::CancelAutoPathRequest { request } => self.cancel_auto_path_request(host, request, sim_world),
            C::CompletePath { unit } => self.complete_path(host, unit, sim_world),
            C::CompleteAutoPath { request } => self.complete_auto_path(host, request, sim_world),
            C::RequestUnitPath { unit, from, to, unlimited, revs, graph, modifier, arg8 } => {
                self.request_unit_path(host, unit, from, to, unlimited, revs, graph, modifier, arg8, sim_world)
            }
            C::RequestPath { .. }
            | C::AddPending { .. }
            | C::HasAutoPath { .. }
            | C::IsPathDone { .. }
            | C::PathGoal { .. }
            | C::SetRegionUpdates { .. } => unreachable!("borrowed path operation"),
        }
        PathReply::Done
    }
}

/// The game's manager's call `c` in its PMRQ scope; [`PathReply::Done`] before the manager is made.
pub fn call(owner: &dyn crate::world::game_hooks::GameWorld, c: PathCall, sim_world: &mut crate::World) -> PathReply {
    run_call(owner, |_| Some((c, ())), sim_world).map_or(PathReply::Done, |completed| completed.reply)
}

/// Apply the unit's order and take the opening queue snapshot in one edit.
/// The order is already committed if the manager cannot accept the call.
pub(crate) fn issue_order(
    owner: &dyn crate::world::game_hooks::GameWorld,
    order: impl FnOnce(&mut crate::World) -> Option<PathCall>,
    finish: impl FnOnce(&mut crate::World),
    sim_world: &mut crate::World,
) {
    consume_call(
        owner,
        |world| ControlFlow::Continue((order(world).map(|c| (c, ())), ())),
        |world, _, ()| finish(world),
        sim_world,
    );
}

/// Load a pending path by resolving the unit ID when taking its path queues.
pub(crate) fn restore_pending(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    tile: (i32, i32),
    sim_world: &mut crate::World,
) {
    drop(run_call(
        owner,
        |world| {
            let unit = world.units().get_by_handle(unit).map_or(0, |u| u.rts.unit_id);
            Some((PathCall::AddPending { unit, tile }, ()))
        },
        sim_world,
    ));
}

/// Drop the capture's request references before returning the queues.
struct Completed<'a, T> {
    scope: Option<super::pm_capture::Scope<'a>>,
    running: Option<Running>,
    reply: PathReply,
    data: T,
}

/// A queue answer needs no reservation. Keep diagnostics outside the
/// borrow, even when no PMRQ writer is attached.
enum Opening<T> {
    Answer(Option<(PathReply, T)>, Option<UnitHandle>),
    Start(PathCall, T, Option<QueueOp>),
}

fn opening<T>(world: &mut crate::World, input: Option<(PathCall, T)>) -> Opening<T> {
    let Some((call, data)) = input else { return Opening::Answer(None, None) };
    if let PathCall::CancelAutoPathRequest { request } | PathCall::CompleteAutoPath { request } = call {
        let Some(installed) = world.path_manager.as_mut() else { return Opening::Answer(None, None) };
        if !installed.recording.active() {
            let Some(claim) = installed.reserve() else { return Opening::Answer(None, None) };
            let complete = matches!(call, PathCall::CompleteAutoPath { .. });
            if claim.edit(world, |world, manager| manager.settle_group(world, request, complete)) == Some(true) {
                return Opening::Answer(Some((PathReply::Done, data)), None);
            }
        }
    }
    let operation = QueueOp::read(world, call);
    if let Some(op) = operation {
        let Some(installed) = world.path_manager.as_mut() else { return Opening::Answer(None, None) };
        if !installed.recording.active() || matches!(op, QueueOp::AddPending(_)) {
            let Some(manager) = installed.queues_mut() else { return Opening::Answer(None, None) };
            let (reply, missing) = op.apply(manager);
            return Opening::Answer(Some((reply, data)), missing);
        }
    }
    Opening::Start(call, data, operation)
}

/// Read the caller's inputs alongside the queues. Keep the queues unavailable
/// to reentrant calls through the final PMRQ write and reference releases.
fn run_call<'a, T>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    begin: impl FnOnce(&mut crate::World) -> Option<(PathCall, T)>,
    sim_world: &mut crate::World,
) -> Option<Completed<'a, T>> {
    run_prepared(
        owner,
        |world| {
            let input = begin(world);
            opening(world, input)
        },
        sim_world,
    )
}

/// A quiet answer can be consumed in the same edit, with the queues still
/// installed. Pending outputs, diagnostics or a PMRQ writer must run first.
/// Keep the caller's continuation state even when a busy or replaced
/// manager cannot supply the reply and its associated data. A caller
/// that needs no queue work can return directly from the opening edit.
pub(crate) fn consume_call<T, S, R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    begin: impl FnOnce(&mut crate::World) -> ControlFlow<R, (Option<(PathCall, T)>, S)>,
    consume: impl FnOnce(&mut crate::World, Option<(PathReply, T)>, S) -> R,
    sim_world: &mut crate::World,
) -> R {
    let mut deferred = None;
    let mut ready = None;
    let result = run_prepared(
        owner,
        |world| {
            let (input, state) = match begin(world) {
                ControlFlow::Break(result) => {
                    ready = Some(result);
                    return Opening::Answer(None, None);
                }
                ControlFlow::Continue(input) => input,
            };
            match opening(world, input) {
                Opening::Answer(answer, None) if !world.has_outputs() => {
                    ready = Some(consume(world, answer, state));
                    Opening::Answer(None, None)
                }
                other => {
                    deferred = Some((consume, state));
                    other
                }
            }
        },
        sim_world,
    );
    owner.flush_outputs_in(sim_world);
    match ready {
        Some(result) => result,
        None => {
            let (consume, state) = deferred.unwrap();
            retire_call(owner, result, |world, answer| consume(world, answer, state), sim_world)
        }
    }
}

fn run_prepared<'a, T>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    begin: impl FnOnce(&mut crate::World) -> Opening<T>,
    sim_world: &mut crate::World,
) -> Option<Completed<'a, T>> {
    use std::ops::ControlFlow::{Break, Continue};
    let mut scope = None;
    let opened = open_path(
        owner,
        Claim::New,
        |world| match begin(world) {
            Opening::Answer(answer, missing) => {
                Break(answer.map(|(reply, data)| (reply, data, super::pm_host::MissingUnit::record(world, missing))))
            }
            Opening::Start(call, data, operation) => Continue((call, data, operation)),
        },
        |world, running, host, &(call, _, operation)| {
            running.advance(world, |world, m| {
                scope = super::pm_capture::open_call(world, m, host.owner, &call);
                let (reply, missing) = if let Some(op) = operation {
                    op.apply(m)
                } else if let Some(plan) = m.prepare_call(world, call) {
                    let Some(reply) = m.admit_group(world, &plan) else { return Continue(plan) };
                    debug_assert!(scope.is_none());
                    (reply, None)
                } else {
                    (PathReply::Done, None)
                };
                if let Some(s) = &mut scope {
                    s.finish(world, m, Some((&call, &reply)));
                }
                Break((reply, super::pm_host::MissingUnit::record(world, missing)))
            })
        },
        sim_world,
    );
    let ((c, data, _), prepared) = match opened {
        Break(answer) => {
            let (reply, data, missing) = answer?;
            missing.emit();
            return Some(Completed { scope: None, running: None, reply, data });
        }
        Continue(detached) => detached,
    };
    let (host, running, action) = prepared?.into_manager()?;
    let reply = match action {
        Break((reply, missing)) => {
            missing.emit();
            reply
        }
        Continue((plan, manager)) => Detached { running: running.clone(), manager, host }.run_then(
            |m, host, sim_world| m.run_plan(host, plan, sim_world),
            |world, m, reply| {
                if let Some(s) = scope.as_mut() {
                    s.finish(world, m, Some((&c, &reply)));
                }
                reply
            },
            sim_world,
        )?,
    };
    if let Some(s) = &scope {
        s.commit(sim_world);
    }
    // A PMRQ writer can replace the session before the reply is consumed.
    (running.generation.strong_count() != 0).then_some(Completed { scope, running: Some(running), reply, data })
}

/// Consume the reply in the same edit that retires the capture references.
/// The caller sees the post-writer state and the restored manager. A missing
/// or busy manager still permits cleanup and fallback queries.
pub(crate) fn call_then<T, R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    inputs: impl FnOnce(&crate::World) -> (PathCall, T),
    consume: impl FnOnce(&mut crate::World, Option<(PathReply, T)>) -> R,
    sim_world: &mut crate::World,
) -> R {
    consume_call(
        owner,
        |world| {
            // Lazy inputs can require a live unit. Skip the lookup when a
            // nested call holds the queues, but still run the consumer.
            ControlFlow::Continue((world.path_manager.as_ref().and_then(|m| m.queues()).map(|_| inputs(world)), ()))
        },
        |world, answer, ()| consume(world, answer),
        sim_world,
    )
}

fn retire_call<T, R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    mut result: Option<Completed<'_, T>>,
    consume: impl FnOnce(&mut crate::World, Option<(PathReply, T)>) -> R,
    sim_world: &mut crate::World,
) -> R {
    result = result.filter(|c| c.running.as_ref().is_none_or(|r| r.generation.strong_count() != 0));
    let held = result.as_mut().and_then(|c| c.scope.as_mut()).map(|scope| scope.take_requests());
    request::release_then(
        owner,
        held.into_iter().flatten(),
        |world| {
            let reply = result.map(|completed| {
                if let Some(scope) = &completed.scope {
                    scope.settle(world);
                }
                drop(completed.scope);
                drop(completed.running);
                (completed.reply, completed.data)
            });
            consume(world, reply)
        },
        sim_world,
    )
}

/// The saved game's parts of the manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavedPart {
    /// the running state
    Running,
    /// the tile searches
    Searches,
    /// the graph searches
    GraphSearches,
}

/// The file writer sees the queues as busy until the entire part has
/// been written. The snapshot contains no borrowed machines or requests.
pub struct PathSave {
    reservation: Running,
    records: LoadedPaths,
    missing: super::pm_host::MissingUnit,
}

impl SavedPart {
    /// Resolve every held walker, machine and request against the same
    /// installation, leaving the world available during file I/O.
    pub fn capture(self, world: &mut crate::World) -> Option<PathSave> {
        let installed = world.path_manager.as_mut()?;
        let reservation = installed.reserve()?;
        let manager = world.path_manager.as_ref()?.manager.as_ref()?;
        let mut missing = None;
        let records = match self {
            Self::Running => LoadedPaths::Running(manager.running_state()),
            Self::Searches => LoadedPaths::Searches(
                manager.paths.iter().filter_map(|&n| SavedSearch::capture(world, manager.node(n))).collect(),
            ),
            Self::GraphSearches => LoadedPaths::Graphs(
                manager
                    .auto_paths
                    .iter()
                    .filter_map(|&n| SavedGraph::capture(world, manager.node(n), &mut missing))
                    .collect(),
            ),
        };
        let missing = super::pm_host::MissingUnit::record(world, missing);
        Some(PathSave { reservation, records, missing })
    }
}

impl PathSave {
    pub fn write(self, file: &mut dyn FileOut) {
        self.missing.emit();
        match self.records {
            LoadedPaths::Running(state) => state.write(file),
            LoadedPaths::Searches(rows) => {
                file.put(Item::U32(rows.len() as u32));
                for search in rows {
                    search.write(file);
                }
            }
            LoadedPaths::Graphs(rows) => {
                file.put(Item::U32(rows.len() as u32));
                for graph in rows {
                    graph.write(file);
                }
            }
        }
        drop(self.reservation);
    }
}

/// Only complete path records reach the destination. A short read must
/// leave pending requests and the previous generation of searches intact.
pub enum LoadedPaths {
    Running(RunningState),
    Searches(Vec<SavedSearch>),
    Graphs(Vec<SavedGraph>),
}

impl LoadedPaths {
    pub fn read(part: SavedPart, file: &mut GameFile) -> Result<Self, i32> {
        Self::decode(part, &mut CFile(file))
    }

    fn decode(part: SavedPart, file: &mut dyn FileIn) -> Result<Self, i32> {
        fn records<T>(file: &mut dyn FileIn, read: fn(&mut dyn FileIn) -> Result<T, i32>) -> Result<Vec<T>, i32> {
            let mut rows = Vec::new();
            for _ in 0..file.u32()? {
                rows.push(read(file)?);
            }
            Ok(rows)
        }
        match part {
            SavedPart::Running => RunningState::read(file).map(Self::Running),
            SavedPart::Searches => records(file, SavedSearch::read).map(Self::Searches),
            SavedPart::GraphSearches => records(file, SavedGraph::read).map(Self::Graphs),
        }
    }

    /// Stage searches and their repair in the same destination edit. No
    /// file I/O, callbacks or path request resolution while staging. A tile
    /// search that cannot go on on the loaded map is an error.
    pub fn install(self, world: &mut crate::World) -> i32 {
        if let Self::Searches(searches) = &self {
            // The map's own chunk comes first; the game that is loaded does not show it yet.
            let size = world.map().map_or(0, |map| map.rts.size);
            if searches.iter().any(|search| search.storage_on(size).is_none()) {
                return EE_PATH_ERROR_BEYOND_END;
            }
        }
        let Some(installed) = &mut world.path_manager else { return -1 };
        let Some(manager) = installed.queues_mut() else { return -1 };
        self.stage(manager, &mut world.fixups);
        0
    }

    fn stage(self, manager: &mut PathManager, queue: &mut crate::world::game_hooks::LoadQueue) {
        use crate::world::game_hooks::WorldFixup;
        match self {
            Self::Running(state) => {
                manager.loaded_running = Some(state);
                queue.queue(WorldFixup::PathRunning);
            }
            Self::Searches(searches) => {
                manager.drop_pending(searches.iter().map(|search| search.unit));
                manager.loaded_searches.extend(searches);
                queue.queue(WorldFixup::PathSearches);
            }
            Self::Graphs(searches) => {
                manager
                    .drop_pending(searches.iter().filter(|search| search.unit != -1).map(|search| search.unit as u32));
                manager.loaded_graphs = searches;
                queue.queue_graphs();
            }
        }
    }
}

/// Snapshot the queues and bounded machine alongside the game's roster.
pub fn dump_sim(world: &crate::World) -> String {
    let Some(installed) = &world.path_manager else { return String::new() };
    installed.queues().map_or_else(String::new, |m| m.dump(world) + &dump_bounded(world))
}

#[derive(Default)]
pub struct PathSyncDump {
    text: String,
    missing: super::pm_host::MissingUnit,
}

impl PathSyncDump {
    /// Report a missing ID only after leaving the World.
    pub fn into_text(self) -> String {
        self.missing.emit();
        self.text
    }
}

pub fn dump_out_of_synch(world: &mut crate::World) -> PathSyncDump {
    let Some(installed) = &world.path_manager else { return PathSyncDump::default() };
    let Some(manager) = installed.queues() else { return PathSyncDump::default() };
    let (text, missing) = manager.dump_out_of_synch(world);
    let missing = super::pm_host::MissingUnit::record(world, missing);
    PathSyncDump { text, missing }
}

/// `DumpSim`'s last line: the bounded machine (0 for none) and its storage's digest.
fn dump_bounded(world: &crate::World) -> String {
    let bounded = world.tile_searches.bounded;
    let i = match bounded {
        None => crate::astar::path_search::EeAStarPathSearchInfo { storage_hash: 2_166_136_261, ..Default::default() },
        Some(id) => super::path_search::tile_info_in(world, id, true),
    };
    let mut s = format!("BOUNDED {} bytes={} hash={:08x}", i32::from(bounded.is_some()), i.storage_len, i.storage_hash);
    if bounded.is_some() {
        s += &format!(
            " size={},{} map={},{} found={}",
            i.width,
            i.height,
            i.map_width,
            i.map_height,
            i32::from(i.found)
        );
    }
    s + "
"
}

impl PathManager {
    /// `DumpOutOfSynch`: the sub sectors (last first, the first not), then the tile and graph searches queued.
    fn dump_out_of_synch(&self, world: &crate::World) -> (String, Option<UnitHandle>) {
        let mut missing = None;
        use std::fmt::Write;
        const P: &str = "OUT OF SYNCH DUMP:";
        let mut s = format!(
            "{P} Pathfinding Information
{P}----------------------------------
"
        );
        let subs = super::pm_host::sub_sectors_in(world);
        let _ = writeln!(s, "{P} Path SubSectors: {}", subs.len());
        for &sub in subs.iter().skip(1).rev() {
            if let Some((id, loc)) = crate::astar::objects::inspect_sub_in(world, sub, |sub, _| (sub.id, sub.location))
            {
                let _ = writeln!(s, "{P} PathSubSector[{id}] with center point: {},{}", loc.x, loc.y);
            }
        }
        let queued = self.queued();
        for q in 0..2u32 {
            let count = queued.iter().filter(|e| e.queue == q).count();
            let _ = writeln!(s, "{P} {} In progress: {count}", if q == 0 { "Paths" } else { "Graphs" });
            for (k, e) in queued.iter().filter(|e| e.queue == q).enumerate() {
                let unit = super::pm_host::resolve(world, e.unit);
                let id = if unit.is_none() { 0 } else { super::pm_host::unit_id_in(world, unit) };
                if id == EE_PATH_NO_UNIT && missing.is_none() {
                    missing = unit;
                }
                let _ = writeln!(s, "{P}");
                let (queue, what) = if q == 0 { ("Paths", "Path") } else { ("AutoPaths", "AutoPath") };
                let _ = writeln!(s, "{P} {queue} Queue[{k}]: ");
                let _ =
                    writeln!(s, "{P} {what} for Unit: {id} to ({},{}) has been queued {} time.", e.x, e.y, e.passes);
                match e.machine {
                    None => {}
                    Some(SearchId::Tile(id)) => {
                        let i = super::path_search::tile_info_in(world, id, false);
                        let _ = writeln!(
                            s,
                            "{P} Revs completed: {}. Tile Cap is: {} Pathfinder Type is: {}",
                            i.revs,
                            i.max_revs,
                            i.machine_type.raw()
                        );
                    }
                    Some(SearchId::Graph(id)) => {
                        let i = super::graph_search::graph_info_in(world, id);
                        let _ = writeln!(s, "{P} Revs completed: {}. Tile Cap is: {}", i.revs, i.max_revs);
                    }
                }
            }
        }
        (s, missing)
    }
}

#[cfg(test)]
#[path = "pm_tests.rs"]
pub(super) mod tests;
