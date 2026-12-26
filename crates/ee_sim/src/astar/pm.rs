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

mod callbacks;
mod calls;
mod file;
mod machines;
mod restore;
mod searches;
mod update;

use super::search_pool::{GraphSearchId, TileSearchId};
use crate::astar::kinds::MachineType;
use crate::astar::request;
use crate::ids::{MapHandle, PathRequestId, SavedUnitId, UnitHandle};
use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::{Arc, Weak};

use ee_base::fs::{FsFile, FsWrite, GameFile};

use crate::astar::pm_record::PathRecord;

pub(super) use callbacks::Running;
use callbacks::{resumed, AfterCallback, Claim, Destination, Detached};
pub use calls::{call, PathCall, PathReply};
pub(crate) use calls::{call_then, consume_call, issue_order, pending_route, restore_pending, WaypointProbe};
use calls::{open_path, prepare_path_in_stage};
pub(super) use calls::{prepare_path, prepare_path_with_input, Prepared};
#[cfg(test)]
use calls::{retire_call, run_call, CallPlan};
pub use file::{
    CFile, EePathRequestRecord, EePathSavedGraph, EePathSavedLists, EePathSavedMachine, FileIn, FileOut, Item,
    RequestRecord, RunningState, SavedGraph, SavedSearch, EE_PATH_ERROR_BEYOND_END, EE_PATH_MODIFIER_NONE,
    EE_PATH_MODIFIER_STORM_RAIN, EE_PATH_MODIFIER_STORM_SNOW,
};
#[cfg(test)]
use restore::GraphRestore;
pub(crate) use restore::{apply_saved_running, prepare_graph_restore, restore_completed, Installed, SavedSearches};
pub use restore::{LoadedPaths, PathSave, SavedPart};
#[cfg(test)]
use update::Resume;
pub use update::{PathBatch, PathMutation, PathUpdate, SectorOutput, SectorRepair};
#[cfg(test)]
use update::{PathEdit, PathSchedule, Work};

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
    pub history: Option<crate::astar::pm_record::RequestStamp>,
}

/// Saved requests name the walker in the player bucket. A live route can
/// retain a different generation with the same unit number.
#[derive(Clone, Copy)]
pub enum PathWalker {
    Handle(Option<UnitHandle>),
    Saved(SavedUnitId),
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
    Graph { player: crate::ids::PlayerId, count: i32 },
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pending {
    pub unit: SavedUnitId,
    /// Unclamped destination from the unit record.
    pub tile: (i32, i32),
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
            let _ = write!(s, " u{}@{},{}", p.unit.raw(), p.tile.0, p.tile.1);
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

/// Keep all pending paths when an already generated game changes owner.
/// The desktop runs against the live continent record. Standalone movement,
/// placement and storm routing all read this same grid via the path manager.
pub(crate) fn detach_game_host(world: &mut crate::World) -> Result<(), &'static str> {
    let manager = world.path_manager.as_mut().ok_or("missing generated path manager")?;
    let terrain = world.continent_record.take().ok_or("missing generated navigation grid")?;
    manager.terrain = Some(terrain);
    Ok(())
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

/// Detached fixture operations can model arbitrary callbacks.
#[cfg(test)]
pub(crate) fn with_manager<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    body: impl FnOnce(&mut PathManager, &mut PathServices, &mut crate::World) -> R,
    sim_world: &mut crate::World,
) -> Option<R> {
    Detached::begin(owner, Claim::New, None, sim_world)?.run(body, sim_world)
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
