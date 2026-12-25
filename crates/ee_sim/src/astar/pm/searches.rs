//! The searches: how one is begun, run and finished.

use super::*;

impl PathManager {
    // ---- the requests

    /// `FinishPath` on the node's machine and unit (pm_bounded.rs).
    pub(super) fn finish_path(&mut self, host: &mut dyn PathHost, n: u32, sim_world: &mut crate::World) {
        use super::super::path_search::{TileResult, TileWalker};
        let machine = self.node(n).path_machine.expect("a started tile search");
        let Node { unit: id, unnamed, .. } = *self.node(n);
        let walker = if unnamed.is_some() { TileWalker::Short(unnamed) } else { TileWalker::Held(id) };
        let Some(generation) = self.live_generation(host) else {
            self.during_callback(
                host,
                |host, sim_world| super::super::pm_bounded::finish_path(host, machine, walker, sim_world),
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
                |host, sim_world| super::super::pm_bounded::deliver(host, machine, result, sim_world),
                sim_world,
            );
        }
    }

    /// Only unit paths can insert goals and reenter. A group request can
    /// be completed in the same borrow that releases its search.
    pub(super) fn finish_graph(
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
                    target.unit = super::super::pm_host::resolve(world, held);
                }
                if target.unit.is_none() && generation.is_some() {
                    return None;
                }
                super::super::graph_search::GraphDelivery::prepare(world, machine, target)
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
    pub(super) fn finish_queued_request(&mut self, world: &mut crate::World, action: Expansion) -> bool {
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
    pub(super) fn launch_graph(
        &mut self,
        host: &mut dyn PathHost,
        machine: GraphSearchId,
        start: GraphStart,
        revs: i64,
        sim_world: &mut crate::World,
    ) -> Option<((i32, i32), bool)> {
        use super::super::graph_search::{FirstRun, GraphSearch};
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

    pub(super) fn launch_short(
        &mut self,
        host: &mut dyn PathHost,
        request: super::super::path_search::ShortPath,
        sim_world: &mut crate::World,
    ) -> Option<(bool, (i32, i32))> {
        use super::super::path_search::ShortStep;
        use super::super::pm_bounded::try_short_path;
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

    pub(super) fn launch_tile(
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
    pub(super) fn start_graph_path(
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
        modifier: Option<super::super::modifier_obj::GraphPlanner>,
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

    pub(super) fn start_unit_path(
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
                    player: player.into(),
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
            let short = super::super::path_search::ShortPath {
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

    pub(super) fn resume_unit_path(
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

    pub(super) fn resume_pending(&mut self, host: &mut dyn PathHost, remaining: usize, sim_world: &mut crate::World) {
        for i in (0..remaining).rev() {
            let p = self.pending[i];
            self.resume_unit_path(host, PathWalker::Saved(p.unit), PathOrigin::Pending { to: (p.x, p.y) }, sim_world);
        }
        self.pending.clear();
    }

    // ---- the updates

    pub(super) fn retired(&self) -> bool {
        self.installation.as_ref().is_some_and(|w| w.strong_count() == 0)
    }
}
