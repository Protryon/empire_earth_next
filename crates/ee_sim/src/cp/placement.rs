//! `EECPPlacement` whole (EECPPlacement.cpp, the original build manager's searches): the "unit near" tests, the site
//! tiles, `CanBuildAt`, `FindSite` and every finder, `IsNearAirportEnd`, `HasBuilderFor`, `UnitAdded`, the epoch's
//! classes, `EECPCountOwn` and the Lua verbs' `EECPNextPlaceSearch` with its searches.
//!
//! The computer player owns the town tile, site lists and classes seen. Searches may
//! keep an immutable snapshot while the host visits other parts of the world.
//! Every body is the original's statements in order: the same host calls (their TEST ONLY notes), the same f32
//! operations, `UMFloatToLong` as [`float_to_long`], the shuffles' draws through the C++ generator and the sorts with
//! ties through the C++ `std::sort` ([`sort_by_key`]).

mod near;
mod next_site;
mod sites;

use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::{CenterHandle, ClassId, PlayerHandle, PlayerId, UnitHandle};
use crate::rmap::kinds::MapCharacteristics;
use crate::tech_tree_ids::EETechKind;
use crate::unit_ids::EEUnitCategory;
use ee_data::era::Era;
use ee_data::known;
use ee_data::unit_roles::Role;
use std::collections::BTreeSet;

use ee_base::random::float_to_long;

use super::place_host::{
    distance_squared, shuffle, sort_by_key, within, Block, CandidateAreas, PlaceHost, Rect, SiteAccess, SiteSafety,
    SiteShore, Tile, CP_NO_TILE,
};
use super::resource_center as rc;
use crate::astar::kinds::ContinentCategory;

pub(super) use near::count_living;
use near::{any_within, is_anti_air, of_type};
pub use near::{
    count_own, has_anti_air_near, has_enemy_near, has_gate_near, has_tower_near, has_town_center_near, has_unit_near,
    has_wall_near, is_site_class,
};
use next_site::{next_adjacent_site, next_dock_fish_site, next_ring_site, next_tower_ring_site};
pub use sites::{
    find_airport_site, find_anti_air_site, find_anti_air_site_around, find_anti_air_site_near, find_center_site,
    find_granary_site, find_production_site, find_shore_site, find_space_site, find_tower_site, find_wonder_site,
    home_distance2, nearest_home_first,
};

// the unit types, categories and constants the searches name (ee/EEUnitTypes.h and friends; kept out of the C
// header: their bare names would clash)
pub(crate) mod names {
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
    pub types_seen: BTreeSet<ClassId>,
}

// ---- the epoch's classes (the original civilization manager's)

/// `EECPAntiAirClass`
pub fn anti_air_class(era: Option<Era>) -> ClassId {
    use Era::*;
    match era {
        Some(AtomicWw1 | AtomicWw2 | AtomicModern) => known::unit::B_AA10_GUN_88MM,
        Some(Digital | Nano) => known::unit::B_AA13_MISSILE_TOWER,
        Some(Space) => known::unit::B_AA15_MISSILE_TOWER,
        _ => ClassId::new(0),
    }
}

/// `EECPFishingBoatClass`
pub fn fishing_boat_class(era: Option<Era>) -> ClassId {
    match era {
        Some(era) if era <= Era::Copper => known::unit::S02_FISHING_BOAT_STONE,
        Some(era) if era <= Era::Industrial => known::unit::S04_FISHING_BOAT_BRONZE,
        Some(_) => known::unit::S11_FISHING_BOAT_MODERN,
        None => ClassId::new(0),
    }
}

/// `EECPGateClass`
pub fn gate_class(era: Option<Era>) -> ClassId {
    use Era::*;
    match era {
        Some(Prehistoric | Stone) => ClassId::new(0x2e), // no row of the data: nothing is built
        Some(Copper) => known::unit::B_GATE_COPPER,
        Some(Bronze | Dark) => known::unit::B_GATE_BRONZE,
        Some(Middle | Renaissance) => known::unit::B_GATE_MIDDLE,
        Some(Imperial | Industrial) => known::unit::B_GATE_IMPERIAL,
        Some(AtomicWw1 | AtomicWw2 | AtomicModern) => known::unit::B_GATE_WW1,
        Some(Digital | Nano) => known::unit::B_GATE_DIGITAL,
        Some(Space) => known::unit::B_GATE_SPACE,
        None => ClassId::default(),
    }
}

/// `EECPTowerClass`
pub fn tower_class(era: Option<Era>) -> ClassId {
    use Era::*;
    match era {
        Some(Prehistoric | Stone) => known::unit::B_GUARD_TOWER_PALEO,
        Some(Copper) => known::unit::B_GUARD_TOWER_COPPER,
        Some(Bronze | Dark) => known::unit::B_GUARD_TOWER_BRONZE,
        Some(Middle | Renaissance) => known::unit::B_GUARD_TOWER_MIDDLE,
        Some(Imperial | Industrial) => known::unit::B_GUARD_TOWER_IMPERIAL,
        Some(AtomicWw1 | AtomicWw2 | AtomicModern) => known::unit::B_GUARD_TOWER_WW1,
        Some(Digital | Nano) => known::unit::B_GUARD_TOWER_DIGITAL,
        Some(Space) => known::unit::B_GUARD_TOWER_SPACE,
        None => ClassId::default(),
    }
}

/// `EECPWallClass`
pub fn wall_class(era: Option<Era>) -> ClassId {
    use Era::*;
    match era {
        Some(Prehistoric | Stone) | None => ClassId::new(0),
        Some(Copper) => known::unit::B_WALL_COPPER,
        Some(Bronze | Dark) => known::unit::B_WALL_BRONZE,
        Some(Middle | Renaissance) => known::unit::B_WALL_MIDDLE,
        Some(Imperial | Industrial) => known::unit::B_WALL_IMPERIAL,
        Some(AtomicWw1 | AtomicWw2 | AtomicModern) => known::unit::B_WALL_WW1,
        Some(Digital | Nano) => known::unit::B_WALL_DIGITAL,
        Some(Space) => known::unit::B_WALL_SPACE,
    }
}

// ---- the site tiles

/// `CollectSiteTiles`: the dock tiles (of water) or space dock tiles (of space) on the largest such area next to
/// the town centre's continent, nearest the town first; then the tiles are marked collected.
pub(super) fn collect_site_tiles(
    s: &mut EeCpPlacement,
    center: Tile,
    category: ContinentCategory,
    shore: SiteShore,
    mut ring: impl FnMut(Tile) -> Vec<Tile>,
    terrain_at: impl Fn(Tile) -> Option<TerrainType>,
) {
    if shore == SiteShore::MissingTown {
        return;
    }
    if let SiteShore::Adjacent(extra) = shore {
        let mut tiles =
            std::mem::take(if category == ContinentCategory::Water { &mut s.water_sites } else { &mut s.space_sites });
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
                Some(terrain) if category == ContinentCategory::Water => terrain.is_water(),
                Some(terrain) => terrain == TerrainType::SPACE,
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
        *(if category == ContinentCategory::Water { &mut s.water_sites } else { &mut s.space_sites }) = kept;
    }
    s.site_tiles_collected = true;
}

// ---- CanBuildAt

/// The original's area walk short-circuits on a choke point. Island and
/// planet maps skip choke points and gates, but hills still block the site.
pub(super) fn strict_site(
    flags: MapCharacteristics,
    mut occupied: impl FnMut(crate::astar::cm_queries::CmArea) -> bool,
) -> SiteSafety {
    use crate::astar::cm_queries::CmArea;
    let open = flags.has_any(MapCharacteristics::ISLANDS_OR_PLANETS);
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
pub(super) fn farm_clearance(safety: SiteSafety, farm: bool, forage: impl FnOnce() -> bool) -> SiteSafety {
    if safety != SiteSafety::Blocked && farm && forage() {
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
    class: ClassId,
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
    let site_class = is_site_class(h, class);
    let safety = if site_class {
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
    if count_own(h, known::unit::B_AIRPORT) > 0 {
        result = !is_near_airport_end(h, [x, y], size, 2.0);
    }
    if !result {
        return false;
    }
    if !site_class {
        result = !has_town_center_near(h, [x, y], 3.0);
    }
    if !result {
        return false;
    }
    if !open {
        result = !has_gate_near(h, [x, y], 4.0);
    }
    if result && class != known::unit::B_GRANARY && !h.has_role(Role::Farm, class) && !is_anti_air(class) {
        result = border_open(h, class, t, size);
    }
    result
}

/// CanBuildAt's border: the ring of tiles round the footprint must be walkable for the builders (a fishing boat at a
/// dock, a space transport at the space classes, a citizen elsewhere) but for one run, which the site classes need
/// to be at least 3 tiles long.
fn border_open<H: PlaceHost + ?Sized>(h: &mut H, class: ClassId, t: Tile, size: i32) -> bool {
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
    let stand = if class == known::unit::B_DOCK || class == known::unit::B_NAVY_YARD {
        known::unit::S02_FISHING_BOAT_STONE
    } else if class == known::unit::B_SPACE_DOCK
        || class == known::unit::B_SPACE_TURRET
        || class == known::unit::W_ORBITAL_SPACE_STATION
    {
        known::unit::SP15_SPACE_TRANSPORT
    } else {
        known::unit::CITIZEN
    };
    let site_class = is_site_class(h, class);
    h.border_open(stand, &tiles, site_class)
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
    let gate_size = h.building(known::unit::B_AIRPORT_RUNWAY).size.unwrap_or_default();
    let half = float_to_long(gate_size as f32 * 0.5);
    let mut result = false;
    let range = (half as f32 + distance) * (half as f32 + distance);
    let units = of_type(h, known::unit::B_AIRPORT);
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
    pub(super) fn new(
        tile: Tile,
        class: ClassId,
        shore_site: bool,
        layout: &super::place_host::Layout,
        size: impl FnOnce() -> i32,
    ) -> Self {
        Self { tile, shore_size: (shore_site || class == tower_class(layout.era)).then(size) }
    }

    pub(super) fn accepts(
        &self,
        i: super::place_host::EeCpUnitInfo,
        connected: impl FnOnce(UnitHandle) -> bool,
        shore_at: impl FnOnce(Tile) -> Vec<Tile>,
    ) -> bool {
        let Some(complex) = i.complex else { return false };
        if i.category != EEUnitCategory::kUnitCategoryLandCitizen || i.hit_points <= 0 {
            return false;
        }
        let Some(tile) = i.complex_tile else { return false };
        if connected(complex) {
            return true;
        }
        let Some(size) = self.shore_size else { return false };
        let shore = shore_at(tile);
        let [x, y] = self.tile;
        (x..x + size).any(|a| (y..y + size).any(|b| shore.contains(&[a, b])))
    }
}

/// The classes whose sites [`find_site`] takes from the collected shore tiles.
pub(super) fn uses_collected_sites(class: ClassId) -> bool {
    matches!(
        class,
        known::unit::B_DOCK
            | known::unit::B_NAVY_YARD
            | known::unit::B_SPACE_DOCK
            | known::unit::B_SPACE_TURRET
            | known::unit::W_ORBITAL_SPACE_STATION
    )
}

/// `FindSite`: a building site by the class's kind (wonder, granary, dock, centre, airport, tower, production,
/// anti-air, space) or, for farms, an unbuilt farm foundation.
pub fn find_site<H: PlaceHost + ?Sized>(h: &mut H, s: &EeCpPlacement, class: ClassId, tile: &mut Tile) -> bool {
    let building = h.building(class);
    let Some(class_size) = building.size else { return false };
    let kind = building.kind;
    let mut result = false;
    if kind == Some(EETechKind::kTechKindWonder) {
        let mut size: u32 = 10;
        while size != 0 && !result {
            result = find_wonder_site(h, class, size, tile);
            size -= 2;
        }
        return result;
    }
    match class {
        known::unit::B_GRANARY => find_granary_site(h, tile),
        known::unit::B_DOCK | known::unit::B_NAVY_YARD => find_shore_site(h, s, class, class_size, tile),
        known::unit::B_TEMPLE | known::unit::B_SETTLEMENT | known::unit::B_UNIVERSITY | known::unit::B_HOSPITAL => {
            find_center_site(h, class, tile)
        }
        known::unit::B_AIRPORT => find_airport_site(h, tile),
        known::unit::B_GUARD_TOWER_PALEO
        | known::unit::B_TANK_OBSTACLE
        | known::unit::B_GUARD_TOWER_COPPER
        | known::unit::B_GUARD_TOWER_BRONZE
        | known::unit::B_GUARD_TOWER_MIDDLE
        | known::unit::B_GUARD_TOWER_IMPERIAL
        | known::unit::B_GUARD_TOWER_WW1
        | known::unit::B_GUARD_TOWER_DIGITAL
        | known::unit::B_PRIEST_TOWER
        | known::unit::B_GUARD_TOWER_SPACE => find_tower_site(h, class, class_size, tile),
        known::unit::B_BARRACKS
        | known::unit::B_ARCHERY_RANGE
        | known::unit::B_SIEGE_FACTORY
        | known::unit::B_STABLE
        | known::unit::X_MISSILE_BASE
        | known::unit::B_TANK_FACTORY
        | known::unit::B_CYBER_FACTORY
        | known::unit::B_CYBER_LABORATORY
        | known::unit::CP_MISSILE_BASE => find_production_site(h, class, tile),
        known::unit::B_AA10_GUN_88MM | known::unit::B_AA13_MISSILE_TOWER | known::unit::B_AA15_MISSILE_TOWER => {
            find_anti_air_site(h, tile)
        }
        known::unit::B_SPACE_DOCK | known::unit::B_SPACE_TURRET | known::unit::W_ORBITAL_SPACE_STATION => {
            find_space_site(h, s, class, class_size, tile)
        }
        known::unit::B_FARM | known::unit::B_ROBOTIC_FARM => {
            let mut placements = h.owned_placements().into_iter().filter(|p| p.unit_type == class);
            let Some(at) = placements.find_map(|p| p.foundation) else { return false };
            *tile = at;
            true
        }
        _ => false,
    }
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
    pub class: ClassId,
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
                rc::find_build_site(h, c, class, &mut tile)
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
    /// The town centre's tile, `None` before the player has one.
    pub town: Option<Tile>,
    pub player: PlayerHandle,
    pub rust: EeCpPlacement,
}

/// The tile of a unit's record or of a save, `None` off the map.
pub(crate) fn named_tile([x, y]: Tile) -> Option<Tile> {
    crate::world::unit_fields::EeUnitsRtsUnitFields::tile_from_numbers(x, y)
}

impl EeCpPlacementObj {
    pub fn new(player: PlayerHandle) -> Self {
        Self { town: None, player, rust: EeCpPlacement::default() }
    }

    /// The town for the saves and for what sorts by the distance from it: without one, far from everything.
    pub fn town_or_far(&self) -> Tile {
        self.town.unwrap_or([CP_NO_TILE; 2])
    }

    pub fn reset(&mut self) {
        self.town = None;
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
    pub fn unit_added(&mut self, i: super::place_host::EeCpUnitInfo, terrain: Option<TerrainType>) {
        if i.has_class == 0
            || i.hit_points <= 0
            || matches!(
                i.category,
                EEUnitCategory::kUnitCategoryProjectile
                    | EEUnitCategory::kUnitCategoryBomb
                    | EEUnitCategory::kUnitCategoryMissile
            )
            || i.unit_type == known::unit::PATHPOINT
            || !self.rust.types_seen.insert(i.unit_type)
        {
            return;
        }
        if self.town.is_none()
            && i.land_building == 0
            && !matches!(terrain, Some(TerrainType::DEEP_WATER | TerrainType::SHALLOW_WATER))
        {
            self.town = named_tile(i.tile);
        }
    }
}
