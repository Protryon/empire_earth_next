//! Standalone checkpoint layout: enabled byte, legacy manager chunk, then
//! each effect's footprint in manager order. Only unfinished searches or
//! external request owners add a continuation block. Optional prefixes
//! preserve the effect sequence (SH01) and land queue (SL01).
#[path = "checkpoint_requests.rs"]
mod requests;
use super::archive::{load_footprint, save_footprint, StormRecord, WeatherArchive};
use super::{StormSchedule, StormState};
use crate::astar::{pm, request, world_view::search_terrain};
use crate::ids::{EnvironmentHandle, PathRequestId};
#[cfg(not(test))]
use crate::units::tick_driver::offline::GroupRoutes;
use crate::world::game_hooks::WorldStore;
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer, Result};
use requests::External;

enum RequestOwners {
    Storms,
    External,
    #[cfg(not(test))]
    Groups(GroupRoutes),
}

impl RequestOwners {
    fn needs_world(&self) -> bool {
        !matches!(self, Self::Storms | Self::External)
    }
}

use std::collections::{BTreeMap, BTreeSet};

impl StormSchedule {
    fn validate(&self, world: &crate::World, records: &[StormRecord]) -> Result<()> {
        if self.max_storms < 0 || ![self.wind, self.target, self.rate].into_iter().all(f32::is_finite) {
            return Err(Error::Failed);
        }
        let map = world.map().ok_or(Error::Failed)?;
        if world.standalone_speed().is_none() || search_terrain(world).is_none() {
            return Err(Error::Failed);
        }
        let mut ids = BTreeSet::new();
        let on_map = |&[x, y]: &[i32; 2]| map.tile(i64::from(x), i64::from(y)).is_some();
        for record in records {
            let s = &record.state;
            let f = s.fields;
            let bounds = s.area.bounds();
            if record.effect == 0
                || !ids.insert(record.effect)
                || f.kind.is_none()
                || !(1..=8).contains(&f.state)
                || ![f.intensity, f.target_intensity, f.step].into_iter().all(f32::is_finite)
                || bounds.left < 0
                || bounds.top < 0
                || bounds.right > map.rts.size
                || bounds.bottom > map.rts.size
                || bounds.left > bounds.right
                || bounds.top > bounds.bottom
                || ![s.route.start, s.route.goal, s.center].iter().all(on_map)
                || !s.path.iter().chain(&s.tiles).all(on_map)
                || u32::try_from(s.path.len()).is_err()
                || u32::try_from(s.tiles.len()).is_err()
            {
                return Err(Error::Failed);
            }
        }
        Ok(())
    }

    /// Save between ticks after the path phase. The caller checkpoints
    /// map inputs, RNG, clock and queued commands separately.
    pub fn checkpoint(&self, store: &WorldStore, manager: EnvironmentHandle) -> Result<Vec<u8>> {
        self.checkpoint_with_requests(store, manager, &[])
    }

    /// Include every independently owned graph request as (stable key, live
    /// handle), including completed results the caller has yet to consume.
    /// Unit, tile, and dynamic planner searches cannot use this archive.
    pub fn checkpoint_with_requests(
        &self,
        store: &WorldStore,
        manager: EnvironmentHandle,
        requests: &[(u32, PathRequestId)],
    ) -> Result<Vec<u8>> {
        self.save_routes(store, manager, requests, false)
    }

    /// Include the land queue and completed waypoint deques. Graph-only
    /// sessions keep the original manager and SP01/SP02 bytes unchanged.
    pub fn checkpoint_with_routes(
        &self,
        store: &WorldStore,
        manager: EnvironmentHandle,
        requests: &[(u32, PathRequestId)],
    ) -> Result<Vec<u8>> {
        self.save_routes(store, manager, requests, true)
    }

    fn save_routes(
        &self,
        store: &WorldStore,
        manager: EnvironmentHandle,
        requests: &[(u32, PathRequestId)],
        include_land: bool,
    ) -> Result<Vec<u8>> {
        store.inspect(|world| {
            self.save_routes_in(
                world,
                manager,
                requests,
                include_land,
                None,
                Some(world.shared.effect_handles.last_reserved()),
            )
        })
    }

    pub(crate) fn save_routes_in(
        &self,
        world: &crate::World,
        manager: EnvironmentHandle,
        requests: &[(u32, PathRequestId)],
        include_land: bool,
        pending: Option<&BTreeSet<crate::ids::SavedUnitId>>,
        sequence: Option<u32>,
    ) -> Result<Vec<u8>> {
        let (enabled, records) = world.storms.checkpoint_storms(manager).ok_or(Error::Failed)?;
        self.validate(world, &records)?;
        let land = if include_land { pm::land::capture(world, true, pending)? } else { None };
        let pending = Continuation::capture(world, &records, requests, land.is_some())?;

        let mut file = MemoryBuffer::new(2048, true, 1);
        // The original layout identifies the last allocation while that storm
        // is still active. A full turn stores the sequence with projectiles.
        let active = records.iter().map(|record| record.effect).max().unwrap_or(0);
        if let Some(last) = sequence.filter(|&last| last > active) {
            file.write_value(b"SH01")?;
            file.write_u32(last)?;
        }
        if let Some(bytes) = land {
            file.write_value(b"SL01")?;
            file.write_u32(u32::try_from(bytes.len()).map_err(|_| Error::Failed)?)?;
            file.write_value(&bytes)?;
        }
        file.write_bool(enabled)?;
        file.write_u32(u32::try_from(records.len()).map_err(|_| Error::Failed)?)?;
        for record in &records {
            record.write(&mut file)?;
        }
        WeatherArchive { schedule: *self, ..Default::default() }.write(&mut file)?;
        for record in records {
            let state = record.state;
            save_footprint(&mut file, &state.tiles, state.center).map_err(|_| Error::Failed)?;
        }
        if let Some(pending) = pending {
            pending.write(&mut file)?;
        }
        Ok(file.contents().to_vec())
    }

    /// Restore into a fresh session with the same terrain and standalone
    /// clock installed. The storm limit is a map setting outside the archive.
    /// Only a complete, validated list can become active.
    pub fn restore_checkpoint(
        store: &WorldStore,
        manager: EnvironmentHandle,
        max_storms: i32,
        bytes: &[u8],
        sim_world: &mut crate::World,
    ) -> Result<Self> {
        Self::restore(store, manager, max_storms, bytes, RequestOwners::Storms, sim_world).map(|(schedule, _)| schedule)
    }

    /// Restore the shared graph queue and return one owned request handle
    /// per stable key. Consume with [request::take_completed] or cancel with
    /// [request::cancel_and_release].
    pub fn restore_checkpoint_with_requests(
        store: &WorldStore,
        manager: EnvironmentHandle,
        max_storms: i32,
        bytes: &[u8],
        sim_world: &mut crate::World,
    ) -> Result<(Self, BTreeMap<u32, PathRequestId>)> {
        Self::restore(store, manager, max_storms, bytes, RequestOwners::External, sim_world)
    }

    fn read_manager(max_storms: i32, file: &mut MemoryBuffer, limit: usize) -> Result<(Self, Vec<StormRecord>)> {
        let mut records = Vec::new();
        for _ in 0..file.read_u32()? {
            let mut record = StormRecord { state: StormState::default(), effect: 0 };
            record.read(file, limit)?;
            records.push(record);
        }
        let mut archive = WeatherArchive::default();
        archive.schedule.max_storms = max_storms;
        archive.read(file)?;
        Ok((archive.schedule, records))
    }

    /// Load the native chunk 12 and its matching effect footprints. The
    /// enabled setting and cap come from session setup. A route in flight
    /// becomes a deferred request as on game load. No graphics are needed.
    pub fn restore_native(
        store: &WorldStore,
        manager: EnvironmentHandle,
        enabled: bool,
        max_storms: i32,
        bytes: &[u8],
        footprints: &[super::archive::NativeFootprint<'_>],
        sim_world: &mut crate::World,
    ) -> Result<Self> {
        let pending = Self::read_native(manager, enabled, max_storms, bytes, footprints)?;
        // This API accepts a list scoped to one manager. Only a complete
        // native effect chunk can contain unrelated scenario visuals.
        if footprints.len() != pending.records.len() {
            return Err(Error::Failed);
        }
        let schedule = pending.weather.schedule;
        restore_routes(store, Some(pending.weather), pending.records, None, None, RequestOwners::Storms, sim_world)?;
        Ok(schedule)
    }

    pub(crate) fn read_native(
        manager: EnvironmentHandle,
        enabled: bool,
        max_storms: i32,
        bytes: &[u8],
        footprints: &[super::archive::NativeFootprint<'_>],
    ) -> Result<NativeWeather> {
        let mut file = MemoryBuffer::over(bytes.into(), 2048, true);
        let (schedule, mut records) = Self::read_manager(max_storms, &mut file, bytes.len() / 8)?;
        if file.position() as usize != bytes.len() {
            return Err(Error::Failed);
        }
        // A scenario can create visual rain and snow outside the manager.
        // Only effects referenced by a saved storm become climate state.
        let mut by_id: BTreeMap<_, _> = footprints.iter().map(|p| (p.effect, p)).collect();
        if by_id.len() != footprints.len() {
            return Err(Error::Failed);
        }
        let mut last = 0;
        for record in &mut records {
            let footprint = by_id.remove(&record.effect).ok_or(Error::Failed)?;
            record.state.restore(footprint.center, footprint.tiles);
            last = last.max(record.effect);
        }
        Ok(NativeWeather { weather: WeatherRestore { schedule, manager, enabled, last }, records })
    }

    fn restore(
        store: &WorldStore,
        manager: EnvironmentHandle,
        max_storms: i32,
        bytes: &[u8],
        owners: RequestOwners,
        sim_world: &mut crate::World,
    ) -> Result<(Self, BTreeMap<u32, PathRequestId>)> {
        let (sequence, bytes) = if let Some(data) = bytes.strip_prefix(b"SH01") {
            let (last, data) = data.split_first_chunk::<4>().ok_or(Error::Failed)?;
            (Some(u32::from_le_bytes(*last)), data)
        } else {
            (None, bytes)
        };
        let (land, bytes) = if let Some(data) = bytes.strip_prefix(b"SL01") {
            let (length, data) = data.split_first_chunk::<4>().ok_or(Error::Failed)?;
            let (land, archive) = data.split_at_checked(u32::from_le_bytes(*length) as usize).ok_or(Error::Failed)?;
            (Some(land), archive)
        } else {
            (None, bytes)
        };
        let mut file = MemoryBuffer::over(bytes.into(), 2048, true);
        let enabled = match file.read_u8()? {
            0 => false,
            1 => true,
            _ => return Err(Error::Failed),
        };
        let (schedule, mut records) = Self::read_manager(max_storms, &mut file, bytes.len() / 8)?;
        let active = records.iter().map(|record| record.effect).max().unwrap_or(0);
        if sequence.is_some_and(|last| last <= active) {
            return Err(Error::Failed);
        }
        let last = sequence.unwrap_or(active);
        for record in &mut records {
            let state = &mut record.state;
            let [x, y] = &mut state.center;
            load_footprint(&mut file, &mut state.tiles, x, y).map_err(|_| Error::Failed)?;
        }
        let continuation = if file.position() as usize == bytes.len() {
            None
        } else {
            let block = Continuation::read(&mut file, !matches!(owners, RequestOwners::Storms))?;
            if file.position() as usize != bytes.len() {
                return Err(Error::Failed);
            }
            Some(block)
        };
        let weather = WeatherRestore { schedule, manager, enabled, last };
        let restored = restore_routes(store, Some(weather), records, continuation, land, owners, sim_world)?;
        Ok((schedule, restored))
    }
}

struct WeatherRestore {
    schedule: StormSchedule,
    manager: EnvironmentHandle,
    enabled: bool,
    last: u32,
}

impl WeatherRestore {
    fn publish(&self, world: &mut crate::World, records: &mut Vec<StormRecord>) -> Result<()> {
        world
            .storms
            .install_checkpoint(
                self.manager,
                self.enabled,
                std::mem::take(records),
                &world.shared.effect_handles,
                self.last,
            )
            .map_err(|rejected| {
                *records = rejected;
                Error::AlreadyExists
            })
    }
}

pub(crate) struct NativeWeather {
    weather: WeatherRestore,
    records: Vec<StormRecord>,
}

#[cfg(not(test))]
impl NativeWeather {
    /// StormState::restore defers every in-flight search until the next
    /// sweep. No path or randomness is consumed while installing a save.
    pub(crate) fn install(mut self, world: &mut crate::World) -> Result<StormSchedule> {
        self.weather.schedule.validate(world, &self.records)?;
        self.weather.publish(world, &mut self.records)?;
        Ok(self.weather.schedule)
    }
}

/// All graph requests share the same queue, including in a match without
/// a weather manager. Validate the land queue before issuing graph searches,
/// then resolve its unit links again after any reentrant path work.
fn restore_routes(
    store: &WorldStore,
    weather: Option<WeatherRestore>,
    mut records: Vec<StormRecord>,
    continuation: Option<Continuation>,
    land: Option<&[u8]>,
    owners: RequestOwners,
    sim_world: &mut crate::World,
) -> Result<BTreeMap<u32, PathRequestId>> {
    let mut restored = BTreeMap::new();
    let needs_world = owners.needs_world();
    #[cfg(not(test))]
    let mut owners = Some(owners);
    let mut phase = Routes::Validate(continuation);
    let result = loop {
        let step = (|world: &mut crate::World| -> Result<_> {
            if let Routes::Validate(block) = phase {
                if let Some(weather) = &weather {
                    weather.schedule.validate(world, &records)?;
                }
                let searches = validate_queue(world, block)?;
                #[cfg(not(test))]
                if let Some(RequestOwners::Groups(groups)) = &owners {
                    let keys = searches
                        .iter()
                        .filter_map(|search| match search {
                            Search::External(route) => Some(route.key),
                            Search::Weather { .. } => None,
                        })
                        .collect();
                    if !groups.accepts(world, &keys) {
                        return Err(Error::Failed);
                    }
                }
                if !searches.is_empty() || records.iter().any(|r| r.state.fields.state == 2) {
                    // Reject invalid land data before graph requests consume
                    // IDs or emit captures. Those requests can reenter.
                    if let Some(bytes) = land {
                        let queued = searches
                            .iter()
                            .filter(|search| match search {
                                Search::Weather { .. } => true,
                                Search::External(route) => route.pending(),
                            })
                            .count();
                        pm::land::Prepared::read(world, bytes, false)?.check_positions(queued)?;
                    }
                    return Ok(Some(searches));
                }
            }
            // Resolve stable unit IDs in the same borrow as publication.
            // Only a graph reissue requires a fresh borrow and a second read.
            let queue = land.map(|bytes| pm::land::Prepared::read(world, bytes, true)).transpose()?;
            if let Some(weather) = &weather {
                weather.publish(world, &mut records)?;
            }
            if let Some(queue) = queue {
                queue.install(world);
            }
            // No consumer can see a restored queue before its request
            // owners have been attached to the same world.
            #[cfg(not(test))]
            if let Some(RequestOwners::Groups(groups)) = owners.take() {
                groups.install(world, &restored).map_err(|_| Error::Failed)?;
                restored.clear();
            }
            Ok(None)
        })(sim_world);
        match step {
            Err(error) => break Err(error),
            Ok(None) => break Ok(()),
            Ok(Some(searches)) => {
                if let Err(error) = rebuild_routes(store, &mut records, searches, &mut restored, sim_world) {
                    break Err(error);
                }
                if weather.is_none() && land.is_none() && !needs_world {
                    break Ok(());
                }
                phase = Routes::Publish;
            }
        }
    };
    if let Err(error) = result {
        cancel(store, records, restored, sim_world);
        return Err(error);
    }
    Ok(restored)
}

enum Routes {
    Validate(Option<Continuation>),
    Publish,
}

fn validate_queue(world: &crate::World, continuation: Option<Continuation>) -> Result<Vec<Search>> {
    let searches = if let Some(block) = continuation {
        if route_inputs(world, &block.searches) != Some(block.terrain) {
            return Err(Error::Failed);
        }
        block.searches
    } else {
        Vec::new()
    };
    if !world
        .path_manager
        .as_ref()
        .and_then(|pm| pm.checkpoint_graphs(world, &[], false))
        .is_some_and(|queue| queue.is_empty())
    {
        return Err(Error::AlreadyExists);
    }
    for search in &searches {
        if let Search::External(route) = search {
            route.validate(world)?;
        }
    }

    Ok(searches)
}

fn cancel(
    store: &WorldStore,
    records: Vec<StormRecord>,
    restored: BTreeMap<u32, PathRequestId>,
    sim_world: &mut crate::World,
) {
    for mut record in records {
        record.state.cancel(store, sim_world);
    }
    for handle in restored.into_values() {
        request::cancel_and_release(store, handle, sim_world);
    }
}

enum Search {
    Weather { effect: u32, passes: i32 },
    External(External),
}

fn route_inputs(world: &crate::World, searches: &[Search]) -> Option<u64> {
    let plain_path = searches.iter().any(|search| matches!(search, Search::External(route) if route.pending()));
    super::terrain::routing_hash(world, plain_path)
}

struct Continuation {
    terrain: u64,
    searches: Vec<Search>,
}
impl Continuation {
    const STORMS: u32 = u32::from_le_bytes(*b"SP01");
    const MIXED: u32 = u32::from_le_bytes(*b"SP02");

    fn capture(
        world: &crate::World,
        records: &[StormRecord],
        requests: &[(u32, PathRequestId)],
        land_saved: bool,
    ) -> Result<Option<Self>> {
        let mut weather = BTreeMap::new();
        for record in records {
            let state = &record.state;
            let Some(id) = state.request else { continue };
            let search = request::get_in(world, id).ok_or(Error::Failed)?;
            if !search.r.done
                && (state.fields.state != 2
                    || state.route.start != search.r.from
                    || state.route.goal != search.r.to
                    || weather.insert(id, record.effect).is_some())
            {
                return Err(Error::Failed);
            }
        }
        let mut keys = BTreeSet::new();
        let mut external = BTreeMap::new();
        for &(key, handle) in requests {
            if !keys.insert(key)
                || external.insert(handle, key).is_some()
                || records.iter().any(|r| r.state.request == Some(handle))
            {
                return Err(Error::Failed);
            }
        }
        let queue = world
            .path_manager
            .as_ref()
            .and_then(|pm| pm.checkpoint_graphs(world, requests, land_saved))
            .ok_or(Error::Failed)?;
        let mut searches = Vec::new();
        for node in queue {
            let handle = node.request.ok_or(Error::Failed)?;
            if let Some(effect) = weather.remove(&handle) {
                searches.push(Search::Weather { effect, passes: node.passes });
            } else {
                let key = external.remove(&handle).ok_or(Error::Failed)?;
                let source = request::get_in(world, handle).ok_or(Error::Failed)?;
                searches.push(Search::External(External::capture(key, source, Some(&node), world)?));
            }
        }
        if !weather.is_empty() {
            return Err(Error::Failed);
        }
        let mut completed = external.into_iter().collect::<Vec<_>>();
        completed.sort_by_key(|&(_, key)| key);
        for (handle, key) in completed {
            let source = request::get_in(world, handle).ok_or(Error::Failed)?;
            searches.push(Search::External(External::capture(key, source, None, world)?));
        }
        if searches.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self { terrain: route_inputs(world, &searches).ok_or(Error::Failed)?, searches }))
    }

    fn write(self, file: &mut MemoryBuffer) -> Result<()> {
        let mixed = self.searches.iter().any(|s| matches!(s, Search::External(_)));
        file.write_u32(if mixed { Self::MIXED } else { Self::STORMS })?;
        file.write_value(&self.terrain.to_le_bytes())?;
        file.write_u32(u32::try_from(self.searches.len()).map_err(|_| Error::Failed)?)?;
        for search in self.searches {
            if mixed {
                file.write_bool(matches!(search, Search::External(_)))?;
            }
            match search {
                Search::Weather { effect, passes } => {
                    file.write_u32(effect)?;
                    file.write_i32(passes)?;
                }
                Search::External(route) => route.write(file)?,
            }
        }
        Ok(())
    }

    fn read(file: &mut MemoryBuffer, external: bool) -> Result<Self> {
        let mixed = match file.read_u32()? {
            Self::MIXED if external => true,
            Self::STORMS => false,
            _ => return Err(Error::Failed),
        };
        let mut bytes = [0; 8];
        file.read_value(&mut bytes)?;
        let mut searches = Vec::new();
        let mut keys = BTreeSet::new();
        for _ in 0..file.read_u32()? {
            match if mixed { file.read_u8()? } else { 0 } {
                0 => {
                    let effect = file.read_u32()?;
                    let passes = file.read_i32()?;
                    if !(1..=500).contains(&passes) {
                        return Err(Error::Failed);
                    }
                    searches.push(Search::Weather { effect, passes });
                }
                1 => {
                    let route = External::read(file)?;
                    if !keys.insert(route.key) {
                        return Err(Error::Failed);
                    }
                    searches.push(Search::External(route));
                }
                _ => return Err(Error::Failed),
            }
        }
        if searches.is_empty() || (mixed && keys.is_empty()) {
            return Err(Error::Failed);
        }
        Ok(Self { terrain: u64::from_le_bytes(bytes), searches })
    }
}

fn issue_weather(
    store: &WorldStore,
    state: &mut StormState,
    passes: Option<i32>,
    sim_world: &mut crate::World,
) -> Result<()> {
    state.request = state.route.request(store, state.fields.kind.into(), sim_world);
    match state.request {
        Some(request) if pm::replay_graph(store, request, passes, sim_world) => Ok(()),
        _ => Err(Error::Failed),
    }
}

fn rebuild_routes(
    store: &WorldStore,
    records: &mut [StormRecord],
    searches: Vec<Search>,
    restored: &mut BTreeMap<u32, PathRequestId>,
    sim_world: &mut crate::World,
) -> Result<()> {
    // Only state 2 has issued a route. State 8 waits until the next sweep.
    let mut issued: BTreeMap<_, _> = records
        .iter()
        .enumerate()
        .filter(|(_, r)| r.state.fields.state == 2)
        .map(|(index, r)| (r.effect, index))
        .collect();
    let mut pending = BTreeMap::new();
    for search in &searches {
        if let Search::Weather { effect, .. } = search {
            pending.insert(*effect, issued.remove(effect).ok_or(Error::Failed)?);
        }
    }
    // Recreate unconsumed results before spending any new queue budget.
    let mut complete = issued.into_values().collect::<Vec<_>>();
    complete.sort();
    for index in complete {
        issue_weather(store, &mut records[index].state, None, sim_world)?;
    }
    for search in searches {
        match search {
            Search::Weather { effect, passes } => {
                issue_weather(store, &mut records[pending[&effect]].state, Some(passes), sim_world)?
            }
            Search::External(route) => {
                restored.insert(route.key, route.issue(store, sim_world)?);
            }
        }
    }
    Ok(())
}

// A match without weather still has the same shared graph and tile queues.
// Reuse their continuation format without creating a dummy storm manager.
#[cfg(not(test))]
impl StormSchedule {
    pub(crate) fn save_group_queue(
        world: &crate::World,
        requests: &[(u32, PathRequestId)],
        land: bool,
    ) -> Result<Vec<u8>> {
        let queue = Continuation::capture(world, &[], requests, land)?.ok_or(Error::Failed)?;
        let mut file = MemoryBuffer::new(256, true, 1);
        queue.write(&mut file)?;
        Ok(file.contents().to_vec())
    }

    pub(crate) fn restore_with_groups(
        store: &WorldStore,
        manager: EnvironmentHandle,
        limit: i32,
        bytes: &[u8],
        groups: GroupRoutes,
        sim_world: &mut crate::World,
    ) -> Result<Self> {
        Self::restore(store, manager, limit, bytes, RequestOwners::Groups(groups), sim_world)
            .map(|(schedule, _)| schedule)
    }

    pub(crate) fn restore_group_queue(
        store: &WorldStore,
        bytes: &[u8],
        land: &[u8],
        groups: GroupRoutes,
        sim_world: &mut crate::World,
    ) -> Result<()> {
        let mut file = MemoryBuffer::over(bytes.into(), 256, true);
        let block = Continuation::read(&mut file, true)?;
        if file.position() as usize != bytes.len() {
            return Err(Error::Failed);
        }
        restore_routes(
            store,
            None,
            Vec::new(),
            Some(block),
            (!land.is_empty()).then_some(land),
            RequestOwners::Groups(groups),
            sim_world,
        )
        .map(|_| ())
    }
}

#[test]
fn native_manager_matches_its_snow_without_admitting_scenario_rain() {
    use crate::app::storm::{
        archive::{save_storms, NativeFootprint},
        new_fields, StormKind,
    };
    let mut file = MemoryBuffer::new(256, true, 1);
    let mut state = StormState { fields: new_fields(StormKind::Snow), ..Default::default() };
    state.fields.state = 2;
    save_storms(&mut file, std::iter::once(StormRecord { effect: 23, state })).unwrap();
    crate::records::EeEnvironmentFields::default().save_weather_fields(&mut file).unwrap();
    let footprints = [
        NativeFootprint { effect: 12, center: [0, 3], tiles: &[[0, 3]] },
        NativeFootprint { effect: 23, center: [6, 7], tiles: &[[6, 7], [6, 8]] },
    ];
    let read = |geometry: &[NativeFootprint<'_>]| {
        StormSchedule::read_native(crate::world::environment::weather_key(1), true, 7, file.contents(), geometry)
    };
    assert!(read(&footprints[..1]).is_err());
    let pending = read(&footprints).unwrap();
    assert_eq!(pending.weather.schedule.max_storms, 7);
    assert_eq!(pending.records.len(), 1);
    let storm = &pending.records[0];
    assert_eq!(storm.effect, 23);
    assert_eq!((storm.state.fields.kind, storm.state.fields.state), (Some(StormKind::Snow), 8));
    assert_eq!(storm.state.center, footprints[1].center);
    assert_eq!(storm.state.tiles, footprints[1].tiles);
}
