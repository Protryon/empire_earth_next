//! The searches' stand-ins.

use super::*;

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
        (unit.expect("a fixture unit").fixture_tag() - UNIT) as u32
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
            PathWalker::Saved(id) => unit(id.raw() as usize),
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
            UnitSearch::Graph { player: crate::ids::PlayerId::new(1).unwrap(), count: 10 }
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
                history: Some(crate::astar::pm_record::RequestStamp::from_record(id, self.time as u32)),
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
