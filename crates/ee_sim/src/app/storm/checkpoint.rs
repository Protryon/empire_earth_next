//! Standalone checkpoint layout: enabled byte, legacy manager chunk, then
//! each effect's footprint in manager order. Only an unfinished search
//! adds a continuation block. Requests and graphics are local.
use super::archive::{load_footprint, save_footprint, StormRecord};
use super::{is_rain, is_snow, StormSchedule, StormState};
use crate::astar::{pm, request, world_view::search_terrain};
use crate::records::EeEnvironmentFields;
use crate::world::game_hooks::WorldStore;
use ee_base::fs::{field_io::FileFieldIo, Error, FsFile, FsWrite, MemoryBuffer, Result};
use std::collections::{BTreeMap, BTreeSet};

impl StormSchedule {
    fn validate(&self, store: &WorldStore, records: &[StormRecord]) -> Result<()> {
        if self.max_storms < 0 || ![self.wind, self.target, self.rate].into_iter().all(f32::is_finite) {
            return Err(Error::Failed);
        }
        store.inspect(|world| {
            let map = world.map().ok_or(Error::Failed)?;
            if world.shared.clock.standalone_speed().is_none() || search_terrain(world).is_none() {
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
                    || !(is_rain(f.mType) || is_snow(f.mType))
                    || !(1..=8).contains(&f.mState)
                    || ![f.mIntensity, f.mTargetIntensity, f.mStep].into_iter().all(f32::is_finite)
                    || bounds.left < 0
                    || bounds.top < 0
                    || bounds.right > map.rts.mSize
                    || bounds.bottom > map.rts.mSize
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
        })
    }

    /// Save between ticks after the path phase. The caller checkpoints
    /// map inputs, RNG, effect numbering, clock and queued commands separately.
    pub fn checkpoint(&self, store: &WorldStore, manager: usize) -> Result<Vec<u8>> {
        let environment = store.shared().environment.clone();
        let (enabled, records) = environment.checkpoint_storms(manager).ok_or(Error::Failed)?;
        self.validate(store, &records)?;
        let pending = store.inspect(|world| Continuation::capture(world, &records))?;
        let mut file = MemoryBuffer::new(2048, true, 1);
        file.write_bool(enabled)?;
        file.write_u32(u32::try_from(records.len()).map_err(|_| Error::Failed)?)?;
        for record in &records {
            record.write(&mut file)?;
        }
        let mut fields = EeEnvironmentFields { environment, mInterval: self.interval, ..Default::default() };
        self.publish(&mut fields);
        fields.save_weather_fields(&mut file)?;
        for record in records {
            let state = record.state;
            if save_footprint(&mut FileFieldIo(&mut file), &state.tiles, state.center) != 0 {
                return Err(Error::Failed);
            }
        }
        if let Some(pending) = pending {
            pending.write(&mut file)?;
        }
        Ok(file.contents().to_vec())
    }

    /// Restore into a fresh session with the same terrain and standalone
    /// clock installed. The storm limit is a map setting outside the archive.
    /// Only a complete, validated list can become active.
    pub fn restore_checkpoint(store: &WorldStore, manager: usize, max_storms: i32, bytes: &[u8]) -> Result<Self> {
        if manager == 0 {
            return Err(Error::Failed);
        }
        let mut file = MemoryBuffer::over(bytes.into(), 2048, true);
        let enabled = match file.read_u8()? {
            0 => false,
            1 => true,
            _ => return Err(Error::Failed),
        };
        let mut records = Vec::new();
        for _ in 0..file.read_u32()? {
            let mut record = StormRecord { state: StormState::default(), effect: 0 };
            record.read(&mut file, bytes.len() / 8)?;
            records.push(record);
        }
        let mut fields = EeEnvironmentFields {
            environment: store.shared().environment.clone(),
            mMaxStorms: max_storms,
            ..Default::default()
        };
        fields.load_weather_fields(&mut file)?;
        for record in &mut records {
            let state = &mut record.state;
            let [x, y] = &mut state.center;
            if load_footprint(&mut FileFieldIo(&mut file), &mut state.tiles, x, y) != 0 {
                return Err(Error::Failed);
            }
        }
        let schedule = Self::from(&fields);
        schedule.validate(store, &records)?;
        let searches = if file.position() as usize == bytes.len() {
            Vec::new()
        } else {
            let block = Continuation::read(&mut file, records.len())?;
            if file.position() as usize != bytes.len()
                || store.inspect(super::terrain::routing_hash) != Some(block.terrain)
            {
                return Err(Error::Failed);
            }
            if !store.inspect(|world| {
                world.path_manager.as_ref().and_then(pm::Installed::graph_passes).is_some_and(|queue| queue.is_empty())
            }) {
                return Err(Error::AlreadyExists);
            }
            block.searches
        };
        if let Err(error) = rebuild_routes(store, &mut records, searches) {
            for mut record in records {
                record.state.cancel(store);
            }
            return Err(error);
        }
        if let Err(records) = fields.environment.install_checkpoint(manager, enabled, records) {
            for mut record in records {
                record.state.cancel(store);
            }
            return Err(Error::AlreadyExists);
        }
        Ok(schedule)
    }
}

/// On fixed terrain, storm graph expansion uses only the endpoints, climate
/// and the per-pass limits. Replaying those passes reconstructs the frontier
/// without serializing world-local graph nodes or consuming random numbers.
struct Continuation {
    terrain: u64,
    // Effect IDs in path queue order and the passes already executed.
    searches: Vec<(u32, i32)>,
}

impl Continuation {
    const TAG: u32 = u32::from_le_bytes(*b"SP01");

    fn capture(world: &crate::World, records: &[StormRecord]) -> Result<Option<Self>> {
        let mut pending = BTreeMap::new();
        for record in records {
            let state = &record.state;
            if state.request == 0 {
                continue;
            }
            let search = request::get_in(world, state.request).ok_or(Error::Failed)?;
            if !search.r.done
                && (state.fields.mState != 2
                    || state.route.start != search.r.from
                    || state.route.goal != search.r.to
                    || pending.insert(state.request, record.effect).is_some())
            {
                return Err(Error::Failed);
            }
        }
        if pending.is_empty() {
            return Ok(None);
        }
        let terrain = super::terrain::routing_hash(world).ok_or(Error::Failed)?;
        let queue = world.path_manager.as_ref().and_then(pm::Installed::graph_passes).ok_or(Error::Failed)?;
        // A non-weather search would also spend the shared graph budget.
        // It cannot be silently dropped from a standalone weather archive.
        let mut searches = Vec::new();
        for (request, passes) in queue {
            searches.push((pending.remove(&request).ok_or(Error::Failed)?, passes));
        }
        if !pending.is_empty() {
            return Err(Error::Failed);
        }
        Ok(Some(Self { terrain, searches }))
    }

    fn write(self, file: &mut MemoryBuffer) -> Result<()> {
        file.write_u32(Self::TAG)?;
        file.write_value(&self.terrain.to_le_bytes())?;
        file.write_u32(self.searches.len() as u32)?;
        for (effect, passes) in self.searches {
            file.write_u32(effect)?;
            file.write_i32(passes)?;
        }
        Ok(())
    }

    fn read(file: &mut MemoryBuffer, records: usize) -> Result<Self> {
        if file.read_u32()? != Self::TAG {
            return Err(Error::Failed);
        }
        let mut bytes = [0; 8];
        file.read_value(&mut bytes)?;
        let count = file.read_u32()? as usize;
        if count == 0 || count > records {
            return Err(Error::Failed);
        }
        let mut searches = Vec::with_capacity(count);
        for _ in 0..count {
            let effect = file.read_u32()?;
            let passes = file.read_i32()?;
            if !(1..=500).contains(&passes) {
                return Err(Error::Failed);
            }
            searches.push((effect, passes));
        }
        Ok(Self { terrain: u64::from_le_bytes(bytes), searches })
    }
}

fn rebuild_routes(store: &WorldStore, records: &mut [StormRecord], searches: Vec<(u32, i32)>) -> Result<()> {
    // Only state 2 has issued a route. State 8 waits until the next sweep.
    let mut issued: BTreeMap<_, _> = records
        .iter()
        .enumerate()
        .filter(|(_, r)| r.state.fields.mState == 2)
        .map(|(index, r)| (r.effect, index))
        .collect();
    let mut pending = Vec::new();
    for (effect, passes) in searches {
        pending.push((issued.remove(&effect).ok_or(Error::Failed)?, Some(passes)));
    }
    // Completed routes are waiting for weather to consume them. Issue
    // pending requests last, in queue order, including any partial rotation.
    let mut complete = issued.into_values().collect::<Vec<_>>();
    complete.sort_unstable();
    for (index, passes) in complete.into_iter().map(|i| (i, None)).chain(pending) {
        let state = &mut records[index].state;
        state.request = state.route.request(store, state.fields.mType.into());
        if state.request == 0 || !pm::replay_graph(store, state.request, passes) {
            return Err(Error::Failed);
        }
    }
    Ok(())
}
