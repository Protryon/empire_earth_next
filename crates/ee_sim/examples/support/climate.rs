//! Small standalone terrain and weather for the offline match replay.
//! The match owns the clock, random stream and effect ID sequence.
use ee_base::fs::{field_io::FileFieldIo, MemoryBuffer};
use ee_sim::app::storm::archive::{load_footprint, load_storms, save_footprint, save_storms, StormRecord};
use ee_sim::app::storm::{new_fields, StormRoute, StormSchedule, StormState, STORM_RAIN, STORM_SNOW};
use ee_sim::ids::PlayerId;
use ee_sim::records::EeEnvironmentFields;
use ee_sim::units::tick_driver::{offline, WeatherManager};
use ee_sim::world::{game_hooks::WorldStore, Map};
use ee_sim::World;
use std::io;

const MANAGER: usize = 1;

pub(super) fn install_map(world: &mut World) {
    let mut map = Box::new(Map::new(1.));
    map.rts.mSize = 12;
    map.reserve_tiles(144);
    map.reset_grid(144);
    for y in 0..12 {
        for x in 0..12 {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(index));
        }
    }
    world.install_map(map);
}

/// A connected three-sector row with water in the west and land in the
/// east. Every endpoint is sampled through its continent's sparse tile set.
pub(super) fn install_terrain(owner: &WorldStore) -> std::sync::Arc<ee_sim::astar::cm::EeAStarCmRecord> {
    use ee_sim::astar::cm::{EeAStarCmRecord, EeAStarCmTable};
    use ee_sim::astar::continent_grid::TilePoint;
    use ee_sim::astar::hull::EeHullPoint;
    use ee_sim::astar::pm;
    owner.update(|world| {
        let mut terrain = EeAStarCmRecord::new();
        terrain.width = 12;
        terrain.height = 12;
        let continents = EeAStarCmTable::Continents;
        let table = &mut terrain.tables_mut().tables[continents as usize];
        table.push(0);
        for (id, category, x) in [(1u16, 1, 10), (2, 2, 2)] {
            let (_, handle) = world.areas_mut().alloc(continents);
            let area = world.areas_mut().continent_mut(handle).unwrap();
            area.rec.id = id;
            area.rec.category = category;
            area.base.tiles.set.create(&[TilePoint { x, y: 6 }]);
            table.push(handle);
        }
        // The saved grid is column-major. Each sub-sector spans four columns.
        let subs = EeAStarCmTable::PathSubSectors;
        let table = &mut terrain.tables_mut().tables[subs as usize];
        table.push(0);
        for (id, x) in [(1u16, 2), (2, 6), (3, 10)] {
            let (_, sector) = world.areas_mut().alloc(EeAStarCmTable::PathSectors);
            let (_, sub) = world.areas_mut().alloc(subs);
            let center = EeHullPoint::new(x, 6);
            world.areas_mut().sector_mut(sector).unwrap().center = center;
            let rec = &mut world.areas_mut().sub_mut(sub).unwrap().rec;
            rec.id = id;
            rec.kind = 1;
            rec.location = center;
            rec.sector = sector;
            table.push(sub);
        }
        for pair in table[1..].windows(2) {
            world.areas_mut().sub_mut(pair[0]).unwrap().rec.lists.neighbors.push(pair[1]);
            world.areas_mut().sub_mut(pair[1]).unwrap().rec.lists.neighbors.push(pair[0]);
        }
        terrain.sub_sector_ids = Some((0..144).map(|i| 1 + i / 48).collect());
        pm::install_standalone(world, terrain)
    })
}

pub struct Climate {
    manager: WeatherManager,
}

fn invalid(_: ee_base::fs::Error) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid weather archive")
}

impl Climate {
    pub fn install(store: &WorldStore, saved: Option<&[u8]>) -> io::Result<Self> {
        store.update(install_map);
        let terrain = install_terrain(store);
        let shared = store.shared();
        shared.clock.set_standalone_rate(1, 1.);
        let (schedule, enabled) = if let Some(bytes) = saved {
            let (&enabled, body) = bytes.split_first().ok_or(io::ErrorKind::UnexpectedEof)?;
            if enabled > 1 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            (Self::restore(store, body)?, enabled != 0)
        } else {
            for kind in [STORM_RAIN, STORM_SNOW] {
                let route = StormRoute::choose_standalone(
                    store,
                    kind.into(),
                    &shared.random,
                    PlayerId::new(1).unwrap(),
                    &terrain,
                );
                let footprint = route.footprint(store, kind.into(), &shared.random);
                let mut state = StormState { fields: new_fields(kind), route, ..Default::default() };
                state.begin(store, footprint.tiles);
                shared.environment.add_state(MANAGER, footprint.handle as usize, state);
            }
            let next_step = (shared.clock.saved().mGameClock as u32).wrapping_add(1000);
            (StormSchedule { next_step, interval: 1000, ..Default::default() }, true)
        };
        shared.environment.install_manager_with_weather(MANAGER, enabled);
        Ok(Self { manager: WeatherManager::Installed { manager: MANAGER, schedule } })
    }

    pub fn manager(&self) -> WeatherManager {
        self.manager
    }

    pub fn advance(&mut self, outcome: &offline::Outcome) {
        self.manager = outcome.next_weather(self.manager);
    }

    /// Store the production weather fields, then each corresponding effect's
    /// tile block in the same order. No render IDs or path handles are saved.
    pub fn save(&self, store: &WorldStore) -> io::Result<Vec<u8>> {
        let WeatherManager::Installed { manager, schedule } = self.manager else { unreachable!() };
        let env = store.shared().environment.clone();
        let states = env.active_storm_states();
        let mut fields = EeEnvironmentFields { environment: env, mInterval: schedule.interval, ..Default::default() };
        schedule.publish(&mut fields);
        let mut file = MemoryBuffer::new(2048, true, 1);
        let records = states.iter().map(|(key, state)| StormRecord { effect: *key as u32, state: state.clone() });
        save_storms(&mut file, records).map_err(invalid)?;
        fields.save_weather_fields(&mut file).map_err(invalid)?;
        for (_, state) in states {
            if save_footprint(&mut FileFieldIo(&mut file), &state.tiles, state.center) != 0 {
                return Err(io::Error::other("storm geometry write failed"));
            }
        }
        let mut bytes = Vec::with_capacity(1 + file.length());
        bytes.push(u8::from(fields.environment.enabled_manager() == Some(manager)));
        bytes.extend_from_slice(file.contents());
        Ok(bytes)
    }

    fn restore(store: &WorldStore, bytes: &[u8]) -> io::Result<StormSchedule> {
        // The legacy storm reader resizes its path from the encoded count.
        // Validate this fixture's two storms and three-sector graph first.
        let word = |at: usize| -> io::Result<u32> {
            let bytes = bytes.get(at..at + 4).ok_or(io::ErrorKind::UnexpectedEof)?;
            Ok(u32::from_le_bytes(bytes.try_into().unwrap()))
        };
        let count = word(0)?;
        if count > 2 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut at = 4;
        for _ in 0..count {
            let points = word(at)?;
            if points > 3 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            // Path count, two rectangles, endpoints, effect ID and fields.
            at += 4 + 48 + 4 + 29 + 8 * points as usize;
        }
        if bytes.len() < at + 52 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }

        let mut file = MemoryBuffer::over(bytes.into(), 2048, true);
        let mut records: Vec<_> = load_storms(&mut file).map_err(invalid)?.collect();
        let mut fields = EeEnvironmentFields {
            environment: store.shared().environment.clone(),
            mMaxStorms: StormSchedule::default().max_storms,
            ..Default::default()
        };
        fields.load_weather_fields(&mut file).map_err(invalid)?;
        let mut keys = std::collections::BTreeSet::new();
        for record in &mut records {
            if record.effect == 0 || !keys.insert(record.effect) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let state = &mut record.state;
            let [x, y] = &mut state.center;
            if load_footprint(&mut FileFieldIo(&mut file), &mut state.tiles, x, y) != 0 {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        if file.position() as usize != bytes.len() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        for StormRecord { effect, mut state } in records {
            // A replay checkpoint has no separate repair tick. Reissue an
            // outstanding request before the next due sweep, preserving the
            // saved path, center and bounds until the result is consumed.
            if state.fields.mState == 2 {
                state.request = state.route.request(store, state.fields.mType.into());
            }
            fields.environment.add_state(MANAGER, effect as usize, state);
        }
        Ok(StormSchedule::from(&fields))
    }

    pub fn observe(&self, store: &WorldStore, mut emit: impl FnMut(u32)) {
        let bytes = self.save(store).expect("weather checkpoint");
        emit(bytes.len() as u32);
        for chunk in bytes.chunks(4) {
            let mut word = [0; 4];
            word[..chunk.len()].copy_from_slice(chunk);
            emit(u32::from_le_bytes(word));
        }
    }
}
