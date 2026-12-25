//! The path manager's graph searches whole (`EEAIAStarGraphMachine<EEAIAStarGraphStorage, EEAIAStarPathGraphGoal,
//! EEAIPathSubSector>`, its `EEGraphPathMachine`): the machine's members, the node storage and the goal (with
//! `EEAIAStarGraphGoalBase`) as one object over the sub sectors, by their graph handle. The search owns the goal and
//! the immutable route planner settings. Host unit and sub-sector handles stay opaque.
//!
//! Each expansion borrows one world for all topology, terrain and planner reads.
//! Only final unit releases and path delivery can reenter during a graph edit.

use super::pm_apply::{RouteAction, UnitRoute};
use super::search_pool::{ArenaOrigin, GraphSearchId, Machine, Pool};
use crate::astar::continent_grid::TilePoint;
use crate::astar::flood::capture_graph_storage;
use crate::astar::graph::{self, GraphHost, GraphKind, GraphMachineState, GraphNodeView, GraphStorage, Obj};
use crate::astar::kinds::MachineType;
use crate::astar::kinds::{mask_index, TileKind};
use crate::astar::modifier_obj::{self, GraphPlanner};
use crate::astar::pm::SearchSession;
use crate::astar::pm::*;
use crate::astar::pm_host::{neighbors, sector};
use crate::astar::pm_record::PathRecord;
use crate::astar::search_note::*;
use crate::ids::{PathRequestId, PlayerId, RecordedPlayer, SavedUnitId, UnitHandle};
use crate::world::game_hooks::GameWorld;
use std::ops::ControlFlow;

/// The goal's flags (`mSearchFailed`, `mB31`, `mAcceptNearest`, `mB33`, `mB34`, `mTookNearest`).
#[path = "graph_checkpoint.rs"]
mod checkpoint;

const FAILED: usize = 0;
const ACCEPT_NEAREST: usize = 2;
const TOOK_NEAREST: usize = 5;

/// `EEAIAStarPathGraphGoal`'s members with its base's.
#[derive(Clone, Copy, Debug)]
pub struct EeAStarGraphGoalRec {
    /// `mStartTile`, `mGoalTile`
    pub start: TilePoint,
    pub goal: TilePoint,
    pub player_id: RecordedPlayer,
    /// `mRevLimit`, `mMaxRevs` (-1: none)
    pub rev_limit: i32,
    pub max_revs: i32,
    pub goal_sector: i32,
    pub start_sector: i32,
    /// `mSearchFailed`, `mB31`, `mAcceptNearest`, `mB33`, `mB34`, `mTookNearest`
    pub flags: [bool; 6],
    pub point38: TilePoint,
    /// the goal sub sector's sector center (`Prepare`)
    pub point40: TilePoint,
    /// The referenced unit.
    pub unit: Option<UnitHandle>,
    /// `mFrom`, `mTo` (`EEAIPathSubSector*`)
    pub from: Obj,
    pub to: Obj,
    /// `mPathFlags` (`EECPASGFlags`: the player, the passable sub sector kinds)
    pub flags_player: i32,
    pub path_flags: [bool; 17],
    pub l70: i32,
}

impl EeAStarGraphGoalRec {
    pub(crate) fn new() -> EeAStarGraphGoalRec {
        EeAStarGraphGoalRec {
            start: TilePoint::default(),
            goal: TilePoint::default(),
            player_id: PlayerId::GAIA.into(),
            rev_limit: -1,
            max_revs: -1,
            goal_sector: 0,
            start_sector: 0,
            flags: [false; 6],
            point38: TilePoint::default(),
            point40: TilePoint::default(),
            unit: None,
            from: None,
            to: None,
            flags_player: 0,
            path_flags: [false; 17],
            l70: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SubSector {
    pub id: i32,
    pub kind: Option<TileKind>,
    pub neighbors: u32,
    pub center: (i32, i32),
    pub links: usize,
    pub sector: Obj,
}

#[derive(Clone, Copy, Debug)]
pub struct GraphEnd {
    pub tile: (i32, i32),
    pub handle: Obj,
    pub center: TilePoint,
    pub id: i32,
}

pub trait GraphWorld: SearchSession {
    fn release_graph_unit(&mut self, unit: UnitHandle, sim_world: &mut crate::World);
    #[cfg(test)]
    fn fixture_ends(&self, world: &crate::World, tiles: [Tile; 2]) -> [GraphEnd; 2] {
        super::pm_host::graph_ends(world, tiles)
    }
}

/// One graph search.
#[derive(Debug)]
pub struct GraphSearch {
    notes: Notes,
    pub machine_type: MachineType,
    /// `mNodeCount`
    node_count: i32,
    st: GraphStorage,
    pub m: GraphMachineState,
    goal: EeAStarGraphGoalRec,
    modifier: Option<GraphPlanner>,
}

struct Hooks<'a> {
    notes: &'a mut Notes,
    m: &'a mut GraphMachineState,
    goal: &'a mut EeAStarGraphGoalRec,
    modifier: Option<&'a GraphPlanner>,
    world: &'a crate::World,
}

impl Hooks<'_> {
    fn g(&self) -> EeAStarGraphGoalRec {
        *self.goal
    }
    fn id(&mut self, o: Obj) -> i32 {
        sector(self.world, o).id
    }
}

impl GraphHost for Hooks<'_> {
    fn start_object(&mut self) -> Obj {
        let from = self.g().from;
        let id = if from.is_some() { self.id(from) } else { -1 };
        self.notes.answer(NoteKind::GraphStart, [0, 0, 0, 0, 0], id);
        from
    }
    fn goal_id(&mut self) -> i32 {
        let to = self.g().to;
        // `mTo->GetID()`: an unsigned short
        i32::from(self.id(to) as u16)
    }
    fn estimate(&mut self, from: TilePoint, to: TilePoint) -> i32 {
        let e = from
            .x
            .wrapping_sub(to.x)
            .wrapping_abs()
            .wrapping_add(from.y.wrapping_sub(to.y).wrapping_abs())
            .wrapping_mul(10);
        self.notes.answer(NoteKind::GraphEstimate, [from.x, from.y, to.x, to.y, 0], e)
    }
    fn is_goal_node(&mut self, node: Option<&GraphNodeView>) -> bool {
        let g = self.g();
        let result = match node {
            None => true,
            Some(n) => {
                let to = g.to;
                if n.object == to {
                    true
                } else {
                    let s = sector(self.world, n.object);
                    if s.center.0.wrapping_sub(g.point40.x).wrapping_abs() <= 1
                        && s.center.1.wrapping_sub(g.point40.y).wrapping_abs() <= 1
                        && neighbors(self.world, n.object).contains(&to)
                    {
                        let kind = sector(self.world, to).kind;
                        !g.path_flags[mask_index(kind)]
                    } else {
                        false
                    }
                }
            }
        };
        self.notes.flag(NoteKind::GraphGoalNode, [node.map_or(-1, |n| n.index), 0, 0, 0, 0], result)
    }
    fn object_id(&mut self, object: Obj) -> i32 {
        self.id(object)
    }
    fn num_neighbors(&mut self, object: Obj) -> u32 {
        sector(self.world, object).neighbors
    }
    fn neighbor(&mut self, object: Obj, i: u32) -> Obj {
        neighbors(self.world, object).get(i as usize).copied().flatten()
    }
    fn graph_location(&mut self, object: Obj) -> TilePoint {
        let (x, y) = sector(self.world, object).center;
        TilePoint { x, y }
    }
    fn can_enter(&mut self, neighbor: Obj, from: Obj) -> bool {
        let g = self.g();
        let result = if let Some(m) = self.modifier {
            m.graph_can_enter(self.world, &g, neighbor, from)
        } else {
            // AcceptNeighbor: a passable kind (or a gate open to the player), then a passable link from `from`
            let s = sector(self.world, neighbor);
            let pass = g.path_flags[mask_index(s.kind)];
            let links = from.is_some() && s.links > 0;
            if (!pass && s.kind == Some(TileKind::Gate)) || (pass && links) {
                let world = self.world;
                let areas = world.areas();
                if let Some(dest) = areas.sub_object(neighbor) {
                    (pass || crate::astar::sub_sector_pass::GateCheck::Path.allows(world, dest, g.player_id.slot()))
                        && (!links || modifier_obj::has_passable_link(areas, &g.path_flags, &dest.rec, from))
                } else {
                    pass
                }
            } else {
                pass
            }
        };
        let (n, f) = (self.id(neighbor), self.id(from));
        self.notes.flag(NoteKind::GraphEnter, [n, f, 0, 0, 0], result)
    }
    fn step_cost(&mut self, parent: &GraphNodeView, object: Obj) -> i32 {
        let cost = if let Some(m) = self.modifier {
            m.graph_cost(self.world, parent.object, object)
        } else {
            // the default: 1 inside one sector, else 10 straight or 14 diagonal between the sectors' centers
            let (a, b) = (sector(self.world, parent.object), sector(self.world, object));
            if a.sector != b.sector {
                if a.center.0 == b.center.0 || a.center.1 == b.center.1 {
                    10
                } else {
                    14
                }
            } else {
                1
            }
        };
        let id = self.id(object);
        self.notes.answer(NoteKind::GraphCost, [parent.index, id, 0, 0, 0], cost)
    }
    fn search_done(&mut self, current: Option<&GraphNodeView>, has_open: bool) {
        let mut g = self.g();
        let mut found = false;
        match current {
            None => {
                if !has_open {
                    g.flags[FAILED] = true;
                    g.flags[TOOK_NEAREST] = g.flags[ACCEPT_NEAREST];
                }
            }
            Some(n) => {
                if n.tile.x.wrapping_sub(g.goal.x).wrapping_abs() <= 1
                    && n.tile.y.wrapping_sub(g.goal.y).wrapping_abs() <= 1
                {
                    g.flags[FAILED] = false;
                    g.flags[TOOK_NEAREST] = g.flags[ACCEPT_NEAREST];
                    found = n.index == g.start_sector;
                }
            }
        }
        if !g.flags[FAILED] {
            g.flags[FAILED] = !found && self.m.revs >= g.max_revs;
        }
        self.goal.flags[FAILED] = g.flags[FAILED];
        self.goal.flags[TOOK_NEAREST] = g.flags[TOOK_NEAREST];
        self.notes.answer(
            NoteKind::GraphSearchDone,
            [i32::from(g.flags[FAILED]), i32::from(g.flags[TOOK_NEAREST]), 0, 0, 0],
            0,
        );
    }
    fn search_failed(&mut self) -> bool {
        self.g().flags[FAILED]
    }
    fn rev_limit(&mut self) -> i32 {
        self.g().rev_limit
    }
    fn max_revs(&mut self) -> i32 {
        self.g().max_revs
    }
    fn start_tile(&mut self) -> TilePoint {
        self.g().start
    }
    fn goal_tile(&mut self) -> TilePoint {
        self.g().goal
    }
    fn state(&mut self) -> GraphMachineState {
        *self.m
    }
    fn set_state(&mut self, state: &GraphMachineState) {
        *self.m = *state;
    }
}

impl GraphSearch {
    /// `new EEGraphPathMachine(type, node count)`
    pub fn new(machine_type: MachineType, node_count: i32) -> GraphSearch {
        GraphSearch {
            notes: Default::default(),
            machine_type,
            node_count,
            st: GraphStorage::new(GraphKind::Hashed),
            m: GraphMachineState::default(),
            goal: EeAStarGraphGoalRec::new(),
            modifier: None,
        }
    }

    /// A standalone planner-free request on a static graph can be rebuilt
    /// from its original budget. Influence and wall planners require live
    /// player state and cannot use this checkpoint path.
    pub(crate) fn plain_budget(world: &crate::World, machine: GraphSearchId) -> Option<(MachineType, i32)> {
        let search = world.graph_searches.get(machine)?;
        (search.modifier.is_none()
            && search.goal.unit.is_none()
            && search.goal.max_revs > 0
            && search.goal.rev_limit > 0)
            .then_some((search.machine_type, search.goal.max_revs))
    }

    pub fn goal(&self) -> EeAStarGraphGoalRec {
        self.goal
    }
    fn goal_mut(&mut self) -> &mut EeAStarGraphGoalRec {
        &mut self.goal
    }

    pub(super) fn grow_limit(&mut self) {
        if (self.goal.rev_limit as u32) < STEP_BUDGET as u32 {
            self.goal.rev_limit += 1;
        }
    }

    pub(super) fn resume_queued(world: &mut crate::World, h: GraphSearchId, complete: bool) -> Option<(bool, i64)> {
        Self::advance_queue(
            world,
            h,
            |search| CaptureRun::quiet(&search.notes),
            |world, search, mut cap| {
                if complete {
                    search.goal_mut().rev_limit = -1;
                }
                let running = search.expand(world, &mut cap);
                if running && !complete {
                    search.grow_limit();
                }
                (running, i64::from(search.m.steps))
            },
        )
    }

    /// Group routes end in request storage. No goal is inserted and no
    /// callback can observe the search between delivery and retirement.
    pub(super) fn finish_request(world: &mut crate::World, h: GraphSearchId, request: Option<PathRequestId>) {
        let Some(request) = request else { return };
        let Some(search) = world.graph_searches.get_mut(h) else { return };
        let path = search.path();
        let from = search.goal.from;
        super::pm_apply::finish_request_in(world, request, &path, from);
    }

    /// Preserve the detached search until the last walker's destructor
    /// returns. Its handle is not eligible for reuse during the callback.
    pub(super) fn retire(
        world: &mut crate::World,
        h: GraphSearchId,
        keep: bool,
    ) -> Option<(crate::units::FinalRelease, Box<Self>)> {
        let walker = world.graph_searches.get(h)?.goal.unit;
        if let Some(last) = crate::units::FinalRelease::take(world, walker) {
            let (_, machine) = world.graph_searches.take(h)?;
            return Some((last, Box::new(machine)));
        }
        if keep {
            world.graph_searches.get_mut(h)?.reset_spare();
        } else {
            world.graph_searches.take(h);
        }
        None
    }

    pub(super) fn reset_spare(&mut self) {
        self.goal.unit = None;
        self.reset();
        self.m.found = false;
    }

    /// Release ordinary holders while the machine is detached. A last
    /// holder belongs to the unit destructor, which must run outside the borrow.
    fn unbind(&mut self, world: &mut crate::World) -> Option<UnitHandle> {
        let unit = self.goal.unit.take()?;
        (!super::pm::release_machine_holder(world, unit)).then_some(unit)
    }

    fn bind(&mut self, world: &mut crate::World, unit: Option<UnitHandle>) {
        if let Some(id) = world.units().id_of_handle(unit) {
            world.units_mut().add_holder(id);
        }
        self.goal.unit = unit;
    }

    /// Reset the nodes and goal after detaching the unit. mFound stays.
    fn reset(&mut self) {
        self.st.reset_nodes();
        {
            let g = self.goal_mut();
            g.start = TilePoint::default();
            g.goal = TilePoint::default();
            g.max_revs = -1;
            g.rev_limit = -1;
            g.goal_sector = 0;
            g.start_sector = 0;
            g.player_id = PlayerId::GAIA.into();
            g.flags = [false; 6];
        }
        self.modifier = None;
        let g = self.goal_mut();
        g.l70 = 0;
        g.from = None;
        g.to = None;
        g.path_flags = [false; 17];
        g.flags_player = 0;
    }

    /// Run a single graph expansion without a session or any callbacks.
    /// The caller commits the accumulated ASGR record after releasing the world.
    fn expand(&mut self, world: &crate::World, cap: &mut CaptureRun) -> bool {
        let g = self.goal();
        if cap.on() {
            cap.i32(self.machine_type.raw());
            cap.bool(self.m.found);
            cap.bool(g.flags[ACCEPT_NEAREST]);
            cap.i32(g.start.x);
            cap.i32(g.start.y);
            cap.i32(g.goal.x);
            cap.i32(g.goal.y);
            cap.i32(g.start_sector);
            cap.i32(g.goal_sector);
            cap.i32(g.player_id.number() as i32);
            cap.i32(g.rev_limit);
            cap.i32(g.max_revs);
            cap.i32(self.node_count);
        }
        let fresh = !self.m.found;
        if fresh {
            self.m.num_runs = 0;
            self.m.revs = 0;
            self.st.init(self.node_count);
            // Prepare: the unit's terrain flags, the goal sub sector's sector center
            #[cfg(not(test))]
            if let Some(unit) = self.goal.unit {
                if crate::units::rec::unit_class_handle_in(world, unit).is_some() {
                    self.goal.path_flags = crate::units::gather_spot::unit_terrain_flags_in(world, unit);
                }
            }
            let center = sector(world, self.goal.to).center;
            self.goal.point40 = TilePoint { x: center.0, y: center.1 };
        }
        {
            let mut hooks = Hooks {
                notes: &mut self.notes,
                m: &mut self.m,
                goal: &mut self.goal,
                modifier: self.modifier.as_ref(),
                world,
            };
            if fresh {
                graph::start(&mut self.st, &mut hooks);
            }
            graph::expand(&mut self.st, &mut hooks);
        }
        if cap.on() {
            let g = self.goal();
            cap.bool(self.m.found);
            cap.i32(self.m.revs);
            cap.i32(self.m.steps);
            cap.i32(self.m.num_runs);
            cap.i32(self.m.tile.x);
            cap.i32(self.m.tile.y);
            cap.i32(self.m.sector);
            cap.bool(g.flags[FAILED]);
            cap.bool(g.flags[TOOK_NEAREST]);
            capture_graph_storage(cap, &self.st);
            cap.finish(&mut self.notes);
        }
        self.m.found
    }

    /// The found path's node indices (`GetPath`).
    pub fn path(&mut self) -> Vec<i32> {
        let mut out = Vec::new();
        if let Some((_, index)) = self.st.first_path_node() {
            out.push(index);
            while let Some((_, index)) = self.st.next_path_node() {
                out.push(index);
            }
        }
        out
    }

    fn claim(
        world: &mut crate::World,
        spares: &mut std::collections::VecDeque<GraphSearchId>,
        spec: GraphSpec,
    ) -> (GraphSearchId, Self) {
        while let Some(h) = spares.pop_back() {
            let Some((h, mut machine)) = world.graph_searches.take(h) else { continue };
            // Only unbound machines enter the spare pool.
            debug_assert_eq!(machine.goal.unit, None);
            if machine.st.count == spec.count {
                machine.machine_type = spec.kind;
                return (h, machine);
            }
        }
        let mut machine = GraphSearch::new(spec.kind, spec.count);
        (machine.reserve_handle(world), machine)
    }

    /// Prepare the derived table once, whether starting a new search or
    /// resuming a saved frontier. Expansion only reads the current values.
    fn bind_planner(&mut self, world: &mut crate::World, planner: Option<GraphPlanner>) {
        if matches!(planner, Some(GraphPlanner::EnemyAvoidance(_))) && world.standalone_match() {
            let _ = crate::cp::influence::EeCpInfluence::ensure_installed(world);
        }
        self.modifier = planner;
    }

    fn initialize(
        &mut self,
        world: &mut crate::World,
        args: GraphStart,
        ends: [GraphEnd; 2],
        requested: i64,
    ) -> ([Tile; 2], GraphBudget) {
        debug_assert_eq!(self.goal.unit, None);
        self.reset();
        self.bind(world, args.target.unit);
        self.bind_planner(world, args.modifier);
        let tiles = self.start(args, ends);
        let budget = self.start_budget(world, tiles, args.target.request, requested);
        (tiles, budget)
    }

    fn set_start_budget(
        &mut self,
        world: &mut crate::World,
        args: GraphStart,
        requested: i64,
        history: &PathRecord,
    ) -> Tile {
        let ends = super::pm_host::graph_ends(world, args.tiles);
        let ([_, to], budget) = self.initialize(world, args, ends, requested);
        self.goal_mut().max_revs = budget.limit(to, history);
        to
    }

    /// Group requests have no previous unit path to cancel. Claim and
    /// expand inside admission unless an ASGR writer needs queue access.
    pub(super) fn quiet_group(
        world: &mut crate::World,
        spares: &mut std::collections::VecDeque<GraphSearchId>,
        spec: GraphSpec,
        args: GraphStart,
        requested: i64,
        history: &PathRecord,
    ) -> Option<(GraphSearchId, Tile, bool)> {
        debug_assert_eq!(args.target.unit, None);
        let mut capture = CaptureRun::without_writer(Some(&world.shared.recording))?;
        let (machine, mut search) = Self::claim(world, spares, spec);
        let to = search.set_start_budget(world, args, requested, history);
        let running = search.expand(world, &mut capture);
        world.graph_searches.restore(machine, search);
        Some((machine, to, running))
    }

    /// The initial expansion has a fixed limit. Unlike a queued resume it
    /// does not grow the budget until the next pass. A writer must see
    /// the search out of the pool until the queues are reclaimed.
    pub(super) fn launch(
        world: &mut crate::World,
        h: GraphSearchId,
        args: GraphStart,
        requested: i64,
        history: &PathRecord,
    ) -> Option<FirstRun> {
        let (_, mut search) = world.graph_searches.take(h)?;
        let to = search.set_start_budget(world, args, requested, history);
        let mut capture = CaptureRun::begin(&mut search.notes);
        let running = search.expand(world, &mut capture);
        let trace = if capture.on() {
            Some(GraphTrace { search: Box::new(search), capture })
        } else {
            world.graph_searches.restore(h, search);
            None
        };
        Some(FirstRun { to, running, trace })
    }

    fn start_budget(
        &mut self,
        world: &crate::World,
        tiles: [Tile; 2],
        request: Option<PathRequestId>,
        requested: i64,
    ) -> GraphBudget {
        if let Some(request) = request {
            let request = super::request::get_in(world, request).expect("live path request handle");
            self.goal.flags_player = request.r.flags_player;
            self.goal.path_flags = request.r.flags;
        }
        if requested > 0 {
            return GraphBudget::Fixed(requested as i32);
        }
        let [from, to] = tiles;
        let distance =
            crate::astar::pm_host::tile_distance((from.0.into(), from.1.into()), (to.0.into(), to.1.into())) as i32;
        let destination = crate::astar::pm_host::sub_sector_at(world, to);
        let kind = world.areas().sub(destination).and_then(|s| s.kind);
        let citizen = crate::world::UnitView::from_world_handle(world, self.goal.unit)
            .filter(|u| u.player_in(world).is_some_and(|p| p.has_computer_player()) && u.complex_fields().is_citizen)
            .and_then(|u| SavedUnitId::from_record(u.id() as i32));
        let allowed = self.goal.path_flags[mask_index(kind)];
        let Some(citizen) = citizen else {
            return GraphBudget::Fixed(crate::astar::path_splice::graph_revs(distance, allowed, false));
        };
        let mut since = world.game_time_ms();
        if since > 4000 {
            since -= 4000;
        }
        GraphBudget::History { distance, allowed, citizen, since }
    }

    fn start(&mut self, args: GraphStart, [start, end]: [GraphEnd; 2]) -> [Tile; 2] {
        if !args.unlimited {
            self.goal_mut().rev_limit = 0xf;
        }
        let (from, to) = (start.handle, end.handle);
        let (from_center, to_center) = (start.center, end.center);
        let (from_id, to_id) = (start.id, end.id);
        let g = self.goal_mut();
        g.start = from_center;
        g.goal_sector = from_id;
        g.goal = to_center;
        g.start_sector = to_id;
        g.point38 = to_center;
        g.from = from;
        g.to = to;
        g.player_id = args.player;
        self.m.tile = to_center;
        self.m.sector = to_id;
        [start.tile, end.tile]
    }

    /// The saved game's record (`EESaveGraphMachine`) when a load can make every part of it.
    fn save(&self, world: &crate::World, out: &mut EePathSavedGraph, storage: &mut Vec<u8>) -> bool {
        let g = self.goal();
        let kind = self.modifier.as_ref().map_or(modifier_obj::SAVED_NONE, |m| m.save(out));
        let sectors = super::pm_host::sub_sectors_in(world);
        let object = &mut |k: i32| sectors.get(k as usize).copied().flatten();
        if i64::from(self.node_count) != sectors.len() as i64 + 1 || !self.st.objects_match(object) {
            return false;
        }
        out.machine = [
            self.m.tile.x,
            self.m.tile.y,
            self.machine_type.raw(),
            self.m.revs,
            self.m.num_runs,
            self.m.steps,
            self.m.sector,
            self.node_count,
            self.st.count,
        ];
        out.found = self.m.found;
        let unit = if g.unit.is_none() { -1 } else { super::pm_host::unit_id_in(world, g.unit) as i32 };
        let id = |s: Obj| if s.is_none() { -1 } else { sector(world, s).id };
        let (from, to) = (id(g.from), id(g.to));
        out.goal = [
            g.start.x,
            g.start.y,
            g.goal.x,
            g.goal.y,
            g.point38.x,
            g.point38.y,
            g.point40.x,
            g.point40.y,
            g.player_id.number() as i32,
            g.rev_limit,
            g.max_revs,
            g.goal_sector,
            g.start_sector,
            g.l70,
            unit,
            from,
            to,
        ];
        out.flags = g.flags;
        out.path_flags_player = g.flags_player;
        out.path_flags = g.path_flags;
        out.modifier = kind as i32;
        *storage = self.st.to_bytes();
        true
    }

    /// Load storage after releasing any previous unit. Saved node IDs use
    /// the sector table as it stands after that release.
    fn load_storage(&mut self, world: &crate::World, s: &EePathSavedGraph, bytes: &[u8]) -> bool {
        let table = super::pm_host::sub_sectors_in(world);
        let loaded = GraphStorage::from_bytes(self.st.kind, bytes, &mut |k| table.get(k as usize).copied().flatten());
        let count = table.len() as i32 + 1;
        let Some(loaded) = loaded.filter(|st| s.machine[8] == count && st.fits(count)) else {
            return false;
        };
        self.st = loaded;
        self.m.tile = TilePoint { x: s.machine[0], y: s.machine[1] };
        self.m.revs = s.machine[3];
        self.m.num_runs = s.machine[4];
        self.m.steps = s.machine[5];
        self.m.sector = s.machine[6];
        self.m.found = s.found;
        {
            let g = self.goal_mut();
            g.start = TilePoint { x: s.goal[0], y: s.goal[1] };
            g.goal = TilePoint { x: s.goal[2], y: s.goal[3] };
            g.player_id = RecordedPlayer::from_record(s.goal[8] as u32);
            g.rev_limit = s.goal[9];
            g.max_revs = s.goal[10];
            g.goal_sector = s.goal[11];
            g.start_sector = s.goal[12];
            g.flags = s.flags;
            g.point38 = TilePoint { x: s.goal[4], y: s.goal[5] };
            g.point40 = TilePoint { x: s.goal[6], y: s.goal[7] };
        }
        true
    }

    fn restore_endpoints(&mut self, world: &crate::World, s: &EePathSavedGraph) {
        let table = super::pm_host::sub_sectors_in(world);
        let [from, to] = [s.goal[15], s.goal[16]].map(|k| table.get(k as usize).copied().flatten());
        let g = self.goal_mut();
        g.from = from;
        g.to = to;
        g.flags_player = s.path_flags_player;
        g.path_flags = s.path_flags;
        g.l70 = s.goal[13];
    }
}

/// A graph search's members as the path manager's dumps and its PMRQ capture read them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarGraphSearchInfo {
    pub machine_type: MachineType,
    pub revs: i32,
    pub steps: i32,
    pub found: bool,
    pub max_revs: i32,
    pub rev_limit: i32,
}

pub(crate) type Searches = Pool<GraphSearchId, GraphSearch>;

impl Machine for GraphSearch {
    type Id = GraphSearchId;
    const CAPTURE_TAG: u32 = TAG_GRAPH_RUN;

    fn pool(world: &mut crate::World) -> &mut Pool<Self::Id, Self> {
        &mut world.graph_searches
    }

    fn reserve_handle(&mut self, world: &mut crate::World) -> GraphSearchId {
        self.notes = Notes::new(world.shared.recording.clone());
        world.graph_searches.reserve()
    }
}

#[cfg(test)]
fn configure<R>(
    owner: &dyn GameWorld,
    h: GraphSearchId,
    edit: impl FnOnce(&mut crate::World, &mut GraphSearch) -> R,
    sim_world: &mut crate::World,
) -> Option<R> {
    GraphSearch::phase(
        owner,
        |world| world.graph_searches.take(h),
        |world, _, mut search| {
            let result = edit(world, &mut search);
            (Some(search), result)
        },
        sim_world,
    )
}

/// Bind endpoints and storage in the same edit as the reset. If a unit
/// destructor reenters the manager, keep this machine out of the pool and
/// resolve the new endpoints only after that callback returns.
fn reset_search<T: GraphWorld, R>(
    host: &mut T,
    h: GraphSearchId,
    bind: impl Fn(&T, &mut crate::World, &mut GraphSearch) -> R,
    sim_world: &mut crate::World,
) -> Option<R> {
    use std::ops::ControlFlow::{Break, Continue};
    let mut detached = None;
    loop {
        let result = GraphSearch::phase(
            host.session(),
            |world| detached.take().or_else(|| world.graph_searches.take(h)),
            |world, handle, mut machine| {
                if let Some(unit) = machine.unbind(world) {
                    return (None, Continue((unit, handle, machine)));
                }
                machine.reset();
                let result = bind(host, world, &mut machine);
                (Some(machine), Break(result))
            },
            sim_world,
        )?;
        match result {
            Break(result) => return Some(result),
            Continue((unit, handle, machine)) => {
                host.release_graph_unit(unit, sim_world);
                detached = Some((handle, machine));
            }
        }
    }
}

#[cfg(test)]
pub fn graph_search_info(owner: &dyn GameWorld, search: GraphSearchId) -> EeAStarGraphSearchInfo {
    owner.inspect(|world| graph_info_in(world, search))
}

pub(super) fn graph_info_in(world: &crate::World, search: GraphSearchId) -> EeAStarGraphSearchInfo {
    world
        .graph_searches
        .get(search)
        .map(|s| {
            let g = s.goal();
            EeAStarGraphSearchInfo {
                machine_type: s.machine_type,
                revs: s.m.revs,
                steps: s.m.steps,
                found: s.m.found,
                max_revs: g.max_revs,
                rev_limit: g.rev_limit,
            }
        })
        .unwrap_or_default()
}

type Tile = (i32, i32);
#[derive(Clone, Copy, Debug)]
pub struct GraphTarget {
    pub unit: Option<UnitHandle>,
    pub request: Option<PathRequestId>,
}

#[derive(Clone, Copy, Debug)]
pub struct GraphStart {
    pub target: GraphTarget,
    pub modifier: Option<GraphPlanner>,
    pub tiles: [Tile; 2],
    pub player: RecordedPlayer,
    pub unlimited: bool,
}
#[derive(Clone, Copy)]
pub struct GraphSpec {
    pub kind: MachineType,
    pub count: i32,
}
/// The destination's terrain and citizen identity belong to the search
/// publication. Queue history must be checked after the manager returns
/// from callbacks that can modify it.
pub enum GraphBudget {
    Fixed(i32),
    History { distance: i32, allowed: bool, citizen: SavedUnitId, since: u32 },
}

impl GraphBudget {
    pub(super) fn limit(self, to: Tile, record: &PathRecord) -> i32 {
        match self {
            Self::Fixed(revs) => revs,
            Self::History { distance, allowed, citizen, since } => {
                let repeated = record.repeated(citizen, to, since);
                crate::astar::path_splice::graph_revs(distance, allowed, repeated)
            }
        }
    }
}

pub(super) struct FirstRun {
    pub to: Tile,
    pub running: bool,
    pub trace: Option<GraphTrace>,
}

pub(super) struct GraphTrace {
    search: Box<GraphSearch>,
    capture: CaptureRun,
}

impl GraphTrace {
    pub(super) fn emit(self, world: &mut crate::World) -> Box<GraphSearch> {
        self.capture.commit_in(TAG_GRAPH_RUN, world);
        self.search
    }
}

pub enum GraphRun {
    #[cfg(test)]
    Start(i32),
    Resume,
    Complete,
}

pub enum GraphClaim<'a> {
    Fresh(GraphSpec),
    Saved(&'a SavedGraph, Option<super::request::NodeRequests>),
    #[cfg(test)]
    Fixture(GraphSpec, GraphLoad<'a>),
}

impl EePathSavedGraph {
    pub(super) fn valid_sectors(&self, world: &crate::World) -> bool {
        let table = super::pm_host::sub_sectors_in(world);
        self.machine[7] == (table.len() + 1) as i32
            && self.goal[15..=16].iter().all(|&id| id == -1 || table.get(id as usize).is_some_and(Option::is_some))
    }
}

impl<'a> GraphClaim<'a> {
    /// The walking unit can ask for another path if the separate goal
    /// unit, topology or planner cannot be restored.
    fn resolve(
        self,
        world: &crate::World,
        walker: &mut Option<UnitHandle>,
    ) -> Option<(GraphSpec, Option<GraphLoad<'a>>)> {
        match self {
            Self::Fresh(spec) => Some((spec, None)),
            Self::Saved(s, _) => {
                let resolve = |id: i32| {
                    if id == -1 {
                        return Some(None);
                    }
                    super::pm_host::saved_unit(world, SavedUnitId::new(id as u32)).map(Some)
                };
                *walker = resolve(s.unit)?;
                let unit = resolve(s.g.goal[14])?;
                if !s.g.valid_sectors(world) {
                    return None;
                }
                let modifier =
                    if s.g.modifier == EE_PATH_MODIFIER_NONE { None } else { Some(modifier_obj::from_saved(&s.g)?) };
                let spec = GraphSpec { kind: MachineType::new(s.g.machine[2]), count: s.g.machine[7] };
                Some((spec, Some(GraphLoad { modifier, unit, saved: &s.g, storage: &s.storage })))
            }
            #[cfg(test)]
            Self::Fixture(spec, load) => Some((spec, Some(load))),
        }
    }
}

pub struct GraphLoad<'a> {
    pub modifier: Option<GraphPlanner>,
    pub unit: Option<UnitHandle>,
    pub saved: &'a EePathSavedGraph,
    pub storage: &'a [u8],
}

/// The first waypoint is prepared before any host call. Only an actual
/// goal or movement notification needs to hold the graph outside World.
pub(super) struct GraphDelivery {
    generation: ArenaOrigin,
    machine: GraphSearchId,
    search: GraphSearch,
    unit: UnitHandle,
    route: UnitRoute,
}

impl GraphDelivery {
    fn reached(world: &crate::World, search: &GraphSearch) -> bool {
        i32::from(sector(world, search.goal.to).id as u16) == search.m.sector
    }

    fn begin(
        world: &mut crate::World,
        machine: GraphSearchId,
        mut search: GraphSearch,
        target: GraphTarget,
    ) -> (Option<GraphSearch>, ControlFlow<bool, (Self, RouteAction)>) {
        let path = search.path();
        if let Some(unit) = target.unit {
            if let Some(mut route) = UnitRoute::begin(world, unit, path) {
                if let Some(action) = route.next(world) {
                    let generation = ArenaOrigin::of(world);
                    let delivery = Self { generation, machine, search, unit, route };
                    return (None, ControlFlow::Continue((delivery, action)));
                }
            }
        } else if target
            .request
            .is_some_and(|request| !super::pm_apply::finish_request_in(world, request, &path, search.goal.from))
        {
            return (Some(search), ControlFlow::Break(false));
        }
        let reached = Self::reached(world, &search);
        (Some(search), ControlFlow::Break(reached))
    }

    pub(super) fn prepare(
        world: &mut crate::World,
        machine: GraphSearchId,
        target: GraphTarget,
    ) -> Option<(Self, RouteAction)> {
        let (_, search) = world.graph_searches.take(machine)?;
        let (quiet, result) = Self::begin(world, machine, search, target);
        if let Some(search) = quiet {
            world.graph_searches.restore(machine, search);
        }
        result.continue_value()
    }

    fn resume(self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> ControlFlow<bool, (Self, RouteAction)> {
        let Self { generation, machine, search, unit, mut route } = self;
        GraphSearch::phase(
            owner,
            |world| generation.matches(world).then_some((machine, search)),
            |world, _, search| {
                if let Some(action) = route.next(world) {
                    let delivery = Self { generation: generation.clone(), machine, search, unit, route };
                    return (None, ControlFlow::Continue((delivery, action)));
                }
                let reached = Self::reached(world, &search);
                (Some(search), ControlFlow::Break(reached))
            },
            sim_world,
        )
        .unwrap_or(ControlFlow::Break(false))
    }

    pub(super) fn run(mut self, owner: &dyn GameWorld, mut action: RouteAction, sim_world: &mut crate::World) -> bool {
        loop {
            if self.generation.retired() {
                return false;
            }
            action.deliver(owner, self.unit, sim_world);
            match self.resume(owner, sim_world) {
                ControlFlow::Break(reached) => return reached,
                ControlFlow::Continue(next) => (self, action) = next,
            }
        }
    }
}

pub trait GraphMachines {
    /// Return the claimed handle even on bad storage, so normal retirement
    /// can reclaim its slot and preserve the spare queue order.
    fn claim_graph(
        &mut self,
        spares: &mut std::collections::VecDeque<GraphSearchId>,
        source: GraphClaim<'_>,
        sim_world: &mut crate::World,
    ) -> ClaimedSearch<GraphSearchId>;
    #[cfg(test)]
    fn new_graph(&mut self, kind: MachineType, count: i32, sim_world: &mut crate::World) -> GraphSearchId {
        self.claim_graph(&mut Default::default(), GraphClaim::Fresh(GraphSpec { kind, count }), sim_world)
            .machine
            .expect("a new graph search")
    }
    fn delete_graph(&mut self, h: GraphSearchId, sim_world: &mut crate::World);
    fn run_graph(&mut self, h: GraphSearchId, run: GraphRun, sim_world: &mut crate::World) -> (bool, i64);
    #[cfg(test)]
    fn grow_graph_limit(&mut self, h: GraphSearchId, sim_world: &mut crate::World);
    fn reset_graph(&mut self, h: GraphSearchId, sim_world: &mut crate::World);
    fn release_graph(&mut self, h: GraphSearchId, sim_world: &mut crate::World);
    #[cfg(test)]
    fn start_graph(
        &mut self,
        h: GraphSearchId,
        args: GraphStart,
        requested: i64,
        sim_world: &mut crate::World,
    ) -> ([Tile; 2], GraphBudget);
    #[cfg(test)]
    fn apply_graph(&mut self, h: GraphSearchId, target: GraphTarget, sim_world: &mut crate::World) -> bool;
}
impl<T: GraphWorld> GraphMachines for T {
    fn claim_graph(
        &mut self,
        spares: &mut std::collections::VecDeque<GraphSearchId>,
        source: GraphClaim<'_>,
        sim_world: &mut crate::World,
    ) -> ClaimedSearch<GraphSearchId> {
        let binding = match &source {
            GraphClaim::Saved(_, binding) => *binding,
            _ => None,
        };
        let mut unit = None;
        let mut ready = false;
        let mut bound_unit = None;
        let machine = GraphSearch::phase(
            self.session(),
            |world| {
                let (spec, load) = source.resolve(world, &mut unit)?;
                let (h, mut machine) = GraphSearch::claim(world, spares, spec);
                ready = load.is_none_or(|input| {
                    // A spare never holds a walker, so reset cannot invalidate
                    // the bindings resolved at the start of this same edit.
                    machine.reset();
                    if !machine.load_storage(world, input.saved, input.storage) {
                        return false;
                    }
                    machine.bind(world, input.unit);
                    machine.bind_planner(world, input.modifier);
                    machine.restore_endpoints(world, input.saved);
                    true
                });
                if ready {
                    bound_unit = binding.and_then(|requests| requests.bind_saved(world, unit));
                }
                Some((h, machine))
            },
            |_, h, machine| (Some(machine), h),
            sim_world,
        );
        ClaimedSearch { unit, machine, ready, bound_unit }
    }
    fn delete_graph(&mut self, h: GraphSearchId, sim_world: &mut crate::World) {
        let last = GraphSearch::phase(
            self.session(),
            |world| world.graph_searches.take(h),
            |world, _, mut machine| (None, machine.unbind(world)),
            sim_world,
        );
        if let Some(Some(unit)) = last {
            self.release_graph_unit(unit, sim_world);
        }
    }
    fn run_graph(&mut self, h: GraphSearchId, run: GraphRun, sim_world: &mut crate::World) -> (bool, i64) {
        GraphSearch::run_phase(
            self.session(),
            |world| world.graph_searches.take(h),
            |world, search| {
                match run {
                    #[cfg(test)]
                    GraphRun::Start(limit) => search.goal_mut().max_revs = limit,
                    GraphRun::Complete => search.goal_mut().rev_limit = -1,
                    GraphRun::Resume => {}
                }
                let mut cap = CaptureRun::begin(&mut search.notes);
                let found = search.expand(world, &mut cap);
                ((found, i64::from(search.m.steps)), cap)
            },
            sim_world,
        )
        .unwrap_or_default()
    }
    #[cfg(test)]
    fn grow_graph_limit(&mut self, h: GraphSearchId, sim_world: &mut crate::World) {
        configure(self.session(), h, |_, s| s.grow_limit(), sim_world);
    }
    fn reset_graph(&mut self, h: GraphSearchId, sim_world: &mut crate::World) {
        reset_search(self, h, |_, _, _| (), sim_world);
    }
    fn release_graph(&mut self, h: GraphSearchId, sim_world: &mut crate::World) {
        reset_search(self, h, |_, _, s| s.m.found = false, sim_world);
    }
    #[cfg(test)]
    fn start_graph(
        &mut self,
        h: GraphSearchId,
        args: GraphStart,
        requested: i64,
        sim_world: &mut crate::World,
    ) -> ([Tile; 2], GraphBudget) {
        configure(
            self.session(),
            h,
            |world, search| {
                let ends = self.fixture_ends(world, args.tiles);
                search.initialize(world, args, ends, requested)
            },
            sim_world,
        )
        .unwrap_or((args.tiles, GraphBudget::Fixed(0)))
    }
    #[cfg(test)]
    fn apply_graph(&mut self, h: GraphSearchId, target: GraphTarget, sim_world: &mut crate::World) -> bool {
        match GraphSearch::phase(
            self.session(),
            |world| world.graph_searches.take(h),
            |world, handle, search| GraphDelivery::begin(world, handle, search, target),
            sim_world,
        ) {
            Some(ControlFlow::Continue((delivery, action))) => delivery.run(self.session(), action, sim_world),
            Some(ControlFlow::Break(reached)) => reached,
            None => false,
        }
    }
}

impl SavedGraph {
    pub(super) fn capture(world: &crate::World, node: &Node, missing: &mut Option<UnitHandle>) -> Option<Self> {
        let search = world.graph_searches.get(node.graph_machine?)?;
        let mut saved = Self::default();
        if !search.save(world, &mut saved.g, &mut saved.storage) {
            return None;
        }
        saved.unit = if node.unit != EE_PATH_NO_UNIT && super::pm_host::resolve(world, node.unit).is_some() {
            node.unit as i32
        } else {
            -1
        };
        if let Some(request) = node.request {
            let request = super::request::get_in(world, request).expect("live path request handle");
            saved.request = Some(request.record());
        }
        if missing.is_none() && saved.g.goal[14] == -1 {
            *missing = search.goal.unit;
        }
        saved.node =
            [node.l04, node.tile.0, node.tile.1, node.l20, node.l24, node.l28, node.l2c, node.passes, node.l34];
        Some(saved)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A row of sub sectors 1..=n (sector = id, center (10 id, 0)), each a neighbour of the next; kinds land (1).
    struct Row {
        owner: std::sync::Arc<crate::world::game_hooks::TestOwner>,
        n: i64,
    }

    impl SearchSession for Row {
        fn session(&self) -> &dyn GameWorld {
            self.owner.as_ref()
        }
    }
    impl GraphWorld for Row {
        fn release_graph_unit(&mut self, _: UnitHandle, _sim_world: &mut crate::World) {
            panic!("the test still holds the walker")
        }
        fn fixture_ends(&self, world: &crate::World, tiles: [Tile; 2]) -> [GraphEnd; 2] {
            let table = crate::astar::pm_host::sub_sectors_in(world);
            tiles.map(|(x, _)| {
                let id = x.clamp(1, self.n as i32);
                let handle = table.get(id as usize).copied().unwrap_or(crate::ids::AreaHandle::from_raw(id as usize));
                GraphEnd { tile: (id, 0), handle, id, center: TilePoint { x: id * 10, y: 0 } }
            })
        }
    }
    #[test]
    fn discard_stale_graph_storage_before_reusing_the_newest_compatible_machine() {
        let mut row = Row { owner: Default::default(), n: 5 };
        let machine = (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.new_graph(MachineType::LAND, 6, sim_world));
        // Storage gets its count on the first expansion.
        row.session().update(|sim_world| configure(row.session(), machine, |_, search| search.st.init(6), sim_world));
        let stale = (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.new_graph(MachineType::WATER, 7, sim_world));
        row.session().update(|sim_world| configure(row.session(), stale, |_, s| s.st.init(7), sim_world));
        let mut spares = [machine, stale].into();
        assert_eq!(
            (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| row.claim_graph(
                    &mut spares,
                    GraphClaim::Fresh(GraphSpec { kind: MachineType::new(3), count: 6 }),
                    sim_world
                ))
                .machine,
            Some(machine)
        );
        assert!(spares.is_empty());
        assert!(row.session().inspect(|world| world.graph_searches.get(stale).is_none()));
        row.session().update(|world| install_row(world, 5));
        let args = GraphStart {
            target: GraphTarget { unit: None, request: None },
            modifier: None,
            tiles: [(1, 0), (4, 0)],
            player: PlayerId::new(1).unwrap().into(),
            unlimited: true,
        };
        let ([_, to], budget) = (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.start_graph(machine, args, 37, sim_world));
        (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            row.run_graph(machine, GraphRun::Start(budget.limit(to, &PathRecord::default())), sim_world)
        });
        let info = graph_search_info(row.session(), machine);
        assert_eq!((info.machine_type, info.max_revs), (MachineType::new(3), 37));
        (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.delete_graph(machine, sim_world));
    }

    #[test]
    fn citizen_budget_uses_the_latest_matching_request_after_start_callbacks() {
        let citizen = SavedUnitId::new(4);
        let stamp = |time| crate::astar::pm_record::RequestStamp { unit: Some(citizen), time };
        let budget = || GraphBudget::History { distance: 12, allowed: true, citizen, since: 6000 };
        let mut record = PathRecord::default();
        record.add_history(stamp(5999), (3, 2));
        assert_eq!(budget().limit((3, 2), &record), 3000);
        let ready = budget();
        record.add_history(stamp(6000), (3, 2));
        assert_eq!(ready.limit((3, 2), &record), 36);
        record.add_history(stamp(6001), (9, 3));
        assert_eq!(budget().limit((3, 2), &record), 3000);
    }

    #[test]
    fn graph_start_returns_clamped_tiles_and_uses_sector_centers_for_the_goal() {
        let mut row = Row { owner: Default::default(), n: 5 };
        let machine = (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.new_graph(MachineType::LAND, 6, sim_world));
        let (id, unit) =
            row.session().update(|world| world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false));
        let args = GraphStart {
            target: GraphTarget { unit: Some(unit), request: None },
            modifier: Some(GraphPlanner::wall(PlayerId::new(3).unwrap(), PlayerId::new(4).unwrap())),
            tiles: [(-2, 4), (8, 9)],
            player: PlayerId::new(3).unwrap().into(),
            unlimited: false,
        };
        assert_eq!(
            (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| row.start_graph(machine, args, 1, sim_world))
                .0,
            [(1, 0), (5, 0)]
        );
        let goal = row
            .session()
            .update(|sim_world| {
                configure(
                    row.session(),
                    machine,
                    |_, s| {
                        assert_eq!(s.modifier, args.modifier);
                        s.goal()
                    },
                    sim_world,
                )
            })
            .unwrap();
        assert_eq!(
            (goal.from, goal.to),
            (Some(crate::ids::AreaHandle::fixture(1)), Some(crate::ids::AreaHandle::fixture(5)))
        );
        assert_eq!((goal.start.x, goal.goal.x), (10, 50));
        // These sector fields are reversed in the saved game layout.
        assert_eq!((goal.goal_sector, goal.start_sector), (1, 5));
        assert_eq!((goal.player_id.slot(), goal.rev_limit), (PlayerId::new(3), 15));
        assert_eq!(row.session().inspect(|w| w.units().holders(id)), Some(2));
        (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.delete_graph(machine, sim_world));
        assert_eq!(row.session().inspect(|w| w.units().holders(id)), Some(1));
    }

    #[test]
    fn graph_handles_are_local_to_each_world() {
        let mut a = crate::World::new();
        let mut b = crate::World::new();
        let first = a.graph_searches.insert(GraphSearch::new(MachineType::new(3), 6));
        let second = b.graph_searches.insert(GraphSearch::new(MachineType::new(8), 6));
        assert_eq!(first, second);
        assert_eq!(a.graph_searches.get(first).unwrap().machine_type, MachineType::new(3));
        assert_eq!(b.graph_searches.get(second).unwrap().machine_type, MachineType::new(8));
    }

    #[test]
    fn releasing_the_last_walker_can_reenter_before_the_machine_is_rebound() {
        #[derive(Default)]
        struct Release {
            owner: std::sync::Arc<crate::world::game_hooks::TestOwner>,
            original: Option<GraphSearchId>,
            nested: Option<GraphSearchId>,
        }
        impl SearchSession for Release {
            fn session(&self) -> &dyn GameWorld {
                self.owner.as_ref()
            }
        }
        impl GraphWorld for Release {
            fn release_graph_unit(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
                assert_eq!(graph_info_in(sim_world, self.original.unwrap()), EeAStarGraphSearchInfo::default());
                self.session().update_in(sim_world, |world| {
                    let id = world.units().id_of_handle(unit).unwrap();
                    assert_eq!(world.units().holders(id), Some(1));
                    world.units_mut().remove(id).unwrap();
                });
                self.nested = Some(self.new_graph(MachineType::CHAIN, 6, sim_world));
            }
        }
        let mut host = Release::default();
        let h = (host.owner.clone().as_ref() as &dyn GameWorld).update(|w| host.new_graph(MachineType::LAND, 6, w));
        host.original = Some(h);
        host.session()
            .update(|sim_world| {
                configure(
                    host.session(),
                    h,
                    |world, search| {
                        let (_, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
                        search.goal.unit = Some(unit); // Transfer the only reference to the search.
                        search.m.steps = 12;
                    },
                    sim_world,
                )
            })
            .unwrap();
        host.session().update(|world| {
            for keep in [false, true] {
                let (_, search) = GraphSearch::retire(world, h, keep).expect("last walker");
                assert!(world.graph_searches.get(h).is_none());
                let id = world.units().id_of_handle(search.goal.unit).unwrap();
                assert_eq!(world.units().holders(id), Some(1));
                world.graph_searches.restore(h, *search);
            }
        });
        (host.owner.clone().as_ref() as &dyn GameWorld).update(|w| host.reset_graph(h, w));
        assert_eq!(graph_search_info(host.session(), h).steps, 12);
        let nested = host.nested.unwrap();
        assert_eq!(graph_search_info(host.session(), nested).machine_type, MachineType::CHAIN);
        for machine in [h, nested] {
            (host.owner.clone().as_ref() as &dyn GameWorld).update(|w| host.delete_graph(machine, w));
            assert_eq!(graph_search_info(host.session(), machine), EeAStarGraphSearchInfo::default());
        }
    }

    #[test]
    fn a_partial_graph_restore_leaves_the_free_nodes_request_until_retry() {
        use crate::astar::{pm::EE_PATH_NO_UNIT, request};
        let mut row = Row { owner: Default::default(), n: 5 };
        let handles = row.session().update(|world| install_row(world, 5));
        let mut search = GraphSearch::new(MachineType::LAND, 7);
        search.st.init(7);
        search.goal.from = handles[0];
        search.goal.to = handles[4];
        let mut record = SavedGraph { unit: -1, ..Default::default() };
        assert!(row.session().inspect(|world| search.save(world, &mut record.g, &mut record.storage)));
        let previous = request::new(row.session(), 1, 1, [0, 0], [1, 1], &[false; 17]);
        let next = request::new(row.session(), 2, 1, [0, 0], [2, 2], &[false; 17]);
        let binding = Some(request::NodeRequests { previous: Some(previous), next: Some(next) });
        // Only an initialized spare has the storage count needed for reuse.
        // A fresh machine rejected before its first load still has count zero.
        let spare = (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.claim_graph(&mut Default::default(), GraphClaim::Saved(&record, None), sim_world));
        assert!(spare.ready);
        (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.release_graph(spare.machine.unwrap(), sim_world));
        let storage = std::mem::take(&mut record.storage);
        let failed = (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            row.claim_graph(&mut [spare.machine.unwrap()].into(), GraphClaim::Saved(&record, binding), sim_world)
        });
        assert_eq!(failed.machine, spare.machine);
        assert!(!failed.ready);
        assert_eq!(failed.bound_unit, None);
        assert_eq!(request::references(row.session(), previous), Some(1));
        assert_eq!(request::references(row.session(), next), Some(1));
        (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.release_graph(failed.machine.unwrap(), sim_world));
        record.storage = storage;
        let loaded = (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            row.claim_graph(&mut [failed.machine.unwrap()].into(), GraphClaim::Saved(&record, binding), sim_world)
        });
        assert!(loaded.ready);
        assert_eq!(loaded.machine, failed.machine);
        assert_eq!(loaded.bound_unit, Some(EE_PATH_NO_UNIT));
        assert_eq!(request::references(row.session(), previous), None);
        assert_eq!(request::references(row.session(), next), Some(2));
        (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.delete_graph(loaded.machine.unwrap(), sim_world));
        row.session().update(|sim_world| request::dereference(row.session(), next, sim_world));
        row.session().update(|sim_world| request::dereference(row.session(), next, sim_world));
    }

    #[test]
    fn saved_path_owner_preserves_invalid_words_and_the_separate_flags_player() {
        let mut world = crate::World::new();
        let handles = install_row(&mut world, 5);
        let mut search = GraphSearch::new(MachineType::LAND, 7);
        search.st.init(7);
        search.goal.from = handles[0];
        search.goal.to = handles[4];
        let mut saved = EePathSavedGraph::default();
        let mut bytes = Vec::new();
        assert!(search.save(&world, &mut saved, &mut bytes));
        saved.path_flags_player = 4;
        for (word, slot) in [(16, PlayerId::new(16)), (17, None), (257, None), (i32::MIN, None), (-1, None)] {
            saved.goal[8] = word;
            let mut loaded = GraphSearch::new(MachineType::LAND, 7);
            assert!(loaded.load_storage(&world, &saved, &bytes));
            loaded.restore_endpoints(&world, &saved);
            assert_eq!(loaded.goal.player_id.slot(), slot);
            let mut out = EePathSavedGraph::default();
            let mut storage = Vec::new();
            assert!(loaded.save(&world, &mut out, &mut storage));
            assert_eq!((out.goal[8], out.path_flags_player), (word, 4));
            assert_eq!(storage, bytes);
        }
    }

    #[test]
    fn a_saved_planner_restores_its_influence_weights() {
        let mut row = Row { owner: Default::default(), n: 5 };
        let mut search = GraphSearch::new(MachineType::LAND, 7);
        search.st.init(7);
        let handles = row.session().update(|world| install_row(world, 5));
        search.goal.from = handles[0];
        search.goal.to = handles[4];
        let mut weights = modifier_obj::Influence::new(PlayerId::new(4).unwrap(), PlayerId::new(3).unwrap());
        weights.weights[6] = 9.5;
        let kind = GraphPlanner::EnemyAvoidance(weights);
        search.modifier = Some(kind);
        let mut saved = EePathSavedGraph::default();
        let mut bytes = Vec::new();
        assert!(!search.save(&crate::World::new(), &mut saved, &mut bytes));
        assert!(row.session().inspect(|w| search.save(w, &mut saved, &mut bytes)));
        assert_eq!(saved.modifier, modifier_obj::SAVED_ENEMY_AVOIDANCE as i32);
        assert_eq!(saved.weights[6], 9.5);
        let record = SavedGraph { unit: -1, g: saved, storage: bytes, ..Default::default() };
        let ClaimedSearch { machine, ready: loaded, .. } = (row.owner.clone().as_ref()
            as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.claim_graph(&mut Default::default(), GraphClaim::Saved(&record, None), sim_world));
        assert!(loaded);
        let h = machine.unwrap();
        let SavedGraph { g: saved, storage: bytes, .. } = record;
        let spec = GraphSpec { kind: MachineType::LAND, count: 7 };
        row.session()
            .update(|sim_world| {
                configure(
                    row.session(),
                    h,
                    |_, loaded| {
                        assert_eq!(loaded.modifier, Some(kind));
                        assert_eq!((loaded.goal.from, loaded.goal.to), (handles[0], handles[4]));
                    },
                    sim_world,
                )
            })
            .unwrap();
        let (id, unit) =
            row.session().update(|world| world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false));
        (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.release_graph(h, sim_world));
        let input = GraphLoad { modifier: None, unit: Some(unit), saved: &saved, storage: &bytes };
        assert_eq!(
            (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| row.claim_graph(&mut [h].into(), GraphClaim::Fixture(spec, input), sim_world)),
            ClaimedSearch { unit: None, machine: Some(h), ready: true, bound_unit: None }
        );
        assert_eq!(row.session().inspect(|w| w.units().holders(id)), Some(2));
        (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.release_graph(h, sim_world));
        let failed = GraphLoad { modifier: None, unit: Some(unit), saved: &saved, storage: &[] };
        assert_eq!(
            (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| row.claim_graph(&mut [h].into(), GraphClaim::Fixture(spec, failed), sim_world)),
            ClaimedSearch { unit: None, machine: Some(h), ready: false, bound_unit: None }
        );
        assert_eq!(row.session().inspect(|w| w.units().holders(id)), Some(1));
        assert!(row
            .session()
            .update(|sim_world| configure(row.session(), h, |_, s| s.goal().unit, sim_world))
            .is_some_and(|u| u.is_none()));
        (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.delete_graph(h, sim_world));
    }

    fn install_row(world: &mut crate::World, n: usize) -> Vec<Obj> {
        let handles = row_sectors(world, n);
        {
            let record = crate::astar::world_view::install_manager(world);
            let table = &mut record.tables_mut().tables[crate::astar::cm::EeAStarCmTable::PathSubSectors as usize];
            table.clear();
            table.push(None);
            table.extend(&handles);
        }
        handles
    }

    /// Build real area records to exercise the same graph projection as gameplay.
    fn row_sectors(world: &mut crate::World, n: usize) -> Vec<Obj> {
        use crate::astar::cm::EeAStarCmTable;
        let mut row = Vec::new();
        for i in 1..=n {
            let (_, sector) = world.areas_mut().alloc(EeAStarCmTable::PathSectors);
            let (_, sub) = world.areas_mut().alloc(EeAStarCmTable::PathSubSectors);
            world.areas_mut().sector_mut(sector).unwrap().center =
                crate::astar::hull::EeHullPoint { x: i as i32 * 10, y: 0 };
            let rec = &mut world.areas_mut().sub_mut(sub).unwrap().rec;
            rec.id = i as u16;
            rec.kind = Some(TileKind::Land);
            rec.location = crate::astar::hull::EeHullPoint::new(i as i32 * 10, 0);
            rec.sector = Some(sector);
            row.push(Some(sub));
        }
        for pair in row.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            world.areas_mut().sub_mut(a).unwrap().rec.lists.neighbors.push(b);
            world.areas_mut().sub_mut(b).unwrap().rec.lists.neighbors.push(a);
        }
        row
    }

    fn route_unit(
        world: &mut crate::World,
    ) -> (UnitHandle, crate::ids::GoalId, crate::units::location::EeUnitsLocationGoal) {
        use crate::units::goals::EeUnitsGoalQueue;
        use crate::units::location::EeUnitsLocationGoal;
        use crate::world::goal::GoalKind;

        world.goals_mut().enable_fixture_orders();
        let original = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalLocation, false, 0);
        let order = EeUnitsLocationGoal { forced_move: true, ..Default::default() };
        world.goals_mut().set_kind_state(original, GoalKind::Location(order));
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.tile = Some(crate::ids::TilePos::new(0, 0));
        unit.complex.goal_state = Some(original);
        let (id, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(id).unwrap().push_owned_goal_queue(Box::new(EeUnitsGoalQueue {
            unit: Some(handle),
            goals: vec![Some(original)],
            ..Default::default()
        }));
        (handle, original, order)
    }

    #[test]
    fn unit_route_keeps_the_forced_order_but_reads_each_sector_after_the_previous_goal() {
        use crate::world::goal::GoalKind;
        let mut world = crate::World::new();
        let sectors = install_row(&mut world, 4);
        let (handle, original, mut order) = route_unit(&mut world);
        let mut route = UnitRoute::begin(&mut world, handle, vec![1, 2, 3, 4]).unwrap();
        let point = |world: &mut crate::World, route: &mut UnitRoute| {
            let Some(RouteAction::Set(entry)) = route.next(world) else { panic!("expected a waypoint") };
            let Some(GoalKind::Location(goal)) = world.goals().kind_state(entry.goal) else { panic!("location") };
            assert!(goal.auto_waypoint && goal.forced_move);
            goal.location
        };
        assert_eq!(point(&mut world, &mut route), [10.5, 0.5, 0.]);
        order.forced_move = false;
        world.goals_mut().set_kind_state(original, GoalKind::Location(order));
        world.areas_mut().sub_mut(sectors[1]).unwrap().rec.location = crate::astar::hull::EeHullPoint::new(31, 9);
        assert_eq!(point(&mut world, &mut route), [31.5, 9.5, 0.]);
        assert!(matches!(route.next(&mut world), Some(RouteAction::PrepareMove)));
        assert!(route.next(&mut world).is_none());
    }

    #[test]
    fn goal_delivery_never_returns_a_detached_search_to_a_replacement_arena() {
        for replace in [false, true] {
            let row = Row { owner: Default::default(), n: 5 };
            let owner = row.session();
            let (delivery, retained) = owner.update(|world| {
                install(world);
                let sectors = install_row(world, 5);
                let (unit, _, _) = route_unit(world);
                let machine = queued_search(world, &sectors);
                assert_eq!(machine, GraphSearchId::fixture(1));
                GraphSearch::resume_queued(world, machine, true).unwrap();
                let (delivery, action) =
                    GraphDelivery::prepare(world, machine, GraphTarget { unit: Some(unit), request: None }).unwrap();
                assert!(matches!(action, RouteAction::Set(_)));
                assert!(world.graph_searches.get(machine).is_none());
                // Simulate replacement during this goal's callback. Keep the
                // old installation alive to make a liveness-only check fail.
                let retained = replace.then(|| {
                    let old = world.path_manager.take().unwrap();
                    install(world);
                    world.graph_searches = Default::default();
                    assert_eq!(world.graph_searches.insert(GraphSearch::new(MachineType::new(77), 5)), machine);
                    old
                });
                (delivery, retained)
            });
            match owner.update(|sim_world| delivery.resume(owner, sim_world)) {
                ControlFlow::Break(false) if replace => {
                    assert_eq!(graph_search_info(owner, GraphSearchId::fixture(1)).machine_type, MachineType::new(77));
                }
                ControlFlow::Continue((delivery, RouteAction::Set(_))) if !replace => {
                    assert_eq!(delivery.machine, GraphSearchId::fixture(1));
                    assert!(owner.inspect(|w| w.graph_searches.get(GraphSearchId::fixture(1)).is_none()));
                }
                _ => panic!("unexpected graph continuation"),
            }
            drop(retained);
        }
    }

    fn queued_search(world: &mut crate::World, row: &[Obj]) -> GraphSearchId {
        let mut search = GraphSearch::new(MachineType::LAND, row.len() as i32 + 2);
        search.notes = Notes::new(world.shared.recording.clone());
        search.goal.from = row[0];
        search.goal.to = *row.last().unwrap();
        search.goal.path_flags[1] = true;
        search.goal.start = TilePoint { x: 10, y: 0 };
        search.goal.goal = TilePoint { x: row.len() as i32 * 10, y: 0 };
        search.goal.start_sector = row.len() as i32;
        search.goal.goal_sector = 1;
        search.goal.rev_limit = 15;
        search.goal.max_revs = 200;
        world.graph_searches.insert(search)
    }

    pub(in crate::astar) fn group_search(world: &mut crate::World) -> GraphSearchId {
        let row = install_row(world, 5);
        queued_search(world, &row)
    }

    /// Four independent continuations. Three 15-step runs cross the
    /// manager budget, leaving the fourth at the front for the next tick.
    pub(in crate::astar) fn graph_queue(world: &mut crate::World) -> [GraphSearchId; 4] {
        let row = row_sectors(world, 64);
        std::array::from_fn(|_| queued_search(world, &row))
    }

    #[test]
    fn borrowed_graph_resume_matches_detached_growth_then_yields_to_capture() {
        let mut row = Row { owner: Default::default(), n: 64 };
        row.session().update(|world| install_row(world, 64));
        let first = (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.new_graph(MachineType::LAND, 66, sim_world));
        let second = (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.new_graph(MachineType::LAND, 66, sim_world));
        let mut flags = [false; 17];
        flags[1] = true;
        let request = crate::astar::request::new(row.session(), 9, 2, [1, 0], [64, 0], &flags);
        for h in [first, second] {
            (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
                row.start_graph(
                    h,
                    GraphStart {
                        target: GraphTarget { unit: None, request: Some(request) },
                        modifier: None,
                        tiles: [(1, 0), (64, 0)],
                        player: PlayerId::new(2).unwrap().into(),
                        unlimited: false,
                    },
                    200,
                    sim_world,
                )
            });
            assert!(
                (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
                    .update(|sim_world| row.run_graph(h, GraphRun::Start(200), sim_world))
                    .0
            );
        }
        let expected = (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.run_graph(first, GraphRun::Resume, sim_world));
        assert!(expected.0);
        (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.grow_graph_limit(first, sim_world));
        assert_eq!(row.session().update(|w| GraphSearch::resume_queued(w, second, false)), Some(expected));
        assert_eq!(graph_search_info(row.session(), first), graph_search_info(row.session(), second));
        row.session().inspect(|w| w.shared.recording.clone()).attach(std::io::sink(), &[]).unwrap();
        assert!(row.session().update(|w| GraphSearch::resume_queued(w, second, false)).is_none());
        assert_eq!(graph_search_info(row.session(), first), graph_search_info(row.session(), second));
        row.session().update(|sim_world| crate::astar::request::dereference(row.session(), request, sim_world));
    }

    #[test]
    fn a_graph_request_uses_the_walkers_flags_and_publishes_its_tiles() {
        use crate::astar::request;
        let mut row = Row { owner: Default::default(), n: 5 };
        row.session().update(|world| install_row(world, 5));
        let machine = (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.new_graph(MachineType::LAND, 7, sim_world));
        let mut flags = [false; 17];
        flags[1] = true;
        let request = request::new(row.session(), 9, 2, [1, 0], [5, 0], &flags);
        let target = GraphTarget { unit: None, request: Some(request) };
        let ([_, to], budget) =
            (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
                row.start_graph(
                    machine,
                    GraphStart {
                        target,
                        modifier: None,
                        tiles: [(1, 0), (5, 0)],
                        player: PlayerId::new(2).unwrap().into(),
                        unlimited: true,
                    },
                    -1,
                    sim_world,
                )
            });
        assert_eq!(
            row.session().update(|sim_world| configure(row.session(), machine, |_, s| s.goal.path_flags, sim_world)),
            Some(flags)
        );
        (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            row.run_graph(machine, GraphRun::Start(budget.limit(to, &PathRecord::default())), sim_world)
        });
        assert!(!request::record(row.session(), request).r.done);
        (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.apply_graph(machine, target, sim_world));
        let result = request::record(row.session(), request);
        assert!(result.r.done);
        assert_eq!(result.path, [[10, 0], [20, 0], [30, 0], [40, 0], [50, 0]]);
        assert_eq!(result.r.length, 100);
        let node =
            Node { graph_machine: Some(machine), unit: EE_PATH_NO_UNIT, request: Some(request), ..Default::default() };
        let saved = row.session().inspect(|world| SavedGraph::capture(world, &node, &mut None)).unwrap();
        (row.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row.delete_graph(machine, sim_world));
        row.session().update(|sim_world| request::dereference(row.session(), request, sim_world));
        assert_eq!(saved.unit, -1);
        assert_eq!(saved.request, Some(result));
    }

    #[test]
    fn standalone_route_uses_installed_influence_and_current_diplomacy() {
        use crate::cp::influence::EeCpInfluence;
        use crate::ids::PlayerId;
        use crate::world::{Map, Player};

        let mut world = crate::World::new();
        let row = row_sectors(&mut world, 2);
        for slot in [1, 2] {
            let mut player = Box::new(Player::new());
            player.rts.player_id = crate::ids::PlayerId::new(slot).unwrap();
            world.set_player(PlayerId::new(slot).unwrap(), player);
        }
        let mut map = Box::new(Map::new(1.));
        map.rts.size = 36;
        map.reset_grid(36 * 36);
        map.init_unit_regions(12, 3);
        world.install_map(map);
        let mut search = GraphSearch::new(MachineType::LAND, 3);
        let planner = GraphPlanner::enemy_avoidance(PlayerId::new(1).unwrap());
        search.bind_planner(&mut world, Some(planner));
        assert_eq!(EeCpInfluence::region_size_in(&world), 0);
        assert!(world.map().unwrap().standalone_influence.is_none());

        world.set_standalone_rate(16, 1.);
        assert_eq!(EeCpInfluence::region_size_in(&world), 9);
        assert!(world.map().unwrap().standalone_influence.is_none());
        search.bind_planner(&mut world, Some(planner));
        let table = world.map_mut().unwrap().standalone_influence.as_deref_mut().unwrap();
        table.add(PlayerId::new(2).unwrap(), 20, [30, 1]);
        table.add(PlayerId::new(2).unwrap(), 30, [18, 1]);
        let cost = |world: &crate::World| planner.graph_cost(world, row[0], row[1]);
        assert_eq!(cost(&world), 10);
        world.player_mut(PlayerId::new(1).unwrap()).unwrap().saved.enemies[2] = 1;
        assert_eq!(cost(&world), 360);
    }

    #[test]
    fn a_graph_search_walks_the_row() {
        let mut world = crate::World::new();
        let handles = row_sectors(&mut world, 5);
        let mut s = GraphSearch::new(MachineType::LAND, 6);
        {
            let g = s.goal_mut();
            g.from = handles[0];
            g.to = handles[4];
            g.path_flags[1] = true;
            g.start = TilePoint { x: 10, y: 0 };
            g.goal = TilePoint { x: 50, y: 0 };
            g.start_sector = 5;
            g.goal_sector = 1;
        }
        s.m.tile.x = 50;
        s.m.sector = 5;
        let mut cap = CaptureRun::begin(&mut s.notes);
        s.expand(&world, &mut cap);
        cap.commit(TAG_GRAPH_RUN);
        assert_eq!(s.goal().point40, TilePoint { x: 50, y: 0 });
        assert!(s.goal().path_flags[1]);
        let path = s.path();
        assert_eq!(path, vec![5, 4, 3, 2, 1]);
        let notes = s.notes.take();
        assert_eq!(notes[0], (NoteKind::GraphStart, [0, 0, 0, 0, 0], 1));
        assert!(notes.iter().any(|n| n.0 == NoteKind::GraphCost && n.2 == 10));
    }
}
