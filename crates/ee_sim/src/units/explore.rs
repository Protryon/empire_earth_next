//! Exploration tracks rejected destinations in sparse save order. Movement,
//! visibility and path-area tests read the unit's own world. Shuffling,
//! random draws and path requests can reenter and run outside those reads.
//!
//! Determinism (RUST_PLAN 2.1): the search radius is the original's `unsigned long` (wrapping), the path area's
//! diagonal `(float)sqrt((double)...)` of 32-bit products, `UMFloatToLong` is `lrintf`.

use crate::astar::continent_grid::TilePoint;
use crate::astar::sparse::{PointList, SparseArray};
use crate::ids::{GoalId, UnitHandle};
use crate::units::rust_goal::{GoalAction, GoalArgs, GoalUpdate};

use crate::units::goal_obj::{detach_for, GoalOrder};
use crate::units::physics::lrintf;
use crate::units::rust_goal::{base_condition, EeUnitsGoalIo, GoalHost};
use crate::world::goal::GoalKind;
use std::sync::Arc;
mod checkpoint;

/// `kActionFindUnexploredArea`; the triggers the goal answers
pub(super) const ACTION_FIND_UNEXPLORED_AREA: i64 = 11002;
const ACTION_IDLE: i64 = 5000;
const TRIGGER_NO_UNEXPLORED_AREAS_LEFT: i64 = 8009;
const TRIGGER_SEARCHING_FOR_AREA_TO_EXPLORE: i64 = 11003;
/// `kUnitFamilyShip`
const FAMILY_SHIP: i64 = 9;
/// a tile off the map
const TILE_NONE: i32 = -10000;
/// a group of this size or more searches no ring and keeps looking for unexplored areas
const GROUP_LARGE: i64 = 5;

/// One explore goal's state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Explore {
    /// Searching mutates a private copy only if another order snapshot
    /// still holds the rejected destinations from before the callback.
    bad: Arc<SparseArray>,
    x: i32,
    y: i32,
    radius: u32,
    no_unexplored: bool,
    no_nonvisible: bool,
    /// Continue a fishing job when a new school is discovered. A player's
    /// explicit Explore command never sets this flag.
    pub(super) fishing: bool,
}

/// A boat with cargo still has a delivery to make. A queued order takes
/// precedence over automatic exploration, even during a search callback.
pub(super) fn can_scout_fish(world: &crate::World, worker: UnitHandle, goal: GoalId) -> bool {
    let Some(u) = crate::world::UnitView::from_world_handle(world, worker) else { return false };
    u.is_complex()
        && u.valid()
        && u.resource_amount() == 0
        && u.container_id().is_none()
        && u.class_in(world).is_some_and(|c| c.category() == super::world::CATEGORY_NAVAL_CITIZEN as u64)
        && u.player_in(world).is_some_and(|p| p.player().is_human() && !p.sees_all())
        && super::goals::with_queue_in(world, worker, 0, |q| q.len() == 1 && q.goal(0) == Some(Some(goal)))
            == Some(true)
}

impl Explore {
    pub(super) fn for_fish() -> Self {
        Self { fishing: true, ..Self::default() }
    }

    /// Resolve the command, current search and ship owner together. Looking
    /// up a lighthouse records a utility call, so leave it to the caller.
    pub(super) fn start_in(
        world: &crate::World,
        unit: &crate::world::UnitView,
        goal: GoalId,
    ) -> Option<(Self, Option<i32>)> {
        if i64::from(unit.command_type()) != ACTION_FIND_UNEXPLORED_AREA {
            return None;
        }
        let search = match GoalOrder::read_in(world.goals(), goal).body {
            crate::units::rust_goal::BodySnapshot::Explore(state) => state,
            _ => Self::default(),
        };
        let ship =
            !search.no_unexplored && unit.class_in(world).expect("a unit's class").family() as i64 == FAMILY_SHIP;
        let player = ship.then(|| unit.player_in(world).map_or(0, |p| p.id() as i32));
        Some((search, player))
    }

    pub(super) fn lighthouse(&mut self, owns: bool) {
        self.no_unexplored = owns;
        self.no_nonvisible = owns;
    }

    pub(super) fn tile(&self) -> (i32, i32) {
        (self.x, self.y)
    }
}

fn state_for(owner: &dyn crate::world::game_hooks::GameWorld, goal: GoalId, sim_world: &crate::World) -> Explore {
    match GoalOrder::read_for(owner, goal, sim_world).body {
        crate::units::rust_goal::BodySnapshot::Explore(search) => search,
        _ => Explore::default(),
    }
}

#[cfg(test)]
fn get(goal: GoalId, sim_world: &crate::World) -> Explore {
    state_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world)
}

fn put_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: GoalId,
    state: Explore,
    sim_world: &mut crate::World,
) {
    GoalUpdate::Explore { state, reset_attempts: false }.apply_for(owner, goal, sim_world);
}

#[cfg(test)]
fn put(goal: GoalId, state: Explore, sim_world: &mut crate::World) {
    put_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, state, sim_world);
}

pub(super) fn set_tile_in(goals: &mut crate::world::goal::Goals, goal: Option<GoalId>, TilePoint { x, y }: TilePoint) {
    if let Some(GoalKind::Explore(e)) = goals.kind_state_mut(goal) {
        (e.x, e.y) = (x, y);
    } else {
        goals.set_kind_state(goal, GoalKind::Explore(Explore { x, y, ..Default::default() }));
    }
}

/// Immutable inputs for one sweep. The ring shuffler may reenter the world.
pub(super) struct RingSearch {
    center: (i32, i32),
    maximum: u32,
    sight: f32,
}

/// Re-read the map and the unit after the last search callback.
pub(super) enum Fallback {
    OnMap(Option<crate::astar::cm_inline::ContinentChoice>),
    OffMap { limits: [i32; 2] },
}

/// Draw both axes in order even for the zero limits of a missing map.
pub(super) fn off_map([across, down]: [i32; 2], mut draw: impl FnMut(i32, i32) -> Option<i32>) -> Option<(i32, i32)> {
    let rx = draw(0, across.wrapping_sub(1))?;
    let ry = draw(0, down.wrapping_sub(1))?;
    Some((ry.wrapping_add(rx), ry.wrapping_add(down.wrapping_sub(rx))))
}

fn small_group(world: &crate::World, u: &crate::world::UnitView) -> bool {
    u.active_group_id().and_then(|id| world.groups().get(id)).is_none_or(|g| (g.units.len() as i64) < GROUP_LARGE)
}

pub(super) fn area_bounds(world: &crate::World, unit: UnitHandle) -> Option<[i32; 4]> {
    let manager = super::rec::order_terrain(world)?;
    let area = manager.unit_area_at_in(world, crate::astar::cm_queries::CmArea::PathArea, Some(unit));
    let b = crate::astar::objects::area_ref_in(world.areas(), world.towns(), area)?.area.hull_bounds;
    Some([b.top, b.bottom, b.left, b.right])
}

impl Explore {
    fn needs_rings(&mut self, human: bool, sees_all: impl FnOnce() -> bool) -> bool {
        self.no_unexplored |= !human;
        self.no_nonvisible = self.no_nonvisible || sees_all();
        !self.no_nonvisible && !self.no_unexplored
    }

    pub(super) fn rings_in(&mut self, world: &crate::World, u: &crate::world::UnitView) -> Option<RingSearch> {
        if !self.needs_rings(super::rust_goal::player_human_in(world, u), || {
            u.player_in(world).expect("a unit's player").sees_all()
        }) {
            return None;
        }
        let (x, y) = u.tile_xy();
        let mut center = (x as i32, y as i32);
        if center.0 == TILE_NONE || center.1 == TILE_NONE {
            if let Some(container) = u.container_id().and_then(|id| crate::world::UnitView::from_world_id(world, id)) {
                let (x, y) = container.tile_xy();
                center = (x as i32, y as i32);
            }
        }
        let bounds = if small_group(world, u) { area_bounds(world, u.key()) } else { None };
        Some(RingSearch { center, maximum: widest(bounds), sight: super::unit_geom::line_of_sight(u) })
    }

    pub(super) fn fallback_in(&mut self, world: &crate::World, u: &crate::world::UnitView) -> Fallback {
        self.no_unexplored |= small_group(world, u);
        let (x, y) = u.tile_xy();
        let map = crate::astar::world_view::search_map_in(world);
        let (width, height) = map.dimensions.unwrap_or_default();
        if (x as u32) < width && (y as u32) < height {
            Fallback::OnMap(crate::astar::cm_inline::ContinentChoice::read(world, u))
        } else {
            Fallback::OffMap { limits: map.limits }
        }
    }
}

/// Skipped tiles are still eligible for a later ring. An attempted
/// destination is remembered as bad only when standing or routing fails.
#[derive(Debug, PartialEq, Eq)]
pub enum TileOutcome {
    Skipped,
    Blocked,
    Reachable,
}

#[derive(Clone, Copy)]
pub struct Candidate {
    pub(crate) unit: UnitHandle,
    pub(crate) from: (i32, i32),
    pub(crate) to: (i32, i32),
    rejected: bool,
}

impl Candidate {
    pub(crate) fn admit(self, world: &crate::World) -> std::ops::ControlFlow<TileOutcome> {
        use std::ops::ControlFlow::{Break, Continue};
        if screened(world, self.unit, self.to, self.rejected) {
            return Break(TileOutcome::Skipped);
        }
        if !super::uu_direct::can_stand_on(world, self.to.into(), Some(self.unit)) {
            return Break(TileOutcome::Blocked);
        }
        Continue(())
    }
}

pub(super) fn screened(world: &crate::World, unit: UnitHandle, (x, y): (i32, i32), rejected: bool) -> bool {
    let Some(tile) = super::rec::order_map(world).and_then(|m| m.tile(i64::from(x), i64::from(y))) else {
        return true;
    };
    let border = world.map().is_some_and(|map| {
        let m = &map.rts;
        let h = m.mL195610;
        x + y == m.mL195608 || y - x == h || x + y == m.mL19560C || x - y == h
    });
    if border
        || crate::units::tile_sight::VisibleTile(crate::ids::TileHandle::from_u64(tile.handle())).for_owner(world, unit)
    {
        return true;
    }
    let u = crate::world::UnitView::from_world_handle(world, unit);
    let class = u.as_ref().and_then(|u| u.class_in(world));
    let airborne = class.as_ref().is_some_and(|c| c.domains() & 1 != 0)
        && (!super::rec::MapSource::Order.select(world).is_some_and(|m| m.terrain.is_space_map())
            || u.as_ref().zip(class.as_ref()).is_some_and(|(u, c)| {
                crate::units::cls_answers::can_move_on_terrain(
                    &c.unit_class().fields,
                    u.stats().map(|s| &s.upgrade().fields),
                    12,
                )
            }));
    let cell = [x as f32 + 0.5, y as f32 + 0.5, 0.0];
    airborne
        || rejected
        || u.and_then(|u| u.active_group_id())
            .and_then(|id| world.groups().get(id))
            .is_some_and(|group| crate::units::ag::is_cell_taken(world, group, cell))
}

/// The map's, the paths' and the players' calls (the FFI adapter; the tests' mock).
pub trait ExploreHost: GoalHost {
    fn nearby_fish(&mut self, unit: UnitHandle, sim_world: &mut crate::World) -> Option<UnitHandle>;
    /// Read the current search state before probing rings or continents.
    fn search_state(&mut self, goal: GoalId, sim_world: &crate::World) -> Explore {
        state_for(self.world_owner(), goal, sim_world)
    }

    /// Publish the new search state and reset path attempts before the next action.
    fn finish_search(&mut self, goal: GoalId, state: Explore, claim: Option<UnitHandle>, sim_world: &mut crate::World);

    fn scan_rings(&mut self, unit: UnitHandle, search: &mut Explore, sim_world: &mut crate::World) -> RingOutcome;
    fn fallback(&mut self, unit: UnitHandle, search: &mut Explore, sim_world: &mut crate::World) -> Option<(i32, i32)>;
    fn probe(&mut self, candidate: Candidate, sim_world: &mut crate::World) -> TileOutcome;
    fn begin_search(&mut self, goal: GoalId, unit: UnitHandle, sim_world: &crate::World) -> Option<Explore>;
}

/// `EEUGExplore(inArg)`: no tile searched yet.
#[cfg(test)]
pub fn create(goal: GoalId, sim_world: &mut crate::World) {
    put_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, Explore::default(), sim_world);
}

#[cfg(test)]
pub fn destroy(goal: GoalId, sim_world: &mut crate::World) {
    detach_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world);
}

/// The tile being explored.
#[cfg(test)]
pub fn tile(goal: GoalId, sim_world: &crate::World) -> (i32, i32) {
    state_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world).tile()
}

pub(crate) fn same_area(world: &crate::World, from: (i32, i32), to: (i32, i32)) -> bool {
    use super::uu::PlacementReader;
    let mut map = super::uu_cases::View(world);
    map.path_area(to.into()) == map.path_area(from.into())
}

fn point(x: i32, y: i32) -> TilePoint {
    TilePoint { x, y }
}

/// The path area's diagonal or 30: the ring search's widest radius.
fn widest(bounds: Option<[i32; 4]>) -> u32 {
    let Some([top, bottom, left, right]) = bounds else { return 30 };
    let a = bottom.wrapping_sub(top);
    let b = right.wrapping_sub(left);
    let distance = (f64::from(b.wrapping_mul(b)) + f64::from(a.wrapping_mul(a))).sqrt() as f32;
    lrintf(distance) as u32
}

pub enum RingOutcome {
    Found,
    Widen,
    Fallback,
}

impl RingSearch {
    /// Generate each ring only after checking every rejected tile on its predecessor.
    /// A reachable destination consumes no draws from later rings.
    pub(super) fn scan<H: ExploreHost>(
        self,
        host: &mut H,
        unit: UnitHandle,
        e: &mut Explore,
        mut ring_tiles: impl FnMut(&mut H, (i32, i32), i32, &mut crate::World) -> Vec<(i32, i32)>,
        sim_world: &mut crate::World,
    ) -> RingOutcome {
        let Self { center: (cx, cy), maximum, sight } = self;
        if (cx, cy) != (e.x, e.y) {
            Arc::make_mut(&mut e.bad).insert(point(e.x, e.y));
        }
        let sight = lrintf(sight) as u32;
        e.radius = e.radius.wrapping_add(5);
        if e.radius.wrapping_add(sight) > maximum {
            e.radius = maximum.wrapping_sub(sight);
        }
        let mut ring = e.radius.wrapping_sub(5).wrapping_add(sight);
        while ring < e.radius.wrapping_add(sight) {
            let tiles = ring_tiles(host, (cx, cy), ring as i32, sim_world);
            for &(tx, ty) in tiles.iter().rev() {
                (e.x, e.y) = (tx, ty);
                let candidate =
                    Candidate { unit, from: (cx, cy), to: (tx, ty), rejected: e.bad.contains(point(tx, ty)) };
                match host.probe(candidate, sim_world) {
                    TileOutcome::Skipped => continue,
                    TileOutcome::Blocked => {
                        Arc::make_mut(&mut e.bad).insert(point(tx, ty));
                    }
                    TileOutcome::Reachable => return RingOutcome::Found,
                }
            }
            ring = ring.wrapping_add(1);
        }
        if ring < maximum {
            RingOutcome::Widen
        } else {
            RingOutcome::Fallback
        }
    }
}

/// `Step`: on find-unexplored-area, the next tile and the path attempts reset; a ship whose player owns the
/// Lighthouse at Alexandria skips the ring search.
pub fn step(goal: GoalId, unit: UnitHandle, host: &mut dyn ExploreHost, sim_world: &mut crate::World) {
    let Some(mut e) = host.begin_search(goal, unit, sim_world) else {
        return;
    };
    if e.fishing {
        if !can_scout_fish(sim_world, unit, goal) {
            host.start_action(unit, ACTION_IDLE, sim_world);
            return;
        }
        // Search once per arrival, not once per widening ring.
        if e.radius == 0 {
            let fish = host.nearby_fish(unit, sim_world);
            if let Some(resource) = fish.filter(|_| can_scout_fish(sim_world, unit, goal)) {
                let order = super::goals::WorkerOrder::Gather { worker: unit, resource: Some(resource), storage: None };
                if order.assign(host.world_owner(), sim_world) {
                    host.start_action(unit, super::gather::ACTION_MOVE_TO_WAITING_AREA, sim_world);
                    return;
                }
            }
        }
    }
    // Widen by five rings per step. Only an explicit exploration order
    // continues to random destinations after exhausting the reachable fog.
    match host.scan_rings(unit, &mut e, sim_world) {
        RingOutcome::Widen => return host.finish_search(goal, e, None, sim_world),
        RingOutcome::Found => {}
        RingOutcome::Fallback if e.fishing => return host.start_action(unit, ACTION_IDLE, sim_world),
        RingOutcome::Fallback => {
            if let Some(point) = host.fallback(unit, &mut e, sim_world) {
                (e.x, e.y) = point;
            }
        }
    }
    e.radius = 0;
    host.finish_search(goal, e, Some(unit), sim_world);
}

pub(super) enum ExploreRead {
    Checksum(i64),
    Dump(Explore),
    Evaluate(bool),
    Tile(i32, i32),
    Location { tile: (i32, i32), tell_group: bool },
}

impl Explore {
    pub(super) fn checksum(&self) -> i64 {
        let sum = (self.bad.size() as u32)
            .wrapping_add(self.x as u32)
            .wrapping_add(self.y as u32)
            .wrapping_add(self.radius)
            .wrapping_add(u32::from(self.no_unexplored))
            .wrapping_add(u32::from(self.no_nonvisible))
            .wrapping_add(u32::from(self.fishing) << 31);
        i64::from(sum as i32)
    }

    pub(super) fn prepare(self, op: GoalAction) -> Option<ExploreRead> {
        Some(match op {
            GoalAction::Checksum => ExploreRead::Checksum(self.checksum()),
            GoalAction::Dump => ExploreRead::Dump(self),
            GoalAction::Evaluate => ExploreRead::Evaluate(self.radius != 0),
            GoalAction::ExploreTile => ExploreRead::Tile(self.x, self.y),
            GoalAction::Location | GoalAction::Destination => {
                ExploreRead::Location { tile: self.tile(), tell_group: op == GoalAction::Destination }
            }
            _ => return None,
        })
    }

    fn dump(&self, host: &mut dyn ExploreHost) {
        host.append(&format!("OUT OF SYNCH DUMP:  EEUGExplore Bad Tile Array Size {}\n", self.bad.size()));
        host.append(&format!("OUT OF SYNCH DUMP:  EEUGExplore Tile Location X: {}\n", self.x));
        host.append(&format!("OUT OF SYNCH DUMP:  EEUGExplore Tile Location Y: {}\n", self.y));
        host.append(&format!("OUT OF SYNCH DUMP:  EEUGExplore Search Radius {}\n", self.radius as i32));
        host.append(&format!(
            "OUT OF SYNCH DUMP:  EEUGExplore No UnExplored Areas flag {}\n",
            i32::from(self.no_unexplored)
        ));
        host.append(&format!(
            "OUT OF SYNCH DUMP:  EEUGExplore No NonVisible Areas flag {}\n",
            i32::from(self.no_nonvisible)
        ));
    }
}

fn condition(searching: bool, event: i64) -> bool {
    match event {
        TRIGGER_NO_UNEXPLORED_AREAS_LEFT => false,
        TRIGGER_SEARCHING_FOR_AREA_TO_EXPLORE => searching,
        _ => base_condition(event),
    }
}

impl ExploreRead {
    pub(super) fn run(
        self,
        args: GoalArgs,
        io: &mut EeUnitsGoalIo,
        host: &mut dyn ExploreHost,
        sim_world: &mut crate::World,
    ) -> i64 {
        match self {
            Self::Checksum(n) => return n,
            Self::Dump(search) => search.dump(host),
            Self::Evaluate(searching) => return i64::from(condition(searching, args.event())),
            Self::Tile(x, y) => {
                io.i[0] = x.into();
                io.i[1] = y.into();
            }
            Self::Location { tile: (x, y), tell_group } => {
                let p = host.tile_location(x.into(), y.into(), sim_world);
                io.f[..3].copy_from_slice(&p);
                if let Some(unit) = args.unit().filter(|_| tell_group) {
                    super::rust_goal::Destination::GroupOnly.reserve(host, unit, p, sim_world)
                }
            }
        }
        0
    }
}

#[cfg(test)]
pub fn evaluate(goal: GoalId, event: i64, sim_world: &crate::World) -> bool {
    condition(
        event == TRIGGER_SEARCHING_FOR_AREA_TO_EXPLORE
            && state_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world).radius != 0,
        event,
    )
}

#[cfg(test)]
pub fn checksum(goal: GoalId, sim_world: &crate::World) -> i64 {
    state_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world).checksum()
}

pub fn dump(goal: GoalId, host: &mut dyn ExploreHost, sim_world: &crate::World) {
    host.search_state(goal, sim_world).dump(host)
}

/// `U2DPoint<long>::Save`
fn save_point(x: i32, y: i32, host: &mut dyn ExploreHost) -> i32 {
    if !host.file_open() {
        return 4;
    }
    let result = host.write_i32(x);
    if result != 0 {
        return result;
    }
    host.write_i32(y)
}

/// `U2DPoint<long>::Load` (the fields read so far kept)
fn load_point(x: &mut i32, y: &mut i32, host: &mut dyn ExploreHost) -> i32 {
    if !host.file_open() {
        return 4;
    }
    let result = host.read_i32(x);
    if result != 0 {
        return result;
    }
    host.read_i32(y)
}

/// `Save`'s part after the base goal's: the bad tiles (count and points), the tile, the flags, the radius; the first
/// failing status.
pub fn save(goal: GoalId, host: &mut dyn ExploreHost, sim_world: &crate::World) -> i32 {
    let Explore { bad, x, y, no_unexplored, no_nonvisible, radius, fishing } = host.search_state(goal, sim_world);
    let mut points = Vec::new();
    bad.points(PointList::All(1), &mut points);
    drop(bad);
    let mut result = host.write_u32(points.len() as u32);
    for p in &points {
        if result != 0 {
            break;
        }
        result = save_point(p.x, p.y, host);
    }
    if result == 0 {
        result = save_point(x, y, host);
        if result == 0 {
            result = host.write_bool(no_unexplored);
            if result == 0 {
                result = host.write_bool(no_nonvisible);
                if result == 0 {
                    result = host.write_u32(radius | (u32::from(fishing) << 31));
                }
            }
        }
    }
    result
}

/// `Load`'s part after the base goal's: the bad tiles, the tile, the flags, the radius; the first failing status
/// (a point is inserted even when its read failed, as the original did).
pub fn load(goal: GoalId, host: &mut dyn ExploreHost, sim_world: &mut crate::World) -> i32 {
    let initial = host.search_state(goal, sim_world);
    load_state(initial, goal, host, sim_world)
}

pub(super) fn load_state(
    mut e: Explore,
    goal: GoalId,
    host: &mut dyn ExploreHost,
    sim_world: &mut crate::World,
) -> i32 {
    let mut count = 0u32;
    let mut result = host.read_u32(&mut count);
    e.bad = Arc::default();
    let (mut px, mut py) = (0i32, 0i32);
    for _ in 0..count {
        if result != 0 {
            put_for(host.world_owner(), goal, e, sim_world);
            return result;
        }
        result = load_point(&mut px, &mut py, host);
        Arc::make_mut(&mut e.bad).insert(point(px, py));
    }
    if result == 0 {
        result = load_point(&mut e.x, &mut e.y, host);
        if result == 0 {
            result = host.read_bool(&mut e.no_unexplored);
            if result == 0 {
                result = host.read_bool(&mut e.no_nonvisible);
                if result == 0 {
                    result = host.read_u32(&mut e.radius);
                    e.unpack_radius();
                }
            }
        }
    }
    put_for(host.world_owner(), goal, e, sim_world);
    result
}

/// The goal's body `op` (rust_goal.rs `GoalAction`).
pub fn body(
    op: GoalAction,
    goal: GoalId,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    host: &mut dyn ExploreHost,
    sim_world: &mut crate::World,
) -> i64 {
    use crate::units::rust_goal::*;
    match (op, args.unit()) {
        (GoalAction::NewExplore, _) => put_for(host.world_owner(), goal, Explore::default(), sim_world),
        (GoalAction::Destroy, _) => {
            detach_for(host.world_owner(), goal, sim_world);
        }
        (GoalAction::Clone, _) => {
            let copy = host.new_goal(GOAL_EXPLORE, args.copy(), sim_world);
            put_for(host.world_owner(), copy, Explore::default(), sim_world);
            io.goal = Some(copy);
        }
        (GoalAction::Checksum, _) => return host.search_state(goal, sim_world).checksum(),
        (GoalAction::Dump, _) => dump(goal, host, sim_world),
        (GoalAction::DebugText, _) => host.append("Exploring"),
        (GoalAction::Location | GoalAction::Destination, _) => {
            let tile = host.search_state(goal, sim_world).tile();
            return ExploreRead::Location { tile, tell_group: op == GoalAction::Destination }
                .run(args, io, host, sim_world);
        }
        (GoalAction::StartAction, _) => return ACTION_FIND_UNEXPLORED_AREA,
        (GoalAction::Start, Some(unit)) => host.start_action(unit, ACTION_FIND_UNEXPLORED_AREA, sim_world),
        (GoalAction::Step, Some(unit)) => step(goal, unit, host, sim_world),
        (GoalAction::Save, _) => return i64::from(save(goal, host, sim_world)),
        (GoalAction::Load, _) => return i64::from(load(goal, host, sim_world)),
        (GoalAction::Evaluate, _) => {
            let event = args.event();
            return i64::from(condition(
                event == TRIGGER_SEARCHING_FOR_AREA_TO_EXPLORE && host.search_state(goal, sim_world).radius != 0,
                event,
            ));
        }
        (GoalAction::ExploreTile, _) => {
            let (x, y) = host.search_state(goal, sim_world).tile();
            return ExploreRead::Tile(x, y).run(args, io, host, sim_world);
        }
        (GoalAction::ExploreSetTile, _) => {
            GoalUpdate::ExploreTile(point(io.i[0] as i32, io.i[1] as i32)).apply_for(
                host.world_owner(),
                goal,
                sim_world,
            );
        }
        _ => {}
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::rust_goal::*;

    #[test]
    fn installed_explorers_and_group_placement_share_the_same_path_areas() {
        use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable as Table};
        use crate::astar::continent_grid::TilePoint;
        use crate::units::{group_obj::GroupRecords, uu::PlacementReader, uu_cases::View};
        use crate::world::{Map, Unit, UnitView};

        let mut w = crate::World::new();
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 4;
        map.reserve_tiles(1);
        map.reset_grid(16);
        let (idx, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(1, 1, Some(idx));
        w.install_map(map);
        let mut cm = EeAStarCmRecord::new();
        cm.width = 4;
        cm.height = 4;
        cm.continent_ids = Some(vec![1; 16].into());
        cm.sub_sector_ids = Some(vec![1; 16].into());
        let (_, continent) = w.areas_mut().alloc(Table::Continents);
        w.areas_mut().continent_mut(continent).unwrap().rec.id = 1;
        crate::astar::cm_host::area_create_in(&mut w, continent, &[TilePoint { x: 1, y: 1 }]);
        let (id, area) = w.areas_mut().alloc(Table::PathAreas);
        let path = w.areas_mut().path_area_mut(id).unwrap();
        path.rec.id = 1;
        path.rec.surface_region = 8;
        let bounds = &mut path.base.area.hull_bounds;
        bounds.top = 0;
        bounds.bottom = 2;
        bounds.left = 1;
        bounds.right = 3;
        let (_, sub) = w.areas_mut().alloc(Table::PathSubSectors);
        let rec = &mut w.areas_mut().sub_mut(sub).unwrap().rec;
        rec.path_area_id = 1;
        rec.is_stale = false;
        let tables = &mut cm.tables_mut().tables;
        tables[Table::Continents as usize] = vec![None, Some(continent)];
        tables[Table::PathAreas as usize] = vec![None, Some(area)];
        tables[Table::PathSubSectors as usize] = vec![None, Some(sub)];
        crate::astar::pm::install_standalone(&mut w, cm);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mTileX = 1;
        unit.rts.mTileY = 1;
        let (_, handle) = w.units_mut().insert(unit, false);

        assert_eq!(area_bounds(&w, UnitHandle::from_u64(handle).unwrap()), None);
        w.set_standalone_rate(2, 1.);
        assert_eq!(w.continent_of(handle), 1);
        assert_eq!(w.continent_at(1, 1), 8);
        assert_eq!(View(&w).path_area([1, 1]), 1);
        assert_eq!(area_bounds(&w, UnitHandle::from_u64(handle).unwrap()), Some([0, 2, 1, 3]));
        let u = UnitView::from_world_handle(&w, handle).unwrap();
        let Fallback::OnMap(Some(choice)) = Explore::default().fallback_in(&w, &u) else {
            panic!("expected a reachable continent");
        };
        let session = w.shared.clone();
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(w));
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| choice.point_for(&owner, &session, sim_world)),
            Some((1, 1))
        );
    }

    #[test]
    fn partial_search_resets_attempts_but_only_a_completed_search_claims_the_tile() {
        let mut world = crate::World::new();
        let group = world.groups_mut().alloc(Default::default());
        let goal = world.goals_mut().alloc(GOAL_EXPLORE, false, 0);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.complex.mActiveGroup = Some(group);
        let (id, handle) = world.units_mut().insert(unit, true);
        world.units_mut().get_mut(id).unwrap().rts.mUnitID = 42;
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, &session);
        for (radius, claim) in [(5, None), (0, UnitHandle::from_u64(handle))] {
            host.world_owner().update(|world| world.goals_mut().get_mut(goal).unwrap().path_attempts = 3);
            let search = Explore { x: 20, y: 11, radius, ..Default::default() };
            host.finish_search(goal, search.clone(), claim, &mut session.0.lock().unwrap());
            host.world_owner().inspect(|world| {
                let row = world.goals().get(goal).unwrap();
                assert_eq!(row.path_attempts, 0);
                assert!(matches!(&row.state, GoalKind::Explore(state) if *state == search));
                let destinations = &world.groups().get(group).unwrap().destinations;
                assert_eq!(destinations.get(&42).copied(), claim.map(|_| [20.5, 11.5, 0.0]));
            });
        }
    }

    /// A square map of tiles, each with a screen flag, a stand flag, a reachable flag and an area id; a log.
    #[derive(Default)]
    struct World {
        log: Vec<String>,
        /// What the one expected search for fish finds.
        fish: Option<Option<UnitHandle>>,
        text: String,
        human: bool,
        sees_all: bool,
        group: i64,
        tile: (i64, i64),
        sight: f32,
        bounds: Option<[i32; 4]>,
        /// tiles passed over, refused to stand on, unreachable (with another area id)
        screened: Vec<(i32, i32)>,
        no_stand: Vec<(i32, i32)>,
        unreachable: Vec<(i32, i32)>,
        other_area: Vec<(i32, i32)>,
        continent: Option<(i32, i32)>,
        draws: Vec<i32>,
        family: i64,
        lighthouse: bool,
        command: i64,
        file: Vec<i64>,
        reads: Vec<i64>,
        open: bool,
    }

    impl GoalHost for World {
        fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
            crate::units::rust_goal::TEST_GOAL_OWNER
        }
        fn reference(&mut self, _o: UnitHandle, _sim_world: &mut crate::World) {}
        fn dereference(&mut self, _o: UnitHandle, _sim_world: &mut crate::World) {}
        fn unit_id(&mut self, u: UnitHandle, _sim_world: &crate::World) -> u32 {
            u.raw_u64() as u32
        }
        fn unit_tile(&mut self, u: UnitHandle, _sim_world: &crate::World) -> (i64, i64) {
            if u == UnitHandle::fixture(0xc0) {
                (7, 7)
            } else {
                self.tile
            }
        }
        fn unit_valid(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> bool {
            true
        }
        fn unit_command(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> i64 {
            self.command
        }
        fn reset_path_attempts(&mut self, _g: GoalId, _sim_world: &mut crate::World) {
            self.log.push("attempts 0".into());
        }
        fn start_action(&mut self, u: UnitHandle, a: i64, _sim_world: &mut crate::World) {
            self.log.push(format!("start {u:x} {a}"));
        }
        fn unit_position(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> [f32; 3] {
            [0.0; 3]
        }
        fn tile_location(&mut self, x: i64, y: i64, _sim_world: &crate::World) -> [f32; 3] {
            [x as f32, y as f32, 1.0]
        }
        fn tell_group(&mut self, _u: UnitHandle, p: [f32; 3]) {
            self.log.push(format!("tell {p:?}"));
        }
        fn set_physics_action(&mut self, _u: UnitHandle, _a: i64) {}
        fn set_animation(&mut self, _u: UnitHandle, _a: i64, _sim_world: &mut crate::World) {}
        fn drop_path(&mut self, _u: UnitHandle) {}
        fn new_goal(&mut self, _k: u8, _a: bool, _sim_world: &mut crate::World) -> GoalId {
            GoalId::fixture(0xe0_0f00)
        }
        fn file_open(&mut self) -> bool {
            self.open
        }
        fn write_u32(&mut self, v: u32) -> i32 {
            self.file.push(i64::from(v));
            0
        }
        fn write_i32(&mut self, v: i32) -> i32 {
            self.file.push(i64::from(v));
            0
        }
        fn write_bool(&mut self, v: bool) -> i32 {
            self.file.push(i64::from(v));
            0
        }
        fn read_u32(&mut self, v: &mut u32) -> i32 {
            if self.reads.is_empty() {
                return 5;
            }
            *v = self.reads.remove(0) as u32;
            0
        }
        fn read_i32(&mut self, v: &mut i32) -> i32 {
            if self.reads.is_empty() {
                return 5;
            }
            *v = self.reads.remove(0) as i32;
            0
        }
        fn read_bool(&mut self, v: &mut bool) -> i32 {
            if self.reads.is_empty() {
                return 5;
            }
            *v = self.reads.remove(0) != 0;
            0
        }
        fn append(&mut self, t: &str) {
            self.text.push_str(t);
        }
        fn append_class_name(&mut self, _u: UnitHandle, _sim_world: &crate::World) {}
    }

    impl ExploreHost for World {
        fn nearby_fish(&mut self, _unit: UnitHandle, _sim_world: &mut crate::World) -> Option<UnitHandle> {
            self.fish.take().expect("only a fishing boat arriving at a new tile should check for fish")
        }
        fn scan_rings(&mut self, unit: UnitHandle, search: &mut Explore, sim_world: &mut crate::World) -> RingOutcome {
            if !search.needs_rings(self.human, || self.sees_all) {
                return RingOutcome::Fallback;
            }
            let (x, y) = self.unit_tile(unit, sim_world);
            let center = if x as i32 == TILE_NONE || y as i32 == TILE_NONE { (7, 7) } else { (x as i32, y as i32) };
            RingSearch {
                center,
                maximum: widest(if self.group < GROUP_LARGE { self.bounds } else { None }),
                sight: self.sight,
            }
            .scan(
                self,
                unit,
                search,
                |host, (x, y), ring, _sim_world| {
                    host.log.push(format!("ring {ring}"));
                    // The test ring is the top row, from the left.
                    (0..=2 * ring).map(|i| (x - ring + i, y + ring)).collect()
                },
                sim_world,
            )
        }
        fn fallback(
            &mut self,
            unit: UnitHandle,
            search: &mut Explore,
            sim_world: &mut crate::World,
        ) -> Option<(i32, i32)> {
            search.no_unexplored |= self.group < GROUP_LARGE;
            let (x, y) = self.unit_tile(unit, sim_world);
            if (x as u32) < 100 && (y as u32) < 100 {
                self.log.push("continent".into());
                self.continent
            } else {
                off_map([140, 140], |low, high| {
                    self.log.push(format!("random {low} {high}"));
                    Some(self.draws.remove(0))
                })
            }
        }
        fn probe(&mut self, candidate: Candidate, _sim_world: &mut crate::World) -> TileOutcome {
            let Candidate { from, to, rejected, .. } = candidate;
            if self.screened.contains(&to) || rejected {
                TileOutcome::Skipped
            } else if self.no_stand.contains(&to)
                || (self.unreachable.contains(&to) && self.other_area.contains(&to) != self.other_area.contains(&from))
            {
                TileOutcome::Blocked
            } else {
                TileOutcome::Reachable
            }
        }
        fn finish_search(
            &mut self,
            goal: GoalId,
            state: Explore,
            claim: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            if let Some(unit) = claim {
                self.log.push("notice".into());
                self.tell_group(unit, [state.x as f32 + 0.5, state.y as f32 + 0.5, 0.0]);
            }
            put_for(self.world_owner(), goal, state, sim_world);
            self.reset_path_attempts(goal, sim_world);
        }
        fn begin_search(&mut self, goal: GoalId, unit: UnitHandle, sim_world: &crate::World) -> Option<Explore> {
            if self.unit_command(unit, sim_world) != ACTION_FIND_UNEXPLORED_AREA {
                return None;
            }
            let mut search = self.search_state(goal, sim_world);
            if !search.no_unexplored && self.family == FAMILY_SHIP {
                search.lighthouse(self.lighthouse);
            }
            Some(search)
        }
    }

    fn human() -> World {
        World {
            human: true,
            group: -1,
            tile: (50, 50),
            sight: 2.0,
            command: ACTION_FIND_UNEXPLORED_AREA,
            continent: Some((60, 61)),
            open: true,
            ..Default::default()
        }
    }

    fn fishing_boat() -> (crate::World, crate::ids::PlayerId, crate::ids::UnitId, UnitHandle, GoalId) {
        use crate::units::goals::EeUnitsGoalQueue;
        let mut world = crate::World::new();
        world.goals_mut().enable_fixture_orders();
        let id = crate::ids::PlayerId::new(1).unwrap();
        let mut player = Box::new(crate::world::Player::new());
        player.kind.mKind = crate::units::player_kind::EeUnitsPlayerKindTag::Human;
        world.set_player(id, player);
        let class = crate::ids::ClassId::new(1);
        let mut boat = crate::world::UnitClass::new();
        boat.fields.mCategory = super::super::world::CATEGORY_NAVAL_CITIZEN as u32;
        world.unit_classes_mut().insert(class, boat);
        let goal = super::super::goal_obj::GoalSeed::ScoutFish.insert_in(&mut world, false).unwrap();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mIsValid = true;
        unit.rts.mPlayer = Some(id);
        unit.unit.mUnitClass = Some(class);
        unit.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { goals: vec![Some(goal)], ..Default::default() }));
        let (key, worker) = world.units_mut().insert(unit, false);
        (world, id, key, UnitHandle::from_u64(worker).unwrap(), goal)
    }

    #[test]
    fn a_new_school_replaces_the_search_with_a_single_fishing_order() {
        let (mut world, _, key, worker, goal) = fishing_boat();
        let mut fish = Box::new(crate::world::Unit::new(false));
        fish.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        fish.rts.mIsValid = true;
        let (_, fish) = world.units_mut().insert(fish, false);
        let mut h = human();
        h.fish = Some(UnitHandle::from_u64(fish));
        step(goal, worker, &mut h, &mut world);
        let q = world.units().get(key).unwrap().owned_goal_queue(0).unwrap();
        assert_eq!(q.len(), 1);
        let order = world.goals().get(q.goal(0).unwrap()).unwrap();
        let GoalKind::Gather(gather) = &order.state else { panic!("expected a fishing order") };
        assert_eq!(gather.handles(), (UnitHandle::from_u64(fish), None));
        assert_eq!(h.log, [format!("start {worker:x} {}", crate::units::gather::ACTION_MOVE_TO_WAITING_AREA)]);
    }

    #[test]
    fn fishing_search_yields_to_cargo_and_follow_up_orders() {
        let (mut world, id, key, worker, goal) = fishing_boat();
        assert!(can_scout_fish(&world, worker, goal));
        assert!(!can_scout_fish(&world, worker, GoalId::fixture(0)));
        world.units_mut().get_mut(key).unwrap().unit.mResourceAmount = 2;
        assert!(!can_scout_fish(&world, worker, goal));
        world.units_mut().get_mut(key).unwrap().unit.mResourceAmount = 0;
        world.player_mut(id).unwrap().rts.mSeesAll = true;
        assert!(!can_scout_fish(&world, worker, goal));
        world.player_mut(id).unwrap().rts.mSeesAll = false;
        let mut h = human();
        h.fish = Some(None);
        h.sees_all = true;
        step(goal, worker, &mut h, &mut world);
        assert_eq!(h.log, [format!("start {worker:x} {ACTION_IDLE}")], "no random fallback after exhausting fog");
        h.log.clear();
        h.sees_all = false;
        world.units_mut().get_mut(key).unwrap().owned_goal_queue_mut(0).unwrap().goals.push(Some(GoalId::fixture(73)));
        assert!(!can_scout_fish(&world, worker, goal));
        step(goal, worker, &mut h, &mut world);
        assert_eq!(h.log, [format!("start {worker:x} {ACTION_IDLE}")]);
        let unit = world.units_mut().get_mut(key).unwrap();
        assert_eq!(unit.owned_goal_queue_mut(0).unwrap().goals.pop(), Some(Some(GoalId::fixture(73))));
        world.set_player(id, Box::new(crate::world::Player::new_computer()));
        assert!(!can_scout_fish(&world, worker, goal));
    }

    #[test]
    fn fishing_and_manual_searches_remain_distinct_after_save_load() {
        let world = &mut crate::World::new();
        let mut h = human();
        let goal = GoalId::fixture(0xe0_0101);
        create(goal, world);
        let mut search = Explore::for_fish();
        search.radius = 15;
        put(goal, search.clone(), world);
        assert_eq!(save(goal, &mut h, world), 0);
        h.reads = h.file.clone();
        put(goal, Explore::default(), world);
        assert_eq!(load(goal, &mut h, world), 0);
        assert_eq!(get(goal, world), search);
        destroy(goal, world);
    }

    #[test]
    fn ring_inputs_resolve_the_carrier_and_later_visibility_in_the_same_world() {
        let mut world = crate::World::new();
        let id = crate::ids::PlayerId::new(1).unwrap();
        let mut player = Box::new(crate::world::Player::new());
        player.kind.mKind = crate::units::player_kind::EeUnitsPlayerKindTag::Human;
        player.rts.mSeesAll = false;
        world.set_player(id, player);
        let mut carrier = Box::new(crate::world::Unit::new(true));
        carrier.rts.mTileX = 7;
        carrier.rts.mTileY = 9;
        let (container, _) = world.units_mut().insert(carrier, false);
        let mut actor = Box::new(crate::world::Unit::new(true));
        actor.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        actor.rts.mPlayer = Some(id);
        actor.rts.mTileX = TILE_NONE;
        actor.complex.mSight = 3.;
        actor.complex.mContainer = Some(container);
        let (key, _) = world.units_mut().insert(actor, true);
        let mut search = Explore::default();
        let u = crate::world::UnitView::from_world_id(&world, key).unwrap();
        let seed = world.gameplay_seed();
        let scan = search.rings_in(&world, &u).unwrap();
        assert_eq!((scan.center, scan.maximum, scan.sight), ((7, 9), 30, 3.));
        assert_eq!(world.gameplay_seed(), seed);
        world.player_mut(id).unwrap().rts.mSeesAll = true;
        let u = crate::world::UnitView::from_world_id(&world, key).unwrap();
        assert!(search.rings_in(&world, &u).is_none());
        assert!(search.no_nonvisible);
    }

    #[test]
    fn exploration_stops_drawing_after_the_first_usable_ring() {
        let sim_world = &mut crate::World::new();
        let mut world = human();
        let mut search = Explore::default();
        let mut rng = ee_base::random::LcgRandom::default();
        let mut rings = Vec::new();
        let plan = RingSearch { center: (50, 50), maximum: 30, sight: 2. };
        let result = plan.scan(
            &mut world,
            UnitHandle::fixture(0x900),
            &mut search,
            |world, _, ring, _sim_world| {
                rings.push(ring);
                let mut tiles = vec![(49, 50 + ring), (50, 50 + ring), (51, 50 + ring)];
                if ring == 2 {
                    world.screened.extend_from_slice(&tiles);
                }
                crate::units::uu_direct::ai_random_shuffle(&mut tiles, |lo, hi| rng.generate_int(lo, hi));
                tiles
            },
            sim_world,
        );
        assert!(matches!(result, RingOutcome::Found));
        assert_eq!(rings, [2, 3]);
        assert_eq!(search.y, 53);
        let mut expected = ee_base::random::LcgRandom::default();
        for _ in 0..4 {
            expected.generate();
        }
        assert_eq!(rng.seed, expected.seed);
    }

    #[test]
    fn an_uninstalled_map_skips_the_candidate_before_standing_or_pathfinding() {
        let world = crate::World::new();
        let candidate = Candidate { unit: UnitHandle::fixture(1), from: (3, 3), to: (4, 5), rejected: false };
        assert_eq!(candidate.admit(&world), std::ops::ControlFlow::Break(TileOutcome::Skipped));
    }

    #[test]
    fn the_ring_search_widens_and_picks_the_last_good_tile() {
        let sim_world = &mut crate::World::new();
        let goal = GoalId::fixture(0xe0_0001);
        create(goal, sim_world);
        let mut w = human();
        // the first ring: radius 5 + sight 2 > 30? no: rings 2..7; ring 2's top row from the right: (52, 52) first
        w.screened = vec![(52, 52)];
        w.no_stand = vec![(51, 52)];
        w.unreachable = vec![(50, 52)];
        w.other_area = vec![(50, 52)];
        step(goal, UnitHandle::fixture(0x900), &mut w, sim_world);
        // (0, 0) differs from the centre: a bad tile; (51, 52) refused, (50, 52) unreachable in another area: bad
        assert_eq!(tile(goal, sim_world), (49, 52));
        let e = get(goal, sim_world);
        assert!(e.bad.contains(point(0, 0)) && e.bad.contains(point(51, 52)) && e.bad.contains(point(50, 52)));
        assert!(!e.bad.contains(point(52, 52)));
        assert_eq!(e.radius, 0);
        assert_eq!(w.log, ["ring 2", "notice", "tell [49.5, 52.5, 0.0]", "attempts 0"]);
        assert!(evaluate(goal, TRIGGER_UNIT_FACING_NOT_REQUIRED, sim_world));
        assert!(!evaluate(goal, TRIGGER_SEARCHING_FOR_AREA_TO_EXPLORE, sim_world));
        assert!(!evaluate(goal, TRIGGER_NO_UNEXPLORED_AREAS_LEFT, sim_world));
        destroy(goal, sim_world);
    }

    #[test]
    fn nothing_found_waits_for_wider_rings_then_falls_back() {
        let sim_world = &mut crate::World::new();
        let goal = GoalId::fixture(0xe0_0002);
        create(goal, sim_world);
        let mut w = human();
        // every tile passed over: rings 2..7 searched, 7 < the widest (30): false, the radius kept
        w.screened = (0..200).flat_map(|x| (0..200).map(move |y| (x, y))).collect();
        step(goal, UnitHandle::fixture(0x900), &mut w, sim_world);
        assert_eq!(get(goal, sim_world).radius, 5);
        assert!(evaluate(goal, TRIGGER_SEARCHING_FOR_AREA_TO_EXPLORE, sim_world));
        assert_eq!(w.log.len(), 6);
        assert_eq!(w.log[5], "attempts 0");
        // the path area's diagonal: 3-4-5 -> 5; the radius is held to 5 - 2 = 3, the rings 0..5 reach it: the
        // fallback (the continent), no unexplored areas any more (a group under 5)
        w.bounds = Some([0, 3, 0, 4]);
        w.log.clear();
        step(goal, UnitHandle::fixture(0x900), &mut w, sim_world);
        assert_eq!(tile(goal, sim_world), (60, 61));
        let e = get(goal, sim_world);
        assert!(e.no_unexplored);
        assert_eq!(e.radius, 0);
        assert_eq!(w.log[w.log.len() - 4..], ["continent", "notice", "tell [60.5, 61.5, 0.0]", "attempts 0"]);
        // a computer player never searches rings; off the map: two physics draws
        let other = GoalId::fixture(0xe0_0003);
        create(other, sim_world);
        let mut w = human();
        w.human = false;
        w.tile = (-10000, -10000);
        w.draws = vec![3, 4];
        step(other, UnitHandle::fixture(0x900), &mut w, sim_world);
        assert_eq!(w.log[..2], ["random 0 139", "random 0 139"]);
        assert_eq!(tile(other, sim_world), (7, 4 + 140 - 3));
        // not the explore action: nothing
        w.command = 1;
        w.log.clear();
        step(other, UnitHandle::fixture(0x900), &mut w, sim_world);
        assert!(w.log.is_empty());
        destroy(goal, sim_world);
        destroy(other, sim_world);
    }

    #[test]
    fn a_ship_with_the_lighthouse_and_a_container() {
        let sim_world = &mut crate::World::new();
        let goal = GoalId::fixture(0xe0_0004);
        create(goal, sim_world);
        let mut w = human();
        w.family = FAMILY_SHIP;
        w.lighthouse = true;
        step(goal, UnitHandle::fixture(0x900), &mut w, sim_world);
        assert_eq!(w.log[0], "continent");
        let e = get(goal, sim_world);
        assert!(e.no_unexplored && e.no_nonvisible);
        // in a container: its tile is the centre (no bad tile when the old tile is the container's)
        let other = GoalId::fixture(0xe0_0005);
        create(other, sim_world);
        let mut w = human();
        w.tile = (-10000, 3);
        let mut e = get(other, sim_world);
        (e.x, e.y) = (7, 7);
        put(other, e, sim_world);
        step(other, UnitHandle::fixture(0x900), &mut w, sim_world);
        assert!(!get(other, sim_world).bad.contains(point(7, 7)));
        assert_eq!(w.log[0], "ring 2");
        destroy(goal, sim_world);
        destroy(other, sim_world);
    }

    #[test]
    fn search_destinations_and_checksums_survive_releasing_the_goal_arena() {
        let sim_world = &mut crate::World::new();
        let mut search = Explore { x: -12, y: 5, radius: 4, no_nonvisible: true, ..Default::default() };
        Arc::make_mut(&mut search.bad).insert(point(1, 2));
        let destination = search.clone().prepare(GoalAction::Destination).unwrap();
        let checksum = search.clone().prepare(GoalAction::Checksum).unwrap();
        let evaluate = search.clone().prepare(GoalAction::Evaluate).unwrap();
        assert!(search.clone().prepare(GoalAction::Step).is_none());
        let saved = search.clone();
        assert!(Arc::ptr_eq(&saved.bad, &search.bad));
        Arc::make_mut(&mut search.bad).insert(point(8, 9));
        assert!(!saved.bad.contains(point(8, 9)));
        drop(search);
        let mut world = World::default();
        let mut io = EeUnitsGoalIo::default();
        destination.run(GoalArgs::Unit(Some(UnitHandle::fixture(12))), &mut io, &mut world, sim_world);
        assert_eq!(io.f[..3], [-12.0, 5.0, 1.0]);
        assert_eq!(world.log, ["tell [-12.0, 5.0, 1.0]"]);
        assert_eq!(checksum.run(GoalArgs::None, &mut io, &mut world, sim_world), -1);
        assert_eq!(
            evaluate.run(GoalArgs::Event(None, TRIGGER_SEARCHING_FOR_AREA_TO_EXPLORE), &mut io, &mut world, sim_world),
            1
        );
    }

    #[test]
    fn save_load_checksum_texts() {
        let sim_world = &mut crate::World::new();
        let goal = GoalId::fixture(0xe0_0006);
        create(goal, sim_world);
        let mut e = get(goal, sim_world);
        for p in [(3, 4), (3, 5), (9, 1)] {
            Arc::make_mut(&mut e.bad).insert(point(p.0, p.1));
        }
        (e.x, e.y, e.radius, e.no_unexplored) = (11, -12, 5, true);
        put(goal, e, sim_world);
        let mut w = human();
        assert_eq!(save(goal, &mut w, sim_world), 0);
        // the columns from the last
        assert_eq!(w.file, [3, 9, 1, 3, 4, 3, 5, 11, -12, 1, 0, 5]);
        assert_eq!(checksum(goal, sim_world), 3 + 11 - 12 + 5 + 1);
        let other = GoalId::fixture(0xe0_0007);
        create(other, sim_world);
        w.reads = w.file.clone();
        assert_eq!(load(other, &mut w, sim_world), 0);
        assert_eq!(get(other, sim_world), get(goal, sim_world));
        // a short file: the failing status; a closed file: 4
        let third = GoalId::fixture(0xe0_0008);
        create(third, sim_world);
        w.reads = vec![2, 1, 1, 2];
        assert_eq!(load(third, &mut w, sim_world), 5);
        assert_eq!(get(third, sim_world).bad.size(), 2);
        w.open = false;
        w.reads = vec![0];
        assert_eq!(load(third, &mut w, sim_world), 4);
        dump(goal, &mut w, sim_world);
        assert_eq!(
            w.text,
            "OUT OF SYNCH DUMP:  EEUGExplore Bad Tile Array Size 3\n\
             OUT OF SYNCH DUMP:  EEUGExplore Tile Location X: 11\n\
             OUT OF SYNCH DUMP:  EEUGExplore Tile Location Y: -12\n\
             OUT OF SYNCH DUMP:  EEUGExplore Search Radius 5\n\
             OUT OF SYNCH DUMP:  EEUGExplore No UnExplored Areas flag 1\n\
             OUT OF SYNCH DUMP:  EEUGExplore No NonVisible Areas flag 0\n"
        );
        let mut io = EeUnitsGoalIo::default();
        w.text.clear();
        body(GoalAction::DebugText, goal, GoalArgs::None, &mut io, &mut w, sim_world);
        assert_eq!(w.text, "Exploring");
        body(GoalAction::Location, goal, GoalArgs::None, &mut io, &mut w, sim_world);
        assert_eq!(io.f[..3], [11.0, -12.0, 1.0]);
        body(GoalAction::ExploreTile, goal, GoalArgs::None, &mut io, &mut w, sim_world);
        assert_eq!(io.i[..2], [11, -12]);
        io.i[..2].copy_from_slice(&[4, 5]);
        body(GoalAction::ExploreSetTile, other, GoalArgs::None, &mut io, &mut w, sim_world);
        assert_eq!(tile(other, sim_world), (4, 5));
        assert_eq!(get(other, sim_world).bad, get(goal, sim_world).bad);
        assert_eq!(checksum(other, sim_world), 3 + 4 + 5 + 5 + 1);
        // the copy starts afresh
        body(GoalAction::Clone, goal, GoalArgs::Copy(false), &mut io, &mut w, sim_world);
        let copy = io.goal.unwrap();
        assert_eq!(get(copy, sim_world), Explore::default());
        w.log.clear();
        body(GoalAction::Start, goal, GoalArgs::Unit(Some(UnitHandle::fixture(0x900))), &mut io, &mut w, sim_world);
        assert_eq!(w.log, ["start 900 11002"]);
        for g in [goal, other, third, copy] {
            destroy(g, sim_world);
        }
    }
}
