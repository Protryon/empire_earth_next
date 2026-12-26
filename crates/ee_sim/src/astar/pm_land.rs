//! Between-tick land and surface ship routing. The caller restores the same map, unit roster,
//! transforms and simulation clock first. Preserve the actual open/closed
//! frontier rather than rerunning searches against potentially moved units.
use super::{
    FileIn, FileOut, Item, Node, PathManager, PathRecord, RunningState, SavedGraph, SavedSearch, EE_PATH_NO_UNIT,
};
use crate::app::capture_record::{fnv, Fnv, FNV_BASIS};
use crate::astar::graph_search::GraphSearch;
use crate::astar::kinds::MachineType;
use crate::astar::{path_search::PathSearch, pm_host};
use crate::game_ids::TerrainType;
use crate::ids::SavedUnitId;
use crate::ids::UnitId;
use crate::unit_ids::Domains;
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

/// Use the path manager's record layout inside a length-delimited world block.
pub(crate) fn write_native(out: &mut Vec<u8>, write: impl FnOnce(&mut dyn FileOut)) {
    let mut file = Bytes(std::mem::take(out));
    write(&mut file);
    *out = file.0;
}

/// Share the checked little-endian reader with native world-chunk records.
/// Commit the caller's cursor only after the whole record was decoded.
pub(crate) fn read_native<T>(
    bytes: &mut &[u8],
    read: impl FnOnce(&mut dyn FileIn) -> std::result::Result<T, i32>,
) -> std::result::Result<T, i32> {
    let mut file = Reader(bytes);
    let record = read(&mut file)?;
    *bytes = file.0;
    Ok(record)
}

fn terrain(world: &World) -> Option<u64> {
    if !crate::units::rec::standalone_orders(world) {
        return None;
    }
    let map = world.map()?;
    let cm = world.path_manager.as_ref()?.terrain.as_deref()?;
    let size = map.rts.size;
    if size <= 0 || (cm.width, cm.height) != (size as u32, size as u32) {
        return None;
    }
    let mut hash = Fnv::default();
    for v in [size, map.rts.l195608, map.rts.l19560c, map.rts.l195610, cm.checksum] {
        hash.i32(v);
    }
    for x in 0..size {
        for y in 0..size {
            let Some(tile) = map.tile(x.into(), y.into()) else {
                hash.u8(0);
                continue;
            };
            hash.u8(1);
            hash.i32(tile.terrain_type().raw());
            hash.u8(tile.ai_value() as u8);
            hash.u16(cm.grid_continent_id(x, y).unwrap_or_default());
        }
    }
    Some(hash.0)
}

struct Walker {
    key: UnitId,
    fingerprint: u64,
    machine: MachineType,
}

fn walker(world: &World, id: u32) -> Option<Walker> {
    let handle = pm_host::saved_unit(world, crate::ids::SavedUnitId::new(id))?;
    if pm_host::resolve(world, id) != Some(handle) {
        return None;
    }
    let key = world.units().id_of_handle(handle)?;
    let unit = world.units().get_live(key)?;
    let class = unit.unit.unit_class?;
    let row = &world.class(class)?.fields;
    let mut hash = Fnv::default();
    hash.u16(class.raw());
    hash.u32(row.unit_type.raw().into());
    hash.u32(row.category as u32);
    hash.f32(row.inner_collision_sphere);
    for v in unit.rts.tile_or_far() {
        hash.i32(v);
    }
    hash.i32(unit.complex.formation_rank);
    for i in 0..3 {
        hash.f32(unit.physical_model.location.m[i][3]);
    }
    let stats = world.upgrade(unit.unit.stats);
    // Both ships and fishing boats use the surface machine. They depend on
    // the region grid, water state and epoch for blocker costs. The class
    // category above still separates their route fingerprints.
    // Submerged, air and mixed-domain walkers require different checks.
    let machine = match row.domains {
        Domains::LAND => MachineType::LAND,
        Domains::SEA
            if matches!(
                row.category,
                crate::unit_ids::EEUnitCategory::kUnitCategoryNaval
                    | crate::unit_ids::EEUnitCategory::kUnitCategoryNavalCitizen
            ) && crate::units::cls_answers::can_move_on_terrain(
                row,
                stats.map(|s| &s.fields),
                TerrainType::DEEP_WATER,
            ) =>
        {
            let regions = world.map()?.unit_regions_ref()?;
            if regions.size() <= 0 {
                return None;
            }
            let owner = world.player(unit.rts.player?)?;
            let epoch = owner.objects.technologies.map_or(0, |tree| world.tech().tree_fields(tree).current_epoch);
            hash.u8(row.domains.bits());
            hash.i32(regions.size());
            hash.u32(regions.count().try_into().ok()?);
            hash.i32(unit.complex.water_state);
            hash.i32(epoch);
            MachineType::WATER
        }
        _ => return None,
    };
    for terrain in (0..TerrainType::COUNT).map(TerrainType::new) {
        hash.u8(u8::from(crate::units::cls_answers::can_move_on_terrain(row, stats.map(|s| &s.fields), terrain)));
    }
    // UnitArchive restores the detour tiles before the search frontier.
    // A standalone restore needs the same list on its existing unit.
    // Leave the fingerprint of an empty list compatible with earlier saves.
    let blocked = &unit.complex.bounded_path_tiles;
    if !blocked.is_empty() {
        hash.u32(blocked.len().try_into().ok()?);
        for tile in blocked {
            hash.i32(tile.x);
            hash.i32(tile.y);
        }
    }
    Some(Walker { key, fingerprint: hash.0, machine })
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

impl RunningState {
    /// Consume the current native WorldPart::PathRunning block. Reject
    /// duplicate history-map keys instead of silently dropping records.
    pub fn read_native(bytes: &mut &[u8]) -> Result<Self> {
        let original = *bytes;
        let mut file = Reader(original);
        let state = Self::read(&mut file).map_err(|_| Error::Failed)?;
        let mut canonical = Bytes(Vec::new());
        state.write(&mut canonical);
        if state.next_request_id < 0 || canonical.0 != original[..original.len() - file.0.len()] {
            return Err(Error::Failed);
        }
        *bytes = file.0;
        Ok(state)
    }

    /// Install native history and the repair clock after the matching
    /// continent graph. Search owners are restored separately.
    pub fn restore_native(self, world: &mut World) -> Result<()> {
        self.validate_native(world)?;
        let manager = world.path_manager.as_mut().unwrap().queues_mut().unwrap();
        manager.loaded_running = Some(self);
        manager.apply_running();
        Ok(())
    }

    pub(crate) fn validate_native(&self, world: &World) -> Result<()> {
        let manager = world.path_manager.as_ref().ok_or(Error::NotFound)?.queues().ok_or(Error::AlreadyExists)?;
        if !supported(manager, false)
            || manager.updating_regions
            || !manager.paths.is_empty()
            || manager.record != PathRecord::default()
            || manager.lcc != 0
            || manager.next_request_id != 0
        {
            return Err(Error::AlreadyExists);
        }
        if self.next_request_id < 0
            || terrain(world).is_none()
            || (self.updating_regions && repair_hash(world).is_none())
        {
            return Err(Error::Failed);
        }
        Ok(())
    }
}

/// Unit archives account for the manager node and machine independently.
/// Check both identities before charging either. The actual frontier stays
/// in the server turn, which restores both references together.
pub(crate) fn pending_walkers(world: &World) -> Result<BTreeMap<SavedUnitId, u32>> {
    let mut walkers = BTreeMap::new();
    let Some(installed) = &world.path_manager else { return Ok(walkers) };
    let manager = installed.queues().ok_or(Error::AlreadyExists)?;
    for &index in &manager.paths {
        let node = manager.nodes.get(index as usize).ok_or(Error::Failed)?;
        let actor = walker(world, node.unit).ok_or(Error::Failed)?;
        let unit = world.units().get(actor.key).ok_or(Error::Failed)?;
        if node.request.is_some()
            || node.graph_machine.is_some()
            || unit.rts.unit_id != node.unit
            || unit.complex.num_path_requests == 0
            || unit.waypoints.is_none()
            || walkers.insert(SavedUnitId::new(node.unit), 2).is_some()
        {
            return Err(Error::Failed);
        }
        PathSearch::checked_route(world, node, world.units().key_of(actor.key), actor.machine).ok_or(Error::Failed)?;
    }
    // A long trip can still have a graph route and a local tile
    // search in flight at once. Each contributes two independent holds.
    let mut graph_units = BTreeSet::new();
    for &index in &manager.auto_paths {
        let node = manager.nodes.get(index as usize).ok_or(Error::Failed)?;
        if node.unit == EE_PATH_NO_UNIT {
            continue;
        }
        let id = SavedUnitId::new(node.unit);
        if !graph_units.insert(id) {
            return Err(Error::Failed);
        }
        checked_graph(world, node)?;
        *walkers.entry(id).or_default() += 2;
    }
    Ok(walkers)
}

fn checked_graph(world: &World, node: &Node) -> Result<SavedGraph> {
    let actor = walker(world, node.unit).ok_or(Error::Failed)?;
    let unit = world.units().get(actor.key).ok_or(Error::Failed)?;
    if node.request.is_some()
        || node.path_machine.is_some()
        || node.unnamed.is_some()
        || unit.rts.unit_id != node.unit
        || unit.complex.num_path_requests == 0
        || unit.waypoints.is_none()
    {
        return Err(Error::Failed);
    }
    let saved = SavedGraph::capture(world, node, &mut None).ok_or(Error::Failed)?;
    if saved.unit as u32 != node.unit || saved.g.goal[14] != saved.unit {
        return Err(Error::Failed);
    }
    Ok(saved)
}

/// Save all pending searches and completed surface waypoints. Reject graph
/// requests here. Their owners belong in the combined storm checkpoint.
pub fn checkpoint(world: &World) -> Result<Vec<u8>> {
    capture(world, false, None)?.ok_or(Error::Failed)
}

pub(crate) fn capture(
    world: &World,
    graphs: bool,
    pending: Option<&BTreeSet<crate::ids::SavedUnitId>>,
) -> Result<Option<Vec<u8>>> {
    let installed = world.path_manager.as_ref().ok_or(Error::NotFound)?;
    let m = installed.queues().ok_or(Error::AlreadyExists)?;
    if !supported(m, graphs || pending.is_some()) {
        return Err(Error::Failed);
    }
    let mut unit_graphs = Vec::new();
    for (position, &index) in m.auto_paths.iter().enumerate() {
        let node = m.nodes.get(index as usize).ok_or(Error::Failed)?;
        if node.unit == EE_PATH_NO_UNIT && graphs {
            continue;
        }
        if !pending.is_some_and(|ids| ids.contains(&SavedUnitId::new(node.unit))) {
            return Err(Error::Failed);
        }
        let saved = checked_graph(world, node)?;
        let handle = pm_host::resolve(world, node.unit).ok_or(Error::Failed)?;
        GraphSearch::restore_route(world, &saved, handle).ok_or(Error::Failed)?;
        unit_graphs.push((position, saved));
    }
    let mut roster = BTreeMap::new();
    for (key, unit) in world.units().iter() {
        // A complete unit archive already owns delivered waypoints and the
        // lifetime request counter. Only queued searches need a second
        // binding to a land or sea machine. Other turn formats still need
        // every delivered route here, including those with no live search.
        let active = match pending {
            Some(ids) => ids.contains(&crate::ids::SavedUnitId::new(unit.rts.unit_id)),
            None => unit.complex.num_path_requests != 0 || unit.waypoints.as_ref().is_some_and(|v| !v.is_empty()),
        };
        if active {
            let id = unit.rts.unit_id;
            let walker = walker(world, id).ok_or(Error::Failed)?;
            if walker.key != key || roster.insert(id, walker).is_some() {
                return Err(Error::Failed);
            }
        }
    }
    if graphs && !m.updating_regions && roster.is_empty() && m.paths.is_empty() && m.record == PathRecord::default() {
        return Ok(None);
    }
    // LR03 stores the complete native manager record, including the
    // allocator cursor. Keep legacy layouts for ordinary idle counters.
    if m.next_request_id < 0 {
        return Err(Error::Failed);
    }
    let full = !unit_graphs.is_empty() || m.lcc != 0 || m.next_request_id != 0;
    // LR04 appends the native graph records with their original slots
    // among weather and group requests. Keep older bytes for tile routes.
    let magic = if !unit_graphs.is_empty() {
        b"LR04"
    } else if full {
        b"LR03"
    } else if m.updating_regions {
        b"LR02"
    } else {
        b"LR01"
    };
    let mut bytes = Bytes(magic.to_vec());
    bytes.0.extend(terrain(world).ok_or(Error::Failed)?.to_le_bytes());
    if full {
        m.save_running(&mut bytes);
    } else if m.updating_regions {
        bytes.put(Item::U32(m.next_region_time));
    }
    if m.updating_regions {
        bytes.0.extend(repair_hash(world).ok_or(Error::Failed)?.to_le_bytes());
    }
    if !full {
        for word in m.record.save_words() {
            bytes.put(Item::U32(word));
        }
    }
    bytes.put(Item::U32(roster.len() as u32));
    for (&id, walker) in &roster {
        let u = world.units().get(walker.key).ok_or(Error::NotFound)?;
        let list = u.waypoints.as_deref().ok_or(Error::Failed)?;
        bytes.put(Item::U32(id));
        bytes.0.extend(walker.fingerprint.to_le_bytes());
        bytes.put(Item::I32(u.complex.num_path_requests));
        bytes.put(Item::Bool(u.complex.is_path_done));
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
        if node.request.is_some() || node.graph_machine.is_some() || !seen.insert(node.unit) {
            return Err(Error::Failed);
        }
        let walker = roster.get(&node.unit).ok_or(Error::Failed)?;
        let unit = world.units().key_of(walker.key).ok_or(Error::Failed)?;
        let saved = PathSearch::checked_route(world, node, Some(unit), walker.machine)
            .and_then(|search| search.save_route(node))
            .ok_or(Error::Failed)?;
        saved.write(&mut bytes);
        bytes.put(Item::I32(node.l34));
    }
    if !unit_graphs.is_empty() {
        let cm = installed.terrain.as_deref().ok_or(Error::Failed)?;
        bytes.put(Item::U32(crate::astar::cm_io::regions_digest_in(world, cm)));
        bytes.put(Item::U32(unit_graphs.len().try_into().map_err(|_| Error::Failed)?));
        for (position, saved) in unit_graphs {
            bytes.put(Item::U32(position.try_into().map_err(|_| Error::Failed)?));
            saved.write(&mut bytes);
        }
    }
    bytes.0.extend(fnv(FNV_BASIS, &bytes.0).to_le_bytes());
    Ok(Some(bytes.0))
}

struct Route {
    walker: Walker,
    count: i32,
    done: bool,
    points: Box<EeUnitsWaypoints>,
}

pub(crate) struct Prepared {
    running: RunningState,
    routes: BTreeMap<u32, Route>,
    searches: Vec<(Node, PathSearch)>,
    graphs: Vec<(usize, Node, GraphSearch)>,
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
        let saved = Self::decode(world, m, &mut Reader(data)).map_err(|_| Error::Failed)?;
        if graphs {
            saved.check_positions(m.auto_paths.len())?;
        }
        Ok(saved)
    }

    fn decode(world: &World, manager: &PathManager, file: &mut Reader<'_>) -> std::result::Result<Self, i32> {
        let version = file.take::<4>()?;
        if Some(u64::from_le_bytes(file.take()?)) != terrain(world) {
            return Err(-1);
        }
        let running = if matches!(&version, b"LR03" | b"LR04") {
            let state = RunningState::read_native(&mut file.0).map_err(|_| -1)?;
            // Graph requests may just have been reissued. Never rewind
            // past their allocated IDs when publishing the saved cursor.
            if state.next_request_id < manager.next_request_id
                || (state.updating_regions && Some(u64::from_le_bytes(file.take()?)) != repair_hash(world))
            {
                return Err(-1);
            }
            state
        } else {
            let mut state =
                RunningState { lcc: manager.lcc, next_request_id: manager.next_request_id, ..Default::default() };
            match &version {
                b"LR01" => {}
                b"LR02" => {
                    state.updating_regions = true;
                    state.next_region_time = file.u32()?;
                    if Some(u64::from_le_bytes(file.take()?)) != repair_hash(world) {
                        return Err(-1);
                    }
                }
                _ => return Err(-1),
            }
            state.record = PathRecord::load_words(|| file.u32().ok()).ok_or(-1)?;
            state
        };
        let mut routes = BTreeMap::new();
        for _ in 0..file.u32()? {
            let id = file.u32()?;
            let hash = u64::from_le_bytes(file.take()?);
            let walker = walker(world, id).ok_or(-1)?;
            if hash != walker.fingerprint || routes.contains_key(&id) {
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
            routes.insert(id, Route { walker, count, done, points });
        }
        let mut searches = Vec::new();
        let mut seen = BTreeSet::new();
        for _ in 0..file.u32()? {
            let saved = SavedSearch::read(file)?;
            if !seen.insert(saved.unit) {
                return Err(-1);
            }
            let route = routes.get(&saved.unit).ok_or(-1)?;
            let unit = world.units().key_of(route.walker.key).ok_or(-1)?;
            let machine = PathSearch::restore_route(world, &saved, Some(unit), route.walker.machine).ok_or(-1)?;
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
        let mut graphs = Vec::new();
        if &version == b"LR04" {
            let cm = world.path_manager.as_ref().and_then(|m| m.terrain.as_deref()).ok_or(-1)?;
            if file.u32()? != crate::astar::cm_io::regions_digest_in(world, cm) {
                return Err(-1);
            }
            let count = file.u32()? as usize;
            if count == 0 || count > routes.len() {
                return Err(-1);
            }
            let mut graph_units = BTreeSet::new();
            let mut last = None;
            for _ in 0..count {
                let position = file.u32()? as usize;
                let saved = SavedGraph::read(file)?;
                let unit = saved.unit as u32;
                if last.is_some_and(|last| position <= last) || !graph_units.insert(unit) {
                    return Err(-1);
                }
                last = Some(position);
                let route = routes.get(&unit).ok_or(-1)?;
                let handle = world.units().key_of(route.walker.key).ok_or(-1)?;
                if route.count == 0 {
                    return Err(-1);
                }
                let search = GraphSearch::restore_route(world, &saved, handle).ok_or(-1)?;
                let mut node = Node { unit, ..Default::default() };
                saved.restore_fields(&mut node);
                graphs.push((position, node, search));
            }
        }
        if !file.0.is_empty() {
            return Err(-1);
        }
        Ok(Self { running, routes, searches, graphs })
    }

    /// Only requests from other owners are reissued by the storm and
    /// group loaders. Restore graph nodes between them in queue order.
    pub(crate) fn check_positions(&self, requests: usize) -> Result<()> {
        if self.graphs.iter().enumerate().any(|(i, (position, _, _))| *position > requests + i) {
            return Err(Error::Failed);
        }
        Ok(())
    }

    pub(crate) fn install(self, world: &mut World) {
        let mut graphs = Vec::new();
        for (position, mut node, machine) in self.graphs {
            node.graph_machine = Some(machine.install_route(world));
            graphs.push((position, node));
        }
        let (units, searches, installed) = world.land_restore_parts();
        let m = installed.queues_mut().unwrap();
        m.loaded_running = Some(self.running);
        m.apply_running();
        for (position, node) in graphs {
            let key = self.routes[&node.unit].walker.key;
            units.add_holder(key);
            units.add_holder(key);
            m.auto_paths.insert(position, m.nodes.len() as u32);
            m.nodes.push(node);
        }
        for (mut node, machine) in self.searches {
            let key = self.routes[&node.unit].walker.key;
            // Both the queue node and its machine own the walker.
            units.add_holder(key);
            units.add_holder(key);
            node.path_machine = Some(searches.insert(machine));
            m.paths.push_back(m.nodes.len() as u32);
            m.nodes.push(node);
        }
        for route in self.routes.into_values() {
            let u = world.units_mut().get_mut(route.walker.key).unwrap();
            u.complex.num_path_requests = route.count;
            u.complex.is_path_done = route.done;
            u.waypoints = Some(route.points);
        }
    }
}

/// Restore to an idle standalone manager. Nothing changes on rejection.
pub fn restore(world: &mut World, bytes: &[u8]) -> Result<()> {
    let queue = Prepared::read(world, bytes, false)?;
    queue.check_positions(0)?;
    queue.install(world);
    Ok(())
}
