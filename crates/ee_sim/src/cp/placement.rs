//! `EECPPlacement` whole (EECPPlacement.cpp, the original build manager's searches): the "unit near" tests, the site
//! tiles, `CanBuildAt`, `FindSite` and every finder, `IsNearAirportEnd`, `HasBuilderFor`, `UnitAdded`, the epoch's
//! classes, `EECPCountOwn` and the Lua verbs' `EECPNextPlaceSearch` with its searches.
//!
//! The computer player owns the town tile, site lists and classes seen. Searches may
//! keep an immutable snapshot while the host visits other parts of the world.
//! Every body is the original's statements in order: the same host calls (their TEST ONLY notes), the same f32
//! operations, `UMFloatToLong` as [`float_to_long`], the shuffles' draws through the C++ generator and the sorts with
//! ties through the C++ `std::sort` ([`sort_by_key`]).

use crate::ids::PlayerHandle;
use ee_data::era::Era;
use ee_data::known::unit;
use std::collections::BTreeSet;

use ee_base::random::float_to_long;

use super::place_host::{
    distance_squared, shuffle, sort_by_key, within, Block, CandidateAreas, PlaceHost, Rect, SiteAccess, SiteSafety,
    SiteShore, Tile, CP_NO_TILE,
};
use super::resource_center as rc;

// the unit types, categories and constants the searches name (ee/EEUnitTypes.h and friends; kept out of the C
// header: their bare names would clash)
/// cbindgen:ignore
pub(crate) mod names {
    pub(crate) const CP_TYPE_CITIZEN: i32 = ee_data::known::unit::CITIZEN;
    pub(crate) const CP_TYPE_BARRACKS: i32 = ee_data::known::unit::B_BARRACKS;
    pub(crate) const CP_TYPE_TOWN_CENTER: i32 = ee_data::known::unit::B_TOWN_CENTER;
    pub(crate) const CP_TYPE_DOCK: i32 = ee_data::known::unit::B_DOCK;
    pub(crate) const CP_TYPE_HOUSE: i32 = ee_data::known::unit::B_HOUSE;
    pub(crate) const CP_TYPE_TEMPLE: i32 = ee_data::known::unit::B_TEMPLE;
    pub(crate) const CP_TYPE_CAPITOL: i32 = ee_data::known::unit::B_CAPITOL;
    pub(crate) const CP_TYPE_FARM: i32 = ee_data::known::unit::B_FARM;
    pub(crate) const CP_TYPE_SETTLEMENT: i32 = ee_data::known::unit::B_SETTLEMENT;
    pub(crate) const CP_TYPE_GUARD_TOWER_PALEO: i32 = ee_data::known::unit::B_GUARD_TOWER_PALEO;
    pub(crate) const CP_TYPE_GRANARY: i32 = ee_data::known::unit::B_GRANARY;
    pub(crate) const CP_TYPE_ARCHERY_RANGE: i32 = ee_data::known::unit::B_ARCHERY_RANGE;
    pub(crate) const CP_TYPE_FORAGE_BUSH: i32 = ee_data::known::unit::RES_FORAGE_BUSH;
    pub(crate) const CP_TYPE_UNIVERSITY: i32 = ee_data::known::unit::B_UNIVERSITY;
    pub(crate) const CP_TYPE_HOSPITAL: i32 = ee_data::known::unit::B_HOSPITAL;
    pub(crate) const CP_TYPE_SIEGE_FACTORY: i32 = ee_data::known::unit::B_SIEGE_FACTORY;
    pub(crate) const CP_TYPE_STABLE: i32 = ee_data::known::unit::B_STABLE;
    pub(crate) const CP_TYPE_NAVY_YARD: i32 = ee_data::known::unit::B_NAVY_YARD;
    pub(crate) const CP_TYPE_AIRPORT: i32 = ee_data::known::unit::B_AIRPORT;
    pub(crate) const CP_TYPE_MISSILE_BASE: i32 = ee_data::known::unit::X_MISSILE_BASE;
    pub(crate) const CP_TYPE_TANK_FACTORY: i32 = ee_data::known::unit::B_TANK_FACTORY;
    pub(crate) const CP_TYPE_CYBER_FACTORY: i32 = ee_data::known::unit::B_CYBER_FACTORY;
    pub(crate) const CP_TYPE_FISHING_BOAT_BRONZE: i32 = ee_data::known::unit::S04_FISHING_BOAT_BRONZE;
    pub(crate) const CP_TYPE_FISHING_BOAT_MODERN: i32 = ee_data::known::unit::S11_FISHING_BOAT_MODERN;
    pub(crate) const CP_TYPE_FISHING_BOAT_STONE: i32 = ee_data::known::unit::S02_FISHING_BOAT_STONE;
    pub(crate) const CP_TYPE_AA_GUN_88MM: i32 = ee_data::known::unit::B_AA10_GUN_88MM;
    pub(crate) const CP_TYPE_AA_MISSILE_TOWER: i32 = ee_data::known::unit::B_AA13_MISSILE_TOWER;
    pub(crate) const CP_TYPE_PATH_POINT: i32 = ee_data::known::unit::PATHPOINT;
    pub(crate) const CP_TYPE_AIRPORT_RUNWAY: i32 = ee_data::known::unit::B_AIRPORT_RUNWAY;
    pub(crate) const CP_TYPE_TANK_OBSTACLE: i32 = ee_data::known::unit::B_TANK_OBSTACLE;
    pub(crate) const CP_TYPE_GUARD_TOWER_COPPER: i32 = ee_data::known::unit::B_GUARD_TOWER_COPPER;
    pub(crate) const CP_TYPE_GUARD_TOWER_BRONZE: i32 = ee_data::known::unit::B_GUARD_TOWER_BRONZE;
    pub(crate) const CP_TYPE_GUARD_TOWER_MIDDLE: i32 = ee_data::known::unit::B_GUARD_TOWER_MIDDLE;
    pub(crate) const CP_TYPE_GUARD_TOWER_IMPERIAL: i32 = ee_data::known::unit::B_GUARD_TOWER_IMPERIAL;
    pub(crate) const CP_TYPE_GUARD_TOWER_WW1: i32 = ee_data::known::unit::B_GUARD_TOWER_WW1;
    pub(crate) const CP_TYPE_GUARD_TOWER_DIGITAL: i32 = ee_data::known::unit::B_GUARD_TOWER_DIGITAL;
    pub(crate) const CP_TYPE_CYBER_LABORATORY: i32 = ee_data::known::unit::B_CYBER_LABORATORY;
    pub(crate) const CP_TYPE_SPACE_DOCK: i32 = ee_data::known::unit::B_SPACE_DOCK;
    pub(crate) const CP_TYPE_CP_MISSILE_BASE: i32 = ee_data::known::unit::CP_MISSILE_BASE;
    pub(crate) const CP_TYPE_PRIEST_TOWER: i32 = ee_data::known::unit::B_PRIEST_TOWER;
    pub(crate) const CP_TYPE_SPACE_TRANSPORT: i32 = ee_data::known::unit::SP15_SPACE_TRANSPORT;
    pub(crate) const CP_TYPE_GUARD_TOWER_SPACE: i32 = ee_data::known::unit::B_GUARD_TOWER_SPACE;
    pub(crate) const CP_TYPE_AA_SPACE: i32 = ee_data::known::unit::B_AA15_MISSILE_TOWER;
    pub(crate) const CP_TYPE_SPACE_TURRET: i32 = ee_data::known::unit::B_SPACE_TURRET;
    pub(crate) const CP_TYPE_ORBITAL_STATION: i32 = ee_data::known::unit::W_ORBITAL_SPACE_STATION;
    pub(crate) const CP_TYPE_ROBOTIC_FARM: i32 = ee_data::known::unit::B_ROBOTIC_FARM;

    pub(crate) const CP_CATEGORY_LAND_CITIZEN: i32 = 6;
    pub(crate) const CP_CATEGORY_PROJECTILE: i32 = 9;
    pub(crate) const CP_CATEGORY_BOMB: i32 = 0xb;
    pub(crate) const CP_CATEGORY_MISSILE: i32 = 0xc;
    pub(crate) const CP_FAMILY_FISH: i32 = 0x12;
    pub(crate) const CP_RESOURCE_FOOD: i32 = 2;
    pub(crate) const CP_RESOURCE_GOLD: i32 = 5;
    pub(crate) const CP_RESOURCE_IRON: i32 = 6;
    pub(crate) const CP_TERRAIN_DEEP_WATER: i32 = 1;
    pub(crate) const CP_TERRAIN_SHALLOW_WATER: i32 = 10;
    pub(crate) const CP_TERRAIN_SPACE: i32 = 12;
    pub(crate) const CP_MAP_ISLANDS: u32 = 1;
    pub(crate) const CP_MAP_PLANETS: u32 = 4;
    /// `kTechNodeKindWonder`: a tech node of kind 4 builds a wonder
    pub(crate) const CP_NODE_WONDER: i32 = 4;

    /// `kNextDockReach`, `kNextDockSpacing` (tiles)
    pub(crate) const CP_NEXT_DOCK_REACH: i64 = 30;
    pub(crate) const CP_NEXT_DOCK_SPACING: i64 = 12;
    /// FindCenterSite's `kHomeSiteRange` (tiles)
    pub(crate) const CP_HOME_SITE_RANGE: i64 = 20;
}
pub(crate) use names::*;

/// The placement's site lists and classes seen.
#[derive(Clone, Debug, Default)]
pub struct EeCpPlacement {
    /// `CollectSiteTiles(2)`'s tiles, `CollectSiteTiles(4)`'s
    pub water_sites: Vec<Tile>,
    pub space_sites: Vec<Tile>,
    /// `mSiteTilesCollected`
    pub site_tiles_collected: bool,
    /// `UnitAdded`'s classes (not saved)
    pub types_seen: BTreeSet<i32>,
}

// ---- the epoch's classes (the original civilization manager's)

/// `EECPAntiAirClass`
pub fn anti_air_class(era: Option<Era>) -> i32 {
    use Era::*;
    match era {
        Some(AtomicWw1 | AtomicWw2 | AtomicModern) => CP_TYPE_AA_GUN_88MM,
        Some(Digital | Nano) => CP_TYPE_AA_MISSILE_TOWER,
        Some(Space) => CP_TYPE_AA_SPACE,
        _ => 0,
    }
}

/// `EECPFishingBoatClass`
pub fn fishing_boat_class(era: Option<Era>) -> i32 {
    match era {
        Some(era) if era <= Era::Copper => CP_TYPE_FISHING_BOAT_STONE,
        Some(era) if era <= Era::Industrial => CP_TYPE_FISHING_BOAT_BRONZE,
        Some(_) => CP_TYPE_FISHING_BOAT_MODERN,
        None => 0,
    }
}

/// `EECPGateClass`
pub fn gate_class(era: Option<Era>) -> i32 {
    use Era::*;
    match era {
        Some(Prehistoric | Stone) => 0x2e, // no row of the data: nothing is built
        Some(Copper) => unit::B_GATE_COPPER,
        Some(Bronze | Dark) => unit::B_GATE_BRONZE,
        Some(Middle | Renaissance) => unit::B_GATE_MIDDLE,
        Some(Imperial | Industrial) => unit::B_GATE_IMPERIAL,
        Some(AtomicWw1 | AtomicWw2 | AtomicModern) => unit::B_GATE_WW1,
        Some(Digital | Nano) => unit::B_GATE_DIGITAL,
        Some(Space) => unit::B_GATE_SPACE,
        None => 0,
    }
}

/// `EECPTowerClass`
pub fn tower_class(era: Option<Era>) -> i32 {
    use Era::*;
    match era {
        Some(Prehistoric | Stone) => unit::B_GUARD_TOWER_PALEO,
        Some(Copper) => unit::B_GUARD_TOWER_COPPER,
        Some(Bronze | Dark) => unit::B_GUARD_TOWER_BRONZE,
        Some(Middle | Renaissance) => unit::B_GUARD_TOWER_MIDDLE,
        Some(Imperial | Industrial) => unit::B_GUARD_TOWER_IMPERIAL,
        Some(AtomicWw1 | AtomicWw2 | AtomicModern) => unit::B_GUARD_TOWER_WW1,
        Some(Digital | Nano) => unit::B_GUARD_TOWER_DIGITAL,
        Some(Space) => unit::B_GUARD_TOWER_SPACE,
        None => 0,
    }
}

/// `EECPWallClass`
pub fn wall_class(era: Option<Era>) -> i32 {
    use Era::*;
    match era {
        Some(Prehistoric | Stone) | None => 0,
        Some(Copper) => unit::B_WALL_COPPER,
        Some(Bronze | Dark) => unit::B_WALL_BRONZE,
        Some(Middle | Renaissance) => unit::B_WALL_MIDDLE,
        Some(Imperial | Industrial) => unit::B_WALL_IMPERIAL,
        Some(AtomicWw1 | AtomicWw2 | AtomicModern) => unit::B_WALL_WW1,
        Some(Digital | Nano) => unit::B_WALL_DIGITAL,
        Some(Space) => unit::B_WALL_SPACE,
    }
}

/// `EECPIsSiteClass`: the dock, navy yard, space dock and the two space classes are built on a shore or space site.
pub fn is_site_class(class: i32) -> bool {
    class == unit::B_DOCK
        || class == unit::B_NAVY_YARD
        || class == unit::B_SPACE_DOCK
        || class == unit::B_SPACE_TURRET
        || class == unit::W_ORBITAL_SPACE_STATION
}

fn is_anti_air(class: i32) -> bool {
    class == CP_TYPE_AA_GUN_88MM || class == CP_TYPE_AA_MISSILE_TOWER || class == CP_TYPE_AA_SPACE
}

/// `EECPCountOwn`: the player's living units of a class.
pub fn count_own<H: PlaceHost + ?Sized>(h: &mut H, unit_type: i32) -> i32 {
    count_living(&h.owned_placements(), unit_type)
}

pub(super) fn count_living(placements: &[super::place_host::OwnedPlacement], unit_type: i32) -> i32 {
    let mut n = 0;
    for i in placements {
        if i.unit_type == unit_type && i.complex != 0 && i.hit_points > 0 {
            n += 1;
        }
    }
    n
}

// ---- the "unit near" tests

fn any_within<H: PlaceHost + ?Sized>(h: &mut H, units: &[u64], center: Tile, squared: f32) -> bool {
    for &u in units {
        if within(h.unit(u).tile, center, squared) {
            return true;
        }
    }
    false
}

fn of_type<H: PlaceHost + ?Sized>(h: &mut H, unit_type: i32) -> Vec<u64> {
    let mut units = Vec::new();
    let id = h.player_id();
    h.units_of_type(unit_type, id, &mut units);
    units
}

/// `HasUnitNear`: a unit of the type within the squared distance of the tile.
pub fn has_unit_near<H: PlaceHost + ?Sized>(h: &mut H, unit_type: i32, t: Tile, squared: f32) -> bool {
    let units = of_type(h, unit_type);
    any_within(h, &units, t, squared)
}

/// `HasAntiAirNear`: an anti-air building covers the tile (within its range).
pub fn has_anti_air_near<H: PlaceHost + ?Sized>(h: &mut H, t: Tile) -> bool {
    let era = h.layout().era;
    let class = anti_air_class(era);
    let range = h.building(class).range;
    let units = of_type(h, class);
    any_within(h, &units, t, range * range)
}

/// `HasTownCenterNear`: a settlement, town centre or capitol within the distance.
pub fn has_town_center_near<H: PlaceHost + ?Sized>(h: &mut H, t: Tile, distance: f32) -> bool {
    let mut units = of_type(h, CP_TYPE_SETTLEMENT);
    units.extend(of_type(h, CP_TYPE_TOWN_CENTER));
    units.extend(of_type(h, CP_TYPE_CAPITOL));
    any_within(h, &units, t, distance * distance)
}

/// `HasGateNear`: a gate within the radius.
pub fn has_gate_near<H: PlaceHost + ?Sized>(h: &mut H, t: Tile, radius: f32) -> bool {
    let squared = radius * radius;
    let era = h.layout().era;
    let units = of_type(h, gate_class(era));
    any_within(h, &units, t, squared)
}

/// `HasTowerNear`: a tower within the squared distance (the argument is already squared).
pub fn has_tower_near<H: PlaceHost + ?Sized>(h: &mut H, t: Tile, squared: f32) -> bool {
    let era = h.layout().era;
    let units = of_type(h, tower_class(era));
    any_within(h, &units, t, squared)
}

/// `HasWallNear`: a wall within the squared distance.
pub fn has_wall_near<H: PlaceHost + ?Sized>(h: &mut H, t: Tile, squared: f32) -> bool {
    let era = h.layout().era;
    let units = of_type(h, wall_class(era));
    any_within(h, &units, t, squared)
}

/// `HasEnemyNear`: a real threat the player sees or remembers (`EECPNextSiteThreat`).
pub fn has_enemy_near<H: PlaceHost + ?Sized>(h: &mut H, t: Tile) -> bool {
    h.site_safety(t, None, SiteAccess::Unrestricted) == SiteSafety::Blocked
}

// ---- the site tiles

/// `CollectSiteTiles`: the dock tiles (kind 2: water) or space dock tiles (4: space) on the largest such area next to
/// the town centre's continent, nearest the town first; then the tiles are marked collected.
pub(super) fn collect_site_tiles(
    s: &mut EeCpPlacement,
    center: Tile,
    kind: i32,
    shore: SiteShore,
    mut ring: impl FnMut(Tile) -> Vec<Tile>,
    terrain_at: impl Fn(Tile) -> Option<i32>,
) {
    if shore == SiteShore::MissingTown {
        return;
    }
    if let SiteShore::Adjacent(extra) = shore {
        let mut tiles = std::mem::take(if kind == 2 { &mut s.water_sites } else { &mut s.space_sites });
        tiles.extend(extra);
        let region = tiles.clone();
        for t in &region {
            tiles.extend(ring(*t));
        }
        // U2DPoint's operator< (lower y first, then larger x): a total order, so the sort and unique are any sort's
        tiles.sort_by(|a, b| a[1].cmp(&b[1]).then(b[0].cmp(&a[0])));
        tiles.dedup();
        let mut kept = Vec::with_capacity(tiles.len());
        for t in tiles {
            let ok = match terrain_at(t) {
                Some(terrain) if kind == 2 => terrain == CP_TERRAIN_DEEP_WATER || terrain == CP_TERRAIN_SHALLOW_WATER,
                Some(terrain) => terrain == CP_TERRAIN_SPACE,
                None => false,
            };
            if ok {
                kept.push(t);
            }
        }
        if kept.len() > 1 {
            let keys: Vec<_> = kept.iter().map(|&t| distance_squared(center, t)).collect();
            kept = super::place_world::sort_order(&keys).into_iter().map(|i| kept[i as usize]).collect();
        }
        *(if kind == 2 { &mut s.water_sites } else { &mut s.space_sites }) = kept;
    }
    s.site_tiles_collected = true;
}

// ---- CanBuildAt

/// The original's area walk short-circuits on a choke point. Island and
/// planet maps skip choke points and gates, but hills still block the site.
pub(super) fn strict_site(
    flags: u32,
    mut occupied: impl FnMut(crate::astar::cm_queries::CmArea) -> bool,
) -> SiteSafety {
    use crate::astar::cm_queries::CmArea;
    let open = flags & (CP_MAP_ISLANDS | CP_MAP_PLANETS) != 0;
    if (!open && occupied(CmArea::ChokePoint)) || occupied(CmArea::Hill) {
        SiteSafety::Blocked
    } else if open {
        SiteSafety::OpenMap
    } else {
        SiteSafety::Clear
    }
}

/// Only strict farm placement checks for forage. Terrain rejection
/// short-circuits the recorded tile lookup.
pub(super) fn farm_clearance(safety: SiteSafety, class: i32, forage: impl FnOnce() -> bool) -> SiteSafety {
    if safety != SiteSafety::Blocked && matches!(class, CP_TYPE_FARM | CP_TYPE_ROBOTIC_FARM) && forage() {
        SiteSafety::Blocked
    } else {
        safety
    }
}

/// `CanBuildAt`: free ground on the right (or a reachable) continent, no enemies; strictly also no choke point, hill,
/// bush, runway end, town centre, gate near and walkable ground around it but for one run (at least 3 tiles for the
/// site classes, which need a side or corner tile on the continent).
#[allow(clippy::too_many_arguments)]
pub fn can_build_at<H: PlaceHost + ?Sized>(
    h: &mut H,
    continent: u16,
    class: i32,
    t: Tile,
    size: i32,
    margin: bool,
    strict: bool,
    from: Tile,
) -> bool {
    let (x, y) = (t[0], t[1]);
    let (origin, width) = if margin { ([x - 1, y - 1], size + 2) } else { (t, size) };
    let mut result = h.next_open_block(class, width, Block::Square, &mut [origin].iter()).is_some();
    if !result {
        return false;
    }
    let strict_class = strict.then_some(class);
    let safety = if is_site_class(class) {
        // Generate each recorded tile list outside the world borrow. Only
        // disconnected sides warrant the corner record and second pass.
        let sides = h.side_tiles(t, size);
        match h.site_safety(t, strict_class, SiteAccess::Perimeter { tiles: &sides, continent }) {
            SiteSafety::Disconnected => {
                let corners = h.corner_tiles(t, size);
                h.site_safety(t, strict_class, SiteAccess::Perimeter { tiles: &corners, continent })
            }
            safety => safety,
        }
    } else {
        let access = if is_anti_air(class) { SiteAccess::Unrestricted } else { SiteAccess::Land { from, continent } };
        h.site_safety(t, strict_class, access)
    };
    if matches!(safety, SiteSafety::Blocked | SiteSafety::Disconnected) {
        return false;
    }
    if !strict {
        return true;
    }
    let open = safety == SiteSafety::OpenMap;
    if count_own(h, CP_TYPE_AIRPORT) > 0 {
        result = !is_near_airport_end(h, [x, y], size, 2.0);
    }
    if !result {
        return false;
    }
    if !is_site_class(class) {
        result = !has_town_center_near(h, [x, y], 3.0);
    }
    if !result {
        return false;
    }
    if !open {
        result = !has_gate_near(h, [x, y], 4.0);
    }
    if result
        && class != CP_TYPE_GRANARY
        && class != CP_TYPE_FARM
        && class != CP_TYPE_ROBOTIC_FARM
        && !is_anti_air(class)
    {
        result = border_open(h, class, t, size);
    }
    result
}

/// CanBuildAt's border: the ring of tiles round the footprint must be walkable for the builders (a fishing boat at a
/// dock, a space transport at the space classes, a citizen elsewhere) but for one run, which the site classes need
/// to be at least 3 tiles long.
fn border_open<H: PlaceHost + ?Sized>(h: &mut H, class: i32, t: Tile, size: i32) -> bool {
    let mut tiles: Vec<Tile> = Vec::new();
    let mut corner = [t[0] - 1, t[1] - 1];
    tiles.push(corner);
    for _ in 0..size + 1 {
        corner[1] += 1;
        tiles.push(corner);
    }
    for _ in 0..size + 1 {
        corner[0] += 1;
        tiles.push(corner);
    }
    for _ in 0..size + 1 {
        corner[1] -= 1;
        tiles.push(corner);
    }
    for _ in 0..size {
        corner[0] -= 1;
        tiles.push(corner);
    }
    let stand = if class == CP_TYPE_DOCK || class == CP_TYPE_NAVY_YARD {
        CP_TYPE_FISHING_BOAT_STONE
    } else if class == CP_TYPE_SPACE_DOCK || class == CP_TYPE_SPACE_TURRET || class == CP_TYPE_ORBITAL_STATION {
        CP_TYPE_SPACE_TRANSPORT
    } else {
        CP_TYPE_CITIZEN
    };
    h.border_open(stand, &tiles, is_site_class(class))
}

/// Count blocked runs around a closed ring. A run spanning the first
/// corner is still one run, and an entirely blocked ring also counts.
pub(super) fn border_passes(tiles: &[Tile], site: bool, mut walkable: impl FnMut(Tile) -> bool) -> bool {
    let Some((&first, rest)) = tiles.split_first() else { return !site };
    let first_open = walkable(first);
    let mut previous_open = first_open;
    let mut blocked = usize::from(!first_open);
    let mut runs = 0;
    for &tile in rest {
        let open = walkable(tile);
        if !open {
            blocked += 1;
            runs += usize::from(previous_open);
        }
        previous_open = open;
    }
    runs += usize::from(previous_open && !first_open);
    runs <= 1 && (!site || blocked >= 3)
}

/// `IsNearAirportEnd`: a square of `size` at the tile lies within the distance of the far end of an airport's runway.
pub fn is_near_airport_end<H: PlaceHost + ?Sized>(h: &mut H, t: Tile, size: i32, distance: f32) -> bool {
    let center = [t[0] + size / 2, size / 2 + t[1]];
    let mut gate: Tile = [0, 0];
    let gate_size = h.building(CP_TYPE_AIRPORT_RUNWAY).size.unwrap_or_default();
    let half = float_to_long(gate_size as f32 * 0.5);
    let mut result = false;
    let range = (half as f32 + distance) * (half as f32 + distance);
    let units = of_type(h, CP_TYPE_AIRPORT);
    let mut i = 0;
    while i < units.len() && !result {
        let (facing, end) = h.runway_end(units[i]);
        let (mut x, y) = (end[0], end[1]);
        match facing {
            0 => gate = [x + half, y + gate_size],
            1 => gate = [x + half, y],
            2 => {
                x += gate_size;
                gate = [x, y + half];
            }
            3 => gate = [x, y + half],
            _ => {}
        }
        // the original's `> range ? false : true`
        #[allow(clippy::neg_cmp_op_on_partial_ord)]
        let near = !((distance_squared(center, gate) as f32) > range);
        result = near;
        i += 1;
    }
    result
}

/// The footprint is relevant only when a live citizen cannot walk to
/// the site. A shore counts for docks and other site classes, or the
/// current epoch's tower.
pub(super) struct BuilderSite {
    tile: Tile,
    shore_size: Option<i32>,
}

impl BuilderSite {
    pub(super) fn new(tile: Tile, class: i32, layout: &super::place_host::Layout, size: impl FnOnce() -> i32) -> Self {
        Self { tile, shore_size: (is_site_class(class) || class == tower_class(layout.era)).then(size) }
    }

    pub(super) fn accepts(
        &self,
        i: super::place_host::EeCpUnitInfo,
        connected: impl FnOnce(u64) -> bool,
        shore_at: impl FnOnce(Tile) -> Vec<Tile>,
    ) -> bool {
        if i.complex == 0
            || i.category != CP_CATEGORY_LAND_CITIZEN
            || i.hit_points <= 0
            || i.complex_tile[0] == CP_NO_TILE
        {
            return false;
        }
        if connected(i.complex) {
            return true;
        }
        let Some(size) = self.shore_size else { return false };
        let shore = shore_at(i.complex_tile);
        let [x, y] = self.tile;
        (x..x + size).any(|a| (y..y + size).any(|b| shore.contains(&[a, b])))
    }
}

// ---- the finders

/// `FindAirportSite`: room for 4 (else 3) runway pieces facing away from the town centre, rings 5..99 round it,
/// reachable and with no enemies near.
pub fn find_airport_site<H: PlaceHost + ?Sized>(h: &mut H, out: &mut Tile) -> bool {
    let center = h.layout().town();
    if center[0] == CP_NO_TILE || center[1] == CP_NO_TILE {
        return false;
    }
    let size = h.building(CP_TYPE_AIRPORT).size.unwrap_or_default();
    let wall = h.building(CP_TYPE_AIRPORT_RUNWAY).size.unwrap_or_default();
    let mut length = size + wall * 4 + 2;
    for _ in 0..2 {
        let block = Block::Runway { center, length };
        for radius in 5..100 {
            let ring = h.square_ring_tiles(center, radius);
            let mut tiles = ring.iter();
            while let Some(tile) = h.next_open_block(CP_TYPE_AIRPORT, size, block, &mut tiles) {
                if !has_enemy_near(h, tile) {
                    *out = tile;
                    return true;
                }
            }
        }
        length -= wall;
    }
    false
}

/// `FindAntiAirSiteNear`: round a building (its tile and size).
pub fn find_anti_air_site_near<H: PlaceHost + ?Sized>(h: &mut H, unit: u64, out: &mut Tile) -> bool {
    let i = h.unit(unit);
    find_anti_air_site_around(h, i.tile, i.tile_size, out)
}

/// `FindAntiAirSiteAround`: square rings growing out from a tile up to the anti-air range, on the tile's continent.
pub fn find_anti_air_site_around<H: PlaceHost + ?Sized>(h: &mut H, tile: Tile, size: i32, out: &mut Tile) -> bool {
    let continent = h.tile_continent(tile);
    let era = h.layout().era;
    let class = anti_air_class(era);
    let mut result = false;
    let building = h.building(class);
    let range = float_to_long(building.range);
    let (mut x, mut y) = (tile[0], tile[1]);
    let class_size = building.size.unwrap_or_default();
    let mut ring = size;
    let mut tiles: Vec<Tile> = Vec::new();
    let mut i = 0;
    while i < range && !result {
        h.square_block_ring([x, y], ring, &mut tiles);
        ring += 2;
        x -= 1;
        y -= 1;
        for &t in &tiles {
            if result {
                break;
            }
            result = can_build_at(h, continent, class, t, class_size + 1, false, true, tile);
            if result {
                *out = t;
            }
        }
        i += 1;
    }
    result
}

/// `FindAntiAirSite`: by a capitol not yet covered, then by a wonder, then in the biggest clusters of buildings.
pub fn find_anti_air_site<H: PlaceHost + ?Sized>(h: &mut H, out: &mut Tile) -> bool {
    let era = h.layout().era;
    let class = anti_air_class(era);
    let mut result = false;
    let units = of_type(h, CP_TYPE_CAPITOL);
    for &u in &units {
        if result {
            break;
        }
        let t = h.unit(u).tile;
        result = !has_anti_air_near(h, t);
        if result {
            result = find_anti_air_site_near(h, u, out);
        }
    }
    if result {
        return true;
    }
    let wonders = h.wonders();
    for &u in &wonders {
        if result {
            break;
        }
        let t = h.unit(u).tile;
        result = !has_anti_air_near(h, t);
        if result {
            result = find_anti_air_site_near(h, u, out);
        }
    }
    if result {
        return true;
    }
    let radius = float_to_long(h.building(class).range * 0.5);
    let mut clusters: Vec<(Rect, u32)> = Vec::new();
    for i in h.owned_placements() {
        if !i.land_building || i.unit_type == CP_TYPE_AA_GUN_88MM || i.unit_type == CP_TYPE_AA_MISSILE_TOWER || i.wall {
            continue;
        }
        if let Some(c) = clusters.iter_mut().find(|c| c.0.contains(i.tile)) {
            c.1 += 1;
        } else {
            let mut bounds = Rect::point(i.tile);
            bounds.grow(radius, true);
            clusters.push((bounds, 1));
        }
    }
    // EECPBMClusterGreater: the bigger first
    sort_by_key(h, &mut clusters, |c| -(c.1 as i64));
    for c in &clusters {
        if result {
            break;
        }
        let t = [c.0.left + radius, c.0.top + radius];
        result = !has_anti_air_near(h, t);
        if result {
            result = find_anti_air_site_around(h, t, 1, out);
        }
    }
    result
}

/// `EECPBMHomeDistance2`: a centre's squared tile distance from the town centre (1 << 40 with none or no unit).
pub fn home_distance2<H: PlaceHost + ?Sized>(h: &mut H, center: u64) -> i64 {
    let main = h.center_unit(center);
    let mut unit = h.resolve(main);
    if unit == 0 {
        let units = h.center_units(center);
        unit = match units.first() {
            Some(&id) => h.resolve(id),
            None => 0,
        };
    }
    let town = h.layout().town();
    if unit == 0 || town[0] == CP_NO_TILE {
        return 1 << 40;
    }
    let t = h.unit(unit).tile;
    let dx = t[0].wrapping_sub(town[0]) as i64;
    let dy = t[1].wrapping_sub(town[1]) as i64;
    dx * dx + dy * dy
}

/// `EECPBMNearestHomeFirst`: the centres by their distance from the town centre (stable; none: unchanged).
pub fn nearest_home_first<H: PlaceHost + ?Sized>(h: &mut H, centers: &mut Vec<u64>) {
    if h.layout().town()[0] == CP_NO_TILE {
        return;
    }
    let mut order: Vec<(i64, usize)> = Vec::with_capacity(centers.len());
    for (i, &c) in centers.iter().enumerate() {
        order.push((home_distance2(h, c), i));
    }
    order.sort();
    *centers = order.iter().map(|&(_, i)| centers[i]).collect();
}

/// `EECPBMCenterLess`'s count: the centre's units standing in an area effect of the kind for the player.
fn center_effect_count<H: PlaceHost + ?Sized>(h: &mut H, center: u64, kind: i32, player: u32) -> u32 {
    let mut n = 0;
    for id in h.center_units(center) {
        let u = h.resolve(id);
        if h.has_area_effect(kind, super::place_host::AreaSite::Unit(u), player) {
            n += 1;
        }
    }
    n
}

/// `FindCenterSite`: a settlement at an unclaimed centre, else a temple, university or hospital at a claimed one
/// (those within `kHomeSiteRange` of the town centre first, then the rest, each by fewer units in matching area
/// effects and nearest first among equals).
pub fn find_center_site<H: PlaceHost + ?Sized>(h: &mut H, class: i32, out: &mut Tile) -> bool {
    let mut tile: Tile = [0, 0];
    let mut result = false;
    let all = h.centers();
    if class == CP_TYPE_SETTLEMENT {
        let mut centers = Vec::new();
        for &c in &all {
            if c != 0 {
                let main = h.center_unit(c);
                if h.resolve(main) == 0 {
                    centers.push(c);
                }
            }
        }
        for &c in &centers {
            if result {
                break;
            }
            result = rc::find_build_site(h, c, CP_TYPE_SETTLEMENT, &mut tile);
            if result {
                *out = tile;
            }
        }
        return result;
    }
    let resource = match class {
        CP_TYPE_TEMPLE => 3,
        CP_TYPE_UNIVERSITY => 4,
        CP_TYPE_HOSPITAL => 1,
        _ => 0,
    };
    let mut centers = Vec::new();
    for &c in &all {
        if c != 0 {
            let main = h.center_unit(c);
            if h.resolve(main) != 0 {
                centers.push(c);
            }
        }
    }
    if centers.is_empty() {
        return false;
    }
    nearest_home_first(h, &mut centers);
    let mut near = Vec::new();
    let mut far = Vec::new();
    for &c in &centers {
        if home_distance2(h, c) <= CP_HOME_SITE_RANGE * CP_HOME_SITE_RANGE {
            near.push(c);
        } else {
            far.push(c);
        }
    }
    let player = h.player_id();
    let keyed = |h: &mut H, list: Vec<u64>| {
        let mut k: Vec<(u32, u64)> =
            list.into_iter().map(|c| (center_effect_count(h, c, resource, player), c)).collect();
        k.sort_by_key(|&(n, _)| n);
        k.into_iter().map(|(_, c)| c).collect::<Vec<u64>>()
    };
    let mut ordered = keyed(h, near);
    ordered.extend(keyed(h, far));
    for &c in &ordered {
        if result {
            break;
        }
        result = rc::find_build_site(h, c, class, &mut tile);
        if result {
            *out = tile;
        }
    }
    result
}

/// `FindGranarySite`: just beyond a centre's drop-off distance with room for farms round it (with the claim range,
/// only round the centres within it, nearest home first, and only sites within it).
pub fn find_granary_site<H: PlaceHost + ?Sized>(h: &mut H, out: &mut Tile) -> bool {
    let mut result = false;
    let mut center: Tile = [0, 0];
    let layout = h.layout();
    let radius = layout.drop_off_distance;
    let size = h.building(CP_TYPE_GRANARY).size.unwrap_or_default();
    let claim = h.claim_range_on() && layout.town()[0] != CP_NO_TILE;
    let mut centers = Vec::new();
    for c in h.centers() {
        if !claim || {
            let d = home_distance2(h, c);
            let range = h.claim_range() as i64;
            d <= range * h.claim_range() as i64
        } {
            centers.push(c);
        }
    }
    if claim {
        nearest_home_first(h, &mut centers);
    }
    for &c in &centers {
        if result {
            break;
        }
        rc::get_center(h, c, &mut center);
        let continent = h.tile_continent(center);
        let mut r = radius + 1;
        while r < radius + 0x1e && !result {
            let tiles = h.square_ring_tiles(center, r);
            for &t in &tiles {
                if result {
                    break;
                }
                result = can_build_at(h, continent, CP_TYPE_FARM, t, size * 3, false, true, center);
                if !result {
                    continue;
                }
                let site = [t[0] + size, t[1] + size];
                if claim {
                    let town = h.layout().town();
                    let (dx, dy) = (site[0] - town[0], site[1] - town[1]);
                    let range = h.claim_range();
                    if dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) > range.wrapping_mul(h.claim_range()) {
                        result = false;
                        continue;
                    }
                }
                result = can_build_at(h, continent, CP_TYPE_GRANARY, site, size, false, true, center);
                if result {
                    *out = site;
                }
            }
            r += 1;
        }
    }
    result
}

/// `FindProductionSite`: at the active centres, nearest the town centre first.
pub fn find_production_site<H: PlaceHost + ?Sized>(h: &mut H, class: i32, out: &mut Tile) -> bool {
    let mut centers = Vec::new();
    for c in h.centers() {
        if c != 0 && h.center_active(c) {
            centers.push(c);
        }
    }
    nearest_home_first(h, &mut centers);
    for &c in &centers {
        if rc::find_build_site(h, c, class, out) {
            return true;
        }
    }
    false
}

/// `FindShoreSite`: a dock or navy yard among the water site tiles away from existing ones, with a builder.
pub fn find_shore_site<H: PlaceHost + ?Sized>(
    h: &mut H,
    s: &EeCpPlacement,
    class: i32,
    size: i32,
    out: &mut Tile,
) -> bool {
    let town = h.layout().town();
    let continent = h.tile_continent(town);
    let mut result = false;
    let sites = s.water_sites.clone();
    if sites.is_empty() {
        return false;
    }
    let mut units = of_type(h, CP_TYPE_DOCK);
    units.extend(of_type(h, CP_TYPE_NAVY_YARD));
    let mut i = 0;
    while i < sites.len() && !result {
        let site = sites[i];
        i += 1;
        if any_within(h, &units, site, 75.0) {
            continue;
        }
        result = can_build_at(h, continent, class, site, size, false, true, town);
        if result && h.has_builder_for(site, class) {
            *out = site;
        } else {
            result = false;
        }
    }
    result
}

/// `FindSpaceSite`: a space dock, turret or station site among space tiles away from units of its class, with a
/// builder (the turret: the town continents' shore tiles on planet maps, else the town continent's shore near own
/// units; the dock keeps 75 from its kind and asks `EEIsSpaceDockSiteOpen`, its tile moved by -1, -1).
pub fn find_space_site<H: PlaceHost + ?Sized>(
    h: &mut H,
    s: &EeCpPlacement,
    class: i32,
    size: i32,
    out: &mut Tile,
) -> bool {
    let mut result = false;
    if s.space_sites.is_empty() {
        return false;
    }
    let layout = h.layout();
    let town = layout.town();
    let mut sites: Vec<Tile> = Vec::new();
    if class == CP_TYPE_SPACE_TURRET {
        if layout.map_flags.is_some_and(|f| f & CP_MAP_PLANETS == CP_MAP_PLANETS) {
            let mut towns = CandidateAreas::new(town);
            while let Some((center, mut tiles)) = h.next_town_shore(&mut towns) {
                sort_by_key(h, &mut tiles, |t| distance_squared(center, *t));
                sites.extend(tiles);
            }
        } else {
            let mut tiles = h.shore_at(town);
            sort_by_key(h, &mut tiles, |t| distance_squared(town, *t));
            let mut own = Vec::new();
            for i in h.owned_placements() {
                if i.unit_type != CP_TYPE_SPACE_TURRET {
                    own.push(i.tile);
                }
            }
            for &center in &tiles {
                // (the original sorted the own tiles by their distance and took the first: the smallest distance)
                if let Some(nearest) = own.iter().map(|&t| distance_squared(center, t)).min() {
                    if (nearest as u32) < 25 {
                        sites.push(center);
                    }
                }
            }
        }
    } else {
        sites = s.space_sites.clone();
    }
    if sites.is_empty() {
        return false;
    }
    let continent = h.tile_continent(town);
    let distance = if class == CP_TYPE_SPACE_DOCK {
        75.0
    } else {
        let range = h.building(class).range;
        range * range
    };
    let units = of_type(h, class);
    let mut i = 0;
    while i < sites.len() && !result {
        let site = sites[i];
        i += 1;
        if any_within(h, &units, site, distance) {
            continue;
        }
        result = (class == CP_TYPE_SPACE_DOCK || can_build_at(h, continent, class, site, size, false, true, town))
            && h.has_builder_for(site, class);
        if !result {
            continue;
        }
        *out = site;
        if class == CP_TYPE_SPACE_DOCK {
            out[0] -= 1;
            out[1] -= 1;
        }
    }
    result
}

fn near_tower_or_priest<H: PlaceHost + ?Sized>(h: &mut H, class: i32, t: Tile, range: f32) -> bool {
    if class == CP_TYPE_PRIEST_TOWER {
        has_unit_near(h, CP_TYPE_PRIEST_TOWER, t, range)
    } else {
        has_tower_near(h, t, range)
    }
}

/// `FindTowerSite`: along the town continents' shores on island maps, then at a resource centre (the worked ones
/// first, nearest the town centre first), then near an open gate, then at a choke point near a town not yet guarded
/// by that class.
pub fn find_tower_site<H: PlaceHost + ?Sized>(h: &mut H, class: i32, size: i32, out: &mut Tile) -> bool {
    let layout = h.layout();
    let flags = layout.map_flags;
    let building = h.building(class);
    let class_exists = building.size.is_some();
    let gate_type = gate_class(layout.era);
    let player = h.player_id();
    let mut result = false;
    let town = layout.town();
    if town[0] == CP_NO_TILE || town[1] == CP_NO_TILE {
        return false;
    }
    let radius = building.range * 1.5;
    let range = radius * radius;
    if flags.is_some_and(|f| f & CP_MAP_ISLANDS == CP_MAP_ISLANDS) {
        let mut towns = CandidateAreas::new(town);
        while !result {
            let Some((hull, mut tiles)) = h.next_town_shore(&mut towns) else { break };
            sort_by_key(h, &mut tiles, |t| distance_squared(hull, *t));
            let mut i = 0;
            while i < tiles.len() && !result {
                let center = tiles[i];
                i += 1;
                if near_tower_or_priest(h, class, center, range) {
                    continue;
                }
                let mut ring_r = 1;
                while ring_r <= 2 && !result {
                    let ring = h.square_ring_tiles(center, ring_r);
                    if class_exists {
                        if let Some(tile) = h.next_open_block(class, size, Block::Walkable, &mut ring.iter()) {
                            *out = tile;
                            result = true;
                        }
                    }
                    ring_r += 1;
                }
            }
        }
    }
    if !result {
        let mut order: Vec<(i64, usize)> = Vec::new();
        let centers = h.centers();
        for (i, &c) in centers.iter().enumerate() {
            if c == 0 {
                continue;
            }
            let main = h.center_unit(c);
            let unit = h.resolve(main);
            if unit == 0 {
                continue;
            }
            let t = h.unit(unit).tile;
            let dx = t[0].wrapping_sub(town[0]) as i64;
            let dy = t[1].wrapping_sub(town[1]) as i64;
            let active = h.center_active(c);
            order.push(((if active { 0 } else { 1i64 << 40 }) + dx * dx + dy * dy, i));
        }
        order.sort();
        let mut site: Tile = [0, 0];
        let mut j = 0;
        while j < order.len() && !result {
            let c = centers[order[j].1];
            j += 1;
            result = rc::find_build_site(h, c, class, &mut site);
            if result {
                *out = site;
            }
        }
    }
    if !result {
        let mut gates = Vec::new();
        h.units_of_type(gate_type, player, &mut gates);
        let mut open = Vec::with_capacity(gates.len());
        for g in gates {
            let complex = h.unit(g).complex;
            let c = h.unit(complex);
            if c.previous_part == 0 && c.next_part != 0 {
                open.push(g);
            }
        }
        let mut keyed: Vec<(u64, Tile)> = Vec::with_capacity(open.len());
        for g in open {
            let t = h.unit(g).tile;
            keyed.push((g, t));
        }
        sort_by_key(h, &mut keyed, |e| distance_squared(town, e.1));
        let mut radius_tiles: Vec<Tile> = Vec::new();
        for &(_, gt) in &keyed {
            if result {
                break;
            }
            if near_tower_or_priest(h, class, gt, range) {
                continue;
            }
            h.tiles_in_radius(gt, 5, true, &mut radius_tiles);
            let mut kept = Vec::with_capacity(radius_tiles.len());
            for t in std::mem::take(&mut radius_tiles) {
                let drop =
                    has_gate_near(h, t, 2.0) || has_wall_near(h, t, 4.0) || near_tower_or_priest(h, class, t, range);
                if !drop {
                    kept.push(t);
                }
            }
            radius_tiles = kept;
            shuffle(h, &mut radius_tiles);
            if let Some(tile) = h.next_open_block(class, size, Block::Square, &mut radius_tiles.iter()) {
                *out = tile;
                result = true;
            }
        }
    }
    if !result {
        let mut units = Vec::new();
        let mut chokes = CandidateAreas::new(town);
        while let Some(mut ring) = h.next_open_choke(&mut chokes, class, &mut units) {
            sort_by_key(h, &mut ring, |t| distance_squared(town, *t));
            if let Some(tile) = h.next_open_block(class, size, Block::Square, &mut ring.iter()) {
                *out = tile;
                return true;
            }
        }
    }
    result
}

/// `FindWonderSite`: a site with a margin of `size` in rings round the town centre (every ring is listed, as the
/// original's loop did after a find).
pub fn find_wonder_site<H: PlaceHost + ?Sized>(h: &mut H, class: i32, size: u32, out: &mut Tile) -> bool {
    let class_size = h.building(class).size.unwrap_or_default();
    let mut result = false;
    let center = h.layout().town();
    if center[0] == CP_NO_TILE || center[1] == CP_NO_TILE {
        return false;
    }
    let continent = h.tile_continent(center);
    for r in 1..200 {
        let tiles = h.square_ring_tiles(center, r);
        if tiles.is_empty() {
            break;
        }
        let mut i = 0;
        while i < tiles.len() && !result {
            let t = tiles[i];
            i += 1;
            result = can_build_at(h, continent, class, t, class_size.wrapping_add(size as i32), false, true, center);
            if result {
                *out = [t[0] + (size >> 1) as i32, (size >> 1) as i32 + t[1]];
            }
        }
    }
    result
}

/// The classes whose sites [`find_site`] takes from the collected shore tiles.
pub(super) fn uses_collected_sites(class: i32) -> bool {
    matches!(
        class,
        CP_TYPE_DOCK | CP_TYPE_NAVY_YARD | CP_TYPE_SPACE_DOCK | CP_TYPE_SPACE_TURRET | CP_TYPE_ORBITAL_STATION
    )
}

/// `FindSite`: a building site by the class's kind (wonder, granary, dock, centre, airport, tower, production,
/// anti-air, space) or, for farms, an unbuilt farm foundation.
pub fn find_site<H: PlaceHost + ?Sized>(h: &mut H, s: &EeCpPlacement, class: i32, tile: &mut Tile) -> bool {
    let building = h.building(class);
    let Some(class_size) = building.size else { return false };
    let kind = building.kind;
    let mut result = false;
    if kind == Some(CP_NODE_WONDER) {
        let mut size: u32 = 10;
        while size != 0 && !result {
            result = find_wonder_site(h, class, size, tile);
            size -= 2;
        }
        return result;
    }
    match class {
        CP_TYPE_GRANARY => find_granary_site(h, tile),
        CP_TYPE_DOCK | CP_TYPE_NAVY_YARD => find_shore_site(h, s, class, class_size, tile),
        CP_TYPE_TEMPLE | CP_TYPE_SETTLEMENT | CP_TYPE_UNIVERSITY | CP_TYPE_HOSPITAL => find_center_site(h, class, tile),
        CP_TYPE_AIRPORT => find_airport_site(h, tile),
        CP_TYPE_GUARD_TOWER_PALEO
        | CP_TYPE_TANK_OBSTACLE
        | CP_TYPE_GUARD_TOWER_COPPER
        | CP_TYPE_GUARD_TOWER_BRONZE
        | CP_TYPE_GUARD_TOWER_MIDDLE
        | CP_TYPE_GUARD_TOWER_IMPERIAL
        | CP_TYPE_GUARD_TOWER_WW1
        | CP_TYPE_GUARD_TOWER_DIGITAL
        | CP_TYPE_PRIEST_TOWER
        | CP_TYPE_GUARD_TOWER_SPACE => find_tower_site(h, class, class_size, tile),
        CP_TYPE_BARRACKS
        | CP_TYPE_ARCHERY_RANGE
        | CP_TYPE_SIEGE_FACTORY
        | CP_TYPE_STABLE
        | CP_TYPE_MISSILE_BASE
        | CP_TYPE_TANK_FACTORY
        | CP_TYPE_CYBER_FACTORY
        | CP_TYPE_CYBER_LABORATORY
        | CP_TYPE_CP_MISSILE_BASE => find_production_site(h, class, tile),
        CP_TYPE_AA_GUN_88MM | CP_TYPE_AA_MISSILE_TOWER | CP_TYPE_AA_SPACE => find_anti_air_site(h, tile),
        CP_TYPE_SPACE_DOCK | CP_TYPE_SPACE_TURRET | CP_TYPE_ORBITAL_STATION => {
            find_space_site(h, s, class, class_size, tile)
        }
        CP_TYPE_FARM | CP_TYPE_ROBOTIC_FARM => {
            let mut placements = h.owned_placements().into_iter().filter(|p| p.unit_type == class);
            let Some(at) = placements.find_map(|p| p.foundation) else { return false };
            *tile = at;
            true
        }
        _ => false,
    }
}

// ---- the Lua verbs' searches (EECPNextPlaceSearch)

/// `EECPNextRingSite`: the first tile in the rings `first..=last` round a tile where the class can be built.
fn next_ring_site<H: PlaceHost + ?Sized>(
    h: &mut H,
    request: SiteRequest<'_>,
    area: &SearchArea,
    out: &mut Tile,
) -> bool {
    let SiteRequest { class, at, first, last, .. } = request;
    let (size, continent) = (area.size, area.continent);
    for ring in first..=last {
        if ring == 0 {
            if can_build_at(h, continent, class, at, size, true, true, at) {
                *out = at;
                return true;
            }
            continue;
        }
        let tiles = h.square_ring_tiles(at, ring);
        for &t in &tiles {
            if can_build_at(h, continent, class, t, size, true, true, at) {
                *out = t;
                return true;
            }
        }
    }
    false
}

/// `EECPNextTowerRingSite`: a tower's tile in the rings with none of the player's towers within its range.
fn next_tower_ring_site<H: PlaceHost + ?Sized>(
    h: &mut H,
    request: SiteRequest<'_>,
    area: &SearchArea,
    out: &mut Tile,
) -> bool {
    let SiteRequest { class, at, first, last, .. } = request;
    let (size, continent, spacing) = (area.size, area.continent, area.range);
    for ring in first..=last {
        let tiles = h.square_ring_tiles(at, ring);
        for &t in &tiles {
            if !has_tower_near(h, t, spacing * spacing) && can_build_at(h, continent, class, t, size, true, true, at) {
                *out = t;
                return true;
            }
        }
    }
    false
}

/// `EECPNextGap`: the tiles between a building of `size` at a tile (its corner) and a unit's footprint (0: touching).
fn next_gap(t: Tile, size: i32, unit: Tile, unit_size: i32) -> i32 {
    let unit_size = if unit_size > 0 { unit_size } else { 1 };
    let dx = (unit[0] - (t[0] + size)).max(t[0] - (unit[0] + unit_size)).max(0);
    let dy = (unit[1] - (t[1] + size)).max(t[1] - (unit[1] + unit_size)).max(0);
    dx.max(dy)
}

/// `EECPNextAdjacentSite`: of the tiles in the rings `1..=last` round a tile where the class can be built, the one
/// nearest the resource units (the tile itself when none), then nearest the town centre, then the first in the
/// rings' order.
fn next_adjacent_site<H: PlaceHost + ?Sized>(
    h: &mut H,
    request: SiteRequest<'_>,
    area: &SearchArea,
    out: &mut Tile,
    out_gap: &mut i32,
) -> bool {
    let SiteRequest { class, at, last, .. } = request;
    let size = area.size.max(1);
    let (town, continent, units) = (area.town, area.continent, &area.adjacent);
    let (x, y) = (at[0], at[1]);
    let mut found = false;
    let mut best_gap = 0;
    let mut best_home: i64 = 0;
    for ring in 1..=last {
        let tiles = h.square_ring_tiles([x - size / 2, y - size / 2], ring);
        for &t in &tiles {
            let mut gap = 1000;
            if units.is_empty() {
                let dx = (x - (t[0] + size - 1)).max(t[0] - x).max(0);
                let dy = (y - (t[1] + size - 1)).max(t[1] - y).max(0);
                gap = dx.max(dy);
            }
            for &(ut, us) in units {
                gap = gap.min(next_gap(t, size, ut, us));
            }
            if found && gap > best_gap {
                continue;
            }
            let dx = (t[0] - town[0]) as i64;
            let dy = (t[1] - town[1]) as i64;
            let home = dx * dx + dy * dy;
            if found && gap == best_gap && home >= best_home {
                continue;
            }
            if !can_build_at(h, continent, class, t, size, true, true, at) {
                continue;
            }
            found = true;
            best_gap = gap;
            best_home = home;
            *out = t;
            *out_gap = gap;
        }
        if found && best_gap <= 1 && ring >= best_gap + 2 {
            break;
        }
    }
    found
}

/// `EECPNextDockFishSite`: the dock's tile by the nearest fish within `kNextDockReach` of the town centre with none of
/// the player's docks within `kNextDockSpacing` of it; the fish's tile out.
fn next_dock_fish_site<H: PlaceHost + ?Sized>(h: &mut H, out: &mut Tile, fish: &mut Tile) -> bool {
    let town = h.layout().town();
    if town[0] == CP_NO_TILE {
        return false;
    }
    let Some(super::place_host::DockInputs { nature, docks, size }) = h.dock_inputs(CP_TYPE_DOCK) else {
        return false;
    };
    let size = size.max(1);
    let continent = h.tile_continent(town);
    let mut best: Option<Tile> = None;
    let mut best_d2: i64 = 0;
    for f in nature {
        let i = h.unit(f);
        if i.family != CP_FAMILY_FISH
            || i.resource_type != CP_RESOURCE_FOOD
            || i.resource_amount <= 0
            || i.has_tile == 0
        {
            continue;
        }
        let ft = i.tile;
        let dx = (ft[0] - town[0]) as i64;
        let dy = (ft[1] - town[1]) as i64;
        let d2 = dx * dx + dy * dy;
        if d2 > CP_NEXT_DOCK_REACH * CP_NEXT_DOCK_REACH || (best.is_some() && d2 >= best_d2) {
            continue;
        }
        let served = docks.iter().any(|d| {
            let (x, y) = ((d[0] - ft[0]) as i64, (d[1] - ft[1]) as i64);
            x * x + y * y <= CP_NEXT_DOCK_SPACING * CP_NEXT_DOCK_SPACING
        });
        if served {
            continue;
        }
        let mut shore = false;
        let mut ring = 1;
        while ring <= 6 && !shore {
            let tiles = h.square_ring_tiles(ft, ring);
            let mut k = 0;
            while k < tiles.len() && !shore {
                shore = can_build_at(h, continent, CP_TYPE_DOCK, tiles[k], size, false, true, town);
                k += 1;
            }
            ring += 1;
        }
        if shore {
            best = Some(ft);
            best_d2 = d2;
        }
    }
    let Some(ft) = best else {
        return false;
    };
    let mut found = false;
    let mut best_home: i64 = 0;
    let mut ring = 1;
    while ring <= 6 && !found {
        let tiles = h.square_ring_tiles(ft, ring);
        for &t in &tiles {
            if !can_build_at(h, continent, CP_TYPE_DOCK, t, size, false, true, town) {
                continue;
            }
            let dx = (t[0] - town[0]) as i64;
            let dy = (t[1] - town[1]) as i64;
            if !found || dx * dx + dy * dy < best_home {
                found = true;
                best_home = dx * dx + dy * dy;
                *out = t;
            }
        }
        ring += 1;
    }
    *fish = ft;
    found
}

/// Building-site rules supported by the Lua `ai.place` binding.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlacementMode {
    Ring,
    Tower,
    Adjacent,
    Centre,
    Classic,
    Dock,
}

impl PlacementMode {
    pub fn from_name(mode: &[u8]) -> Option<Self> {
        Some(match mode {
            b"ring" => Self::Ring,
            b"tower" => Self::Tower,
            b"adjacent" => Self::Adjacent,
            b"centre" => Self::Centre,
            b"classic" => Self::Classic,
            b"dock" => Self::Dock,
            _ => return None,
        })
    }

    /// `kNextPlaceRing` through `kNextPlaceDock` from EECPNext.h are recorded in placement traces.
    pub(crate) fn capture_id(self) -> i64 {
        match self {
            Self::Ring => 0,
            Self::Tower => 1,
            Self::Adjacent => 2,
            Self::Centre => 3,
            Self::Classic => 4,
            Self::Dock => 5,
        }
    }

    /// Lua charges the three fixed-range searches for thirty rings regardless of the requested limit.
    pub(crate) fn charged_rings(self, last: i32) -> i64 {
        match self {
            Self::Centre | Self::Classic | Self::Dock => 30,
            Self::Ring | Self::Tower | Self::Adjacent => i64::from(last),
        }
    }
}

/// What `EECPNextPlaceSearch` returns: found, x, y, gap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeCpPlaceResult {
    pub found: u8,
    pub x: i32,
    pub y: i32,
    pub gap: i32,
}

#[derive(Clone, Copy)]
pub(crate) struct SiteRequest<'a> {
    pub class: i32,
    pub mode: PlacementMode,
    pub at: Tile,
    pub first: i32,
    pub last: i32,
    pub units: &'a [i32],
    pub site: i32,
}

/// Fixed inputs for a search. Keep every valid footprint in request order,
/// including repeated IDs. Terrain occupancy is still evaluated per site.
#[derive(Default)]
pub(crate) struct SearchArea {
    pub size: i32,
    pub range: f32,
    pub continent: u16,
    pub town: Tile,
    pub adjacent: Vec<(Tile, i32)>,
}

impl EeCpPlaceResult {
    pub(crate) const MISSING: Self = Self { found: 0, x: -1, y: -1, gap: -1 };
}

/// `EECPNextPlaceSearch`: a building site by one of the verbs' rules (ring, tower, adjacent, centre, classic, dock).
pub(crate) fn next_place_search<H: PlaceHost + ?Sized>(
    h: &mut H,
    s: &EeCpPlacement,
    request: SiteRequest<'_>,
    area: &SearchArea,
) -> EeCpPlaceResult {
    let mut r = EeCpPlaceResult::MISSING;
    let SiteRequest { class, mode, site, .. } = request;
    let mut tile: Tile = [0, 0];
    let found = match mode {
        PlacementMode::Ring => next_ring_site(h, request, area, &mut tile),
        PlacementMode::Tower => next_tower_ring_site(h, request, area, &mut tile),
        PlacementMode::Adjacent => next_adjacent_site(h, request, area, &mut tile, &mut r.gap),
        PlacementMode::Centre => {
            let centers = h.centers();
            if site < 0 || site as usize >= centers.len() {
                false
            } else {
                let c = centers[site as usize];
                c != 0 && rc::find_build_site(h, c, class, &mut tile)
            }
        }
        PlacementMode::Classic => find_site(h, s, class, &mut tile),
        PlacementMode::Dock => {
            let mut fish: Tile = [-1, -1];
            let found = next_dock_fish_site(h, &mut tile, &mut fish);
            r.gap = if fish[0] >= 0 { fish[0].wrapping_mul(65536).wrapping_add(fish[1]) } else { -1 };
            found
        }
    };
    if !found || (tile[0] == 0 && tile[1] == 0) {
        return r;
    }
    r.found = 1;
    r.x = tile[0];
    r.y = tile[1];
    r
}

/// TEST ONLY (PLCE): the data's digest: the water sites' count and FNV-1a 64 (low, high words), the space sites' the
/// same, whether the tiles were collected, the classes seen's count.
pub fn placement_digest(p: &EeCpPlacement) -> [u32; 8] {
    let mut out = [0u32; 8];
    for (k, list) in [&p.water_sites, &p.space_sites].into_iter().enumerate() {
        let mut h: u64 = 0xcbf29ce484222325;
        for t in list {
            for w in [t[0] as u32, t[1] as u32] {
                for b in w.to_le_bytes() {
                    h = (h ^ b as u64).wrapping_mul(0x100000001b3);
                }
            }
        }
        out[k * 3] = list.len() as u32;
        out[k * 3 + 1] = h as u32;
        out[k * 3 + 2] = (h >> 32) as u32;
    }
    out[6] = p.site_tiles_collected as u32;
    out[7] = p.types_seen.len() as u32;
    out
}

/// Player-owned placement. Only shared with readers through immutable snapshots.
#[derive(Clone, Debug)]
pub struct EeCpPlacementObj {
    pub town: Tile,
    pub player: PlayerHandle,
    pub rust: EeCpPlacement,
}

impl EeCpPlacementObj {
    pub fn new(player: PlayerHandle) -> Self {
        Self { town: [CP_NO_TILE; 2], player, rust: EeCpPlacement::default() }
    }

    pub fn town_tile(&self) -> Tile {
        self.town
    }

    pub fn reset(&mut self) {
        self.town = [CP_NO_TILE; 2];
        self.rust.types_seen.clear();
    }

    /// A failed shore lookup does not clear a previous collection flag.
    /// Rebuilding the site lists must leave the seen classes intact.
    pub fn restore_sites(&mut self, sites: EeCpPlacement) {
        self.rust.water_sites = sites.water_sites;
        self.rust.space_sites = sites.space_sites;
        self.rust.site_tiles_collected |= sites.site_tiles_collected;
    }

    /// Record the first live unit of each class. A transport starting at
    /// sea counts as seen but cannot establish the town before landing.
    pub fn unit_added(&mut self, i: super::place_host::EeCpUnitInfo, terrain: Option<i32>) {
        if i.has_class == 0
            || i.hit_points <= 0
            || matches!(i.category, CP_CATEGORY_PROJECTILE | CP_CATEGORY_BOMB | CP_CATEGORY_MISSILE)
            || i.unit_type == CP_TYPE_PATH_POINT
            || !self.rust.types_seen.insert(i.unit_type)
        {
            return;
        }
        if self.town == [CP_NO_TILE; 2]
            && i.land_building == 0
            && !matches!(terrain, Some(CP_TERRAIN_DEEP_WATER | CP_TERRAIN_SHALLOW_WATER))
        {
            self.town = i.tile;
        }
    }
}
