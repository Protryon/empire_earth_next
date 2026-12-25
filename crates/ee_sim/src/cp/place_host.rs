//! Placement searches and resource centers share [`PlaceHost`]. The game implementation in
//! `place_game` queries the simulation directly. Tests provide a fake world.
//!
//! Tile lists use the pure math in `units::uu_tiles`. During simulation capture the game instead
//! calls the corresponding `units::uu_ffi` entry points to preserve the UUTL records.
//! Searches with tied keys use [`PlaceHost::sort_order`] to reproduce the original unstable MSVC
//! sort permutation, since it determines which equally scored candidate is chosen.

use super::place_capture::PlacementCall;
use crate::game_ids::ResourceType;
use crate::ids::FamilyId;
use crate::ids::TechnologyId;
use crate::ids::{AreaHandle, CenterHandle, ClassId, PlayerHandle, PlayerId, UnitHandle};
use crate::rmap::kinds::MapCharacteristics;
use crate::tech_tree_ids::EETechKind;
use crate::unit_ids::EEUnitCategory;
use crate::units::uu_tiles;
use crate::units::uu_tiles::TileFootprint;
use ee_data::unit_roles::Role;

/// A tile (x, y): the C++'s `U2DPoint<long>` / `EETileCoordinate`.
pub type Tile = [i32; 2];

#[test]
fn coverage_walks_the_footprint_in_column_order_and_stops_at_the_first_match() {
    let mut calls = Vec::new();
    assert!(effect_in_square([2, 4], 2, |x, y| {
        calls.push([x, y]);
        x == 3
    }));
    assert_eq!(calls, [[2, 4], [2, 5], [3, 4]]);
}

/// Check an existing unit's tile or every tile under a proposed class.
#[derive(Clone, Copy)]
pub enum AreaSite {
    Unit(Option<UnitHandle>),
    Footprint(ClassId, Tile),
}

pub(super) fn effect_in_square([x, y]: Tile, size: i32, mut covered: impl FnMut(i32, i32) -> bool) -> bool {
    (x..x + size).any(|i| (y..y + size).any(|j| covered(i, j)))
}

/// "No tile" (`mTownCenterTile`'s none, a unit off the map).
pub(crate) const CP_NO_TILE: i32 = crate::world::unit_fields::EeUnitsRtsUnitFields::OFF_MAP;

/// Unit and class data needed by pure placement scans.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnedPlacement {
    pub unit_type: ClassId,
    pub tile: Tile,
    pub hit_points: i32,
    pub complex: Option<UnitHandle>,
    pub foundation: Option<Tile>,
    pub land_building: bool,
    pub wall: bool,
}

/// One unit's members the searches read (`UNIT_INFO`; a null unit reads as `Default`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCpUnitInfo {
    /// `tile_x`, `tile_y`
    pub tile: [i32; 2],
    /// `unit_id`
    pub id: u32,
    /// `mUnitClass->mUnitType`, `GetTileSize()`, `category`, `family`, `technology`
    pub unit_type: ClassId,
    pub tile_size: i32,
    pub category: EEUnitCategory,
    pub family: FamilyId,
    pub technology: Option<TechnologyId>,
    /// `hit_points`, `resource_amount`, `resource_type`
    pub hit_points: i32,
    pub resource_amount: i32,
    pub resource_type: ResourceType,
    /// `complex_unit` and, when there is one, its `tile_x`, `tile_y`, `hit_points`, `is_built`, `facing`,
    /// `previous_part`, `next_part`
    pub complex: Option<UnitHandle>,
    /// `None` off the map
    pub complex_tile: Option<Tile>,
    pub complex_hit_points: i32,
    pub complex_built: u8,
    /// `is_valid`, `tile != NULL`, `GetTileNode() != NULL`, `mUnitClass->IsLandBuilding()`, `is_wall`, `IsDropSite()`
    pub valid: u8,
    pub has_tile: u8,
    pub has_tile_node: u8,
    pub land_building: u8,
    pub wall: u8,
    pub drop_site: u8,
    pub has_class: u8,
    pub facing: u32,
    pub previous_part: Option<UnitHandle>,
    pub next_part: Option<UnitHandle>,
    /// `player` (the owner's `EEPlayer*`)
    pub player: Option<PlayerHandle>,
}

/// Only construction falls back to the target land mass when the
/// starting tile has no continent. Other callers still query connectivity.
#[derive(Clone, Copy)]
pub enum CitizenTarget {
    Site { tile: Tile, land_mass: u16 },
    Tile(Tile),
    Unit(UnitHandle),
}

/// Preflight checks for an ordered list of building footprints.
#[derive(Clone, Copy)]
pub enum Block {
    Square,
    Walkable,
    Runway { center: Tile, length: i32 },
}

impl Block {
    pub(super) fn footprint(
        self,
        tile: Tile,
        size: i32,
        walkable: impl FnOnce() -> bool,
        facing: impl FnOnce(Tile) -> Option<i32>,
    ) -> Option<(Tile, [i32; 2])> {
        match self {
            Self::Square => Some((tile, [size; 2])),
            Self::Walkable => walkable().then_some((tile, [size; 2])),
            Self::Runway { center, length } => {
                let [x, y] = tile;
                let offset = -2 - size;
                match facing(center)? {
                    0 => Some(([x - 1, y - 1], [size + 2, length])),
                    1 => Some(([x - 1, y - offset - length - 1], [size + 2, length])),
                    2 => Some(([x - 1, y - 1], [length, size + 2])),
                    3 => Some(([x - offset - length - 1, y - 1], [length, size + 2])),
                    _ => None,
                }
            }
        }
    }
}

/// Check reachability before initializing threat memory. Anti-air and
/// direct threat queries need no land connection.
#[derive(Clone, Copy)]
pub enum SiteAccess<'a> {
    Unrestricted,
    Land { from: Tile, continent: u16 },
    Perimeter { tiles: &'a [Tile], continent: u16 },
}

/// Without a town continent, retry on the next placement search.
/// A disconnected shore completes the search without changing stored sites.
#[derive(Debug, PartialEq, Eq)]
pub enum SiteShore {
    MissingTown,
    Disconnected,
    Adjacent(Vec<Tile>),
}

/// A unit-rectangle filter of `EEGetUnitsInRectangle` (with the computer player and the rectangle).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RectFilter {
    /// `EECPRCLiveBuildingInRectangle`: the player's living houses
    LiveHouse = 1,
    /// `EECPRCBuildingInRectangle`: the player's living, unfinished houses
    UnfinishedHouse = 2,
}

/// A rectangle (`U2DRectangle<long>`): left, top, right, bottom, inclusive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    /// `Set(point)`
    pub fn point(t: Tile) -> Rect {
        Rect { left: t[0], top: t[1], right: t[0], bottom: t[1] }
    }
    /// `Contains(point)`: edges included
    pub fn contains(&self, t: Tile) -> bool {
        t[0] >= self.left && t[0] <= self.right && t[1] >= self.top && t[1] <= self.bottom
    }
    /// `Extend(point)`
    pub fn extend(&mut self, t: Tile) {
        self.left = self.left.min(t[0]);
        self.right = self.right.max(t[0]);
        self.top = self.top.min(t[1]);
        self.bottom = self.bottom.max(t[1]);
    }
    /// `Grow(margin, clamp)`: the edges move out, the left and top clamped at 0
    pub fn grow(&mut self, margin: i32, clamp: bool) {
        self.left = self.left.wrapping_sub(margin);
        self.top = self.top.wrapping_sub(margin);
        self.right = self.right.wrapping_add(margin);
        self.bottom = self.bottom.wrapping_add(margin);
        if clamp {
            self.left = self.left.max(0);
            self.top = self.top.max(0);
        }
    }
    /// `GetCenter`
    pub fn center(&self) -> Tile {
        [self.right.wrapping_sub(self.left) / 2 + self.left, self.bottom.wrapping_sub(self.top) / 2 + self.top]
    }
}

/// `U2DPoint<long>::DistanceToSquared` (and `EETileDistanceLess::DistanceSquared`): the C++ `long` sum of squares.
pub fn distance_squared(a: Tile, b: Tile) -> i64 {
    let dx = a[0].wrapping_sub(b[0]);
    let dy = a[1].wrapping_sub(b[1]);
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as i64
}

/// `EECPUnitWithinDistance`: `(float)tile.DistanceToSquared(center) <= squared`.
pub fn within(tile: Tile, center: Tile, squared: f32) -> bool {
    (distance_squared(tile, center) as f32) <= squared
}

/// `U2DPoint<long>::DistanceTo` (the exe's: the squares summed as float, `sqrt`, truncated).
pub fn distance_to(a: Tile, b: Tile) -> i32 {
    let dy = a[1].wrapping_sub(b[1]);
    let dx = a[0].wrapping_sub(b[0]);
    let (dx, dy) = (dx.wrapping_mul(dx), dy.wrapping_mul(dy));
    ((dx as f32) + (dy as f32)).sqrt() as i32
}

/// `EEGetSquareBlockRing(1, x, y, size, tiles, false)`: the square's sides (per row its left and right tile, per
/// column its top and bottom one), then its four corners (`EEGetBlockRing` with every corner kept).
pub fn square_block_ring_all(x: i32, y: i32, size: i32) -> Vec<Tile> {
    let mut out = Vec::new();
    let bottom = size.wrapping_add(y);
    let mut ty = y;
    while ty < bottom {
        out.push([x - 1, ty]);
        out.push([size + x, ty]);
        ty += 1;
    }
    let right = size.wrapping_add(x);
    let mut tx = x;
    while tx < right {
        out.push([tx, y - 1]);
        out.push([tx, bottom]);
        tx += 1;
    }
    corners_all(x, y, size, &mut out);
    out
}

/// `EEGetCornerTiles(1, x, y, size, tiles)`: the square's four corners.
pub fn corner_tiles_all(x: i32, y: i32, size: i32) -> Vec<Tile> {
    let mut out = Vec::with_capacity(4);
    corners_all(x, y, size, &mut out);
    out
}

/// The four corners of a square (`EEGetRingCorners`' order with every corner kept).
fn corners_all(x: i32, y: i32, size: i32, out: &mut Vec<Tile>) {
    let bottom = y.wrapping_add(size);
    let right = x.wrapping_add(size);
    out.push([x - 1, y - 1]);
    out.push([x - 1, bottom]);
    out.push([right, y - 1]);
    out.push([right, bottom]);
}

/// Dock searches can call into placement and terrain code while evaluating
/// each fish. Retain handles in player-list order and only the docks' tiles.
pub struct DockInputs {
    pub nature: Vec<UnitHandle>,
    pub docks: Vec<Tile>,
    pub size: i32,
}

pub(super) fn existing_docks(class: ClassId, placements: Vec<OwnedPlacement>) -> Vec<Tile> {
    placements.into_iter().filter(|p| p.unit_type == class && p.hit_points > 0).map(|p| p.tile).collect()
}

/// The terminal part is reached by following the wall's links, irrespective
/// of the initial airport's own location and facing.
pub(super) fn runway(airport: UnitHandle, mut unit: impl FnMut(Option<UnitHandle>) -> EeCpUnitInfo) -> (u32, Tile) {
    let wall = unit(Some(airport)).complex;
    let info = unit(wall);
    let mut last = info.next_part;
    loop {
        let part = unit(last);
        if part.next_part.is_none() {
            return (info.facing, part.tile);
        }
        last = part.next_part;
    }
}

/// Strict placement on islands and planets skips gate proximity checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteSafety {
    /// Only a failed side connection permits a second pass over corners.
    Disconnected,
    Blocked,
    Clear,
    OpenMap,
}

/// One observation of the town and rules for a placement phase. A player
/// may have an epoch before its placement object is installed.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub has_gaia: bool,
    pub era: Option<ee_data::era::Era>,
    pub drop_off_distance: i32,
    pub tower_spacing: f32,
    /// The town centre's tile, `None` before the player has one.
    pub town: Option<Tile>,
    pub map_flags: Option<MapCharacteristics>,
}

impl Layout {
    /// The town for what sorts by the distance from it: without one, far from everything.
    pub fn town_or_far(self) -> Tile {
        self.town.unwrap_or([CP_NO_TILE; 2])
    }
}

/// A missing class has no footprint. A valid zero-sized class is distinct.
#[derive(Clone, Copy, Debug)]
pub struct Building {
    pub size: Option<i32>,
    pub range: f32,
    pub kind: Option<EETechKind>,
}

/// Snapshot the order once, but read tiles only up to the next placement
/// attempt. That attempt may change the map before we visit another area.
pub struct CandidateAreas<T> {
    town: Tile,
    remaining: Option<std::vec::IntoIter<T>>,
}

impl<T> CandidateAreas<T> {
    pub fn new(town: Tile) -> Self {
        Self { town, remaining: None }
    }

    pub fn exhausted(&self) -> bool {
        self.remaining.as_ref().is_some_and(|areas| areas.as_slice().is_empty())
    }

    pub fn next_open<R>(
        &mut self,
        ordered: impl FnOnce(Tile) -> Vec<T>,
        inspect: impl FnMut(T) -> Option<R>,
    ) -> Option<R> {
        self.remaining.get_or_insert_with(|| ordered(self.town).into_iter()).find_map(inspect)
    }
}

#[test]
fn placement_skips_closed_areas_and_resumes_at_the_first_unexamined_one() {
    let mut areas = CandidateAreas::new([3, 4]);
    let mut visited = Vec::new();
    let chosen = areas.next_open(
        |town| {
            assert_eq!(town, [3, 4]);
            vec![5, 4, 1]
        },
        |id| {
            visited.push(id);
            (id == 4).then_some(id)
        },
    );
    assert_eq!(chosen, Some(4));
    assert_eq!(visited, [5, 4]);
    assert!(!areas.exhausted());
    let last = areas.next_open(
        |_| panic!("already ordered"),
        |id| {
            visited.push(id);
            Some(id)
        },
    );
    assert_eq!(last, Some(1));
    assert_eq!(visited, [5, 4, 1]);
    assert!(areas.exhausted());
}

/// The placement's and centres' world. Units, players, towns, continents, choke points and resource centres are
/// handles (0: none).
pub trait PlaceHost {
    // ---- the computer player
    fn player_id(&mut self) -> PlayerId;
    /// the player's `EEPlayer*`
    fn player_handle(&mut self) -> PlayerHandle;
    fn layout(&mut self) -> Layout;
    fn building(&mut self, class: ClassId) -> Building;
    fn has_role(&mut self, role: Role, class: ClassId) -> bool {
        role.is_given(class, None)
    }
    /// Own wonders, in player-list order.
    fn wonders(&mut self) -> Vec<UnitHandle>;
    /// `EECPClaimRangeOn(player)`, `EECPClaimRange(player)`
    fn claim_range_on(&mut self) -> bool;
    fn claim_range(&mut self) -> i32;
    /// Player-list order for scans that never run callbacks between units.
    fn owned_placements(&mut self) -> Vec<OwnedPlacement>;
    /// `EEGetPlayerUnitsOfType(type, player id, units)` on `units` as it is
    fn units_of_type(&mut self, unit_type: ClassId, player: PlayerId, units: &mut Vec<UnitHandle>);
    fn dock_inputs(&mut self, class: ClassId) -> Option<DockInputs>;
    fn runway_end(&mut self, airport: UnitHandle) -> (u32, Tile) {
        runway(airport, |handle| self.unit(handle))
    }
    /// Town continents ordered by distance from the starting tile.
    fn next_town_shore(&mut self, towns: &mut CandidateAreas<(Option<AreaHandle>, Tile)>) -> Option<(Tile, Vec<Tile>)>;
    /// `mResourceCenters`
    fn centers(&mut self) -> Vec<CenterHandle>;

    // ---- a resource centre (`EECPResourceCenter*`)
    /// `units`' saved ids, `unit`'s, `is_active`
    fn center_units(&mut self, center: CenterHandle) -> Vec<u32>;
    fn center_unit(&mut self, center: CenterHandle) -> u32;
    fn center_active(&mut self, center: CenterHandle) -> bool;
    /// `units` reordered (the same ids)
    fn center_set_order(&mut self, center: CenterHandle, ids: &[u32]);
    /// Borrows the live resource centre identified by `center` from the host's owned lists.
    fn with_center_mut(&mut self, _center: CenterHandle, _f: &mut dyn FnMut(&mut crate::cp::lists::CpCenter)) {
        panic!("PlaceHost::with_center_mut not implemented");
    }

    // ---- units and classes
    /// the unit registered under a handle id (`EEUnitHandle::Get`)
    fn resolve(&mut self, id: u32) -> Option<UnitHandle>;
    /// No unit reads as the default record.
    fn unit(&mut self, unit: impl Into<Option<UnitHandle>>) -> EeCpUnitInfo;
    /// Compare the drop site against the centre's stored unit ids.
    fn within_drop_distance(&mut self, site: UnitHandle, ids: &[u32], area: f32) -> bool;
    /// No placement callbacks can intervene during this footprint scan.
    fn border_open(&mut self, builder: ClassId, tiles: &[Tile], site: bool) -> bool;

    // ---- the map
    /// Resolve all members and candidate tiles under the same map borrow.
    fn center_tile(&mut self, center: CenterHandle) -> Option<Tile>;

    // ---- the continent manager
    fn shore_at(&mut self, t: Tile) -> Vec<Tile>;
    fn citizen_connected(&mut self, from: Tile, target: CitizenTarget) -> bool;
    /// `GetContinent(tile, kAIPathLandMass)`
    fn tile_continent(&mut self, t: Tile) -> u16;
    /// Check the space dock footprint first, then living citizens and their path areas.
    fn has_builder_for(&mut self, tile: Tile, class: ClassId) -> bool;
    /// Nearby choke handles in search order. Building checks can re-enter
    /// gameplay, so resolve the matching tiles again on each iteration.
    fn next_open_choke(
        &mut self,
        chokes: &mut CandidateAreas<Option<AreaHandle>>,
        class: ClassId,
        units: &mut Vec<UnitHandle>,
    ) -> Option<Vec<Tile>>;

    // ---- the rest of the world
    /// Stop at the first open block so that threats are evaluated before
    /// recording placement checks for any later candidate.
    fn next_open_block(
        &mut self,
        class: ClassId,
        size: i32,
        block: Block,
        tiles: &mut std::slice::Iter<'_, Tile>,
    ) -> Option<Tile>;
    /// A strict class also checks terrain and the farm's forage restriction.
    fn site_safety(&mut self, t: Tile, strict_class: Option<ClassId>, access: SiteAccess<'_>) -> SiteSafety;
    /// `gPhysics->GetRandom(0, max)`
    fn random(&mut self, max: i32) -> i32;
    /// the order `std::sort` puts elements with these keys in (comparator: key less)
    fn sort_order(&mut self, keys: &[i64]) -> Vec<usize>;

    // ---- the area effects
    /// `gAEManager.HasAreaEffect(kind, x, y, player)`
    fn has_area_effect(&mut self, kind: i32, site: AreaSite, player: PlayerId) -> bool;
    /// Recount morale. With a resource anchor, also collect the house search inputs.
    fn housing(&mut self, main: UnitHandle, anchor: Option<Option<UnitHandle>>) -> super::resource_center::Housing;
    /// the class upgrade's `area_effect_templates[0..4]`, a template's `radius`
    fn effect_radii(&mut self, class: ClassId) -> [Option<f32>; 4];

    // ---- the tile lists (`units::uu_tiles`)
    /// `EEGetSquareRingTiles(x, y, radius, tiles)`
    // ---- the centres' forwarders (cp::lists): the unit references and handles, the PLCE scopes (TEST ONLY; the
    // defaults: no game, no record)
    /// `unit->Reference()`
    fn unit_reference(&mut self, _unit: UnitHandle) {}
    /// `EEUnitHandleID(unit)` (the unit's id: what a handle to it holds)
    fn unit_handle(&mut self, unit: UnitHandle) -> u32 {
        self.unit(unit).id
    }
    /// Open a placement scope and record the optional first unit argument (0xfffffffe if missing).
    fn scope_open(&mut self, _call: PlacementCall, _unit: Option<UnitHandle>) -> u64 {
        0
    }
    /// whether the scope records
    fn scope_on(&mut self, _scope: u64) -> bool {
        false
    }
    fn scope_word(&mut self, _scope: u64, _word: u32) {}
    fn scope_close(&mut self, _scope: u64) {}

    fn square_ring_tiles(&mut self, t: Tile, radius: i32) -> Vec<Tile> {
        uu_tiles::square_ring_tiles(t, radius)
    }
    /// `EEGetSquareBlockRing(1, x, y, size, tiles, false)`: `tiles` replaced (its TEST ONLY note records what it held)
    fn square_block_ring(&mut self, t: Tile, size: i32, tiles: &mut Vec<Tile>) {
        *tiles = square_block_ring_all(t[0], t[1], size);
    }
    /// `EEGetSquareRing(x, y, w, h, tiles)`
    fn square_ring(&mut self, t: Tile, w: i32, h: i32) -> Vec<Tile> {
        uu_tiles::square_ring(TileFootprint::rectangle(t, [w, h]))
    }
    /// `EEGetSideTiles(x, y, size, tiles)`
    fn side_tiles(&mut self, t: Tile, size: i32) -> Vec<Tile> {
        uu_tiles::square_ring(TileFootprint::square(t, size))
    }
    /// `EEGetCornerTiles(1, x, y, size, tiles)`
    fn corner_tiles(&mut self, t: Tile, size: i32) -> Vec<Tile> {
        corner_tiles_all(t[0], t[1], size)
    }
    /// `EEGetTilesInRadius(x, y, radius, inclusive, tiles)`: appended
    fn tiles_in_radius(&mut self, t: Tile, radius: u32, inclusive: bool, tiles: &mut Vec<Tile>) {
        uu_tiles::tiles_in_radius(t, radius, inclusive, tiles)
    }
}

/// `EEAIRandomShuffle` (Dinkum 2.33's `random_shuffle`): the same draws and swaps.
pub fn shuffle<H: PlaceHost + ?Sized, T>(h: &mut H, items: &mut [T]) {
    if items.is_empty() {
        return;
    }
    for (count, at) in (2i32..).zip(1..items.len()) {
        let max = (count - 1).max(0);
        let j = h.random(max) as usize;
        items.swap(at, j);
    }
}

/// `std::sort` of `items` by a key (comparator: key less), through the host's C++ sort.
pub fn sort_by_key<H: PlaceHost + ?Sized, T: Clone>(h: &mut H, items: &mut Vec<T>, key: impl Fn(&T) -> i64) {
    if items.len() < 2 {
        return;
    }
    let keys: Vec<i64> = items.iter().map(&key).collect();
    let order = h.sort_order(&keys);
    let sorted: Vec<T> = order.iter().map(|&i| items[i].clone()).collect();
    *items = sorted;
}
