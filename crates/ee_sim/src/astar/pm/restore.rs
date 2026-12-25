//! The searches after a load.

use super::*;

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
    pub(super) fn attach_paths(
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
    pub(super) fn resolve_graphs(
        &mut self,
        host: &mut dyn PathHost,
        batch: GraphRestore,
        sim_world: &mut crate::World,
    ) {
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

/// World owns both the queues and their availability. Only the operation
/// that started this phase holds a strong reservation. Dropping it cannot
/// touch World, including when a load or tick is abandoned inside an edit.
#[derive(Debug)]
pub(crate) struct Installed {
    pub(super) generation: Arc<()>,
    pub(super) reserved: Weak<()>,
    pub(super) capture: Weak<()>,
    pub(in crate::astar) captured: super::super::pm_capture::Captured,
    pub(super) manager: Option<PathManager>,
    pub(in crate::astar) terrain: Option<Arc<super::super::cm::EeAStarCmRecord>>,
    pub(super) recording: Arc<crate::app::capture::Recording>,
}

impl Installed {
    pub(in crate::astar) fn generation(&self) -> Weak<()> {
        Arc::downgrade(&self.generation)
    }

    /// A yielded operation keeps its PMRQ scope even while callbacks
    /// borrow the queues. Dropping it cannot affect a replacement manager.
    pub(in crate::astar) fn begin_capture(&mut self) -> Option<(Arc<()>, Arc<crate::app::capture::Recording>)> {
        if !self.recording.active() || self.capture.strong_count() != 0 {
            return None;
        }
        let active = Arc::new(());
        self.capture = Arc::downgrade(&active);
        Some((active, self.recording.clone()))
    }

    pub(in crate::astar) fn queues(&self) -> Option<&PathManager> {
        if self.reserved.strong_count() != 0 {
            return None;
        }
        self.manager.as_ref()
    }

    pub(super) fn queues_mut(&mut self) -> Option<&mut PathManager> {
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

    pub(super) fn reserve(&mut self) -> Option<Running> {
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
    pub(super) fn group_only(&self, world: &crate::World, node: u32) -> bool {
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
    pub(super) fn settle_group(&mut self, world: &mut crate::World, request: PathRequestId, complete: bool) -> bool {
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
    pub(super) fn replay_group(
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

/// A first-tick path operation takes the manager while the world is
/// borrowed. Any lookup or callback happens after releasing that borrow.
pub(crate) struct SavedSearches {
    pub(super) running: Running,
    pub(super) graphs: Option<GraphRestore>,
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
pub(super) struct GraphRestore {
    pub(super) searches: Vec<(SavedGraph, Option<PathRequestId>)>,
    waiting: std::collections::BTreeMap<i64, request::Attach>,
}

impl GraphRestore {
    pub(super) fn take(world: &mut crate::World, manager: &mut PathManager) -> Self {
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
    missing: super::super::pm_host::MissingUnit,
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
        let missing = super::super::pm_host::MissingUnit::record(world, missing);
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

    pub(super) fn decode(part: SavedPart, file: &mut dyn FileIn) -> Result<Self, i32> {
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

    pub(super) fn stage(self, manager: &mut PathManager, queue: &mut crate::world::game_hooks::LoadQueue) {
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
