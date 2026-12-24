//! Continent and area queries. Preserve reverse traversal and query capture order.
#![allow(clippy::unnecessary_cast)]

use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable};
use crate::astar::cm_io;
use crate::astar::continent::EeAStarContinentList;
use crate::astar::hull::EeHullPoint;
use crate::astar::kinds::{AreaType, ContinentCategory};
use crate::astar::objects;
use crate::astar::queries::{self, EeContinentSize};
use crate::ids::{AreaHandle, AreaRef};

/// Which connected region to read from a path area. Discriminants are the CNTQ and AREA capture codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathRegion {
    WaterBody = 1,
    LandMass = 2,
    Space = 3,
    Surface = 4,
}

/// The first of `ids` (walked from the last) whose object in table `t` contains `pt` in `world`.
fn first_containing_in(
    world: &crate::World,
    r: &EeAStarCmRecord,
    t: EeAStarCmTable,
    ids: &[usize],
    pt: crate::astar::continent_grid::TilePoint,
) -> Option<AreaHandle> {
    ids.iter().rev().filter_map(|&id| r.table_at(t, id)).find(|&h| crate::astar::cm_host::contains_in(world, h, pt))
}

fn continent_list_in(world: &crate::World, c: Option<AreaHandle>, list: EeAStarContinentList) -> Vec<usize> {
    world
        .areas()
        .continent(c)
        .and_then(|o| o.rec.lists())
        .map_or_else(Vec::new, |l| l.ids(list).iter().map(|&v| v as usize).collect())
}

/// `GetChokePointAt(tile)` in `world`: a choke point of the tile's land continent that contains it.
pub fn choke_point_at_in(
    world: &crate::World,
    r: &EeAStarCmRecord,
    pt: crate::astar::continent_grid::TilePoint,
) -> Option<AreaHandle> {
    let c = r.continent_at_in(world, pt);
    let ids: Vec<usize> = world.areas().continent(c).and_then(|o| {
        (o.rec.category == Some(ContinentCategory::Land))
            .then(|| o.rec.lists().map_or_else(Vec::new, |l| l.choke_points().iter().map(|&v| v as usize).collect()))
    })?;
    first_containing_in(world, r, EeAStarCmTable::ChokePoints, &ids, pt)
}

/// `GetChokePoints(id)` in `world`: continent `id`'s choke points (from its last), or every one (from the last) for id 0.
pub fn choke_points_in(world: &crate::World, r: &EeAStarCmRecord, id: u16) -> Vec<Option<AreaHandle>> {
    let c = r.table_at(EeAStarCmTable::Continents, id as usize);
    if c.is_some() {
        let ids: Vec<i32> = objects::inspect_continent_in(world, c, |rec| {
            rec.lists().map_or(Vec::new(), |l| l.choke_points().to_vec())
        })
        .unwrap_or_default();
        ids.iter().rev().map(|&i| r.table_at(EeAStarCmTable::ChokePoints, i as usize)).filter(Option::is_some).collect()
    } else if id == 0 {
        r.tables().tables[EeAStarCmTable::ChokePoints as usize].iter().rev().copied().filter(Option::is_some).collect()
    } else {
        Vec::new()
    }
}

/// `GetForestAt(tile)` / `GetHillAt(tile)` in `world`: the tile's continent's forest (hill) that contains it.
pub fn forest_at_in(
    world: &crate::World,
    r: &EeAStarCmRecord,
    pt: crate::astar::continent_grid::TilePoint,
) -> Option<AreaHandle> {
    let ids = continent_list_in(world, r.continent_at_in(world, pt), EeAStarContinentList::Forests);
    first_containing_in(world, r, EeAStarCmTable::Forests, &ids, pt)
}

pub fn hill_at_in(
    world: &crate::World,
    r: &EeAStarCmRecord,
    pt: crate::astar::continent_grid::TilePoint,
) -> Option<AreaHandle> {
    let ids = continent_list_in(world, r.continent_at_in(world, pt), EeAStarContinentList::Hills);
    first_containing_in(world, r, EeAStarCmTable::Hills, &ids, pt)
}

/// `EEAIContinent::GetPathAreaAt` in `world`: its path areas (from the last) holding `pt`.
pub fn continent_path_area_at_in(
    world: &crate::World,
    r: &EeAStarCmRecord,
    c: Option<AreaHandle>,
    pt: crate::astar::continent_grid::TilePoint,
) -> Option<AreaHandle> {
    first_containing_in(
        world,
        r,
        EeAStarCmTable::PathAreas,
        &continent_list_in(world, c, EeAStarContinentList::PathAreas),
        pt,
    )
}

/// `EEAIPathSector::GetPathAreaAt` in `world`: the sector's path areas (from the last) holding `pt`.
pub fn sector_path_area_at_in(
    world: &crate::World,
    r: &EeAStarCmRecord,
    s: Option<AreaHandle>,
    pt: crate::astar::continent_grid::TilePoint,
) -> Option<AreaHandle> {
    let ids: Vec<usize> = world
        .areas()
        .sector(s)
        .map_or_else(Vec::new, |sec| sec.lists.path_area_ids.iter().map(|&v| v as usize).collect());
    first_containing_in(world, r, EeAStarCmTable::PathAreas, &ids, pt)
}

/// `GetPathAreaAt(tile)` in `world`: its sub sector's area when that is current, else found through the path sector
/// (through the continent while repairing); none off the map.
pub fn path_area_at_in(
    world: &crate::World,
    r: &EeAStarCmRecord,
    pt: crate::astar::continent_grid::TilePoint,
) -> Option<AreaHandle> {
    if !crate::astar::cm_host::has_tile_in(world, pt) {
        return None;
    }
    let sub = r.sub_sector_at_in(world, pt);
    if let Some(path_area_id) = world.areas().sub(sub).and_then(|s| (!s.is_stale).then_some(s.path_area_id)) {
        let area = r.table_at(EeAStarCmTable::PathAreas, path_area_id as usize);
        if area.is_some() {
            return area;
        }
    }
    if r.state != 2 {
        sector_path_area_at_in(world, r, r.sector_at(pt.x, pt.y), pt)
    } else {
        continent_path_area_at_in(world, r, r.continent_at_in(world, pt), pt)
    }
}

/// `GetContinent(tile, region)` in `world`: the region id of `region` of the tile's path area, 0 if none.
pub fn region_id_at_in(
    world: &crate::World,
    r: &EeAStarCmRecord,
    pt: crate::astar::continent_grid::TilePoint,
    region: PathRegion,
) -> u16 {
    let a = path_area_at_in(world, r, pt);
    world.areas().path_area(a).map_or(0, |o| match region {
        PathRegion::WaterBody => o.rec.water_body,
        PathRegion::LandMass => o.rec.land_mass,
        PathRegion::Space => o.rec.space_region,
        PathRegion::Surface => o.rec.surface_region,
    })
}

/// `InSameArea`: every tile with the first one's region id of that kind (true for none).
pub fn in_same_area(world: &crate::World, r: &EeAStarCmRecord, tiles: &[EeHullPoint], kind: PathRegion) -> bool {
    let mut first = 0u16;
    for t in tiles {
        let id = region_id_at_in(world, r, crate::astar::continent_grid::TilePoint { x: t.x, y: t.y }, kind);
        if first == 0 {
            first = id;
        }
        if id != first {
            return false;
        }
    }
    true
}

/// `AreConnected`: the same continent, or a non-zero equal chain number of the chain the flags need.
pub(super) fn are_connected(
    areas: &objects::AreaTable,
    first: Option<AreaHandle>,
    second: Option<AreaHandle>,
    flags: i32,
) -> bool {
    let (Some(first), Some(second)) = (first, second) else { return false };
    if first == second {
        return true;
    }
    let chain = queries::connected_chain(flags);
    if chain < 0 {
        return false;
    }
    let count = |h| match areas.payload(h) {
        Some(objects::AreaPayload::Continent(c)) => c.rec.counts[chain as usize],
        _ => 0,
    };
    let a = count(first);
    a != 0 && a == count(second)
}

/// `GetLargestContinent(kind)` in `world`: the id of the largest continent of that category, 0 if none.
pub fn largest_continent_in(world: &crate::World, r: &EeAStarCmRecord, category: Option<ContinentCategory>) -> u16 {
    let continents = &r.tables().tables[EeAStarCmTable::Continents as usize];
    let sizes: Vec<EeContinentSize> = continents
        .iter()
        .map(|&c| {
            c.map_or_else(EeContinentSize::default, |c| {
                let cat = objects::inspect_continent_in(world, c, |rec| rec.category).flatten();
                EeContinentSize { present: true, category: cat, size: cm_io::area_tile_count_in(world, c) }
            })
        })
        .collect();
    match queries::largest_continent(&sizes, category) {
        -1 => 0,
        best => objects::inspect_continent_in(world, continents[best as usize], |rec| rec.id).unwrap_or(0),
    }
}

pub(crate) fn random_of<T: Copy>(list: &[T], draw: impl FnOnce() -> f32) -> Option<T> {
    if list.is_empty() {
        return None;
    }
    // EEGetRandomInt rounds to nearest even and clamps the exclusive upper bound.
    let limit = list.len() as i32;
    let k = ee_base::random::float_to_long(draw() * limit as f32).min(limit - 1);
    list.get(k as usize).copied()
}

pub(crate) fn matching_areas_in(
    world: &crate::World,
    r: &EeAStarCmRecord,
    area_type: AreaType,
    continent: u16,
) -> Vec<AreaRef> {
    let mut list = Vec::new();
    for a in &r.tables().areas {
        let Some((found_type, center)) =
            objects::inspect_area_in(world, a.area, |rec, _| (rec.area_type, rec.hull_center))
        else {
            continue;
        };
        let center_pt = crate::astar::continent_grid::TilePoint { x: center.x, y: center.y };
        if found_type == Some(area_type) && (continent == 0 || r.continent_id_at_in(world, center_pt) == continent) {
            list.push(a.area);
        }
    }
    list
}

pub(crate) fn matching_continents_in(
    world: &crate::World,
    r: &EeAStarCmRecord,
    category: Option<ContinentCategory>,
) -> Vec<AreaHandle> {
    let mut list = Vec::new();
    for &c in r.table(EeAStarCmTable::Continents).iter().rev().flatten() {
        let Some(cat) = objects::inspect_continent_in(world, c, |rec| rec.category) else {
            continue;
        };
        if (category.is_none() && cat != Some(ContinentCategory::MapEdge)) || cat == category {
            list.push(c);
        }
    }
    list
}

/// `RemoveForestTile`'s change once the tile has no wood left (`empty`): the tile leaves its forest, the AI values
/// of its 3x3 block drop by 10 (not below 0), an emptied forest goes (its continent's list, the table, the serial
/// table, the object).
pub fn remove_forest_tile(world: &mut crate::World, r: &mut EeAStarCmRecord, x: i32, y: i32, empty: bool) {
    let Some(f) = forest_at_in(world, r, crate::astar::continent_grid::TilePoint { x, y }).filter(|_| empty) else {
        return;
    };
    crate::astar::cm_host::remove_tile_in(world, f, EeHullPoint::new(x, y));
    for (dx, dy) in [(0, 0), (-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)] {
        let (tx, ty) = (x as i64 + dx, y as i64 + dy);
        let v = crate::astar::cm_host::ai_value(world, tx as i32, ty as i32);
        if v > 0 {
            crate::astar::cm_host::set_ai_value(world, tx as i32, ty as i32, (v - 10).max(0));
        }
    }
    let store = world.areas_mut();
    let Some(forest) = store.forest(f) else { return };
    let c = r.table_at(EeAStarCmTable::Continents, forest.rec.continent_id as usize);
    if forest.base.tiles.set.size() >= 1 || c.is_none() {
        return;
    }
    let (id, serial) = (forest.rec.id, forest.base.area.serial);
    if let Some(continent) = store.continent_mut(c) {
        continent.rec.lists_mut().remove_id(EeAStarContinentList::Forests, id);
    }
    if let Some(slot) = r.tables_mut().tables[EeAStarCmTable::Forests as usize].get_mut(id as usize) {
        *slot = None;
    }
    r.tables_mut().remove_area(serial);
    store.free_by_handle(f);
}

// ---- the C interface

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connections() {
        let areas = objects::AreaTable::default();
        let area = Some(AreaHandle::fixture(7));
        assert!(!are_connected(&areas, None, None, 1));
        assert!(are_connected(&areas, area, area, 0));
        assert!(!are_connected(&areas, area, None, 1));
    }

    #[test]
    fn the_same_area_of_no_tiles() {
        let r = &mut EeAStarCmRecord::new();
        let world = crate::World::new();
        assert!(in_same_area(&world, r, &[], PathRegion::LandMass));
        assert!(choke_points_in(&world, r, 3).is_empty());
        assert_eq!(largest_continent_in(&world, r, None), 0);
    }
}

#[test]
fn random_selection_preserves_draw_count_and_rounding() {
    assert_eq!(random_of::<u32>(&[], || panic!("no draw for an empty list")), None);
    let mut rng = ee_base::random::LcgRandom::default();
    let mut reference = rng;
    for size in [1, 2, 3, 17, 101] {
        let list: Vec<_> = (1..=size as u64).collect();
        for _ in 0..64 {
            let chosen = random_of(&list, || rng.generate());
            assert_eq!(chosen.unwrap(), list[reference.generate_int(0, size - 1) as usize]);
            assert_eq!(rng.seed, reference.seed);
        }
    }
    assert_eq!(random_of(&[10, 20], || 1.), Some(20));
}
