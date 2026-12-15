//! The continent manager's inline lookups the C++ header wrote out (ee/EEAIContinentManager.h: the tile and unit
//! overloads of GetContinentID, GetContinentAt, GetPathSector, GetPathSubSectorID, GetPathSubSectorAt, the area
//! lookups by a unit, CanGetToUnit) and the list fillers of its members that hand back vectors (the adjacent ids,
//! the choke points, the tiles next to an area): each member is now one call of these. A unit is its handle, read
//! through the world's views (its tile); none of these writes a capture record of its own (the CNTQ records are
//! the queries' they call, in the order the C++ called them).

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable};
use crate::astar::cm_queries::{self, CmArea};
use crate::astar::continent_grid::EePoint;

/// A unit's tile (the C++ `ee_astar_unit_tile`).
fn unit_tile(unit: u64) -> (i32, i32) {
    let t = cm_queries::unit_tile(unit);
    (t.x as i32, t.y as i32)
}

impl EeAStarCmRecord {
    /// The continent of id `id` (`GetContinentAt`'s second half): 0 for id 0 or past the table.
    pub fn continent_of_id(&self, id: u16) -> u64 {
        if id == 0 {
            0
        } else {
            self.table_at(EeAStarCmTable::Continents, id as usize)
        }
    }

    /// The path sector at tile (x, y) (`GetPathSector(tile)`): 0 off the map.
    pub fn sector_at(&self, x: i32, y: i32) -> u64 {
        self.sector_index(x, y).map_or(0, |i| self.table_at(EeAStarCmTable::PathSectors, i))
    }

    /// The sub sector of id `id` (`GetPathSubSectorAt`'s second half): 0 for id 0.
    pub fn sub_sector_of_id(&self, id: u16) -> u64 {
        if id == 0 {
            0
        } else {
            self.table_at(EeAStarCmTable::PathSubSectors, id as usize)
        }
    }

    /// `GetContinentID(unit)`: the id at the unit's tile (0 off the grid).
    pub fn unit_continent_id(&self, unit: u64) -> u16 {
        let (x, y) = unit_tile(unit);
        self.continent_id_at(x, y)
    }

    /// `GetContinentAt(x, y)`: the continent at the tile (0 if none).
    pub fn continent_at(&self, x: i32, y: i32) -> u64 {
        self.continent_of_id(self.continent_id_at(x, y))
    }

    /// `GetContinentAt(unit)`: the continent at the unit's tile (0 off the grid or none).
    pub fn unit_continent_at(&self, unit: u64) -> u64 {
        let (x, y) = unit_tile(unit);
        self.continent_at(x, y)
    }

    /// `GetContinent(unit, kind)`: the region id of kind `kind` at the unit's tile (with its CNTQ record).
    pub fn unit_region_id(&self, unit: u64, kind: i32) -> u16 {
        let (x, y) = unit_tile(unit);
        self.region_id(x, y, kind)
    }

    /// The area lookups by a unit (`GetChokePointAt`, `GetForestAt`, `GetPathAreaAt` of a unit) at its tile.
    pub fn unit_area_at(&self, kind: CmArea, unit: u64) -> u64 {
        let (x, y) = unit_tile(unit);
        self.area_at(kind, x, y)
    }

    /// `GetPathSubSectorAt(x, y)`: the sub sector at the tile (0 if none).
    pub fn sub_sector_at(&self, x: i32, y: i32) -> u64 {
        self.sub_sector_of_id(self.sub_sector_id_at(x, y))
    }
}

/// `CanGetToUnit(unit, target)`: `CanGetTo(unit, the target's tile)`.
#[cfg(not(test))]
pub fn can_get_to_unit(unit: u64, target: u64) -> bool {
    let (x, y) = unit_tile(target);
    // SAFETY: live unit handle
    crate::astar::cm_unit::can_get_to_unit(unit, x, y)
}

/// `EEAIContinentManager::Clear(map)` of the registered manager: with the world's influence region size (0 without
/// the table; was EEAIContinentSave.cpp's).
///
/// # Safety
/// As [`cm_passes::clear`](crate::astar::cm_passes::clear).
#[cfg(not(test))]
pub fn clear_world(owner: &dyn crate::world::game_hooks::GameWorld, map: u64) {
    crate::astar::cm_passes::clear(owner, map);
}

/// `EEAIContinentManager::BuildRegions(map)` of the registered manager: the world's region size; the continent ids
/// are kept but in a small game (the map's `mL195610` under 0x4b, under 5 players and a population limit under
/// 1000).
///
/// # Safety
/// As [`cm_passes::build_regions`](crate::astar::cm_passes::build_regions); `map` is the live `EEMap*`.
#[cfg(not(test))]
pub fn build_regions_world(owner: &dyn crate::world::game_hooks::GameWorld, map: u64) {
    let (inputs, ids) = owner.inspect(crate::scenario::entry::region_inputs);
    crate::astar::cm_passes::build_regions(owner, map, &inputs, &ids);
}

use super::cm_passes::RegionOwner;
use crate::cp::herd::{AreaBounds, AreaHost, EeHerdPoint, EeHerdRect};

/// Sparse runs must outlive the borrow because the random stream's observer
/// can delete or change the source area on the first draw.
fn tile_set(world: &crate::World, area: u64) -> Option<ee_base::sparse::set::SparseArray> {
    let tiles = &super::objects::area_ref_in(world.areas(), world.towns(), area)?.tiles.set;
    (tiles.size() > 0).then(|| tiles.clone())
}

/// Exploration goals only select continents. Their context does not yet carry
/// a simulation owner. Snapshot the selected continent after the choice draw.
#[cfg(not(test))]
pub(crate) fn continent_point(area: u64) -> EeHerdPoint {
    let (set, random) = crate::world::game_hooks::with_world(|w| (tile_set(w, area), w.shared.random.clone()));
    let point = area_random_point(set, || random.generate());
    EeHerdPoint::new(point.x, point.y)
}

struct HullSample<'a> {
    session: RegionOwner<'a>,
    area: u64,
    random: &'a ee_base::random::RandomStream,
}
impl AreaBounds for HullSample<'_> {
    fn hull_bounds(&mut self) -> EeHerdRect {
        self.session.inspect(|w| {
            let b = super::objects::area_ref_in(w.areas(), w.towns(), self.area)
                .map(|a| a.area.hull_bounds)
                .unwrap_or_default();
            EeHerdRect { mBottom: b.bottom, mLeft: b.left, mRight: b.right, mTop: b.top }
        })
    }
    fn random_long(&mut self, min: i32, max: i32) -> i32 {
        self.random.generate_int(min, max)
    }
    fn map_tile(&mut self, x: i32, y: i32) -> bool {
        self.session.inspect(|w| w.map().and_then(|m| m.tile(i64::from(x), i64::from(y))).is_some())
    }
    fn hull_contains(&mut self, x: i32, y: i32) -> bool {
        self.session.inspect(|w| super::area_ops::hull_contains_in(w, self.area, super::hull::EeHullPoint::new(x, y)))
    }
}
impl AreaHost for HullSample<'_> {
    fn has_map(&mut self) -> bool {
        self.session.inspect(|w| w.map().is_some())
    }
    fn base_point(&mut self) -> EeHerdPoint {
        let set = self.session.inspect(|w| tile_set(w, self.area));
        let p = area_random_point(set, || self.random.generate());
        EeHerdPoint::new(p.x, p.y)
    }
}

/// Towns and herds use the same hull sampler. Only rectangles require a
/// second lookup after a draw to check the eligible map tiles.
pub fn sample_point(owner: &dyn crate::world::game_hooks::GameWorld, area: u64) -> EeHerdPoint {
    use super::objects::AreaKind;
    let session = RegionOwner(owner);
    let (random, kind, set) = session.inspect(|w| {
        let kind = w.areas().area_kind_of(area).or_else(|| w.towns().contains(area).then_some(AreaKind::Town));
        let set = match kind {
            Some(AreaKind::Herd | AreaKind::Town) => None,
            _ => tile_set(w, area),
        };
        (w.shared.random.clone(), kind, set)
    });
    if matches!(kind, Some(AreaKind::Herd | AreaKind::Town)) {
        return crate::cp::herd::random_area_point(&mut HullSample { session, area, random: &random });
    }
    let first = area_random_point(set, || random.generate());
    if kind == Some(AreaKind::Cm(crate::astar::cm::EeAStarCmTable::RectangleAreas)) {
        let tiles = session.inspect(|w| rect_candidates(w, area, first));
        if let Some(p) = rect_on_map_point(tiles, |min, max| random.generate_int(min, max)) {
            return EeHerdPoint::new(p.x, p.y);
        }
    }
    EeHerdPoint::new(first.x, first.y)
}

pub(super) fn area_random_point(
    set: Option<ee_base::sparse::set::SparseArray>,
    mut draw: impl FnMut() -> f32,
) -> crate::astar::hull::EeHullPoint {
    let point = set.map(|set| set.random_point(&mut draw)).unwrap_or_default();
    crate::astar::hull::EeHullPoint::new(point.x, point.y)
}

/// Resolve the map and area together. Only a failed first pick needs the
/// whole point list, in reverse BuildPointList order for the shuffle.
pub(super) fn rect_candidates(world: &crate::World, area: u64, first: crate::astar::hull::EeHullPoint) -> Vec<EePoint> {
    let mut points = Vec::new();
    let Some(map) = world.map() else { return points };
    if map.tile(i64::from(first.x), i64::from(first.y)).is_some() {
        return points;
    }
    if let Some(record) = crate::astar::objects::area_ref_in(world.areas(), world.towns(), area) {
        record.tiles.set.points(crate::astar::sparse::PointList::All(1), &mut points);
        points.retain(|p| map.tile(i64::from(p.x), i64::from(p.y)).is_some());
        points.reverse();
    }
    points
}

/// Shuffle eligible tiles only after releasing the map borrow.
pub(super) fn rect_on_map_point(mut tiles: Vec<EePoint>, random: impl FnMut(i32, i32) -> i32) -> Option<EePoint> {
    crate::units::uu_direct::ai_random_shuffle(&mut tiles, random);
    tiles.first().copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> EeAStarCmRecord {
        EeAStarCmRecord::new()
    }

    #[test]
    fn the_rectangles_point_is_a_shuffled_on_map_tile() {
        let p = |x, y| EePoint { x, y };
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.mSize = 5;
        map.rts.mU19561C = 5;
        map.reserve_tiles(25);
        map.reset_grid(25);
        for x in [1, 2, 4] {
            let (idx, _) = map.take_next_tile(0.0).unwrap();
            map.set_grid_slot(x, 1, Some(idx));
        }
        world.install_map(map);
        let (_, h) = world.towns_mut().alloc_town(0);
        world.towns_mut().get_mut(h).unwrap().area.tiles.set.create(&[p(1, 1), p(2, 1), p(3, 1), p(4, 1)]);
        let candidates = rect_candidates(&world, h, crate::astar::hull::EeHullPoint::new(3, 1));
        assert_eq!(candidates, [p(1, 1), p(2, 1), p(4, 1)]);
        // the on-map tiles from the back: (1,1), (2,1), (4,1); draws (0, 1) -> 0, (0, 2) -> 2
        let mut draws = vec![];
        let got = rect_on_map_point(candidates, |a, b| {
            draws.push((a, b));
            if b == 2 {
                2
            } else {
                0
            }
        });
        assert_eq!(draws, vec![(0, 1), (0, 2)]);
        // [(1,1),(2,1),(4,1)] -> swap(1,0) -> [(2,1),(1,1),(4,1)] -> swap(2,2) -> first (2,1)
        assert_eq!(got, Some(p(2, 1)));
        let first = crate::astar::hull::EeHullPoint::new(1, 1);
        let none = rect_candidates(&world, h, first);
        assert_eq!(rect_on_map_point(none, |_, _| panic!("no shuffle on a valid first tile")), None);
    }

    #[test]
    fn specialized_areas_can_draw_from_their_base_without_recursion() {
        use crate::astar::objects;
        let town = objects::new_town_storage(0);
        let herd = objects::new_herd(9);
        for h in [town, herd] {
            objects::with_area(h, |_, tiles| tiles.set.create(&[EePoint { x: 6, y: 11 }]));
            let picked = sample_point(&crate::astar::cm_passes::Fixture, h);
            assert_eq!((picked.mX, picked.mY), (6, 11));
        }
        objects::delete_town_storage(town);
        objects::delete_herd_storage(herd);
    }

    #[test]
    fn random_draw_can_reenter_and_free_the_source_area() {
        let h = crate::astar::objects::new_object(EeAStarCmTable::RectangleAreas);
        crate::astar::objects::with_area(h, |_, tiles| tiles.set.create(&[EePoint { x: 2, y: 7 }]));
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        };
        let owner = crate::astar::cm_passes::Fixture;
        let random = RegionOwner(&owner).inspect(|w| w.shared.random.clone());
        let draws = Arc::new(AtomicUsize::new(0));
        let observed = draws.clone();
        random.set_trace(Some(Arc::new(move |_, _| {
            if observed.fetch_add(1, Ordering::Relaxed) == 0 {
                crate::astar::objects::free_object(h);
            }
        })));
        let picked = sample_point(&owner, h);
        assert_eq!((picked.mX, picked.mY), (2, 7));
        let before = draws.load(Ordering::Relaxed);
        assert!(before > 0);
        let missing = sample_point(&owner, h);
        random.set_trace(None);
        assert_eq!((missing.mX, missing.mY), (0, 0));
        assert_eq!(draws.load(Ordering::Relaxed), before);
    }

    #[test]
    fn lookups_of_an_empty_manager_are_none() {
        let r = record();
        assert_eq!(r.continent_id_at(3, 4), 0);
        assert_eq!(r.continent_at(-1, 4), 0);
        assert_eq!(r.sector_at(0, 0), 0);
        assert_eq!(r.sub_sector_id_at(0, 0), 0);
        assert_eq!(r.sub_sector_at(0, 0), 0);
    }

    #[test]
    fn ids_of_a_table_entry() {
        let mut r = record();
        r.tables_mut().tables[EeAStarCmTable::Continents as usize].resize(3, 0);
        r.tables_mut().tables[EeAStarCmTable::Continents as usize][2] = 0x50;
        assert_eq!(r.continent_of_id(2), 0x50);
        assert_eq!(r.continent_of_id(0), 0);
        assert_eq!(r.continent_of_id(7), 0);
        assert_eq!(r.sub_sector_of_id(0), 0);
    }
}
