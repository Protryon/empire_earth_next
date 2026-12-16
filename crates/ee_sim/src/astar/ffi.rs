//! The C ABI of the tile searches' storage and machine. The C++ storage classes (`EEAIAStarStorage` and the
//! classes over it) own one `EeAStarStorage` each and forward to it; the C++ machine's `Run` calls `ee_astar_start`
//! and `ee_astar_expand` with its goal behind `EeAStarCallbacks`.
//!
//! While `ee_astar_start` / `ee_astar_expand` run, the callbacks must not call any `ee_astar_*` function on the same
//! storage: what the goals read of the storage during a search comes in the callbacks' arguments.

use crate::astar::area_goals::{AreaView, EeAStarBlocker, EeAStarContinentInfo, EeAStarPathAreaInfo};
use crate::astar::goals::View;
use crate::astar::graph::{self, GraphStorage};
use crate::astar::modifiers::{ModView, Skip, Unit};
use crate::astar::path_goals::PathView;
use crate::astar::storage::{Storage, NIL};
use crate::astar::world_view::EeAStarWorldView;
pub use ee_base::sparse::EeSparseArray;
use std::ffi::c_void;

/// A node as the goals and the capture see it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarNodeView {
    pub x: i32,
    pub y: i32,
    pub cost: u32,
    pub path_cost: i32,
    pub estimate: i32,
    pub has_parent: bool,
    pub parent_x: i32,
    pub parent_y: i32,
}

pub(crate) fn view(s: &Storage, node: i32) -> EeAStarNodeView {
    let n = s.node(node);
    let (has_parent, parent_x, parent_y) =
        if n.parent != NIL { (true, s.node(n.parent).x, s.node(n.parent).y) } else { (false, 0, 0) };
    EeAStarNodeView {
        x: n.x,
        y: n.y,
        cost: n.cost,
        path_cost: n.path_cost,
        estimate: n.estimate,
        has_parent,
        parent_x,
        parent_y,
    }
}

/// A goal's view (`EEAIAStarView`), as Rust function pointers over [`EeAStarWorldView`].
#[derive(Debug)]
pub struct EeAStarViewCallbacks {
    pub view: EeAStarWorldView,
    pub has_tile: fn(v: &CView<'_>, x: i32, y: i32) -> bool,
    pub terrain: fn(v: &CView<'_>, x: i32, y: i32) -> i32,
    pub is_edge: fn(v: &CView<'_>, x: i32, y: i32) -> bool,
    pub height_level: fn(v: &CView<'_>, x: i32, y: i32) -> i32,
    pub continent_id: fn(v: &CView<'_>, x: i32, y: i32) -> u16,
    /// a choke tile at `index` (its area serial)
    pub choke_tile: fn(v: &CView<'_>, index: i32) -> Option<u32>,
    // the modifiers' queries (`modifiers::ModView`)
    pub ai_value: fn(v: &CView<'_>, x: i32, y: i32) -> i32,
    pub tile_flag: fn(v: &CView<'_>, x: i32, y: i32) -> i32,
    pub can_move_on: fn(v: &CView<'_>, walker: Unit, terrain: i32) -> bool,
    pub are_passable: fn(v: &CView<'_>, walker: Unit, x: i32, y: i32, skip: Skip) -> bool,
    pub formation_rank: fn(v: &CView<'_>, walker: Unit) -> i32,
    pub step_blocker: fn(v: &CView<'_>, walker: Unit, sea: bool, x: i32, y: i32) -> bool,
    pub unit_region_state: fn(v: &CView<'_>, x: i32, y: i32) -> i32,
    pub epoch: fn(v: &CView<'_>, walker: Unit) -> i32,
    pub is_alone: fn(v: &CView<'_>, walker: Unit) -> bool,
    pub water_state: fn(v: &CView<'_>, walker: Unit) -> i32,
    pub is_sea_going: fn(v: &CView<'_>, walker: Unit) -> bool,
    pub has_hill: fn(v: &CView<'_>, x: i32, y: i32) -> bool,
    pub random_at_most: fn(v: &CView<'_>, chance: f32) -> bool,
    // the path goals' queries (`path_goals::PathView`)
    pub crowd_cost: fn(v: &CView<'_>, walker: Unit, x: i32, y: i32) -> i32,
    pub is_wide: fn(v: &CView<'_>, walker: Unit) -> bool,
    pub ignores_formation: fn(v: &CView<'_>, walker: Unit) -> bool,
    pub rank_probe_blocked: fn(v: &CView<'_>, walker: Unit, continent_id: u16, x: i32, y: i32) -> bool,
    pub can_enter: fn(v: &CView<'_>, modifier: *mut c_void, x: i32, y: i32, at_goal: bool) -> bool,
    #[allow(clippy::type_complexity)]
    pub modifier_cost: fn(
        v: &CView<'_>,
        modifier: *mut c_void,
        from_x: i32,
        from_y: i32,
        x: i32,
        y: i32,
        parent_x: i32,
        parent_y: i32,
    ) -> i32,
    // the area fills' queries (`area_goals::AreaView`)
    pub has_units: fn(v: &CView<'_>, x: i32, y: i32) -> bool,
    pub continent_at: fn(v: &CView<'_>, x: i32, y: i32) -> EeAStarContinentInfo,
    pub tile_value: fn(v: &CView<'_>, x: i32, y: i32) -> i32,
    pub path_area_at: fn(v: &CView<'_>, x: i32, y: i32) -> EeAStarPathAreaInfo,
    pub path_area: fn(v: &CView<'_>, id: u16) -> EeAStarPathAreaInfo,
    pub stored_path_area_id:
        fn(v: &CView<'_>, storage: Option<&crate::astar::flood::EeAStarFlood>, x: i32, y: i32) -> u16,
    pub resource_kind: fn(v: &CView<'_>, x: i32, y: i32) -> i32,
    pub has_blocker: fn(v: &CView<'_>, x: i32, y: i32) -> bool,
    pub first_blocker_id: fn(v: &CView<'_>, x: i32, y: i32) -> i32,
    pub first_blocker: fn(v: &CView<'_>, x: i32, y: i32) -> EeAStarBlocker,
    pub first_obstacle_id: fn(v: &CView<'_>, x: i32, y: i32) -> i32,
    pub own_wall_first: fn(v: &CView<'_>, x: i32, y: i32, player_id: i32) -> bool,
    pub area_gate_owner: fn(v: &CView<'_>, x: i32, y: i32, player_id: i32) -> i32,
    pub sector_gate_owner: fn(v: &CView<'_>, x: i32, y: i32, player_id: i32) -> i32,
    pub live_dock: fn(v: &CView<'_>, x: i32, y: i32) -> bool,
    pub live_space_dock: fn(v: &CView<'_>, x: i32, y: i32) -> bool,
}

/// A search retains its callbacks across ticks. Bind the session only while
/// evaluating a query, so a restored search always uses its current owner.
pub struct CView<'a> {
    pub(crate) callbacks: &'a EeAStarViewCallbacks,
    pub(crate) owner: &'a dyn crate::world::game_hooks::GameWorld,
}

impl std::ops::Deref for CView<'_> {
    type Target = EeAStarWorldView;
    fn deref(&self) -> &Self::Target {
        &self.callbacks.view
    }
}

impl CView<'_> {
    pub(crate) fn notes(&self) -> &crate::astar::search_note::Notes {
        &self.callbacks.view.notes
    }
}

impl View for CView<'_> {
    fn has_tile(&mut self, x: i32, y: i32) -> bool {
        (self.callbacks.has_tile)(self, x, y)
    }
    fn terrain(&mut self, x: i32, y: i32) -> i32 {
        (self.callbacks.terrain)(self, x, y)
    }
    fn is_edge(&mut self, x: i32, y: i32) -> bool {
        (self.callbacks.is_edge)(self, x, y)
    }
    fn height_level(&mut self, x: i32, y: i32) -> i32 {
        (self.callbacks.height_level)(self, x, y)
    }
    fn continent_id(&mut self, x: i32, y: i32) -> u16 {
        (self.callbacks.continent_id)(self, x, y)
    }
    fn choke_tile(&mut self, index: i32) -> Option<u32> {
        (self.callbacks.choke_tile)(self, index)
    }
}

impl ModView for CView<'_> {
    fn ai_value(&mut self, x: i32, y: i32) -> i32 {
        (self.callbacks.ai_value)(self, x, y)
    }
    fn tile_flag(&mut self, x: i32, y: i32) -> i32 {
        (self.callbacks.tile_flag)(self, x, y)
    }
    fn can_move_on(&mut self, walker: Unit, terrain: i32) -> bool {
        (self.callbacks.can_move_on)(self, walker, terrain)
    }
    fn are_passable(&mut self, walker: Unit, x: i32, y: i32, skip: Skip) -> bool {
        (self.callbacks.are_passable)(self, walker, x, y, skip)
    }
    fn formation_rank(&mut self, walker: Unit) -> i32 {
        (self.callbacks.formation_rank)(self, walker)
    }
    fn step_blocker(&mut self, walker: Unit, sea: bool, x: i32, y: i32) -> bool {
        (self.callbacks.step_blocker)(self, walker, sea, x, y)
    }
    fn unit_region_state(&mut self, x: i32, y: i32) -> i32 {
        (self.callbacks.unit_region_state)(self, x, y)
    }
    fn epoch(&mut self, walker: Unit) -> i32 {
        (self.callbacks.epoch)(self, walker)
    }
    fn is_alone(&mut self, walker: Unit) -> bool {
        (self.callbacks.is_alone)(self, walker)
    }
    fn water_state(&mut self, walker: Unit) -> i32 {
        (self.callbacks.water_state)(self, walker)
    }
    fn is_sea_going(&mut self, walker: Unit) -> bool {
        (self.callbacks.is_sea_going)(self, walker)
    }
    fn has_hill(&mut self, x: i32, y: i32) -> bool {
        (self.callbacks.has_hill)(self, x, y)
    }
    fn random_at_most(&mut self, chance: f32) -> bool {
        (self.callbacks.random_at_most)(self, chance)
    }
}

impl AreaView for CView<'_> {
    fn has_units(&mut self, x: i32, y: i32) -> bool {
        (self.callbacks.has_units)(self, x, y)
    }
    fn continent_at(&mut self, x: i32, y: i32) -> EeAStarContinentInfo {
        (self.callbacks.continent_at)(self, x, y)
    }
    fn tile_value(&mut self, x: i32, y: i32) -> i32 {
        (self.callbacks.tile_value)(self, x, y)
    }
    fn path_area_at(&mut self, x: i32, y: i32) -> EeAStarPathAreaInfo {
        (self.callbacks.path_area_at)(self, x, y)
    }
    fn path_area(&mut self, id: u16) -> EeAStarPathAreaInfo {
        (self.callbacks.path_area)(self, id)
    }
    fn stored_path_area_id(&mut self, storage: Option<&crate::astar::flood::EeAStarFlood>, x: i32, y: i32) -> u16 {
        (self.callbacks.stored_path_area_id)(self, storage, x, y)
    }
    fn resource_kind(&mut self, x: i32, y: i32) -> i32 {
        (self.callbacks.resource_kind)(self, x, y)
    }
    fn has_blocker(&mut self, x: i32, y: i32) -> bool {
        (self.callbacks.has_blocker)(self, x, y)
    }
    fn first_blocker_id(&mut self, x: i32, y: i32) -> i32 {
        (self.callbacks.first_blocker_id)(self, x, y)
    }
    fn first_blocker(&mut self, x: i32, y: i32) -> EeAStarBlocker {
        (self.callbacks.first_blocker)(self, x, y)
    }
    fn first_obstacle_id(&mut self, x: i32, y: i32) -> i32 {
        (self.callbacks.first_obstacle_id)(self, x, y)
    }
    fn own_wall_first(&mut self, x: i32, y: i32, player_id: i32) -> bool {
        (self.callbacks.own_wall_first)(self, x, y, player_id)
    }
    fn area_gate_owner(&mut self, x: i32, y: i32, player_id: i32) -> i32 {
        (self.callbacks.area_gate_owner)(self, x, y, player_id)
    }
    fn sector_gate_owner(&mut self, x: i32, y: i32, player_id: i32) -> i32 {
        (self.callbacks.sector_gate_owner)(self, x, y, player_id)
    }
    fn live_dock(&mut self, x: i32, y: i32) -> bool {
        (self.callbacks.live_dock)(self, x, y)
    }
    fn live_space_dock(&mut self, x: i32, y: i32) -> bool {
        (self.callbacks.live_space_dock)(self, x, y)
    }
}

impl PathView for CView<'_> {
    fn crowd_cost(&mut self, walker: Unit, x: i32, y: i32) -> i32 {
        (self.callbacks.crowd_cost)(self, walker, x, y)
    }
    fn is_wide(&mut self, walker: Unit) -> bool {
        (self.callbacks.is_wide)(self, walker)
    }
    fn ignores_formation(&mut self, walker: Unit) -> bool {
        (self.callbacks.ignores_formation)(self, walker)
    }
    fn rank_probe_blocked(&mut self, walker: Unit, continent_id: u16, x: i32, y: i32) -> bool {
        (self.callbacks.rank_probe_blocked)(self, walker, continent_id, x, y)
    }
    fn can_enter(&mut self, modifier: *mut c_void, x: i32, y: i32, at_goal: bool) -> bool {
        (self.callbacks.can_enter)(self, modifier, x, y, at_goal)
    }
    fn modifier_cost(
        &mut self,
        modifier: *mut c_void,
        from_x: i32,
        from_y: i32,
        x: i32,
        y: i32,
        px: i32,
        py: i32,
    ) -> i32 {
        (self.callbacks.modifier_cost)(self, modifier, from_x, from_y, x, y, px, py)
    }
}

// (the modifiers' slots: modifier_obj.rs, over modifiers.rs)

/// A graph node as the capture sees it (`EEAIAStarGraphStorage::CaptureNodes`): the parent's index in `parent_x`
/// and the node's own index in `parent_y`.
pub(crate) fn graph_view(s: &GraphStorage, node: i32) -> EeAStarNodeView {
    let n = s.node(node);
    EeAStarNodeView {
        x: n.x,
        y: n.y,
        cost: n.cost,
        path_cost: n.path_cost,
        estimate: n.estimate,
        has_parent: n.parent != graph::NIL,
        parent_x: if n.parent != graph::NIL { s.node(n.parent).index } else { 0 },
        parent_y: n.index,
    }
}
