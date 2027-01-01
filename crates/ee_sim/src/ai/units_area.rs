//! The Lua map queries borrow one world's manager and area tables for a
//! complete search. No live area or manager reference crosses a Lua call.

use super::units_state::DANGER_CELL;
use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable as Table};
use crate::astar::cm_query::PathRegion;
use crate::astar::continent::EeAStarContinentList as List;
use crate::astar::continent_grid::TilePoint;
use crate::astar::kinds::ContinentCategory;
use crate::astar::{area_ops, cm_queries, objects};
use crate::game_ids::TerrainType;
use crate::ids::{AreaHandle, MapHandle};
use crate::units::uu_tiles::{wrapping_distance_squared, Tile};

pub(super) struct Areas<'w> {
    world: &'w crate::World,
    cm: &'w EeAStarCmRecord,
}

/// The same number may identify a land mass and a water body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ConnectedArea {
    id: u16,
    sea: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct AreaInfo {
    pub id: i32,
    pub category: Option<ContinentCategory>,
    pub tiles: i32,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Selection {
    pub index: i64,
    pub seed: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Pick {
    /// All entries examined, including missing or out-of-range ones.
    pub total: i32,
    /// Candidates left after the radius or nearest-count filter.
    pub found: i32,
    pub point: Option<(i32, i32)>,
}

#[derive(Clone, Copy)]
pub(super) enum Feature {
    Forest,
    Hill,
    Choke,
}

impl<'w> Areas<'w> {
    pub fn in_world(world: &'w crate::World) -> Option<Self> {
        let cm = crate::astar::world_view::search_terrain(world)?;
        Some(Self { world, cm })
    }

    pub fn region(&self, [x, y]: Tile, sea: bool) -> u16 {
        self.cm.region_id_in(
            self.world,
            TilePoint { x, y },
            if sea { PathRegion::WaterBody } else { PathRegion::LandMass },
        )
    }

    pub fn connected(&self, start: Tile, goal: Tile, sea: bool) -> Option<ConnectedArea> {
        let id = self.area_near(start, sea);
        (id != 0 && id == self.area_near(goal, sea)).then_some(ConnectedArea { id, sea })
    }

    /// `EECPUnitsAreaNear`: the land mass (or water body) at a tile, else the nearest within 3 tiles
    pub fn area_near(&self, [x, y]: Tile, sea: bool) -> u16 {
        for r in 0..=3i32 {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx > -r && dx < r && dy > -r && dy < r {
                        continue;
                    }
                    let [tx, ty] = [x.wrapping_add(dx), y.wrapping_add(dy)];
                    if tx < 0 || ty < 0 {
                        continue;
                    }
                    let a = self.region([tx, ty], sea);
                    if a != 0 {
                        return a;
                    }
                }
            }
        }
        0
    }

    /// `EECPUnitsCellOpen`: one of five tiles of the cell is on the area
    pub fn cell_open(&self, cx: i32, cy: i32, area: ConnectedArea) -> bool {
        const AT: [[i32; 2]; 5] = [[2, 2], [0, 0], [3, 0], [0, 3], [3, 3]];
        AT.iter().any(|[dx, dy]| self.region([cx * DANGER_CELL + dx, cy * DANGER_CELL + dy], area.sea) == area.id)
    }

    /// Search concentric rings in script order, then the four sides of each land tile.
    pub fn shore(
        &self,
        published: MapHandle,
        (player, sees_all): (usize, bool),
        [x, y]: [i32; 2],
        [sea, land]: [i32; 2],
        max: i32,
    ) -> Option<[i32; 4]> {
        let map = crate::world::MapView::from_world_handle(self.world, published)?;
        let (w, h) = (self.cm.width as i32, self.cm.height as i32);
        const SIDE: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];
        for r in 0..=max {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx > -r && dx < r && dy > -r && dy < r {
                        continue;
                    }
                    let (tx, ty) = (x.wrapping_add(dx), y.wrapping_add(dy));
                    if tx < 0 || ty < 0 || tx >= w || ty >= h {
                        continue;
                    }
                    let Some(tile) = map.tile(tx as i64, ty as i64) else { continue };
                    if !sees_all && tile.visibility(player) == 0 {
                        continue;
                    }
                    // Path areas can label open water with the nearby
                    // island's region. Passengers still need dry ground.
                    let kind = tile.terrain_type();
                    if kind.is_water() || matches!(kind, TerrainType::CLIFF | TerrainType::SPACE) {
                        continue;
                    }
                    let mass = i32::from(self.region([tx, ty], false));
                    if mass == 0 || (land != 0 && mass != land) {
                        continue;
                    }
                    let mut water: i32 = 0;
                    for side in &SIDE {
                        if water != 0 {
                            break;
                        }
                        let (nx, ny) = (tx + side[0], ty + side[1]);
                        if nx < 0 || ny < 0 || nx >= w || ny >= h {
                            continue;
                        }
                        let b = i32::from(self.region([nx, ny], true));
                        if b != 0
                            && (sea == 0 || b == sea)
                            && map.tile(nx as i64, ny as i64).is_some_and(|t| t.terrain_type().is_water())
                        {
                            water = b;
                        }
                    }
                    if water == 0 {
                        continue;
                    }
                    return Some([tx, ty, water, mass]);
                }
            }
        }
        None
    }

    fn continent(&self, id: i64) -> Option<AreaHandle> {
        lookup(self.cm.table(Table::Continents), id)
    }

    fn at(&self, x: i32, y: i32) -> Option<AreaHandle> {
        self.continent(i64::from(self.cm.continent_id_at_in(self.world, TilePoint { x, y })))
    }

    pub fn info(&self, id: i64) -> Option<AreaInfo> {
        self.describe(self.continent(id))
    }

    pub fn info_at(&self, x: i32, y: i32) -> Option<AreaInfo> {
        self.describe(self.at(x, y))
    }

    fn describe(&self, area: Option<AreaHandle>) -> Option<AreaInfo> {
        let area = area?;
        let (id, category) =
            objects::inspect_continent_in(self.world, area, |c| (c.id, c.category)).unwrap_or_default();
        let tiles = objects::inspect_area_in(self.world, area, |_, t| t.set.size()).unwrap_or(0);
        Some(AreaInfo { id: i32::from(id), category, tiles })
    }

    /// A missing land mass behaves as water. The forest query emits its CNTQ
    /// record even on a tile which later fails the continent test.
    pub fn blocks_wall(&self, x: i32, y: i32) -> bool {
        self.cm.area_at_in(self.world, cm_queries::CmArea::Forest, TilePoint { x, y }).is_some()
            || self.info_at(x, y).is_none_or(|a| {
                use ContinentCategory::*;
                matches!(a.category, Some(Water | Cliff | Space))
            })
    }

    pub fn point(&self, id: i64, seed: i64) -> Option<(i32, i32)> {
        self.random_point(self.continent(id), seed)
    }

    fn random_point(&self, area: Option<AreaHandle>, seed: i64) -> Option<(i32, i32)> {
        let tiles = &objects::area_ref_in(self.world.areas(), self.world.towns(), area)?.tiles.set;
        if tiles.size() == 0 {
            return None;
        }
        let mut random = ee_base::random::URandom::new(seed as u32);
        let point = tiles.random_point(&mut || random.generate());
        Some((point.x, point.y))
    }

    /// Forests and hills use a distance cutoff. Chokes use the nearest
    /// count instead. A negative selection index wraps from the back.
    pub fn pick(
        &self,
        kind: Feature,
        [x, y]: [i32; 2],
        radius: i32,
        Selection { index, seed }: Selection,
    ) -> Option<Pick> {
        let land = self.at(x, y)?;
        let mut candidates = Vec::new();
        let total = match kind {
            Feature::Forest | Feature::Hill => {
                let (list, table) = if matches!(kind, Feature::Forest) {
                    (List::Forests, Table::Forests)
                } else {
                    (List::Hills, Table::Hills)
                };
                let point = TilePoint { x, y };
                let recording = &self.world.shared.recording;
                objects::inspect_continent_in(self.world, land, |continent| {
                    let ids = continent.lists().map_or(&[][..], |lists| lists.ids(list));
                    for &id in ids {
                        let handle = self.cm.table_at(table, usize::from(id));
                        let Some(area) = objects::area_ref_in(self.world.areas(), self.world.towns(), handle) else {
                            continue;
                        };
                        if area_ops::hull_contains(recording, &area.area, point) || {
                            let near = area_ops::closest_hull_point(recording, &area.area, point);
                            wrapping_distance_squared([near.x, near.y], [x, y]) <= radius.wrapping_mul(radius)
                        } {
                            candidates.push(handle);
                        }
                    }
                    ids.len()
                })
                .unwrap_or(0)
            }
            Feature::Choke => {
                let id = objects::inspect_continent_in(self.world, land, |c| c.id)?;
                cm_queries::choke_points(self.world, self.cm, id, false, &mut candidates);
                let count = candidates.len();
                if radius > 0 {
                    // C++ inserted in reverse order into a multimap. Keep
                    // that order for ties, computing each distance once.
                    candidates.reverse();
                    candidates.sort_by_cached_key(|&handle| {
                        let near = objects::inspect_area_in(self.world, handle, |_, t| {
                            t.set.closest_point(TilePoint { x, y })
                        })
                        .unwrap_or_default();
                        wrapping_distance_squared([near.x, near.y], [x, y])
                    });
                    candidates.truncate(radius as usize);
                }
                count
            }
        };
        let found = candidates.len();
        let point = if found == 0 {
            None
        } else {
            self.random_point(candidates[index.rem_euclid(found as i64) as usize], seed)
        };
        Some(Pick { total: total as i32, found: found as i32, point })
    }

    /// Return the largest sea's shore in reverse list order. Missing or
    /// disconnected continents differ from an adjacent but empty shore.
    pub fn water_shore(&self, x: i32, y: i32, tiles: &mut Vec<(i32, i32)>) -> Option<usize> {
        tiles.clear();
        let water_id = self.cm.largest_continent_in(self.world, Some(ContinentCategory::Water));
        let water = self.continent(i64::from(water_id));
        let land = self.at(x, y);
        if water.is_none() || land.is_none() {
            return None;
        }
        let id = objects::inspect_continent_in(self.world, land, |c| c.id)?;
        if !self.cm.adjacent(water_id as usize, usize::from(id)) {
            return None;
        }
        objects::inspect_continent_in(self.world, water, |c| {
            let shore = c.lists().map_or(&[][..], |l| l.shore());
            for p in shore.iter().rev() {
                if id == 0 || cm_queries::is_next_to_area(self.world, self.cm, *p, id) {
                    tiles.push((p.x, p.y));
                }
            }
        });
        Some(tiles.len())
    }

    /// Expand the saved shore once per tile, rank visible deep and shallow
    /// water by distance then row and column, and copy only the requested prefix.
    pub fn water_sites(
        &self,
        map: crate::world::MapView<'_>,
        [x, y]: [i32; 2],
        player: usize,
        sees_all: bool,
        st: &mut super::units_state::UnitsState,
        out: &mut [(i32, i32)],
    ) -> usize {
        let n = st.tiles.len();
        for k in 0..n {
            let (sx, sy) = st.tiles[k];
            for dy in -1..=1 {
                for dx in -1..=1 {
                    st.tiles.push((sx + dx, sy + dy));
                }
            }
        }
        st.tiles.drain(..n);
        st.tiles.sort();
        st.tiles.dedup();
        st.sites.clear();
        let (w, h) = (self.cm.width as i32, self.cm.height as i32);
        for &(tx, ty) in &st.tiles {
            if tx < 0 || ty < 0 || tx >= w || ty >= h {
                continue;
            }
            let Some(tile) = map.tile(tx as i64, ty as i64) else { continue };
            // explored, deep or shallow water
            if !(tile.visibility(player) > 0 || sees_all) || !tile.terrain_type().is_water() {
                continue;
            }
            st.sites.push((wrapping_distance_squared([tx, ty], [x, y]), ty, tx));
        }
        st.sites.sort(); // the distance, then the tile: the same order on every machine
        for (slot, &(_, ty, tx)) in out.iter_mut().zip(&st.sites) {
            *slot = (tx, ty);
        }
        out.len().min(st.sites.len())
    }
}

/// Entry zero is reserved. A Lua integer must fit the index type before
/// conversion so a large invalid id cannot alias a valid area.
pub(super) fn lookup(entries: &[Option<AreaHandle>], id: i64) -> Option<AreaHandle> {
    let index = usize::try_from(id).ok().filter(|&index| index != 0)?;
    *entries.get(index)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_and_invalid_ids_are_not_continents() {
        let areas = [111, 222, 333].map(AreaHandle::from_raw);
        for id in [i64::MIN, -1, 0, 3, (1i64 << 32) + 1, i64::MAX] {
            assert_eq!(lookup(&areas, id), None);
        }
        assert_eq!(lookup(&[], 1), None);
    }

    #[test]
    fn continent_handles_are_not_truncated() {
        let areas = [0, 12, u64::MAX].map(AreaHandle::from_raw);
        assert_eq!(lookup(&areas, 1), Some(AreaHandle::fixture(12)));
        assert_eq!(lookup(&areas, 2), AreaHandle::from_raw(u64::MAX));
    }
    const LAND: AreaHandle = AreaHandle::issued(0x8500);
    const SEA: AreaHandle = AreaHandle::issued(0x8501);

    fn fixture(x: i32) -> (crate::World, EeAStarCmRecord) {
        let mut world = crate::World::new();
        let mut cm = EeAStarCmRecord::new();
        cm.width = 2;
        cm.height = 2;
        cm.continent_ids = Some(Box::new([1, 1, 2, 2]));
        cm.flags_width = 3;
        let mut flags = Box::new([false; 9]);
        flags[7] = true;
        cm.tile_flags = Some(flags);
        cm.tables_mut().tables[Table::Continents as usize] = vec![None, Some(LAND), Some(SEA)];
        let mut land = Box::<objects::EeAStarContinentObj>::default();
        land.rec.id = 1;
        land.rec.category = Some(ContinentCategory::Land);
        land.base.tiles.set.create(&[TilePoint { x, y: 1 }]);
        land.rec.lists_mut().add_choke_point(1);
        land.rec.lists_mut().add_choke_point(2);
        // Include a missing feature in the scan cost.
        land.rec.lists_mut().add_id(List::Forests, 9);
        world.areas_mut().insert_continent_for_test(LAND, land);
        let mut water = Box::<objects::EeAStarContinentObj>::default();
        water.rec.id = 2;
        water.rec.category = Some(ContinentCategory::Water);
        water.base.tiles.set.create(&[TilePoint { x: 1, y: 1 }]);
        water.rec.lists_mut().add_shore_tile(TilePoint { x: 1, y: 0 });
        water.rec.lists_mut().add_shore_tile(TilePoint { x: 1, y: 1 });
        world.areas_mut().insert_continent_for_test(SEA, water);
        // Only the sparse tiles are used to rank chokes. Use two equally
        // distant areas on opposite sides of the origin.
        cm.tables_mut().tables[Table::ChokePoints as usize] = vec![None];
        for point in [TilePoint { x: 0, y: 1 }, TilePoint { x: 1, y: 0 }] {
            let (_, handle) = world.areas_mut().alloc(Table::ChokePoints);
            cm.tables_mut().tables[Table::ChokePoints as usize].push(Some(handle));
            objects::with_area_in(&mut world, handle, |_, tiles| tiles.set.create(&[point])).unwrap();
        }
        (world, cm)
    }

    #[test]
    fn same_area_handles_are_isolated_without_registering_a_manager() {
        let (first, cm1) = fixture(6);
        let (second, cm2) = fixture(8);
        assert!(Areas::in_world(&first).is_none());
        let a = Areas { world: &first, cm: &cm1 };
        let b = Areas { world: &second, cm: &cm2 };
        assert_eq!(a.info(1), Some(AreaInfo { id: 1, category: Some(ContinentCategory::Land), tiles: 1 }));
        assert_eq!(a.info_at(1, 0), Some(AreaInfo { id: 2, category: Some(ContinentCategory::Water), tiles: 1 }));
        assert_eq!(a.info_at(-1, 0), None);
        assert_eq!(a.point(1, 5), Some((6, 1)));
        assert_eq!(b.point(1, 5), Some((8, 1)));
        assert_eq!(a.point(1, 5), Some((6, 1)));
        assert_eq!(a.point(0, 5), None);
        assert!(a.blocks_wall(1, 0));
        assert_eq!(a.connected([0, 0], [1, 1], false), None);
        assert!(!a.cell_open(0, 0, ConnectedArea { id: 1, sea: true }));
        assert_eq!(a.shore(MapHandle::fixture(1), (1, false), [0, 0], [0, 0], 2), None);
    }

    #[test]
    fn routes_use_the_path_terrain_of_the_calling_world() {
        fn installed(land: u16) -> crate::World {
            let mut world = crate::World::new();
            let mut map = Box::new(crate::world::Map::new(1.));
            map.rts.size = 8;
            map.reserve_tiles(2);
            map.reset_grid(64);
            for x in [2, 6] {
                let (tile, _) = map.take_next_tile(0.).unwrap();
                map.set_grid_slot(x, 2, Some(tile));
            }
            world.install_map(map);
            let (key, area) = world.areas_mut().alloc(Table::PathAreas);
            let record = &mut world.areas_mut().path_area_mut(key).unwrap().rec;
            record.id = 1;
            record.land_mass = land;
            let (_, sub) = world.areas_mut().alloc(Table::PathSubSectors);
            let record = &mut world.areas_mut().sub_mut(sub).unwrap().rec;
            record.path_area_id = 1;
            record.is_stale = false;
            let mut terrain = EeAStarCmRecord::new();
            terrain.width = 8;
            terrain.height = 8;
            terrain.sub_sector_ids = Some(vec![1; 64].into());
            let tables = &mut terrain.tables_mut().tables;
            tables[Table::PathSubSectors as usize] = vec![None, Some(sub)];
            tables[Table::PathAreas as usize] = vec![None, Some(area)];
            crate::astar::pm::install_standalone(&mut world, terrain);
            world
        }
        let first = installed(4);
        let second = installed(7);
        for (world, land) in [(&first, 4), (&second, 7), (&first, 4)] {
            let areas = Areas::in_world(world).unwrap();
            let area = areas.connected([2, 2], [6, 2], false).unwrap();
            assert_eq!(area, ConnectedArea { id: land, sea: false });
            assert!(areas.cell_open(1, 0, area));
            assert_eq!(areas.connected([2, 2], [6, 2], true), None);
        }
    }

    #[test]
    fn shore_uses_visible_land_and_matches_both_region_filters() {
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.));
        let handle = world.name_map(&mut map);
        map.rts.size = 2;
        map.reserve_tiles(4);
        map.reset_grid(4);
        let mut terrain = EeAStarCmRecord::new();
        terrain.width = 2;
        terrain.height = 2;
        terrain.sub_sector_ids = Some(Box::new([1, 1, 2, 2]));
        let tables = &mut terrain.tables_mut().tables;
        tables[Table::PathSubSectors as usize].push(None);
        tables[Table::PathAreas as usize].push(None);
        // A water tile can carry the island's land id. Even when
        // it borders more water, it cannot receive land passengers.
        for (x, land, sea) in [(0, 4, 0), (1, 4, 9)] {
            let (tile, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, 0, Some(tile));
            let kind = if x == 0 { TerrainType::SAND } else { TerrainType::DEEP_WATER };
            map.tile_mut(x as i64, 0).unwrap().set_terrain_type(kind);
            let (key, area) = world.areas_mut().alloc(Table::PathAreas);
            let record = &mut world.areas_mut().path_area_mut(key).unwrap().rec;
            record.land_mass = land;
            record.water_body = sea;
            let (_, sub) = world.areas_mut().alloc(Table::PathSubSectors);
            let record = &mut world.areas_mut().sub_mut(sub).unwrap().rec;
            record.path_area_id = x as u16 + 1;
            record.is_stale = false;
            tables[Table::PathSubSectors as usize].push(Some(sub));
            tables[Table::PathAreas as usize].push(Some(area));
        }
        // Both tiles in the second row are dry, even though one
        // carries a water body id. Neither can act as a sea neighbor.
        for x in 0..2 {
            let (dry, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, 1, Some(dry));
            map.tile_mut(x as i64, 1).unwrap().set_terrain_type(TerrainType::LAND);
        }
        world.install_map(map);
        crate::astar::pm::install_standalone(&mut world, terrain);
        let areas = Areas::in_world(&world).unwrap();
        let pick = |all, filters| areas.shore(handle, (1, all), [1, 0], filters, 1);
        assert_eq!(pick(false, [0, 0]), None);
        assert_eq!(areas.shore(handle, (1, true), [1, 0], [0, 0], 0), None);
        assert_eq!(areas.shore(handle, (1, true), [0, 1], [9, 4], 0), None);
        assert_eq!(pick(true, [9, 4]), Some([0, 0, 9, 4]));
        assert_eq!(pick(true, [8, 4]), None);
        assert_eq!(pick(true, [9, 3]), None);
    }

    #[test]
    fn feature_picks_preserve_scan_cost_ties_and_negative_indices() {
        let (world, cm) = fixture(2);
        let a = Areas { world: &world, cm: &cm };
        let pick = |kind, r, index| a.pick(kind, [0, 0], r, Selection { index, seed: 9 }).unwrap();
        assert_eq!(pick(Feature::Forest, 3, 0), Pick { total: 1, found: 0, point: None });
        assert_eq!(pick(Feature::Hill, 3, 0), Pick { total: 0, found: 0, point: None });
        assert_eq!(pick(Feature::Choke, 1, 0), Pick { total: 2, found: 1, point: Some((0, 1)) });
        assert_eq!(pick(Feature::Choke, 2, -1), Pick { total: 2, found: 2, point: Some((1, 0)) });
        assert_eq!(pick(Feature::Choke, 0, 0), Pick { total: 2, found: 2, point: Some((1, 0)) });
    }

    #[test]
    fn overlapping_shore_sites_obey_fog_stable_ties_and_the_requested_limit() {
        let (mut world, cm) = fixture(2);
        let mut map = Box::new(crate::world::Map::new(1.));
        map.rts.size = 2;
        map.reserve_tiles(4);
        map.reset_grid(4);
        for (x, y, terrain) in [
            (0, 0, TerrainType::LAND),
            (0, 1, TerrainType::SHALLOW_WATER),
            (1, 0, TerrainType::DEEP_WATER),
            (1, 1, TerrainType::DEEP_WATER),
        ] {
            let (slot, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(slot));
            let tile = map.tile_mut(x as i64, y as i64).unwrap();
            tile.set_terrain_type(terrain);
            if y == 1 {
                tile.resize_visibility(1);
                tile.set_visibility_word(0, 1 << 16);
            }
        }
        world.install_map(map);
        let map = crate::world::MapView::from_world(&world).unwrap();
        let areas = Areas { world: &world, cm: &cm };
        let mut st = crate::ai::units_state::UnitsState::default();
        let mut sites = [(-1, -1); 4];
        for (all, limit, expected) in [
            (false, 4, &[(0, 1), (1, 1)][..]),
            (true, 2, &[(1, 0), (0, 1)][..]),
            (true, 4, &[(1, 0), (0, 1), (1, 1)][..]),
        ] {
            areas.water_shore(0, 0, &mut st.tiles).unwrap();
            let n = areas.water_sites(map, [0, 0], 1, all, &mut st, &mut sites[..limit]);
            assert_eq!(&sites[..n], expected);
        }
    }

    #[test]
    fn water_shore_preserves_reverse_order_and_clears_previous_results() {
        let (world, mut cm) = fixture(2);
        let mut tiles = vec![(99, 99)];
        assert_eq!(Areas { world: &world, cm: &cm }.water_shore(0, 0, &mut tiles), Some(2));
        assert_eq!(tiles, [(1, 1), (1, 0)]);
        cm.tile_flags = None;
        assert_eq!(Areas { world: &world, cm: &cm }.water_shore(0, 0, &mut tiles), None);
        assert!(tiles.is_empty());
    }
}
