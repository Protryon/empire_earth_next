//! Save square weather maps and native diamond maps in physical tile order,
//! followed by the production terrain mesh (when present) and continent-region block.
//! The latter owns the column-major AI values and all routing links.
use super::{
    sections::{put_bytes, Reader},
    UnitArchive,
};
use crate::game_ids::TerrainType;
use crate::ids::AreaHandle;
use crate::rmap::kinds::MapCharacteristics;
use crate::{
    astar::{
        cm::{EeAStarCmFree, EeAStarCmRecord, EeAStarCmTable},
        cm_io,
        continent::EeAStarContinentList,
        continent_grid::TilePoint,
        objects, pm, sectors,
        world_view::search_terrain,
    },
    ids::PlayerId,
    world::{Map, WorldView},
    World,
};
use ee_base::fs::{field_io::FileFieldIo, MemoryBuffer};
use std::sync::Arc;

#[path = "offline_images.rs"]
mod images;

const MAGIC: &[u8] = b"EETM\x01";
// Version 2 adds a region size and whether the unit archive owns placement.
// Keep the original bytes when neither is present.
const SPATIAL: &[u8] = b"EETM\x02";
// The retail mesh omits sight references. Version 3 appends one count per
// diamond tile in mesh order only if the map has live references.
const SIGHT: &[u8] = b"EETM\x03";
// The native map reserves a square array. Its dense prefix fills the
// playable mesh rows in order, leaving the four grid corners unassigned.
// Version 4 keeps every physical record and derives the prefix from the mesh.
const DIAMOND: &[u8] = b"EETM\x04";
// Version 5 adds a sparse image block after the optional sight counts.
// Flags 0, 1 and 2 indicate placement, sight and diamond layout respectively.
const IMAGES: &[u8] = b"EETM\x05";
// Version 6 pairs each nonzero image media ID with its catalog slot.
const IMAGE_GRAPHICS: &[u8] = b"EETM\x06";
type Result<T> = std::result::Result<T, &'static str>;

/// The grid is decoded before installation. Region indices bind to new
/// world-local handles during installation, before weather or path restore.
pub struct TerrainArchive<'a> {
    map: Box<Map>,
    regions: &'a [u8],
    images: images::Images,
}

fn layout(map: &Map) -> Result<(usize, usize)> {
    let size = usize::try_from(map.rts.size).map_err(|_| "negative map size")?;
    let count = size.checked_mul(size).ok_or("oversized map")?;
    if size == 0
        || count > u32::MAX as usize
        || map.rts.u19561c as usize > PlayerId::MAX_SLOTS
        || ![map.rts.f1955f4, map.rts.f1955f8, map.rts.f1955fc].into_iter().all(f32::is_finite)
    {
        return Err("invalid map dimensions or scale");
    }
    Ok((size, count))
}

fn diamond_slots(map: &Map) -> Result<Vec<std::ops::Range<usize>>> {
    let r = &map.rts;
    let (width, height) = (r.l195614, r.l195610);
    let side = r.size as usize;
    if width <= 0
        || height <= 0
        || width.checked_add(height) != Some(r.size)
        || !r.b195620
        || r.l195608 != height - 1
        || r.l19560c != r.size + width - 1
        || map.terrain.tile_row_count() != side
        || map.terrain.edges() != [r.l195608, height, r.l19560c, height]
    {
        return Err("inconsistent diamond dimensions");
    }
    Ok(map
        .terrain
        .tile_rows()
        .iter()
        .enumerate()
        .map(|(y, row)| {
            let first = y * side + row.start as usize;
            first..first + row.items.len()
        })
        .collect())
}

fn check_diamond(map: &Map) -> Result<()> {
    let side = map.rts.size as usize;
    let mut index = 0;
    for (y, row) in diamond_slots(map)?.into_iter().enumerate() {
        for i in y * side..(y + 1) * side {
            let actual = map.tile_by_grid_index(i);
            if row.contains(&i) {
                if actual.is_none_or(|tile| !std::ptr::eq(tile, map.tile_by_array_index(index).unwrap())) {
                    return Err("incomplete or unordered diamond");
                }
                index += 1;
            } else if actual.is_some() {
                return Err("occupied diamond corner");
            }
        }
    }
    if index != map.fields.next_tile as usize {
        return Err("invalid diamond cursor");
    }
    Ok(())
}

/// Sector IDs describe a rectangular grid. Sub-sector IDs instead come
/// from an independent allocator and can cross that grid's numbering.
fn sector_parents(world: &World, terrain: &EeAStarCmRecord, side: i32) -> Result<Vec<Option<AreaHandle>>> {
    let sectors = terrain.table(EeAStarCmTable::PathSectors);
    let subs = terrain.table(EeAStarCmTable::PathSubSectors);
    let areas = world.areas();
    let size = terrain.sector_size;
    if size < 0 || sectors.len() > usize::from(u16::MAX) + 1 || subs.len() > usize::from(u16::MAX) + 1 {
        return Err("invalid sector dimensions");
    }
    let paths = terrain.table(EeAStarCmTable::PathAreas);
    let free = &terrain.tables().free;
    if !terrain.valid_free_ids(EeAStarCmFree::SubSectors) || !terrain.valid_free_ids(EeAStarCmFree::PathAreas) {
        return Err("invalid free path IDs");
    }
    if size == 0 && (!free[EeAStarCmFree::SubSectors as usize].is_empty() || !paths.is_empty()) {
        return Err("missing path sector dimensions");
    }
    if size > 0 {
        let count = sectors::sectors_per_side(side, size);
        if size.checked_mul(size) != Some(terrain.sector_area)
            || (terrain.sectors_x, terrain.sectors_y) != (count, count)
            || sectors.len() != 1 + (count as usize).pow(2)
            || usize::from(terrain.last_sub_sector_id) + 1 != subs.len()
            || usize::from(terrain.next_path_area_id) != paths.len()
            || paths.first() != Some(&None)
        {
            return Err("invalid path sector grid");
        }
    }
    for (id, &handle) in paths.iter().enumerate().skip(1) {
        if handle.is_none() {
            continue;
        }
        let path = &areas.path_area(handle).ok_or("missing path area")?.rec;
        let ids = path.sector_ids();
        if usize::from(path.id) != id
            || terrain.continent_of_id(path.continent_id).is_none()
            || ids.is_empty()
            || ids.windows(2).any(|w| w[0] >= w[1])
            || ids.iter().any(|&sid| {
                let sector = terrain.table_at(EeAStarCmTable::PathSectors, usize::from(sid));
                areas.sector(sector).is_none_or(|s| !s.lists.path_area_ids.contains(&path.id))
            })
        {
            return Err("invalid path area membership");
        }
    }
    let mut parents = vec![None; subs.len()];
    for (id, &handle) in sectors.iter().enumerate().skip(1) {
        let sector = areas.sector(handle).ok_or("missing storm sector")?;
        let lists = &sector.lists;
        if usize::from(sector.id) != id
            || !(0..side).contains(&sector.center.x)
            || !(0..side).contains(&sector.center.y)
            || (size == 0 && lists.sub_sectors.is_empty())
            || lists.sub_sectors.windows(2).any(|w| w[0].id >= w[1].id)
            || lists
                .neighbors
                .iter()
                .any(|&h| areas.continent(h).is_none_or(|c| terrain.continent_of_id(c.rec.id) != h))
            || lists.path_area_ids.windows(2).any(|w| w[0] >= w[1])
            || lists.path_area_ids.iter().any(|&path| {
                let h = terrain.table_at(EeAStarCmTable::PathAreas, usize::from(path));
                areas.path_area(h).is_none_or(|p| p.rec.id != path || !p.rec.sector_ids().contains(&sector.id))
            })
        {
            return Err("invalid sector membership");
        }
        if size > 0 {
            let index = id as i32 - 1;
            let center = TilePoint::new(index / terrain.sectors_x, index % terrain.sectors_x);
            if sector.bounds != sectors::sector_rect(center, size, side) {
                return Err("invalid sector bounds");
            }
        }
        for child in &lists.sub_sectors {
            let index = usize::from(child.id);
            if child.sub.is_none() || subs.get(index) != Some(&child.sub) || parents[index].is_some() {
                return Err("invalid sub-sector membership");
            }
            parents[index] = handle;
        }
    }
    Ok(parents)
}

// The full graph updates both directions together, including diagonal
// corners. Weather-only nodes are allowed to have directed edges.
fn reciprocal_neighbors(world: &World, handle: Option<AreaHandle>) -> bool {
    let areas = world.areas();
    let Some(sub) = areas.sub(handle) else { return false };
    sub.lists.neighbors.iter().all(|&other| {
        let Some(peer) = areas.sub(other) else { return false };
        let corners = |edge: &crate::astar::sector_rec::EeAStarSubSectorLink| (edge.first, edge.second);
        peer.lists.neighbors.contains(&handle)
            && sub.lists.links_of(peer.id).iter().map(corners).eq(peer.lists.links_of(sub.id).iter().map(corners))
    })
}

/// The repair pass groups adjacent like terrain, then files the new
/// sub-sector against its center's area. A small area left by a repair
/// can still own another point in the same sub-sector. Preserve both IDs:
/// normal queries use the center and stale-sector lookups use the tile.
fn path_owner(
    world: &World,
    terrain: &EeAStarCmRecord,
    sub: &crate::astar::sector_rec::EeAStarSubSectorRecord,
    point: TilePoint,
) -> Option<u16> {
    let areas = world.areas();
    let path = |id: u16| areas.path_area(terrain.table_at(EeAStarCmTable::PathAreas, usize::from(id)));
    let filed = path(sub.path_area_id)?;
    if filed.base.tiles.set.contains(point) {
        return Some(sub.path_area_id);
    }
    if (point.x, point.y) == (sub.location.x, sub.location.y)
        || sub.is_stale
        || filed.rec.kind != sub.kind
        || filed.rec.unit_id != -1
    {
        return None;
    }
    areas.sector(sub.sector)?.lists.path_area_ids.iter().copied().find(|&id| {
        path(id).is_some_and(|other| {
            let a = &filed.rec;
            let b = &other.rec;
            b.kind == a.kind
                && b.unit_id == -1
                && b.continent_id == a.continent_id
                && b.surface_region == a.surface_region
                && b.water_body == a.water_body
                && b.space_region == a.space_region
                && ((a.land_mass == b.land_mass && other.base.tiles.set.size() == 1)
                    || (a.kind == Some(crate::astar::kinds::TileKind::Land)
                        && [a.land_mass, b.land_mass]
                            .into_iter()
                            .all(|mass| (1..terrain.next_land_mass).contains(&i32::from(mass)))))
                && other.base.tiles.set.contains(point)
        })
    })
}

/// Storm-only maps omit the native sector geometry and sparse tile sets.
/// The final native pass drops one or both column-major lookup grids.
/// Query the same sector lists as gameplay in their absence, without
/// emitting hull captures or persisting a newly populated cache.
fn path_tiles(world: &World, terrain: &EeAStarCmRecord, map: &Map) -> Result<()> {
    let areas = world.areas();
    let subs = terrain.table(EeAStarCmTable::PathSubSectors);
    if terrain.continent_ids.as_ref().is_some_and(|ids| ids.len() != map.grid_len()) {
        return Err("invalid continent grid");
    }
    let side = terrain.width as usize;
    let mut counts = vec![0; subs.len()];
    let paths = terrain.table(EeAStarCmTable::PathAreas);
    let mut path_counts = vec![0; paths.len()];
    // A repaired sub-sector can include a patch with its own area ID.
    // Record whether each whole area lies within one sub-sector. Zero
    // is the reserved sub-sector ID and marks a spanning area.
    let mut contained = vec![None; paths.len()];
    let mut patches = std::collections::BTreeSet::new();
    for i in 0..map.grid_len() {
        let point = TilePoint { x: (i / side) as i32, y: (i % side) as i32 };
        let id = terrain.sub_sector_id_at_in(world, point);
        let continent_id =
            terrain.continent_id_with_capture(world, point, crate::astar::area_ops::GeometryCapture::Suppressed);
        if map.tile(i64::from(point.x), i64::from(point.y)).is_none() {
            if id != 0 || continent_id != 0 {
                return Err("off-map path membership");
            }
            continue;
        }
        let handle = terrain.sub_sector_of_id(id);
        if handle.is_none() {
            return Err("missing playable sub-sector");
        }
        if objects::inspect_sub_in(world, handle, |sub, tiles| {
            let Some(owner) = path_owner(world, terrain, sub, point) else { return false };
            let continent = terrain.continent_of_id(sub.continent_id);
            if areas.continent(continent).is_none_or(|c| !c.base.tiles.set.contains(point)) {
                return false;
            }
            let owner_index = usize::from(owner);
            let parent = contained[owner_index].get_or_insert(id);
            if *parent != id {
                *parent = 0;
            }
            if owner != sub.path_area_id {
                patches.insert((id, sub.path_area_id, owner));
            }
            path_counts[owner_index] += 1;
            sub.sector == terrain.sector_at(point.x, point.y)
                && sub.continent_id == continent_id
                && tiles.set.contains(point)
        }) != Some(true)
        {
            return Err("invalid sub-sector tile");
        }
        counts[usize::from(id)] += 1;
    }
    for (id, &handle) in paths.iter().enumerate().skip(1) {
        if handle.is_none() {
            continue;
        }
        let path = areas.path_area(handle).ok_or("missing path area")?;
        let continent = terrain.continent_of_id(path.rec.continent_id);
        let lists = areas.continent(continent).and_then(|c| c.rec.lists()).ok_or("missing continent path list")?;
        if path_counts[id] == 0
            || path.base.tiles.set.size() != path_counts[id]
            || !lists.ids(EeAStarContinentList::PathAreas).contains(&path.rec.id)
        {
            return Err("invalid path area coverage");
        }
    }
    for (sub, center, owner) in patches {
        // Clearing forest can join separate land masses. Only the patch
        // away from the center can then belong to the other mass.
        // On one land mass the repair can place the center inside the
        // small patch, leaving the surrounding tiles in the larger area.
        let center = usize::from(center);
        let owner = usize::from(owner);
        if contained[owner] == Some(sub) {
            continue;
        }
        let mass = |i: usize| areas.path_area(paths[i]).map(|a| a.rec.land_mass);
        if contained[center] != Some(sub) || mass(center) != mass(owner) {
            return Err("invalid path area coverage");
        }
    }
    for (id, &handle) in subs.iter().enumerate().skip(1) {
        if handle.is_none() {
            continue;
        }
        if !reciprocal_neighbors(world, handle) {
            return Err("inconsistent path links");
        }
        if objects::inspect_sub_in(world, handle, |sub, tiles| {
            let path = terrain.table_at(EeAStarCmTable::PathAreas, usize::from(sub.path_area_id));
            counts[id] > 0
                && sub.num_tiles == counts[id]
                && tiles.set.size() == counts[id]
                && tiles.set.contains(sub.location)
                && terrain.continent_of_id(sub.continent_id).is_some()
                && areas
                    .path_area(path)
                    .is_some_and(|p| p.rec.id == sub.path_area_id && p.rec.continent_id == sub.continent_id)
                && areas.sector(sub.sector).is_some_and(|s| s.lists.path_area_ids.contains(&sub.path_area_id))
        }) != Some(true)
        {
            return Err("invalid sub-sector path area");
        }
    }
    Ok(())
}

pub(crate) fn routes(world: &World, terrain: &EeAStarCmRecord) -> Result<()> {
    let map = world.map().ok_or("missing terrain map")?;
    let side = map.rts.size as u32;
    let sectors = terrain.table(EeAStarCmTable::PathSectors);
    let subs = terrain.table(EeAStarCmTable::PathSubSectors);
    let grid = terrain.sub_sector_ids.as_deref();
    if (terrain.width, terrain.height) != (side, side)
        || grid.is_some_and(|ids| ids.len() != map.grid_len())
        || (terrain.sector_size == 0
            && grid.is_none_or(|ids| ids.iter().any(|&id| terrain.sub_sector_of_id(id).is_none())))
        || subs.first() != Some(&None)
        || sectors.first() != Some(&None)
    {
        return Err("invalid storm routing grid");
    }
    let areas = world.areas();
    let parents = sector_parents(world, terrain, map.rts.size)?;
    if !crate::astar::pm::land::valid_sector_queue(world, terrain) {
        return Err("invalid pending sector tiles");
    }
    let known = |h: Option<AreaHandle>| areas.sub(h).is_some_and(|n| subs.get(usize::from(n.id)) == Some(&h));
    for (id, &handle) in subs.iter().enumerate().skip(1) {
        if handle.is_none() {
            continue;
        }
        let sub = areas.sub(handle).ok_or("missing storm sub-sector")?;
        if usize::from(sub.id) != id
            || sub.sector.is_none()
            || parents[id] != sub.sector
            || map.tile(i64::from(sub.location.x), i64::from(sub.location.y)).is_none()
            || sub.lists.neighbors.iter().any(|&h| !known(h))
            || sub.lists.links.windows(2).any(|w| w[0].id > w[1].id)
            || sub.lists.links.iter().any(|link| {
                let other = terrain.sub_sector_of_id(link.id);
                other.is_none()
                    || !sub.lists.neighbors.contains(&other)
                    || [link.first, link.second].iter().any(|&h| h.is_some() && !known(h))
            })
        {
            return Err("invalid storm sector link");
        }
    }
    if terrain.sector_size > 0 {
        path_tiles(world, terrain, map)?;
    }
    let continents = terrain.table(EeAStarCmTable::Continents);
    if continents.len() < 2
        || continents[0].is_some()
        || continents.iter().enumerate().skip(1).any(|(id, &handle)| {
            areas.continent(handle).is_none_or(|c| usize::from(c.rec.id) != id || c.base.tiles.set.size() == 0)
        })
    {
        return Err("invalid storm continents");
    }
    Ok(())
}

impl<'a> TerrainArchive<'a> {
    pub(super) fn image_holders(world: &World) -> Result<Vec<crate::ids::SavedUnitId>> {
        images::holders(world)
    }

    pub(super) fn check_viewers(&self, roster: &super::Roster) -> Result<()> {
        if self.images.viewers().any(|viewer| !roster.seats.iter().any(|seat| seat.id == viewer)) {
            return Err("terrain image viewer missing from roster");
        }
        Ok(())
    }

    /// Capture both sides of the placement and image links in a single borrow.
    pub fn capture_with_units(world: &World) -> Result<(Vec<u8>, UnitArchive)> {
        let units = UnitArchive::capture_for_terrain(world, &images::holders(world)?)?;
        Ok((Self::save_grid(world, Some(&units))?, units))
    }

    /// Save a square or diamond map and its weather or native path graph. Terrain alone
    /// cannot restore placement, so reject any occupied lists.
    pub fn save(world: &World) -> Result<Vec<u8>> {
        Self::save_grid(world, None)
    }

    /// UnitArchive is the sole owner of placement order. Revalidate it on
    /// the same borrow that supplies the terrain before omitting those lists.
    pub fn save_with_units(world: &World, units: &UnitArchive) -> Result<Vec<u8>> {
        let occupied = units.placement_dimensions().is_some();
        let images = images::holders(world)?;
        units.validate_ghosts(images.iter().copied())?;
        if (occupied || world.areas().herd_count() != 0 || !images.is_empty())
            && units.recapture_before_turn(world, images, [])? != *units
        {
            return Err("occupied terrain requires a matching full unit archive");
        }
        Self::save_grid(world, Some(units))
    }

    /// Only pass units just captured against this exact borrow. The public
    /// entry point checks snapshots supplied independently.
    pub(super) fn save_grid(world: &World, units: Option<&UnitArchive>) -> Result<Vec<u8>> {
        let occupied = units.and_then(UnitArchive::placement_dimensions).is_some();
        let seat = units.and_then(UnitArchive::player);
        if occupied && seat.is_some() {
            return Err("occupied terrain requires all placed units");
        }
        if WorldView::from_world(world).is_some() || world.path_manager.is_none() {
            return Err("expected standalone terrain");
        }
        let map = world.map().ok_or("missing map")?;
        let terrain = search_terrain(world).ok_or("missing storm terrain")?;
        let (side, count) = layout(map)?;
        if map.grid_len() != count
            || map.tile_array_len() != count
            || map.fields.next_tile as usize > count
            || map.fields.tile_array_count as usize != count
            || !map.tile_runs.is_empty()
            || map.l1955ec != 0
        {
            return Err("expected a complete generated grid");
        }
        let diamond = (map.fields.next_tile as usize) < count;
        if diamond {
            check_diamond(map)?;
        }
        routes(world, terrain)?;
        if !occupied
            // Other seats can own an external x chain with no tile occupancy.
            // The caller rebuilds those identities before installing the map.
            // Actual tile and region membership always requires the full archive.
            && ((seat.is_none() && world.units().chain_first.is_some())
                || world.units().entries().any(|(_, entry)| {
                    let unit = &entry.unit;
                    let external = seat.zip(unit.rts.player).is_some_and(|(saved, owner)| owner != saved);
                    unit.rts.tile.is_some() || (!external && (unit.tile_node.is_some() || unit.rts.tile_node.is_some()))
                }))
        {
            return Err("unit placement requires a full archive");
        }
        let region_size = if let Some(table) = map.unit_regions_ref() {
            let size = table.size();
            if size <= 0
                || side.div_ceil(size as usize).pow(2) != table.count()
                || (!occupied && (0..table.count()).any(|i| !table.at(i).unwrap().is_empty()))
            {
                return Err("invalid or unpaired combat regions");
            }
            size
        } else {
            0
        };
        let sight = map.terrain.tile_rows().iter().flat_map(|row| &row.items).any(|t| t.reference_count != 0);
        let has_images = world.images().next().is_some();
        let mut images = images::Writer::default();
        let mut out = if has_images || diamond || sight || occupied || region_size != 0 {
            let mut header = if has_images {
                IMAGES
            } else if diamond {
                DIAMOND
            } else if sight {
                SIGHT
            } else {
                SPATIAL
            }
            .to_vec();
            header.extend(region_size.to_le_bytes());
            header.push(
                u8::from(occupied)
                    | (u8::from((has_images || diamond) && sight) << 1)
                    | (u8::from(has_images && diamond) << 2),
            );
            header
        } else {
            MAGIC.to_vec()
        };
        let r = &map.rts;
        let f = &map.fields;
        for v in [r.f1955f4, r.f1955f8, r.f1955fc] {
            out.extend(v.to_le_bytes());
        }
        for v in [r.l195600, r.l195604, r.l195608, r.l19560c, r.l195610, r.l195614, r.size] {
            out.extend(v.to_le_bytes());
        }
        for v in [r.u19561c, f.map_characteristics.bits(), f.u195650, f.u19565c, f.checksum_cursor] {
            out.extend(v.to_le_bytes());
        }
        out.push(u8::from(r.b195620));
        for i in 0..count {
            let t = map.tile_by_array_index(i).unwrap();
            let unused = i >= map.fields.next_tile as usize;
            if (!diamond && map.tile_by_grid_index(i).is_none_or(|slot| !std::ptr::eq(t, slot)))
                || ((!occupied || unused) && !t.is_units_empty())
                // Region saves only carry AI values for actual grid cells.
                || (unused && t.ai_value() != 0)
                || t.visibility_words().len() != map.words_per_tile()
                || !t.height().is_finite()
            {
                return Err("unsupported generated tile");
            }
            images.tile(world, units, i as u32, t.doppelgangers())?;
            out.extend(t.height().to_le_bytes());
            for word in t.visibility_words() {
                out.extend(word.to_le_bytes());
            }
            out.extend(t.terrain_type().raw().to_le_bytes());
        }
        let mut mesh = MemoryBuffer::new(1024, true, 1);
        if map.terrain.tile_row_count() != 0 {
            if map.terrain.tile_row_count() != r.size as usize
                || map.terrain.point_rows().iter().flat_map(|row| &row.items).any(|p| !p.z.is_finite())
            {
                return Err("unsupported terrain mesh");
            }
            map.terrain.save(&mut FileFieldIo(&mut mesh)).map_err(|_| "could not save mesh")?;
        }
        put_bytes(&mut out, mesh.contents())?;
        // The terrain is installed before its units. Herd territory and
        // exact serials are rebound by the complete unit archive.
        let regions = if world.areas().herd_count() != 0 {
            if units.is_none_or(|units| units.player().is_some()) {
                return Err("herd areas require the full unit archive");
            }
            let mut grid = terrain.clone();
            grid.tables_mut().areas.retain(|entry| world.areas().herd_fields(entry.area.herd()).is_none());
            cm_io::write_regions_in(world, &grid)
        } else {
            cm_io::write_regions_in(world, terrain)
        };
        put_bytes(&mut out, &regions)?;
        if sight {
            for tile in map.terrain.tile_rows().iter().flat_map(|row| &row.items) {
                out.extend(tile.reference_count.to_le_bytes());
            }
        }
        if has_images {
            if images.has_graphics() {
                out[..IMAGES.len()].copy_from_slice(IMAGE_GRAPHICS);
            }
            images.finish(world, &mut out)?;
        }
        Ok(out)
    }

    pub fn decode(bytes: &'a [u8]) -> Result<Self> {
        Self::decode_grid(bytes, None)
    }

    /// Decode terrain and its unit rows together. An image can be the
    /// last holder of a removed unit. Check both directions before use.
    pub fn decode_pair(bytes: &'a [u8], unit_bytes: &[u8]) -> Result<(Self, UnitArchive)> {
        let units = UnitArchive::decode_for_terrain(unit_bytes)?;
        let terrain = Self::decode_with_units(bytes, &units)?;
        Ok((terrain, units))
    }

    /// Check the saved map dimensions before allocating empty spatial lists.
    /// Use `install_with_units` or `restore_with_units` for image-bearing maps.
    pub fn decode_with_units(bytes: &'a [u8], units: &UnitArchive) -> Result<Self> {
        Self::decode_for_match(bytes, units, [])
    }

    pub(super) fn decode_for_match(
        bytes: &'a [u8],
        units: &UnitArchive,
        effects: impl IntoIterator<Item = crate::ids::SavedUnitId>,
    ) -> Result<Self> {
        let dimensions = units.placement_dimensions();
        if dimensions.is_some() && units.player().is_some() {
            return Err("partial placement cannot populate saved terrain");
        }
        let grid = Self::decode_grid(bytes, Some(units))?;
        units.validate_ghosts(grid.images.sources().chain(effects))?;
        Ok(grid)
    }

    fn decode_grid(bytes: &'a [u8], units: Option<&UnitArchive>) -> Result<Self> {
        let placement = units.and_then(UnitArchive::placement_dimensions);
        let graphics = bytes.starts_with(IMAGE_GRAPHICS);
        let has_images = graphics || bytes.starts_with(IMAGES);
        let mut diamond = bytes.starts_with(DIAMOND);
        let (mut input, region_size, occupied, sight) = if let Some(payload) = bytes
            .strip_prefix(IMAGE_GRAPHICS)
            .or_else(|| bytes.strip_prefix(IMAGES))
            .or_else(|| bytes.strip_prefix(DIAMOND))
            .or_else(|| bytes.strip_prefix(SIGHT))
            .or_else(|| bytes.strip_prefix(SPATIAL))
        {
            let mut input = Reader(payload);
            let size = i32::from_le_bytes(input.read()?);
            let [flags] = input.read()?;
            let allowed = if has_images {
                7
            } else if diamond {
                3
            } else {
                1
            };
            if size < 0 || flags > allowed || (bytes.starts_with(SPATIAL) && flags == 0 && size == 0) {
                return Err("invalid terrain placement header");
            }
            diamond |= flags & 4 != 0;
            (input, size, flags & 1 != 0, bytes.starts_with(SIGHT) || flags & 2 != 0)
        } else {
            (Reader(bytes.strip_prefix(MAGIC).ok_or("unknown terrain archive")?), 0, false, false)
        };
        let mut map = Box::new(Map::new(f32::from_le_bytes(input.read()?)));
        let r = &mut map.rts;
        r.f1955f8 = f32::from_le_bytes(input.read()?);
        r.f1955fc = f32::from_le_bytes(input.read()?);
        for v in [
            &mut r.l195600,
            &mut r.l195604,
            &mut r.l195608,
            &mut r.l19560c,
            &mut r.l195610,
            &mut r.l195614,
            &mut r.size,
        ] {
            *v = i32::from_le_bytes(input.read()?);
        }
        let f = &mut map.fields;
        r.u19561c = u32::from_le_bytes(input.read()?);
        f.map_characteristics = MapCharacteristics::from_bits(u32::from_le_bytes(input.read()?));
        for v in [&mut f.u195650, &mut f.u19565c, &mut f.checksum_cursor] {
            *v = u32::from_le_bytes(input.read()?);
        }
        r.b195620 = match input.read()? {
            [0] => false,
            [1] => true,
            _ => return Err("invalid tile flag"),
        };
        let (size, count) = layout(&map)?;
        if placement != occupied.then_some((size, region_size as usize)) {
            return Err("terrain and unit placement disagree");
        }
        if count > input.0.len() / (8 + 4 * map.words_per_tile()) {
            return Err("truncated terrain grid");
        }
        if region_size != 0 {
            map.init_unit_regions((size as u32).div_ceil(region_size as u32), region_size);
        }
        map.reserve_tiles(count);
        map.reset_grid(count);
        for i in 0..count {
            let height = f32::from_le_bytes(input.read()?);
            if !height.is_finite() {
                return Err("nonfinite tile height");
            }
            if !diamond {
                map.set_grid_slot(i % size, i / size, Some(i as u32));
            }
            let tile = map.tile_by_array_index_mut(i).unwrap();
            tile.set_height(height);
            for word in tile.visibility_words_mut() {
                *word = u32::from_le_bytes(input.read()?);
            }
            tile.set_terrain_type(TerrainType::new(i32::from_le_bytes(input.read()?)));
        }
        let mesh = input.bytes()?;
        let regions = input.bytes()?;
        if regions.is_empty() {
            return Err("invalid terrain sections");
        }
        if !mesh.is_empty() {
            let mut dimensions = Reader(mesh);
            let width = i32::from_le_bytes(dimensions.read()?);
            let height = i32::from_le_bytes(dimensions.read()?);
            if width <= 0 || height <= 0 || width.checked_add(height) != Some(map.rts.size) {
                return Err("invalid terrain mesh dimensions");
            }
            let mut file = MemoryBuffer::over(mesh.into(), 1024, true);
            // Texture IDs are simulation inputs. No renderer registry is available.
            map.terrain.load(&mut FileFieldIo(&mut file), &[1; 256]).map_err(|_| "invalid terrain mesh")?;
            if file.position() != mesh.len() as i64
                || map.terrain.point_rows().iter().flat_map(|row| &row.items).any(|p| !p.z.is_finite())
            {
                return Err("invalid terrain mesh body");
            }
        }
        map.fields.next_tile = count as u32;
        if diamond {
            let slots = diamond_slots(&map)?;
            let used = slots.iter().map(ExactSizeIterator::len).sum::<usize>();
            if used >= count {
                return Err("expected sparse diamond");
            }
            map.fields.next_tile = used as u32;
            for (index, slot) in slots.into_iter().flatten().enumerate() {
                map.set_grid_slot(slot % size, slot / size, Some(index as u32));
            }
        }
        if sight {
            let mut any = false;
            for y in 0..map.terrain.tile_row_count() {
                let row = &map.terrain.tile_rows()[y];
                let start = row.start;
                for offset in 0..row.items.len() {
                    let count = u16::from_le_bytes(input.read()?);
                    any |= count != 0;
                    map.terrain.set_tile_reference_count(start + offset as u32, y as u32, count);
                }
            }
            if !any {
                return Err("empty terrain sight references");
            }
        }
        let images = if has_images {
            let units = units.ok_or("terrain images require units")?;
            images::Images::read(&mut Reader(input.bytes()?), map.fields.next_tile, units, graphics)?
        } else {
            images::Images::default()
        };
        if !input.0.is_empty() {
            return Err("trailing terrain bytes");
        }
        Ok(Self { map, regions, images })
    }

    /// Install the grid before the units and bind image sources last.
    /// Discard the destination if any of these steps fails.
    pub fn install_with_units(self, world: &mut World, units: &UnitArchive) -> Result<()> {
        self.install_for_match(world, units, [])
    }

    pub(super) fn install_for_match(
        self,
        world: &mut World,
        units: &UnitArchive,
        effects: impl IntoIterator<Item = crate::ids::SavedUnitId>,
    ) -> Result<()> {
        let (_, images) = self.install_grid(world)?;
        units.install_with_sources(world, images.sources().chain(effects))?;
        images.install(world)
    }

    /// Rebind a prebuilt roster after installing its terrain.
    pub fn restore_with_units(self, world: &mut World, units: &UnitArchive) -> Result<()> {
        let (_, images) = self.install_grid(world)?;
        units.restore_with_images(world, &images.sources().collect::<Vec<_>>())?;
        images.install(world)
    }

    pub fn install(self, world: &mut World) -> Result<Arc<EeAStarCmRecord>> {
        if !self.images.is_empty() {
            return Err("image terrain requires paired unit installation");
        }
        self.install_grid(world).map(|(grid, _)| grid)
    }

    fn install_grid(mut self, world: &mut World) -> Result<(Arc<EeAStarCmRecord>, images::Images)> {
        if WorldView::from_world(world).is_some()
            || world.map().is_some()
            || world.images().next().is_some()
            || world.path_manager.is_some()
            || !world.areas().is_empty()
            || world.areas().herd_count() != 0
        {
            return Err("terrain destination already in use");
        }
        self.images.bind_graphics(world)?;
        world.install_map(self.map);
        let mut terrain = EeAStarCmRecord::new();
        let result =
            terrain.restore_loaded_in(world, self.regions).ok_or("invalid continent regions").and_then(|loaded| {
                if !loaded.all_player_areas_matched() {
                    return Err("terrain player areas differ from checkpoint");
                }
                terrain.finish_region_restore(loaded);
                routes(world, &terrain)?;
                // The game loader tolerates unknown optional corners by
                // replacing them with null, and ignores duplicate map keys.
                // A portable archive must retain every encoded link.
                if cm_io::write_regions_in(world, &terrain) != self.regions {
                    return Err("noncanonical terrain regions");
                }
                Ok(())
            });
        if let Err(error) = result {
            // The native loader stages areas as it reads. Only our own map
            // and regions are present, so discard the failed prefix together.
            world.areas_mut().clear();
            world.take_map();
            return Err(error);
        }
        Ok((pm::install_standalone(world, terrain), self.images))
    }
}
