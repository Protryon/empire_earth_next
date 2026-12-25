//! Small standalone terrain and weather for the offline match replay.
//! The match owns the clock, random stream and effect ID sequence.
use ee_sim::app::storm::{StormKind, StormSchedule, StormState};
use ee_sim::astar::kinds::{ContinentCategory, TileKind};
use ee_sim::ids::{EnvironmentHandle, PlayerId};
use ee_sim::units::tick_driver::{offline, WeatherManager};
use ee_sim::world::{game_hooks::WorldStore, Map};
use ee_sim::World;
use std::io;

pub(super) const MANAGER: EnvironmentHandle = EnvironmentHandle::from_raw(1).unwrap();

pub(super) fn install_map(world: &mut World) {
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 12;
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
    use ee_sim::app::storm::{StormContinent, StormSector, StormTerrain};
    use ee_sim::astar::continent_grid::TilePoint;
    fn node(x: i32, neighbors: &[u16]) -> StormSector<'_> {
        StormSector { center: [x, 6], location: [x, 6], kind: TileKind::Land, neighbors }
    }
    let terrain = StormTerrain {
        continents: &[
            StormContinent { category: ContinentCategory::Land, tiles: &[TilePoint { x: 10, y: 6 }] },
            StormContinent { category: ContinentCategory::Water, tiles: &[TilePoint { x: 2, y: 6 }] },
        ],
        sectors: &[node(2, &[2]), node(6, &[1, 3]), node(10, &[2])],
        grid: &(0..144).map(|i| 1 + i / 48).collect::<Vec<_>>(),
    };
    owner.update(|world| terrain.install(world)).expect("valid replay terrain")
}

pub struct Climate {
    pub(super) manager: WeatherManager,
}

fn invalid(_: ee_base::fs::Error) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid weather archive")
}

impl Climate {
    pub fn install(store: &WorldStore, saved: Option<&[u8]>) -> io::Result<Self> {
        store.update(install_map);
        let terrain = install_terrain(store);
        store.update(|world| world.set_standalone_rate(1, 1.));
        let schedule = if let Some(bytes) = saved {
            store
                .update(|sim_world| {
                    StormSchedule::restore_checkpoint(
                        store,
                        MANAGER,
                        StormSchedule::default().max_storms,
                        bytes,
                        sim_world,
                    )
                })
                .map_err(invalid)?
        } else {
            for kind in [StormKind::Rain, StormKind::Snow] {
                store.update(|sim_world| {
                    StormState::spawn_standalone(store, MANAGER, kind, PlayerId::new(1).unwrap(), &terrain, sim_world)
                });
            }
            let next_step = (store.inspect(|world| world.saved_physics()).game_clock as u32).wrapping_add(1000);
            store.update(|world| world.storms.install_manager(MANAGER));
            StormSchedule { next_step, interval: 1000, ..Default::default() }
        };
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
        schedule.checkpoint(store, manager).map_err(invalid)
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
