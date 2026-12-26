//! The placement's unit tests over a fake world ([`Fake`]: land tiles, units, one continent, the threats and area
//! effects a test sets), shared with `resource_center_tests`.

use crate::game_ids::TerrainType;
use crate::ids::{AreaHandle, CenterHandle, ClassId, PlayerHandle, PlayerId, UnitHandle};
use crate::rmap::kinds::MapCharacteristics;
use crate::tech_consts::EEAreaEffectKind;
use crate::unit_ids::EEUnitCategory;
use ee_data::known;
use ee_data::unit_roles::Role;
use std::collections::BTreeSet;

use super::place_host::{
    corner_tiles_all, distance_squared, distance_to, existing_docks, shuffle, square_block_ring_all, within, Block,
    Building, CandidateAreas, CitizenTarget, DockInputs, EeCpUnitInfo, Layout, OwnedPlacement, PlaceHost, Rect,
    SiteAccess, SiteSafety, SiteShore, Tile, CP_NO_TILE,
};
use super::placement::*;
use crate::astar::kinds::ContinentCategory;

/// The era of an epoch of the game's own.
pub(crate) fn era(epoch: i32) -> Option<ee_data::era::Era> {
    ee_data::era::Eras::default().at(epoch)
}

pub(crate) const SIZE: i32 = 40;
pub(crate) const WATER: TerrainType = TerrainType::DEEP_WATER;

/// A fake world: a `SIZE` square map (terrain 0, land, unless set), units (handle = index + 1, id = handle + 100),
/// one land continent (id 1) and water continent 2, the centres (handle = 0x1000 + index).
pub(crate) struct Fake {
    pub terrain: Vec<TerrainType>,
    pub units: Vec<EeCpUnitInfo>,
    pub own: Vec<UnitHandle>,
    pub town: Option<Tile>,
    pub epoch: i32,
    pub threats: BTreeSet<Tile>,
    pub corner_queries: usize,
    pub effects: Vec<(EEAreaEffectKind, Tile)>,
    pub centers: Vec<(Vec<u32>, u32, bool)>,
    pub draws: Vec<i32>,
    pub random_value: i32,
    pub ranges: Vec<(ClassId, f32)>,
    pub morale: Option<(i32, i32, f32)>,
    pub class_size: i32,
    /// the events tests' world: the record, the players (human, population), the teams with enough wonders,
    /// and the cheats on
    pub rec: Box<super::fields::EeCpFields>,
    pub players: Vec<(bool, i32)>,
    pub wonder_teams: Vec<bool>,
    pub cheats: crate::ai::switches::AiCheats,
}

impl Default for Fake {
    fn default() -> Fake {
        Fake {
            terrain: vec![TerrainType::LAND; (SIZE * SIZE) as usize],
            units: Vec::new(),
            own: Vec::new(),
            town: None,
            epoch: 1,
            threats: BTreeSet::new(),
            corner_queries: 0,
            effects: Vec::new(),
            centers: Vec::new(),
            draws: Vec::new(),
            random_value: 0,
            ranges: Vec::new(),
            morale: None,
            class_size: 2,
            rec: Box::default(),
            players: Vec::new(),
            wonder_teams: Vec::new(),
            cheats: crate::ai::switches::AiCheats::NONE,
        }
    }
}

impl Fake {
    fn tile_terrain(&self, t: Tile) -> Option<TerrainType> {
        Fake::on_map(t).then(|| self.terrain[(t[1] * SIZE + t[0]) as usize])
    }
    pub fn set(&mut self, t: Tile, terrain: TerrainType) {
        self.terrain[(t[1] * SIZE + t[0]) as usize] = terrain;
    }
    fn on_map(t: Tile) -> bool {
        t[0] >= 0 && t[1] >= 0 && t[0] < SIZE && t[1] < SIZE
    }
    /// A unit of the player (or not): its handle.
    pub fn add(&mut self, unit_type: ClassId, t: Tile, own: bool) -> UnitHandle {
        let handle = UnitHandle::fixture(self.units.len() + 1);
        self.units.push(EeCpUnitInfo {
            tile: t,
            id: handle.raw() as u32 + 100,
            unit_type,
            tile_size: 1,
            hit_points: 10,
            resource_amount: 100,
            complex: Some(handle),
            complex_tile: Some(t),
            complex_hit_points: 10,
            valid: 1,
            has_tile: 1,
            has_tile_node: 1,
            has_class: 1,
            ..Default::default()
        });
        if own {
            self.own.push(handle);
        }
        handle
    }
    /// The record of a unit, to change it.
    pub fn record(&mut self, unit: UnitHandle) -> &mut EeCpUnitInfo {
        &mut self.units[unit.fixture_tag() - 1]
    }
    fn unit_continent(&mut self, unit: impl Into<Option<UnitHandle>>) -> u16 {
        let t = self.unit(unit).tile;
        self.tile_continent(t)
    }
    fn occupied(&self, t: Tile) -> bool {
        self.units.iter().any(|u| u.tile == t && u.valid != 0)
    }
}

impl PlaceHost for Fake {
    fn player_id(&mut self) -> PlayerId {
        PlayerId::new(1).unwrap()
    }
    fn player_handle(&mut self) -> PlayerHandle {
        PlayerHandle::fixture(0x77)
    }
    fn layout(&mut self) -> Layout {
        Layout {
            has_gaia: true,
            era: era(self.epoch),
            drop_off_distance: 6,
            tower_spacing: 1.0,
            town: self.town,
            map_flags: Some(MapCharacteristics::NONE),
        }
    }
    fn building(&mut self, class: ClassId) -> Building {
        let range = self.ranges.iter().find(|r| r.0 == class).map_or(4.0, |r| r.1);
        Building { size: Some(self.class_size), range, kind: None }
    }
    fn wonders(&mut self) -> Vec<UnitHandle> {
        Vec::new()
    }
    fn claim_range_on(&mut self) -> bool {
        false
    }
    fn claim_range(&mut self) -> i32 {
        0
    }
    fn owned_placements(&mut self) -> Vec<OwnedPlacement> {
        self.own
            .iter()
            .map(|&handle| {
                let u = self.units[handle.fixture_tag() - 1];
                OwnedPlacement {
                    unit_type: u.unit_type,
                    tile: u.tile,
                    hit_points: u.hit_points,
                    complex: u.complex,
                    foundation: (u.complex.is_some() && u.complex_built == 0 && u.complex_hit_points == 1)
                        .then(|| u.complex_tile.unwrap()),
                    land_building: u.land_building != 0,
                    wall: u.wall != 0,
                }
            })
            .collect()
    }
    fn units_of_type(&mut self, unit_type: ClassId, _player: PlayerId, units: &mut Vec<UnitHandle>) {
        for &u in &self.own {
            if self.units[u.fixture_tag() - 1].unit_type == unit_type {
                units.push(u);
            }
        }
    }
    fn dock_inputs(&mut self, class: ClassId) -> Option<DockInputs> {
        let size = self.building(class).size?;
        let nature = (1..=self.units.len()).map(UnitHandle::fixture).filter(|u| !self.own.contains(u)).collect();
        let docks = existing_docks(class, self.owned_placements());
        Some(DockInputs { nature, docks, size })
    }
    fn next_town_shore(
        &mut self,
        _towns: &mut CandidateAreas<(Option<AreaHandle>, Tile)>,
    ) -> Option<(Tile, Vec<Tile>)> {
        None
    }
    fn centers(&mut self) -> Vec<CenterHandle> {
        (0..self.centers.len()).map(|i| CenterHandle::fixture(0x1000 + i)).collect()
    }
    fn center_units(&mut self, center: CenterHandle) -> Vec<u32> {
        self.centers[center.fixture_tag() - 0x1000].0.clone()
    }
    fn center_unit(&mut self, center: CenterHandle) -> u32 {
        self.centers[center.fixture_tag() - 0x1000].1
    }
    fn center_active(&mut self, center: CenterHandle) -> bool {
        self.centers[center.fixture_tag() - 0x1000].2
    }
    fn center_set_order(&mut self, center: CenterHandle, ids: &[u32]) {
        self.centers[center.fixture_tag() - 0x1000].0 = ids.to_vec();
    }
    fn resolve(&mut self, id: u32) -> Option<UnitHandle> {
        self.units.iter().position(|u| u.id == id).map(|i| UnitHandle::fixture(i + 1))
    }
    fn unit(&mut self, unit: impl Into<Option<UnitHandle>>) -> EeCpUnitInfo {
        unit.into().map(|unit| self.units[unit.fixture_tag() - 1]).unwrap_or_default()
    }
    fn within_drop_distance(&mut self, site: UnitHandle, ids: &[u32], area: f32) -> bool {
        let a = self.unit(site).tile;
        ids.iter().any(|&id| {
            let b = self.resolve(id);
            (distance_squared(a, self.unit(b).tile) as f32) < area
        })
    }
    fn border_open(&mut self, _builder: ClassId, tiles: &[Tile], site: bool) -> bool {
        border_passes(tiles, site, |t| self.tile_terrain(t) == Some(TerrainType::LAND))
    }
    fn center_tile(&mut self, center: CenterHandle) -> Option<Tile> {
        let (units, main, _) = &self.centers[center.fixture_tag() - 0x1000];
        super::resource_center::center_tile(
            units,
            *main,
            |id| self.units.iter().find(|u| u.id == id).map(|u| (u.tile, u.tile_size)),
            |t| Fake::on_map(t) && !self.occupied(t),
            None,
        )
    }
    fn shore_at(&mut self, t: Tile) -> Vec<Tile> {
        if self.tile_continent(t) == 0 {
            return Vec::new();
        }
        // the water tiles with a land neighbour, top row first
        let mut out = Vec::new();
        for y in 0..SIZE {
            for x in 0..SIZE {
                if self.terrain[(y * SIZE + x) as usize] != WATER {
                    continue;
                }
                let land = [[-1, 0], [1, 0], [0, -1], [0, 1]]
                    .iter()
                    .any(|d| matches!(self.tile_terrain([x + d[0], y + d[1]]), Some(TerrainType::LAND)));
                if land {
                    out.push([x, y]);
                }
            }
        }
        out
    }
    fn citizen_connected(&mut self, from: Tile, target: CitizenTarget) -> bool {
        let a = self.tile_continent(from);
        let b = match target {
            CitizenTarget::Site { tile, land_mass } if a == 0 => return self.tile_continent(tile) == land_mass,
            CitizenTarget::Tile(t) | CitizenTarget::Site { tile: t, .. } => self.tile_continent(t),
            CitizenTarget::Unit(unit) => self.unit_continent(unit),
        };
        a == b
    }
    fn tile_continent(&mut self, t: Tile) -> u16 {
        match self.tile_terrain(t) {
            Some(TerrainType::LAND) => 1,
            Some(_) => 2,
            None => 0,
        }
    }
    fn has_builder_for(&mut self, tile: Tile, class: ClassId) -> bool {
        if class == known::unit::B_SPACE_DOCK {
            return false;
        }
        let area = self.tile_continent(tile);
        let site =
            BuilderSite::new(tile, class, Role::ShoreSite.is_given(class, None), &self.layout(), || self.class_size);
        self.own.clone().into_iter().any(|unit| {
            let i = self.unit(unit);
            let connected = self.unit_continent(i.complex) == area;
            site.accepts(i, |_| connected, |t| self.shore_at(t))
        })
    }
    fn next_open_choke(
        &mut self,
        _chokes: &mut CandidateAreas<Option<AreaHandle>>,
        _class: ClassId,
        _units: &mut Vec<UnitHandle>,
    ) -> Option<Vec<Tile>> {
        None
    }
    fn next_open_block(
        &mut self,
        _class: ClassId,
        size: i32,
        block: Block,
        tiles: &mut std::slice::Iter<'_, Tile>,
    ) -> Option<Tile> {
        tiles.find_map(|&t| {
            let land = self.tile_terrain(t) == Some(TerrainType::LAND);
            let ([x, y], [w, h]) = block.footprint(
                t,
                size,
                || land,
                |center| {
                    self.tile_terrain(t)?;
                    self.citizen_connected(center, CitizenTarget::Tile(t)).then_some(0)
                },
            )?;
            for tx in x..x + w {
                for ty in y..y + h {
                    if self.tile_terrain([tx, ty]) != Some(TerrainType::LAND) || self.occupied([tx, ty]) {
                        return None;
                    }
                }
            }
            Some(t)
        })
    }
    fn corner_tiles(&mut self, t: Tile, size: i32) -> [Tile; 4] {
        self.corner_queries += 1;
        corner_tiles_all(t, size)
    }
    fn site_safety(&mut self, t: Tile, strict_class: Option<ClassId>, access: SiteAccess<'_>) -> SiteSafety {
        match access {
            SiteAccess::Perimeter { tiles, continent }
                if !tiles.iter().any(|&p| self.tile_continent(p) == continent) =>
            {
                return SiteSafety::Disconnected
            }
            SiteAccess::Land { continent, .. } if self.tile_continent(t) != continent => return SiteSafety::Blocked,
            _ => {}
        }
        if self.threats.contains(&t) {
            SiteSafety::Blocked
        } else if let Some(class) = strict_class {
            let safety = strict_site(self.layout().map_flags.unwrap_or_default(), |_| false);
            farm_clearance(safety, Role::Farm.is_given(class, None), || {
                self.units.iter().any(|u| u.tile == t && u.unit_type == known::unit::RES_FORAGE_BUSH)
            })
        } else {
            SiteSafety::Clear
        }
    }
    fn random(&mut self, max: i32) -> i32 {
        self.draws.push(max);
        self.random_value.min(max)
    }
    fn sort_order(&mut self, keys: &[i64]) -> Vec<usize> {
        let mut order: Vec<usize> = (0..keys.len()).collect();
        order.sort_by_key(|&i| keys[i]);
        order
    }
    fn has_area_effect(
        &mut self,
        kind: EEAreaEffectKind,
        site: super::place_host::AreaSite,
        _player: PlayerId,
    ) -> bool {
        use super::place_host::AreaSite;
        let (tile, size) = match site {
            AreaSite::Unit(u) => (self.unit(u).tile, 1),
            AreaSite::Footprint(class, t) => (t, self.building(class).size.unwrap_or_default()),
        };
        super::place_host::effect_in_square(tile, size, |x, y| self.effects.contains(&(kind, [x, y])))
    }
    fn housing(&mut self, main: UnitHandle, anchor: Option<Option<UnitHandle>>) -> super::resource_center::Housing {
        let anchor = anchor.map(|a| (self.unit_continent(a), self.unit(a).tile));
        super::resource_center::Housing::collect(
            self.unit(main),
            anchor,
            self.morale.map_or(0., |m| m.2),
            self.morale,
            |rect, _| {
                self.units
                    .iter()
                    .enumerate()
                    .filter(|(_, u)| rect.contains(u.tile))
                    .map(|(i, _)| UnitHandle::fixture(i + 1))
                    .collect()
            },
            |handle| self.units[handle.fixture_tag() - 1].tile,
        )
    }
    fn effect_radii(&mut self, _class: ClassId) -> [Option<f32>; 4] {
        [None, Some(6.4), None, Some(3.6)]
    }
}

#[test]
fn epoch_classes() {
    assert_eq!(
        [anti_air_class(era(8)), anti_air_class(era(9)), anti_air_class(era(12)), anti_air_class(era(14))],
        [ClassId::new(0), ClassId::new(0x91), ClassId::new(0x93), ClassId::new(0x300)]
    );
    assert_eq!(anti_air_class(era(15)), ClassId::new(0));
    assert_eq!(
        [
            fishing_boat_class(era(0)),
            fishing_boat_class(era(3)),
            fishing_boat_class(era(9)),
            fishing_boat_class(era(15))
        ],
        [ClassId::new(0x6c), ClassId::new(0x6d), ClassId::new(0xd3), ClassId::new(0)]
    );
    assert_eq!(
        [gate_class(era(1)), gate_class(era(2)), gate_class(era(11)), gate_class(era(14)), gate_class(era(15))],
        [ClassId::new(0x2e), ClassId::new(0x1d9), ClassId::new(0x1ba), ClassId::new(0x2ff), ClassId::new(0)]
    );
    assert_eq!(
        [tower_class(era(0)), tower_class(era(6)), tower_class(era(13)), tower_class(era(14))],
        [ClassId::new(0x2f), ClassId::new(0x1cf), ClassId::new(0x1d2), ClassId::new(0x2fd)]
    );
    assert_eq!(
        [wall_class(era(1)), wall_class(era(2)), wall_class(era(8)), wall_class(era(14))],
        [ClassId::new(0), ClassId::new(0x1d3), ClassId::new(0x1d6), ClassId::new(0x2fe)]
    );
}

#[test]
fn square_ring_keeps_side_and_corner_order_at_the_map_edge() {
    assert_eq!(
        square_block_ring_all([0, 2], 2),
        [[-1, 2], [2, 2], [-1, 3], [2, 3], [0, 1], [0, 4], [1, 1], [1, 4], [-1, 1], [-1, 4], [2, 1], [2, 4],]
    );
    assert_eq!(square_block_ring_all([3, 1], 0), [[2, 0], [2, 1], [3, 0], [3, 1]]);
    assert_eq!(square_block_ring_all([3, 1], -1), [[2, 0]; 4]);
}

#[test]
fn corner_offsets_wrap_at_signed_limits() {
    let (lo, hi) = (i32::MIN, i32::MAX);
    assert_eq!(corner_tiles_all([lo, hi], 1), [[hi, hi - 1], [hi, lo], [lo + 1, hi - 1], [lo + 1, lo]]);
}

#[test]
fn tile_math() {
    assert_eq!(distance_squared([1, 2], [4, 6]), 25);
    assert_eq!(distance_to([0, 0], [3, 4]), 5);
    assert_eq!(distance_to([0, 0], [1, 1]), 1);
    assert!(within([0, 0], [3, 4], 25.0) && !within([0, 0], [3, 4], 24.9));
    // the block ring: the sides per row and column, then the corners
    assert_eq!(square_block_ring_all([5, 5], 1), vec![[4, 5], [6, 5], [5, 4], [5, 6], [4, 4], [4, 6], [6, 4], [6, 6]]);
    assert_eq!(corner_tiles_all([5, 5], 2), [[4, 4], [4, 7], [7, 4], [7, 7]]);
    let mut r = Rect::point([3, 4]);
    r.extend([9, 1]);
    assert_eq!(r.center(), [6, 2]);
    r.grow(5, true);
    assert_eq!((r.left, r.top, r.right, r.bottom), (0, 0, 14, 9));
}

#[test]
fn shuffle_draws_as_dinkum() {
    let mut h = Fake::default();
    let mut v = vec![10, 20, 30, 40];
    shuffle(&mut h, &mut v);
    // every draw 0: each element swapped with the first in turn
    assert_eq!(v, vec![40, 10, 20, 30]);
    assert_eq!(h.draws, vec![1, 2, 3]);
    let mut empty: Vec<i32> = Vec::new();
    shuffle(&mut h, &mut empty);
    assert_eq!(h.draws.len(), 3);
}

#[test]
fn strict_area_checks_preserve_order_and_map_exemptions() {
    use crate::astar::cm_queries::CmArea::{ChokePoint, Hill};
    let mut queried = Vec::new();
    assert_eq!(
        strict_site(MapCharacteristics::NONE, |kind| {
            queried.push(kind);
            true
        }),
        SiteSafety::Blocked
    );
    assert_eq!(queried, [ChokePoint]);
    queried.clear();
    assert_eq!(
        strict_site(MapCharacteristics::NONE, |kind| {
            queried.push(kind);
            false
        }),
        SiteSafety::Clear
    );
    assert_eq!(queried, [ChokePoint, Hill]);
    for flags in [MapCharacteristics::ISLANDS, MapCharacteristics::PLANETS] {
        queried.clear();
        assert_eq!(
            strict_site(flags, |kind| {
                queried.push(kind);
                false
            }),
            SiteSafety::OpenMap
        );
        assert_eq!(queried, [Hill]);
        assert_eq!(strict_site(flags, |kind| kind == Hill), SiteSafety::Blocked);
    }
}

#[test]
fn only_strict_clear_farm_sites_query_forage() {
    let blocked = farm_clearance(SiteSafety::Blocked, true, || panic!("terrain already rejected"));
    assert_eq!(blocked, SiteSafety::Blocked);
    assert_eq!(farm_clearance(SiteSafety::OpenMap, true, || true), SiteSafety::Blocked);
    assert_eq!(farm_clearance(SiteSafety::OpenMap, true, || false), SiteSafety::OpenMap);
    assert_eq!(farm_clearance(SiteSafety::Clear, false, || panic!("house")), SiteSafety::Clear);
}

#[test]
fn can_build_at_open_land_and_border() {
    let mut h = Fake::default();
    assert!(can_build_at(&mut h, 1, known::unit::B_BARRACKS, [10, 10], 2, false, true, [-1, -1]));
    // the wrong continent, or an enemy near
    assert!(!can_build_at(&mut h, 2, known::unit::B_BARRACKS, [10, 10], 2, false, true, [-1, -1]));
    h.threats.insert([10, 10]);
    assert!(!can_build_at(&mut h, 1, known::unit::B_BARRACKS, [10, 10], 2, false, true, [-1, -1]));
    assert!(!can_build_at(&mut h, 1, known::unit::B_BARRACKS, [10, 10], 2, false, false, [-1, -1]));
    h.threats.clear();
    // one blocked run on the border is let through, two are not
    h.set([9, 10], WATER);
    h.set([9, 11], WATER);
    assert!(can_build_at(&mut h, 1, known::unit::B_BARRACKS, [10, 10], 2, false, true, [-1, -1]));
    h.set([12, 12], WATER);
    assert!(!can_build_at(&mut h, 1, known::unit::B_BARRACKS, [10, 10], 2, false, true, [-1, -1]));
    // not strict: the border is not asked
    assert!(can_build_at(&mut h, 1, known::unit::B_BARRACKS, [10, 10], 2, false, false, [-1, -1]));
    // the margin needs the grown footprint free
    h.add(known::unit::B_HOUSE, [15, 15], false);
    assert!(!can_build_at(&mut h, 1, known::unit::B_BARRACKS, [16, 16], 2, true, false, [-1, -1]));
    assert!(can_build_at(&mut h, 1, known::unit::B_BARRACKS, [17, 17], 2, true, false, [-1, -1]));
}

#[test]
fn town_center_and_units_near() {
    let mut h = Fake::default();
    let mut place = EeCpPlacementObj::new(PlayerHandle::fixture(42));
    let house = h.add(known::unit::B_HOUSE, [3, 3], true);
    h.record(house).land_building = 1;
    place.unit_added(h.unit(house), Some(TerrainType::LAND));
    assert_eq!(place.town, None);
    let citizen = h.add(known::unit::CITIZEN, [8, 9], true);
    place.unit_added(h.unit(citizen), Some(TerrainType::LAND));
    assert_eq!(place.town, Some([8, 9]));
    // a second class does not move it; a seen class is not asked again
    let other = h.add(ClassId::new(0x50), [20, 20], true);
    place.unit_added(h.unit(other), Some(TerrainType::LAND));
    assert_eq!(place.town, Some([8, 9]));
    assert_eq!(place.rust.types_seen.len(), 3);
    place.reset();
    assert_eq!(place.town, None);
    assert!(place.rust.types_seen.is_empty());
    h.add(tower_class(era(1)), [5, 5], true);
    assert!(has_tower_near(&mut h, [5, 8], 9.0) && !has_tower_near(&mut h, [5, 8], 8.9));
    h.add(known::unit::B_TOWN_CENTER, [30, 30], true);
    assert!(has_town_center_near(&mut h, [33, 30], 3.0) && !has_town_center_near(&mut h, [34, 30], 3.0));
    assert_eq!(count_own(&mut h, known::unit::CITIZEN), 1);
}

#[test]
fn placement_rules_keep_trace_ids_and_charge_the_original_radius() {
    for (name, rule, id, rings) in [
        ("ring", PlacementMode::Ring, 0, 4),
        ("tower", PlacementMode::Tower, 1, 4),
        ("adjacent", PlacementMode::Adjacent, 2, 4),
        ("centre", PlacementMode::Centre, 3, 30),
        ("classic", PlacementMode::Classic, 4, 30),
        ("dock", PlacementMode::Dock, 5, 30),
    ] {
        assert_eq!(PlacementMode::from_name(name.as_bytes()), Some(rule));
        assert_eq!(rule.capture_id(), id);
        assert_eq!(rule.charged_rings(4), rings);
    }
}

#[test]
fn next_place_search_rings() {
    let mut h = Fake::default();
    let s = EeCpPlacement::default();
    let request = SiteRequest {
        class: known::unit::B_BARRACKS,
        mode: PlacementMode::Ring,
        at: [10, 10],
        first: 0,
        last: 3,
        units: &[],
        site: 0,
    };
    let area = SearchArea { size: h.class_size, continent: 1, ..Default::default() };
    // ring 0 is the tile itself (with the margin)
    let r = next_place_search(&mut h, &s, request, &area);
    assert_eq!((r.found, r.x, r.y, r.gap), (1, 10, 10, -1));
    // blocked there: the first tile of ring 1 that fits (the top row, left to right)
    h.add(known::unit::B_HOUSE, [11, 11], false);
    let r = next_place_search(&mut h, &s, request, &area);
    assert_eq!(r.found, 1);
    assert!(can_build_at(&mut h, 1, known::unit::B_BARRACKS, [r.x, r.y], 2, true, true, [10, 10]));
    // The Lua entry rejects unknown rules before invoking a search.
    assert_eq!(PlacementMode::from_name(b"unknown"), None);
    let invalid = SiteRequest { first: 4, ..request };
    assert_eq!(next_place_search(&mut h, &s, invalid, &area), EeCpPlaceResult::MISSING);
}

#[test]
fn next_place_adjacent_prefers_the_touching_tile() {
    let mut h = Fake { town: Some([5, 5]), ..Default::default() };
    let s = EeCpPlacement::default();
    let mine = h.add(ClassId::new(0x60), [20, 20], false);
    let info = h.unit(mine);
    let request = SiteRequest {
        class: known::unit::B_SETTLEMENT,
        mode: PlacementMode::Adjacent,
        at: [20, 20],
        first: 0,
        last: 6,
        units: &[info.id as i32],
        site: 0,
    };
    let area = SearchArea {
        size: h.class_size,
        town: h.town.unwrap(),
        continent: 1,
        adjacent: request
            .units
            .iter()
            .map(|&id| {
                let handle = h.resolve(id as u32);
                let unit = h.unit(handle);
                (unit.tile, unit.tile_size)
            })
            .collect(),
        ..Default::default()
    };
    let r = next_place_search(&mut h, &s, request, &area);
    assert_eq!(r.found, 1);
    // the nearest gap the margin allows, and of those the one nearest the town
    assert_eq!(r.gap, 1);
    assert!(distance_squared([r.x, r.y], [5, 5]) <= distance_squared([22, 22], [5, 5]));
}

#[test]
fn runway_footprints_follow_all_four_facing_quarters() {
    let block = Block::Runway { center: [2, 3], length: 10 };
    for (direction, origin, dimensions) in
        [(0, [10, 19], [4, 10]), (1, [10, 13], [4, 10]), (2, [10, 19], [10, 4]), (3, [4, 19], [10, 4])]
    {
        let footprint = block.footprint(
            [11, 20],
            2,
            || panic!("unexpected walkability check"),
            |center| {
                assert_eq!(center, [2, 3]);
                Some(direction)
            },
        );
        assert_eq!(footprint, Some((origin, dimensions)));
    }
}

#[test]
fn runway_search_resumes_after_threat_and_rechecks_the_remaining_tiles() {
    let mut h = Fake::default();
    let block = Block::Runway { center: [2, 3], length: 10 };
    let candidates = [[4, 4], [12, 4], [20, 4], [28, 4]];
    let mut tiles = candidates.iter();
    h.set(candidates[0], WATER);
    h.threats.insert(candidates[1]);
    let first = h.next_open_block(known::unit::B_AIRPORT, 2, block, &mut tiles).unwrap();
    assert_eq!(first, candidates[1]);
    assert!(has_enemy_near(&mut h, first));
    assert_eq!(tiles.as_slice(), &candidates[2..]);
    h.add(known::unit::B_HOUSE, candidates[2], true);
    assert_eq!(h.next_open_block(known::unit::B_AIRPORT, 2, block, &mut tiles), Some(candidates[3]));
}

#[test]
fn airport_end_and_wonder_rings() {
    let mut h = Fake::default();
    assert!(!is_near_airport_end(&mut h, [3, 3], 2, 2.0));
    h.town = Some([20, 20]);
    let mut out = [0, 0];
    // the wonder's site: ring 1 round the town; every ring listed after the find
    assert!(find_wonder_site(&mut h, ClassId::new(0x200), 2, &mut out));
    assert_eq!(out, [20, 22]);
    let mut out = [0, 0];
    h.town = None;
    assert!(!find_wonder_site(&mut h, ClassId::new(0x200), 2, &mut out));
}

#[test]
fn placement_snapshots_survive_arrival_restore_and_reset() {
    use std::sync::Arc;
    let mut current = Arc::new(EeCpPlacementObj::new(PlayerHandle::fixture(42)));
    let unit =
        EeCpUnitInfo { has_class: 1, hit_points: 1, unit_type: ClassId::new(12), tile: [8, 9], ..Default::default() };
    Arc::make_mut(&mut current).unit_added(unit, Some(WATER));
    Arc::make_mut(&mut current).unit_added(unit, Some(TerrainType::LAND));
    assert_eq!(current.town, None);
    let at_sea = current.clone();
    let live = Arc::make_mut(&mut current);
    live.unit_added(EeCpUnitInfo { unit_type: known::unit::CITIZEN, ..unit }, None);
    live.rust.site_tiles_collected = true;
    live.rust.space_sites.push([4, 5]);
    live.restore_sites(EeCpPlacement { water_sites: vec![[7, 6]], ..Default::default() });
    assert_eq!(live.town, Some([8, 9]));
    assert!(live.rust.site_tiles_collected);
    assert!(live.rust.space_sites.is_empty());
    assert_eq!(live.rust.types_seen.len(), 2);
    assert_eq!(at_sea.town, None);
    assert_eq!(at_sea.rust.types_seen.len(), 1);
    let before_reset = current.clone();
    Arc::make_mut(&mut current).reset();
    assert_eq!(before_reset.town, Some([8, 9]));
    assert_eq!(current.town, None);
    assert!(current.rust.types_seen.is_empty());
    assert_eq!(current.rust.water_sites, [[7, 6]]);
}

/// `EeCpPlacementObj` holds the town tile, player handle, and owned Rust placement state.
#[test]
fn placement_object_layout() {
    use super::placement::EeCpPlacementObj;
    let obj = EeCpPlacementObj::new(PlayerHandle::fixture(42));
    assert_eq!(obj.town_or_far(), [CP_NO_TILE, CP_NO_TILE]);
    assert_eq!(obj.player, PlayerHandle::fixture(42));
}

#[test]
fn border_counts_one_blocked_run_across_the_first_corner() {
    let ring = [[0, 0], [1, 0], [2, 0], [3, 0], [4, 0], [5, 0]];
    for mask in 0u32..64 {
        let open = |tile: Tile| mask & (1 << tile[0]) != 0;
        let blocked = 6 - mask.count_ones();
        let contiguous = (0..6).any(|start| (0..6).all(|i| open(ring[(i + start) % 6]) == (i >= blocked as usize)));
        assert_eq!(border_passes(&ring, false, open), contiguous, "{mask:06b}");
        assert_eq!(border_passes(&ring, true, open), contiguous && blocked >= 3, "{mask:06b}");
    }
}

#[test]
fn builder_reaches_across_water_only_for_shore_sites_and_the_current_tower() {
    let mut h = Fake { epoch: 0, class_size: 2, ..Default::default() };
    h.add(known::unit::CITIZEN, [1, 2], true);
    h.units[0].category = EEUnitCategory::kUnitCategoryLandCitizen;
    let tile = [3, 4];
    assert!(h.has_builder_for(tile, known::unit::B_HOUSE));
    h.terrain[(4 * SIZE + 3) as usize] = WATER;
    assert!(!h.has_builder_for(tile, known::unit::B_HOUSE));
    assert!(h.has_builder_for(tile, known::unit::B_DOCK));
    assert!(h.has_builder_for(tile, tower_class(era(0))));
    assert!(!h.has_builder_for(tile, tower_class(era(2))));
    h.units[0].hit_points = 0;
    assert!(!h.has_builder_for(tile, known::unit::B_DOCK));
}

#[test]
fn dock_retries_corners_only_when_sides_are_disconnected() {
    let mut h = Fake::default();
    let tile = [8, 9];
    let allowed = |h: &mut Fake| can_build_at(h, 2, known::unit::B_DOCK, tile, 1, false, false, [-1, -1]);
    assert!(!allowed(&mut h));
    h.set([7, 8], WATER);
    assert!(allowed(&mut h));
    assert_eq!(h.corner_queries, 2);
    h.set([7, 9], WATER);
    assert!(allowed(&mut h));
    h.threats.insert(tile);
    assert!(!allowed(&mut h));
    assert_eq!(h.corner_queries, 2);
}

#[test]
fn anti_air_ignores_land_mass_but_still_checks_threats() {
    let mut h = Fake::default();
    let tile = [8, 9];
    let allowed = |h: &mut Fake, class| can_build_at(h, 2, class, tile, 1, false, false, [-1, -1]);
    assert!(!allowed(&mut h, known::unit::B_BARRACKS));
    assert!(allowed(&mut h, known::unit::B_AA10_GUN_88MM));
    h.threats.insert(tile);
    assert!(!allowed(&mut h, known::unit::B_AA10_GUN_88MM));
}

#[test]
fn restored_sites_expand_the_original_shore_in_order_before_filtering() {
    let mut sites = EeCpPlacement::default();
    let shore = vec![[4, 3], [3, 3], [4, 3]];
    let mut rings = Vec::new();
    collect_site_tiles(
        &mut sites,
        [1, 3],
        ContinentCategory::Water,
        SiteShore::Adjacent(shore.clone()),
        |tile| {
            rings.push(tile);
            vec![[2, 3], [5, 3]]
        },
        |tile| if tile == [3, 3] { None } else { Some(TerrainType::DEEP_WATER) },
    );
    assert_eq!(rings, shore);
    assert_eq!(sites.water_sites, [[2, 3], [4, 3], [5, 3]]);
    assert!(sites.site_tiles_collected);
    collect_site_tiles(
        &mut sites,
        [1, 3],
        ContinentCategory::Space,
        SiteShore::MissingTown,
        |_| unreachable!(),
        |_| unreachable!(),
    );
    assert!(sites.site_tiles_collected);
    assert!(sites.space_sites.is_empty());
}

#[test]
fn farm_uses_first_unbuilt_complex_foundation_in_roster_order() {
    let mut h = Fake::default();
    let mut at = [9, 9];
    let sites = EeCpPlacement::default();
    for ty in [known::unit::B_FARM, known::unit::B_ROBOTIC_FARM] {
        h.add(ty, [4, 4], true);
        h.add(ty, [5, 5], true);
    }
    for u in &mut h.units {
        u.complex_hit_points = 1;
    }
    h.units[0].complex_built = 1;
    h.units[1].complex_tile = Some([11, 12]);
    assert!(find_site(&mut h, &sites, known::unit::B_FARM, &mut at));
    assert_eq!(at, [11, 12]);
    h.units[1].complex = None;
    assert!(!find_site(&mut h, &sites, known::unit::B_FARM, &mut at));
    assert_eq!(at, [11, 12]);
    assert!(find_site(&mut h, &sites, known::unit::B_ROBOTIC_FARM, &mut at));
    assert_eq!(at, [4, 4]);
}
