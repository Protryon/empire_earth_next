//! Portable route inputs. Area handles are local to one World and are
//! regenerated when the caller installs the same map in a new session.
use crate::astar::{
    cm::{EeAStarCmFree, EeAStarCmRecord, EeAStarCmTable},
    continent_grid::TilePoint,
    hull::EeHullPoint,
    pm,
};
use std::sync::Arc;

/// A region's sample tiles in their original sparse-set insertion order.
pub struct StormContinent<'a> {
    pub category: u8,
    pub tiles: &'a [TilePoint],
}

/// One graph node per sector. Neighbor order breaks equal-cost ties.
pub struct StormSector<'a> {
    pub center: [i32; 2],
    pub location: [i32; 2],
    pub kind: i32,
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
        self.install_routes(world, None)
    }

    /// Install the movement graph and a separate column-major grid of
    /// one-based continent IDs. Cargo landing uses this grid while boarding
    /// and range checks use the sub-sector graph.
    pub fn install_with_continent_grid(
        self,
        world: &mut crate::World,
        continents: &[u16],
    ) -> Result<Arc<EeAStarCmRecord>, &'static str> {
        if continents.len() != self.grid.len()
            || continents.iter().any(|&id| id == 0 || usize::from(id) > self.continents.len())
        {
            return Err("invalid storm continent grid");
        }
        self.install_routes(world, Some(continents))
    }

    fn install_routes(
        self,
        world: &mut crate::World,
        continents: Option<&[u16]>,
    ) -> Result<Arc<EeAStarCmRecord>, &'static str> {
        if world.path_manager.is_some() {
            return Err("path manager already installed");
        }
        let map = world.map().ok_or("install a storm map before its routes")?;
        let size = usize::try_from(map.rts.mSize).map_err(|_| "negative storm map size")?;
        if size == 0 || size.checked_mul(size) != Some(self.grid.len()) {
            return Err("wrong storm grid dimensions");
        }
        let valid = |id: &u16| *id != 0 && usize::from(*id) <= self.sectors.len();
        if self.sectors.len() > usize::from(u16::MAX) || !self.grid.iter().all(valid) {
            return Err("invalid storm sector grid");
        }
        let on_map = |[x, y]: [i32; 2]| map.tile(i64::from(x), i64::from(y)).is_some();
        for node in self.sectors {
            if !(0..17).contains(&node.kind)
                || !on_map(node.center)
                || !on_map(node.location)
                || !node.neighbors.iter().all(valid)
            {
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
        terrain.continent_ids = continents.map(Into::into);
        terrain.width = size as u32;
        terrain.height = size as u32;
        let regions = EeAStarCmTable::Continents;
        let table = &mut terrain.tables_mut().tables[regions as usize];
        table.push(0);
        for region in self.continents {
            let (_, handle) = world.areas_mut().alloc(regions);
            let area = world.areas_mut().continent_mut(handle).unwrap();
            area.rec.id = table.len() as u16;
            area.rec.category = region.category;
            area.base.tiles.set.create(region.tiles);
            table.push(handle);
        }
        let sectors = EeAStarCmTable::PathSectors;
        let subs = EeAStarCmTable::PathSubSectors;
        let tables = &mut terrain.tables_mut().tables;
        tables[sectors as usize].push(0);
        tables[subs as usize].push(0);
        for node in self.sectors {
            let (_, sector) = world.areas_mut().alloc(sectors);
            let (_, sub) = world.areas_mut().alloc(subs);
            let id = tables[subs as usize].len() as u16;
            let parent = world.areas_mut().sector_mut(sector).unwrap();
            parent.center = EeHullPoint::new(node.center[0], node.center[1]);
            parent.id = id;
            parent.insert_sub(id, sub);
            let rec = &mut world.areas_mut().sub_mut(sub).unwrap().rec;
            rec.id = id;
            rec.kind = node.kind;
            rec.location = EeHullPoint::new(node.location[0], node.location[1]);
            rec.sector = sector;
            tables[sectors as usize].push(sector);
            tables[subs as usize].push(sub);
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
pub(super) fn routing_hash(world: &crate::World) -> Option<u64> {
    use crate::app::capture_record::Fnv;
    use crate::astar::{cm_query::hill_at_in, world_view::search_terrain};
    let terrain = search_terrain(world)?;
    let areas = world.areas();
    let mut hash = Fnv::default();
    hash.u32(terrain.width);
    hash.u32(terrain.height);
    for &id in terrain.sub_sector_ids.as_deref()? {
        hash.u16(id);
    }
    let table = terrain.table(EeAStarCmTable::PathSubSectors);
    if !terrain.valid_free_ids(EeAStarCmFree::SubSectors) {
        return None;
    }
    hash.u32(table.len() as u32);
    for &handle in table.iter().skip(1) {
        if handle == 0 {
            // Zero cannot name a live node. Preserve every occupied ID's
            // original position without altering the dense hash format.
            hash.u16(0);
            continue;
        }
        let sub = areas.sub(handle)?;
        let sector = areas.sector(sub.sector)?;
        hash.u16(sub.id);
        hash.u16(sector.id);
        hash.i32(sub.kind);
        hash.i32(sector.center.x);
        hash.i32(sector.center.y);
        let point = TilePoint { x: sub.location.x, y: sub.location.y };
        hash.i32(point.x);
        hash.i32(point.y);
        hash.u8(u8::from(hill_at_in(world, terrain, point) != 0));
        hash.u32(sub.lists.neighbors.len() as u32);
        for &neighbor in &sub.lists.neighbors {
            hash.u16(areas.sub(neighbor)?.id);
        }
    }
    Some(hash.0)
}
