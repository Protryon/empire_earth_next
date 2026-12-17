//! Standalone checkpoint layout: enabled byte, legacy manager chunk, then
//! each effect's footprint in manager order. Requests and graphics are local.
use super::archive::{load_footprint, save_footprint, StormRecord};
use super::{is_rain, is_snow, StormSchedule, StormState};
use crate::astar::{request, world_view::search_terrain};
use crate::records::EeEnvironmentFields;
use crate::world::game_hooks::WorldStore;
use ee_base::fs::{field_io::FileFieldIo, Error, FsFile, FsWrite, MemoryBuffer, Result};
use std::collections::BTreeSet;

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
                // A partial graph search has an expansion cursor which the
                // legacy layout cannot encode. Wait for a completed search.
                if s.request != 0 && !request::get_in(world, s.request).is_some_and(|q| q.r.done) {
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
        if file.position() as usize != bytes.len() {
            return Err(Error::Failed);
        }
        let schedule = Self::from(&fields);
        schedule.validate(store, &records)?;
        for record in &mut records {
            // State 2 already issued a request. State 8 deliberately waits
            // for the next due weather sweep to issue its first request.
            let state = &mut record.state;
            if state.fields.mState == 2 {
                state.request = state.route.request(store, state.fields.mType.into());
            }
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
