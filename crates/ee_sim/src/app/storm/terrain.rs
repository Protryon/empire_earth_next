//! Portable route inputs. Area handles are local to one World and are
//! regenerated when the caller installs the same map in a new session.
use crate::astar::kinds::{ContinentCategory, TileKind};
use crate::astar::{
    cm::{EeAStarCmFree, EeAStarCmRecord, EeAStarCmTable},
    continent_grid::TilePoint,
    hull::EeHullPoint,
    pm,
};
use std::sync::Arc;

/// A region's sample tiles in their original sparse-set insertion order.
pub struct StormContinent<'a> {
    pub category: ContinentCategory,
    pub tiles: &'a [TilePoint],
}

/// One graph node per sector. Neighbor order breaks equal-cost ties.
pub struct StormSector<'a> {
    pub center: [i32; 2],
    pub location: [i32; 2],
    pub kind: TileKind,
    pub neighbors: &'a [u16],
}

/// Standalone weather on maps whose route graph has one sub-sector per
/// sector. Full maps with pre-built area tables can use [pm::install_standalone].
/// Both the column-major grid and neighbor lists use one-based sector IDs.
pub struct StormTerrain<'a> {
    pub continents: &'a [StormContinent<'a>],
    pub sectors: &'a [StormSector<'a>],
    pub grid: &'a [u16],
}

impl StormTerrain<'_> {
    /// Validate before allocating any world-local handles. The caller owns
    /// the map's terrain and the simulation clock, neither is replaced here.
    pub fn install(self, world: &mut crate::World) -> Result<Arc<EeAStarCmRecord>, &'static str> {
        if world.path_manager.is_some() {
            return Err("path manager already installed");
        }
        let map = world.map().ok_or("install a storm map before its routes")?;
        let size = usize::try_from(map.rts.size).map_err(|_| "negative storm map size")?;
        if size == 0 || size.checked_mul(size) != Some(self.grid.len()) {
            return Err("wrong storm grid dimensions");
        }
        let valid = |id: &u16| *id != 0 && usize::from(*id) <= self.sectors.len();
        if self.sectors.len() > usize::from(u16::MAX) || !self.grid.iter().all(valid) {
            return Err("invalid storm sector grid");
        }
        let on_map = |[x, y]: [i32; 2]| map.tile(i64::from(x), i64::from(y)).is_some();
        for node in self.sectors {
            if !on_map(node.center) || !on_map(node.location) || !node.neighbors.iter().all(valid) {
                return Err("invalid storm sector");
            }
        }
        if self.continents.is_empty()
            || self.continents.len() > usize::from(u16::MAX)
            || self
                .continents
                .iter()
                .any(|region| region.tiles.is_empty() || region.tiles.iter().any(|tile| !on_map([tile.x, tile.y])))
        {
            return Err("invalid storm sampling region");
        }

        let mut terrain = EeAStarCmRecord::new();
        terrain.width = size as u32;
        terrain.height = size as u32;
        let regions = EeAStarCmTable::Continents;
        let table = &mut terrain.tables_mut().tables[regions as usize];
        table.push(None);
        for region in self.continents {
            let (_, handle) = world.areas_mut().alloc(regions);
            let area = world.areas_mut().continent_mut(handle).unwrap();
            area.rec.id = table.len() as u16;
            area.rec.category = Some(region.category);
            area.base.tiles.set.create(region.tiles);
            table.push(Some(handle));
        }
        let sectors = EeAStarCmTable::PathSectors;
        let subs = EeAStarCmTable::PathSubSectors;
        let tables = &mut terrain.tables_mut().tables;
        tables[sectors as usize].push(None);
        tables[subs as usize].push(None);
        for node in self.sectors {
            let (_, sector) = world.areas_mut().alloc(sectors);
            let (_, sub) = world.areas_mut().alloc(subs);
            let id = tables[subs as usize].len() as u16;
            let parent = world.areas_mut().sector_mut(sector).unwrap();
            parent.center = EeHullPoint::new(node.center[0], node.center[1]);
            parent.id = id;
            parent.insert_sub(id, Some(sub));
            let rec = &mut world.areas_mut().sub_mut(sub).unwrap().rec;
            rec.id = id;
            rec.kind = Some(node.kind);
            rec.location = EeHullPoint::new(node.location[0], node.location[1]);
            rec.sector = Some(sector);
            tables[sectors as usize].push(Some(sector));
            tables[subs as usize].push(Some(sub));
        }
        let handles = &tables[subs as usize];
        for (&sub, node) in handles[1..].iter().zip(self.sectors) {
            let rec = &mut world.areas_mut().sub_mut(sub).unwrap().rec;
            rec.lists.neighbors.extend(node.neighbors.iter().map(|&id| handles[usize::from(id)]));
        }
        terrain.sub_sector_ids = Some(self.grid.into());
        Ok(pm::install_standalone(world, terrain))
    }
}

/// Fingerprint the actual routing inputs, independent of session-local
/// handles. Snow's edge cost also depends on hills at sub-sector locations.
pub(super) fn routing_hash(world: &crate::World, plain_path: bool) -> Option<u64> {
    use crate::app::capture_record::Fnv;
    use crate::astar::{cm_query::hill_at_in, world_view::search_terrain};
    let terrain = search_terrain(world)?;
    let areas = world.areas();
    let mut hash = Fnv::default();
    hash.u32(terrain.width);
    hash.u32(terrain.height);
    if let Some(grid) = &terrain.sub_sector_ids {
        for &id in grid.iter() {
            hash.u16(id);
        }
    } else {
        // Finalized native graphs release the direct lookup grid. Hash
        // the equivalent column-major walk, including zero corner IDs.
        let map = world.map()?;
        if terrain.sector_size <= 0 || (terrain.width, terrain.height) != (map.rts.size as u32, map.rts.size as u32) {
            return None;
        }
        for x in 0..map.rts.size {
            for y in 0..map.rts.size {
                hash.u16(terrain.sub_sector_id_at_in(world, TilePoint { x, y }));
            }
        }
    }
    let table = terrain.table(EeAStarCmTable::PathSubSectors);
    if !terrain.valid_free_ids(EeAStarCmFree::SubSectors) {
        return None;
    }
    hash.u32(table.len() as u32);
    for &handle in table.iter().skip(1) {
        if handle.is_none() {
            // Zero cannot name a live node. Preserve every occupied ID's
            // original position without altering the dense hash format.
            hash.u16(0);
            continue;
        }
        let sub = areas.sub(handle)?;
        let sector = areas.sector(sub.sector)?;
        hash.u16(sub.id);
        hash.u16(sector.id);
        hash.i32(sub.kind.map_or(0, |kind| kind as i32));
        hash.i32(sector.center.x);
        hash.i32(sector.center.y);
        let point = TilePoint { x: sub.location.x, y: sub.location.y };
        hash.i32(point.x);
        hash.i32(point.y);
        hash.u8(u8::from(hill_at_in(world, terrain, point).is_some()));
        hash.u32(sub.lists.neighbors.len() as u32);
        for &neighbor in &sub.lists.neighbors {
            hash.u16(areas.sub(neighbor)?.id);
        }
    }
    // Storm planners ignore diagonal restrictions. Preserve their hashes,
    // along with older plain searches on graphs without corner links.
    if plain_path {
        let checked_id = |handle: Option<crate::ids::AreaHandle>| {
            if handle.is_none() {
                return Some(0);
            }
            let id = areas.sub(handle)?.id;
            (terrain.sub_sector_of_id(id) == handle).then_some(id)
        };
        for &handle in table.iter().skip(1).filter(|h| h.is_some()) {
            let sub = areas.sub(handle)?;
            if sub.lists.links.is_empty() {
                continue;
            }
            hash.u16(checked_id(handle)?);
            hash.u32(sub.lists.links.len().try_into().ok()?);
            for link in &sub.lists.links {
                let peer = terrain.sub_sector_of_id(link.id);
                if peer.is_none() || !sub.lists.neighbors.contains(&peer) {
                    return None;
                }
                hash.u16(link.id);
                hash.u16(checked_id(link.first)?);
                hash.u16(checked_id(link.second)?);
            }
        }
    }
    Some(hash.0)
}

#[cfg(test)]
#[test]
fn pending_plain_routes_bind_diagonal_corners_but_weather_ignores_them() {
    use crate::{astar::sector_rec::EeAStarSubSectorLink, world::Map, World};
    let mut world = World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 2;
    map.reserve_tiles(4);
    map.reset_grid(4);
    for i in 0..4 {
        let (index, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(i / 2, i % 2, Some(index));
    }
    world.install_map(map);
    let nodes = [[0, 0], [0, 1], [1, 0], [1, 1]].map(|location| StormSector {
        location,
        center: location,
        kind: if location == [0, 1] { TileKind::Land } else { TileKind::Water },
        neighbors: match location {
            [0, 0] => &[4],
            [1, 1] => &[1],
            _ => &[],
        },
    });
    let terrain = StormTerrain {
        continents: &[StormContinent { category: ContinentCategory::Land, tiles: &[TilePoint { x: 0, y: 0 }] }],
        sectors: &nodes,
        grid: &[1, 2, 3, 4],
    }
    .install(&mut world)
    .unwrap();
    let initial = routing_hash(&world, false).unwrap();
    assert_eq!(routing_hash(&world, true), Some(initial));
    let a = terrain.sub_sector_of_id(1);
    let link = EeAStarSubSectorLink { id: 4, first: terrain.sub_sector_of_id(2), second: None };
    world.areas_mut().sub_mut(a).unwrap().rec.lists.insert_link(link);
    let linked = routing_hash(&world, true).unwrap();
    assert_ne!(linked, initial);
    world.areas_mut().sub_mut(a).unwrap().rec.lists.links[0].first = terrain.sub_sector_of_id(3);
    assert_ne!(routing_hash(&world, true).unwrap(), linked);
    assert_eq!(routing_hash(&world, false), Some(initial));
}
