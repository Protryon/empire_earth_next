//! The unit path searches whole (`EEAIAStarMachine<EEAIAStarStorage, EEAIAStarPathfindingGoal, EEMap>`, the path
//! manager's `EEPathMachine`, and `EEAIAStarMachine<EEAIAStarBoundedStorage, EEAIAStarBoundedPathGoal, EEMap>`, its
//! bounded machine): the machine's members, the node storage and the goal (with `EEAIAStarGoalBase` and
//! `EEAIAStarPathfindingGoalBase`) as one Rust object. Each expansion borrows
//! its machine's goal exclusively. A bounded attack can move its destination
//! without publishing a mutable goal or a modifier handle.
//!
//! TileWorld supplies the map view, references and unit facts at each search boundary.
//! The hooks note the capture's events as `EEAIAStarHooks` did. Recorded expansions yield before ASRN delivery.

use super::search_pool::{ArenaOrigin, Machine, Pool, TileSearchId};
use crate::astar::continent_grid::TilePoint;
use crate::astar::ffi::{view, EeAStarNodeView};
use crate::astar::kinds::MachineType;
use crate::astar::machine::TileStep;
use crate::astar::machine::{self, Host, MachineState};
use crate::astar::modifier_obj;
use crate::astar::path_goals::{self, EeAStarPathGoal};
use crate::astar::path_splice::EePathBounds;
use crate::astar::path_splice::EePathPoint;
use crate::astar::pm::SearchSession;
use crate::astar::pm::*;
use crate::astar::search_note::*;
use crate::astar::storage::{AStarRect, GridKind, List, Storage, StorageKind, NIL};
use crate::astar::world_view::{EeAStarWorldView, SearchView};
use crate::ids::{MapHandle, UnitHandle};
use crate::world::game_hooks::GameWorld;
use std::sync::Arc;
#[cfg(test)]
use std::sync::Mutex;

/// The goal's flags (`mSearchFailed`, `mB29`, `mAcceptNearest`, `mB2B`, `mB2C`, `mTookNearest`).
const FAILED: usize = 0;
const ACCEPT_NEAREST: usize = 2;
const TOOK_NEAREST: usize = 5;

/// The goal's members: `EEAIAStarGoalBase`'s, `EEAIAStarPathfindingGoalBase`'s and `EEAIAStarBoundedPathGoal`'s.
#[derive(Clone, Copy, Debug)]
pub struct EeAStarPathGoalRec {
    /// `mStartTile`, `mGoalTile`
    pub start: TilePoint,
    pub goal: TilePoint,
    /// `mRevLimit`, `mMaxRevs` (-1: none)
    pub rev_limit: i32,
    pub max_revs: i32,
    /// `mSearchFailed`, `mB29`, `mAcceptNearest`, `mB2B`, `mB2C`, `mTookNearest`
    pub flags: [bool; 6],
    /// `mBounds24`, `mGoalBounds`, `mStartBounds`
    pub bounds24: AStarRect,
    pub goal_bounds: AStarRect,
    pub start_bounds: AStarRect,
    /// `mDestination`
    pub destination: TilePoint,
    /// `unit` (referenced) and its tile planning policy.
    pub unit: Option<UnitHandle>,
    pub modifier: Option<modifier_obj::TilePlan>,
    pub l64: i32,
    /// `mOffsetX`, `mOffsetY`
    pub offset: [f32; 2],
    /// `mContinentID` (the unit's), `mIsBounded`, `mAvoidUnits`
    pub continent: u16,
    pub is_bounded: bool,
    pub avoid_units: bool,
    /// the bounded goal's `mBounds` (the search window), `mB8`
    pub bounds: AStarRect,
    pub b8: bool,
}

impl EeAStarPathGoalRec {
    pub(crate) fn new() -> EeAStarPathGoalRec {
        EeAStarPathGoalRec {
            start: TilePoint::default(),
            goal: TilePoint::default(),
            rev_limit: -1,
            max_revs: -1,
            flags: [false; 6],
            bounds24: AStarRect::default(),
            goal_bounds: AStarRect::default(),
            start_bounds: AStarRect::default(),
            destination: TilePoint::default(),
            unit: None,
            modifier: None,
            l64: 0,
            offset: [0.5, 0.5],
            continent: 0,
            is_bounded: false,
            avoid_units: false,
            bounds: AStarRect::default(),
            b8: true,
        }
    }
}

/// World data used by tile searches. The machine owns its view until its map changes.
pub trait TileWorld: SearchSession {
    fn new_view(&mut self, map: Option<MapHandle>, world: &crate::World) -> EeAStarWorldView;
    fn release_view(&mut self, _view: EeAStarWorldView) {}
    fn release_goal_unit(&mut self, unit: UnitHandle, sim_world: &mut crate::World);
    #[cfg(test)]
    fn fixture_walker(&self, world: &mut crate::World, unit: UnitHandle) -> (u16, bool) {
        super::pm_host::bind_walker(world, unit).unwrap_or_default()
    }
    fn search_size(&self, world: &crate::World, map: Option<MapHandle>) -> i32 {
        if map.is_none() {
            0
        } else {
            world.map().map_or(0, |m| m.size() as i32)
        }
    }
    #[cfg(test)]
    fn fixture_obstacles(
        &self,
        world: &crate::World,
        unit: UnitHandle,
        goal: TilePoint,
        wide: bool,
    ) -> (Vec<TilePoint>, Vec<TilePoint>) {
        super::pm_host::obstacles(world, unit, goal, wide)
    }
}

/// `U2DRectangle<long>::Set(tile)` then `Grow(margin, true)`.
fn around(tile: TilePoint, margin: i32) -> AStarRect {
    AStarRect {
        bottom: tile.y.wrapping_add(margin),
        left: tile.x.wrapping_sub(margin).max(0),
        right: tile.x.wrapping_add(margin),
        top: tile.y.wrapping_sub(margin).max(0),
    }
}

/// One search: the machine, its storage, its goal.
#[derive(Debug)]
pub struct PathSearch {
    /// the bounded machine (`EEBoundedPathMachine`)
    bounded: bool,
    /// `EEAIAStarMachineBase::mType`
    pub machine_type: MachineType,
    /// the machine's map (`map`), the goal's (`Attach`'s; 0 before a search)
    map: Option<MapHandle>,
    goal_map: Option<MapHandle>,
    st: Storage,
    pub m: MachineState,
    goal: EeAStarPathGoalRec,
    /// `mBlockedTiles`, `mUnitTiles`
    blocked: Vec<TilePoint>,
    unit_tiles: Vec<TilePoint>,
    /// the goal's view (`mView`, on the goal's map): retained across search steps
    search_view: Option<EeAStarWorldView>,
}

/// The goal and the machine's members as the machine sees them (`EEAIAStarHooks`), with the C++'s notes.
struct PathHost<'a> {
    bounded: bool,
    m: &'a mut MachineState,
    goal: &'a mut EeAStarPathGoalRec,
    modifier: Option<modifier_obj::TileModifier>,
    view: SearchView<'a>,
}

impl PathHost<'_> {
    /// `PathState`: the goal's state for `path_goals`, read afresh (a modifier may have moved the goal tile)
    fn goal_state(&self) -> EeAStarPathGoal {
        let g = &self.goal;
        EeAStarPathGoal {
            bounded: self.bounded,
            bounds: if self.bounded { g.bounds } else { AStarRect::default() },
            target: g.goal,
            walker: self.view.world.units().id_of_handle(g.unit),
            modifier: self.modifier,
            continent_id: g.continent,
            check_corners: self.m.check_corners,
            accept_nearest: g.flags[ACCEPT_NEAREST],
            search_failed: g.flags[FAILED],
            took_nearest: g.flags[TOOK_NEAREST],
            revs: self.m.revs,
            max_revs: g.max_revs,
        }
    }
}

impl Host for PathHost<'_> {
    fn accept_tile(&mut self, tile: TilePoint, at_goal: bool) -> bool {
        let s = self.goal_state();
        let result = path_goals::accept_tile(&s, &mut self.view, tile, at_goal);
        self.view.notes.flag(NoteKind::Accept, [tile.x, tile.y, i32::from(at_goal), 0, 0], result)
    }
    fn get_cost(&mut self, step: TileStep) -> i32 {
        let goal = self.goal_state();
        let cost = path_goals::get_cost(&goal, &mut self.view, step);
        self.view.notes.answer(NoteKind::Cost, [step.from.x, step.from.y, step.to.x, step.to.y, 0], cost)
    }
    fn estimate(&mut self, from: TilePoint, to: TilePoint) -> i32 {
        // EEAIAStarPathfindingGoalBase::Estimate uses ten times the Manhattan distance.
        let estimate = from
            .x
            .wrapping_sub(to.x)
            .wrapping_abs()
            .wrapping_add(from.y.wrapping_sub(to.y).wrapping_abs())
            .wrapping_mul(10);
        self.view.notes.answer(NoteKind::Estimate, [from.x, from.y, to.x, to.y, 0], estimate)
    }
    fn is_goal_node(&mut self, node: Option<TilePoint>) -> bool {
        let s = self.goal_state();
        let result = path_goals::is_goal_node(&s, &mut self.view, node);
        if self.bounded {
            if let Some(plan) = self.goal.modifier {
                plan.check_node(self.goal, node);
            }
        }
        let TilePoint { x, y } = node.unwrap_or_default();
        self.view.notes.flag(NoteKind::GoalNode, [i32::from(node.is_some()), x, y, 0, 0], result)
    }
    fn search_done(&mut self, current: Option<TilePoint>, has_open: bool) {
        let mut s = self.goal_state();
        path_goals::search_done(&mut s, &mut self.view, current, has_open);
        self.goal.flags[FAILED] = s.search_failed;
        self.goal.flags[TOOK_NEAREST] = s.took_nearest;
        self.view.notes.answer(
            NoteKind::SearchDone,
            [i32::from(s.search_failed), i32::from(s.took_nearest), 0, 0, 0],
            0,
        );
    }
    fn search_failed(&mut self) -> bool {
        self.goal.flags[FAILED]
    }
    fn accept_nearest(&mut self) -> bool {
        self.goal.flags[ACCEPT_NEAREST]
    }
    fn is_step_limit(&mut self, steps: i32) -> bool {
        // the bounded goal's is false (its machine tests only the revs)
        let g = &self.goal;
        !self.bounded && g.rev_limit != -1 && steps >= g.rev_limit
    }
    fn is_rev_limit(&mut self, revs: i32) -> bool {
        let g = &self.goal;
        g.max_revs != -1 && revs >= g.max_revs
    }
    fn is_cheaper(&mut self, cost: u32, old: u32) -> bool {
        old > cost
    }
    fn start_tile(&mut self) -> TilePoint {
        self.goal.start
    }
    fn goal_tile(&mut self) -> TilePoint {
        self.goal.goal
    }
    fn state(&mut self) -> MachineState {
        *self.m
    }
    fn set_state(&mut self, state: &MachineState) {
        let (w, h) = (self.m.map_width, self.m.map_height);
        *self.m = *state;
        self.m.map_width = w;
        self.m.map_height = h;
    }
}

impl PathSearch {
    /// `new EEPathMachine(type, map)` / `new EEBoundedPathMachine(4, map)`.
    pub fn new(bounded: bool, machine_type: MachineType, map: Option<MapHandle>) -> PathSearch {
        PathSearch {
            bounded,
            machine_type,
            map,
            goal_map: None,
            st: Storage::new(if bounded { StorageKind::Bounded } else { StorageKind::Hashed }),
            m: MachineState::default(),
            goal: EeAStarPathGoalRec::new(),
            blocked: Vec::new(),
            unit_tiles: Vec::new(),
            search_view: None,
        }
    }

    /// Copy the goal for diagnostics without retaining the search.
    pub fn goal(&self) -> EeAStarPathGoalRec {
        self.goal
    }

    /// Release the walker and the view. The modifier is part of the goal.
    pub fn destroy(mut self, world: &mut dyn TileWorld, sim_world: &mut crate::World) {
        self.release_walker(world, None, sim_world);
        if let Some(view) = self.search_view.take() {
            world.release_view(view);
        }
    }

    // ---- the goal's members (`EEAIAStarPathfindingGoalBase` and the derived goals)

    /// Releasing the old walker can destroy it and reenter pathfinding.
    /// Keep this machine detached until the new reference has been retained.
    fn release_walker(&mut self, host: &mut dyn TileWorld, next: Option<UnitHandle>, sim_world: &mut crate::World) {
        let old = self.goal().unit;
        if let Some(old) = old.filter(|_| old != next) {
            host.release_goal_unit(old, sim_world);
            self.goal.unit = None;
        }
    }

    fn bind_walker(&mut self, _host: &dyn TileWorld, world: &mut crate::World, unit: Option<UnitHandle>) {
        let Some(unit) = unit.filter(|_| self.goal().unit != unit) else { return };
        debug_assert_eq!(self.goal().unit, None);
        self.goal.unit = Some(unit);
        #[cfg(not(test))]
        let (continent, avoid_units) = super::pm_host::bind_walker(world, unit).unwrap_or_default();
        #[cfg(test)]
        let (continent, avoid_units) = _host.fixture_walker(world, unit);
        self.set_traversal(continent, avoid_units);
    }

    fn set_traversal(&mut self, continent: u16, avoid_units: bool) {
        let g = &mut self.goal;
        g.offset = [0.5, 0.5];
        g.continent = continent;
        g.avoid_units = avoid_units;
    }

    /// The manager retains only unbound storage. No previous walker can
    /// require a destructor in this path.
    fn bind_fresh(&mut self, world: &mut crate::World, unit: Option<UnitHandle>) {
        debug_assert_eq!(self.goal().unit, None);
        if let Some(unit) = unit {
            self.goal.unit = Some(unit);
            let (continent, avoid_units) = super::pm_host::bind_walker(world, unit).unwrap_or_default();
            self.set_traversal(continent, avoid_units);
        }
    }

    pub fn release_modifier(&mut self) {
        self.goal.modifier = None;
    }

    fn type_modifier(&mut self, machine_type: MachineType) {
        if let Some(plan) = modifier_obj::new_for_machine(machine_type, self.bounded) {
            self.goal.modifier = Some(plan);
        }
    }

    /// `EEAIAStarPathfindingGoalBase::Reset`
    fn base_reset(&mut self) {
        debug_assert_eq!(self.goal().unit, None);
        self.blocked.clear();
        self.unit_tiles.clear();
        let g = &mut self.goal;
        g.l64 = 0;
        g.goal_bounds.clear();
        g.bounds24.clear();
        g.destination = TilePoint::default();
        g.offset = [0.5, 0.5];
        g.continent = 0;
        g.is_bounded = false;
        g.avoid_units = false;
    }

    /// The machine's `Reset`: no nodes, not found, the goal's `Reset` (`ClearSearch`, the goal base's reset; the
    /// bounded goal's window cleared).
    pub fn reset(&mut self, world: &mut dyn TileWorld, sim_world: &mut crate::World) {
        self.st.reset_nodes();
        self.m.found = false;
        self.release_walker(world, None, sim_world);
        self.reset_unbound();
    }

    fn reset_unbound(&mut self) {
        self.base_reset();
        self.release_modifier();
        self.blocked.clear();
        let bounded = self.bounded;
        let g = &mut self.goal;
        g.start_bounds.clear();
        g.goal_bounds.clear();
        // EEAIAStarGoalBase::Reset
        g.start = TilePoint::default();
        g.goal = TilePoint::default();
        g.max_revs = -1;
        g.rev_limit = -1;
        g.flags = [false; 6];
        if bounded {
            g.bounds.clear();
            g.b8 = true;
        }
    }

    /// `CancelSearch`
    pub fn cancel(&mut self) {
        self.m.found = false;
    }

    /// `Attach`: the goal on the map (its view).
    fn attach(&mut self, world: &mut dyn TileWorld, map: Option<MapHandle>, sim_world: &crate::World) {
        if self.search_view.is_none() || self.goal_map != map {
            if let Some(view) = self.search_view.take() {
                world.release_view(view);
            }
            self.search_view = Some(world.new_view(map, sim_world));
        }
        self.goal_map = map;
    }

    /// `Prepare` (both goals): the unit's own tiles, the blocked tiles marked, the start and goal bounds; the bounded
    /// goal also takes the nearest tile and its window's size flag.
    fn prepare(&mut self, world: &crate::World, #[cfg(test)] fixture: Option<&dyn TileWorld>) {
        let g = self.goal();
        if let Some(unit) = g.unit {
            #[cfg(not(test))]
            let (own, blocked) = super::pm_host::obstacles(world, unit, g.goal, g.is_bounded);
            #[cfg(test)]
            let (own, blocked) = match fixture {
                Some(host) => host.fixture_obstacles(world, unit, g.goal, g.is_bounded),
                None => super::pm_host::obstacles(world, unit, g.goal, g.is_bounded),
            };
            self.unit_tiles.extend(own);
            self.blocked = blocked;
        }
        self.prepare_bounds();
    }

    fn prepare_bounds(&mut self) {
        let notes = &mut self.search_view.as_mut().expect("the goal's view").notes;
        for p in self.blocked.iter().rev() {
            notes.answer(NoteKind::MarkTile, [p.x, p.y, 0, 0, 0], 0);
            self.st.mark_tile(p.x as u32, p.y as u32, false);
        }
        let bounded = self.bounded;
        let g = &mut self.goal;
        g.start_bounds = around(g.start, 3);
        g.goal_bounds = around(g.goal, 3);
        if bounded {
            g.flags[ACCEPT_NEAREST] = true;
            g.b8 = g.bounds.right.wrapping_sub(g.bounds.left) > 20 && g.bounds.bottom.wrapping_sub(g.bounds.top) > 20;
        }
    }

    fn grow_limit(&mut self) {
        let goal = &mut self.goal;
        if (goal.rev_limit as u32) < STEP_BUDGET as u32 {
            goal.rev_limit += 1;
        }
    }

    pub(super) fn resume_queued(world: &mut crate::World, h: TileSearchId, complete: bool) -> Option<(bool, i64)> {
        Self::advance_queue(
            world,
            h,
            |search| {
                // A fresh search still needs the walker's footprint and
                // blocking contacts. Only a continuation can skip setup.
                if !search.m.found {
                    return None;
                }
                CaptureRun::quiet(&search.search_view.as_ref()?.notes)
            },
            |world, search, cap| {
                if complete {
                    search.goal.rev_limit = -1;
                }
                search.expand(world, (false, cap));
                if search.m.found && !complete {
                    search.grow_limit();
                }
                (search.m.found, i64::from(search.m.steps))
            },
        )
    }

    fn begin_grid(&mut self, size: i32) {
        self.m.num_runs = 0;
        self.m.map_width = size;
        self.m.map_height = size;
        self.m.revs = 0;
        self.st.init_begin(size, size);
        self.st.prepare_grid(size, size, if self.bounded { GridKind::Bounded } else { GridKind::Hashed }, false);
        self.st.alloc_tables();
    }

    fn map_size(&self, world: &crate::World) -> i32 {
        if self.map.is_none() {
            0
        } else {
            world.map().map_or(0, |m| m.size() as i32)
        }
    }

    fn run_quiet(&mut self, world: &mut crate::World, size: i32, capture: CaptureRun) {
        let fresh = !self.m.found;
        if fresh {
            self.begin_grid(size);
            self.attach_restored_map(world, self.map);
            self.prepare(
                world,
                #[cfg(test)]
                None,
            );
        }
        self.expand(world, (fresh, capture));
    }

    /// Attach the view and start capture before borrowing the terrain.
    /// Walker and contact footprints are read at expansion time.
    fn begin_run(&mut self, world: &mut dyn TileWorld, size: i32, sim_world: &crate::World) -> (bool, CaptureRun) {
        let fresh = !self.m.found;
        if fresh {
            self.begin_grid(size);
            self.attach(world, self.map, sim_world);
        }
        let mut cap = CaptureRun::begin(&mut self.search_view.as_mut().expect("the goal's view").notes);
        let g = self.goal();
        if cap.on() {
            cap.i32(self.machine_type.raw());
            cap.bool(self.m.found);
            cap.bool(self.m.check_corners);
            cap.bool(g.flags[ACCEPT_NEAREST]);
            cap.i32(g.start.x);
            cap.i32(g.start.y);
            cap.i32(g.goal.x);
            cap.i32(g.goal.y);
            cap.i32(g.rev_limit);
            cap.i32(g.max_revs);
            cap.i32(size);
        }
        (fresh, cap)
    }

    fn expand(&mut self, sim: &mut crate::World, (fresh, mut cap): (bool, CaptureRun)) -> CaptureRun {
        let timer = sim.tile_searches.profile.get().map(|profile| (profile, (profile.now)()));
        let view = self.search_view.as_mut().expect("the goal's view");
        view.draws = super::world_view::SearchDraws::of(sim);
        {
            let mut host = PathHost {
                bounded: self.bounded,
                m: &mut self.m,
                modifier: self.goal.modifier.map(|plan| plan.inputs(&self.goal)),
                goal: &mut self.goal,
                view: view.bind(sim),
            };
            if fresh {
                machine::start(&mut self.st, &mut host);
            }
            machine::expand(&mut self.st, &mut host);
        }
        let draws = std::mem::take(&mut view.draws);
        if let Some((profile, start)) = timer {
            let nanos = (profile.now)().duration_since(start).as_nanos() as u64;
            let goal = self.goal();
            let id = crate::world::UnitView::from_world_handle(sim, goal.unit).map_or(0, |u| u.id());
            profile.samples.borrow_mut().push(SearchSample {
                id,
                bounded: self.bounded,
                fresh,
                from: goal.start,
                to: goal.goal,
                steps: self.m.steps,
                nanos,
                nearest: goal.flags[TOOK_NEAREST],
            });
        }
        draws.commit(sim);
        if cap.on() {
            let g = self.goal();
            cap.bool(self.m.found);
            cap.bool(self.m.check_corners);
            cap.i32(self.m.revs);
            cap.i32(self.m.steps);
            cap.i32(self.m.num_runs);
            cap.i32(self.m.tile.x);
            cap.i32(self.m.tile.y);
            cap.bool(g.flags[FAILED]);
            cap.bool(g.flags[TOOK_NEAREST]);
            cap.i32(g.start.x);
            cap.i32(g.start.y);
            cap.i32(g.goal.x);
            cap.i32(g.goal.y);
            capture_storage(&mut cap, &self.st);
            cap.finish(&mut self.search_view.as_mut().expect("the goal's view").notes);
        }
        cap
    }

    /// The found path's tiles in order (`GetPath`).
    pub fn path(&mut self) -> Vec<TilePoint> {
        let mut out = Vec::new();
        if let Some(tile) = self.st.first_path_tile() {
            out.push(tile);
            while let Some(tile) = self.st.next_path_tile() {
                out.push(tile);
            }
        }
        out
    }

    /// The found path as points (`GetPoints`): the tile plus the goal's offsets (the bounded goal's 0.5), height 0.
    pub fn points(&mut self) -> Vec<EePathPoint> {
        let off = if self.bounded { [0.5f32, 0.5] } else { self.goal().offset };
        self.path()
            .into_iter()
            .map(|p| EePathPoint { x: p.x as f32 + off[0], y: p.y as f32 + off[1], z: 0.0 })
            .collect()
    }

    /// The closed, then the open nodes' tiles (`GetPath`'s visited tiles).
    pub fn visited(&self) -> Vec<TilePoint> {
        let mut out = Vec::new();
        for list in [List::FastClosed, List::FastOpen] {
            for n in self.st.list(list) {
                out.push(self.st.node(n).tile);
            }
        }
        out
    }

    /// The saved game's record (`EESavePathMachine`; the path machines only).
    pub fn save(&self, out: &mut EePathSavedMachine, lists: &mut EePathSavedLists) -> bool {
        if self.machine_type == MachineType::BOUNDED || self.bounded {
            return false;
        }
        let g = self.goal();
        out.tile = [self.m.tile.x, self.m.tile.y];
        out.fields = [
            self.machine_type.raw(),
            self.m.revs,
            self.m.num_runs,
            self.m.steps,
            self.m.map_width,
            self.m.map_height,
            self.st.width,
            self.st.height,
        ];
        out.check_corners = self.m.check_corners;
        out.found = self.m.found;
        out.start = [g.start.x, g.start.y];
        out.goal = [g.goal.x, g.goal.y];
        out.rev_limit = g.rev_limit;
        out.max_revs = g.max_revs;
        out.flags = g.flags;
        lists.blocked.extend(self.blocked.iter().map(|p| [p.x, p.y]));
        lists.unit_tiles.extend(self.unit_tiles.iter().map(|p| [p.x, p.y]));
        let rect = |r: AStarRect| [r.bottom, r.left, r.right, r.top];
        out.bounds = [rect(g.bounds24), rect(g.goal_bounds), rect(g.start_bounds)];
        out.destination = [g.destination.x, g.destination.y];
        out.l64 = g.l64;
        out.offset = g.offset;
        out.continent = g.continent;
        out.bounded = g.is_bounded;
        out.avoid_units = g.avoid_units;
        lists.storage = self.st.to_bytes();
        true
    }

    /// A compatible spare retains its current view. Fresh machines need
    /// the installed map sampled when the saved walker was resolved.
    fn attach_restored_map(&mut self, world: &crate::World, map: Option<MapHandle>) {
        if self.search_view.is_none() {
            self.goal_map = map;
            self.search_view = Some(EeAStarWorldView {
                map,
                quiet: false,
                notes: Notes::new(world.shared.recording.clone()),
                ..Default::default()
            });
        }
        debug_assert_eq!(self.goal_map, map);
    }

    fn restore_machine(&mut self, s: &EePathSavedMachine, loaded: Storage) {
        self.st = loaded;
        self.st.width = s.fields[6];
        self.st.height = s.fields[7];
        let [x, y] = s.tile;
        self.m.tile = TilePoint { x, y };
        self.m.revs = s.fields[1];
        self.m.num_runs = s.fields[2];
        self.m.steps = s.fields[3];
        self.m.map_width = s.fields[4];
        self.m.map_height = s.fields[5];
        self.m.check_corners = s.check_corners;
        self.m.found = s.found;
    }

    /// Only plain land and sea searches have a portable route representation.
    pub(super) fn checked_route<'a>(
        world: &'a crate::World,
        node: &Node,
        unit: Option<UnitHandle>,
        kind: MachineType,
    ) -> Option<&'a Self> {
        let search = world.tile_searches.machines.get(node.path_machine?)?;
        let map = world.map()?.key();
        let goal = search.goal();
        if !matches!(kind, MachineType::LAND | MachineType::WATER)
            || goal.modifier != modifier_obj::new_for_machine(kind, false)
            || search.machine_type != kind
            || search.map != map
            || search.goal_map != map
            || goal.unit != unit
            || search.bounded
            || !search.m.found
            || search.m.num_runs != node.passes
        {
            return None;
        }
        Some(search)
    }

    pub(super) fn save_route(&self, node: &Node) -> Option<SavedSearch> {
        let mut saved = SavedSearch::from_node(node);
        self.save(&mut saved.m, &mut saved.lists).then_some(saved)
    }

    /// Construct detached machines before retaining any units or allocating
    /// queue slots. No searches, deliver callbacks or capture writes run here.
    pub(super) fn restore_route(
        world: &crate::World,
        saved: &SavedSearch,
        unit: Option<UnitHandle>,
        kind: MachineType,
    ) -> Option<Self> {
        let map = world.map()?;
        let size = map.rts.size;
        let m = &saved.m;
        if m.fields[0] != kind.raw()
            || m.fields[2] != saved.node[0]
            || saved.node[0] < 1
            || !m.found
            || !m.check_corners
            || m.bounded
            || m.goal != saved.tile
            || m.tile != m.goal
            || m.offset != [0.5, 0.5]
            || !(1..=STEP_BUDGET as i32).contains(&m.rev_limit)
            || map.tile(m.goal[0].into(), m.goal[1].into()).is_none()
        {
            return None;
        }
        let storage = saved.storage_on(size)?;
        let mut search = Self::new(false, kind, map.key());
        search.type_modifier(kind);
        search.restore_machine(m, storage);
        search.attach_restored_map(world, map.key());
        search.goal.unit = unit;
        search.load_goal(m, &saved.lists);
        Some(search)
    }

    fn load_goal(&mut self, s: &EePathSavedMachine, lists: &EePathSavedLists) {
        self.blocked = lists.blocked.iter().map(|p| TilePoint { x: p[0], y: p[1] }).collect();
        self.unit_tiles = lists.unit_tiles.iter().map(|p| TilePoint { x: p[0], y: p[1] }).collect();
        let rect = |r: [i32; 4]| AStarRect { bottom: r[0], left: r[1], right: r[2], top: r[3] };
        let g = &mut self.goal;
        g.start = TilePoint { x: s.start[0], y: s.start[1] };
        g.goal = TilePoint { x: s.goal[0], y: s.goal[1] };
        g.rev_limit = s.rev_limit;
        g.max_revs = s.max_revs;
        g.flags = s.flags;
        g.bounds24 = rect(s.bounds[0]);
        g.goal_bounds = rect(s.bounds[1]);
        g.start_bounds = rect(s.bounds[2]);
        g.destination = TilePoint { x: s.destination[0], y: s.destination[1] };
        g.l64 = s.l64;
        g.offset = s.offset;
        g.continent = s.continent;
        g.is_bounded = s.bounded;
        g.avoid_units = s.avoid_units;
    }
}

/// The storage as `CaptureOutputs` writes it: the current and the path's node, the bounds, the lists' digests.
pub(crate) fn capture_storage(cap: &mut CaptureRun, st: &Storage) {
    for which in 0..2 {
        let node = if which == 0 { st.current } else { st.path };
        cap.bool(node != NIL);
        if node != NIL {
            cap.node(&view(st, node));
        }
    }
    let b = st.bounds;
    cap.i32(b.bottom);
    cap.i32(b.left);
    cap.i32(b.right);
    cap.i32(b.top);
    cap.bool(st.has_bounds);
    for list in [List::SortedOpen, List::FastOpen, List::FastClosed, List::OpenTable, List::ClosedTable] {
        let nodes: Vec<EeAStarNodeView> = st.list(list).into_iter().map(|n| view(st, n)).collect();
        cap.nodes(&nodes);
    }
}

#[derive(Debug, Default)]
pub(crate) struct Searches {
    profile: std::cell::OnceCell<SearchProfile>,
    pub(super) bounded: Option<TileSearchId>,
    // A reset can retire a bounded search even while ASRN owns its
    // machine. The installation remains live across that reset.
    short_lifetime: Option<Arc<()>>,
    machines: Pool<TileSearchId, PathSearch>,
}

impl Searches {
    pub(super) fn short_lifetime(&mut self) -> std::sync::Weak<()> {
        Arc::downgrade(self.short_lifetime.get_or_insert_with(|| Arc::new(())))
    }

    pub(super) fn grow_limit(&mut self, h: TileSearchId) {
        self.machines.get_mut(h).expect("live path search handle").grow_limit();
    }

    /// Clear the slot before releasing its goal. If that release invokes
    /// a unit destructor, the old view and goal stay alive through it,
    /// and a nested search can immediately install another bounded machine.
    pub(super) fn retire_bounded(world: &mut crate::World) -> Option<(crate::units::FinalRelease, PathSearch)> {
        let searches = &mut world.tile_searches;
        searches.short_lifetime = None;
        let handle = searches.bounded.take()?;
        let (_, mut machine) = searches.machines.take(handle)?;
        debug_assert!(machine.bounded);
        machine.st.reset_nodes();
        machine.m.found = false;
        let unit = machine.goal().unit;
        let release = crate::units::FinalRelease::take(world, unit)?;
        Some((release, machine))
    }

    /// Manager-owned tile views need no host notification. Clear the
    /// search before its final walker release, retaining its map and
    /// goal outside the pool through that callback.
    pub(super) fn retire(
        world: &mut crate::World,
        h: TileSearchId,
        keep: bool,
    ) -> Option<(crate::units::FinalRelease, Box<PathSearch>)> {
        let search = world.tile_searches.machines.get(h)?;
        debug_assert!(!search.bounded);
        let walker = search.goal().unit;
        if let Some(last) = crate::units::FinalRelease::take(world, walker) {
            let (_, mut search) = world.tile_searches.machines.take(h)?;
            search.st.reset_nodes();
            search.m.found = false;
            return Some((last, Box::new(search)));
        }
        let machines = &mut world.tile_searches.machines;
        if keep {
            let search = machines.get_mut(h)?;
            search.st.reset_nodes();
            search.m.found = false;
            search.goal.unit = None;
            search.reset_unbound();
        } else {
            machines.take(h);
        }
        None
    }

    pub(super) fn restore_spare(&mut self, h: TileSearchId, mut search: PathSearch) {
        search.goal.unit = None;
        search.reset_unbound();
        self.machines.restore(h, search);
    }

    /// Spare machines have already run Reset and hold no walker.
    pub(super) fn retire_spare(&mut self, h: TileSearchId) {
        if let Some((_, machine)) = self.machines.take(h) {
            debug_assert!(!machine.bounded);
            debug_assert_eq!(machine.goal().unit, None);
        }
    }
    pub(super) fn insert(&mut self, machine: PathSearch) -> TileSearchId {
        let bounded = machine.bounded;
        let h = self.machines.insert(machine);
        if bounded {
            self.bounded = Some(h);
        }
        h
    }
    fn take(&mut self, handle: Option<TileSearchId>) -> Option<(TileSearchId, PathSearch)> {
        self.machines.take(handle.or(self.bounded)?)
    }
}

impl Machine for PathSearch {
    type Id = TileSearchId;
    const CAPTURE_TAG: u32 = TAG_TILE_RUN;

    fn pool(world: &mut crate::World) -> &mut Pool<Self::Id, Self> {
        &mut world.tile_searches.machines
    }
    fn reserve_handle(&mut self, world: &mut crate::World) -> TileSearchId {
        let searches = &mut world.tile_searches;
        let h = searches.machines.reserve();
        if self.bounded {
            searches.bounded = Some(h);
        }
        h
    }
}

#[cfg(test)]
pub(crate) fn bounded_handle(owner: &dyn GameWorld) -> Option<TileSearchId> {
    owner.inspect(|world| world.tile_searches.bounded)
}

fn take_search(
    owner: &dyn GameWorld,
    handle: Option<TileSearchId>,
    sim_world: &mut crate::World,
) -> Option<(TileSearchId, PathSearch, ArenaOrigin)> {
    PathSearch::phase(
        owner,
        |world| world.tile_searches.take(handle),
        |world, h, machine| (None, (h, machine, ArenaOrigin::of(world))),
        sim_world,
    )
}

fn configure<R>(
    owner: &dyn GameWorld,
    handle: Option<TileSearchId>,
    f: impl FnOnce(&mut crate::World, &mut PathSearch) -> R,
    sim_world: &mut crate::World,
) -> R {
    PathSearch::phase(
        owner,
        |world| world.tile_searches.take(handle),
        |world, _, mut machine| {
            let result = f(world, &mut machine);
            (Some(machine), result)
        },
        sim_world,
    )
    .expect("live path search handle")
}

/// Searches can invoke host callbacks. Detach the machine before
/// running one so neither a world borrow nor a goal lock spans a callback.
fn try_with_search<T: SearchSession, R>(
    host: &mut T,
    handle: Option<TileSearchId>,
    f: impl FnOnce(&mut PathSearch, &mut T, &mut crate::World) -> R,
    sim_world: &mut crate::World,
) -> Option<R> {
    let (h, mut s, origin) = take_search(host.session(), handle, sim_world)?;
    let r = f(&mut s, host, sim_world);
    s.publish(host.session(), origin, Some(h), |_, _| (), sim_world);
    Some(r)
}

#[cfg(test)]
fn with_search<T: SearchSession, R>(
    host: &mut T,
    h: TileSearchId,
    f: impl FnOnce(&mut PathSearch, &mut T, &mut crate::World) -> R,
    sim_world: &mut crate::World,
) -> R {
    try_with_search(host, Some(h), f, sim_world).expect("live path search handle")
}

/// Keep the exact detached handle across preparation and capture. A nested
/// bounded request may already have selected a different machine.
fn run_search<T: TileWorld>(
    host: &mut T,
    handle: Option<TileSearchId>,
    walker: Option<Option<UnitHandle>>,
    prepare: impl FnOnce(&crate::World, TileSearchId, &mut PathSearch),
    after_binding: impl FnOnce(&mut PathSearch),
    sim_world: &mut crate::World,
) -> TileRun {
    // A new or unchanged walker can be resolved during detachment. If an
    // old reference needs releasing, sample the grid only after its callback.
    let (h, mut machine, size, origin) = PathSearch::phase(
        host.session(),
        |world| world.tile_searches.take(handle),
        |world, h, mut s| {
            prepare(world, h, &mut s);
            let old = s.goal().unit;
            let size = if walker.is_some_and(|unit| old.is_some() && old != unit) {
                None
            } else {
                if let Some(unit) = walker {
                    s.bind_walker(host, world, unit);
                }
                Some(host.search_size(world, s.map))
            };
            (None, (h, s, size, ArenaOrigin::of(world)))
        },
        sim_world,
    )
    .expect("live path search handle");
    let size = match size {
        Some(size) => size,
        None => {
            let unit = walker.expect("replacing the goal unit");
            machine.release_walker(host, unit, sim_world);
            let Some((resumed, size)) = PathSearch::phase(
                host.session(),
                |world| origin.matches(world).then_some((h, machine)),
                |world, _, mut s| {
                    s.bind_walker(host, world, unit);
                    let size = host.search_size(world, s.map);
                    (None, (s, size))
                },
                sim_world,
            ) else {
                return TileRun::default();
            };
            machine = resumed;
            size
        }
    };
    after_binding(&mut machine);
    run_detached(host, h, machine, size, origin, sim_world)
}

#[derive(Default)]
struct TileRun {
    restored: bool,
    running: bool,
    accepted: bool,
    steps: i64,
}

/// A fresh start already owns its machine. Publish only after expansion
/// and the optional ASRN writer, just like a resumed search.
fn run_detached<T: TileWorld>(
    host: &mut T,
    h: TileSearchId,
    mut machine: PathSearch,
    size: i32,
    origin: ArenaOrigin,
    sim_world: &mut crate::World,
) -> TileRun {
    let setup = machine.begin_run(host, size, sim_world);
    PathSearch::run_phase(
        host.session(),
        |world| origin.matches(world).then_some((h, machine)),
        |world, s| {
            if setup.0 {
                s.prepare(
                    world,
                    #[cfg(test)]
                    Some(host),
                );
            }
            let cap = s.expand(world, setup);
            (
                TileRun {
                    restored: true,
                    running: s.m.found,
                    accepted: !s.goal().flags[FAILED],
                    steps: s.m.steps.into(),
                },
                cap,
            )
        },
        sim_world,
    )
    .unwrap_or_default()
}

#[derive(Debug, Clone, Copy)]
pub struct TileStart {
    pub unit: Option<UnitHandle>,
    pub tiles: [Tile; 2],
    pub limit: i32,
    pub max_revs: Option<i32>,
}

impl TileStart {
    fn prepare(self, world: &crate::World, s: &mut PathSearch) {
        let TileStart { unit, tiles, limit, max_revs } = self;
        let budget = max_revs.unwrap_or_else(|| super::pm_host::path_budget(world, unit, tiles));
        let [from, to] = tiles.map(point);
        s.cancel();
        {
            let g = &mut s.goal;
            g.rev_limit = limit;
            g.max_revs = budget;
            g.start = from;
            g.goal = to;
            g.destination = to;
        }
        s.m.tile = to;
    }

    /// Only the recording path needs to interleave footprint and ASRN
    /// writers. Normal starts read the same unit, contacts and map together.
    pub(super) fn run_quiet(self, world: &mut crate::World, machine: TileSearchId) -> Option<bool> {
        let capture = CaptureRun::without_writer(Some(&world.shared.recording))?;
        let (_, mut search) = world.tile_searches.take(Some(machine))?;
        self.prepare(world, &mut search);
        search.bind_fresh(world, self.unit);
        search.m.check_corners = true;
        let size = search.map_size(world);
        search.run_quiet(world, size, capture);
        let running = search.m.found;
        world.tile_searches.machines.restore(machine, search);
        Some(running)
    }
}

#[derive(Clone, Copy)]
pub struct TileSpec {
    pub map: Option<MapHandle>,
    pub kind: MachineType,
}

impl TileSpec {
    fn apply(self, s: &mut PathSearch) {
        s.type_modifier(self.kind);
        s.machine_type = self.kind;
    }
}

pub enum TileClaim<'a> {
    Fresh(TileSpec),
    Saved(&'a SavedSearch, Option<super::request::NodeRequests>),
    #[cfg(test)]
    Fixture(TileSpec, TileLoad<'a>),
}

pub struct TileLoad<'a> {
    pub unit: Option<UnitHandle>,
    pub saved: &'a EePathSavedMachine,
    pub lists: &'a EePathSavedLists,
}

impl<'a> TileClaim<'a> {
    fn resolve(self, world: &crate::World) -> Option<(TileSpec, Option<TileLoad<'a>>)> {
        match self {
            Self::Fresh(spec) => Some((spec, None)),
            Self::Saved(s, _) => {
                let unit = Some(super::pm_host::saved_unit(world, crate::ids::SavedUnitId::new(s.unit))?);
                let spec = TileSpec { map: world.map()?.key(), kind: MachineType::new(s.m.fields[0]) };
                Some((spec, Some(TileLoad { unit, saved: &s.m, lists: &s.lists })))
            }
            #[cfg(test)]
            Self::Fixture(spec, load) => Some((spec, Some(load))),
        }
    }
}

pub trait TileMachines {
    fn claim_tile(
        &mut self,
        spares: &mut std::collections::VecDeque<TileSearchId>,
        source: TileClaim<'_>,
        sim_world: &mut crate::World,
    ) -> ClaimedSearch<TileSearchId>;
    #[cfg(test)]
    fn new_tile(&mut self, spec: TileSpec, sim_world: &mut crate::World) -> TileSearchId {
        self.claim_tile(&mut Default::default(), TileClaim::Fresh(spec), sim_world).machine.expect("a new tile search")
    }
    fn delete_tile(&mut self, h: TileSearchId, sim_world: &mut crate::World);
    fn run_tile(&mut self, h: TileSearchId, complete: bool, sim_world: &mut crate::World) -> (bool, i64);
    #[cfg(test)]
    fn grow_tile_limit(&mut self, h: TileSearchId, sim_world: &mut crate::World);
    fn release_tile(&mut self, h: TileSearchId, keep: bool, sim_world: &mut crate::World);
    fn start_tile(&mut self, h: TileSearchId, args: TileStart, sim_world: &mut crate::World) -> bool;
}
impl<T: TileWorld> TileMachines for T {
    fn claim_tile(
        &mut self,
        spares: &mut std::collections::VecDeque<TileSearchId>,
        source: TileClaim<'_>,
        sim_world: &mut crate::World,
    ) -> ClaimedSearch<TileSearchId> {
        let mut stale_view = None;
        let binding = match &source {
            TileClaim::Saved(_, binding) => *binding,
            _ => None,
        };
        let mut unit = None;
        let mut ready = false;
        let mut bound_unit = None;
        let machine = PathSearch::phase(
            self.session(),
            |world| {
                // Missing walkers or maps must not consume a compatible spare.
                let (spec, load) = source.resolve(world)?;
                let (h, mut machine) = spares
                    .pop_back()
                    .and_then(|h| world.tile_searches.take(Some(h)))
                    .and_then(|(h, mut machine)| {
                        debug_assert_eq!(machine.goal().unit, None);
                        if machine.goal_map == spec.map {
                            return Some((h, machine));
                        }
                        stale_view = machine.search_view.take();
                        None
                    })
                    .unwrap_or_else(|| {
                        let mut machine = PathSearch::new(false, MachineType::LAND, spec.map);
                        (machine.reserve_handle(world), machine)
                    });
                spec.apply(&mut machine);
                ready = load.is_none_or(|input| {
                    unit = input.unit;
                    let Some(storage) = Storage::from_bytes(machine.st.kind, &input.lists.storage) else {
                        return false;
                    };
                    machine.restore_machine(input.saved, storage);
                    machine.attach_restored_map(world, spec.map);
                    machine.bind_walker(self, world, input.unit);
                    machine.load_goal(input.saved, input.lists);
                    true
                });
                if ready && stale_view.is_none() {
                    bound_unit = binding.and_then(|requests| requests.bind_saved(world, unit));
                }
                Some((h, machine))
            },
            |_, h, machine| (Some(machine), h),
            sim_world,
        );
        if let Some(view) = stale_view {
            self.release_view(view);
        }
        ClaimedSearch { unit, machine, ready, bound_unit }
    }
    fn delete_tile(&mut self, h: TileSearchId, sim_world: &mut crate::World) {
        if let Some((_, s, _)) = take_search(self.session(), Some(h), sim_world) {
            s.destroy(self, sim_world);
        }
    }
    fn run_tile(&mut self, h: TileSearchId, complete: bool, sim_world: &mut crate::World) -> (bool, i64) {
        let run = run_search(
            self,
            Some(h),
            None,
            |_, _, s| {
                if complete {
                    s.goal.rev_limit = -1;
                }
            },
            |_| {},
            sim_world,
        );
        (run.running, run.steps)
    }
    #[cfg(test)]
    fn grow_tile_limit(&mut self, h: TileSearchId, sim_world: &mut crate::World) {
        configure(self.session(), Some(h), |_, s| s.grow_limit(), sim_world);
    }
    fn release_tile(&mut self, h: TileSearchId, keep: bool, sim_world: &mut crate::World) {
        try_with_search(
            self,
            Some(h),
            |s, host, sim_world| {
                s.reset(host, sim_world);
                s.m.found = false;
                if keep {
                    s.release_modifier();
                    s.release_walker(host, None, sim_world);
                }
            },
            sim_world,
        );
    }
    fn start_tile(&mut self, h: TileSearchId, args: TileStart, sim_world: &mut crate::World) -> bool {
        run_search(
            self,
            Some(h),
            Some(args.unit),
            |world, _, s| args.prepare(world, s),
            |s| {
                s.m.check_corners = true;
            },
            sim_world,
        )
        .running
    }
}

impl SavedSearch {
    /// Its storage, if the search can go on on a map of `size` tiles a side: it was one on such a map, and it starts there.
    pub(super) fn storage_on(&self, size: i32) -> Option<Storage> {
        let here = self.m.fields[4..] == [size; 4] && self.m.start.iter().all(|v| (0..size).contains(v));
        if !here {
            return None;
        }
        Storage::from_bytes(StorageKind::Hashed, &self.lists.storage).filter(|storage| storage.fits_map(size))
    }

    /// The legacy save skips requests and bounded machines, and only
    /// records walkers whose held ID still resolves.
    pub(super) fn capture(world: &crate::World, node: &Node) -> Option<Self> {
        if node.unit == EE_PATH_NO_UNIT || node.request.is_some() {
            return None;
        }
        let search = world.tile_searches.machines.get(node.path_machine?).expect("live path search handle");
        super::pm_host::resolve(world, node.unit)?;
        let mut saved = Self::from_node(node);
        search.save(&mut saved.m, &mut saved.lists).then_some(saved)
    }
}

fn fresh_bounded(map: Option<MapHandle>) -> PathSearch {
    let mut search = PathSearch::new(true, MachineType::BOUNDED, map);
    search.m.check_corners = true;
    search
}

#[derive(Clone, Copy)]
enum BoundedMap {
    Free,
    Active,
    Explicit(Option<MapHandle>),
}

impl BoundedMap {
    fn resolve(self, world: &crate::World) -> Option<Option<MapHandle>> {
        match self {
            Self::Free => None,
            Self::Active => Some(world.map().and_then(crate::world::Map::key)),
            Self::Explicit(map) => Some(map),
        }
    }
}

/// Return the machine and the map selected before any cleanup callbacks.
fn prepare(
    world: &mut dyn TileWorld,
    selection: BoundedMap,
    sim_world: &mut crate::World,
) -> (Option<TileSearchId>, Option<MapHandle>) {
    // Reuse or allocate under a single borrow. When replacing a machine,
    // keep its old slot visible to cleanup callbacks. Freeing clears it first.
    let result = PathSearch::phase(
        world.session(),
        |sim| {
            let searches = &mut sim.tile_searches;
            let current = searches.bounded;
            if matches!(selection, BoundedMap::Free) {
                searches.short_lifetime = None;
                searches.bounded = None;
            }
            if let Some(old) = current.and_then(|h| searches.machines.take(h)) {
                return Some(old);
            }
            let mut machine = fresh_bounded(selection.resolve(sim)?);
            let h = machine.reserve_handle(sim);
            Some((h, machine))
        },
        |sim, h, s| {
            let map = selection.resolve(sim);
            if Some(s.map) == map {
                (Some(s), (h, map, None))
            } else {
                (None, (h, map, Some((s, ArenaOrigin::of(sim)))))
            }
        },
        sim_world,
    );
    let Some((handle, map, retired)) = result else { return (None, None) };
    let handle = if let Some((mut old, origin)) = retired {
        old.reset(world, sim_world);
        old.destroy(world, sim_world);
        map.and_then(|map| fresh_bounded(map).publish(world.session(), origin, None, |_, _| (), sim_world))
    } else {
        Some(handle)
    };
    (handle, map.flatten())
}

type Tile = (i32, i32);
fn point((x, y): Tile) -> TilePoint {
    TilePoint { x, y }
}

/// Short searches have their own budget. A full bounded search caps work at 200.
#[derive(Clone, Copy)]
pub enum BoundedBudget {
    Short(i32),
    Find { unit: Option<UnitHandle>, requested: i64 },
}

pub struct MarginWindow {
    pub map: Option<MapHandle>,
    pub raw_from: Tile,
    pub limit: i32,
    pub tiles: [Tile; 2],
}

impl MarginWindow {
    fn bounds(&self, size: i32) -> EePathBounds {
        let last = size.wrapping_sub(1);
        let low = |v: i32| v.wrapping_sub(self.limit).max(0);
        let high = |v: i32| v.wrapping_add(self.limit).min(last);
        let (x, y) = self.raw_from;
        EePathBounds { top: low(y), left: low(x), right: high(x), bottom: high(y) }
    }
}

impl PathSearch {
    fn set_bounds(&mut self, bounds: EePathBounds) {
        self.goal.bounds = AStarRect { top: bounds.top, left: bounds.left, bottom: bounds.bottom, right: bounds.right };
    }
}

/// Short searches and unregistered walkers use a handle. Registered queued walkers use their ID.
#[derive(Clone, Copy)]
pub enum TileWalker {
    Short(Option<UnitHandle>),
    Held(u32),
}

pub enum TileResult {
    Found { unit: UnitHandle, points: Vec<EePathPoint> },
    Failed { unit: UnitHandle, points: Vec<EePathPoint>, position: super::pm_host::PathPosition },
}

impl PathSearch {
    fn delivery_points(&mut self) -> (bool, Vec<EePathPoint>) {
        let found = {
            let g = self.goal();
            g.flags[ACCEPT_NEAREST] && !g.flags[TOOK_NEAREST]
        };
        (found, self.points())
    }
}

impl TileResult {
    pub(super) fn held(world: &mut crate::World, machine: TileSearchId, walker: TileWalker) -> Option<Self> {
        let search = world.tile_searches.machines.get_mut(machine).expect("live path search handle");
        let points = search.delivery_points();
        Self::complete(world, walker, points)
    }

    fn complete(
        world: &mut crate::World,
        walker: TileWalker,
        (found, points): (bool, Vec<EePathPoint>),
    ) -> Option<Self> {
        let unit = match walker {
            TileWalker::Short(unit) => unit,
            TileWalker::Held(super::pm::EE_PATH_NO_UNIT) => None,
            TileWalker::Held(id) => super::pm_host::resolve(world, id),
        }?;
        // Found paths complete only once the unit installs the route.
        // Failed paths complete immediately, before the detour check.
        if found {
            Some(Self::Found { unit, points })
        } else {
            let position = super::pm_host::PathPosition::complete(world, unit);
            Some(Self::Failed { unit, points, position })
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct ShortPath {
    pub unit: Option<UnitHandle>,
    pub spec: TileSpec,
    pub tiles: [Tile; 2],
    pub queued: i32,
}

pub(super) enum ShortStep {
    Start,
    Deliver(TileSearchId, TileResult),
}

impl PathSearch {
    fn set_window(&mut self, [from, to]: [Tile; 2], limit: i32) {
        {
            let g = &mut self.goal;
            g.start = point(from);
            g.goal = point(to);
            g.max_revs = limit;
        }
        self.m.tile = self.goal.goal;
    }
}

impl ShortPath {
    pub(super) fn revs(self) -> i32 {
        super::path_splice::short_path_revs(self.queued, self.tiles[0], self.tiles[1])
    }

    /// An old walker may have a destructor. A recording needs PMSP
    /// before the search and ASRN before delivery. Leave both paths
    /// untouched until the manager publishes its live queues.
    pub(super) fn start(self, world: &mut crate::World) -> std::ops::ControlFlow<(bool, Tile), ShortStep> {
        use std::ops::ControlFlow::{Break, Continue};
        let Some(capture) = CaptureRun::without_writer(Some(&world.shared.recording)) else {
            return Continue(ShortStep::Start);
        };
        let Self { unit, spec, tiles, .. } = self;
        let slot = world.tile_searches.bounded;
        if slot
            .and_then(|slot| world.tile_searches.machines.get(slot))
            .is_some_and(|s| s.map != spec.map || s.goal().unit.is_some())
        {
            return Continue(ShortStep::Start);
        }
        let (machine, mut search) = world.tile_searches.take(None).unwrap_or_else(|| {
            let mut search = fresh_bounded(spec.map);
            (search.reserve_handle(world), search)
        });
        search.type_modifier(spec.kind);
        search.bind_fresh(world, unit);
        if let Some(id) = world.units().id_of_handle(unit) {
            // The implicit node holder outlives the bounded goal.
            world.units_mut().add_holder(id);
        }
        let revs = self.revs();
        search.set_window(tiles, revs);
        let size = search.map_size(world);
        search.set_bounds(super::path_splice::bounds_around(tiles[0], revs.wrapping_add(1), size));
        search.run_quiet(world, size, capture);
        let next = match TileResult::complete(world, TileWalker::Short(unit), search.delivery_points()) {
            Some(result) => Continue(ShortStep::Deliver(machine, result)),
            None => {
                let answer = (search.goal().flags[TOOK_NEAREST], (search.m.tile.x, search.m.tile.y));
                search.st.reset_nodes();
                search.m.found = false;
                search.reset_unbound();
                Break(answer)
            }
        };
        world.tile_searches.machines.restore(machine, search);
        next
    }
}

/// Collect the result and start resetting the selected slot together.
/// Pending outputs can select a different machine before Reset. Otherwise
/// only a walker release has to leave the edit, with its machine detached.
fn complete_bounded<T: TileWorld, R>(
    host: &mut T,
    read: impl FnOnce(&mut crate::World, TileSearchId, &mut PathSearch) -> R,
    sim_world: &mut crate::World,
) -> R {
    let mut detached = None;
    let (result, reselect) = PathSearch::phase(
        host.session(),
        |world| world.tile_searches.take(None),
        |world, handle, mut search| {
            let result = read(world, handle, &mut search);
            if world.has_outputs() {
                return (Some(search), (result, true));
            }
            if search.goal().unit.is_some() {
                detached = Some((handle, search, ArenaOrigin::of(world)));
                return (None, (result, false));
            }
            search.st.reset_nodes();
            search.m.found = false;
            search.reset_unbound();
            (Some(search), (result, false))
        },
        sim_world,
    )
    .expect("live bounded search handle");
    if reselect {
        host.reset_bounded(sim_world);
    } else if let Some((handle, mut search, origin)) = detached {
        search.reset(host, sim_world);
        search.publish(host.session(), origin, Some(handle), |_, _| (), sim_world);
    }
    result
}

/// The reusable bounded search and the tile results used to splice a path.
pub trait Bounded {
    fn prepare_bounded(&mut self, map: Option<MapHandle>, sim_world: &mut crate::World) -> Option<TileSearchId>;
    fn prepare_detour(&mut self, sim_world: &mut crate::World) -> Option<MapHandle>;
    fn free_bounded(&mut self, sim_world: &mut crate::World);
    fn bind_bounded(
        &mut self,
        unit: Option<UnitHandle>,
        kind: MachineType,
        modifier: Option<modifier_obj::TilePlan>,
        window: Option<MarginWindow>,
        sim_world: &mut crate::World,
    );
    fn bounded_window(
        &mut self,
        map: Option<MapHandle>,
        tiles: [Tile; 2],
        budget: BoundedBudget,
        sim_world: &mut crate::World,
    ) -> (i32, i32);
    /// False when a callback replaced the arena and this search was discarded.
    fn run_bounded(&mut self, bounds: Option<EePathBounds>, sim_world: &mut crate::World) -> bool;
    fn short_result(
        &mut self,
        machine: TileSearchId,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> (bool, Tile);
    fn reset_bounded(&mut self, sim_world: &mut crate::World);
    fn bounded_path(&mut self, include_visited: bool, sim_world: &mut crate::World)
        -> (Vec<TilePoint>, Vec<TilePoint>);
    fn finish_bounded(&mut self, machine: TileSearchId, sim_world: &mut crate::World) -> (Vec<EePathPoint>, Tile);
    fn run_detour(
        &mut self,
        machine: TileSearchId,
        bounds: EePathBounds,
        unit: UnitHandle,
        tiles: [Tile; 2],
        sim_world: &mut crate::World,
    ) -> bool;
    fn detour_points(&mut self, sim_world: &mut crate::World) -> Vec<EePathPoint>;
    fn tile_result(
        &mut self,
        machine: TileSearchId,
        walker: TileWalker,
        sim_world: &mut crate::World,
    ) -> Option<TileResult>;
}
impl<T: TileWorld> Bounded for T {
    fn prepare_bounded(&mut self, map: Option<MapHandle>, sim_world: &mut crate::World) -> Option<TileSearchId> {
        prepare(self, BoundedMap::Explicit(map), sim_world).0
    }
    fn prepare_detour(&mut self, sim_world: &mut crate::World) -> Option<MapHandle> {
        prepare(self, BoundedMap::Active, sim_world).1
    }
    fn free_bounded(&mut self, sim_world: &mut crate::World) {
        prepare(self, BoundedMap::Free, sim_world);
    }
    fn bind_bounded(
        &mut self,
        unit: Option<UnitHandle>,
        kind: MachineType,
        modifier: Option<modifier_obj::TilePlan>,
        window: Option<MarginWindow>,
        sim_world: &mut crate::World,
    ) {
        // Only a changed walker needs its release callback outside the borrow.
        let bind = |world: &mut crate::World, search: &mut PathSearch, host: &dyn TileWorld| {
            search.bind_walker(host, world, unit);
            if window.is_some() {
                search.goal.is_bounded = true;
            }
        };
        let pending = PathSearch::phase(
            self.session(),
            |world| world.tile_searches.take(None),
            |world, handle, mut search| {
                if let Some(window) = &window {
                    search.set_bounds(window.bounds(self.search_size(world, window.map)));
                }
                if let Some(modifier) = modifier {
                    search.goal.modifier = Some(modifier);
                } else {
                    search.type_modifier(kind);
                }
                if let Some(window) = &window {
                    search.cancel();
                    let goal = &mut search.goal;
                    goal.max_revs = window.limit;
                    goal.start = point(window.tiles[0]);
                    goal.goal = point(window.tiles[1]);
                    goal.destination = goal.goal;
                    goal.rev_limit = -1;
                }
                let old = search.goal().unit;
                if old.is_none() || old == unit {
                    bind(world, &mut search, self);
                    (Some(search), None)
                } else {
                    (None, Some((handle, search, ArenaOrigin::of(world))))
                }
            },
            sim_world,
        )
        .expect("live bounded search handle");
        if let Some((handle, mut search, origin)) = pending {
            search.release_walker(self, unit, sim_world);
            search.publish(self.session(), origin, Some(handle), |world, s| bind(world, s, self), sim_world);
        }
    }
    fn bounded_window(
        &mut self,
        map: Option<MapHandle>,
        tiles: [Tile; 2],
        budget: BoundedBudget,
        sim_world: &mut crate::World,
    ) -> (i32, i32) {
        configure(
            self.session(),
            None,
            |world, s| {
                let limit = match budget {
                    BoundedBudget::Short(revs) => revs,
                    BoundedBudget::Find { requested, .. } if requested > 0 => requested.min(200) as i32,
                    BoundedBudget::Find { unit: None, .. } => 200,
                    BoundedBudget::Find { unit, .. } => super::pm_host::path_budget(world, unit, tiles).min(200),
                };
                s.set_window(tiles, limit);
                (limit, self.search_size(world, map))
            },
            sim_world,
        )
    }
    fn run_bounded(&mut self, bounds: Option<EePathBounds>, sim_world: &mut crate::World) -> bool {
        run_search(
            self,
            None,
            None,
            |_, _, s| {
                if let Some(bounds) = bounds {
                    s.set_bounds(bounds);
                }
            },
            |_| {},
            sim_world,
        )
        .restored
    }
    fn short_result(
        &mut self,
        machine: TileSearchId,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> (bool, Tile) {
        complete_bounded(
            self,
            |world, handle, current| {
                let search = if handle == machine {
                    &*current
                } else {
                    world.tile_searches.machines.get(machine).expect("live short path search")
                };
                let nearest = search.goal().flags[TOOK_NEAREST];
                if let Some(unit) = unit {
                    super::pm_host::PathPosition::complete(world, unit);
                }
                (nearest, (current.m.tile.x, current.m.tile.y))
            },
            sim_world,
        )
    }
    fn reset_bounded(&mut self, sim_world: &mut crate::World) {
        try_with_search(self, None, |s, host, sim_world| s.reset(host, sim_world), sim_world)
            .expect("live bounded search handle")
    }
    fn bounded_path(
        &mut self,
        include_visited: bool,
        sim_world: &mut crate::World,
    ) -> (Vec<TilePoint>, Vec<TilePoint>) {
        complete_bounded(
            self,
            |_, _, s| {
                let path = s.path();
                let visited = if include_visited { s.visited() } else { Vec::new() };
                (path, visited)
            },
            sim_world,
        )
    }
    fn finish_bounded(&mut self, machine: TileSearchId, sim_world: &mut crate::World) -> (Vec<EePathPoint>, Tile) {
        // The points belong to the original machine. A capture callback
        // may have selected another bounded slot for the tile and reset.
        complete_bounded(
            self,
            |world, handle, current| {
                let path = if handle == machine {
                    current.points()
                } else {
                    world.tile_searches.machines.get_mut(machine).expect("live path search").points()
                };
                let tile = (current.m.tile.x, current.m.tile.y);
                current.release_modifier();
                (path, tile)
            },
            sim_world,
        )
    }
    fn run_detour(
        &mut self,
        machine: TileSearchId,
        bounds: EePathBounds,
        unit: UnitHandle,
        [from, to]: [Tile; 2],
        sim_world: &mut crate::World,
    ) -> bool {
        run_search(
            self,
            None,
            Some(Some(unit)),
            |world, handle, search| {
                search.set_bounds(bounds);
                search.goal.max_revs = 50;
                let kind = if handle == machine {
                    search.machine_type
                } else {
                    world.tile_searches.machines.get(machine).expect("live detour source").machine_type
                };
                search.type_modifier(kind);
                search.goal.max_revs = 50;
            },
            |search| {
                let g = &mut search.goal;
                g.flags[ACCEPT_NEAREST] = true;
                g.start = point(from);
                g.goal = point(to);
            },
            sim_world,
        )
        .accepted
    }
    fn detour_points(&mut self, sim_world: &mut crate::World) -> Vec<EePathPoint> {
        configure(self.session(), None, |_, s| s.points(), sim_world)
    }
    fn tile_result(
        &mut self,
        machine: TileSearchId,
        walker: TileWalker,
        sim_world: &mut crate::World,
    ) -> Option<TileResult> {
        configure(
            self.session(),
            Some(machine),
            |world, s| TileResult::complete(world, walker, s.delivery_points()),
            sim_world,
        )
    }
}

/// A search's members as the path manager's dumps and its PMRQ capture read them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarPathSearchInfo {
    pub machine_type: MachineType,
    pub revs: i32,
    pub steps: i32,
    pub found: bool,
    pub max_revs: i32,
    pub rev_limit: i32,
    /// the storage's `mWidth`, `height`; the machine's `mMapWidth`, `mMapHeight`
    pub width: i32,
    pub height: i32,
    pub map_width: i32,
    pub map_height: i32,
    /// with `storage`: the storage's bytes (`storage_save.rs`), their length and FNV-1a 32
    pub storage_len: u32,
    pub storage_hash: u32,
}

impl PathSearch {
    pub fn info(&self, storage: bool) -> EeAStarPathSearchInfo {
        let g = self.goal();
        let mut info = EeAStarPathSearchInfo {
            machine_type: self.machine_type,
            revs: self.m.revs,
            steps: self.m.steps,
            found: self.m.found,
            max_revs: g.max_revs,
            rev_limit: g.rev_limit,
            width: self.st.width,
            height: self.st.height,
            map_width: self.m.map_width,
            map_height: self.m.map_height,
            storage_len: 0,
            storage_hash: 0x811c_9dc5,
        };
        if storage {
            let bytes = self.st.to_bytes();
            info.storage_len = bytes.len() as u32;
            for b in bytes {
                info.storage_hash = (info.storage_hash ^ u32::from(b)).wrapping_mul(16_777_619);
            }
        }
        info
    }
}

/// A search's members (`search` a path machine's handle or the bounded machine); with `storage` its storage digest.
pub(super) fn tile_info_in(world: &crate::World, search: TileSearchId, storage: bool) -> EeAStarPathSearchInfo {
    world.tile_searches.machines.get(search).map(|s| s.info(storage)).unwrap_or_default()
}

/// Optional EE-SIM measurements for one expansion call, excluding trace I/O.
#[derive(Debug)]
pub struct SearchSample {
    pub id: u32,
    pub bounded: bool,
    pub fresh: bool,
    pub from: TilePoint,
    pub to: TilePoint,
    pub steps: i32,
    pub nanos: u64,
    pub nearest: bool,
}

#[derive(Debug)]
struct SearchProfile {
    now: fn() -> std::time::Instant,
    samples: std::cell::RefCell<Vec<SearchSample>>,
}

/// Enable profiling for this world using the driver's clock and drain the previous frame.
pub fn take_search_samples(world: &crate::World, now: fn() -> std::time::Instant) -> Vec<SearchSample> {
    let profile = world.tile_searches.profile.get_or_init(|| SearchProfile { now, samples: Default::default() });
    profile.samples.take()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fixture supplies unit facts and tracks its references.
    #[derive(Default)]
    struct Fake {
        owner: Arc<crate::world::game_hooks::TestOwner>,
        refs: std::cell::RefCell<Vec<(bool, UnitHandle)>>,
        blocked: Vec<TilePoint>,
        walls: Vec<(usize, usize)>,
        map_size: i64,
        resize_on_release: Option<(TileSearchId, i64)>,
        views: i64,
    }

    /// A walker bound (`true`) or released, by the number of its handle.
    fn note((bound, unit): (bool, usize)) -> (bool, UnitHandle) {
        (bound, UnitHandle::fixture(unit))
    }

    impl SearchSession for Fake {
        fn session(&self) -> &dyn GameWorld {
            self.owner.as_ref()
        }
    }
    impl TileWorld for Fake {
        fn search_size(&self, _: &crate::World, _: Option<MapHandle>) -> i32 {
            self.map_size as i32
        }
        fn new_view(&mut self, _: Option<MapHandle>, world: &crate::World) -> EeAStarWorldView {
            let mut rows = vec![vec![0; self.map_size as usize]; self.map_size as usize];
            for &(x, y) in &self.walls {
                rows[y][x] = 1;
            }
            self.views += 1;
            let mut view = EeAStarWorldView::grid(rows);
            view.notes = Notes::new(world.shared.recording.clone());
            view
        }
        fn release_view(&mut self, _: EeAStarWorldView) {
            self.views -= 1;
        }
        fn release_goal_unit(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
            if let Some((h, new_size)) = self.resize_on_release.take() {
                assert!(sim_world.tile_searches.machines.get(h).is_none());
                self.map_size = new_size;
            }
            self.refs.borrow_mut().push((false, unit));
        }
        fn fixture_walker(&self, _: &mut crate::World, unit: UnitHandle) -> (u16, bool) {
            self.refs.borrow_mut().push((true, unit));
            (3, true)
        }
        fn fixture_obstacles(
            &self,
            _: &crate::World,
            _: UnitHandle,
            _: TilePoint,
            _: bool,
        ) -> (Vec<TilePoint>, Vec<TilePoint>) {
            (Vec::new(), self.blocked.clone())
        }
    }
    #[test]
    fn last_bounded_walker_releases_its_slot_before_the_callback() {
        let mut world = crate::World::new();
        let (_, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
        let mut machine = PathSearch::new(true, MachineType::BOUNDED, None);
        machine.goal.unit = Some(unit);
        let original = world.tile_searches.insert(machine);
        let (_, detached) = Searches::retire_bounded(&mut world).expect("last holder needs a destructor");
        assert_eq!(world.tile_searches.bounded, None);
        assert!(world.tile_searches.machines.get(original).is_none());
        assert_eq!(detached.goal().unit, Some(unit));
        let replacement =
            world.tile_searches.insert(PathSearch::new(true, MachineType::BOUNDED, Some(MapHandle::fixture(1))));
        drop(detached);
        assert_ne!(replacement, original);
        assert_eq!(world.tile_searches.bounded, Some(replacement));
        assert!(world.tile_searches.machines.get(replacement).is_some());
    }

    #[test]
    fn margin_bounds_use_unclamped_start_and_current_extent() {
        let window =
            MarginWindow { map: Some(MapHandle::fixture(17)), raw_from: (-2, 8), limit: 3, tiles: [(0, 7), (4, 4)] };
        let b = window.bounds(8);
        assert_eq!((b.left, b.top, b.right, b.bottom), (0, 5, 1, 7));
        let b = window.bounds(0);
        assert_eq!((b.left, b.top, b.right, b.bottom), (0, 5, -1, -1));
    }

    #[test]
    fn retirement_keeps_the_last_walker_bound_until_detached_release() {
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let mut machine = PathSearch::new(false, MachineType::LAND, None);
        machine.goal.unit = Some(unit);
        machine.m.found = true;
        let h = world.tile_searches.insert(machine);
        for keep in [false, true] {
            let (_, machine) = Searches::retire(&mut world, h, keep).expect("last walker");
            assert_eq!(world.units().holders(id), Some(1));
            assert!(world.tile_searches.machines.get(h).is_none());
            assert_eq!(machine.goal().unit, Some(unit));
            assert!(!machine.m.found);
            world.tile_searches.machines.restore(h, *machine);
        }
        assert_eq!(world.units_mut().add_holder(id), Some(2));
        assert!(Searches::retire(&mut world, h, true).is_none());
        assert_eq!(world.units().holders(id), Some(1));
        let spare = world.tile_searches.machines.get(h).unwrap();
        assert_eq!(spare.goal().unit, None);
        assert!(!spare.m.found);
        assert!(Searches::retire(&mut world, h, false).is_none());
        assert!(world.tile_searches.machines.get(h).is_none());
        assert_eq!(world.units().holders(id), Some(1));
    }

    #[test]
    fn each_bounded_machine_owns_its_plan_even_with_identical_handles() {
        let mut first = Fake::default();
        let mut second = Fake::default();
        let h = (first.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| first.prepare_bounded(Some(MapHandle::fixture(17)), sim_world))
            .unwrap();
        let k = (second.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| second.prepare_bounded(Some(MapHandle::fixture(17)), sim_world))
            .unwrap();
        assert_eq!(h, k);
        let walls = modifier_obj::TilePlan::walls();
        let other = modifier_obj::TilePlan::wall_pather();
        (first.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| first.bind_bounded(None, MachineType::NO_WALKER, Some(walls), None, sim_world));
        (second.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| second.bind_bounded(None, MachineType::NO_WALKER, Some(other), None, sim_world));
        let plan = |fake: &Fake| {
            fake.session()
                .update(|sim_world| configure(fake.session(), None, |_, search| search.goal.modifier, sim_world))
        };
        assert_eq!(plan(&first), Some(walls));
        assert_eq!(plan(&second), Some(other));
        (first.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| first.finish_bounded(h, sim_world));
        assert_eq!(plan(&first), None);
        assert_eq!(plan(&second), Some(other));
        (second.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| second.finish_bounded(k, sim_world));
        assert_eq!(plan(&second), None);
        (first.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| first.free_bounded(sim_world));
        (second.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| second.free_bounded(sim_world));
    }

    #[test]
    fn collecting_a_bounded_path_releases_the_walker_while_detached() {
        let sim_world = &mut crate::World::new();
        let mut fake = Fake::default();
        let h = fake.prepare_bounded(Some(MapHandle::fixture(17)), sim_world).unwrap();
        fake.bind_bounded(Some(UnitHandle::fixture(4)), MachineType::LAND, None, None, sim_world);
        fake.resize_on_release = Some((h, 32));
        assert_eq!(fake.bounded_path(false, sim_world), (Vec::new(), Vec::new()));
        assert_eq!(fake.map_size, 32);
        assert_eq!(*fake.refs.borrow(), [(true, 4), (false, 4)].map(note));
        assert_eq!(configure(fake.session(), Some(h), |_, s| s.goal.unit, sim_world), None);
        fake.free_bounded(sim_world);
    }

    #[test]
    fn bounded_window_reads_the_extent_after_releasing_a_different_walker() {
        let sim_world = &mut crate::World::new();
        let mut fake = Fake { map_size: 8, ..Default::default() };
        let machine = fake.prepare_bounded(Some(MapHandle::fixture(17)), sim_world).unwrap();
        fake.bind_bounded(Some(UnitHandle::fixture(4)), MachineType::LAND, None, None, sim_world);
        fake.bind_bounded(Some(UnitHandle::fixture(4)), MachineType::LAND, None, None, sim_world);
        fake.resize_on_release = Some((machine, 16));
        fake.bind_bounded(Some(UnitHandle::fixture(5)), MachineType::LAND, None, None, sim_world);
        assert_eq!(*fake.refs.borrow(), [(true, 4), (false, 4), (true, 5)].map(note));
        let budget = BoundedBudget::Short(7);
        assert_eq!(fake.bounded_window(Some(MapHandle::fixture(17)), [(0, 0), (1, 1)], budget, sim_world), (7, 16));
        fake.free_bounded(sim_world);
    }

    #[test]
    fn bounded_machine_reuses_one_map_and_releases_the_previous_map() {
        let mut fake = Fake::default();
        let first = (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.prepare_bounded(Some(MapHandle::fixture(17)), sim_world))
            .unwrap();
        assert_eq!(bounded_handle(fake.session()), Some(first));
        assert_eq!(
            (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| fake.prepare_bounded(Some(MapHandle::fixture(17)), sim_world)),
            Some(first)
        );
        let second = (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.prepare_bounded(Some(MapHandle::fixture(18)), sim_world))
            .unwrap();
        assert_ne!(second, first);
        assert!(fake.session().update(|sim_world| take_search(fake.session(), Some(first), sim_world)).is_none());
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            with_search(
                &mut fake,
                second,
                |s, fake, sim_world| {
                    assert_eq!(s.map, Some(MapHandle::fixture(18)));
                    assert!(s.m.check_corners);
                    assert_eq!(sim_world.tile_searches.bounded, Some(second));
                    assert!(take_search(fake.session(), None, sim_world).is_none());
                    assert!(take_search(fake.session(), Some(second), sim_world).is_none());
                },
                sim_world,
            )
        });
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.free_bounded(sim_world));
        assert_eq!(bounded_handle(fake.session()), None);
        assert!(fake.session().update(|sim_world| take_search(fake.session(), Some(second), sim_world)).is_none());
    }

    #[test]
    fn bounded_release_preserves_a_reinstalled_slot_with_the_same_handle() {
        let mut fake = Fake::default();
        fake.session().update(install);
        let first = (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.prepare_bounded(Some(MapHandle::fixture(17)), sim_world))
            .unwrap();
        let old = (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            with_search(
                &mut fake,
                first,
                |_, host, sim_world| {
                    let old = {
                        let world = &mut *sim_world;
                        let old = world.path_manager.take().unwrap();
                        install(world);
                        world.tile_searches = Default::default();
                        old
                    };
                    assert_eq!(host.prepare_bounded(Some(MapHandle::fixture(19)), sim_world), Some(first));
                    old
                },
                sim_world,
            )
        });
        assert_eq!(bounded_handle(fake.session()), Some(first));
        assert_eq!(
            fake.session().update(|sim_world| configure(fake.session(), None, |_, s| s.map, sim_world)),
            Some(MapHandle::fixture(19))
        );
        drop(old);
    }

    #[test]
    fn a_nested_bounded_request_keeps_its_slot_after_the_outer_callback() {
        let mut fake = Fake::default();
        let first = (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.prepare_bounded(Some(MapHandle::fixture(17)), sim_world))
            .unwrap();
        let second = (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            with_search(
                &mut fake,
                first,
                |outer, host, sim_world| {
                    outer.goal.flags[TOOK_NEAREST] = true;
                    let second = host.prepare_bounded(Some(MapHandle::fixture(18)), sim_world).unwrap();
                    host.bind_bounded(
                        None,
                        MachineType::NO_WALKER,
                        Some(modifier_obj::TilePlan::walls()),
                        None,
                        sim_world,
                    );
                    host.bounded_window(
                        Some(MapHandle::fixture(18)),
                        [(1, 2), (7, 9)],
                        BoundedBudget::Short(20),
                        sim_world,
                    );
                    second
                },
                sim_world,
            )
        });
        assert_ne!(first, second);
        assert_eq!(bounded_handle(fake.session()), Some(second));
        assert_eq!(
            fake.session().update(|sim_world| configure(fake.session(), Some(first), |_, s| s.map, sim_world)),
            Some(MapHandle::fixture(17))
        );
        assert_eq!(
            fake.session().update(|sim_world| configure(fake.session(), None, |_, s| s.map, sim_world)),
            Some(MapHandle::fixture(18))
        );
        assert_eq!(
            (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| fake.short_result(first, None, sim_world)),
            (true, (7, 9))
        );
        assert!(fake.session().update(|sim_world| configure(
            fake.session(),
            None,
            |_, s| s.goal.modifier.is_none(),
            sim_world
        )));
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            fake.bind_bounded(None, MachineType::NO_WALKER, Some(modifier_obj::TilePlan::walls()), None, sim_world)
        });
        assert_eq!(
            (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| fake.finish_bounded(first, sim_world)),
            (Vec::new(), (7, 9))
        );
        assert!(fake.session().update(|sim_world| configure(
            fake.session(),
            None,
            |_, s| s.goal.modifier.is_none(),
            sim_world
        )));
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.delete_tile(first, sim_world));
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.free_bounded(sim_world));
    }

    #[test]
    fn borrowed_tile_resume_matches_detached_growth_then_yields_to_capture() {
        let mut fake = Fake { map_size: 32, ..Default::default() };
        let spec = TileSpec { map: Some(MapHandle::fixture(0x5000)), kind: MachineType::LAND };
        let first = (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.new_tile(spec, sim_world));
        let second = (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.new_tile(spec, sim_world));
        for h in [first, second] {
            assert!(fake.session().update(|world| PathSearch::resume_queued(world, h, false)).is_none());
            assert!((fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| fake
                .start_tile(
                    h,
                    TileStart {
                        unit: Some(UnitHandle::fixture(0x900)),
                        tiles: [(1, 3), (28, 3)],
                        limit: 1,
                        max_revs: Some(-1)
                    },
                    sim_world
                )));
        }
        let expected = (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.run_tile(first, false, sim_world));
        assert!(expected.0);
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.grow_tile_limit(first, sim_world));
        let actual = fake.session().update(|world| PathSearch::resume_queued(world, second, false));
        assert_eq!(actual, Some(expected));
        let info = |h| fake.session().inspect(|world| tile_info_in(world, h, true));
        assert_eq!(info(first), info(second));
        fake.session().inspect(|world| world.shared.recording.clone()).attach(std::io::sink(), &[]).unwrap();
        assert!(fake.session().update(|world| PathSearch::resume_queued(world, second, false)).is_none());
        assert_eq!(info(first), info(second));
    }

    #[test]
    fn forced_tile_resume_matches_detached_completion_without_budget_growth() {
        let mut fake = Fake { map_size: 32, ..Default::default() };
        let spec = TileSpec { map: Some(MapHandle::fixture(0x5000)), kind: MachineType::LAND };
        let first = (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.new_tile(spec, sim_world));
        let second = (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.new_tile(spec, sim_world));
        for h in [first, second] {
            assert!((fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| fake
                .start_tile(
                    h,
                    TileStart {
                        unit: Some(UnitHandle::fixture(0x900)),
                        tiles: [(1, 3), (28, 3)],
                        limit: 1,
                        max_revs: Some(-1)
                    },
                    sim_world
                )));
        }
        let expected = (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.run_tile(first, true, sim_world));
        assert!(!expected.0);
        assert_eq!(fake.session().update(|w| PathSearch::resume_queued(w, second, true)), Some(expected));
        fake.session().inspect(|world| assert_eq!(tile_info_in(world, first, true), tile_info_in(world, second, true)));
    }

    #[test]
    fn tile_capture_sees_the_running_machine_detached() {
        let sim_world = &mut crate::World::new();
        use crate::world::game_hooks::TestOwner;
        use std::sync::Weak;
        struct Probe {
            owner: Weak<TestOwner>,
            h: TileSearchId,
            tags: Arc<Mutex<Vec<u32>>>,
        }
        impl crate::app::capture::WorldWriter for Probe {
            fn write(&mut self, bytes: &[u8], world: &mut crate::World) -> std::io::Result<usize> {
                let _cell = self.owner.upgrade().unwrap();

                assert!(world.tile_searches.machines.get(self.h).is_none());
                self.tags.lock().unwrap().push(u32::from_le_bytes(bytes[..4].try_into().unwrap()));
                Ok(bytes.len())
            }
        }
        let mut fake = Fake { map_size: 8, ..Default::default() };
        let h = fake.new_tile(TileSpec { map: Some(MapHandle::fixture(0x5000)), kind: MachineType::LAND }, sim_world);
        let tags = Arc::new(Mutex::new(Vec::new()));
        let recording = sim_world.shared.recording.clone();
        recording.attach_in(Probe { owner: Arc::downgrade(&fake.owner), h, tags: tags.clone() }, &[]).unwrap();
        fake.start_tile(
            h,
            TileStart {
                unit: Some(UnitHandle::fixture(0x900)),
                tiles: [(1, 3), (6, 3)],
                limit: -1,
                max_revs: Some(-1),
            },
            sim_world,
        );
        assert_eq!(*tags.lock().unwrap(), [TAG_TILE_RUN]);
        assert!(configure(fake.session(), Some(h), |_, s| !s.path().is_empty(), sim_world));
        fake.delete_tile(h, sim_world);
    }

    #[test]
    fn tile_reuse_retires_other_maps_and_grows_only_bounded_limits() {
        let mut fake = Fake { map_size: 8, ..Default::default() };
        let spec = TileSpec { map: Some(MapHandle::fixture(0x5000)), kind: MachineType::LAND };
        let h = (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.new_tile(spec, sim_world));
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            fake.start_tile(
                h,
                TileStart {
                    unit: Some(UnitHandle::fixture(0x900)),
                    tiles: [(1, 3), (6, 3)],
                    limit: -1,
                    max_revs: Some(-1),
                },
                sim_world,
            )
        });
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.grow_tile_limit(h, sim_world));
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.release_tile(h, true, sim_world));
        assert_eq!(
            (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| fake.claim_tile(
                    &mut [h].into(),
                    TileClaim::Fresh(TileSpec { kind: MachineType::new(9), ..spec }),
                    sim_world
                ))
                .machine,
            Some(h)
        );
        fake.session().update(|sim_world| {
            configure(
                fake.session(),
                Some(h),
                |_, s| {
                    assert_eq!((s.machine_type, s.goal().rev_limit), (MachineType::new(9), -1));
                    s.goal.rev_limit = STEP_BUDGET as i32 - 1;
                },
                sim_world,
            )
        });
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.grow_tile_limit(h, sim_world));
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.grow_tile_limit(h, sim_world));
        fake.session().update(|sim_world| {
            configure(
                fake.session(),
                Some(h),
                |_, s| {
                    assert_eq!((s.machine_type, s.goal().rev_limit), (MachineType::new(9), STEP_BUDGET as i32));
                },
                sim_world,
            )
        });
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.release_tile(h, true, sim_world));
        let fresh = (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| {
                fake.claim_tile(
                    &mut [h].into(),
                    TileClaim::Fresh(TileSpec { map: Some(MapHandle::fixture(0x6000)), kind: MachineType::CHAIN }),
                    sim_world,
                )
            })
            .machine
            .unwrap();
        assert_ne!(h, fresh);
        fake.session().inspect(|world| {
            assert!(world.tile_searches.machines.get(h).is_none());
            assert_eq!(world.tile_searches.machines.get(fresh).unwrap().machine_type, MachineType::CHAIN);
        });
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.delete_tile(fresh, sim_world));
    }

    #[test]
    fn tile_and_bounded_starts_install_their_own_budgets() {
        let sim_world = &mut crate::World::new();
        let mut fake = Fake { map_size: 32, ..Default::default() };
        let h = fake.new_tile(TileSpec { map: Some(MapHandle::fixture(0x5000)), kind: MachineType::LAND }, sim_world);
        let tiles = [(20, 0), (0, 13)];
        fake.start_tile(h, TileStart { unit: None, tiles, limit: 15, max_revs: None }, sim_world);
        assert_eq!(configure(fake.session(), Some(h), |_, s| s.goal().max_revs, sim_world), 800);
        fake.delete_tile(h, sim_world);

        let h = fake.prepare_bounded(Some(MapHandle::fixture(0x5000)), sim_world).unwrap();
        for (requested, expected) in [(-1, 200), (600, 200), (41, 41)] {
            assert_eq!(
                fake.bounded_window(
                    Some(MapHandle::fixture(0x5000)),
                    tiles,
                    BoundedBudget::Find { unit: None, requested },
                    sim_world
                ),
                (expected, 32)
            );
        }
        assert_eq!(
            fake.bounded_window(Some(MapHandle::fixture(0x5000)), tiles, BoundedBudget::Short(240), sim_world),
            (240, 32)
        );
        let goal = configure(fake.session(), Some(h), |_, s| s.goal(), sim_world);
        assert_eq!((goal.start, goal.goal, goal.max_revs), (point(tiles[0]), point(tiles[1]), 240));
        // Reading the result now also releases the bounded search for reuse.
        assert_eq!(fake.short_result(h, None, sim_world).1, tiles[1]);
        let reset = configure(fake.session(), Some(h), |_, s| s.goal(), sim_world);
        assert_eq!((reset.start, reset.goal, reset.max_revs), (point((0, 0)), point((0, 0)), -1));
        fake.free_bounded(sim_world);
    }

    #[test]
    fn a_path_search_goes_around_a_wall() {
        let sim_world = &mut crate::World::new();
        let mut fake = Fake { map_size: 8, walls: (1..=5).map(|y| (3, y)).collect(), ..Default::default() };
        assert!(take_search_samples(sim_world, std::time::Instant::now).is_empty());
        let h = fake.new_tile(TileSpec { map: Some(MapHandle::fixture(0x5000)), kind: MachineType::LAND }, sim_world);
        assert!(!fake.start_tile(
            h,
            TileStart {
                unit: Some(UnitHandle::fixture(0x900)),
                tiles: [(1, 3), (6, 3)],
                limit: -1,
                max_revs: Some(-1)
            },
            sim_world
        ));
        let other = crate::World::new();
        assert!(take_search_samples(&other, std::time::Instant::now).is_empty());
        let samples = take_search_samples(sim_world, std::time::Instant::now);
        assert_eq!(samples.len(), 1);
        assert_eq!((samples[0].from, samples[0].to), (point((1, 3)), point((6, 3))));
        assert!(take_search_samples(sim_world, std::time::Instant::now).is_empty());
        configure(
            fake.session(),
            Some(h),
            |_, s| {
                assert_eq!(s.goal().continent, 3);
                assert!(s.goal().avoid_units);
                let path = s.path();
                assert_eq!(path.first(), Some(&TilePoint { x: 6, y: 3 }));
                assert_eq!(path.last(), Some(&TilePoint { x: 1, y: 3 }));
                assert!(path.iter().all(|p| !(p.x == 3 && (1..=5).contains(&p.y))), "{path:?}");
                assert_eq!(s.goal().start_bounds, AStarRect { bottom: 6, left: 0, right: 4, top: 0 });
            },
            sim_world,
        );
        fake.delete_tile(h, sim_world);
        assert_eq!(*fake.refs.borrow(), [(true, 0x900), (false, 0x900)].map(note));
        assert_eq!(fake.views, 0);
    }

    #[test]
    fn routing_land_column_reaches_the_far_side_of_a_single_gap() {
        let world = &mut crate::World::new();
        let mut fake =
            Fake { map_size: 12, walls: (0..12).filter(|&y| y != 8).map(|y| (5, y)).collect(), ..Default::default() };
        let h = fake.new_tile(TileSpec { map: Some(MapHandle::fixture(0x5000)), kind: MachineType::LAND }, world);
        for y in 1..=4 {
            let order = TileStart {
                unit: UnitHandle::from_raw(0x900 + y as usize),
                tiles: [(2, y), (9, y)],
                limit: -1,
                max_revs: Some(-1),
            };
            assert!(!fake.start_tile(h, order, world));
            configure(
                fake.session(),
                Some(h),
                |_, s| {
                    let path = s.path();
                    assert!(!s.goal().flags[FAILED], "member {y}: {path:?}");
                    assert_eq!(path.first(), Some(&TilePoint { x: 9, y }));
                    assert_eq!(path.last(), Some(&TilePoint { x: 2, y }));
                    assert!(path.contains(&TilePoint { x: 5, y: 8 }));
                    assert!(path.iter().all(|p| p.x != 5 || p.y == 8));
                },
                world,
            );
        }
        fake.delete_tile(h, world);
    }

    #[test]
    fn blocked_tiles_are_marked_before_the_search() {
        let mut fake = Fake { map_size: 8, blocked: vec![TilePoint { x: 2, y: 2 }], ..Default::default() };
        let mut s = PathSearch::new(false, MachineType::LAND, Some(MapHandle::fixture(0x5000)));
        fake.session().update(|world| s.bind_walker(&fake, world, Some(UnitHandle::fixture(0x900))));
        s.goal.start = TilePoint { x: 0, y: 2 };
        s.goal.goal = TilePoint { x: 4, y: 2 };
        let h = fake.session().update(|world| world.tile_searches.insert(s));
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.run_tile(h, false, sim_world));
        let (_, mut s, _) = fake.session().update(|sim_world| take_search(fake.session(), Some(h), sim_world)).unwrap();
        let notes = s.search_view.as_mut().unwrap().notes.take();
        assert_eq!(notes[0], (NoteKind::MarkTile, [2, 2, 0, 0, 0], 0));
        assert!(!s.path().contains(&TilePoint { x: 2, y: 2 }));
        // the goal's offsets on the points
        assert_eq!(s.points()[0], EePathPoint { x: 4.5, y: 2.5, z: 0.0 });
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| s.destroy(&mut fake, sim_world));
    }

    #[test]
    fn replacement_reads_dimensions_after_the_old_walker_is_released() {
        let sim_world = &mut crate::World::new();
        let mut fake = Fake { map_size: 8, ..Default::default() };
        let h = fake.new_tile(TileSpec { map: Some(MapHandle::fixture(0x5000)), kind: MachineType::LAND }, sim_world);
        let args = TileStart {
            unit: Some(UnitHandle::fixture(0x900)),
            tiles: [(1, 1), (3, 3)],
            limit: -1,
            max_revs: Some(-1),
        };
        fake.start_tile(h, args, sim_world);
        fake.resize_on_release = Some((h, 6));
        fake.start_tile(h, TileStart { unit: Some(UnitHandle::fixture(0x901)), ..args }, sim_world);
        assert_eq!(configure(fake.session(), Some(h), |_, s| s.m.map_width, sim_world), 6);
        fake.delete_tile(h, sim_world);
        assert_eq!(*fake.refs.borrow(), [(true, 0x900), (false, 0x900), (true, 0x901), (false, 0x901)].map(note));
    }

    #[test]
    fn the_saved_search_comes_back() {
        let mut fake = Fake { map_size: 8, ..Default::default() };
        let mut s = PathSearch::new(false, MachineType::LAND, Some(MapHandle::fixture(0x5000)));
        fake.session().update(|world| s.bind_walker(&fake, world, Some(UnitHandle::fixture(0x900))));
        s.goal.start = TilePoint { x: 0, y: 0 };
        s.goal.goal = TilePoint { x: 7, y: 5 };
        s.goal.max_revs = 3;
        let h = fake.session().update(|world| world.tile_searches.insert(s));
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.run_tile(h, false, sim_world));
        let (_, s, _) = fake.session().update(|sim_world| take_search(fake.session(), Some(h), sim_world)).unwrap();
        let mut rec = EePathSavedMachine::default();
        let mut lists = EePathSavedLists::default();
        assert!(s.save(&mut rec, &mut lists));
        // At the three-step limit the machine restarts on the nearest
        // accepted tile. The request still points at the original goal.
        assert_eq!(rec.goal, [7, 5]);
        assert_eq!(rec.tile, [3, 3]);
        let spec = TileSpec { map: Some(MapHandle::fixture(0x5000)), kind: MachineType::LAND };
        let bad = TileLoad { unit: Some(UnitHandle::fixture(0x901)), saved: &rec, lists: &EePathSavedLists::default() };
        let ClaimedSearch { machine: failed, ready: loaded, .. } = (fake.owner.clone().as_ref()
            as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.claim_tile(&mut Default::default(), TileClaim::Fixture(spec, bad), sim_world));
        assert!(!loaded);
        assert_eq!(*fake.refs.borrow(), [(true, 0x900)].map(note));
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.delete_tile(failed.unwrap(), sim_world));
        let input = TileLoad { unit: Some(UnitHandle::fixture(0x901)), saved: &rec, lists: &lists };
        let ClaimedSearch { machine: h, ready: loaded, .. } = (fake.owner.clone().as_ref()
            as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| fake.claim_tile(&mut Default::default(), TileClaim::Fixture(spec, input), sim_world));
        assert!(loaded);
        let (_, t, _) = fake.session().update(|sim_world| take_search(fake.session(), h, sim_world)).unwrap();
        let mut rec2 = EePathSavedMachine::default();
        let mut lists2 = EePathSavedLists::default();
        assert_eq!(t.goal().goal, TilePoint { x: 7, y: 5 });
        assert_eq!(t.m.tile, TilePoint { x: 3, y: 3 });
        assert!(t.save(&mut rec2, &mut lists2));
        assert_eq!(rec, rec2);
        assert_eq!(lists, lists2);
        assert_eq!(t.goal().unit, Some(UnitHandle::fixture(0x901)));
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| t.destroy(&mut fake, sim_world));
        (fake.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| s.destroy(&mut fake, sim_world));
    }
}
