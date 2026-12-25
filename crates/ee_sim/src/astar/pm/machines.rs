//! The nodes and search machines, and the spare ones.

use super::*;

impl PathManager {
    pub fn node(&self, n: u32) -> &Node {
        &self.nodes[n as usize]
    }

    pub(super) fn node_mut(&mut self, n: u32) -> &mut Node {
        &mut self.nodes[n as usize]
    }

    /// Resolve the unit and acquire any queue references only if this
    /// manager survived the preceding release. Keep the queues detached.
    pub(in crate::astar) fn path_unit_id(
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
                result = Some(super::super::pm_host::bind_unit(world, unit, binding));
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
    pub(in crate::astar) fn begin_unit_path(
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
    pub(super) fn holds(&self, n: u32, unit: Option<UnitHandle>, id: u32) -> bool {
        let node = self.node(n);
        node.unit == id && (id != EE_PATH_NO_UNIT || unit == node.unnamed)
    }

    pub(super) fn live_generation(&self, _host: &dyn PathHost) -> Option<Weak<()>> {
        #[cfg(test)]
        if _host.uses_fixture_units() {
            return None;
        }
        self.installation.clone()
    }

    pub(super) fn release_unit(&mut self, host: &mut dyn PathHost, n: u32, sim_world: &mut crate::World) {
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
                let unit = super::super::pm_host::resolve_walker(world, id, unnamed);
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
    pub(super) fn cancel_node_auto_path(&mut self, host: &mut dyn PathHost, node: u32, sim_world: &mut crate::World) {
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
        let mut missing = super::super::pm_host::MissingUnit::default();
        self.publish(
            host.session(),
            destination,
            |world, manager| {
                let unit = super::super::pm_host::resolve(world, held);
                let id = super::super::pm_host::unit_id_in(world, unit);
                if id == EE_PATH_NO_UNIT {
                    missing = super::super::pm_host::MissingUnit::record(world, unit);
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

    pub(super) fn take_node(&mut self) -> u32 {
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
    pub(super) fn new_node(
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
    pub(super) fn release_node(&mut self, host: &mut dyn PathHost, n: u32, sim_world: &mut crate::World) {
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
    pub(super) fn free_nodes(&mut self, host: &mut dyn PathHost, sim_world: &mut crate::World) {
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
                            let unit = super::super::pm_host::resolve_walker(world, id, unnamed);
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
    pub(super) fn new_graph_machine(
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
    pub(super) fn new_path_machine(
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

    pub(super) fn retire_in(
        &mut self,
        world: &mut crate::World,
        end: MachineEnd,
        search: SearchId,
        node: Option<u32>,
        keep: bool,
    ) -> Option<Retirement> {
        let last = match search {
            SearchId::Tile(id) => super::super::path_search::Searches::retire(world, id, keep)
                .map(|(last, search)| Retirement::Machine(last, ReleasedSearch::Tile(id, search))),
            SearchId::Graph(id) => {
                if let MachineEnd::FinishRequest(request) = end {
                    super::super::graph_search::GraphSearch::finish_request(world, id, request);
                }
                super::super::graph_search::GraphSearch::retire(world, id, keep)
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
            let unit = super::super::pm_host::resolve_walker(world, id, unnamed);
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
    pub(super) fn retire_machine(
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
}
