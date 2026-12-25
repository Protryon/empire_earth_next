//! The continent manager's queries and changes as its callers make them (was EEAIContinentManager.cpp): each one
//! its CNTQ record (cm_capture.rs) around the record's lookups (cm_query.rs, cm_io.rs, cm_repair.rs). The C++
//! class's members are inline forwarders to these (ee/EEAIContinentManager.h); a unit is passed as its handle and
//! read through the world's views (its id, its tile).

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable};
use crate::astar::cm_capture::{self as cap, Query};
use crate::astar::cm_query;
use crate::astar::cm_query::PathRegion;
use crate::astar::continent_grid::TilePoint;
use crate::astar::hull::EeHullPoint;
use crate::astar::kinds::{AreaType, ContinentCategory};
use crate::astar::manager;
use crate::astar::objects;
use crate::game_ids::ResourceType;
use crate::ids::{AreaHandle, AreaRef, UnitHandle};

/// A unit's id (-1 for none) and tile (`tile_x`, `tile_y`) read from `w`.
pub(crate) fn unit_facts_in(w: &crate::World, unit: Option<UnitHandle>) -> (i64, i32, i32) {
    w.units().get_by_handle(unit).map_or((-1, 0, 0), |u| {
        let [x, y] = u.rts.tile_or_far();
        (i64::from(u.rts.unit_id), x, y)
    })
}

/// Resolve the manager and its forest from the same world as the tile.
pub fn forest_at_in(world: &crate::World, pt: TilePoint) -> Option<AreaHandle> {
    super::world_view::search_terrain(world).expect("installed continent manager").area_at_in(world, CmArea::Forest, pt)
}

/// Which area a tile or unit lookup asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmArea {
    /// `GetChokePointAt`
    ChokePoint,
    /// `GetForestAt`
    Forest,
    /// `GetHillAt`
    Hill,
    /// `GetPathAreaAt`
    PathArea,
}

fn pairs(p: &[EeHullPoint]) -> Vec<(i32, i32)> {
    p.iter().map(|t| (t.x, t.y)).collect()
}

/// `GetConnectedIDs` (`with_self`) / `GetAdjacentIDs`: the continents adjacent to `id`.
pub fn adjacent_ids(r: &EeAStarCmRecord, id: u16, with_self: bool) -> Vec<u16> {
    let mut q = Query::new(r, if with_self { cap::Kind::ConnectedIds } else { cap::Kind::AdjacentIds });
    q.i(id as i64);
    let ids = if (id as i32) < r.flags_width { r.adjacent_ids(id, with_self) } else { Vec::new() };
    q.shorts(&ids);
    ids
}

/// `HasShoreTile(tiles)`.
pub fn has_shore_tile(r: &EeAStarCmRecord, tiles: &[EeHullPoint]) -> bool {
    let mut q = Query::new(r, cap::Kind::HasShoreTile);
    q.points(&pairs(tiles));
    let result = tiles.iter().any(|&t| r.tables().is_shore(t));
    q.i(result as i64);
    result
}

/// `InSameContinent(first, second)`: the two units' tiles have one continent id.
pub fn in_same_continent(
    world: &crate::World,
    r: &EeAStarCmRecord,
    first: Option<UnitHandle>,
    second: Option<UnitHandle>,
) -> bool {
    let mut q = Query::new(r, cap::Kind::InSameContinent);
    let ((a, ax, ay), (b, bx, by)) = (unit_facts_in(world, first), unit_facts_in(world, second));
    q.i(a);
    q.i(b);
    let result = r.continent_id_at_in(world, TilePoint { x: ax, y: ay })
        == r.continent_id_at_in(world, TilePoint { x: bx, y: by });
    q.i(result as i64);
    result
}

/// `InSameArea(tiles, kind)`.
pub fn in_same_area(world: &crate::World, r: &EeAStarCmRecord, tiles: &[EeHullPoint], kind: PathRegion) -> bool {
    let mut q = Query::new(r, cap::Kind::InSameArea);
    q.points(&pairs(tiles));
    q.i(kind as i64);
    let result = cm_query::in_same_area(world, r, tiles, kind);
    q.i(result as i64);
    result
}

/// `GetChokePoints(out, id, clear)`: continent `id`'s choke points (every one for 0) appended to `out`.
pub fn choke_points(
    world: &crate::World,
    r: &EeAStarCmRecord,
    id: u16,
    clear: bool,
    out: &mut Vec<Option<AreaHandle>>,
) {
    if clear {
        out.clear();
    }
    let mut q = Query::new(r, cap::Kind::ChokePoints);
    q.i(id as i64);
    q.i(clear as i64);
    q.i(out.len() as i64);
    out.extend(cm_query::choke_points_in(world, r, id));
    q.areas_in(world, out);
}

/// `AreConnected(first, second, flags)`.
pub fn are_connected(world: &crate::World, first: Option<AreaHandle>, second: Option<AreaHandle>, flags: i32) -> bool {
    let mut q = Query::in_world(world, cap::Kind::Connected);
    q.area_in(world, first.map(Into::into));
    q.area_in(world, second.map(Into::into));
    q.i(flags as i64);
    let result = cm_query::are_connected(world.areas(), first, second, flags);
    q.i(result as i64);
    result
}

/// `GetPathSubSectorAt(unit)`: the sub sector at the unit's tile.
pub fn sub_sector_at(world: &crate::World, r: &EeAStarCmRecord, unit: Option<UnitHandle>) -> Option<AreaHandle> {
    let mut q = Query::new(r, cap::Kind::SubSectorAt);

    let (id, x, y) = unit_facts_in(world, unit);
    let h = r.sub_sector_at_in(world, TilePoint { x, y });
    let sub_id = world.areas().sub(h).map_or(-1, |s| i64::from(s.id));

    q.i(id);
    q.i(sub_id);
    h
}

/// `GetTilesNextTo(x, y, out, id)` without a CNTQ scope (its CNTN record): whether tile (x, y) is on continent
/// `id` or on an adjacent one with a neighbour tile on `id`; `out` gets those neighbours.
pub fn tiles_next_to(
    world: &crate::World,
    r: &EeAStarCmRecord,
    x: i32,
    y: i32,
    id: u16,
    out: &mut Vec<TilePoint>,
) -> bool {
    // the matrix's flags_width x flags_width entries
    let flags: &[bool] = r.tile_flags.as_deref().map_or(&[], |g| {
        let n = (r.flags_width * r.flags_width) as usize;
        g.get(..n).unwrap_or(g)
    });
    let result = manager::tiles_next_to(
        x as i32,
        y as i32,
        id,
        r.width as u32,
        r.height as u32,
        flags,
        r.flags_width as i32,
        &mut |tx, ty| r.continent_id_at_in(world, TilePoint { x: tx as i32, y: ty as i32 }),
        out,
    );
    let tiles: Vec<(i32, i32)> = out.iter().map(|p| (p.x as i32, p.y as i32)).collect();
    cap::next_to(r, x, y, id, result, &tiles);
    result
}

/// `IsNextToArea(x, y, id)`.
pub fn is_next_to_area(world: &crate::World, r: &EeAStarCmRecord, x: i32, y: i32, id: u16) -> bool {
    let mut q = Query::new(r, cap::Kind::NextToArea);
    q.i(x as i64);
    q.i(y as i64);
    q.i(id as i64);
    let mut tiles = Vec::new();
    let result = tiles_next_to(world, r, x, y, id, &mut tiles);
    q.i(result as i64);
    result
}

/// `RepairPathArea(tile)`.
pub(super) fn repair_path_area(world: &mut crate::World, r: &mut EeAStarCmRecord, tile: TilePoint) -> Query {
    let mut q = Query::new(r, cap::Kind::RepairPathArea);
    q.tile(tile.x as i64, tile.y as i64);
    crate::astar::cm_repair::repair_path_area(world, r, tile.x, tile.y);
    q.state_in(world, r);
    q
}

/// `RemoveForestTile(unit)`: once no wood with resources is left on the unit's tile, the tile leaves its forest.
pub fn remove_forest_tile(world: &mut crate::World, r: &mut EeAStarCmRecord, unit: Option<UnitHandle>) {
    let mut q = Query::new(r, cap::Kind::RemoveForestTile);

    let (id, x, y) = unit_facts_in(world, unit);
    let tile = crate::world::MapView::from_world(world).and_then(|m| m.tile(i64::from(x), i64::from(y)));
    let remaining = tile.is_some_and(|tl| {
        crate::astar::world_view::tile_resource_kind_in(world, Some(tl)) != 0
            && tl.units_in(world).flatten().any(|u| {
                u.class_in(world).is_some_and(|c| c.unit_class().fields.resource_type == ResourceType::WOOD)
                    && u.resource_amount() > 0
            })
    });

    q.i(id);
    if unit.is_some() {
        q.tile(x as i64, y as i64);
    }
    cm_query::remove_forest_tile(world, r, x, y, !remaining);
    q.state_in(world, r);
}

/// `RemoveSectorTiles(sector)`: its pending tiles dropped using the owning `areas` table.
pub fn remove_sector_tiles_in(areas: &objects::AreaTable, r: &mut EeAStarCmRecord, sector: Option<AreaHandle>) {
    if let Some(id) = areas.sector(sector).map(|s| s.id) {
        r.tables_mut().remove_sector_tiles(id);
    }
}

impl EeAStarCmRecord {
    /// The area lookups by a tile in `world` (`GetChokePointAt`, `GetForestAt`, `GetHillAt`, `GetPathAreaAt`),
    /// with their CNTQ records.
    pub fn area_at_in(&self, world: &crate::World, area: CmArea, pt: TilePoint) -> Option<AreaHandle> {
        self.area_query(world, area, pt).0
    }

    /// Return the completed query so a multi-tile pass can release its borrow
    /// before committing the record and continue at the next tile.
    pub(super) fn area_query(&self, world: &crate::World, area: CmArea, pt: TilePoint) -> (Option<AreaHandle>, Query) {
        let mut q = Query::new(
            self,
            match area {
                CmArea::ChokePoint => cap::Kind::ChokePointAt,
                CmArea::Forest => cap::Kind::ForestAt,
                CmArea::Hill => cap::Kind::HillAt,
                CmArea::PathArea => cap::Kind::PathAreaAt,
            },
        );
        q.tile(pt.x as i64, pt.y as i64);
        let result = match area {
            CmArea::ChokePoint => cm_query::choke_point_at_in(world, self, pt),
            CmArea::Forest => cm_query::forest_at_in(world, self, pt),
            CmArea::Hill => cm_query::hill_at_in(world, self, pt),
            CmArea::PathArea => cm_query::path_area_at_in(world, self, pt),
        };
        q.area_in(world, result.map(Into::into));
        (result, q)
    }

    /// `GetContinentCenter(id)`: its hull's center, (0, 0) for an unknown id.
    pub fn continent_center_in(&self, world: &crate::World, id: u16) -> EeHullPoint {
        let mut q = Query::new(self, cap::Kind::ContinentCenter);
        q.i(id as i64);
        let p = match self.table_at(EeAStarCmTable::Continents, id as usize) {
            None => EeHullPoint::default(),
            Some(c) => objects::area_ref_in(world.areas(), world.towns(), c).map_or_default(|a| a.area.hull_center),
        };
        q.tile(p.x as i64, p.y as i64);
        p
    }

    /// `GetContinentTiles(id, out)`: continent `id`'s tiles (the caller's list is rebuilt from them), none for an
    /// unknown id (`before`, the caller's list, is then kept: the capture notes it).
    pub fn continent_tiles_in(&self, world: &crate::World, id: u16, before: &[EeHullPoint]) -> Option<Vec<TilePoint>> {
        let mut q = Query::new(self, cap::Kind::ContinentTiles);
        q.i(id as i64);
        q.i(before.len() as i64);
        let c = self.table_at(EeAStarCmTable::Continents, id as usize);
        if c.is_none() {
            q.points(&pairs(before));
            return None;
        }
        let mut points = Vec::new();
        if let Some(area) = objects::area_ref_in(world.areas(), world.towns(), c) {
            area.tiles.set.points(crate::astar::sparse::PointList::All(1), &mut points);
        }
        q.points(&points.iter().map(|p| (p.x as i32, p.y as i32)).collect::<Vec<_>>());
        Some(points)
    }

    /// `GetLargestContinent(category)`, of any category for `None`.
    pub fn largest_continent_in(&self, world: &crate::World, category: Option<ContinentCategory>) -> i32 {
        let mut q = Query::new(self, cap::Kind::LargestContinent);
        q.i(category.map_or(0, |c| c as i64));
        let result = cm_query::largest_continent_in(world, self, category) as i32;
        q.i(result as i64);
        result
    }

    /// `GetContinent(tile, region)` in `world`: the region id of the tile's path area.
    pub fn region_id_in(&self, world: &crate::World, pt: TilePoint, region: PathRegion) -> u16 {
        let mut q = Query::new(self, cap::Kind::Continent);
        q.tile(pt.x as i64, pt.y as i64);
        q.i(region as i64);
        let result = cm_query::region_id_at_in(world, self, pt, region);
        q.i(result as i64);
        result
    }

    /// The candidate list belongs to the current world. Leave the query
    /// open until the RNG observer has run and the selected identity is read.
    pub(super) fn random_area_in(&self, world: &crate::World, kind: AreaType, continent: u16) -> (Vec<AreaRef>, Query) {
        let mut q = Query::new(self, cap::Kind::RandomArea);
        q.i(kind as i64);
        q.i(continent as i64);
        (cm_query::matching_areas_in(world, self, kind, continent), q)
    }

    pub(super) fn random_continent_in(
        &self,
        world: &crate::World,
        category: ContinentCategory,
    ) -> (Vec<AreaHandle>, Query) {
        let mut q = Query::new(self, cap::Kind::RandomContinent);
        q.i(category as i64);
        (cm_query::matching_continents_in(world, self, Some(category)), q)
    }

    /// `AddArea(area)`: the serial table gets the area under its serial.
    pub fn add_area_handle_in(&mut self, world: &crate::World, area: AreaRef) {
        if let Some(serial) = objects::area_ref_in(world.areas(), world.towns(), area).map(|a| a.area.serial) {
            self.tables_mut().add_area(serial, area);
        }
    }

    /// `RemoveArea(area)`: its serial leaves the table; whether it was there.
    pub fn remove_object_area_in(&mut self, world: &crate::World, area: AreaRef) -> bool {
        objects::area_ref_in(world.areas(), world.towns(), area)
            .is_some_and(|a| self.tables_mut().remove_area(a.area.serial))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_region_handles_survive_a_draw_that_deletes_the_source() {
        use crate::astar::cm_inline::{sample_for_test, AreaSample, TerrainRegion};
        use crate::cp::herd::EeHerdPoint;
        use std::sync::Arc;
        let cell = Arc::new(crate::world::game_hooks::TestOwner::default());
        let owner: &dyn crate::world::game_hooks::GameWorld = cell.as_ref();
        let handle = owner.update(|world| {
            let mut land = Box::<objects::EeAStarContinentObj>::default();
            land.rec.category = Some(ContinentCategory::Cliff);
            land.base.area.area_type = Some(AreaType::Hill);
            land.base.tiles.set.create(&[TilePoint { x: 2, y: 4 }]);
            let handle = objects::publish_in(world, objects::AreaPayload::Continent(land));
            {
                let manager = crate::astar::world_view::install_manager(world);
                manager.tables_mut().tables[EeAStarCmTable::Continents as usize] = vec![None, Some(handle)];
                manager.tables_mut().add_area(1, handle);
            }
            handle
        });
        // One draw selects the terrain, then the sparse column, run and tile.
        owner.update(|world| world.restore_gameplay_seed(91));
        let sampled = sample_for_test(owner, AreaSample::terrain(TerrainRegion::Hill));
        assert_eq!(sampled, Some(EeHerdPoint::new(2, 4)));
        let mut expected = ee_base::random::URandom::new(91);
        for _ in 0..4 {
            expected.next_in_series();
        }
        assert_eq!(owner.inspect(|w| w.gameplay_seed()), expected.seed);
        let draw = |region| sample_for_test(owner, AreaSample::terrain(region));
        assert_eq!(draw(TerrainRegion::Hill), Some(EeHerdPoint::new(2, 4)));
        owner.update(|world| {
            world.observe_draws(move |_, world| {
                world.areas_mut().free_by_handle(handle);
            });
        });
        assert_eq!(draw(TerrainRegion::Cliff), Some(EeHerdPoint::new(0, 0)));
        let before = owner.update(|world| {
            world.ignore_draws();
            world.gameplay_seed()
        });
        assert_eq!(draw(TerrainRegion::Cliff), None);
        assert_eq!(draw(TerrainRegion::Hill), None);
        assert_eq!(owner.inspect(|w| w.gameplay_seed()), before);
    }

    #[test]
    fn same_continent_uses_the_supplied_unit_table_and_grid() {
        let mut world = crate::World::new();
        let mut manager = EeAStarCmRecord::new();
        manager.width = 2;
        manager.height = 2;
        manager.continent_ids = Some(Box::new([1, 1, 2, 2]));
        let mut one = Box::new(crate::world::Unit::new(false));
        one.rts.tile_xy = Some([0, 0]);
        let (_, first) = world.units_mut().insert(one, false);
        let mut other = Box::new(crate::world::Unit::new(false));
        other.rts.tile_xy.get_or_insert_default()[0] = 1;
        let (id, second) = world.units_mut().insert(other, false);
        assert!(!in_same_continent(&world, &manager, Some(first), Some(second)));
        world.units_mut().get_mut(id).unwrap().rts.tile_xy.get_or_insert_default()[0] = 0;
        assert!(in_same_continent(&world, &manager, Some(first), Some(second)));
    }
}
