//! `RepairPathArea` (EEAIContinentManager.cpp 0x2372b): tile (x, y) changed kind, so it leaves its path area for
//! the largest same-kind neighbouring area (the others merged into it), its single neighbour's area or a new path
//! area; the sectors and sub sectors follow the new id, an emptied area goes. `repair` chooses (`repair_plan`,
//! `adjacent_area_id`); this does the bookkeeping over the records. A repair only creates
//! path areas, so it can rebuild the geometry, relink the sectors and free merged
//! records under one borrow without dispatching to other area kinds.
//!
//! RUST_PLAN 2.1: the C++'s order of every lookup (each `GetAdjacentAreaID` reads the tile and its eight neighbours
//! again: their `Contains` calls are captured), its loops from the last element down, its `std::sort`/`std::unique`.

// `c_long`/`c_ulong` are 32 bits on Windows, 64 on LP64: their casts are needed on one or the other
#![allow(clippy::unnecessary_cast)]

use crate::astar::cm::{EeAStarCmFree, EeAStarCmRecord, EeAStarCmTable};
use crate::astar::cm_query::PathRegion;
use crate::astar::continent::EeAStarContinentList;
use crate::astar::continent_grid::TilePoint;
use crate::astar::hull::EeHullPoint;
use crate::astar::kinds::TileKind;
use crate::astar::objects;
use crate::astar::repair::{self, EeAreaTile, NEIGHBOURS};
use crate::game_ids::TerrainType;
use crate::ids::AreaHandle;

fn set_table(r: &mut EeAStarCmRecord, t: EeAStarCmTable, index: usize, h: Option<AreaHandle>) {
    if let Some(slot) = r.tables_mut().tables[t as usize].get_mut(index) {
        *slot = h;
    }
}

fn first_path_area_containing_in(
    world: &crate::World,
    r: &EeAStarCmRecord,
    ids: &[u16],
    p: TilePoint,
) -> Option<AreaHandle> {
    ids.iter()
        .rev()
        .filter_map(|&id| r.table_at(EeAStarCmTable::PathAreas, id as usize))
        .find(|&h| crate::astar::cm_host::contains_in(world, h, p))
}

fn path_area_at_in(world: &crate::World, r: &EeAStarCmRecord, p: TilePoint) -> Option<AreaHandle> {
    if !crate::astar::cm_host::has_tile_in(world, p) {
        return None;
    }
    let sub = match r.sub_sector_id_at_in(world, p) {
        0 => None,
        id => r.table_at(EeAStarCmTable::PathSubSectors, id as usize),
    };
    if let Some(path_area_id) = world.areas().sub(sub).and_then(|s| (!s.is_stale).then_some(s.path_area_id)) {
        let area = r.table_at(EeAStarCmTable::PathAreas, path_area_id as usize);
        if area.is_some() {
            return area;
        }
    }
    if r.state != 2 {
        let sector = world.areas().sector(r.sector_at(p.x, p.y))?;
        first_path_area_containing_in(world, r, &sector.lists.path_area_ids, p)
    } else {
        let continent = world.areas().continent(r.continent_at_in(world, p))?;
        first_path_area_containing_in(world, r, continent.rec.lists()?.ids(EeAStarContinentList::PathAreas), p)
    }
}

/// `EEAIAreaTileAt` in `world`: the tile as `repair` reads it, and its path area.
fn area_tile_in(world: &crate::World, r: &EeAStarCmRecord, p: TilePoint) -> (EeAreaTile, Option<AreaHandle>) {
    let terrain = crate::astar::cm_host::terrain_in(world, p);
    let mut t = EeAreaTile { tile: terrain.is_some(), ..Default::default() };
    let mut a = None;
    if let Some(terrain) = terrain {
        t.terrain = terrain;
        a = path_area_at_in(world, r, p);
    }
    t.area = a.is_some();
    if let Some(pa) = world.areas().path_area(a) {
        let p = &pa.rec;
        t.id = p.id;
        t.continent = p.continent_id;
        t.kind = p.kind;
        t.unit_id = p.unit_id as i32;
        t.size = pa.base.tiles.set.size() as i32;
        t.land_mass = p.land_mass;
        t.water_body = p.water_body;
        t.space_region = p.space_region;
        t.surface_region = p.surface_region;
    }
    (t, a)
}

/// `EEAIAreaNeighbours` in `world`: the eight neighbours in the C++'s order and their areas.
fn neighbours_in(
    world: &crate::World,
    r: &EeAStarCmRecord,
    p: TilePoint,
) -> ([EeAreaTile; 8], [Option<AreaHandle>; 8]) {
    let mut tiles = [EeAreaTile::default(); 8];
    let mut areas = [None; 8];
    for (k, (dx, dy)) in NEIGHBOURS.iter().enumerate() {
        let (t, a) = area_tile_in(world, r, TilePoint { x: p.x + *dx as i32, y: p.y + *dy as i32 });
        tiles[k] = t;
        areas[k] = a;
    }
    (tiles, areas)
}

/// `GetAdjacentAreaID`: inspect the tile and its neighbours in the same world.
fn adjacent_area_id_in(
    world: &crate::World,
    r: &EeAStarCmRecord,
    region_and_area: (PathRegion, Option<TileKind>),
    p: TilePoint,
) -> u16 {
    if crate::astar::cm_host::map_size_in(world) < 0 {
        return 0;
    }
    let (centre, _) = area_tile_in(world, r, p);
    let (around, _) = neighbours_in(world, r, p);
    repair::adjacent_area_id(region_and_area.0, region_and_area.1, &centre, &around)
}

fn points_of_in(world: &crate::World, h: Option<AreaHandle>, out: &mut Vec<TilePoint>) {
    out.clear();
    if let Some(area) = objects::area_ref_in(world.areas(), world.towns(), h) {
        area.tiles.set.points(ee_base::sparse::set::PointList::All(1), out);
    }
}

/// The area goes: its continent's and sectors' lists, the sub sectors that named it take `new_id`, the serial table,
/// the table (its id freed), the object.
fn drop_area(
    world: &mut crate::World,
    r: &mut EeAStarCmRecord,
    old: Option<AreaHandle>,
    new_id: u16,
    sector_ids: &[u16],
    from_sector_table_index: bool,
) {
    let store = world.areas_mut();
    let Some(key) = store.id_of(old) else { return };
    let Some(area) = store.path_area_mut(key) else { return };
    let (old_id, serial) = (area.rec.id, area.base.area.serial);
    let c = r.table_at(EeAStarCmTable::Continents, area.rec.continent_id as usize);
    if let Some(continent) = store.continent_mut(c) {
        continent.rec.lists_mut().remove_id(EeAStarContinentList::PathAreas, old_id);
    }
    for &s in sector_ids.iter().rev() {
        let sector = r.table_at(EeAStarCmTable::PathSectors, s as usize);
        if let Some(sec) = store.sector_mut(sector) {
            sec.lists.remove_path_area_id(old_id);
            if from_sector_table_index {
                sec.lists.add_path_area_id(new_id);
            }
        }
    }
    for &s in r.tables().tables[EeAStarCmTable::PathSubSectors as usize].iter().rev() {
        if let Some(sub) = store.sub_mut(s) {
            if sub.rec.path_area_id == old_id {
                sub.rec.path_area_id = new_id;
            }
        }
    }
    r.tables_mut().remove_area(serial);
    set_table(r, EeAStarCmTable::PathAreas, old_id as usize, None);
    r.tables_mut().free[EeAStarCmFree::PathAreas as usize].push(old_id);
    store.free(key);
}

/// `RepairPathArea(tile)`.
pub(super) fn repair_path_area(world: &mut crate::World, r: &mut EeAStarCmRecord, x: i32, y: i32) {
    let pt = TilePoint { x, y };
    let sub = match r.sub_sector_id_at_in(world, pt) {
        0 => None,
        id => r.table_at(EeAStarCmTable::PathSubSectors, id as usize),
    };
    let area = path_area_at_in(world, r, pt);
    let terrain = crate::astar::cm_host::terrain_in(world, pt);
    let kind = crate::astar::cm_host::tile_kind_in(world, r, pt);
    let continent = r.continent_id_at_in(world, pt);
    let current = world.areas().path_area(area).map(|p| (p.rec.kind, p.rec.continent_id));
    let Some((area_kind, area_continent_id)) = current else {
        return;
    };
    if area_kind == kind {
        return;
    }
    if let Some(s) = world.areas_mut().sub_mut(sub) {
        s.rec.is_stale = true;
    }
    let mut merged: Vec<Option<AreaHandle>> = Vec::new();
    let mut tiles: Vec<TilePoint> = Vec::new();
    let mut other: Vec<TilePoint> = Vec::new();
    let mut new_id: u16 = 0;
    if terrain.is_some() {
        let wall = if kind == Some(TileKind::UnitObstacle) { crate::astar::cm_host::wall_id_in(world, pt) } else { -1 };
        let (around, areas) = neighbours_in(world, r, pt);
        let plan = repair::repair_plan(kind, area_continent_id, continent, wall, &around);
        if plan.action == repair::REPAIR_JOIN {
            let best = areas[plan.target as usize];
            points_of_in(world, best, &mut tiles);
            if let Some(id) = world.areas().id_of(best) {
                if let Some(pa) = world.areas_mut().path_area_mut(id) {
                    pa.base.tiles.set.insert(pt);
                }
            }
            tiles.push(pt);
            for k in 0..plan.merged_count as usize {
                let o = areas[plan.merged[k] as usize];
                merged.push(o);
                points_of_in(world, o, &mut other);
                tiles.extend_from_slice(&other);
            }
            crate::astar::cm_host::area_create_in(world, best, &tiles);
            new_id = world.areas().path_area(best).map_or(0, |p| p.rec.id);
        } else if plan.action == repair::REPAIR_SINGLE {
            let single = areas[plan.target as usize];
            points_of_in(world, single, &mut tiles);
            tiles.push(pt);
            crate::astar::cm_host::area_create_in(world, single, &tiles);
            new_id = world.areas().path_area(single).map_or(0, |p| p.rec.id);
        } else {
            let id = r.new_path_area_id();
            r.last_serial = r.last_serial.wrapping_add(1);
            let serial = r.last_serial;
            let (key, single) = world.areas_mut().alloc(EeAStarCmTable::PathAreas);
            world.areas_mut().path_area_mut(key).expect("allocated path area").base.area.serial = serial;
            let wall = (kind == Some(TileKind::UnitObstacle)).then(|| crate::astar::cm_host::wall_id_in(world, pt));
            let region = |r: &mut EeAStarCmRecord, which: PathRegion| -> u16 {
                let found = adjacent_area_id_in(world, r, (which, kind), pt);
                if found != 0 {
                    return found;
                }
                let next = match which {
                    PathRegion::Space => &mut r.next_space_region,
                    PathRegion::Surface => &mut r.next_surface_region,
                    PathRegion::WaterBody => &mut r.next_water_body,
                    PathRegion::LandMass => &mut r.next_land_mass,
                };
                let id = *next as u16;
                *next = next.wrapping_add(1);
                id
            };
            let space_region = (terrain == Some(TerrainType::SPACE)).then(|| region(r, PathRegion::Space));
            let surface_region = (terrain != Some(TerrainType::SPACE)).then(|| region(r, PathRegion::Surface));
            let mut water_body = None;
            let mut land_mass = None;
            if terrain == Some(TerrainType::DEEP_WATER) {
                water_body = Some(region(r, PathRegion::WaterBody));
            } else if kind != Some(TileKind::Forest) {
                land_mass = Some(region(r, PathRegion::LandMass));
                if (terrain == Some(TerrainType::DEEP_WATER) || terrain == Some(TerrainType::SHALLOW_WATER))
                    && kind.is_some_and(|k| {
                        matches!(k, TileKind::Water | TileKind::UnitObstacle) || k.is_shallows_or_shore()
                    })
                {
                    water_body = Some(region(r, PathRegion::WaterBody));
                }
            }
            let continent_id = r.continent_id_at_in(world, pt);
            let p = &mut world.areas_mut().path_area_mut(key).expect("allocated path area").rec;
            p.continent_id = continent_id;
            p.kind = kind;
            p.id = id;
            if let Some(wall_id) = wall {
                p.unit_id = wall_id;
            }
            if let Some(sr) = space_region {
                p.space_region = sr;
            }
            if let Some(sr) = surface_region {
                p.surface_region = sr;
            }
            if let Some(wb) = water_body {
                p.water_body = wb;
            }
            if let Some(lm) = land_mass {
                p.land_mass = lm;
            }
            tiles.push(pt);
            crate::astar::cm_host::area_create_in(world, single, &tiles);
            let areas_table = &mut r.tables_mut().tables[EeAStarCmTable::PathAreas as usize];
            if id as usize >= areas_table.len() {
                areas_table.push(Some(single));
            } else {
                areas_table[id as usize] = Some(single);
            }
            new_id = id;
            r.tables_mut().add_area(serial, single);
            let c = r.continent_at_in(world, pt);
            if let Some(cont) = world.areas_mut().continent_mut(c) {
                cont.rec.lists_mut().add_id(EeAStarContinentList::PathAreas, id);
            }
        }
    }
    // the merged areas hand their sectors and sub sectors to the new id
    let mut sector_ids: Vec<u16> = Vec::new();
    for &old in merged.iter().rev() {
        let ids = world.areas().path_area(old).map(|p| p.rec.sector_ids().to_vec()).unwrap_or_default();
        sector_ids.extend_from_slice(&ids);
        drop_area(world, r, old, new_id, &ids, true);
    }
    // the tile leaves its old area; an emptied area goes
    let empty_ids = {
        crate::astar::cm_host::remove_tile_in(world, area, EeHullPoint::new(x, y));
        let empty = objects::area_ref_in(world.areas(), world.towns(), area).map_or(0, |ar| ar.tiles.set.size()) == 0;
        empty.then(|| world.areas().path_area(area).map(|p| p.rec.sector_ids().to_vec()).unwrap_or_default())
    };
    if let Some(ids) = empty_ids {
        drop_area(world, r, area, new_id, &ids, false);
    }
    // the new area joins the tile's sector and the merged areas' sectors
    let new_area = r.table_at(EeAStarCmTable::PathAreas, new_id as usize);
    if new_area.is_none() {
        return;
    }
    let mut join = |s: Option<AreaHandle>| {
        let Some(sid) = world.areas_mut().sector_mut(s).map(|sec| {
            sec.lists.add_path_area_id(new_id);
            sec.id
        }) else {
            return;
        };
        if let Some(key) = world.areas().id_of(new_area) {
            if let Some(pa) = world.areas_mut().path_area_mut(key) {
                pa.rec.add_sector_id(sid);
            }
        }
    };
    join(r.sector_at(x, y));
    sector_ids.sort();
    sector_ids.dedup();
    for &id in sector_ids.iter().rev() {
        join(r.table_at(EeAStarCmTable::PathSectors, id as usize));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_are_the_cpps_order() {
        assert_eq!(NEIGHBOURS[0], (-1, -1));
        assert_eq!(NEIGHBOURS[7], (1, 1));
    }

    #[test]
    fn no_area_no_change() {
        let r = &mut EeAStarCmRecord::new();
        let mut world = crate::World::new();
        repair_path_area(&mut world, r, 3, 4);
        assert_eq!(r.last_serial, 0);
        assert_eq!(
            adjacent_area_id_in(&world, r, (PathRegion::WaterBody, Some(TileKind::Water)), TilePoint { x: 3, y: 4 }),
            0
        );
    }

    #[test]
    fn repair_path_area_isolates_two_worlds_with_identical_area_handles() {
        use crate::world::game_hooks::GameWorld;

        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Owner(std::sync::Mutex<crate::World>, AtomicUsize);
        impl GameWorld for Owner {
            fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
                self.1.fetch_add(1, Ordering::Relaxed);
                f(&self.0.try_lock().expect("no nested cm_repair borrow"));
            }
            fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
                self.1.fetch_add(1, Ordering::Relaxed);
                f(&mut self.0.try_lock().expect("no nested cm_repair borrow"));
            }
        }

        const CONTINENT: AreaHandle = AreaHandle::issued(0x5100);
        const AREA_INITIAL: AreaHandle = AreaHandle::issued(0x5200);
        const SUB_SECTOR: AreaHandle = AreaHandle::issued(0x5300);
        const TOWN: crate::ids::TownHandle = crate::ids::TownHandle::issued(0x7100);

        let setup = |town_id: i32| {
            let cell = Owner(std::sync::Mutex::new(crate::World::new()), Default::default());
            let owner: &dyn GameWorld = &cell;
            let mut r = EeAStarCmRecord::new();
            r.width = 2;
            r.height = 1;
            r.continent_ids = Some(vec![1, 1].into());
            r.sub_sector_ids = Some(vec![1, 1].into());
            r.tables_mut().tables[EeAStarCmTable::Continents as usize] = vec![None, Some(CONTINENT)];
            r.tables_mut().tables[EeAStarCmTable::PathAreas as usize] = vec![None, Some(AREA_INITIAL)];
            r.tables_mut().tables[EeAStarCmTable::PathSubSectors as usize] = vec![None, Some(SUB_SECTOR)];

            owner.update(|w| {
                let mut map = Box::new(crate::world::Map::new(1.0));
                map.rts.size = 2;
                map.reserve_tiles(2);
                map.reset_grid(4);
                for x in 0..2 {
                    let (idx, _) = map.take_next_tile(0.0).unwrap();
                    map.set_grid_slot(x, 0, Some(idx));
                    map.tile_mut(x as i64, 0).unwrap().set_terrain_type(TerrainType::LAND);
                }
                w.install_map(map);

                let mut cont = Box::<objects::EeAStarContinentObj>::default();
                cont.rec.id = 1;
                cont.rec.category = Some(crate::astar::kinds::ContinentCategory::Land);
                cont.rec.lists_mut().add_id(EeAStarContinentList::PathAreas, 1);
                cont.base.tiles.set.create(&[TilePoint { x: 0, y: 0 }, TilePoint { x: 1, y: 0 }]);
                w.areas_mut().insert_payload_for_test(CONTINENT, objects::AreaPayload::Continent(cont));

                let mut pa = Box::<objects::EeAStarPathAreaObj>::default();
                pa.rec.id = 1;
                pa.rec.continent_id = 1;
                pa.rec.kind = Some(TileKind::Land);
                pa.rec.land_mass = 1;
                pa.rec.surface_region = 1;
                pa.base.area.serial = 10;
                pa.base.tiles.set.create(&[TilePoint { x: 0, y: 0 }, TilePoint { x: 1, y: 0 }]);
                w.areas_mut().insert_payload_for_test(AREA_INITIAL, objects::AreaPayload::PathArea(pa));

                let mut sub = Box::<objects::EeAStarSubSectorObj>::default();
                sub.rec.id = 1;
                sub.rec.path_area_id = 1;
                sub.rec.is_stale = false;
                w.areas_mut().insert_payload_for_test(SUB_SECTOR, objects::AreaPayload::SubSector(sub));

                w.towns_mut().insert_town_for_test(TOWN, None::<crate::ids::PlayerHandle>);
                objects::with_town_fields_mut_in(w, TOWN, |t| t.town_id = town_id).unwrap();
            });
            r.last_serial = 10;
            r.next_path_area_id = 2;
            r.next_land_mass = 2;
            r.next_surface_region = 2;
            (cell, r)
        };

        let (first, mut r_first) = setup(11);
        let (second, r_second) = setup(22);
        let owner_first: &dyn GameWorld = &first;
        let owner_second: &dyn GameWorld = &second;

        // Flip tile (0, 0) in `first` only (shallow water on a land continent -> kind change) and repair.
        owner_first.update(|w| {
            w.map_mut().unwrap().tile_mut(0, 0).unwrap().set_terrain_type(TerrainType::SHALLOW_WATER);
            objects::with_town_fields_mut_in(w, TOWN, |t| t.value = 500).unwrap();
        });
        let before = first.1.load(Ordering::Relaxed);
        drop(
            owner_first.update(|world| {
                crate::astar::cm_queries::repair_path_area(world, &mut r_first, TilePoint { x: 0, y: 0 })
            }),
        );
        assert_eq!(first.1.load(Ordering::Relaxed) - before, 1, "repair must publish in one edit");

        // `first` split off a new path area for (0, 0), marked subsector stale, and left (1, 0) in AREA_INITIAL.
        assert_eq!(r_first.last_serial, 11);
        let new_handle = r_first.table_at(EeAStarCmTable::PathAreas, 2);
        assert!(new_handle.is_some());
        assert_eq!(
            owner_first.inspect(|w| (
                w.areas().sub(SUB_SECTOR).unwrap().is_stale,
                objects::area_ref_in(w.areas(), w.towns(), AREA_INITIAL).unwrap().tiles.set.size(),
                objects::area_ref_in(w.areas(), w.towns(), new_handle).unwrap().tiles.set.size(),
                w.towns().get(TOWN).unwrap().town.town_id,
                w.towns().get(TOWN).unwrap().town.value,
            )),
            (true, 1, 1, 11, 500)
        );

        // `second` sharing the exact same handles is completely untouched.
        assert_eq!(r_second.last_serial, 10);
        assert_eq!(
            owner_second.inspect(|w| (
                w.areas().sub(SUB_SECTOR).unwrap().is_stale,
                objects::area_ref_in(w.areas(), w.towns(), AREA_INITIAL).unwrap().tiles.set.size(),
                w.towns().get(TOWN).unwrap().town.town_id,
                w.towns().get(TOWN).unwrap().town.value,
            )),
            (false, 2, 22, 0)
        );
    }
}
