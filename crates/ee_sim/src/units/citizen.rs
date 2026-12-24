//! Citizen resource, storage and gather-point searches. Read each uninterrupted
//! scan from one arena. Shuffle draws and the completion of a reachability
//! query can reenter the simulation and execute outside that borrow.

use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::FamilyId;
use crate::ids::{GoalId, PlayerHandle, UnitHandle};
use crate::unit_ids::EEUnitCategory;
use crate::unit_ids::EEUnitGoalKind;
use ee_data::known;

/// The tile pairs the unit utilities return (`U2DPoint<long>`).
pub type CzTile = [i32; 2];

const UNIT_TYPE_FARM: u32 = ee_data::known::unit::B_FARM as u32;
const UNIT_TYPE_PATH_POINT: u32 = ee_data::known::unit::PATHPOINT as u32;
const UNIT_TYPE_RES_FORAGE_BUSH: u32 = ee_data::known::unit::RES_FORAGE_BUSH as u32;
const UNIT_TYPE_DOCK: u32 = ee_data::known::unit::B_DOCK as u32;
const UNIT_TYPE_NAVY_YARD: u32 = ee_data::known::unit::B_NAVY_YARD as u32;
/// the range from a farm to its drop site within which a citizen counts it the farm's (0x446fdc)
const CITIZEN_FARM_RANGE: f32 = 20.0;

/// A unit as the bodies read it (`ee_units_cz_host`'s `EE_UNITS_CZ_UNIT`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsCzUnit {
    pub obj: Option<UnitHandle>,
    /// `complex_unit`, `player`, `goal_state` (a complex unit's)
    pub complex: Option<UnitHandle>,
    pub player: Option<PlayerHandle>,
    pub goal_state: Option<GoalId>,
    /// the goal's `kind` (-1: none)
    pub goal_kind: Option<EEUnitGoalKind>,
    pub tile_x: i32,
    pub tile_y: i32,
    pub hit_points: i32,
    pub resource_type: ResourceType,
    /// `tile_node != NULL`; a complex unit's `is_disabled`, `is_built`, `IsFoundation()`
    pub on_map: u8,
    pub disabled: u8,
    pub built: u8,
    pub foundation: u8,
    // the class's
    pub category: EEUnitCategory,
    pub unit_type: u32,
    pub set_roles: Option<ee_data::unit_roles::Roles>,
    pub family: FamilyId,
    pub tile_size: i32,
    /// `IsDropSite()`
    pub drop_site: u8,
}

/// Map and goal data available while a search holds the arena.
pub trait CitizenRecords {
    fn can_gather(&mut self, u: UnitHandle, target: UnitHandle, tile: CzTile) -> bool;
    fn side_tiles(&mut self, x: i32, y: i32, size: i32, tiles: &mut Vec<CzTile>);
    fn ring_corners(&mut self, corners: i32, x: i32, y: i32, width: i32, height: i32, tiles: &mut Vec<CzTile>);
    fn square_ring(&mut self, x: i32, y: i32, width: i32, height: i32, tiles: &mut Vec<CzTile>);
    /// A unit without a record reads as the default.
    fn unit(&mut self, u: UnitHandle) -> EeUnitsCzUnit;
    fn map_size(&mut self) -> (u32, u32);
    fn tile(&mut self, x: i32, y: i32) -> Option<crate::ids::TileHandle>;
    fn tile_units(&mut self, tile: crate::ids::TileHandle) -> Vec<UnitHandle>;
    fn tile_terrain(&mut self, tile: crate::ids::TileHandle) -> TerrainType;
    fn tile_height(&mut self, tile: crate::ids::TileHandle) -> f32;
    fn distance_2d(&mut self, u: UnitHandle, x: f32, y: f32) -> f32;
    fn tile_distance(&mut self, u: UnitHandle, center: UnitHandle) -> f32;
    fn path_area(&mut self, x: i32, y: i32) -> u16;
    /// Resource and storage in goal order.
    fn gather_units(&mut self, goal: Option<GoalId>) -> (Option<UnitHandle>, Option<UnitHandle>);
    fn active_resource(&mut self, goal: Option<GoalId>) -> Option<UnitHandle>;
    fn wall_type(&mut self, goal: Option<GoalId>) -> Option<u32>;
    fn can_take(&mut self, storage: Option<UnitHandle>, resource_type: ResourceType) -> bool;
    fn distance_to_unit(&mut self, a: UnitHandle, b: UnitHandle) -> f32;
    fn distance_to(&mut self, a: UnitHandle, b: UnitHandle) -> f32;
    fn player_units(&mut self, player: Option<PlayerHandle>) -> Vec<UnitHandle>;
}

pub trait StorageRecords: CitizenRecords {
    fn empty_load(&mut self, u: UnitHandle, resource_type: ResourceType);
}

#[cfg(test)]
pub trait WoodSite: CitizenRecords {
    fn class_tile_size(&mut self, unit_type: i32) -> i32;
    fn square_ring_tiles(&mut self, x: i32, y: i32, radius: i32) -> Vec<CzTile>;
    fn tile_continent(&mut self, x: i32, y: i32) -> u16;
    fn unit_continent(&mut self, u: UnitHandle) -> u16;
    fn block_takes(&mut self, u: UnitHandle, unit_type: i32, x: i32, y: i32, size: i32) -> bool;
}

/// `FindWoodSite`: rings 2..9 around the citizen for a tile on its continent where a unit of the type fits.
#[cfg(test)]
pub fn find_wood_site<H: WoodSite + ?Sized>(h: &mut H, u: UnitHandle, unit_type: i32) -> Option<[f32; 2]> {
    let size = h.class_tile_size(unit_type);
    let (s, (w, hgt)) = (h.unit(u), h.map_size());
    for radius in 2..10 {
        for t in h.square_ring_tiles(s.tile_x, s.tile_y, radius) {
            if (t[0] as u32) >= w || (t[1] as u32) >= hgt {
                continue;
            }
            let continent = h.tile_continent(t[0], t[1]);
            if h.unit_continent(u) != continent || !h.block_takes(u, unit_type, t[0], t[1], size) {
                continue;
            }
            return Some([t[0] as f32, t[1] as f32]);
        }
    }
    None
}

/// `EEIsResourceOfKind`: any for kind 1, else the same sort as `wanted` (a farm, an animal or fish, a forage bush)
/// or the kind's resource type; animals only with `farms`.
pub fn is_resource_of_kind(
    unit: &EeUnitsCzUnit,
    wanted: Option<&EeUnitsCzUnit>,
    kind: ResourceType,
    farms: bool,
) -> bool {
    let tree = wanted.is_some_and(|r| r.family == known::family::ANIMAL || r.family == known::family::FISH);
    let farm = wanted.is_some_and(|r| r.unit_type == UNIT_TYPE_FARM);
    let bush = wanted.is_some_and(|r| r.unit_type == UNIT_TYPE_RES_FORAGE_BUSH);
    (kind == ResourceType::ANY
        || kind == ResourceType::FOOD && farm && unit.unit_type == UNIT_TYPE_FARM
        || tree && (unit.family == known::family::ANIMAL || unit.family == known::family::FISH)
        || bush && unit.unit_type == UNIT_TYPE_RES_FORAGE_BUSH
        || kind != ResourceType::FOOD && unit.resource_type == kind)
        && (farms || unit.family != known::family::ANIMAL)
}

/// The class dispatching the search can differ from the worker's class.
pub(super) struct ResourceRequest<'a> {
    /// the worker's; `None` without a class
    pub category: Option<EEUnitCategory>,
    pub worker: UnitHandle,
    pub center: UnitHandle,
    pub wanted: Option<UnitHandle>,
    pub range: i32,
    pub kind: ResourceType,
    pub taken: &'a [UnitHandle],
    pub farms: bool,
}

/// Keep the original ring position, map dimensions and wanted resource
/// across shuffles. Occupant lists are copied one tile at a time. A path
/// callback can change the next occupant's eligibility or a later tile.
pub(super) struct ResourceSearch<'a> {
    request: ResourceRequest<'a>,
    land: bool,
    wanted: Option<EeUnitsCzUnit>,
    bounds: [u32; 2],
    center_xy: [f32; 2],
    corner: CzTile,
    size: i32,
    best: i32,
    pub result: Option<UnitHandle>,
    tiles: Vec<CzTile>,
    next_tile: usize,
    occupants: std::vec::IntoIter<UnitHandle>,
}

pub(super) struct Candidate {
    handle: UnitHandle,
    source: EeUnitsCzUnit,
}

impl Candidate {
    pub(super) fn destination(&self) -> (i32, i32) {
        (self.source.tile_x, self.source.tile_y)
    }
}

impl<'a> ResourceSearch<'a> {
    pub(super) fn start(r: &mut impl CitizenRecords, request: ResourceRequest<'a>) -> Self {
        let c = r.unit(request.center);
        let wanted = request.wanted.map(|wanted| r.unit(wanted));
        let (width, height) = r.map_size();
        let size = c.tile_size;
        Self {
            land: request.category == Some(EEUnitCategory::kUnitCategoryLandCitizen),
            wanted,
            bounds: [width, height],
            center_xy: [size as f32 * 0.5 + c.tile_x as f32, size as f32 * 0.5 + c.tile_y as f32],
            corner: [c.tile_x, c.tile_y],
            size,
            best: request.range.wrapping_mul(request.range).wrapping_mul(2),
            result: None,
            tiles: Vec::new(),
            next_tile: 0,
            occupants: Default::default(),
            request,
        }
    }

    pub(super) fn next_ring(&mut self, r: &mut impl CitizenRecords) -> bool {
        if self.request.range <= 0 || self.best == 0 {
            return false;
        }
        let [x, y] = self.corner;
        r.side_tiles(x, y, self.size, &mut self.tiles);
        let mut corners = Vec::new();
        r.ring_corners(1, x, y, self.size, self.size, &mut corners);
        self.tiles.extend(corners);
        self.next_tile = 0;
        self.size += 2;
        self.corner = [x - 1, y - 1];
        self.request.range -= 1;
        true
    }

    /// Random traces may reenter, so the caller releases the map first.
    pub(super) fn tiles_for_shuffle(&mut self) -> &mut [CzTile] {
        &mut self.tiles
    }

    /// Gather checks use the scanned tile. Reachability uses the resource's
    /// own origin, even on multi-tile sites.
    pub(super) fn candidate(&mut self, r: &mut impl CitizenRecords) -> Option<Candidate> {
        let q = &self.request;
        loop {
            for other in self.occupants.by_ref() {
                if other == q.center {
                    continue;
                }
                let [tx, ty] = self.tiles[self.next_tile - 1];
                let o = r.unit(other);
                let eligible = if self.land {
                    is_resource_of_kind(&o, self.wanted.as_ref(), q.kind, q.farms)
                        && r.can_gather(q.worker, other, [tx, ty])
                        && !q.taken.contains(&other)
                        && (tx as u32) < self.bounds[0]
                        && (ty as u32) < self.bounds[1]
                } else {
                    (q.kind == ResourceType::ANY || o.resource_type == q.kind)
                        && o.category == EEUnitCategory::kUnitCategoryNaval
                        && (q.farms || o.family != known::family::ANIMAL)
                        && r.can_gather(q.worker, other, [tx, ty])
                };
                if eligible {
                    return Some(Candidate { handle: other, source: o });
                }
            }
            let &[x, y] = self.tiles.get(self.next_tile)?;
            self.next_tile += 1;
            if let Some(tile) = r.tile(x, y) {
                self.occupants = r.tile_units(tile).into_iter();
            }
        }
    }

    pub(super) fn rank(&mut self, h: &mut impl CitizenRecords, candidate: Candidate) {
        if let Some(distance) = self.distance(h, &candidate) {
            if distance < self.best {
                self.result = Some(candidate.handle);
                self.best = distance;
            }
        }
    }

    fn distance(&self, h: &mut impl CitizenRecords, candidate: &Candidate) -> Option<i32> {
        let (other, o, u) = (candidate.handle, candidate.source, self.request.worker);

        if self.land {
            let location = find_gather_point(h, u, o.tile_x as u32, o.tile_y as u32, o.tile_size, o.tile_size);
            if ee_base::math::um::floor(location[0]) == o.tile_x && ee_base::math::um::floor(location[1]) == o.tile_y {
                return None;
            }
            let mut d = if o.on_map != 0 {
                ee_base::math::um::floor(h.distance_2d(other, self.center_xy[0], self.center_xy[1]))
            } else {
                ee_base::math::um::floor(h.tile_distance(other, self.request.center))
            };
            let s = h.unit(u);
            let from = h.path_area(s.tile_x, s.tile_y);
            let to = h.path_area(ee_base::math::um::floor(location[0]), ee_base::math::um::floor(location[1]));
            if from != to {
                d = d.wrapping_add(400);
            }
            if o.family == known::family::ANIMAL && o.hit_points == 0 {
                d = 0;
            }
            Some(d)
        } else if has_gather_point(h, u, other) {
            Some(if o.on_map == 0 {
                ee_base::math::um::floor(h.tile_distance(other, self.request.center))
            } else {
                ee_base::math::um::floor(h.distance_2d(other, self.center_xy[0], self.center_xy[1]))
            })
        } else {
            None
        }
    }
}

/// `FindStorage`: where the citizen drops its load: its goal's storage, else a farm's nearest drop site within
/// 20, else the owner's nearest built drop site that takes the load (docks and navy yards for a boat).
pub(super) fn storage_search(r: &mut impl CitizenRecords, u: UnitHandle, any_storage: bool) -> StoragePhase {
    let s = r.unit(u);
    let mut search = StorageSearch {
        worker: u,
        player: s.player,
        land: s.category == EEUnitCategory::kUnitCategoryLandCitizen,
        own: None,
        best: None,
    };
    if s.goal_state.is_some() && s.goal_kind == Some(EEUnitGoalKind::kGoalGather) {
        let (resource, storage) = r.gather_units(s.goal_state);
        if let Some(storage) = storage.filter(|_| !any_storage) {
            search.own = Some(storage);
            let own = r.unit(storage);
            if own.hit_points > 0 && own.disabled == 0 {
                search.best = Some(storage);
            }
        }
        if let Some(resource) = resource {
            let source = r.unit(resource);
            if source.unit_type == UNIT_TYPE_FARM {
                return StoragePhase::Farm(FarmSearch { search, resource, farm: source.complex });
            }
        }
    }
    StoragePhase::Found(search.nearest(r))
}

pub(super) enum StoragePhase {
    Found(Option<UnitHandle>),
    Farm(FarmSearch),
}

/// The farm utility publishes its note before the worker can unload.
/// Only the search state survives that boundary, never borrowed units.
pub(super) struct FarmSearch {
    search: StorageSearch,
    resource: UnitHandle,
    pub(super) farm: Option<UnitHandle>,
}

impl FarmSearch {
    pub(super) fn finish(self, r: &mut impl StorageRecords, sites: Vec<UnitHandle>) -> Option<UnitHandle> {
        let Self { mut search, resource, .. } = self;
        let u = search.worker;
        let mut found = false;
        for site in sites {
            let st = r.unit(site);
            let kind = r.unit(u).resource_type;
            if !r.can_take(st.complex, kind) {
                r.empty_load(u, st.resource_type);
            }
            let st = r.unit(site);
            let Some(complex) = st.complex else { continue };
            let sc = r.unit(complex);
            if st.hit_points <= 0 || sc.built == 0 || sc.disabled != 0 {
                continue;
            }
            if search.best.is_some_and(|best| r.distance_to_unit(u, site) >= r.distance_to_unit(u, best)) {
                continue;
            }
            if r.distance_to_unit(complex, resource) <= CITIZEN_FARM_RANGE {
                found = true;
                search.best = Some(complex);
            }
        }
        if search.land && found {
            search.best
        } else {
            search.nearest(r)
        }
    }
}

struct StorageSearch {
    worker: UnitHandle,
    player: Option<PlayerHandle>,
    land: bool,
    own: Option<UnitHandle>,
    best: Option<UnitHandle>,
}

impl StorageSearch {
    fn nearest(self, h: &mut impl CitizenRecords) -> Option<UnitHandle> {
        let Self { worker: u, player, land, own, best: mut result } = self;
        for unit in h.player_units(player) {
            let x = h.unit(unit);
            let Some(storage) = x.complex else { continue };
            let st = h.unit(storage);
            let kind_ok = if land {
                st.drop_site != 0
            } else {
                st.unit_type == UNIT_TYPE_DOCK || st.unit_type == UNIT_TYPE_NAVY_YARD
            };
            if st.hit_points > 0
                && st.disabled == 0
                && kind_ok
                && Some(storage) != own
                && {
                    let load = h.unit(u).resource_type;
                    h.can_take(Some(storage), load)
                }
                && st.built != 0
                && result.is_none_or(|best| h.distance_to_unit(u, unit) < h.distance_to(u, best))
            {
                result = Some(storage);
            }
        }
        result
    }
}

/// `IsTileHeld`: a unit on the tile other than a farm, robotic farm, path point, ambient unit or foundation.
fn is_tile_held<H: CitizenRecords + ?Sized>(h: &mut H, tile: crate::ids::TileHandle) -> bool {
    for unit in h.tile_units(tile) {
        let x = h.unit(unit);
        let t = x.unit_type;
        if !ee_data::unit_roles::Role::Farm.is_of(x.set_roles, t as i32, Some(x.category))
            && t != UNIT_TYPE_PATH_POINT
            && x.category != EEUnitCategory::kUnitCategoryAmbient
            && x.complex.is_none_or(|complex| h.unit(complex).foundation == 0)
        {
            return true;
        }
    }
    false
}

fn is_water(terrain: TerrainType) -> bool {
    terrain == TerrainType::DEEP_WATER || terrain == TerrainType::SHALLOW_WATER
}

/// `FindGatherPoint`: where the citizen gathers or builds at a footprint: the free tile nearest it (a farm's own
/// tiles when farming, the corners when needed, not on a wall piece of the type being built), else the footprint's
/// corner; z from the map.
pub fn find_gather_point(
    r: &mut impl CitizenRecords,
    u: UnitHandle,
    x: u32,
    y: u32,
    size_x: i32,
    size_y: i32,
) -> [f32; 3] {
    let s = r.unit(u);
    let farm = if s.goal_kind == Some(EEUnitGoalKind::kGoalGather) && s.goal_state.is_some() {
        r.active_resource(s.goal_state)
    } else {
        None
    };
    let f = farm.map(|farm| r.unit(farm));
    let mut tiles: Vec<CzTile> = Vec::new();
    match f {
        Some(f) if f.unit_type == UNIT_TYPE_FARM => {
            let mut fx = f.tile_x;
            while fx < f.tile_size.wrapping_add(f.tile_x) {
                let mut fy = f.tile_y;
                while fy < f.tile_size.wrapping_add(f.tile_y) {
                    tiles.push([fx, fy]);
                    fy += 1;
                }
                fx += 1;
            }
        }
        _ => r.square_ring(x as i32, y as i32, size_x, size_y, &mut tiles),
    }
    let origin = [x as i32, y as i32];
    filter_tiles(r, &mut tiles, false);
    let center = r.tile(origin[0], origin[1]);
    let water = center.is_some_and(|center| is_water(r.tile_terrain(center)));
    // A fishing boat still has an Explore goal while checking a newly
    // revealed school. The shore-building fallback would reject every water tile.
    let scouting_boat =
        s.category == EEUnitCategory::kUnitCategoryNavalCitizen && s.goal_kind == Some(EEUnitGoalKind::kGoalExplore);
    if s.goal_state.is_some()
        && s.goal_kind != Some(EEUnitGoalKind::kGoalGather)
        && !scouting_boat
        && (water || tiles.is_empty())
    {
        r.ring_corners(0, origin[0], origin[1], size_x, size_y, &mut tiles);
        filter_tiles(r, &mut tiles, water);
    }
    nearest_point(r, &s, origin, &mut tiles)
}

fn filter_tiles(r: &mut impl CitizenRecords, tiles: &mut Vec<CzTile>, avoid_water: bool) {
    tiles.retain(|t| {
        let Some(tile) = r.tile(t[0], t[1]).filter(|&tile| !is_tile_held(r, tile)) else {
            return false;
        };
        let terrain = r.tile_terrain(tile);
        terrain != TerrainType::CLIFF && !(avoid_water && is_water(terrain))
    });
}

fn nearest_point(h: &mut impl CitizenRecords, s: &EeUnitsCzUnit, [x, y]: CzTile, tiles: &mut Vec<CzTile>) -> [f32; 3] {
    if s.goal_kind == Some(EEUnitGoalKind::kGoalBuildRepair) && s.goal_state.is_some() {
        if let Some(wall) = h.wall_type(s.goal_state) {
            tiles.retain(|t| {
                let Some(tile) = h.tile(t[0], t[1]) else { return true };
                !h.tile_units(tile).into_iter().any(|unit| h.unit(unit).unit_type == wall)
            });
        }
    }
    let nearest = tiles.iter().min_by_key(|t| {
        let dx = s.tile_x.wrapping_sub(t[0]);
        let dy = s.tile_y.wrapping_sub(t[1]);
        dy.wrapping_mul(dy).wrapping_add(dx.wrapping_mul(dx))
    });
    if let Some(&[tx, ty]) = nearest {
        let tile = h.tile(tx, ty);
        [tx as f32 + 0.5, ty as f32 + 0.5, tile.map_or(0.0, |tile| h.tile_height(tile))]
    } else {
        let tile = h.tile(x, y);
        [x as f32, y as f32, tile.map_or(0.0, |tile| h.tile_height(tile))]
    }
}

/// `HasGatherPoint`: a gather point beside the resource (not just its own corner tile).
pub fn has_gather_point(h: &mut impl CitizenRecords, u: UnitHandle, resource: UnitHandle) -> bool {
    let r = h.unit(resource);
    let location = find_gather_point(h, u, r.tile_x as u32, r.tile_y as u32, r.tile_size, r.tile_size);
    !(ee_base::math::um::floor(location[0]) == r.tile_x && ee_base::math::um::floor(location[1]) == r.tile_y)
}

#[cfg(test)]
#[path = "citizen_tests.rs"]
mod tests;
