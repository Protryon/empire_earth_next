//! Unit path goals test tiles and compute costs through `PathView`. Bounded
//! searches also check the search window. Each hook reads the current goal
//! because its modifier can move the destination between calls.

use super::modifier_obj::TileModifier;
use crate::astar::continent_grid::TilePoint;
use crate::astar::machine::TileStep;
use crate::astar::modifiers::{ModView, Skip, CARDINAL_DIRECTIONS};
use crate::astar::storage::AStarRect;
use crate::ids::UnitId;
use crate::units::uu_tiles::tile_in_direction;

/// The path goals' further view queries (`ee/EEAIAStarView.h`).
pub trait PathView: ModView {
    /// `GetCrowdCost`: +50 per idle or attacking collidable unit (+150 for a big one when the walker is small)
    fn crowd_cost(&mut self, walker: Option<UnitId>, x: i32, y: i32) -> i32;
    fn is_wide(&mut self, walker: Option<UnitId>) -> bool;
    fn ignores_formation(&mut self, walker: Option<UnitId>) -> bool;
    fn rank_probe_blocked(&mut self, walker: Option<UnitId>, continent_id: u16, x: i32, y: i32) -> bool;
    /// the modifier's `CanEnter` (one noted query)
    fn can_enter(&mut self, modifier: TileModifier, x: i32, y: i32, at_goal: bool) -> bool;
    /// One recorded cost query, including the previous tile if the search has one.
    fn modifier_cost(&mut self, modifier: TileModifier, step: TileStep) -> i32;
}

/// A path goal's state (`EEAIAStarGoalBase` and `EEAIAStarPathfindingGoalBase` members, the bounded goal's
/// window, the machine's members its hooks read).
#[derive(Clone, Copy, Debug)]
pub struct EeAStarPathGoal {
    /// `EEAIAStarBoundedPathGoal`: tiles outside `bounds` are refused
    pub bounded: bool,
    /// `mBounds` (the bounded goal's)
    pub bounds: AStarRect,
    /// `mGoalTile`
    pub target: TilePoint,
    /// `unit`
    pub walker: Option<UnitId>,
    /// `mModifier` (absent for default tests and costs)
    pub modifier: Option<TileModifier>,
    /// `mContinentID`
    pub continent_id: u16,
    /// the machine's `mCheckCorners`
    pub check_corners: bool,
    /// `mAcceptNearest`, `mSearchFailed`, `mTookNearest`
    pub accept_nearest: bool,
    pub search_failed: bool,
    pub took_nearest: bool,
    /// the machine's `mRevs` and `GetMaxRevs()` (the goal's `mMaxRevs`)
    pub revs: i32,
    pub max_revs: i32,
}

/// 0x19a3f / 0x1990c: the modifier decides, else not a map edge, terrain the walker can move on, every unit passable.
fn accept_on_map<V: PathView + ?Sized>(goal: &EeAStarPathGoal, view: &mut V, x: i32, y: i32, at_goal: bool) -> bool {
    if let Some(modifier) = goal.modifier {
        return view.can_enter(modifier, x, y, at_goal);
    }
    if view.is_edge(x, y) {
        return false;
    }
    let terrain = view.terrain(x, y);
    if !view.can_move_on(goal.walker, terrain) {
        return false;
    }
    view.are_passable(goal.walker, x, y, Skip::None)
}

/// 0x199fa / 0xf4bc (`AcceptTile`): on the map (and, bounded, inside the window), then `accept_on_map`.
pub fn accept_tile<V: PathView + ?Sized>(
    goal: &EeAStarPathGoal,
    view: &mut V,
    tile @ TilePoint { x, y }: TilePoint,
    at_goal: bool,
) -> bool {
    if view.has_tile(x, y) && (!goal.bounded || goal.bounds.contains(tile)) {
        return accept_on_map(goal, view, x, y, at_goal);
    }
    false
}

/// 0x19595 / 0xee51 (`GetDefaultCost`): 10 straight or 14 diagonal, plus the crowd off the goal tile; doubled for a
/// wide ranked walker when a probe a rank away is blocked (the probe's continent test uses the walker's continent).
pub fn default_cost<V: PathView + ?Sized>(goal: &EeAStarPathGoal, view: &mut V, step: TileStep) -> i32 {
    let TilePoint { x, y } = step.to;
    let mut cost = step.base_cost();
    if step.to != goal.target {
        cost = cost.wrapping_add(view.crowd_cost(goal.walker, x, y));
    }
    if !view.is_wide(goal.walker) {
        return cost;
    }
    let range = view.formation_rank(goal.walker);
    if range == 0 || view.ignores_formation(goal.walker) {
        return cost;
    }
    for direction in CARDINAL_DIRECTIONS {
        let [tx, ty] = tile_in_direction([x, y], direction, range);
        if view.rank_probe_blocked(goal.walker, goal.continent_id, tx, ty) {
            return cost.wrapping_mul(2);
        }
    }
    cost
}

/// `GetCost` (0x19528 and 0xede4) asks the modifier when present, otherwise it uses the default cost.
pub fn get_cost<V: PathView + ?Sized>(goal: &EeAStarPathGoal, view: &mut V, step: TileStep) -> i32 {
    match goal.modifier {
        Some(modifier) => view.modifier_cost(modifier, step),
        None => default_cost(goal, view, step),
    }
}

/// 0x191d1 / 0xeb14 (`IsGoalNode`, without the bounded goal's `CheckNode`, which the caller calls after): no node, the
/// goal tile, or a neighbour of an unenterable goal (a diagonal one also needs both corner tiles enterable while corner
/// checks are on).
pub fn is_goal_node<V: PathView + ?Sized>(goal: &EeAStarPathGoal, view: &mut V, node: Option<TilePoint>) -> bool {
    let Some(tile) = node else {
        return true;
    };
    let dx = tile.x.wrapping_sub(goal.target.x);
    let dy = tile.y.wrapping_sub(goal.target.y);
    if dx.wrapping_abs() > 1 || dy.wrapping_abs() > 1 {
        return false;
    }
    if tile == goal.target {
        return true;
    }
    if accept_tile(goal, view, goal.target, true) {
        return false;
    }
    if !goal.check_corners || dx.wrapping_abs() != 1 || dy.wrapping_abs() != 1 {
        return true;
    }
    // The view records both probes, in order. A blocked first corner rules out the diagonal immediately.
    accept_tile(goal, view, TilePoint { x: goal.target.x, y: tile.y }, false)
        && accept_tile(goal, view, TilePoint { x: tile.x, y: goal.target.y }, false)
}

/// A popped goal wins even on the last permitted expansion. A missing node
/// means exhaustion or a budget stop. Only the former selects the nearest
/// fallback here, since a budget stop can still have an open frontier.
pub fn search_done<V: PathView + ?Sized>(
    goal: &mut EeAStarPathGoal,
    view: &mut V,
    current: Option<TilePoint>,
    has_open: bool,
) {
    match current {
        None => {
            if !has_open {
                goal.search_failed = true;
                goal.took_nearest = goal.accept_nearest;
            }
        }
        Some(tile) => {
            if tile.x.wrapping_sub(goal.target.x).wrapping_abs() <= 1
                && tile.y.wrapping_sub(goal.target.y).wrapping_abs() <= 1
            {
                goal.search_failed = !accept_tile(goal, view, tile, true);
                goal.took_nearest = goal.accept_nearest;
                return;
            }
        }
    }
    if !goal.search_failed {
        goal.search_failed = goal.max_revs != -1 && goal.revs >= goal.max_revs;
    }
}
