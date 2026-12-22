//! Graph planners carry influence weights directly into each search and save.
//! Tile plans belong to a single path goal. Each query borrows the search's
//! World and sees the goal values for that expansion.
//! The slots' bodies are `modifiers.rs` (the tile tests and costs, over a quiet world view) and the route planners'
//! below, over the sub sectors' records: their gates (`IsPassable`, `IsGateOpen`, the tiles' units through the world
//! views), their links, and for the enemy avoidance the influence table (`ee_sim::cp::influence`).
//! The snow planner's hill is the
//! continent manager's `GetHillAt` (its CNTQ record).

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::astar::graph::Obj;
use crate::astar::graph_search::EeAStarGraphGoalRec;
use crate::astar::modifiers::{self, EeAStarStepGoal, EeAStarStorm};
use crate::astar::path_search::EeAStarPathGoalRec;
use crate::astar::pm::EePathSavedGraph;
use crate::astar::storage::AStarRect;
use crate::astar::sub_sector_pass::GateCheck;
use crate::astar::world_view::view_hill_at;
use crate::astar::world_view::{EeAStarWorldView, SearchView};
use crate::ids::UnitHandle;
use crate::world::game_hooks::GameWorld;
use crate::world::WorldView;

/// `EECPASGWeights` and the player and enemy of an influence-cost route planner
/// (`EEAIGPGModiferUseInfluenceCostsBase`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Influence {
    pub weights: [f32; 15],
    pub player: u32,
    pub enemy: u32,
}

/// `EEAIBPGModifierStormShaper`'s members.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct StormShaper {
    pub inner: AStarRect,
    pub outer: AStarRect,
    pub distance_squared: i32,
    pub steps: i32,
    pub max_steps: i32,
    pub snow: bool,
    pub rain: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    /// the path manager's sea and space modifiers of an unbounded goal (`EEAIPathGoalModifierSea` / `Space`)
    PlainSea,
    PlainSpace,
    /// `EEAIBPGModifierSea` / `Space`
    BoundedSea,
    BoundedSpace,
    /// `EEAIBPGModifierEnemyIsAttackableByUnit`: the walker and its squared range
    Attackable {
        unit: UnitHandle,
        range_squared: f32,
    },
    /// `EEAIBPGModifierWallsDoNotBlock`
    WallsDoNotBlock,
    /// `EEAIGPGModifierComputerPlayerWallPather`
    WallPather,
    /// `EEAIBPGModifierStormShaper`
    Storm(StormShaper),
}

/// An immutable graph planning policy. No live goal or registry entry is needed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GraphPlanner {
    /// `EEAIGPModifierEnemyAvoidance`, `EEAIGPGModifierComputerPlayerWallPlanner`
    EnemyAvoidance(Influence),
    WallPlanner(Influence),
    /// `EEAIGPGModifierStormRoutePlannerRain` / `Snow`
    StormRain,
    StormSnow,
}

/// The saved graph modifier kinds (pm.rs `EE_PATH_MODIFIER_*`; 3..8 were the deleted attack sub groups' planners).
pub(crate) const SAVED_NONE: i64 = 0;
pub(crate) const SAVED_ENEMY_AVOIDANCE: i64 = 1;
pub(crate) const SAVED_WALL_PLANNER: i64 = 2;
pub(crate) const SAVED_STORM_RAIN: i64 = 9;
pub(crate) const SAVED_STORM_SNOW: i64 = 10;

/// The machine types with a modifier of their own (`EEAIMachineType`: water 2, space 0x10).
const MACHINE_WATER: i64 = 2;
const MACHINE_SPACE: i64 = 0x10;

/// `kAITileLand`, `kAITileWall`, `kAITileGate`
const TILE_LAND: i32 = 1;
const TILE_WALL: i32 = 0xd;
const TILE_GATE: i32 = 0xe;

/// The machine's sea or space planning policy. Land uses the default path rules.
pub(super) fn new_for_machine(machine_type: i64, bounded: bool) -> Option<TilePlan> {
    Some(TilePlan(match (machine_type, bounded) {
        (MACHINE_WATER, false) => Kind::PlainSea,
        (MACHINE_WATER, true) => Kind::BoundedSea,
        (MACHINE_SPACE, false) => Kind::PlainSpace,
        (MACHINE_SPACE, true) => Kind::BoundedSpace,
        _ => return None,
    }))
}

/// Cost and passability use only these inputs. The attackable plan can move
/// the destination during expansion, but it never changes these fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileModifier {
    kind: Kind,
    unit: Option<UnitHandle>,
    start: crate::astar::continent_grid::TilePoint,
    avoid_units: bool,
    is_bounded: bool,
    goal_bounds: AStarRect,
}

impl TilePlan {
    pub(super) fn inputs(self, goal: &EeAStarPathGoalRec) -> TileModifier {
        TileModifier {
            kind: self.0,
            unit: goal.unit,
            start: goal.start,
            avoid_units: goal.avoid_units,
            is_bounded: goal.is_bounded,
            goal_bounds: goal.goal_bounds,
        }
    }
}

pub(super) struct TileQuery<'a> {
    world: &'a crate::World,
    modifier: TileModifier,
}

impl TileModifier {
    pub(super) fn query(self, world: &crate::World) -> TileQuery<'_> {
        TileQuery { world, modifier: self }
    }
}

impl TileQuery<'_> {
    /// The goal's unit in the query's world.
    fn walker(&self) -> Option<crate::ids::UnitId> {
        self.world.units().id_of_handle(self.modifier.unit)
    }

    fn with_view<R>(&self, f: impl FnOnce(&mut SearchView<'_>) -> R) -> R {
        let map = self.world.map().map_or(0, |map| map.as_handle());
        let mut view = EeAStarWorldView { map, ..Default::default() };
        f(&mut view.bind(self.world))
    }
}

/// `GetStepCost(sea, ..)` over `mGoal`.
#[allow(clippy::too_many_arguments)]
fn step_cost(r: &TileQuery, sea: bool, fx: i32, fy: i32, x: i32, y: i32, px: i32, py: i32) -> i32 {
    let g = &r.modifier;
    let goal = EeAStarStepGoal {
        walker: r.walker(),
        avoid_units: g.avoid_units,
        is_bounded: g.is_bounded,
        goal_bounds: g.goal_bounds,
    };
    r.with_view(|v| modifiers::step_cost(v, &goal, sea, fx, fy, x, y, px, py))
}

fn storm_state(s: &StormShaper, start: crate::astar::continent_grid::TilePoint) -> EeAStarStorm {
    EeAStarStorm {
        inner: s.inner,
        outer: s.outer,
        distance_squared: s.distance_squared,
        snow: s.snow,
        rain: s.rain,
        start_x: start.x,
        start_y: start.y,
    }
}

/// `U2DPoint<long>::DistanceToSquaredF`: the x term squared as a float plus the y term's.
pub(crate) fn distance_squared_f(ax: i32, ay: i32, bx: i32, by: i32) -> f32 {
    let dx = ax.wrapping_sub(bx);
    let dy = ay.wrapping_sub(by);
    dx.wrapping_mul(dx) as f32 + dy.wrapping_mul(dy) as f32
}

impl TileQuery<'_> {
    /// The tile modifier's `GetCost` (slot +0x04).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cost(&self, fx: i32, fy: i32, x: i32, y: i32, px: i32, py: i32) -> i32 {
        match self.modifier.kind {
            Kind::PlainSea => step_cost(self, true, fx, fy, x, y, px, py),
            // the bounded ones share the space slot (ICF): GetStepCost(false, ..) at sea too
            Kind::PlainSpace | Kind::BoundedSea | Kind::BoundedSpace => step_cost(self, false, fx, fy, x, y, px, py),
            Kind::Attackable { .. } => 10,
            Kind::WallsDoNotBlock | Kind::WallPather => modifiers::straight_or_diagonal(fx, fy, x, y),
            Kind::Storm(s) => {
                let st = storm_state(&s, self.modifier.start);
                self.with_view(|v| modifiers::storm_cost(v, &st, x, y))
            }
        }
    }

    /// The tile modifier's `CanEnter` (slot +0x08).
    pub(super) fn can_enter(&self, x: i32, y: i32, draws: &mut super::world_view::SearchDraws) -> bool {
        match self.modifier.kind {
            Kind::PlainSea | Kind::PlainSpace | Kind::BoundedSea | Kind::BoundedSpace => {
                self.with_view(|v| modifiers::is_passable(v, self.walker(), x, y))
            }
            Kind::Attackable { unit, .. } => {
                let walker = self.world.units().id_of_handle(unit);
                self.with_view(|v| modifiers::attacker_can_enter(v, walker, x, y))
            }
            Kind::WallsDoNotBlock => {
                let w = self.walker();
                self.with_view(|v| modifiers::walls_can_enter(v, w, x, y))
            }
            Kind::WallPather => {
                let w = self.walker();
                self.with_view(|v| modifiers::wall_pather_can_enter(v, w, x, y))
            }
            Kind::Storm(s) => {
                let st = storm_state(&s, self.modifier.start);
                self.with_view(|v| {
                    v.draws = *draws;
                    let enters = modifiers::storm_can_enter(v, &st, x, y);
                    *draws = v.draws;
                    enters
                })
            }
        }
    }
}

impl TilePlan {
    /// The bounded modifier's `CheckNode` (slot +0x0c; its result unused): the attackable modifier moves the
    /// destination and the goal tile onto a node within range of the destination.
    pub(crate) fn check_node(&self, g: &mut EeAStarPathGoalRec, node: Option<(i32, i32)>) -> bool {
        match self.0 {
            Kind::Attackable { range_squared, .. } => {
                let Some((x, y)) = node else { return true };
                if distance_squared_f(x, y, g.destination.x, g.destination.y) <= range_squared {
                    g.destination.x = x;
                    g.destination.y = y;
                    g.goal = g.destination;
                    return true;
                }
                false
            }
            Kind::Storm(s) => node.is_none() || s.steps >= s.max_steps,
            _ => node.is_none(),
        }
    }
}

// ---- the route planners (the graph searches: graph_search.rs)

/// Resolve both sub-sectors and their parents against the graph run's world.
struct SectorStep {
    other: bool,
    straight: bool,
    kind: i32,
    location: crate::astar::hull::EeHullPoint,
}

impl SectorStep {
    fn read(areas: &super::objects::AreaTable, from: Obj, to: Obj) -> Self {
        let dest = areas.sub(to);
        let a = areas.sub(from).and_then(|s| s.sector);
        let b = dest.and_then(|s| s.sector);
        let center = |h| areas.sector(h).map(|s| s.center).unwrap_or_default();
        let straight = if a == b {
            true
        } else {
            let (a, b) = (center(a), center(b));
            a.x == b.x || a.y == b.y
        };
        Self {
            other: a != b,
            straight,
            kind: dest.map_or(0, |s| s.kind),
            location: dest.map(|s| s.location).unwrap_or_default(),
        }
    }

    /// Enemy influence applies a fixed penalty to a step, regardless
    /// of the number of hostile units in the surrounding nine regions.
    fn avoidance_cost(&self, size: i32, enemy_sum: impl FnOnce(crate::cp::influence::EeCpRect) -> i32) -> i32 {
        let cost = self.cost();
        if size == 0 {
            return cost;
        }
        let (rx, ry) = (self.location.x / size, self.location.y / size);
        let rect = crate::cp::influence::EeCpRect {
            left: rx.wrapping_sub(1),
            top: ry.wrapping_sub(1),
            right: rx.wrapping_add(1),
            bottom: ry.wrapping_add(1),
        };
        if enemy_sum(rect) > 0 {
            cost + 350
        } else {
            cost
        }
    }

    fn cost(&self) -> i32 {
        if !self.other {
            1
        } else if self.straight {
            10
        } else {
            14
        }
    }
}

/// `EEAIGraphHasPassableLink`: no link of the destination to `from`, or one with a passable end.
pub(super) fn has_passable_link(
    areas: &super::objects::AreaTable,
    flags: &[bool; 17],
    sector: &super::sector_rec::EeAStarSubSectorRecord,
    from: Obj,
) -> bool {
    let id = areas.sub(from).map_or(0, |s| s.id);
    let links = sector.lists.links_of(id);
    let pass = |h| areas.sub(h).is_some_and(|s| flags.get(s.kind as usize).copied().unwrap_or(false));
    links.is_empty() || links.iter().rev().any(|link| pass(link.first) || pass(link.second))
}

/// Resolve the destination, gate and link endpoints in one read. No path-manager callbacks run here.
fn planner_can_enter(
    world: &crate::World,
    goal: &EeAStarGraphGoalRec,
    sector: Obj,
    from: Obj,
    check: GateCheck,
    player: Option<crate::ids::PlayerId>,
) -> bool {
    let areas = world.areas();
    let Some(dest) = areas.sub_object(sector) else { return false };
    let kind = dest.rec.kind;
    let pass = goal.path_flags.get(kind as usize).copied().unwrap_or(false)
        || (kind == TILE_GATE && check.allows(world, dest, player));
    pass && (from.is_none()
        || dest.rec.lists.links.is_empty()
        || has_passable_link(areas, &goal.path_flags, &dest.rec, from))
}

impl GraphPlanner {
    /// The route planner's `CanEnter(sector, from)` (slot +0x08).
    pub(crate) fn graph_can_enter(
        &self,
        world: &crate::World,
        goal: &EeAStarGraphGoalRec,
        sector: Obj,
        from: Obj,
    ) -> bool {
        match *self {
            GraphPlanner::EnemyAvoidance(i) => planner_can_enter(
                world,
                goal,
                sector,
                from,
                GateCheck::Path,
                crate::ids::PlayerId::from_index(i.player as usize),
            ),
            GraphPlanner::WallPlanner(i) => planner_can_enter(
                world,
                goal,
                sector,
                from,
                GateCheck::Wall,
                crate::ids::PlayerId::from_index(i.player as usize),
            ),
            GraphPlanner::StormRain | GraphPlanner::StormSnow => true,
        }
    }

    /// The route planner's `GetCost(parent, to)` (slot +0x04; `from` the parent node's sub sector).
    pub(crate) fn graph_cost(&self, world: &crate::World, from: Obj, to: Obj) -> i32 {
        let step = || SectorStep::read(world.areas(), from, to);
        match *self {
            GraphPlanner::EnemyAvoidance(i) => {
                // Evaluate this world's influence against the step's own sector snapshot.
                let route = step();
                if let Some(view) = WorldView::from_world(world) {
                    let Some(table) = world.live_influence.as_ref() else { return route.cost() };
                    route.avoidance_cost(table.region_size(), |rect| {
                        crate::cp::ffi::influence_enemies(table, &view, i.player, rect, true, true)
                    })
                } else if world.standalone_match() {
                    let Some(table) = world.map().and_then(|map| map.standalone_influence.as_deref()) else {
                        return route.cost();
                    };
                    route.avoidance_cost(table.region_size(), |rect| table.installed_enemy_sum(world, i.player, rect))
                } else {
                    route.cost()
                }
            }
            GraphPlanner::WallPlanner(_) => step().cost(),
            GraphPlanner::StormRain | GraphPlanner::StormSnow => {
                let snow = *self == GraphPlanner::StormSnow;
                let SectorStep { other, straight, kind, location: loc } = step();
                let hill = snow
                    && (kind == TILE_LAND || kind == TILE_WALL || kind == TILE_GATE)
                    && view_hill_at(world, loc.x as i32, loc.y as i32).is_some();
                let cost = if snow {
                    crate::app::storm::snow_cost(other, straight, kind, &mut || hill)
                } else {
                    crate::app::storm::rain_cost(other, straight, kind)
                };
                cost as i32
            }
        }
    }

    /// Save the planner kind and any influence weights.
    pub(crate) fn save(&self, out: &mut EePathSavedGraph) -> i64 {
        let (kind, i) = match *self {
            GraphPlanner::EnemyAvoidance(i) => (SAVED_ENEMY_AVOIDANCE, i),
            GraphPlanner::WallPlanner(i) => (SAVED_WALL_PLANNER, i),
            GraphPlanner::StormRain => return SAVED_STORM_RAIN,
            GraphPlanner::StormSnow => return SAVED_STORM_SNOW,
        };
        out.weights = i.weights;
        out.modifier_player = i.player;
        out.modifier_enemy = i.enemy;
        kind
    }
}

/// A saved route planner back, none for a kind that cannot be made.
pub(crate) fn from_saved(s: &EePathSavedGraph) -> Option<GraphPlanner> {
    let i = Influence { weights: s.weights, player: s.modifier_player, enemy: s.modifier_enemy };
    match i64::from(s.modifier) {
        SAVED_ENEMY_AVOIDANCE => Some(GraphPlanner::EnemyAvoidance(i)),
        SAVED_WALL_PLANNER => Some(GraphPlanner::WallPlanner(i)),
        SAVED_STORM_RAIN => Some(GraphPlanner::StormRain),
        SAVED_STORM_SNOW => Some(GraphPlanner::StormSnow),
        _ => None,
    }
}

/// `EEAIPathSubSector::AreLinksBlocked(other, flags)` (0x2c219's flags form): true unless `other` is a neighbour
/// (not `this`) with links to `this` and none of them has an end of a kind `flags` passes.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn sub_sector_links_blocked(
    areas: &super::objects::AreaTable,
    this: Obj,
    other: Obj,
    flags: &[bool; 17],
) -> bool {
    if other.is_none() || other == this || areas.sub(this).is_none_or(|s| !s.lists.neighbors.contains(&other)) {
        return true;
    }
    areas.sub(other).is_none_or(|dest| has_passable_link(areas, flags, dest, this))
}

// ---- search inputs

/// A bounded attack search holds both units until its modifier is reset.
/// Take both references while deciding that the search is required.
#[must_use]
pub(crate) struct AttackModifier {
    units: [UnitHandle; 2],
    plan: TilePlan,
}

impl AttackModifier {
    pub(crate) fn retain(world: &mut crate::World, unit: UnitHandle, target: UnitHandle) -> Self {
        let units = [unit, target];
        for handle in units {
            if let Some(key) = world.units().id_of_handle(handle) {
                world.units_mut().add_holder(key);
            }
        }
        let range = world
            .units()
            .get_by_handle(unit)
            .and_then(|u| world.upgrade(u.unit.mStats?.raw_u64()))
            .map_or(0.0, |s| s.fields.mRange);
        Self { units, plan: TilePlan(Kind::Attackable { unit, range_squared: range * range }) }
    }

    /// Keep both generations alive until the search returns or unwinds.
    pub(crate) fn search<R>(
        self,
        owner: &dyn GameWorld,
        world: &mut crate::World,
        search: impl FnOnce(TilePlan, &mut crate::World) -> R,
    ) -> R {
        use crate::units::group_host::GameGroups;
        use crate::units::group_obj::GroupHost;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| search(self.plan, world)));
        let mut groups = GameGroups::for_owner(owner);
        for unit in self.units {
            groups.dereference_unit(unit.raw_u64(), world);
        }
        match result {
            Ok(value) => value,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }
}

/// Planning policy owned by a tile search.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TilePlan(Kind);

impl TilePlan {
    pub fn walls() -> Self {
        Self(Kind::WallsDoNotBlock)
    }

    pub fn wall_pather() -> Self {
        Self(Kind::WallPather)
    }

    pub fn storm(inner: AStarRect, outer: AStarRect, max_steps: i32, rain: bool, snow: bool) -> Self {
        Self(Kind::Storm(StormShaper { inner, outer, distance_squared: 0x40, steps: 0, max_steps, snow, rain }))
    }
}

impl GraphPlanner {
    pub fn enemy_avoidance(player: u32) -> Self {
        Self::EnemyAvoidance(Influence { player, ..Default::default() })
    }

    pub fn wall(player: u32, enemy: u32) -> Self {
        Self::WallPlanner(Influence { player, enemy, ..Default::default() })
    }

    pub fn storm(rain: bool) -> Self {
        if rain {
            Self::StormRain
        } else {
            Self::StormSnow
        }
    }
}

#[cfg(test)]
#[path = "modifier_obj_tests.rs"]
mod tests;
