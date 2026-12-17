//! The path manager's host operations that read the world (`EEPathManagerHost` and `EEPathBoundedHost` of
//! EEPathManager.cpp, AI Thread cluster round 6): the units' ids, tiles, players and classes through the world
//! views (`crate::world`), the continent manager's sub sectors from its record, the searches' views, the blocked
//! tiles of a sea walker and the capture records. Game-owned terrain
//! lookups use the typed callbacks installed with the path manager.

use crate::astar::cm::EeAStarCmTable;
use crate::astar::continent_grid::TilePoint;
use crate::astar::graph::Obj;
use crate::astar::graph_search::{GraphEnd, GraphWorld, SubSector};
use crate::astar::path_search::TileWorld;
use crate::astar::path_splice::{path_revs, EePathPoint};
use crate::astar::pm::*;
use crate::astar::world_view::search_terrain;
use crate::units::rec;
use crate::units::step::{StepUnit, UnitStep};
use crate::world::UnitView;

/// `kMovementSea`
const MOVEMENT_SEA: u8 = 4;
/// `kUnitCategory*`: the walkers below the water, a naval building
const CATEGORY_SUBMERGED_NAVAL: u64 = 0xa;
const CATEGORY_NAVAL_BUILDING: u64 = 0x15;
const CATEGORY_SEA_ANIMAL: u64 = 0x1b;
/// `EEUnitClass::IsTransport`'s categories
const TRANSPORT_CATEGORIES: [u64; 5] = [0x10, 0x11, 0x12, 0x21, 0x1d];

use crate::world::game_hooks::GameWorld;

pub(super) fn sub_sectors_in(world: &crate::World) -> &[u64] {
    search_terrain(world).map_or(&[], |r| r.tables().tables[EeAStarCmTable::PathSubSectors as usize].as_slice())
}

/// `U2DPoint<long>::DistanceTo`: the root of the squared distance, truncated.
pub(crate) fn tile_distance(from: (i64, i64), to: (i64, i64)) -> i64 {
    let dx = (from.0 - to.0) as i32;
    let dy = (from.1 - to.1) as i32;
    let d = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
    (d as f32).sqrt() as i64
}

/// The submerged walkers' kind (`IsAirCategory`).
fn submerged(category: u64) -> bool {
    category == CATEGORY_SUBMERGED_NAVAL || category == CATEGORY_SEA_ANIMAL
}

/// A contact of a sea walker as `EEAIPathBlockerCollector` tests it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Contact {
    pub handle: u64,
    pub velocity: f32,
    pub domains: u8,
    pub category: u64,
    pub active_group: u64,
    pub air_traffic_type: i64,
    pub sphere: f32,
    pub push_immune_until: u64,
}

/// `EEAIPathBlockerCollector::Add` up to its tile pass: whether the contact's tiles are looked at for `walker`
/// (its handle, group, naval kind).
pub(crate) fn blocks(c: &Contact, walker: u64, walker_group: u64, naval: bool) -> bool {
    if c.velocity != 0.0 || c.domains & MOVEMENT_SEA == 0 || c.handle == walker {
        return false;
    }
    if submerged(c.category) != naval {
        return false;
    }
    walker_group == 0
        || walker_group != c.active_group
        || (c.category == CATEGORY_NAVAL_BUILDING && c.air_traffic_type != 0)
}

/// `AddTiles`' size test: at least as big as the walker, or immune to pushes now.
pub(crate) fn big_enough(c: &Contact, walker_sphere: f32, game_time: u64) -> bool {
    c.sphere >= walker_sphere || c.push_immune_until > game_time
}

/// `AddTiles`' tile pass: the contact's tiles, last first, but the goal and the walker's own blocked tiles.
pub(crate) fn new_blocked(tiles: &[(i64, i64)], goal: (i64, i64), blocked: &[(i64, i64)], out: &mut Vec<(i64, i64)>) {
    for &t in tiles.iter().rev() {
        if t != goal && !blocked.contains(&t) {
            out.push(t);
        }
    }
}

fn contact_of(world: &crate::World, u: &UnitView<'_>) -> Contact {
    let c = u.class_in(world);
    let f = c.map(|c| &c.unit_class().fields);
    let complex = u.complex_fields();
    Contact {
        handle: u.handle(),
        velocity: complex.mVelocity,
        domains: f.map_or(0, |f| f.mDomains),
        category: c.map_or(0, |c| c.category()),
        active_group: u.active_group_handle(),
        air_traffic_type: f.map_or(0, |f| f.mAirTrafficType as i64),
        sphere: f.map_or(0.0, |f| f.mInnerCollisionSphere),
        push_immune_until: complex.mPushImmuneUntil as u64,
    }
}

/// `EEGetUnitTiles(unit, tiles, margin)` with an empty list, its UUNT note as the C++ call made it.
#[cfg(not(test))]
fn unit_tiles(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    margin: f32,
    domains: Option<u8>,
) -> Vec<(i64, i64)> {
    let tiles = crate::units::uu_ffi::unit_tiles_matching(owner, unit, margin, domains);
    tiles.iter().map(|t| (i64::from(t[0]), i64::from(t[1]))).collect()
}

#[cfg(test)]
fn unit_tiles(
    _owner: &dyn crate::world::game_hooks::GameWorld,
    _unit: u64,
    _margin: f32,
    _domains: Option<u8>,
) -> Vec<(i64, i64)> {
    Vec::new()
}

fn points(tiles: Vec<(i64, i64)>) -> Vec<TilePoint> {
    tiles.into_iter().map(|(x, y)| TilePoint { x: x as i32, y: y as i32 }).collect()
}

/// The new goal reference and its traversal facts share the same unit
/// generation. The previous goal can only be released outside this edit.
pub(super) fn bind_walker(world: &mut crate::World, unit: u64) -> Option<(u16, bool)> {
    let id = world.units().id_of_handle(unit)?;
    world.units_mut().add_holder(id);
    let w = &*world;
    let u = UnitView::from_world_id(w, id)?;
    let computer = u.player_in(w).is_some_and(|p| p.has_computer_player());
    let transport = u.class_in(w).is_some_and(|c| TRANSPORT_CATEGORIES.contains(&c.category()));
    let (x, y) = u.tile_xy();
    let continent = search_terrain(w)
        .filter(|r| (x as u32) < r.width && (y as u32) < r.height)
        .map_or(0, |r| r.continent_id_at_in(w, TilePoint { x: x as i32, y: y as i32 }));
    Some((continent, !computer || transport))
}

impl TileWorld for PathServices<'_> {
    fn map_info(&self) -> (u64, i32) {
        rec::MapSource::Active(0).read(self.owner, |_, m| (m.as_handle(), m.size() as i32)).unwrap_or_default()
    }
    fn new_view(&mut self, map: u64) -> crate::astar::world_view::EeAStarWorldView {
        crate::astar::world_view::EeAStarWorldView {
            map,
            quiet: false,
            notes: crate::astar::search_note::Notes::new(self.recording.clone()),
            ..Default::default()
        }
    }
    fn release_goal_unit(&mut self, unit: u64) {
        reference(self.owner, unit, false)
    }
    fn unit_tiles(&self, unit: u64) -> Vec<TilePoint> {
        points(unit_tiles(self.owner, unit, 0.0, Some(MOVEMENT_SEA)))
    }
    fn blocked_tiles(&self, unit: u64, goal: TilePoint, wide: bool) -> Vec<TilePoint> {
        points(blocked_tiles(self.owner, unit, (goal.x.into(), goal.y.into()), wide).unwrap_or_default())
    }
}

/// Filter the walker's contacts in one World snapshot, preserving contact
/// order. Collecting their actual footprints invokes the unit host later.
fn blocked_tiles(
    owner: &dyn crate::world::game_hooks::GameWorld,
    handle: u64,
    goal: (i64, i64),
    wide: bool,
) -> Option<Vec<(i64, i64)>> {
    let blockers = rec::with_world_unit_in(owner, handle, |world, _, _| Blockers::read(world, handle))??;
    Some(blockers.tiles(goal, wide, |h, margin| unit_tiles(owner, h, margin, None)))
}

struct Blockers {
    blocked: Vec<(i64, i64)>,
    contacts: Vec<u64>,
}

impl Blockers {
    fn read(world: &crate::World, handle: u64) -> Option<Self> {
        let walker = UnitView::from_world_handle(world, handle)?;
        let game_time = PathClock::read(world).time;
        let wc = walker.class_in(world);
        let mut contacts = Vec::new();
        if let Some(class) = wc.filter(|c| c.unit_class().fields.mDomains & MOVEMENT_SEA != 0) {
            let naval = submerged(class.category());
            let sphere = class.unit_class().fields.mInnerCollisionSphere;
            let group = walker.active_group_handle();
            for h in walker.contacts_in(world).1 {
                let Some(u) = UnitView::from_world_handle(world, h) else { continue };
                let c = contact_of(world, &u);
                if blocks(&c, handle, group, naval) && big_enough(&c, sphere, u64::from(game_time)) {
                    contacts.push(h);
                }
            }
        }
        Some(Self { blocked: walker.bounded_path_tiles(), contacts })
    }

    fn tiles(
        self,
        goal: (i64, i64),
        wide: bool,
        mut footprint: impl FnMut(u64, f32) -> Vec<(i64, i64)>,
    ) -> Vec<(i64, i64)> {
        let Self { mut blocked, contacts } = self;
        let margin = if wide { 2.0 } else { 1.0 };
        let mut found = Vec::new();
        for h in contacts {
            new_blocked(&footprint(h, margin), goal, &blocked, &mut found);
        }
        blocked.extend(found);
        blocked
    }
}

/// Without a capture writer the walker and all contact footprints can
/// share the same terrain and unit records.
pub(super) fn quiet_obstacles(
    world: &crate::World,
    unit: u64,
    goal: TilePoint,
    wide: bool,
) -> (Vec<TilePoint>, Vec<TilePoint>) {
    #[cfg(not(test))]
    let tiles = |handle, margin, domains| {
        let Some((_, tiles)) = crate::units::uu_ffi::matching_footprint(world, handle, margin, domains) else {
            return Vec::new();
        };
        tiles.into_iter().map(|[x, y]| (i64::from(x), i64::from(y))).collect()
    };
    #[cfg(test)]
    let tiles = |_: u64, _: f32, _: Option<u8>| Vec::new();
    let own = tiles(unit, 0.0, Some(MOVEMENT_SEA));
    let blocked = Blockers::read(world, unit)
        .map(|b| b.tiles((goal.x.into(), goal.y.into()), wide, |h, margin| tiles(h, margin, None)))
        .unwrap_or_default();
    (points(own), points(blocked))
}

fn can_move_on_terrain(world: &crate::World, u: &UnitView<'_>, terrain: i32) -> bool {
    let Some(c) = u.class_in(world) else { return false };
    let stats = u.stats().map(|s| &s.upgrade().fields);
    crate::units::cls_answers::can_move_on_terrain(&c.unit_class().fields, stats, terrain)
}

/// Resolve the grid or sparse sector list against the same world as the manager.
pub(crate) fn sub_sector_at(world: &crate::World, (x, y): (i32, i32)) -> u64 {
    search_terrain(world).map_or(0, |r| r.sub_sector_at_in(world, TilePoint { x, y }))
}

/// The unit id of a handle (`EEUnitHandleID`): reported once when the unit has none.
fn unit_id(
    owner: &dyn crate::world::game_hooks::GameWorld,
    h: u64,
    binding: Option<super::request::NodeRequests>,
) -> u32 {
    let (id, missing) = UnitStep::for_owner(owner, h, |step| {
        if let Some(requests) = binding {
            requests.apply(step.world);
        }
        let id = if step.key.is_some() { step.id } else { EE_PATH_NO_UNIT };
        let missing = MissingUnit::record(step.world, (id == EE_PATH_NO_UNIT).then_some(h));
        if binding.is_some() && h != 0 {
            let mut step = step;
            step.retain();
        }
        (id, missing)
    });
    missing.emit();
    id
}

pub(super) fn unit_id_in(world: &crate::World, h: u64) -> u32 {
    world.units().get_by_handle(h).map_or(u32::MAX, |u| u.rts.mUnitID)
}

/// Claim the world's once-only diagnostic alongside the lookup. Write to
/// stderr only after returning the machine and releasing the world.
#[derive(Default)]
pub(super) struct MissingUnit(Option<u64>);
impl MissingUnit {
    pub(super) fn record(world: &mut crate::World, handle: Option<u64>) -> Self {
        let first = handle.filter(|h| *h != 0 && !world.reported_missing_path_unit);
        if first.is_some() {
            world.reported_missing_path_unit = true;
        }
        Self(first)
    }
    pub(super) fn emit(self) {
        if let Some(h) = self.0 {
            eprintln!("EE-HANDLE: a handle to a unit without an id ({h:#x}): it resolves to nothing");
        }
    }
}

pub(super) fn resolve(world: &crate::World, id: u32) -> u64 {
    // a node holds a reference: a unit it invalidated but has not freed is still reachable (the original's
    // nodes kept the pointer)
    crate::units::ffi::UnitLookup::Held.resolve_in(world, id) as u64
}

fn reference(owner: &dyn GameWorld, unit: u64, add: bool) {
    use crate::units::group_obj::GroupHost;
    let mut groups = crate::units::group_host::GameGroups::for_owner(owner);
    if add {
        groups.reference_unit(unit);
    } else {
        groups.dereference_unit(unit);
    }
}

pub(super) fn sector(world: &crate::World, obj: Obj) -> SubSector {
    let areas = world.areas();
    let Some(s) = areas.sub(obj as u64) else { return SubSector::default() };
    let c = areas.sector(s.sector).map(|r| r.center).unwrap_or_default();
    SubSector {
        id: s.id as i32,
        kind: s.kind as i64,
        neighbors: s.lists.neighbors.len() as u32,
        center: (c.x, c.y),
        links: s.lists.links.len(),
        sector: s.sector,
    }
}

pub(super) fn neighbors(world: &crate::World, obj: Obj) -> &[u64] {
    world.areas().sub(obj as u64).map_or(&[], |s| &s.lists.neighbors)
}

/// Both sector lookups, including the no-grid fallback, share the map read.
pub(super) fn graph_ends(world: &crate::World, tiles: [(i32, i32); 2]) -> [GraphEnd; 2] {
    tiles.map(|xy| {
        let tile = world.map().map_or(xy, |m| crate::astar::pm_apply::clamp(m, xy));
        let handle = sub_sector_at(world, tile) as Obj;
        let sub = sector(world, handle);
        GraphEnd { tile, handle, id: sub.id, center: TilePoint { x: sub.center.0, y: sub.center.1 } }
    })
}

impl GraphWorld for PathServices<'_> {
    fn release_graph_unit(&mut self, unit: u64) {
        reference(self.owner, unit, false)
    }
}

type Tile = (i32, i32);
/// Values used together when trimming or reconnecting a path. Refresh
/// after callbacks that can move the unit or change its waypoint list.
#[derive(Default, Debug, PartialEq)]
pub struct PathPosition {
    pub tile: Tile,
    pub location: (f32, f32),
    pub count: usize,
    pub first: Option<(f32, f32)>,
}

impl PathPosition {
    pub(super) fn complete(world: &mut crate::World, unit: u64) -> Self {
        let Some(row) = world.units_mut().get_by_handle_mut(unit) else { return Self::default() };
        crate::astar::pm_apply::complete_path(row);
        Self::read(row, None)
    }

    fn read(unit: &crate::world::Unit, points: Option<&mut Vec<EePathPoint>>) -> Self {
        let path = unit.waypoints.as_deref();
        if let Some((out, list)) = points.zip(path) {
            out.extend(list.locations().iter().map(|p| EePathPoint { x: p[0], y: p[1], z: p[2] }));
        }
        let m = &unit.physical_model.location.m;
        Self {
            tile: (unit.rts.mTileX, unit.rts.mTileY),
            location: (m[0][3], m[1][3]),
            count: path.map_or(0, |p| p.len()),
            first: path.and_then(|p| p.front()).map(|p| (p.location[0], p.location[1])),
        }
    }
}

impl TileRequest {
    /// Sample the current goal, waypoints and movement class and account
    /// for an accepted request before cancellation can re-enter the manager.
    fn prepare(
        w: &mut crate::World,
        unit: Option<crate::ids::UnitId>,
        mut to: Tile,
        graph: GraphAttempt,
    ) -> Option<Self> {
        let walker = unit.and_then(|id| w.units().get(id));
        let waypoint_count = walker.and_then(|u| u.waypoints.as_deref()).map_or(0, |p| p.len());
        let walker = walker.map(|u| u.rts.mUnitID).filter(|&id| id != EE_PATH_NO_UNIT);
        if graph != GraphAttempt::Skipped && waypoint_count != 0 {
            return None;
        }
        let kind = unit.and_then(|id| UnitView::from_world_id(w, id)).map_or(0, |u| {
            if graph == GraphAttempt::Failed {
                if let Some(at) = auto_waypoint(w, &u) {
                    to = (at[0] as i32, at[1] as i32);
                }
            }
            if can_move_on_terrain(w, &u, 1) {
                2
            } else if can_move_on_terrain(w, &u, 0xc) {
                0x10
            } else {
                1
            }
        });
        let history = unit.and_then(|id| Self::count_request(w, id)).map(|id| {
            let time = PathClock::read(w).time;
            (id, time)
        });
        Some(Self { to, kind, history, walker, waypoint_count })
    }

    /// Count every request, including detached units and parts omitted from the history.
    fn count_request(w: &mut crate::World, unit: crate::ids::UnitId) -> Option<u32> {
        let u = w.units_mut().get_mut(unit)?;
        u.complex.mNumPathRequests = u.complex.mNumPathRequests.wrapping_add(1);
        if u.complex.mIsDetachedFromAI || u.complex.mPreviousPart.is_some() {
            return None;
        }
        let id = u.rts.mUnitID;
        let owner = u.rts.mPlayer;
        let player = w.player_by_handle(crate::units::rec::player_handle_in(w, owner));
        player.is_none_or(|p| !p.is_human() || p.raw_id() == 0).then_some(id)
    }
}

/// Resolve both continents and the unit's movement class while setting
/// the search endpoints, before any subsequent goal callback.
pub(super) fn path_budget(w: &crate::World, unit: u64, [from, to]: [Tile; 2]) -> i32 {
    let from = (i64::from(from.0), i64::from(from.1));
    let to = (i64::from(to.0), i64::from(to.1));
    let same = search_terrain(w).is_none_or(|r| {
        let continent = |(x, y): (i64, i64)| r.continent_at_in(w, TilePoint { x: x as i32, y: y as i32 });
        continent(from) == continent(to)
    });
    let Some(u) = UnitView::from_world_handle(w, unit) else {
        // With no unit, the original request's coordinates were left unchanged.
        return path_revs(from.0 as i32, from.1 != 0, to.0 != 0);
    };
    let amphibious = can_move_on_terrain(w, &u, 0) && can_move_on_terrain(w, &u, 1);
    path_revs(tile_distance(from, to) as i32, amphibious, same)
}

fn complex_handle(world: &crate::World, handle: u64) -> u64 {
    UnitView::from_world_handle(world, handle).filter(|u| u.is_complex()).map_or(0, |u| u.handle())
}

/// Region pruning must follow the current owner bucket, not an older
/// generation still retained by the path it is about to cancel.
pub(super) fn stranded_unit(world: &crate::World, id: u32) -> u64 {
    if rec::standalone_orders(world) {
        return complex_handle(world, crate::units::uu_cases::scenario_unit_in(world, id));
    }
    saved_unit(world, id)
}

pub(super) fn saved_unit(world: &crate::World, id: u32) -> u64 {
    complex_handle(world, crate::units::uu_cases::world_unit_in(world, id))
}

impl PathBindings {
    fn restore(world: &crate::World, walker: u64, graph: Option<&EePathSavedGraph>) -> Self {
        let unit = complex_handle(world, walker);
        let mut result = Self { unit, ..Default::default() };
        if let Some(saved) = graph {
            let table = sub_sectors_in(world);
            result.graph_size = (table.len() + 1) as i32;
            if saved.goal[14] != -1 {
                result.goal_unit = saved_unit(world, saved.goal[14] as u32);
            }
            result.endpoints_present =
                saved.goal[15..=16].iter().all(|&id| id == -1 || table.get(id as usize).is_some_and(|&h| h != 0));
        } else if unit != 0 {
            result.map = world.map().map_or(0, |m| m.as_handle());
        }
        result
    }
}

impl TileRequest {
    fn for_step(step: UnitStep<'_>, to: Tile, graph: GraphAttempt) -> Option<(Self, MissingUnit)> {
        let request = Self::prepare(step.world, step.key, to, graph)?;
        let missing = MissingUnit::record(
            step.world,
            matches!(request.history, Some((EE_PATH_NO_UNIT, _))).then_some(step.handle),
        );
        Some((request, missing))
    }
}

impl UnitStart {
    /// Sample endpoints and the unit's search policy together. Only a graph
    /// callback can intervene before charging the tile request to the unit.
    fn prepare(mut step: UnitStep<'_>, origin: PathOrigin) -> Option<(Self, MissingUnit)> {
        let unit = step.handle;
        let mut resumed = None;
        let (from, to, graph) = match origin {
            PathOrigin::AfterGraph { endpoints, attempt } => {
                resumed = Some((endpoints, attempt));
                (endpoints.tiles[0], endpoints.tiles[1], false)
            }
            PathOrigin::Explicit { from, to, graph } => (from, to, graph),
            PathOrigin::Pending { to } => {
                step.drop_path();
                let (from, graph) = step
                    .key
                    .and_then(|id| PathRoute::for_unit(step.world, id))
                    .map_or_else(Default::default, |r| (r.from, r.has_goal && r.auto.is_none()));
                (from, to, graph)
            }
            PathOrigin::AutoWaypoint => {
                let route = PathRoute::for_unit(step.world, step.key?)?;
                let at = route.auto.filter(|_| route.on_tile)?;
                let to = (ee_base::math::um::floor(at[0]), ee_base::math::um::floor(at[1]));
                step.drop_path();
                (route.from, to, false)
            }
        };
        if from.0 == -10000 || from.1 == -10000 {
            return None;
        }
        let tiles = [from, to];
        let (endpoints, attempt) = resumed.unwrap_or_else(|| {
            (
                step.world.map().map_or(Endpoints { map: 0, tiles }, |map| Endpoints::on_map(map, tiles)),
                GraphAttempt::Skipped,
            )
        });
        let (search, missing) = if graph {
            let player = step
                .key
                .and_then(|id| UnitView::from_world_id(step.world, id))
                .and_then(|u| u.player_in(step.world))
                .map_or(0, |p| p.id() as i32);
            let count = (sub_sectors_in(step.world).len() + 1) as i32;
            (UnitSearch::Graph { player, count }, MissingUnit::default())
        } else {
            let (request, missing) = TileRequest::for_step(step, endpoints.tiles[1], attempt)?;
            (UnitSearch::Tile(request), missing)
        };
        Some((Self { unit, from, raw_to: to, endpoints, search }, missing))
    }
}

/// Bounded reset may release units and change their goals. A detour
/// installs its points first and resolves the current goal only after reset.
#[derive(Clone, Copy)]
pub enum PathDelivery<'a> {
    Found(&'a [EePathPoint]),
    Failed(&'a [EePathPoint]),
    Detour { points: &'a [EePathPoint], replace: bool },
    AfterReset,
}

/// The manager's world reads and unit updates. Unit path callbacks may
/// synchronously re-enter the manager and must run outside world borrows.
pub trait PathUnits {
    fn path_unit_id(&mut self, unit: u64, binding: Option<super::request::NodeRequests>) -> u32;
    fn held_unit(&mut self, id: u32) -> u64;
    fn saved_path(&mut self, walker: Option<u32>, graph: Option<&EePathSavedGraph>) -> PathBindings;
    fn unit_reference(&mut self, unit: u64, add: bool);
    fn current_map(&mut self) -> u64;
    fn map_extent(&mut self, map: u64) -> i32;
    fn recording(&mut self) -> bool;
    fn commit_record(&mut self, tag: u32, bytes: &[u8]);
    fn path_position(&mut self, unit: u64, points: Option<&mut Vec<EePathPoint>>) -> PathPosition;
    fn drop_path(&mut self, unit: u64);
    fn deliver_path(&mut self, unit: u64, delivery: PathDelivery<'_>);
    fn begin_unit_path(&mut self, walker: PathWalker, origin: PathOrigin) -> Option<UnitStart>;
}
impl PathUnits for PathServices<'_> {
    fn path_unit_id(&mut self, unit: u64, binding: Option<super::request::NodeRequests>) -> u32 {
        unit_id(self.owner, unit, binding)
    }
    fn held_unit(&mut self, id: u32) -> u64 {
        UnitStep::for_owner(self.owner, StepUnit::Held(id), |step| step.handle)
    }
    fn saved_path(&mut self, walker: Option<u32>, graph: Option<&EePathSavedGraph>) -> PathBindings {
        let walker = walker.map_or(StepUnit::Handle(0), StepUnit::Saved);
        UnitStep::for_owner(self.owner, walker, |step| PathBindings::restore(step.world, step.handle, graph))
    }
    fn unit_reference(&mut self, unit: u64, add: bool) {
        reference(self.owner, unit, add)
    }
    fn current_map(&mut self) -> u64 {
        self.map_info().0
    }
    fn map_extent(&mut self, map: u64) -> i32 {
        self.map_size(map)
    }
    fn recording(&mut self) -> bool {
        self.recording.active()
    }
    fn commit_record(&mut self, tag: u32, bytes: &[u8]) {
        self.recording.commit(tag, bytes);
    }
    fn path_position(&mut self, unit: u64, points: Option<&mut Vec<EePathPoint>>) -> PathPosition {
        rec::with_unit_in(self.owner, unit, |u| PathPosition::read(u, points)).unwrap_or_default()
    }
    fn drop_path(&mut self, unit: u64) {
        #[cfg(not(test))]
        {
            crate::units::waypoints::drop_path(self.owner, unit);
        }
        #[cfg(test)]
        {
            let _ = unit;
        }
    }
    fn deliver_path(&mut self, unit: u64, delivery: PathDelivery<'_>) {
        #[cfg(not(test))]
        crate::units::waypoints::deliver_path(self.owner, unit, delivery);
        #[cfg(test)]
        if matches!(delivery, PathDelivery::Found(_)) {
            self.owner.update(|world| PathPosition::complete(world, unit));
        }
    }
    fn begin_unit_path(&mut self, walker: PathWalker, origin: PathOrigin) -> Option<UnitStart> {
        let source = match walker {
            PathWalker::Handle(h) => StepUnit::Handle(h),
            PathWalker::Saved(id) => StepUnit::Saved(id),
        };
        let (start, missing) = UnitStep::for_owner(self.owner, source, |step| {
            if matches!(walker, PathWalker::Saved(_)) && complex_handle(step.world, step.handle) == 0 {
                return None;
            }
            UnitStart::prepare(step, origin)
        })?;
        missing.emit();
        Some(start)
    }
}
struct PathRoute {
    from: Tile,
    auto: Option<[f32; 3]>,
    on_tile: bool,
    has_goal: bool,
}
impl PathRoute {
    fn for_unit(w: &crate::World, id: crate::ids::UnitId) -> Option<Self> {
        let u = UnitView::from_world_id(w, id)?;
        let (x, y) = u.tile_xy();
        Some(Self {
            from: (x as i32, y as i32),
            auto: auto_waypoint(w, &u),
            on_tile: u.tile_in(w).is_some(),
            has_goal: u.goal_handle() != 0,
        })
    }
}
/// Resolve the goal header and location from the same borrowed simulation.
fn auto_waypoint(world: &crate::World, u: &UnitView<'_>) -> Option<[f32; 3]> {
    if u.goal_in(world)?.0 != crate::units::location::GOAL_LOCATION {
        return None;
    }
    let crate::world::goal::GoalKind::Location(g) = world.goals().kind_state(u.goal_handle())? else {
        return None;
    };
    g.auto_waypoint.then_some(g.location)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_tracks_the_live_path_and_expires_on_removal() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mTileX = 1;
        unit.rts.mTileY = 4;
        unit.rts.mUnitID = 310;
        unit.physical_model.location.m[0][3] = 1.5;
        unit.physical_model.location.m[1][3] = 4.25;
        let mut path = Box::<crate::units::waypoints::EeUnitsWaypoints>::default();
        path.push_back(crate::units::waypoints::EeUnitsWaypoint {
            location: [3.5, 6.0, 0.0],
            distance: 2.,
            start_distance: 0.,
        });
        unit.waypoints = Some(path);
        let (id, handle) = world.units_mut().insert(unit, false);
        let mut points = Vec::new();
        let pos = PathPosition::read(world.units().get_by_handle(handle).unwrap(), Some(&mut points));
        assert_eq!(points.len(), 1);
        assert_eq!((points[0].x, points[0].y, points[0].z), (3.5, 6., 0.));
        assert_eq!(pos.tile, (1, 4));
        assert_eq!(pos.location, (1.5, 4.25));
        assert_eq!(pos.count, 1);
        assert_eq!(pos.first, Some((3.5, 6.0)));
        assert!(TileRequest::prepare(&mut world, Some(id), (8, 9), GraphAttempt::Started).is_none());
        assert_eq!(world.units().get(id).unwrap().complex.mNumPathRequests, 0);
        let next = TileRequest::prepare(&mut world, Some(id), (8, 9), GraphAttempt::Skipped).unwrap();
        assert_eq!(next.to, (8, 9));
        assert_eq!(next.history, Some((310, 0)));
        assert_eq!((next.walker, next.waypoint_count), (Some(310), 1));
        assert_eq!(world.units().get(id).unwrap().complex.mNumPathRequests, 1);
        world.units_mut().remove(id).unwrap();
        assert!(world.units().get_by_handle(handle).is_none());
    }

    #[test]
    fn failed_graph_uses_the_auto_waypoint_and_counts_detached_requests_without_history() {
        use crate::units::location::{EeUnitsLocationGoal, GOAL_LOCATION};
        let mut world = crate::World::new();
        let goal = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
        let waypoint = EeUnitsLocationGoal { location: [3.75, -2.5, 0.], auto_waypoint: true, ..Default::default() };
        world.goals_mut().set_kind_state(goal.to_raw(), crate::world::goal::GoalKind::Location(waypoint));
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.complex.mGoalState = Some(goal);
        unit.complex.mIsDetachedFromAI = true;
        unit.rts.mUnitID = 410;
        let (id, _) = world.units_mut().insert(unit, false);
        let request = TileRequest::prepare(&mut world, Some(id), (8, 9), GraphAttempt::Failed).unwrap();
        assert_eq!(request.to, (3, -2));
        assert_eq!(request.history, None);
        assert_eq!((request.walker, request.waypoint_count), (Some(410), 0));
        assert_eq!(world.units().get(id).unwrap().complex.mNumPathRequests, 1);
    }

    #[test]
    fn a_missing_path_unit_is_reported_once_per_world() {
        let mut first = crate::World::new();
        let mut second = crate::World::new();
        assert_eq!(MissingUnit::record(&mut first, None).0, None);
        assert_eq!(MissingUnit::record(&mut first, Some(0)).0, None);
        assert_eq!(MissingUnit::record(&mut first, Some(7)).0, Some(7));
        assert_eq!(MissingUnit::record(&mut first, Some(8)).0, None);
        assert_eq!(MissingUnit::record(&mut second, Some(8)).0, Some(8));
    }

    #[test]
    fn absent_unit_preserves_the_original_coordinate_budget_inputs() {
        let world = crate::World::new();
        assert_eq!(path_budget(&world, 0, [(20, 0), (0, 13)]), 20 * 40);
        assert_eq!(path_budget(&world, 0, [(20, 1), (0, 13)]), 20 * 140);
        assert_eq!(path_budget(&world, 0, [(20, 0), (1, 13)]), 20 * 140);
    }

    #[test]
    fn graph_ends_use_the_given_world_when_the_lookup_grid_is_absent() {
        let mut world = crate::World::new();
        let (_, sector) = world.areas_mut().alloc(EeAStarCmTable::PathSectors);
        let (_, sub) = world.areas_mut().alloc(EeAStarCmTable::PathSubSectors);
        world.areas_mut().sector_mut(sector).unwrap().insert_sub(1, sub);
        let entry = world.areas_mut().sub_mut(sub).unwrap();
        entry.rec.id = 1;
        entry.rec.sector = sector;
        entry.tiles.set.create(&[TilePoint { x: 2, y: 3 }]);
        crate::astar::world_view::install_manager(&mut world, |mut r| {
            r.width = 8;
            r.height = 8;
            r.sector_size = 8;
            r.sectors_x = 1;
            r.tables_mut().tables[EeAStarCmTable::PathSectors as usize] = vec![0, sector];
            r.tables_mut().tables[EeAStarCmTable::PathSubSectors as usize] = vec![0, sub];
            Box::into_raw(Box::new(r))
        });
        let tiles = [(2, 3), (4, 5)];
        let ends = graph_ends(&world, tiles);
        assert_eq!(ends.map(|e| e.tile), tiles);
        assert_eq!(ends.map(|e| e.handle), [sub as Obj, 0]);
        assert_eq!(ends.map(|e| e.id), [1, 0]);
        assert_eq!(graph_ends(&crate::World::new(), tiles).map(|e| e.handle), [0, 0]);
        let mut saved = EePathSavedGraph::default();
        saved.goal[14..=16].copy_from_slice(&[-1, 1, -1]);
        let bindings = PathBindings::restore(&world, 0, Some(&saved));
        assert_eq!(bindings.graph_size, 3);
        assert!(bindings.endpoints_present);
        for id in [0, 2, -2] {
            saved.goal[16] = id;
            assert!(!PathBindings::restore(&world, 0, Some(&saved)).endpoints_present);
        }
    }

    #[test]
    fn graph_queries_borrow_only_the_given_world() {
        let mut world = crate::World::new();
        let (_, sector) = world.areas_mut().alloc(EeAStarCmTable::PathSectors);
        let (_, sub) = world.areas_mut().alloc(EeAStarCmTable::PathSubSectors);
        world.areas_mut().sector_mut(sector).unwrap().center = crate::astar::hull::EeHullPoint { x: 14, y: 23 };
        let rec = &mut world.areas_mut().sub_mut(sub).unwrap().rec;
        rec.sector = sector;
        rec.id = 19;
        rec.lists.neighbors.push(99);
        let facts = super::sector(&world, sub as Obj);
        assert_eq!((facts.id, facts.neighbors, facts.center), (19, 1, (14, 23)));
        assert!(neighbors(&world, sub as Obj).contains(&99));
        assert_eq!(neighbors(&world, sub as Obj)[0], 99);
        assert!(neighbors(&crate::World::new(), sub as Obj).is_empty());
    }

    #[test]
    fn path_unit_resolution_keeps_held_entries_only_in_their_own_world() {
        let mut a = crate::World::new();
        let mut b = crate::World::new();
        a.unit_ids.register(7, 0x1100);
        b.unit_ids.register(7, 0x2200);
        assert_eq!(resolve(&a, u32::MAX), 0);
        assert_eq!(resolve(&a, 7), 0x1100);
        assert_eq!(resolve(&b, 7), 0x2200);
        assert!(a.unit_ids.unregister(7, 0x1100));
        assert_eq!(saved_unit(&a, 7), 0);
        assert_eq!(resolve(&a, 7), 0x1100);
        assert_eq!(resolve(&b, 7), 0x2200);
        assert!(!a.unit_ids.unregister(7, 0x1100));
        assert_eq!(resolve(&a, 7), 0);
        assert_eq!(resolve(&b, 7), 0x2200);
    }
    #[test]
    fn the_distance_is_the_truncated_root() {
        assert_eq!(tile_distance((0, 0), (3, 4)), 5);
        assert_eq!(tile_distance((10, 10), (11, 12)), 2);
        assert_eq!(tile_distance((5, 5), (5, 5)), 0);
        assert_eq!(tile_distance((0, 0), (-7, 0)), 7);
    }

    fn sea(handle: u64) -> Contact {
        Contact { handle, domains: MOVEMENT_SEA, category: 1, sphere: 1.0, ..Default::default() }
    }

    #[test]
    fn a_blocker_is_a_stopped_sea_unit_of_the_walkers_kind_outside_its_group() {
        let c = sea(2);
        assert!(blocks(&c, 1, 0, false));
        assert!(!blocks(&c, 2, 0, false), "the walker itself");
        assert!(!blocks(&Contact { velocity: 0.5, ..c }, 1, 0, false), "moving");
        assert!(!blocks(&Contact { domains: 1, ..c }, 1, 0, false), "not at sea");
        assert!(!blocks(&c, 1, 0, true), "a submerged walker");
        assert!(blocks(&Contact { category: CATEGORY_SEA_ANIMAL, ..c }, 1, 0, true));
        let grouped = Contact { active_group: 9, ..c };
        assert!(!blocks(&grouped, 1, 9, false), "the walker's group");
        assert!(blocks(&grouped, 1, 8, false));
        let dock = Contact { category: CATEGORY_NAVAL_BUILDING, air_traffic_type: 1, ..grouped };
        assert!(blocks(&dock, 1, 9, false), "a carrier dock always");
    }

    #[test]
    fn small_blockers_count_only_while_push_immune() {
        let c = sea(2);
        assert!(big_enough(&c, 1.0, 100));
        assert!(!big_enough(&c, 2.0, 100));
        assert!(big_enough(&Contact { push_immune_until: 101, ..c }, 2.0, 100));
        assert!(!big_enough(&Contact { push_immune_until: 100, ..c }, 2.0, 100));
    }

    #[test]
    fn the_new_blocked_tiles_are_last_first_without_the_goal_or_known_ones() {
        let mut out = vec![(9, 9)];
        new_blocked(&[(1, 1), (2, 2), (3, 3), (4, 4)], (3, 3), &[(1, 1)], &mut out);
        assert_eq!(out, vec![(9, 9), (4, 4), (2, 2)]);
    }
}
