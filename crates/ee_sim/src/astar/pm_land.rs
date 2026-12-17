//! Between-tick land routing. The caller restores the same map, unit roster,
//! transforms and simulation clock first. Preserve the actual open/closed
//! frontier rather than rerunning searches against potentially moved units.
use super::{FileIn, FileOut, Item, Node, PathManager, PathRecord, SavedSearch};
use crate::app::capture_record::{fnv, Fnv, FNV_BASIS};
use crate::astar::{path_search::PathSearch, pm_host};
use crate::ids::UnitId;
use crate::units::waypoints::{EeUnitsWaypoint, EeUnitsWaypoints};
use crate::World;
use ee_base::fs::{Error, Result};
use std::collections::{BTreeMap, BTreeSet};

/// Little-endian saved-search fields, without the file adapter or any handles.
struct Bytes(Vec<u8>);
impl FileOut for Bytes {
    fn put(&mut self, value: Item) {
        match value {
            Item::U32(v) => self.0.extend(v.to_le_bytes()),
            Item::I32(v) => self.0.extend(v.to_le_bytes()),
            Item::U16(v) => self.0.extend(v.to_le_bytes()),
            Item::F32(v) => self.0.extend(v.to_le_bytes()),
            Item::Bool(v) => self.0.push(u8::from(v)),
            Item::Bytes(v) => self.0.extend(v),
        }
    }
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> std::result::Result<[u8; N], i32> {
        let (value, rest) = self.0.split_first_chunk::<N>().ok_or(-1)?;
        self.0 = rest;
        Ok(*value)
    }
}

impl FileIn for Reader<'_> {
    fn u32(&mut self) -> std::result::Result<u32, i32> {
        self.take().map(u32::from_le_bytes)
    }
    fn i32(&mut self) -> std::result::Result<i32, i32> {
        self.take().map(i32::from_le_bytes)
    }
    fn u16(&mut self) -> std::result::Result<u16, i32> {
        self.take().map(u16::from_le_bytes)
    }
    fn f32(&mut self) -> std::result::Result<f32, i32> {
        let value = f32::from_le_bytes(self.take()?);
        value.is_finite().then_some(value).ok_or(-1)
    }
    fn bool(&mut self) -> std::result::Result<bool, i32> {
        match self.take()? {
            [0] => Ok(false),
            [1] => Ok(true),
            _ => Err(-1),
        }
    }
    fn bytes(&mut self, len: usize) -> std::result::Result<Vec<u8>, i32> {
        let (bytes, rest) = self.0.split_at_checked(len).ok_or(-1)?;
        self.0 = rest;
        Ok(bytes.to_vec())
    }
}

fn terrain(world: &World) -> Option<u64> {
    if !crate::units::rec::standalone_orders(world) {
        return None;
    }
    let map = world.map()?;
    let cm = world.path_manager.as_ref()?.terrain.as_deref()?;
    let size = map.rts.mSize;
    if size <= 0 || (cm.width, cm.height) != (size as u32, size as u32) {
        return None;
    }
    let mut hash = Fnv::default();
    for v in [size, map.rts.mL195608, map.rts.mL19560C, map.rts.mL195610, cm.checksum] {
        hash.i32(v);
    }
    for x in 0..size {
        for y in 0..size {
            let Some(tile) = map.tile(x.into(), y.into()) else {
                hash.u8(0);
                continue;
            };
            hash.u8(1);
            hash.i32(tile.terrain_type());
            hash.u8(tile.ai_value() as u8);
            hash.u16(cm.grid_continent_id(x, y).unwrap_or_default());
        }
    }
    Some(hash.0)
}

fn walker(world: &World, id: u32) -> Option<(UnitId, u64)> {
    let handle = pm_host::stranded_unit(world, id);
    if handle == 0 || pm_host::resolve(world, id) != handle {
        return None;
    }
    let key = world.units().id_of_handle(handle)?;
    let unit = world.units().get_live(key)?;
    let class = unit.unit.mUnitClass?;
    let row = &world.class(class)?.fields;
    if row.mDomains != 2 || !unit.complex.mBoundedPathTiles.is_empty() {
        return None;
    }
    let mut hash = Fnv::default();
    hash.u16(class.raw());
    hash.u32(row.mUnitType);
    hash.u32(row.mCategory);
    hash.f32(row.mInnerCollisionSphere);
    hash.i32(unit.rts.mTileX);
    hash.i32(unit.rts.mTileY);
    hash.i32(unit.complex.mFormationRank);
    for i in 0..3 {
        hash.f32(unit.physical_model.location.m[i][3]);
    }
    let stats = world.upgrade(crate::ids::StatsHandle::opt_u64(unit.unit.mStats));
    for tile in 0..17 {
        hash.u8(u8::from(crate::units::cls_answers::can_move_on_terrain(row, stats.map(|s| &s.fields), tile)));
    }
    Some((key, hash.0))
}

/// The graph archive owns the ordered batches. A restored timer must run
/// against these same sectors, including every pending tile within a batch.
pub(crate) fn valid_sector_queue(world: &World, cm: &crate::astar::cm::EeAStarCmRecord) -> bool {
    let Some(map) = world.map() else { return false };
    let mut previous = 0;
    for batch in &cm.tables().sector_tiles {
        if batch.id <= previous || batch.tiles.is_empty() || cm.sector_size <= 0 || cm.clearing {
            return false;
        }
        let handle = cm.table_at(crate::astar::cm::EeAStarCmTable::PathSectors, usize::from(batch.id));
        if world.areas().sector(handle).is_none_or(|s| s.id != batch.id)
            || batch
                .tiles
                .iter()
                .any(|p| map.tile(i64::from(p.x), i64::from(p.y)).is_none() || cm.sector_at(p.x, p.y) != handle)
        {
            return false;
        }
        previous = batch.id;
    }
    true
}

fn repair_hash(world: &World) -> Option<u64> {
    let cm = world.path_manager.as_ref()?.terrain.as_deref()?;
    if cm.tables().sector_tiles.is_empty() || !valid_sector_queue(world, cm) {
        return None;
    }
    Some(fnv(FNV_BASIS, &crate::astar::cm_io::write_regions_in(world, cm)))
}

fn supported(manager: &PathManager, graphs: bool) -> bool {
    manager.active.is_empty()
        && manager.pending.is_empty()
        && manager.loaded_running.is_none()
        && manager.loaded_graphs.is_empty()
        && manager.loaded_searches.is_empty()
        && (graphs || manager.auto_paths.is_empty())
}

/// Save all pending searches and completed land waypoints. Reject graph
/// requests here. Their owners belong in the combined storm checkpoint.
pub fn checkpoint(world: &World) -> Result<Vec<u8>> {
    capture(world, false)?.ok_or(Error::Failed)
}

pub(crate) fn capture(world: &World, graphs: bool) -> Result<Option<Vec<u8>>> {
    let installed = world.path_manager.as_ref().ok_or(Error::NotFound)?;
    let m = installed.queues().ok_or(Error::AlreadyExists)?;
    if !supported(m, graphs) {
        return Err(Error::Failed);
    }
    let mut roster = BTreeMap::new();
    for (key, unit) in world.units().iter() {
        let active = unit.complex.mNumPathRequests != 0 || unit.waypoints.as_ref().is_some_and(|v| !v.is_empty());
        if active && roster.insert(unit.rts.mUnitID, key).is_some() {
            return Err(Error::Failed);
        }
    }
    if graphs && !m.updating_regions && roster.is_empty() && m.paths.is_empty() && m.record == PathRecord::default() {
        return Ok(None);
    }
    let magic = if m.updating_regions { b"LR02" } else { b"LR01" };
    let mut bytes = Bytes(magic.to_vec());
    bytes.0.extend(terrain(world).ok_or(Error::Failed)?.to_le_bytes());
    if m.updating_regions {
        bytes.put(Item::U32(m.next_region_time));
        bytes.0.extend(repair_hash(world).ok_or(Error::Failed)?.to_le_bytes());
    }
    for word in m.record.save_words() {
        bytes.put(Item::U32(word));
    }
    bytes.put(Item::U32(roster.len() as u32));
    for (&id, &key) in &roster {
        let (live, fingerprint) = walker(world, id).ok_or(Error::Failed)?;
        if key != live {
            return Err(Error::Failed);
        }
        let u = world.units().get(key).ok_or(Error::NotFound)?;
        let list = u.waypoints.as_deref().ok_or(Error::Failed)?;
        bytes.put(Item::U32(id));
        bytes.0.extend(fingerprint.to_le_bytes());
        bytes.put(Item::I32(u.complex.mNumPathRequests));
        bytes.put(Item::Bool(u.complex.mIsPathDone));
        bytes.put(Item::U32(list.len() as u32));
        for i in 0..list.len() {
            let w = list.get(i).unwrap();
            for v in w.location.into_iter().chain([w.distance, w.start_distance]) {
                if !v.is_finite() {
                    return Err(Error::Failed);
                }
                bytes.put(Item::F32(v));
            }
        }
    }
    bytes.put(Item::U32(m.paths.len() as u32));
    let mut seen = BTreeSet::new();
    for &n in &m.paths {
        let node = m.node(n);
        if node.request != 0 || node.graph_machine != 0 || !seen.insert(node.unit) {
            return Err(Error::Failed);
        }
        let key = roster.get(&node.unit).ok_or(Error::Failed)?;
        let handle = world.units().handle_of(*key).ok_or(Error::Failed)?;
        let saved = PathSearch::save_land(world, node, handle).ok_or(Error::Failed)?;
        saved.write(&mut bytes);
        bytes.put(Item::I32(node.l34));
    }
    bytes.0.extend(fnv(FNV_BASIS, &bytes.0).to_le_bytes());
    Ok(Some(bytes.0))
}

struct Route {
    key: UnitId,
    count: i32,
    done: bool,
    points: Box<EeUnitsWaypoints>,
}

pub(crate) struct Prepared {
    repair: Option<u32>,
    routes: BTreeMap<u32, Route>,
    record: PathRecord,
    searches: Vec<(Node, PathSearch)>,
}

impl Prepared {
    pub(crate) fn read(world: &World, bytes: &[u8], graphs: bool) -> Result<Self> {
        let installed = world.path_manager.as_ref().ok_or(Error::NotFound)?;
        let m = installed.queues().ok_or(Error::AlreadyExists)?;
        if m.updating_regions || !supported(m, graphs) || !m.paths.is_empty() || m.record != PathRecord::default() {
            return Err(Error::AlreadyExists);
        }
        let (data, check) = bytes.split_last_chunk::<8>().ok_or(Error::Failed)?;
        if fnv(FNV_BASIS, data) != u64::from_le_bytes(*check) {
            return Err(Error::Failed);
        }
        Self::decode(world, &mut Reader(data)).map_err(|_| Error::Failed)
    }

    fn decode(world: &World, file: &mut Reader<'_>) -> std::result::Result<Self, i32> {
        let scheduled = match &file.take::<4>()? {
            b"LR01" => false,
            b"LR02" => true,
            _ => return Err(-1),
        };
        if Some(u64::from_le_bytes(file.take()?)) != terrain(world) {
            return Err(-1);
        }
        let repair = if scheduled {
            let deadline = file.u32()?;
            if Some(u64::from_le_bytes(file.take()?)) != repair_hash(world) {
                return Err(-1);
            }
            Some(deadline)
        } else {
            None
        };
        let record = PathRecord::load_words(|| file.u32().ok()).ok_or(-1)?;
        let mut routes = BTreeMap::new();
        for _ in 0..file.u32()? {
            let id = file.u32()?;
            let hash = u64::from_le_bytes(file.take()?);
            let (key, expected) = walker(world, id).ok_or(-1)?;
            if hash != expected || routes.contains_key(&id) {
                return Err(-1);
            }
            let count = file.i32()?;
            let done = file.bool()?;
            let mut points = Box::<EeUnitsWaypoints>::default();
            for _ in 0..file.u32()? {
                points.push_back(EeUnitsWaypoint {
                    location: [file.f32()?, file.f32()?, file.f32()?],
                    distance: file.f32()?,
                    start_distance: file.f32()?,
                });
            }
            routes.insert(id, Route { key, count, done, points });
        }
        let mut searches = Vec::new();
        let mut seen = BTreeSet::new();
        for _ in 0..file.u32()? {
            let saved = SavedSearch::read(file)?;
            if !seen.insert(saved.unit) {
                return Err(-1);
            }
            let route = routes.get(&saved.unit).ok_or(-1)?;
            let unit = world.units().handle_of(route.key).ok_or(-1)?;
            let machine = PathSearch::restore_land(world, &saved, unit).ok_or(-1)?;
            let [passes, l04, l20, l24, l28, l2c] = saved.node;
            let node = Node {
                unit: saved.unit,
                tile: (saved.tile[0], saved.tile[1]),
                passes,
                l04,
                l20,
                l24,
                l28,
                l2c,
                l34: file.i32()?,
                ..Default::default()
            };
            searches.push((node, machine));
        }
        if !file.0.is_empty() {
            return Err(-1);
        }
        Ok(Self { repair, routes, record, searches })
    }

    pub(crate) fn install(self, world: &mut World) {
        let (units, searches, installed) = world.land_restore_parts();
        let m = installed.queues_mut().unwrap();
        m.record = self.record;
        if let Some(deadline) = self.repair {
            m.next_region_time = deadline;
            m.updating_regions = true;
        }
        for (mut node, machine) in self.searches {
            let key = self.routes[&node.unit].key;
            // Both the queue node and its machine own the walker.
            units.add_holder(key);
            units.add_holder(key);
            node.path_machine = searches.insert(machine);
            m.paths.push_back(m.nodes.len() as u32);
            m.nodes.push(node);
        }
        for route in self.routes.into_values() {
            let u = world.units_mut().get_mut(route.key).unwrap();
            u.complex.mNumPathRequests = route.count;
            u.complex.mIsPathDone = route.done;
            u.waypoints = Some(route.points);
        }
    }
}

/// Restore to an idle standalone manager. Nothing changes on rejection.
pub fn restore(world: &mut World, bytes: &[u8]) -> Result<()> {
    Prepared::read(world, bytes, false)?.install(world);
    Ok(())
}
