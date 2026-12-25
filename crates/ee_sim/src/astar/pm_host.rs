//! The path manager's host operations that read the world (`EEPathManagerHost` and `EEPathBoundedHost` of
//! EEPathManager.cpp, AI Thread cluster round 6): the units' ids, tiles, players and classes through the world
//! views (`crate::world`), the continent manager's sub sectors from its record, the searches' views, the blocked
//! tiles of a sea walker and the capture records. Game-owned terrain
//! lookups use the typed callbacks installed with the path manager.

use crate::astar::cm::EeAStarCmTable;
use crate::astar::continent_grid::TilePoint;
use crate::astar::graph::Obj;
use crate::astar::graph_search::{GraphEnd, GraphWorld, SubSector};
use crate::astar::kinds::MachineType;
use crate::astar::path_search::TileWorld;
use crate::astar::path_splice::{path_revs, EePathPoint};
use crate::astar::pm::*;
use crate::astar::pm_record::RequestStamp;
use crate::astar::world_view::search_terrain;
use crate::game_ids::TerrainType;
use crate::ids::{GroupId, MapHandle, SavedUnitId, UnitHandle};
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::units::step::{StepUnit, UnitStep};
use crate::world::UnitView;

/// `EEUnitClass::IsTransport`'s categories
const TRANSPORT_CATEGORIES: [EEUnitCategory; 5] = [
    EEUnitCategory::kUnitCategoryLandTransport,
    EEUnitCategory::kUnitCategoryHelicopterTransport,
    EEUnitCategory::kUnitCategoryNavalTransport,
    EEUnitCategory::kUnitCategorySpaceTransport,
    EEUnitCategory::kUnitCategoryFortress,
];

use crate::world::game_hooks::GameWorld;

pub(super) fn sub_sectors_in(world: &crate::World) -> &[Obj] {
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
fn submerged(category: Option<EEUnitCategory>) -> bool {
    matches!(category, Some(EEUnitCategory::kUnitCategorySubmergedNaval | EEUnitCategory::kUnitCategorySeaAnimal))
}

/// A contact of a sea walker as `EEAIPathBlockerCollector` tests it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Contact {
    pub handle: UnitHandle,
    pub velocity: f32,
    pub domains: Domains,
    /// `None`: no class
    pub category: Option<EEUnitCategory>,
    pub active_group: Option<GroupId>,
    pub air_traffic_type: i64,
    pub sphere: f32,
    pub push_immune_until: u64,
}

/// `EEAIPathBlockerCollector::Add` up to its tile pass: whether the contact's tiles are looked at for `walker`
/// (its handle, group, naval kind).
pub(crate) fn blocks(c: &Contact, walker: UnitHandle, walker_group: Option<GroupId>, naval: bool) -> bool {
    if c.velocity != 0.0 || !c.domains.has(Domains::SEA) || c.handle == walker {
        return false;
    }
    if submerged(c.category) != naval {
        return false;
    }
    walker_group.is_none()
        || walker_group != c.active_group
        || (c.category == Some(EEUnitCategory::kUnitCategoryNavalBuilding) && c.air_traffic_type != 0)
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
        handle: u.key(),
        velocity: complex.velocity,
        domains: f.map_or(Domains::NONE, |f| f.domains),
        category: c.map(|c| c.category()),
        active_group: complex.active_group,
        air_traffic_type: f.map_or(0, |f| f.air_traffic_type as i64),
        sphere: f.map_or(0.0, |f| f.inner_collision_sphere),
        push_immune_until: complex.push_immune_until as u64,
    }
}

fn points(tiles: Vec<(i64, i64)>) -> Vec<TilePoint> {
    tiles.into_iter().map(|(x, y)| TilePoint { x: x as i32, y: y as i32 }).collect()
}

/// The new goal reference and its traversal facts share the same unit
/// generation. The previous goal can only be released outside this edit.
pub(super) fn bind_walker(world: &mut crate::World, unit: UnitHandle) -> Option<(u16, bool)> {
    let id = world.units().id_of_handle(unit)?;
    world.units_mut().add_holder(id);
    let w = &*world;
    let u = UnitView::from_world_id(w, id)?;
    let computer = u.player_in(w).is_some_and(|p| p.has_computer_player());
    let transport = u.class_in(w).is_some_and(|c| TRANSPORT_CATEGORIES.contains(&c.category()));
    let (x, y) = u.tile_or_far();
    let continent = search_terrain(w)
        .filter(|r| (x as u32) < r.width && (y as u32) < r.height)
        .map_or(0, |r| r.continent_id_at_in(w, TilePoint { x: x as i32, y: y as i32 }));
    Some((continent, !computer || transport))
}

impl TileWorld for PathServices<'_> {
    fn new_view(&mut self, map: Option<MapHandle>, _: &crate::World) -> crate::astar::world_view::EeAStarWorldView {
        crate::astar::world_view::EeAStarWorldView {
            map,
            quiet: false,
            notes: crate::astar::search_note::Notes::new(self.recording.clone()),
            ..Default::default()
        }
    }
    fn release_goal_unit(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
        reference(self.owner, unit, false, sim_world)
    }
}

struct Blockers {
    blocked: Vec<(i64, i64)>,
    contacts: Vec<UnitHandle>,
}

impl Blockers {
    fn read(world: &crate::World, handle: UnitHandle) -> Option<Self> {
        let walker = UnitView::from_world_handle(world, handle)?;
        let game_time = PathClock::read(world).time;
        let wc = walker.class_in(world);
        let mut contacts = Vec::new();
        if let Some(class) = wc.filter(|c| c.unit_class().fields.domains.has(Domains::SEA)) {
            let naval = submerged(Some(class.category()));
            let sphere = class.unit_class().fields.inner_collision_sphere;
            let group = walker.complex_fields().active_group;
            for h in walker.contacts_in(world).1 {
                let Some(u) = UnitView::from_world_handle(world, h) else { continue };
                let c = contact_of(world, &u);
                if blocks(&c, handle, group, naval) && big_enough(&c, sphere, u64::from(game_time)) {
                    contacts.push(u.key());
                }
            }
        }
        Some(Self { blocked: walker.bounded_path_tiles(), contacts })
    }

    fn tiles(
        self,
        goal: (i64, i64),
        wide: bool,
        mut footprint: impl FnMut(UnitHandle, f32) -> Vec<(i64, i64)>,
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

/// The walker and each contact use the terrain of the current expansion.
/// Emit walker tiles first, then contact footprints in traversal order.
pub(super) fn obstacles(
    world: &crate::World,
    unit: UnitHandle,
    goal: TilePoint,
    wide: bool,
) -> (Vec<TilePoint>, Vec<TilePoint>) {
    #[cfg(not(test))]
    let tiles = |unit: UnitHandle, margin, domains| {
        crate::units::uu_ffi::unit_tiles_matching(world, Some(unit), margin, domains)
            .into_iter()
            .map(|[x, y]| (i64::from(x), i64::from(y)))
            .collect()
    };
    #[cfg(test)]
    let tiles = |_: UnitHandle, _: f32, _: Option<Domains>| Vec::new();
    let own = tiles(unit, 0.0, Some(Domains::SEA));
    let blocked = Blockers::read(world, unit)
        .map(|b| b.tiles((goal.x.into(), goal.y.into()), wide, |h, margin| tiles(h, margin, None)))
        .unwrap_or_default();
    (points(own), points(blocked))
}

fn can_move_on_terrain(world: &crate::World, u: &UnitView<'_>, terrain: TerrainType) -> bool {
    let Some(c) = u.class_in(world) else { return false };
    let stats = u.stats().map(|s| &s.upgrade().fields);
    crate::units::cls_answers::can_move_on_terrain(&c.unit_class().fields, stats, terrain)
}

/// Resolve the grid or sparse sector list against the same world as the manager.
pub(crate) fn sub_sector_at(world: &crate::World, (x, y): (i32, i32)) -> Obj {
    search_terrain(world)?.sub_sector_at_in(world, TilePoint { x, y })
}

/// The unit id of a handle (`EEUnitHandleID`): reported once when the unit has none.
pub(super) fn bind_unit(
    world: &mut crate::World,
    unit: Option<UnitHandle>,
    binding: Option<super::request::NodeRequests>,
) -> (u32, MissingUnit) {
    if let Some(requests) = binding {
        requests.apply(world);
    }
    let mut step = UnitStep::for_tick(world, unit);
    let id = if step.key.is_some() { step.id } else { EE_PATH_NO_UNIT };
    let missing = MissingUnit::record(step.world, unit.filter(|_| id == EE_PATH_NO_UNIT));
    if binding.is_some() && unit.is_some() {
        step.retain();
    }
    (id, missing)
}

pub(super) fn unit_id_in(world: &crate::World, unit: Option<UnitHandle>) -> u32 {
    world.units().get_by_handle(unit).map_or(u32::MAX, |u| u.rts.unit_id)
}

/// Claim the world's once-only diagnostic alongside the lookup. Write to
/// stderr only after returning the machine and releasing the world.
#[derive(Default)]
pub(super) struct MissingUnit(Option<UnitHandle>);
impl MissingUnit {
    pub(super) fn record(world: &mut crate::World, unit: Option<UnitHandle>) -> Self {
        let first = unit.filter(|_| !world.reported_missing_path_unit);
        if first.is_some() {
            world.reported_missing_path_unit = true;
        }
        Self(first)
    }
    pub(super) fn emit(self) {
        if let Some(unit) = self.0 {
            let h = unit.raw();
            eprintln!("EE-HANDLE: a handle to a unit without an id ({h:#x}): it resolves to nothing");
        }
    }
}

pub(super) fn resolve(world: &crate::World, id: u32) -> Option<UnitHandle> {
    // a node holds a reference: a unit it invalidated but has not freed is still reachable (the original's
    // nodes kept the pointer)
    crate::units::ffi::UnitLookup::Held.resolve_in(world, id)
}

/// The walker of a node: by its ID, or by the handle it was held with before it got one.
pub(super) fn resolve_walker(world: &crate::World, id: u32, unnamed: Option<UnitHandle>) -> Option<UnitHandle> {
    unnamed.or_else(|| resolve(world, id))
}

fn reference(owner: &dyn GameWorld, unit: UnitHandle, add: bool, sim_world: &mut crate::World) {
    use crate::units::group_obj::GroupHost;
    let mut groups = crate::units::group_host::GameGroups::for_owner(owner);
    if add {
        groups.reference_unit(unit, sim_world);
    } else {
        groups.dereference_unit(unit, sim_world);
    }
}

pub(super) fn sector(world: &crate::World, obj: Obj) -> SubSector {
    let areas = world.areas();
    let Some(s) = areas.sub(obj) else { return SubSector::default() };
    let c = areas.sector(s.sector).map(|r| r.center).unwrap_or_default();
    SubSector {
        id: s.id as i32,
        kind: s.kind,
        neighbors: s.lists.neighbors.len() as u32,
        center: (c.x, c.y),
        links: s.lists.links.len(),
        sector: s.sector,
    }
}

pub(super) fn neighbors(world: &crate::World, obj: Obj) -> &[Obj] {
    world.areas().sub(obj).map_or(&[], |s| &s.lists.neighbors)
}

/// Both sector lookups, including the no-grid fallback, share the map read.
pub(super) fn graph_ends(world: &crate::World, tiles: [(i32, i32); 2]) -> [GraphEnd; 2] {
    tiles.map(|xy| {
        let tile = world.map().map_or(xy, |m| crate::astar::pm_apply::clamp(m, xy));
        let handle = sub_sector_at(world, tile);
        let sub = sector(world, handle);
        GraphEnd { tile, handle, id: sub.id, center: TilePoint { x: sub.center.0, y: sub.center.1 } }
    })
}

impl GraphWorld for PathServices<'_> {
    fn release_graph_unit(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
        reference(self.owner, unit, false, sim_world)
    }
}

type Tile = (i32, i32);
/// Values used together when trimming or reconnecting a path. Refresh
/// after callbacks that can move the unit or change its waypoint list.
#[derive(Default, Debug, PartialEq)]
pub struct PathPosition {
    pub extent: i32,
    pub tile: Tile,
    pub location: (f32, f32),
    pub count: usize,
    pub first: Option<(f32, f32)>,
}

impl PathPosition {
    pub(super) fn complete(world: &mut crate::World, unit: UnitHandle) -> Self {
        let extent = world.map().map_or(0, |map| map.size() as i32);
        let Some(row) = world.units_mut().get_by_handle_mut(unit) else { return Self::default() };
        crate::astar::pm_apply::complete_path(row);
        Self::read(extent, Some(row), None)
    }

    fn read(extent: i32, unit: Option<&crate::world::Unit>, points: Option<&mut Vec<EePathPoint>>) -> Self {
        let Some(unit) = unit else { return Self { extent, ..Self::default() } };
        let path = unit.waypoints.as_deref();
        if let Some((out, list)) = points.zip(path) {
            out.extend(list.locations().iter().map(|p| EePathPoint { x: p[0], y: p[1], z: p[2] }));
        }
        let m = &unit.physical_model.location.m;
        Self {
            extent,
            tile: unit.rts.tile_or_far().into(),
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
        let walker = walker.map(|u| u.rts.unit_id).filter(|&id| id != EE_PATH_NO_UNIT);
        if graph != GraphAttempt::Skipped && waypoint_count != 0 {
            return None;
        }
        let kind = unit.and_then(|id| UnitView::from_world_id(w, id)).map_or(MachineType::NO_WALKER, |u| {
            if graph == GraphAttempt::Failed {
                if let Some(at) = auto_waypoint(w, &u) {
                    to = (at[0] as i32, at[1] as i32);
                }
            }
            if can_move_on_terrain(w, &u, TerrainType::DEEP_WATER) {
                MachineType::WATER
            } else if can_move_on_terrain(w, &u, TerrainType::SPACE) {
                MachineType::SPACE
            } else {
                MachineType::LAND
            }
        });
        let history = unit.and_then(|id| Self::count_request(w, id)).map(|id| {
            let time = PathClock::read(w).time;
            RequestStamp::from_record(id, time)
        });
        Some(Self { to, kind, history, walker, waypoint_count })
    }

    /// Count every request, including detached units and parts omitted from the history.
    fn count_request(w: &mut crate::World, unit: crate::ids::UnitId) -> Option<u32> {
        let u = w.units_mut().get_mut(unit)?;
        u.complex.num_path_requests = u.complex.num_path_requests.wrapping_add(1);
        if u.complex.is_detached_from_ai || u.complex.previous_part.is_some() {
            return None;
        }
        let id = u.rts.unit_id;
        let owner = u.rts.player;
        let player = owner.and_then(|id| w.player_by_handle(w.player_key(id)));
        player.is_none_or(|p| !p.is_human() || p.player_id() == crate::ids::PlayerId::GAIA).then_some(id)
    }
}

/// Resolve both continents and the unit's movement class while setting
/// the search endpoints, before any subsequent goal callback.
pub(super) fn path_budget(w: &crate::World, unit: Option<UnitHandle>, [from, to]: [Tile; 2]) -> i32 {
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
    let amphibious =
        can_move_on_terrain(w, &u, TerrainType::LAND) && can_move_on_terrain(w, &u, TerrainType::DEEP_WATER);
    let distance = tile_distance(from, to) as i32;
    let budget = path_revs(distance, amphibious, same);
    // At a concave shore the approach to a nearby berth may be sealed.
    // A full tile search otherwise spends hundreds of expansions on
    // each retry. Leave long routes and non-location orders alone.
    if (2..=3).contains(&distance)
        && u.complex_fields().active_group.is_some()
        && u.class_in(w).is_some_and(|c| matches!(c.domains(), Domains::SEA | Domains::SPACE))
        && u.goal_in(w).is_some_and(|g| g.0 == Some(EEUnitGoalKind::kGoalLocation))
    {
        let order = crate::units::location::get_in(w, u.goal_id());
        if !order.auto_waypoint && (order.location[0].floor() as i64, order.location[1].floor() as i64) == to {
            let blocked =
                |x, y| w.map().and_then(|m| m.tile(x, y)).is_none_or(|t| !can_move_on_terrain(w, &u, t.terrain_type()));
            if (blocked(to.0 - 1, to.1) || blocked(to.0 + 1, to.1))
                && (blocked(to.0, to.1 - 1) || blocked(to.0, to.1 + 1))
            {
                return budget.min(96);
            }
        }
    }
    budget
}

fn complex_unit(world: &crate::World, unit: Option<UnitHandle>) -> Option<UnitHandle> {
    UnitView::from_world_handle(world, unit).filter(|u| u.is_complex()).map(|u| u.key())
}

/// Region pruning must follow the current owner bucket, not an older
/// generation still retained by the path it is about to cancel.
pub(super) fn saved_unit(world: &crate::World, id: SavedUnitId) -> Option<UnitHandle> {
    complex_unit(world, crate::units::uu_cases::saved_order_unit(world, id))
}

impl TileRequest {
    fn for_step(step: UnitStep<'_>, to: Tile, graph: GraphAttempt) -> Option<(Self, MissingUnit)> {
        let request = Self::prepare(step.world, step.key, to, graph)?;
        let missing = MissingUnit::record(
            step.world,
            matches!(request.history, Some(RequestStamp { unit: None, .. })).then(|| step.handle).flatten(),
        );
        Some((request, missing))
    }
}

impl UnitStart {
    /// Sample endpoints and the unit's search policy together. Only a graph
    /// callback can intervene before charging the tile request to the unit.
    pub(super) fn prepare(mut step: UnitStep<'_>, origin: PathOrigin) -> Option<(Self, MissingUnit)> {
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
                step.world.map().map_or(Endpoints { map: None, tiles }, |map| Endpoints::on_map(map, tiles)),
                GraphAttempt::Skipped,
            )
        });
        let (search, missing) = if graph {
            let player = step
                .key
                .and_then(|id| UnitView::from_world_id(step.world, id))
                .and_then(|u| u.player_in(step.world))
                .map_or(crate::ids::PlayerId::GAIA, |p| p.player_id());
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
    Discard,
    Found(&'a [EePathPoint]),
    Failed(&'a [EePathPoint]),
    Detour { points: &'a [EePathPoint], replace: bool },
    AfterReset,
}

/// The manager's world reads and unit updates. Unit path callbacks may
/// synchronously re-enter the manager and must run outside world borrows.
pub trait PathUnits {
    #[cfg(test)]
    fn path_unit_id(
        &mut self,
        unit: Option<UnitHandle>,
        binding: Option<super::request::NodeRequests>,
        sim_world: &mut crate::World,
    ) -> u32;
    #[cfg(test)]
    fn held_unit(&mut self, id: u32) -> Option<UnitHandle>;
    fn unit_reference(&mut self, unit: UnitHandle, add: bool, sim_world: &mut crate::World);
    fn recording(&mut self) -> bool;
    fn commit_record(&mut self, tag: u32, bytes: &[u8], _world: &mut crate::World);
    fn path_position(
        &mut self,
        unit: UnitHandle,
        points: Option<&mut Vec<EePathPoint>>,
        sim_world: &crate::World,
    ) -> PathPosition;
    fn deliver_path(&mut self, unit: UnitHandle, delivery: PathDelivery<'_>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn begin_unit_path(
        &mut self,
        walker: PathWalker,
        origin: PathOrigin,
        sim_world: &mut crate::World,
    ) -> Option<UnitStart>;
}
impl PathUnits for PathServices<'_> {
    #[cfg(test)]
    fn path_unit_id(
        &mut self,
        unit: Option<UnitHandle>,
        binding: Option<super::request::NodeRequests>,
        sim_world: &mut crate::World,
    ) -> u32 {
        super::pm::PathManager::default().path_unit_id(self, unit, binding, sim_world)
    }
    #[cfg(test)]
    fn held_unit(&mut self, id: u32) -> Option<UnitHandle> {
        self.owner.inspect(|world| resolve(world, id))
    }
    fn unit_reference(&mut self, unit: UnitHandle, add: bool, sim_world: &mut crate::World) {
        reference(self.owner, unit, add, sim_world)
    }
    fn recording(&mut self) -> bool {
        self.recording.active()
    }
    fn commit_record(&mut self, tag: u32, bytes: &[u8], _world: &mut crate::World) {
        self.recording.commit_in(tag, bytes, _world);
    }
    fn path_position(
        &mut self,
        unit: UnitHandle,
        points: Option<&mut Vec<EePathPoint>>,
        sim_world: &crate::World,
    ) -> PathPosition {
        crate::units::unit_queries::UnitQueries { unit, class: None }.inspect_link_for(
            self.owner,
            |world, row| PathPosition::read(world.map().map_or(0, |m| m.size() as i32), row, points),
            sim_world,
        )
    }
    fn deliver_path(&mut self, unit: UnitHandle, delivery: PathDelivery<'_>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::waypoints::deliver_path(self.owner, unit, delivery, sim_world);
        #[cfg(test)]
        if matches!(delivery, PathDelivery::Found(_)) {
            {
                let world = &mut *sim_world;
                PathPosition::complete(world, unit)
            };
        }
    }
    #[cfg(test)]
    fn begin_unit_path(
        &mut self,
        walker: PathWalker,
        origin: PathOrigin,
        sim_world: &mut crate::World,
    ) -> Option<UnitStart> {
        super::pm::PathManager::default().begin_unit_path(self, walker, origin, sim_world)
    }
}

impl UnitStart {
    pub(super) fn admit(
        world: &mut crate::World,
        walker: PathWalker,
        origin: PathOrigin,
    ) -> Option<(Self, MissingUnit)> {
        let source = match walker {
            PathWalker::Handle(unit) => StepUnit::Handle(unit),
            PathWalker::Saved(id) => StepUnit::Saved(id),
        };
        let step = UnitStep::resolve(world, source);
        if matches!(walker, PathWalker::Saved(_)) && complex_unit(step.world, step.handle).is_none() {
            return None;
        }
        Self::prepare(step, origin)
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
        let (x, y) = u.tile_or_far();
        Some(Self {
            from: (x as i32, y as i32),
            auto: auto_waypoint(w, &u),
            on_tile: u.tile_in(w).is_some(),
            has_goal: u.goal_id().is_some(),
        })
    }
}
/// Resolve the goal header and location from the same borrowed simulation.
fn auto_waypoint(world: &crate::World, u: &UnitView<'_>) -> Option<[f32; 3]> {
    if u.goal_in(world)?.0 != Some(EEUnitGoalKind::kGoalLocation) {
        return None;
    }
    let crate::world::goal::GoalKind::Location(g) = world.goals().kind_state(u.goal_id())? else {
        return None;
    };
    g.auto_waypoint.then_some(g.location)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(n: u32) -> Option<GroupId> {
        Some(GroupId::from_parts(n, 1))
    }

    fn tag(n: usize) -> Option<UnitHandle> {
        UnitHandle::from_raw(n)
    }

    #[test]
    fn position_tracks_the_live_path_and_expires_on_removal() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.rts.tile_xy = Some([1, 4]);
        unit.rts.unit_id = 310;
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
        let pos = PathPosition::read(0, world.units().get_by_handle(handle), Some(&mut points));
        assert_eq!(points.len(), 1);
        assert_eq!((points[0].x, points[0].y, points[0].z), (3.5, 6., 0.));
        assert_eq!(pos.tile, (1, 4));
        assert_eq!(pos.location, (1.5, 4.25));
        assert_eq!(pos.count, 1);
        assert_eq!(pos.first, Some((3.5, 6.0)));
        assert!(TileRequest::prepare(&mut world, Some(id), (8, 9), GraphAttempt::Started).is_none());
        assert_eq!(world.units().get(id).unwrap().complex.num_path_requests, 0);
        let next = TileRequest::prepare(&mut world, Some(id), (8, 9), GraphAttempt::Skipped).unwrap();
        assert_eq!(next.to, (8, 9));
        assert_eq!(next.history, Some(RequestStamp::from_record(310, 0)));
        assert_eq!((next.walker, next.waypoint_count), (Some(310), 1));
        assert_eq!(world.units().get(id).unwrap().complex.num_path_requests, 1);
        world.units_mut().remove(id).unwrap();
        assert!(world.units().get_by_handle(handle).is_none());
    }

    #[test]
    fn failed_graph_uses_the_auto_waypoint_and_counts_detached_requests_without_history() {
        use crate::units::location::EeUnitsLocationGoal;
        let mut world = crate::World::new();
        let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
        let waypoint = EeUnitsLocationGoal { location: [3.75, -2.5, 0.], auto_waypoint: true, ..Default::default() };
        world.goals_mut().set_kind_state(goal, crate::world::goal::GoalKind::Location(waypoint));
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.complex.goal_state = Some(goal);
        unit.complex.is_detached_from_ai = true;
        unit.rts.unit_id = 410;
        let (id, _) = world.units_mut().insert(unit, false);
        let request = TileRequest::prepare(&mut world, Some(id), (8, 9), GraphAttempt::Failed).unwrap();
        assert_eq!(request.to, (3, -2));
        assert_eq!(request.history, None);
        assert_eq!((request.walker, request.waypoint_count), (Some(410), 0));
        assert_eq!(world.units().get(id).unwrap().complex.num_path_requests, 1);
    }

    #[test]
    fn a_missing_path_unit_is_reported_once_per_world() {
        let mut first = crate::World::new();
        let mut second = crate::World::new();
        assert_eq!(MissingUnit::record(&mut first, None).0, None);
        assert_eq!(MissingUnit::record(&mut first, tag(7)).0, tag(7));
        assert_eq!(MissingUnit::record(&mut first, tag(8)).0, None);
        assert_eq!(MissingUnit::record(&mut second, tag(8)).0, tag(8));
    }

    #[test]
    fn only_nearby_group_berths_at_a_corner_use_the_local_budget() {
        use crate::units::location::EeUnitsLocationGoal;
        for (domain, terrain) in [(Domains::SEA, TerrainType::DEEP_WATER), (Domains::SPACE, TerrainType::SPACE)] {
            let mut world = crate::World::new();
            let mut map = Box::new(crate::world::Map::new(1.));
            map.rts.size = 12;
            map.reserve_tiles(144);
            map.reset_grid(144);
            for x in 0..12 {
                for y in 0..12 {
                    let (slot, _) = map.take_next_tile(0.).unwrap();
                    map.set_grid_slot(x, y, Some(slot));
                    map.tile_mut(x as i64, y as i64).unwrap().set_terrain_type(if x <= 6 && y <= 6 {
                        terrain
                    } else {
                        TerrainType::LAND
                    });
                }
            }
            world.install_map(map);
            let id = crate::ids::ClassId::new(4);
            let mut class = crate::world::UnitClass::new();
            class.fields.domains = domain;
            class.fields.terrain_types[terrain.index()] = true;
            world.unit_classes_mut().insert(id, class);
            let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
            let order = EeUnitsLocationGoal { location: [6.5, 6.5, 0.], ..Default::default() };
            world.goals_mut().set_kind_state(goal, crate::world::goal::GoalKind::Location(order));
            let mut ship = Box::new(crate::world::Unit::new(true));
            ship.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            ship.unit.unit_class = Some(id);
            ship.complex.goal_state = Some(goal);
            ship.complex.active_group = Some(world.groups_mut().alloc(Default::default()));
            let (_, handle) = world.units_mut().insert(ship, true);
            assert_eq!(path_budget(&world, Some(handle), [(6, 4), (6, 6)]), 96);
            assert_eq!(path_budget(&world, Some(handle), [(6, 2), (6, 6)]), 1500);
            assert_eq!(path_budget(&world, Some(handle), [(5, 4), (5, 6)]), 750);
            world.map_mut().unwrap().tile_mut(6, 7).unwrap().set_terrain_type(terrain);
            assert_eq!(path_budget(&world, Some(handle), [(6, 4), (6, 6)]), 750);
        }
    }

    #[test]
    fn absent_unit_preserves_the_original_coordinate_budget_inputs() {
        let world = crate::World::new();
        assert_eq!(path_budget(&world, None, [(20, 0), (0, 13)]), 20 * 40);
        assert_eq!(path_budget(&world, None, [(20, 1), (0, 13)]), 20 * 140);
        assert_eq!(path_budget(&world, None, [(20, 0), (1, 13)]), 20 * 140);
    }

    #[test]
    fn graph_ends_use_the_given_world_when_the_lookup_grid_is_absent() {
        let mut world = crate::World::new();
        let (_, sector) = world.areas_mut().alloc(EeAStarCmTable::PathSectors);
        let (_, sub) = world.areas_mut().alloc(EeAStarCmTable::PathSubSectors);
        world.areas_mut().sector_mut(sector).unwrap().insert_sub(1, Some(sub));
        let entry = world.areas_mut().sub_mut(sub).unwrap();
        entry.rec.id = 1;
        entry.rec.sector = Some(sector);
        entry.tiles.set.create(&[TilePoint { x: 2, y: 3 }]);
        {
            let r = crate::astar::world_view::install_manager(&mut world);
            r.width = 8;
            r.height = 8;
            r.sector_size = 8;
            r.sectors_x = 1;
            r.tables_mut().tables[EeAStarCmTable::PathSectors as usize] = vec![None, Some(sector)];
            r.tables_mut().tables[EeAStarCmTable::PathSubSectors as usize] = vec![None, Some(sub)];
        }
        let tiles = [(2, 3), (4, 5)];
        let ends = graph_ends(&world, tiles);
        assert_eq!(ends.map(|e| e.tile), tiles);
        assert_eq!(ends.map(|e| e.handle), [Some(sub), None]);
        assert_eq!(ends.map(|e| e.id), [1, 0]);
        assert_eq!(graph_ends(&crate::World::new(), tiles).map(|e| e.handle), [None, None]);
        let mut saved = EePathSavedGraph::default();
        saved.goal[14..=16].copy_from_slice(&[-1, 1, -1]);
        saved.machine[7] = 3;
        assert!(saved.valid_sectors(&world));
        for id in [0, 2, -2] {
            saved.goal[16] = id;
            assert!(!saved.valid_sectors(&world));
        }
    }

    #[test]
    fn graph_queries_borrow_only_the_given_world() {
        let mut world = crate::World::new();
        let other = Some(crate::ids::AreaHandle::fixture(99));
        let (_, sector) = world.areas_mut().alloc(EeAStarCmTable::PathSectors);
        let (_, sub) = world.areas_mut().alloc(EeAStarCmTable::PathSubSectors);
        world.areas_mut().sector_mut(sector).unwrap().center = crate::astar::hull::EeHullPoint { x: 14, y: 23 };
        let rec = &mut world.areas_mut().sub_mut(sub).unwrap().rec;
        rec.sector = Some(sector);
        rec.id = 19;
        rec.lists.neighbors.push(other);
        let facts = super::sector(&world, Some(sub));
        assert_eq!((facts.id, facts.neighbors, facts.center), (19, 1, (14, 23)));
        assert!(neighbors(&world, Some(sub)).contains(&other));
        assert_eq!(neighbors(&world, Some(sub))[0], other);
        assert!(neighbors(&crate::World::new(), Some(sub)).is_empty());
    }

    #[test]
    fn path_unit_resolution_keeps_held_entries_only_in_their_own_world() {
        let mut a = crate::World::new();
        let mut b = crate::World::new();
        a.unit_ids.register(7, Some(UnitHandle::fixture(0x1100)));
        b.unit_ids.register(7, Some(UnitHandle::fixture(0x2200)));
        assert_eq!(resolve(&a, u32::MAX), None);
        assert_eq!(resolve(&a, 7), tag(0x1100));
        assert_eq!(resolve(&b, 7), tag(0x2200));
        assert!(a.unit_ids.unregister(7, Some(UnitHandle::fixture(0x1100))));
        assert_eq!(saved_unit(&a, SavedUnitId::new(7)), None);
        assert_eq!(resolve(&a, 7), tag(0x1100));
        assert_eq!(resolve(&b, 7), tag(0x2200));
        assert!(!a.unit_ids.unregister(7, Some(UnitHandle::fixture(0x1100))));
        assert_eq!(resolve(&a, 7), None);
        assert_eq!(resolve(&b, 7), tag(0x2200));
    }
    #[test]
    fn the_distance_is_the_truncated_root() {
        assert_eq!(tile_distance((0, 0), (3, 4)), 5);
        assert_eq!(tile_distance((10, 10), (11, 12)), 2);
        assert_eq!(tile_distance((5, 5), (5, 5)), 0);
        assert_eq!(tile_distance((0, 0), (-7, 0)), 7);
    }

    fn sea(handle: usize) -> Contact {
        Contact {
            handle: UnitHandle::fixture(handle),
            velocity: 0.0,
            domains: Domains::SEA,
            category: Some(EEUnitCategory::kUnitCategoryResource),
            active_group: None,
            air_traffic_type: 0,
            sphere: 1.0,
            push_immune_until: 0,
        }
    }

    #[test]
    fn a_blocker_is_a_stopped_sea_unit_of_the_walkers_kind_outside_its_group() {
        let c = sea(2);
        assert!(blocks(&c, UnitHandle::fixture(1), None, false));
        assert!(!blocks(&c, UnitHandle::fixture(2), None, false), "the walker itself");
        assert!(!blocks(&Contact { velocity: 0.5, ..c }, UnitHandle::fixture(1), None, false), "moving");
        assert!(!blocks(&Contact { domains: Domains::AIR, ..c }, UnitHandle::fixture(1), None, false), "not at sea");
        assert!(!blocks(&c, UnitHandle::fixture(1), None, true), "a submerged walker");
        assert!(blocks(
            &Contact { category: Some(EEUnitCategory::kUnitCategorySeaAnimal), ..c },
            UnitHandle::fixture(1),
            None,
            true
        ));
        let grouped = Contact { active_group: group(9), ..c };
        assert!(!blocks(&grouped, UnitHandle::fixture(1), group(9), false), "the walker's group");
        assert!(blocks(&grouped, UnitHandle::fixture(1), group(8), false));
        let dock =
            Contact { category: Some(EEUnitCategory::kUnitCategoryNavalBuilding), air_traffic_type: 1, ..grouped };
        assert!(blocks(&dock, UnitHandle::fixture(1), group(9), false), "a carrier dock always");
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
