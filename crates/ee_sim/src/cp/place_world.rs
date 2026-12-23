//! Queries for placement and resource centres. Collect ordered handles and
//! coordinates in the source arena before performing operations that can
//! change the map or re-enter the simulation.

// `c_long` is 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

use super::place_host::{distance_squared, Layout, Rect, SiteShore, Tile};
use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable};
use crate::astar::cm_query::PathRegion;
use crate::astar::continent_grid::TilePoint;
use crate::astar::{cm_queries, objects};
use crate::ids::{AreaHandle, PlayerHandle, UnitHandle};

/// Keep both continent queries and the connectivity record in their
/// original order. Missing site origins skip the second continent query.
pub(super) fn citizen_connected(
    world: &crate::World,
    cm: &EeAStarCmRecord,
    player: PlayerHandle,
    from: Tile,
    target: super::place_host::CitizenTarget,
) -> bool {
    use super::place_host::CitizenTarget;
    let start = cm.continent_at_in(world, TilePoint { x: from[0], y: from[1] });
    let end = match target {
        CitizenTarget::Site { tile: [x, y], land_mass } if start.is_none() => {
            return cm.region_id_in(world, TilePoint { x, y }, PathRegion::LandMass) == land_mass
        }
        CitizenTarget::Site { tile: [x, y], .. } | CitizenTarget::Tile([x, y]) => TilePoint { x, y },
        CitizenTarget::Unit(unit) => {
            let (_, x, y) = cm_queries::unit_facts_in(world, Some(unit));
            TilePoint { x, y }
        }
    };
    let to = cm.continent_at_in(world, end);
    let flags = crate::units::player_body::citizen_passability_in(world, player);
    cm_queries::are_connected(world, start, to, flags)
}

/// Read the largest water or space body, its adjacency flags and the
/// neighbouring shore in one pass. The caller appends to its existing sites.
pub(super) fn site_shore_in(world: &crate::World, cm: &EeAStarCmRecord, [x, y]: Tile, kind: i32) -> SiteShore {
    let kind_id = cm.largest_continent_in(world, kind) as u16;
    let coast = cm.table_at(EeAStarCmTable::Continents, usize::from(kind_id));
    let land = cm.continent_at_in(world, TilePoint { x, y });
    if land.is_none() {
        return SiteShore::MissingTown;
    }
    let id = objects::inspect_continent_in(world, land, |c| c.id).unwrap_or(0);
    if !cm.adjacent(usize::from(kind_id), usize::from(id)) {
        return SiteShore::Disconnected;
    }
    let mut tiles = Vec::new();
    append_shore(&mut tiles, Terrain::from_world(world).shore_tiles(coast), id, |[x, y], neighbor| {
        cm_queries::is_next_to_area(world, cm, x, y, neighbor)
    });
    SiteShore::Adjacent(tiles)
}

fn hull_center(world: &crate::World, area: Option<AreaHandle>) -> Tile {
    let center = objects::inspect_area_in(world, area, |a, _| a.hull_center).unwrap_or_default();
    [center.x, center.y]
}

/// Rank by the continent's hull, retaining each town's own centre for the
/// later shore search. Towns can share a continent.
pub(super) fn town_continents_in(
    world: &crate::World,
    cm: Option<&EeAStarCmRecord>,
    player: &crate::world::Player,
    from: Tile,
) -> Vec<(Option<AreaHandle>, Tile)> {
    let towns: Vec<_> = towns_in(world, player)
        .into_iter()
        .flatten()
        .filter(|(id, _)| *id != 0)
        .map(|(id, center)| (cm.and_then(|r| r.continent_of_id(id)), center))
        .collect();
    let keys: Vec<_> = towns.iter().map(|&(c, _)| distance_squared(from, hull_center(world, c))).collect();
    sort_order(&keys).into_iter().map(|i| towns[i as usize]).collect()
}

/// Sort all choke points before filtering by proximity. Removing distant
/// candidates first would alter the original sort's tie order.
pub(super) fn tower_chokes_in(
    world: &crate::World,
    cm: &EeAStarCmRecord,
    player: &crate::world::Player,
    town: Tile,
) -> Vec<Option<AreaHandle>> {
    let at = cm.continent_at_in(world, TilePoint { x: town[0], y: town[1] });
    let id = objects::inspect_continent_in(world, at, |c| c.id).unwrap_or(0);
    let mut handles = Vec::new();
    cm_queries::choke_points(world, cm, id, true, &mut handles);
    if handles.is_empty() {
        return handles;
    }
    let centers: Vec<_> = handles.iter().map(|&h| hull_center(world, h)).collect();
    let keys: Vec<_> = centers.iter().map(|&center| distance_squared(town, center)).collect();
    let towns = towns_in(world, player);
    sort_order(&keys)
        .into_iter()
        .map(|i| i as usize)
        .filter(|&i| towns.iter().any(|t| distance_squared(t.map_or([0, 0], |(_, center)| center), centers[i]) < 50))
        .map(|i| handles[i])
        .collect()
}

fn footprint(world: &crate::World, handle: impl crate::ids::UnitHandleKey) -> ([i32; 2], u32, i32) {
    let Some(u) = world.units().get_by_handle(handle) else { return Default::default() };
    let size = u.unit.mUnitClass.and_then(|class| world.class(class)).map_or(0, |c| c.fields.mTileSize);
    ([u.rts.mTileX, u.rts.mTileY], u.rts.mUnitID, size)
}

/// A placement check for an earlier choke can re-enter gameplay. Resolve
/// the next bounds, attack range, occupants and tiles together afterwards.
/// The original rectangle walk appends to the list across choke points.
pub(super) fn open_choke_tiles_in(
    world: &crate::World,
    player: &crate::world::Player,
    choke: Option<AreaHandle>,
    class: i32,
    units: &mut Vec<UnitHandle>,
) -> Vec<Tile> {
    let b = objects::inspect_area_in(world, choke, |a, _| a.hull_bounds).unwrap_or_default();
    let mut area = Rect { left: b.left, top: b.top, right: b.right, bottom: b.bottom };
    let range =
        player.objects.upgrades.get(class as usize).and_then(|&id| world.upgrade(id)).map_or(0.0, |u| u.fields.mRange);
    area.grow(ee_base::random::float_to_long(range * 2.0), true);
    if let Some(regions) = crate::units::rec::MapSource::Order.select(world).and_then(|map| map.unit_regions_ref()) {
        let bounds = (area.left, area.top, area.right, area.bottom);
        super::with_unit_numbers(units, |units| {
            crate::units::uu_reads::units_in_rectangle(
                regions,
                bounds,
                |handle| footprint(world, handle),
                |_| true,
                units,
            )
        });
    }
    if units.iter().any(|&handle| {
        crate::world::UnitView::from_world_handle(world, handle)
            .is_some_and(|u| u.hit_points() > 0 && u.class_in(world).map_or(0, |c| c.unit_type() as i32) == class)
    }) {
        return Vec::new();
    }
    crate::astar::cm_io::area_tile_points_in(world, choke).into_iter().map(|p| [p.x, p.y]).collect()
}

/// `kAreaEffectMoraleFromBuildings` (ee/EEAreaEffectKindIDs.h)
#[cfg(not(test))]
const AREA_EFFECT_MORALE_FROM_BUILDINGS: i64 = 5;

/// The original's `std::sort` of (key, index) pairs by the key (MSVC's, the same order of ties);
/// the indices in their sorted order.
pub fn sort_order(keys: &[i64]) -> Vec<u32> {
    let mut pairs: Vec<(i64, u32)> = keys.iter().enumerate().map(|(i, &k)| (k, i as u32)).collect();
    crate::units::msvc_sort::sort_by(&mut pairs, |a, b| a.0 < b.0);
    pairs.into_iter().map(|p| p.1).collect()
}

/// Snapshot only handles. Population and visibility queries can enter the world again.
pub(super) fn human_players_in(world: &crate::World, count: u32) -> Vec<PlayerHandle> {
    world
        .players()
        .filter(|(id, p)| id.index() > 0 && id.index() < count as usize && p.is_human())
        .map(|(_, p)| p.handle())
        .collect()
}

/// Null slots must stay distinguishable from live slots with an
/// unresolvable town record. The latter use the original zero defaults.
pub(super) fn towns_in(w: &crate::World, owner: &crate::world::Player) -> Vec<Option<(u16, [i32; 2])>> {
    let player = crate::world::PlayerView::from_player(owner);
    (0..player.towns_len())
        .map(|i| {
            let handle = player.town_handle(i);
            if handle == 0 {
                return None;
            }
            let Some(row) = w.towns().get(handle) else { return Some((0, [0, 0])) };
            let center = row.area.area.hull_center;
            Some((row.town.mContinent, [center.x, center.y]))
        })
        .collect()
}

/// Unlike the choke point query, adjacent shore tiles are appended to
/// the existing walk. The last point in the contour is visited first.
pub(super) fn append_shore(
    out: &mut Vec<[i32; 2]>,
    shore: Vec<[i32; 2]>,
    id: u16,
    mut adjacent: impl FnMut([i32; 2], u16) -> bool,
) {
    out.extend(shore.into_iter().rev().filter(|&tile| id == 0 || adjacent(tile, id)));
}

pub(super) fn tile_in(map: &crate::world::Map, [x, y]: [i32; 2]) -> Option<&crate::world::Tile> {
    map.tile(i64::from(x), i64::from(y))
}

/// Resolve every link against the owner of the unit list. The search
/// consumes the resulting values after the World borrow ends.
pub(super) fn owned_placements_in(
    w: &crate::World,
    owner: &crate::world::Player,
) -> Vec<super::place_host::OwnedPlacement> {
    crate::world::PlayerView::from_player(owner)
        .units_in(w)
        .map(|u| {
            let class = u.class_in(w);
            let (x, y) = u.tile_xy();
            let complex = u.complex_unit_in(w);
            super::place_host::OwnedPlacement {
                unit_type: class.map_or(0, |c| c.unit_type() as i32),
                tile: [x as i32, y as i32],
                hit_points: u.hit_points() as i32,
                complex: complex.map(|unit| unit.key()),
                foundation: complex.filter(|c| c.hit_points() == 1 && !c.is_built()).map(|c| {
                    let (x, y) = c.tile_xy();
                    [x as i32, y as i32]
                }),
                land_building: class.is_some_and(|c| c.unit_class().fields.mIsLandBuildingClass),
                wall: class.is_some_and(|c| c.unit_class().fields.mIsWall),
            }
        })
        .collect()
}

/// Read the unit, class and complex-unit links from one arena. The drop-site
/// rule dispatches by category, independently of the class's placement flag.
pub(super) fn unit_info_in(w: &crate::World, u: crate::world::UnitView<'_>) -> super::place_host::EeCpUnitInfo {
    let (x, y) = u.tile_xy();
    let mut i = super::place_host::EeCpUnitInfo {
        tile: [x as i32, y as i32],
        id: u.id(),
        hit_points: u.hit_points() as i32,
        resource_amount: u.resource_amount() as i32,
        resource_type: u.resource_type() as i32,
        valid: u8::from(u.valid()),
        has_tile: u8::from(u.tile_in(w).is_some()),
        has_tile_node: u8::from(u.has_tile_node()),
        player: u.player_in(w).map(|p| p.key()),
        ..Default::default()
    };
    if let Some(c) = u.class_in(w) {
        let fields = &c.unit_class().fields;
        i.has_class = 1;
        i.unit_type = fields.mUnitType as i32;
        i.tile_size = fields.mTileSize;
        i.category = fields.mCategory as i32;
        i.family = fields.mFamily as i32;
        i.technology = fields.mTechnology;
        i.land_building = u8::from(fields.mIsLandBuildingClass);
        i.wall = u8::from(fields.mIsWall);
        i.drop_site = u8::from(fields.is_drop_site());
    }
    if let Some(c) = u.complex_unit_in(w) {
        i.complex = Some(c.key());
        let (x, y) = c.tile_xy();
        i.complex_tile = [x as i32, y as i32];
        i.complex_hit_points = c.hit_points() as i32;
        i.complex_built = u8::from(c.is_built());
        i.facing = c.facing() as u32;
        i.previous_part = c.previous_part_id().and_then(|id| w.units().key_of(id));
        i.next_part = c.next_part_id().and_then(|id| w.units().key_of(id));
    }
    i
}

/// The region walk, footprint reads, house predicate and final ID-based
/// duplicate removal must all observe the same map and unit arena.
pub(super) fn houses_in_rect(
    world: &crate::World,
    rect: crate::units::uu_reads::TileRect,
    player: PlayerHandle,
    include_built: bool,
    units: &mut Vec<UnitHandle>,
) {
    let Some(regions) = world.map().and_then(|m| m.unit_regions_ref()) else { return };
    let keep = |handle| {
        crate::world::UnitView::from_world_handle(world, handle).is_some_and(|u| {
            u.player_in(world).is_some_and(|p| p.key() == player)
                && u.class_in(world).is_some_and(|c| c.unit_type() as i32 == ee_data::known::unit::B_HOUSE)
                && (include_built || !u.is_built())
                && u.hit_points() > 0
        })
    };
    super::with_unit_numbers(units, |units| {
        crate::units::uu_reads::units_in_rectangle(regions, rect, |h| footprint(world, h), keep, units)
    });
}

/// The class table exists even during setup, before the map has been installed.
pub(super) struct Grid;

impl super::Selection for Grid {
    type Matched<'w> = Terrain<'w>;

    fn select_in(self, world: &crate::World) -> Option<Terrain<'_>> {
        Some(Terrain::from_world(world))
    }
}

/// These facts are stable until the next callback. Sample them together,
/// including when the player is staged and has no placement object yet.
pub(super) fn layout_in(world: &crate::World, player: &crate::world::Player) -> Layout {
    let grid = Terrain::from_world(world);
    let cp = player.computer().expect("computer player");
    Layout {
        has_gaia: world.player(crate::ids::PlayerId::new(0).unwrap()).is_some(),
        era: world
            .tech()
            .era(player.objects.mTechnologies.and_then(|id| world.tech().tree(id)).map_or(0, |t| t.mCurrentEpoch)),
        drop_off_distance: cp.fields.mDropOffDistance as i32,
        tower_spacing: cp.fields.mTowerSpacing,
        center: cp.objects.placement.as_ref().map(|p| p.town),
        map_flags: grid.map.map(|m| m.fields.mMapCharacteristics),
    }
}

pub(super) struct SiteClass(pub i32);

impl super::Selection for SiteClass {
    type Matched<'w> = &'w crate::world::UnitClass;

    fn select_in(self, world: &crate::World) -> Option<&crate::world::UnitClass> {
        world.unit_classes().get(crate::ids::ClassId::new(u16::try_from(self.0).ok()?))
    }
}

/// Read terrain and class permissions together. During setup the class
/// table already exists even if there is no installed tile grid yet.
#[derive(Clone, Copy)]
pub(crate) struct Terrain<'w> {
    world: &'w crate::World,
    pub classes: &'w crate::world::UnitClassTable,
    pub map: Option<&'w crate::world::Map>,
}

impl<'w> Terrain<'w> {
    pub fn from_world(world: &'w crate::World) -> Self {
        Self { world, classes: world.unit_classes(), map: world.map() }
    }

    pub fn terrain(&self, tile: [i32; 2]) -> Option<i32> {
        let terrain = tile_in(self.map?, tile)?.terrain_type();
        (terrain >= 0).then_some(terrain)
    }

    pub(super) fn shore_tiles(self, continent: Option<AreaHandle>) -> Vec<Tile> {
        objects::inspect_continent_in(self.world, continent, |c| {
            c.lists().map_or(&[][..], |l| l.shore()).iter().map(|p| [p.x, p.y]).collect()
        })
        .unwrap_or_default()
    }

    /// Published slots may differ from the installed arena during a load.
    /// Use the same roster and map for the entire adjacency request.
    pub(super) fn adjacent_footprints(self, ids: &[i32]) -> Vec<(Tile, i32)> {
        let Some(roster) = crate::ai::MatchRoster::current(self.world) else { return Vec::new() };
        ids.iter()
            .filter_map(|&id| {
                let u = roster.unit(self.world, crate::ids::SavedUnitId::new(id as u32))?;
                if !u.valid() || u.tile_in(self.world).is_none() {
                    return None;
                }
                let (x, y) = u.tile_xy();
                let size = u.class_in(self.world).map_or(0, |c| c.unit_class().fields.mTileSize);
                Some(([x as i32, y as i32], size))
            })
            .collect()
    }

    /// Preserve the ring order of PathAreaAt captures even for repeated tiles.
    pub(super) fn path_region(self, tiles: &[Tile]) -> u16 {
        let Some(cm) = crate::astar::world_view::search_terrain(self.world) else { return 0 };
        super::events::dominant_region(tiles.iter().map(|&[x, y]| {
            let area = cm.area_at_in(self.world, cm_queries::CmArea::PathArea, TilePoint { x, y });
            objects::inspect_path_area_in(self.world, area, |a| a.id).unwrap_or(0)
        }))
    }

    /// Herd targets retain the original reverse region order and duplicate
    /// occupants, unlike placement searches which deduplicate large buildings.
    pub fn visit_units(
        &self,
        (left, top, right, bottom): crate::units::uu_reads::TileRect,
        mut visit: impl FnMut(&'w crate::World, crate::world::UnitView<'w>, i32, i32),
    ) {
        let Some(regions) = self.map.and_then(|m| m.unit_regions_ref()) else { return };
        let (l, t, r, b) = regions.rect(left, top, right, bottom);
        for rx in l..=r {
            for ry in t..=b {
                let Some(region) = regions.region(rx as u32, ry as u32) else { continue };
                for &handle in region.iter().rev() {
                    let Some(u) = crate::world::UnitView::from_world_handle(self.world, handle) else { continue };
                    let (x, y) = u.tile_xy();
                    if (i64::from(left)..=i64::from(right)).contains(&x)
                        && (i64::from(top)..=i64::from(bottom)).contains(&y)
                    {
                        visit(self.world, u, x as i32, y as i32);
                    }
                }
            }
        }
    }
}
#[cfg(not(test))]
pub(crate) use game::*;

#[cfg(not(test))]
mod game {
    use crate::cp::Selection;

    use super::*;

    impl<'w> Terrain<'w> {
        pub fn walkable(self, index: i32) -> impl Fn([i32; 2]) -> bool + 'w {
            let class = super::SiteClass(index).select_in(self.world);
            move |tile| class.zip(self.terrain(tile)).is_some_and(|(c, t)| c.fields.mTerrainTypes[t as usize])
        }
    }

    /// Resolve the ordered list before mutating the effect during the recount.
    pub(crate) fn morale_effect(
        unit: crate::world::UnitView<'_>,
        records: &crate::tech::area_records::AreaEffects,
    ) -> Option<crate::ids::AreaEffectHandle> {
        if !unit.is_complex() {
            return None;
        }
        unit.complex_fields()
            .mAreaEffects
            .items()
            .iter()
            .copied()
            .find(|&e| records.fields(e).mKind as i64 == AREA_EFFECT_MORALE_FROM_BUILDINGS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_placement_world_has_no_roster_or_path_regions() {
        let world = crate::World::new();
        let grid = Terrain::from_world(&world);
        assert_eq!(grid.path_region(&[[0, 1], [3, 2]]), 0);
        assert!(grid.adjacent_footprints(&[2, 3, 2]).is_empty());
    }

    #[test]
    fn only_sites_fall_back_to_land_mass_for_an_absent_start_continent() {
        use crate::cp::place_host::CitizenTarget;
        let w = crate::World::new();
        let mut cm = EeAStarCmRecord::new();
        cm.width = 1;
        cm.height = 1;
        cm.continent_ids = Some(Box::new([1]));
        cm.tables_mut().tables[EeAStarCmTable::Continents as usize] = vec![None, AreaHandle::from_raw(11)];
        let tile = [0, 0];
        let missing = [-1, 0];
        assert!(citizen_connected(
            &w,
            &cm,
            PlayerHandle::fixture(1),
            missing,
            CitizenTarget::Site { tile, land_mass: 0 }
        ));
        assert!(!citizen_connected(
            &w,
            &cm,
            PlayerHandle::fixture(1),
            missing,
            CitizenTarget::Site { tile, land_mass: 1 }
        ));
        assert!(!citizen_connected(&w, &cm, PlayerHandle::fixture(1), missing, CitizenTarget::Tile(tile)));
        assert!(citizen_connected(&w, &cm, PlayerHandle::fixture(1), tile, CitizenTarget::Tile(tile)));
    }

    #[test]
    fn shore_distinguishes_missing_towns_disconnected_and_adjacent_coasts() {
        let mut w = crate::World::new();
        let mut cm = EeAStarCmRecord::new();
        cm.width = 2;
        cm.height = 2;
        cm.continent_ids = Some(Box::new([1, 1, 2, 2]));
        cm.tables_mut().tables[EeAStarCmTable::Continents as usize] =
            vec![None, AreaHandle::from_raw(11), AreaHandle::from_raw(22)];
        let mut land = Box::<objects::EeAStarContinentObj>::default();
        land.rec.id = 1;
        land.rec.category = 1;
        w.areas_mut().insert_continent_for_test(AreaHandle::fixture(11), land);
        let mut sea = Box::<objects::EeAStarContinentObj>::default();
        sea.rec.id = 2;
        sea.rec.category = 2;
        for y in 0..2 {
            sea.rec.lists_mut().add_shore_tile(crate::astar::hull::EeHullPoint { x: 1, y });
        }
        w.areas_mut().insert_continent_for_test(AreaHandle::fixture(22), sea);
        assert_eq!(site_shore_in(&w, &cm, [-1, 0], 2), SiteShore::MissingTown);
        assert_eq!(site_shore_in(&w, &cm, [0, 0], 2), SiteShore::Disconnected);
        cm.flags_width = 3;
        let mut flags = Box::new([false; 9]);
        flags[7] = true;
        cm.tile_flags = Some(flags);
        assert_eq!(site_shore_in(&w, &cm, [0, 0], 2), SiteShore::Adjacent(vec![[1, 1], [1, 0]]));
    }

    #[test]
    fn chokes_are_ranked_by_center_but_tiles_are_read_after_build_callbacks() {
        use crate::units::player_lists::PlayerList;
        let mut w = crate::World::new();
        let mut cm = EeAStarCmRecord::new();
        let mut player = Box::new(crate::world::Player::new_computer());
        let owner_handle = w.name_player(&mut player);
        let town = w.towns_mut().alloc_town(owner_handle).1;
        let row = w.towns_mut().get_mut(town).unwrap();
        row.town.mContinent = 1;
        row.area.area.hull_center.x = 2;
        player.lists = Some(Box::default());
        player.lists.as_mut().unwrap()[PlayerList::Towns].push(town.raw_u64());
        assert_eq!(town_continents_in(&w, Some(&cm), &player, [0, 0]), [(None, [2, 0])]);
        let chokes = [1, 20, 3].map(|x| {
            let (_, handle) = w.areas_mut().alloc(EeAStarCmTable::ChokePoints);
            objects::with_area_in(&mut w, handle, |area, _| area.hull_center.x = x).unwrap();
            Some(handle)
        });
        let [near, _, last] = chokes;
        cm.tables_mut().tables[EeAStarCmTable::ChokePoints as usize] = [&[None], &chokes[..]].concat();
        assert_eq!(tower_chokes_in(&w, &cm, &player, [0, 0]), [near, last]);
        objects::with_area_in(&mut w, last, |_, tiles| tiles.set.create(&[TilePoint { x: 4, y: 6 }])).unwrap();
        let mut units = Vec::new();
        assert_eq!(open_choke_tiles_in(&w, &player, last, 4, &mut units), [[4, 6]]);
        let class = crate::ids::ClassId::new(4);
        let mut tower = crate::world::UnitClass::new();
        tower.fields.mUnitType = 4;
        w.unit_classes_mut().insert(class, tower);
        let mut building = Box::new(crate::world::Unit::new(true));
        building.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        building.unit.mHitPoints = 2;
        building.unit.mUnitClass = Some(class);
        units.push(w.units_mut().insert_unit(building, false).1);
        assert!(open_choke_tiles_in(&w, &player, last, 4, &mut units).is_empty());
    }
    #[test]
    fn installed_tower_blocks_a_choke_only_while_alive_and_in_range() {
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Map, Player, Unit, UnitClass, WorldView};
        let mut w = crate::World::new();
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 8;
        map.init_unit_regions(2, 4);
        let player = Player::new_computer();
        let class = crate::ids::ClassId::new(4);
        let mut tower = UnitClass::new();
        tower.fields.mUnitType = 4;
        w.unit_classes_mut().insert(class, tower);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.unit.mUnitClass = Some(class);
        unit.rts.mTileX = 3;
        unit.rts.mTileY = 2;
        unit.unit.mHitPoints = 1;
        let (key, handle) = w.units_mut().insert_unit(unit, false);
        map.unit_regions_mut().unwrap().add(0, 0, Some(handle));
        w.install_map(map);
        let (_, choke) = w.areas_mut().alloc(EeAStarCmTable::ChokePoints);
        objects::with_area_in(&mut w, choke, |area, tiles| {
            let b = &mut area.hull_bounds;
            b.left = 2;
            b.top = 2;
            b.right = 2;
            b.bottom = 2;
            tiles.set.create(&[TilePoint { x: 2, y: 2 }]);
        })
        .unwrap();
        let open = |world: &crate::World| open_choke_tiles_in(world, &player, Some(choke), 4, &mut Vec::new());
        w.set_standalone_rate(2, 1.);
        assert_eq!(open(&w), [[2, 2]]);
        w.units_mut().get_mut(key).unwrap().rts.mTileX = 2;
        assert!(open(&w).is_empty());
        w.units_mut().get_mut(key).unwrap().unit.mHitPoints = 0;
        assert_eq!(open(&w), [[2, 2]]);
        w.units_mut().get_mut(key).unwrap().unit.mHitPoints = 1;
        let header = FakeWorld::default();
        GameSession::publish(&mut w, WorldView::fixture(&header).fixture_records());
        assert_eq!(open(&w), [[2, 2]]);
    }

    #[test]
    fn human_roster_excludes_nature_computers_and_unloaded_slots() {
        use crate::ids::PlayerId;
        use crate::units::player_kind::EeUnitsPlayerKindTag;
        use crate::world::Player;

        let mut world = crate::World::new();
        for slot in [4, 2, 0, 6, 3] {
            let mut player = Box::new(Player::new());
            player.kind.mKind = if slot == 3 { EeUnitsPlayerKindTag::Computer } else { EeUnitsPlayerKindTag::Human };
            world.set_player(PlayerId::new(slot).unwrap(), player);
        }
        let handle = |slot| world.player_key(PlayerId::new(slot).unwrap()).unwrap();
        assert_eq!(human_players_in(&world, 5), [handle(2), handle(4)]);
        assert_eq!(human_players_in(&world, 7), [handle(2), handle(4), handle(6)]);
        assert!(human_players_in(&world, 0).is_empty());
    }

    #[test]
    fn house_search_keeps_input_and_deduplicates_large_buildings_by_id() {
        use crate::ids::{ClassId, PlayerId};
        use crate::world::{Map, Player, Unit, UnitClass};

        let mut w = crate::World::new();
        let owner = PlayerId::new(1).unwrap();
        w.set_player(owner, Box::new(Player::new()));
        let player = w.player_key(owner).unwrap();
        let class_id = ClassId::new(1);
        let mut class = UnitClass::new();
        class.fields.mUnitType = 0x25;
        class.fields.mTileSize = 2;
        w.unit_classes_mut().insert(class_id, class);
        let mut map = Box::new(Map::new(1.0));
        map.init_unit_regions(2, 4);
        let mut house = |id, x, built, health| {
            let mut u = Box::new(Unit::new(true));
            u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.rts.mPlayer = Some(owner);
            u.rts.mUnitID = id;
            u.rts.mTileX = x;
            u.rts.mTileY = 2;
            u.unit.mUnitClass = Some(class_id);
            u.unit.mHitPoints = health;
            u.complex.mIsBuilt = built;
            let h = w.units_mut().insert_unit(u, false).1;
            map.unit_regions_mut().unwrap().footprint(x, 2, 2, Some(h), true);
            h
        };
        let unfinished = house(2, 3, false, 1);
        let built = house(1, 4, true, 2);
        house(3, 3, false, 0);
        house(4, 5, false, 2);
        w.install_map(map);
        let rect = (3, 2, 4, 2);
        let grid = Terrain::from_world(&w);
        assert_eq!(grid.classes.get(class_id).unwrap().fields.mTileSize, 2);
        let mut all = Vec::new();
        grid.visit_units(rect, |_, u, x, y| all.push((u.key(), x, y)));
        assert!(all.contains(&(built, 4, 2)));
        assert!(all.contains(&(unfinished, 3, 2)));
        assert!(all.iter().all(|&(_, x, y)| (3..=4).contains(&x) && y == 2));
        let mut found = Vec::new();
        houses_in_rect(&w, rect, player, false, &mut found);
        assert_eq!(found, [unfinished]);
        houses_in_rect(&w, rect, PlayerHandle::fixture(0xdead_beef), true, &mut found);
        assert_eq!(found, [unfinished]);
        houses_in_rect(&w, rect, player, true, &mut found);
        assert_eq!(found, [built, unfinished]);
    }

    #[test]
    fn placement_resolves_class_and_complex_links_in_the_supplied_arena() {
        let mut w = crate::World::new();
        let cid = crate::ids::ClassId::new(1);
        let mut class = crate::world::UnitClass::new();
        class.fields.mUnitType = crate::unit_ids::EEUnitTypeID::kUnitTypeMechZeusPrototype as u32;
        class.fields.mTechnology = 703;
        w.unit_classes_mut().insert(cid, class);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.unit.mUnitClass = Some(cid);
        unit.rts.mTileX = 9;
        unit.unit.mHitPoints = 100;
        let (id, h) = w.units_mut().insert_unit(unit, false);
        w.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        let info = |handle| {
            crate::world::UnitView::from_world_handle(&w, handle).map(|u| unit_info_in(&w, u)).unwrap_or_default()
        };
        let found = info(h);
        assert_eq!((found.tile[0], found.technology, found.drop_site), (9, 703, 1));
        assert_eq!((found.complex, found.complex_hit_points), (Some(h), 100));
        assert_eq!(info(UnitHandle::fixture(usize::MAX)), Default::default());
    }

    #[test]
    fn owner_scan_preserves_order_and_ignores_a_replaced_complex_link() {
        let mut world = crate::World::new();
        let mut class = crate::world::UnitClass::new();
        class.fields.mUnitType = 77;
        class.fields.mIsLandBuildingClass = true;
        class.fields.mIsWall = true;
        let class_id = crate::ids::ClassId::new(1);
        world.unit_classes_mut().insert(class_id, class);
        let mut owner = crate::world::Player::new();
        let mut insert = |x| {
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.unit.mUnitClass = Some(class_id);
            u.rts.mTileX = x;
            u.unit.mHitPoints = 40;
            world.units_mut().insert_unit(u, false)
        };
        let (first, handle) = insert(21);
        let (next, _) = insert(9);
        let (stale, _) = insert(2);
        owner.objects.mFirstUnit = crate::units::player_objects::UnitPtrHandle::from_raw(handle.raw());
        world.units_mut().get_mut(first).unwrap().rts.mNext = Some(next);
        world.units_mut().get_mut(first).unwrap().unit.mComplexUnit = Some(first);
        world.units_mut().get_mut(next).unwrap().unit.mComplexUnit = Some(stale);
        world.units_mut().remove(stale);
        world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
        let scan = owned_placements_in(&world, &owner);
        assert_eq!(scan.len(), 2);
        assert_eq!((scan[0].tile[0], scan[1].tile[0]), (21, 9));
        assert_eq!((scan[0].unit_type, scan[0].hit_points), (77, 40));
        assert_eq!(scan[0].complex, Some(handle));
        assert!(scan[0].land_building && scan[0].wall);
        assert_eq!(scan[1].complex, None);
    }

    #[test]
    fn placement_layout_observes_staged_player_changes_at_phase_boundaries() {
        let mut world = crate::World::new();
        let mut player = crate::world::Player::new_computer();
        let fields = &mut player.computer_mut().unwrap().fields;
        fields.mDropOffDistance = 9;
        fields.mTowerSpacing = 0.5;
        let first = layout_in(&world, &player);
        let mut placement = super::super::placement::EeCpPlacementObj::new(world.name_player(&mut player));
        placement.town = [13, 17];
        let computer = player.computer_mut().unwrap();
        computer.objects.placement = Some(placement.into());
        computer.fields.mDropOffDistance = 12;
        world.set_player(crate::ids::PlayerId::new(0).unwrap(), Box::new(crate::world::Player::new()));
        let second = layout_in(&world, &player);
        assert!(!first.has_gaia);
        assert!(second.has_gaia);
        assert_eq!(first.center, None);
        assert_eq!(first.map_flags, None);
        assert_eq!((first.drop_off_distance, first.tower_spacing), (9, 0.5));
        assert_eq!((second.town(), second.drop_off_distance), ([13, 17], 12));
    }

    #[test]
    fn dock_search_needs_both_the_class_and_installed_gaia() {
        use crate::cp::{Owner, Selection};
        let mut w = crate::World::new();
        let key = || (SiteClass(36), Owner::Slot(0));
        assert!(key().select_in(&w).is_none());
        let mut dock = crate::world::UnitClass::new();
        dock.fields.mTileSize = 4;
        w.unit_classes_mut().insert(crate::ids::ClassId::new(36), dock);
        assert!(key().select_in(&w).is_none());
        let slot = crate::ids::PlayerId::from_index(0).unwrap();
        w.set_player(slot, Box::new(crate::world::Player::new()));
        let (dock, gaia) = key().select_in(&w).unwrap();
        assert_eq!(dock.fields.mTileSize, 4);
        assert_eq!(gaia.handle(), w.player_key(slot).unwrap());
        assert!(Grid.select_in(&w).unwrap().map.is_none());
    }

    #[test]
    fn placement_reads_only_the_supplied_map() {
        let mut w = crate::World::new();
        assert!(w.map().and_then(|m| tile_in(m, [0, 0])).is_none());
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.mSize = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        map.set_grid_slot(0, 0, Some(0));
        map.tile_mut(0, 0).unwrap().set_terrain_type(7);
        w.install_map(map);
        let map = w.map().unwrap();
        let tile = tile_in(map, [0, 0]).unwrap();
        assert_eq!(tile.terrain_type(), 7);
        assert!(tile.units().is_empty());
        assert!(tile_in(map, [-1, 0]).is_none());
    }

    #[test]
    fn shore_walk_preserves_existing_tiles_and_reverses_matching_points() {
        let mut path = vec![[9, 1]];
        append_shore(&mut path, vec![[1, 2], [3, 4], [5, 6]], 7, |[x, _], id| id == 7 && x != 3);
        assert_eq!(path, [[9, 1], [5, 6], [1, 2]]);
        append_shore(&mut path, vec![[3, 4], [7, 8]], 0, |_, _| panic!("unrestricted shore"));
        assert_eq!(path, [[9, 1], [5, 6], [1, 2], [7, 8], [3, 4]]);
    }

    #[test]
    fn town_slots_keep_missing_entries_and_signed_centers() {
        use crate::units::player_lists::PlayerList;
        let mut w = crate::World::new();
        let mut player = Box::new(crate::world::Player::new());
        let owner_handle = w.name_player(&mut player);
        let town = w.towns_mut().alloc_town(owner_handle).1;
        let stale = w.towns_mut().alloc_town(owner_handle).1;
        w.towns_mut().remove_town(stale).unwrap();
        let row = w.towns_mut().get_mut(town).unwrap();
        row.town.mContinent = 13;
        row.area.area.hull_center.x = -7;
        row.area.area.hull_center.y = -11;
        player.lists = Some(Box::default());
        player.lists.as_mut().unwrap()[PlayerList::Towns].extend([0, stale.raw_u64(), town.raw_u64()]);
        assert_eq!(towns_in(&w, &player), [None, Some((0, [0, 0])), Some((13, [-7, -11]))]);
    }

    #[test]
    fn the_distance_is_squared_in_the_ground_plane() {
        use crate::units::unit_geom::{distance_squared_y_first, physical_xy, target_xy};
        use crate::world::Unit;
        let mut world = crate::World::new();
        let mut origin = Unit::new(true);
        origin.physical_model.location.m[0][3] = 1.0;
        origin.physical_model.location.m[1][3] = 2.0;
        origin.physical_model.location.m[2][3] = 9.0;
        let from = physical_xy(Some(&origin));
        let mut complex = Box::new(Unit::new(true));
        complex.physical_model.location.m[0][3] = 4.0;
        complex.physical_model.location.m[1][3] = 6.0;
        let (id, _) = world.units_mut().insert_unit(complex, false);
        let mut target = Unit::new(false);
        target.rts.mTileX = 1;
        target.rts.mTileY = 3;
        assert_eq!(distance_squared_y_first([1.5, 2.0], target_xy(&world, Some(&target))), 1.25);
        target.unit.mComplexUnit = Some(id);
        assert_eq!(distance_squared_y_first(from, target_xy(&world, Some(&target))), 25.0);
        assert_eq!(distance_squared_y_first(from, target_xy(&world, None)), 5.0);
        assert_eq!(physical_xy(None), [0.0, 0.0]);
    }

    #[test]
    fn the_sort_keeps_msvc_ties_and_orders_by_key() {
        assert_eq!(sort_order(&[3, 1, 2]), vec![1, 2, 0]);
        assert_eq!(sort_order(&[]), Vec::<u32>::new());
        let order = sort_order(&[5, 5, 1]);
        assert_eq!(order[0], 2);
    }
}
