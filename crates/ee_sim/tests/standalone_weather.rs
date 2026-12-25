//! Storms must progress without a graphics manager or a presentation sink.
use ee_base::fs::MemoryBuffer;
use ee_base::random::URandom;
use ee_sim::app::storm::archive::{load_footprint, load_storms, save_footprint, save_storms, StormRecord};
use ee_sim::app::storm::{new_fields, StormKind, StormRoute, StormSchedule, StormState};
use ee_sim::astar::kinds::{ContinentCategory, MachineType, TileKind};
use ee_sim::ids::{EnvironmentHandle, PathRequestId};
use ee_sim::records::EeEnvironmentFields;
use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
use ee_sim::world::environment::{StormProjection, StormRect};
use ee_sim::world::game_hooks::WorldStore;
use std::rc::Rc;
#[path = "../examples/support/climate.rs"]
mod climate;
use climate::install_terrain;
use ee_sim::World;

fn seed(store: &WorldStore) -> u32 {
    store.inspect(|world| world.gameplay_seed())
}

fn reseed(store: &WorldStore, seed: u32) {
    store.update(|world| world.restore_gameplay_seed(seed));
}

fn set_weather(store: &WorldStore, enabled: bool) -> Option<ee_sim::world::environment::WeatherProjection> {
    store
        .update(|w| w.storms.set_weather(enabled))
        .map(|pending| store.update(|sim_world| pending.finish(store, sim_world)))
}

struct Session {
    store: WorldStore,
}

impl Session {
    fn new() -> Self {
        let mut world = World::new();
        climate::install_map(&mut world);
        world.set_standalone_rate(3, 1.5);
        Self { store: WorldStore::new(world) }
    }

    fn advance(&self, manager: EnvironmentHandle, time: u32, schedule: &mut StormSchedule) -> Vec<StormProjection> {
        let shared = self.store.shared();
        self.store.update(|sim_world| {
            ee_sim::world::environment::Storms::advance_storms(
                &self.store,
                manager,
                time,
                &shared.recording,
                schedule,
                sim_world,
            )
        })
    }
}

/// The weather manager a test numbers so.
fn weather_key(number: usize) -> EnvironmentHandle {
    EnvironmentHandle::from_raw(number).expect("0 is no handle")
}

#[test]
fn staged_snow_replays_movement_linger_and_expiry_without_a_renderer() {
    let live = Session::new();
    let loaded = Session::new();
    let a = live.store.shared();
    let b = loaded.store.shared();
    let mut schedule =
        StormSchedule { interval: 100, max_storms: 0, wind: 1.25e-6, target: 1.4e-6, rate: 1e-8, ..Default::default() };
    let mut snow = StormState {
        fields: new_fields(StormKind::Snow),
        route: StormRoute { start: [4, 4], goal: [8, 4] },
        path: vec![[8, 4], [5, 4]],
        center: [4, 4],
        tiles: (1..=7).flat_map(|y| (1..=7).map(move |x| [x, y])).collect(),
        ..Default::default()
    };
    snow.fields.state = 3;
    snow.fields.next_move_time = 200;
    snow.area.set(StormRect::at([4, 4]).grown(3, 12));
    live.store.update(|world| {
        world.storms.install_manager(weather_key(1));
        world.storms.add_state(weather_key(1), 11, snow);
    });
    reseed(&live.store, 17);
    let before = live.advance(weather_key(1), 50, &mut schedule);
    assert!(!before[0].moved);
    assert_eq!(seed(&live.store), 17);
    assert_eq!(schedule.wind, 1.25e-6 + 1e-8);
    assert_eq!(schedule.next_step, 200);

    // The loaded storm gets its saved bounds before the effect archive
    // supplies the center and tiles. The old manager is still active.
    let saved = live.store.inspect(|world| world.storms.storm_state(weather_key(1), 11)).unwrap();
    let mut weather = MemoryBuffer::new(128, true, 1);
    let mut geometry = MemoryBuffer::new(128, true, 1);
    assert_eq!(save_footprint(&mut geometry, &saved.tiles, saved.center), Ok(()));
    save_storms(&mut weather, std::iter::once(StormRecord { state: saved, effect: 0x1234 })).unwrap();
    let mut fields = EeEnvironmentFields {
        environment: a.environment.clone(),
        interval: schedule.interval,
        l50: 0x6789,
        ..Default::default()
    };
    schedule.publish(&mut fields);
    fields.c24.green = 0.5;
    fields.c18.red = 0.25;
    fields.save_weather_fields(&mut weather).unwrap();
    // Two path points precede the first rectangle. The archive handle is
    // followed by three floats, type, state, deadline, a byte and end time.
    let bytes = weather.contents();
    assert_eq!(bytes.len(), 4 + 4 + 16 + 48 + 4 + 29 + 52);
    assert_eq!(&bytes[24..40], &bytes[56..72]);
    assert_eq!(&bytes[72..76], &0x1234u32.to_le_bytes());
    assert_eq!(&bytes[133..137], &0.5f32.to_le_bytes());
    assert_eq!(&bytes[141..145], &0.25f32.to_le_bytes());
    assert_eq!(geometry.length(), 4 + 49 * 8 + 8);

    weather.rewind();
    geometry.rewind();
    let staged = load_storms(&mut weather).unwrap().next().unwrap();
    assert_eq!(staged.effect, 0x1234);
    assert!(staged.state.tiles.is_empty());
    let mut restored = EeEnvironmentFields {
        environment: b.environment.clone(),
        max_storms: 0,
        is_enabled: true,
        ..Default::default()
    };
    restored.load_weather_fields(&mut weather).unwrap();
    assert_eq!(restored.l50, 0x6789);
    assert!(restored.is_enabled);
    assert!(std::sync::Arc::ptr_eq(&restored.environment, &b.environment));
    let mut resumed = StormSchedule::from(&restored);
    assert_eq!(resumed, schedule);
    let mut tiles = Vec::new();
    let (mut x, mut y) = (0, 0);
    assert_eq!(load_footprint(&mut geometry, &mut tiles, &mut x, &mut y), Ok(()));
    assert_eq!([x, y], [4, 4]);
    let mut previous = StormState { fields: new_fields(StormKind::Snow), ..Default::default() };
    previous.area.set(StormRect::at([9, 9]));
    loaded.store.update(|world| {
        let storms = &mut world.storms;
        storms.install_manager(weather_key(1));
        storms.add_state(weather_key(1), 10, previous);
        storms.add_state(weather_key(2), 11, staged.state);
        storms.storms_mut(weather_key(2))[0].state.restore([x, y], &tiles);
        assert!(storms.in_snow([9, 9]));
        assert!(!storms.in_snow([4, 4]));
        storms.install_manager(weather_key(2));
        storms.clear_storms(weather_key(1));
        storms.uninstall_manager(weather_key(1));
        assert!(!storms.in_snow([9, 9]));
        assert!(storms.in_snow([4, 4]));
        assert!(!storms.in_snow([8, 4]));
    });
    reseed(&loaded.store, seed(&live.store));
    let mut reference = URandom::new(17);
    let stay = reference.generate_range(15000., 45000.);
    let deadline = 200 + (1.5 * stay).round_ties_even() as u32;
    for (time, state) in [(200, 7), (deadline - 1, 7), (deadline, 5), (deadline + 150, 6)] {
        let left = live.advance(weather_key(1), time, &mut schedule);
        let right = loaded.advance(weather_key(2), time, &mut resumed);
        assert_eq!((left.len(), right.len()), (1, 1));
        let (l, r) = (&left[0], &right[0]);
        assert_eq!(l.state.fields.state, state);
        assert_eq!(l.state.fields.next_move_time, deadline);
        assert_eq!(l.state.center, [5, 4]);
        assert_eq!(l.state.path, [[8, 4]]);
        assert_eq!(l.state.tiles[0], [2, 1]);
        assert_eq!(l.state.tiles[48], [8, 7]);
        assert_eq!((l.moved, l.expired), (time == 200, state == 6));
        assert_eq!((l.handle, l.moved, l.expired), (r.handle, r.moved, r.expired));
        assert_eq!(l.state.fields, r.state.fields);
        assert_eq!(l.state.tiles, r.state.tiles);
        assert_eq!(l.state.center, r.state.center);
        assert_eq!(l.state.path, r.state.path);
        assert_eq!(l.state.area.bounds(), r.state.area.bounds());
        assert_eq!(l.output.intensity, Some(l.state.fields.intensity));
        assert_eq!(l.output.intensity, r.output.intensity);
        assert_eq!(l.output.end_effect, r.output.end_effect);
        assert_eq!(l.output.reset_color, r.output.reset_color);
        assert_eq!(schedule, resumed);
        for store in [&live.store, &loaded.store] {
            store.inspect(|world| {
                assert_eq!(world.gameplay_seed(), reference.seed);
                assert_eq!(world.storms.in_snow([8, 4]), state != 6);
                assert!(!world.storms.in_snow([1, 4]));
            });
        }
        assert_eq!(live.store.update(World::take_outputs), loaded.store.update(World::take_outputs));
    }
    for store in [&live.store, &loaded.store] {
        assert!(store.inspect(|world| world.storms.active_storm_states().is_empty()));
    }
}

#[test]
fn reverse_sweep_releases_snow_before_the_rain_probe_and_wind_draw() {
    let session = Session::new();
    reseed(&session.store, 1);
    let mut rain = StormState { fields: new_fields(StormKind::Rain), ..Default::default() };
    rain.fields.state = 7;
    rain.fields.next_move_time = 1000;
    rain.fields.end_time = 50;
    let mut snow = StormState { fields: new_fields(StormKind::Snow), ..Default::default() };
    snow.fields.state = 5;
    snow.area.set(StormRect::at([2, 2]));
    session.store.update(|world| {
        world.storms.install_manager(weather_key(3));
        world.storms.add_state(weather_key(3), 21, rain);
        world.storms.add_state(weather_key(3), 22, snow);
        assert!(world.storms.in_snow([2, 2]));
    });

    let mut schedule = StormSchedule { state: 2, max_storms: 2, interval: 100, ..Default::default() };
    let results = session.advance(weather_key(3), 50, &mut schedule);
    assert_eq!(results.len(), 2);
    let (snow, rain) = (&results[0], &results[1]);
    assert_eq!((snow.handle, snow.expired, snow.state.fields.state), (22, true, 6));
    assert_eq!((rain.handle, rain.expired, rain.state.fields.state), (21, false, 5));
    assert!(!snow.output.reset_color);
    assert!(rain.output.reset_color);
    session.store.inspect(|world| {
        assert!(!world.storms.in_snow([2, 2]));
        assert!(world.storms.storm_state(weather_key(3), 22).is_none());
        assert_eq!(world.storms.storm_handles(weather_key(3)), [21]);
    });

    // Expiration freed a slot. The successful rain probe takes two draws
    // without spawning another storm. Wind must receive the third.
    let mut reference = URandom::new(1);
    assert!(reference.generate_range(0.0001, 1.) <= 0.2);
    reference.generate();
    let target = reference.generate_range(1.25e-6, 1.4285714e-6);
    assert_eq!(schedule.target, target);
    assert_eq!(seed(&session.store), reference.seed);
    assert_eq!((schedule.state, schedule.next_step), (0, 200));
    assert!(session.store.update(World::take_outputs).is_none());
}

#[test]
fn enabled_manager_advances_before_paths_without_consuming_visuals() {
    use ee_sim::units::tick_driver::{CivilizationInputs, TickDriver, WeatherManager};

    let session = Session::new();
    let mut snow = StormState { fields: new_fields(StormKind::Snow), ..Default::default() };
    snow.fields.state = 7;
    snow.fields.next_move_time = 1000;
    snow.area.set(StormRect::at([2, 2]));
    session.store.update(|world| {
        world.storms.install_manager(weather_key(3));
        world.storms.add_state(weather_key(3), 22, snow);
    });

    assert_eq!(session.store.inspect(|world| world.saved_physics()).tick_time, 500.);
    session.store.update(|world| {
        world.install_legacy_physics(EeUnitsPhysicsSaved {
            game_clock: 0.,
            ticks_to_process: 5,
            ..world.saved_physics()
        })
    });
    reseed(&session.store, 17);
    let mut draws = URandom::new(17);
    let mut schedule = StormSchedule { next_step: 1000, interval: 1000, max_storms: 0, ..Default::default() };
    let mut yaw = 0.;
    for time in [500, 1000, 1500, 2000, 2500] {
        let tick = TickDriver::begin(&session.store, time).unwrap();
        let (resources, _) =
            session.store.update(|sim_world| tick.civilization(CivilizationInputs::default(), sim_world));
        let manager = WeatherManager::Installed { manager: weather_key(3), schedule };
        let (storms, weather) = session
            .store
            .update(|sim_world| resources.after_civilization(sim_world).weather(0., yaw, Some(manager), sim_world));
        yaw = weather.yaw;
        draws.generate(); // Tick random.
        draws.generate(); // Wind direction.
        assert_eq!(seed(&session.store), draws.seed);
        let due = matches!(time, 1000 | 2500);
        assert_eq!(weather.environment_ms, due.then_some(time));
        assert!(session.store.inspect(|world| world.storms.in_snow([2, 2])));
        let (paths, update) = session.store.update(|sim_world| storms.advance_storms(sim_world));
        assert_eq!(update.is_some(), due);
        if let Some(update) = update {
            assert_eq!(update.manager, weather_key(3));
            assert_eq!(update.changes.len(), 1);
            schedule = update.schedule;
            // Speed is 1.5. Publishing this deadline keeps the two intermediate
            // ticks from advancing the storm's final state prematurely.
            assert_eq!(schedule.next_step, time + 1500);
            if time == 1000 {
                assert_eq!(schedule.target, draws.generate_range(1.25e-6, 1.4285714e-6));
            }
            // Drop the projection without applying any visual effects.
        }
        assert_eq!(seed(&session.store), draws.seed);
        let state = session.store.inspect(|world| {
            assert_eq!(world.storms.in_snow([2, 2]), time < 2500);
            world.storms.storm_state(weather_key(3), 22).map(|snow| snow.fields.state)
        });
        assert_eq!(
            state,
            match time {
                500 => Some(7),
                2500 => None,
                _ => Some(5),
            }
        );

        let (units, capture) = session
            .store
            .update(|sim_world| paths.after_weather(sim_world).after_area(sim_world).update_units(None, sim_world));
        capture.unwrap();
        let (completion, ai) = session.store.update(|sim_world| {
            units.after_effects(sim_world).after_calamities(sim_world).after_log(false, &0, sim_world)
        });
        assert!(ai.is_none());
        session.store.update(|sim_world| completion.finish(time + 1, sim_world));
    }
    assert_eq!(session.store.inspect(|world| world.saved_physics()).num_ticks_done, 5);
    assert!(session.store.update(World::take_outputs).is_none());
}

#[test]
fn disabling_weather_retires_only_installed_storms_and_blocks_scheduling() {
    let scene = Session::new();
    assert!(set_weather(&scene.store, true).is_none());
    scene.store.update(|world| {
        world.storms.install_manager(weather_key(1));
        for (manager, handle) in [(weather_key(1), 11), (weather_key(1), 12), (weather_key(2), 21)] {
            let mut snow = StormState { fields: new_fields(StormKind::Snow), ..Default::default() };
            snow.area.set(StormRect::at([2, 3]));
            world.storms.add_state(manager, handle, snow);
        }
        assert!(world.storms.in_snow([2, 3]));
    });
    let change = set_weather(&scene.store, false).unwrap();
    assert_eq!(change.manager, weather_key(1));
    assert!(!change.enabled);
    assert_eq!(change.removed, [12, 11]);
    assert!(!scene.store.inspect(|world| world.storms.in_snow([2, 3])));
    assert_eq!(scene.store.inspect(|world| world.storms.storm_handles(weather_key(2))), [21]);
    assert!(set_weather(&scene.store, false).is_none());
    let mut schedule = StormSchedule { interval: 100, max_storms: 1, ..Default::default() };
    reseed(&scene.store, 17);
    assert!(scene.advance(weather_key(1), 50, &mut schedule).is_empty());
    assert_eq!(seed(&scene.store), 17);
    assert_eq!(schedule.next_step, 0);
    let change = set_weather(&scene.store, true).unwrap();
    assert!(change.enabled && change.removed.is_empty());
    scene.store.update(|world| {
        assert_eq!(world.storms.enabled_manager(), Some(weather_key(1)));
        world.storms.install_manager_with_weather(weather_key(2), false);
        assert_eq!(world.storms.enabled_manager(), None);
        world.storms.uninstall_manager(weather_key(1));
    });
    assert_eq!(set_weather(&scene.store, true).unwrap().manager, weather_key(2));
    assert!(scene.store.inspect(|world| world.storms.in_snow([2, 3])));
}

#[test]
fn weather_uses_only_the_manager_installed_on_each_world() {
    let rain = Session::new();
    let dry = Session::new();
    assert_eq!(rain.store.inspect(|world| world.storms.enabled_manager()), None);
    rain.store.update(|world| world.storms.install_manager(weather_key(1)));
    dry.store.update(|world| world.storms.install_manager(weather_key(1)));
    set_weather(&dry.store, false).unwrap();
    assert_eq!(rain.store.inspect(|world| world.storms.enabled_manager()), Some(weather_key(1)));
    assert_eq!(dry.store.inspect(|world| world.storms.enabled_manager()), None);
}

#[test]
fn deadlines_follow_the_explicit_rate_of_each_standalone_session() {
    let first = Session::new();
    let other = Session::new();
    for scene in [&first, &other] {
        scene.store.update(|world| world.storms.install_manager(weather_key(1)));
    }
    first.store.update(|world| world.set_physics_rate(4, 2.));
    for (scene, expected) in [(&first, 200), (&other, 150)] {
        let mut schedule = StormSchedule { interval: 100, max_storms: 0, ..Default::default() };
        scene.advance(weather_key(1), 0, &mut schedule);
        assert_eq!(schedule.next_step, expected);
        assert_eq!(scene.store.inspect(|world| world.saved_physics()).tick_time, 500.);
    }
}

#[derive(Debug, PartialEq)]
struct SearchRun {
    original: Vec<[i32; 2]>,
    moved: Vec<[i32; 2]>,
    seed: u32,
}

fn run_search(kind: StormKind, staged: bool) -> SearchRun {
    use ee_sim::ids::PlayerId;
    let session = Session::new();
    let owner = &session.store;
    let terrain = install_terrain(owner);
    reseed(owner, 27);
    let storm = if staged {
        let handle = owner.update(|sim_world| {
            StormState::spawn_standalone(owner, weather_key(1), kind, PlayerId::new(1).unwrap(), &terrain, sim_world)
        });
        assert_eq!(handle, 1);
        assert_eq!(owner.inspect(|world| world.storms.enabled_manager()), None);
        owner.inspect(|world| world.storms.storm_state(weather_key(1), handle as usize)).unwrap()
    } else {
        let climate = kind.into();
        let route = owner.update(|sim_world| {
            StormRoute::choose_standalone(owner, climate, PlayerId::new(1).unwrap(), &terrain, sim_world)
        });
        assert_eq!(route, StormRoute { start: [2, 6], goal: [10, 6] });
        let footprint = owner.update(|sim_world| route.footprint(owner, climate, sim_world));
        assert_eq!(footprint.handle, 1);
        assert!(footprint.tiles.len() > 1);
        assert!(footprint.tiles.iter().all(|[x, y]| (0..12).contains(x) && (0..12).contains(y)));
        let mut storm = StormState { fields: new_fields(kind), route, ..Default::default() };
        owner.update(|sim_world| storm.begin(owner, footprint.tiles, sim_world));
        owner.update(|world| world.storms.add_state(weather_key(1), 11, storm.clone()));
        storm
    };
    assert_eq!(storm.fields.state, 2);
    let request = storm.request.expect("a route request");
    let original = storm.tiles.clone();
    owner.update(|world| world.storms.install_manager(weather_key(1)));
    let mut schedule = StormSchedule { interval: 100, max_storms: 0, ..Default::default() };
    let ready = session.advance(weather_key(1), 1, &mut schedule);
    let state = &ready[0].state;
    assert!(!ready[0].moved);
    assert_eq!(state.fields.state, 3);
    assert_eq!(state.request, None);
    assert_eq!(state.path, [[10, 6], [6, 6], [2, 6]]);
    assert!(owner.update(|world| ee_sim::astar::request::take_completed(world, request)).is_none());
    let moved = session.advance(weather_key(1), 2, &mut schedule);
    assert!(moved[0].moved);
    let state = &moved[0].state;
    assert_ne!(state.tiles, original);
    SearchRun { original, moved: state.tiles.clone(), seed: seed(owner) }
}

#[test]
fn standalone_search_replays_footprint_graph_and_first_move_without_a_renderer() {
    for kind in [StormKind::Rain, StormKind::Snow] {
        assert_eq!(run_search(kind, false), run_search(kind, true));
    }
}

#[test]
fn loading_a_pending_storm_reissues_the_route_in_the_receiving_world() {
    let source = Session::new();
    install_terrain(&source.store);
    let route = StormRoute { start: [2, 6], goal: [10, 6] };
    let mut storm = StormState { fields: new_fields(StormKind::Rain), route, ..Default::default() };
    let visited = source.store.update(|sim_world| route.footprint(&source.store, StormKind::Rain.into(), sim_world));
    source.store.update(|sim_world| storm.begin(&source.store, visited.tiles, sim_world));
    let mut geometry = MemoryBuffer::new(128, true, 1);
    assert_eq!(save_footprint(&mut geometry, &storm.tiles, storm.center), Ok(()));
    let mut archive = MemoryBuffer::new(128, true, 1);
    save_storms(&mut archive, std::iter::once(StormRecord { effect: visited.handle, state: storm.clone() })).unwrap();
    archive.rewind();
    geometry.rewind();

    let receiver = Session::new();
    install_terrain(&receiver.store);
    let staged = load_storms(&mut archive).unwrap().next().unwrap();
    assert_eq!(staged.effect, visited.handle);
    assert_eq!(staged.state.request, None);
    let mut tiles = Vec::new();
    let (mut x, mut y) = (0, 0);
    assert_eq!(load_footprint(&mut geometry, &mut tiles, &mut x, &mut y), Ok(()));
    receiver.store.update(|world| {
        world.storms.add_state(weather_key(2), 33, staged.state);
        world.storms.storms_mut(weather_key(2))[0].state.restore([x, y], &tiles);
        assert_eq!(world.storms.storm_state(weather_key(2), 33).unwrap().fields.state, 8);
        world.storms.install_manager(weather_key(2));
    });
    let mut schedule = StormSchedule { max_storms: 0, ..Default::default() };
    let pending = receiver.advance(weather_key(2), 1, &mut schedule);
    assert_eq!(pending[0].state.fields.state, 2);
    assert!(pending[0].state.request.is_some());
    let ready = receiver.advance(weather_key(2), 2, &mut schedule);
    assert_eq!(ready[0].state.request, None);
    assert_eq!(ready[0].state.fields.state, 3);
    assert_eq!(ready[0].state.path, [[10, 6], [6, 6], [2, 6]]);
    assert_eq!(ready[0].state.tiles, storm.tiles);
    // Consuming the restored request must not release the original one.
    source.store.update(|world| storm.resolve_route(world));
    assert_eq!(storm.path, ready[0].state.path);
    assert!(receiver.advance(weather_key(2), 3, &mut schedule)[0].moved);
}

#[test]
fn weather_load_preserves_partial_records_and_stops_at_the_first_failed_manager_field() {
    use ee_base::fs::{Error, FsWrite};
    let mut archive = MemoryBuffer::new(128, true, 1);
    archive.write_u32(1).unwrap();
    // No path, two four-coordinate rectangles and two route endpoints.
    for _ in 0..13 {
        archive.write_i32(0).unwrap();
    }
    archive.write_u32(0x1234).unwrap();
    archive.write_f32(0.75).unwrap();
    archive.rewind();
    let staged = load_storms(&mut archive).unwrap().next().unwrap();
    assert_eq!(staged.effect, 0x1234);
    assert_eq!(staged.state.fields.target_intensity, 0.75);
    assert_eq!(staged.state.fields.intensity, 1.);

    let mut fields = EeEnvironmentFields { wind_target: 0.33, ..Default::default() };
    let mut weather = MemoryBuffer::new(128, true, 1);
    weather.write_i32(2).unwrap();
    weather.write_f32(0.5).unwrap();
    weather.rewind();
    assert_eq!(fields.load_weather_fields(&mut weather), Err(Error::EndOfFile));
    assert_eq!((fields.state, fields.wind, fields.wind_target), (2, 0.5, 0.33));

    // A partial tile must not enter the geometry or replace its center.
    let mut geometry = MemoryBuffer::new(128, true, 1);
    for word in [2, 5, 6, 7] {
        geometry.write_i32(word).unwrap();
    }
    geometry.rewind();
    let mut tiles = Vec::new();
    let (mut x, mut y) = (3, 4);
    assert_eq!(load_footprint(&mut geometry, &mut tiles, &mut x, &mut y), Err(Error::EndOfFile));
    assert_eq!(tiles, [[5, 6]]);
    assert_eq!([x, y], [3, 4]);
}

#[test]
fn more_storms_or_path_tiles_than_the_file_can_hold_are_not_read() {
    use ee_base::fs::{Error, FsWrite};
    let archive = |words: &[u32]| {
        let mut archive = MemoryBuffer::new(128, true, 1);
        for &word in words {
            archive.write_u32(word).unwrap();
        }
        archive.rewind();
        archive
    };
    for count in [2, u32::MAX] {
        assert_eq!(load_storms(&mut archive(&[count, 0])).err(), Some(Error::EndOfFile));
    }
    // One storm whose path claims two tiles, or all there can be, with the numbers of one after it.
    for tiles in [2, u32::MAX] {
        let mut file = archive(&[1, tiles, 5, 6]);
        assert!(load_storms(&mut file).unwrap().next().unwrap().state.path.is_empty());
    }
}

mod offline_weather {
    use super::climate::Climate;
    use super::*;
    use ee_sim::units::tick_driver::{
        offline::{advance, Inputs, Outcome},
        WeatherManager,
    };

    struct Replay {
        store: Rc<WorldStore>,
        climate: Climate,
        time_of_day: f32,
        yaw: f32,
    }

    impl Replay {
        fn start() -> Self {
            let replay = Self::start_at(0., 100);
            replay.store.update(|world| world.set_standalone_rate(3, 1.5));
            replay
        }

        fn start_at(time: f32, ticks: u32) -> Self {
            let store = Rc::new(WorldStore::new(World::new()));
            reseed(&store, 27);
            store.update(|world| {
                world.install_legacy_physics(EeUnitsPhysicsSaved {
                    game_clock: time,
                    ticks_to_process: ticks,
                    time_of_day_runs: true,
                    ..world.saved_physics()
                })
            });
            let climate = Climate::install(&store, None).unwrap();
            Self { store, climate, time_of_day: 0.25, yaw: 0.125 }
        }

        fn tick(&mut self) -> Option<Outcome> {
            let input = Inputs {
                weather: Some(self.climate.manager()),
                time_of_day: self.time_of_day,
                yaw: self.yaw,
                ..Default::default()
            };
            let result = advance(&self.store, input).unwrap()?;
            self.climate.advance(&result);
            self.time_of_day = result.time_of_day;
            self.yaw = result.weather.yaw;
            Some(result)
        }

        fn schedule(&self) -> StormSchedule {
            let WeatherManager::Installed { schedule, .. } = self.climate.manager() else { unreachable!() };
            schedule
        }

        fn checkpoint(&self) -> Self {
            let bytes = self.climate.save(&self.store).unwrap();
            let store = Rc::new(WorldStore::new(World::new()));
            let saved = self.store.inspect(|world| world.saved_physics());
            store.update(|world| world.install_legacy_physics(saved));
            reseed(&store, seed(&self.store));
            let climate = Climate::install(&store, Some(&bytes)).unwrap();
            if saved.tick_time == 500. {
                store.update(|world| world.set_standalone_rate(3, 1.5));
            }
            assert_eq!(store.inspect(|world| world.saved_physics()), saved);
            assert_eq!(seed(&store), seed(&self.store));
            assert_eq!(climate.save(&store).unwrap(), bytes);
            Self { store, climate, time_of_day: self.time_of_day, yaw: self.yaw }
        }

        fn observation(&self) -> Vec<u32> {
            let mut values = Vec::new();
            self.climate.observe(&self.store, |word| values.push(word));
            values
        }
    }

    #[test]
    fn match_weather_resumes_at_early_and_late_checkpoint_ticks() {
        let mut live = Replay::start_at(238_000., 3073);
        let mut resumed = Replay::start_at(238_000., 3073);
        for tick in 1..=3073 {
            let left = live.tick().unwrap();
            let right = resumed.tick().unwrap();
            assert_eq!(left.weather.environment_ms, Some(238_000 + tick * 1000));
            assert_eq!(left.weather, right.weather);
            assert_eq!(live.schedule(), resumed.schedule());
            if matches!(tick, 8 | 12 | 24 | 1027 | 3072) {
                resumed = resumed.checkpoint();
                assert_eq!(live.observation(), resumed.observation());
            }
        }
        assert_eq!(live.observation(), resumed.observation());
        assert_eq!(
            live.store.inspect(|world| world.gameplay_seed()),
            resumed.store.inspect(|world| world.gameplay_seed())
        );
    }

    #[test]
    fn disabled_weather_keeps_its_deadline_until_the_first_enabled_tick() {
        let mut replay = Replay::start();
        let schedule = replay.schedule();
        let retired = set_weather(replay.store.as_ref(), false).unwrap();
        assert_eq!(retired.removed, [2, 1]);
        for _ in 0..3 {
            let result = replay.tick().unwrap();
            assert!(result.storms.is_none());
            assert_eq!(result.weather.environment_ms, None);
            assert_eq!(replay.schedule(), schedule);
        }
        set_weather(replay.store.as_ref(), true).unwrap();
        let result = replay.tick().unwrap();
        assert_eq!(result.weather.environment_ms, Some(2000));
        assert!(result.storms.unwrap().changes.is_empty());
        assert_eq!(replay.schedule().next_step, 3500);
    }

    #[test]
    fn admitted_ticks_resume_rain_and_snow_across_pending_and_moving_weather_checkpoints() {
        let mut live = Replay::start();
        let mut replay = Replay::start().checkpoint();
        for tick in 1..=100 {
            let left = live.tick().unwrap();
            let right = replay.tick().unwrap();
            let time = tick * 500;
            let due = tick % 3 == 2;
            assert_eq!(left.weather.environment_ms, due.then_some(time));
            assert_eq!(left.weather, right.weather);
            assert_eq!(live.time_of_day, replay.time_of_day);
            assert_eq!(live.schedule(), replay.schedule());
            let other = WeatherManager::Installed { manager: weather_key(55), schedule: StormSchedule::default() };
            assert_eq!(left.next_weather(other), other);
            assert_eq!(left.storms.is_some(), due);
            assert_eq!(right.storms.is_some(), due);
            if let (Some(a), Some(b)) = (left.storms, right.storms) {
                assert_eq!(a.schedule.next_step, time + 1500);
                assert_eq!(a.changes.len(), b.changes.len());
                if tick <= 5 {
                    assert_eq!(
                        a.changes.iter().map(|p| p.state.fields.kind).collect::<Vec<_>>(),
                        [StormKind::Snow, StormKind::Rain].map(Some)
                    );
                    assert!(a.changes.iter().all(|p| p.moved == (tick == 5)));
                }
                for (a, b) in a.changes.iter().zip(&b.changes) {
                    assert_eq!((a.handle, a.moved, a.expired), (b.handle, b.moved, b.expired));
                    assert_eq!(a.state.fields, b.state.fields);
                    assert_eq!(a.state.tiles, b.state.tiles);
                    assert_eq!(a.state.center, b.state.center);
                    assert_eq!(a.state.area.bounds(), b.state.area.bounds());
                    assert_eq!(a.state.path, b.state.path);
                    assert_eq!(a.output.intensity, b.output.intensity);
                }
            }
            assert_eq!(live.observation(), replay.observation());
            assert_eq!(
                live.store.inspect(|world| world.saved_physics()),
                replay.store.inspect(|world| world.saved_physics())
            );
            assert_eq!(seed(&live.store), seed(&replay.store));
            assert_eq!(live.store.update(World::take_outputs), replay.store.update(World::take_outputs));
            // First after request completion, then after a move on a non-due tick.
            if tick == 2 || tick == 6 {
                replay = replay.checkpoint();
                assert_eq!(live.schedule(), replay.schedule());
            }
        }
        assert_eq!(live.store.inspect(|world| world.saved_physics()).num_ticks_done, 100);
        assert_eq!(next_effect(&live.store), 3);
        assert_eq!(next_effect(&replay.store), 3);
        assert!(live.tick().is_none());
        assert!(replay.tick().is_none());
    }
}

fn next_effect(store: &WorldStore) -> u32 {
    store.update(|sim_world| {
        StormRoute { start: [2, 6], goal: [10, 6] }.footprint(store, StormKind::Rain.into(), sim_world).handle
    })
}

#[test]
fn weather_only_restore_preserves_retired_effects_and_never_rewinds_the_session() {
    let session = || {
        let session = Session::new();
        install_terrain(&session.store);
        session
    };
    let source = session();
    source.store.update(|world| world.storms.install_manager(weather_key(1)));
    let snow = StormState { fields: new_fields(StormKind::Snow), ..Default::default() };
    let effect = next_effect(&source.store);
    source.store.update(|world| world.storms.add_state(weather_key(1), effect as usize, snow));
    assert_eq!(next_effect(&source.store), 2); // No longer in the active list.
    let bytes = StormSchedule::default().checkpoint(&source.store, weather_key(1)).unwrap();
    assert!(bytes.starts_with(b"SH01"));

    let restored = session();
    restored.store.update(|sim_world| {
        StormSchedule::restore_checkpoint(&restored.store, weather_key(2), 3, &bytes, sim_world).unwrap()
    });
    assert_eq!(next_effect(&restored.store), 3);

    let advanced = session();
    for id in 1..=3 {
        assert_eq!(next_effect(&advanced.store), id);
    }
    advanced.store.update(|sim_world| {
        StormSchedule::restore_checkpoint(&advanced.store, weather_key(2), 3, &bytes, sim_world).unwrap()
    });
    assert_eq!(next_effect(&advanced.store), 4);

    let rejected = session();
    let mut invalid = bytes.clone();
    invalid[4..8].copy_from_slice(&1u32.to_le_bytes());
    assert!(rejected.store.update(|sim_world| StormSchedule::restore_checkpoint(
        &rejected.store,
        weather_key(2),
        3,
        &invalid,
        sim_world
    )
    .is_err()));
    rejected.store.update(|world| world.storms.install_manager(weather_key(9)));
    assert!(rejected.store.update(|sim_world| StormSchedule::restore_checkpoint(
        &rejected.store,
        weather_key(2),
        3,
        &bytes,
        sim_world
    )
    .is_err()));
    assert_eq!(next_effect(&rejected.store), 1);
}

#[test]
fn full_turn_restores_weather_and_projectile_effect_numbers_only_once() {
    use ee_sim::units::tick_driver::{offline::Server, WeatherManager};

    let live = Session::new();
    install_terrain(&live.store);
    live.store.update(World::start_offline_projectiles);
    live.store.update(|world| world.storms.install_manager(weather_key(1)));
    let snow = StormState { fields: new_fields(StormKind::Snow), ..Default::default() };
    let effect = next_effect(&live.store);
    live.store.update(|world| world.storms.add_state(weather_key(1), effect as usize, snow));
    assert_eq!(next_effect(&live.store), 2);
    let _ = live.store.update(World::take_outputs);
    let server = Server {
        weather: Some(WeatherManager::Installed { manager: weather_key(1), schedule: StormSchedule::default() }),
        ..Default::default()
    };
    let bytes = server.checkpoint_turn(&live.store).unwrap();
    let target = Session::new();
    install_terrain(&target.store);
    let restored =
        Server::restore_turn(&target.store, &bytes, Some((weather_key(2), StormSchedule::default().max_storms)))
            .unwrap();
    assert_eq!(restored.checkpoint_turn(&target.store).unwrap(), bytes);
    assert_eq!(next_effect(&target.store), 3);
}

#[test]
fn turn_rejects_a_different_storm_cap_before_changing_the_clock_or_rng() {
    use ee_sim::units::tick_driver::{offline::Server, WeatherManager};

    let live = Session::new();
    install_terrain(&live.store);
    live.store.update(World::start_offline_projectiles);
    let _ = live.store.update(World::take_outputs);
    live.store.update(|world| world.restore_gameplay_seed(438));
    live.store.update(|world| {
        world.install_legacy_physics(EeUnitsPhysicsSaved { ticks_to_process: 12, ..world.saved_physics() })
    });
    live.store.update(|world| world.storms.install_manager(weather_key(1)));
    let schedule = StormSchedule { max_storms: 0, ..Default::default() };
    let server =
        Server { weather: Some(WeatherManager::Installed { manager: weather_key(1), schedule }), ..Default::default() };
    let bytes = server.checkpoint_turn(&live.store).unwrap();
    let target = Session::new();
    install_terrain(&target.store);
    let before = target.store.inspect(World::checkpoint_clock).unwrap();
    assert!(Server::restore_turn(&target.store, &bytes, Some((weather_key(2), 3))).is_err());
    for cut in 1..=4 {
        assert!(Server::restore_turn(&target.store, &bytes[..bytes.len() - cut], Some((weather_key(2), 0))).is_err());
    }
    assert_eq!(target.store.inspect(World::checkpoint_clock).unwrap(), before);
    assert!(target.store.inspect(|world| world.storms.enabled_manager()).is_none());
    let restored = Server::restore_turn(&target.store, &bytes, Some((weather_key(2), 0))).unwrap();
    assert_eq!(restored.checkpoint_turn(&target.store).unwrap(), bytes);

    // Older turns ended immediately after the installed-manager tag.
    let mut legacy = bytes[..bytes.len() - 5].to_vec();
    legacy.push(2);
    let old = Session::new();
    install_terrain(&old.store);
    let restored = Server::restore_turn(&old.store, &legacy, Some((weather_key(3), 7))).unwrap();
    let Some(WeatherManager::Installed { schedule, .. }) = restored.weather else { panic!() };
    assert_eq!(schedule.max_storms, 7);
}

#[test]
fn portable_checkpoint_preserves_legacy_blocks_and_deferred_routes() {
    let origin = Session::new();
    let target = Session::new();
    install_terrain(&origin.store);
    install_terrain(&target.store);
    let env = origin.store.shared().environment.clone();
    origin.store.update(|world| world.storms.install_manager(weather_key(5)));
    let schedule = StormSchedule { max_storms: 7, next_step: 182, interval: 90, ..Default::default() };
    let mut state = StormState {
        fields: new_fields(StormKind::Rain),
        route: StormRoute { start: [2, 6], goal: [10, 6] },
        path: vec![[10, 6], [8, 6], [6, 6], [2, 6]],
        center: [2, 6],
        tiles: vec![[2, 6]],
        ..Default::default()
    };
    state.fields.state = 8;
    state.area.set(StormRect::at(state.center));
    let mut legacy = MemoryBuffer::new(128, true, 1);
    let records = [73, 5, 12].map(|effect| {
        origin.store.update(|world| world.storms.add_state(weather_key(5), effect as usize, state.clone()));
        StormRecord { effect, state: state.clone() }
    });
    save_storms(&mut legacy, records.into_iter()).unwrap();
    let mut fields = EeEnvironmentFields { environment: env, interval: schedule.interval, ..Default::default() };
    schedule.publish(&mut fields);
    fields.save_weather_fields(&mut legacy).unwrap();
    for _ in 0..3 {
        assert_eq!(save_footprint(&mut legacy, &state.tiles, state.center), Ok(()));
    }
    let bytes = schedule.checkpoint(&origin.store, weather_key(5)).unwrap();
    assert_eq!(bytes[0], 1);
    assert_eq!(&bytes[1..], legacy.contents());
    assert!(schedule.checkpoint(&origin.store, weather_key(6)).is_err());
    let mut loaded = target.store.update(|sim_world| {
        StormSchedule::restore_checkpoint(&target.store, weather_key(17), 7, &bytes, sim_world).unwrap()
    });
    assert_eq!(loaded, schedule);
    assert_eq!(loaded.checkpoint(&target.store, weather_key(17)).unwrap(), bytes);
    let deferred = target.store.inspect(|world| world.storms.storm_state(weather_key(17), 73)).unwrap();
    assert_eq!(deferred.request, None);
    assert_eq!(deferred.fields.state, 8);
    let started = target.advance(weather_key(17), 182, &mut loaded);
    assert_eq!(started.len(), 3);
    assert!(started.iter().all(|entry| entry.state.request.is_some() && entry.state.fields.state == 2));
}

#[test]
fn native_weather_binds_effect_footprints_by_id_before_starting_paths() {
    use ee_sim::app::storm::archive::NativeFootprint;
    let session = Session::new();
    install_terrain(&session.store);
    let mut native = MemoryBuffer::new(256, true, 1);
    let storms = [13, 52].map(|effect| {
        let mut state = StormState {
            fields: new_fields(StormKind::Snow),
            route: StormRoute { start: [2, 6], goal: [10, 6] },
            ..Default::default()
        };
        state.fields.state = 2;
        state.area.set(StormRect::at([6, 6]));
        StormRecord { state, effect }
    });
    save_storms(&mut native, storms.into_iter()).unwrap();
    let fields = EeEnvironmentFields {
        environment: session.store.shared().environment.clone(),
        next_step: 7001,
        interval: 550,
        wind: 0.25,
        wind_target: 0.125,
        wind_rate: 0.01,
        ..Default::default()
    };
    fields.save_weather_fields(&mut native).unwrap();
    let data = native.contents();
    let footprints = [
        NativeFootprint { effect: 52, center: [6, 6], tiles: &[[6, 6], [6, 7]] },
        NativeFootprint { effect: 13, center: [4, 6], tiles: &[[4, 6]] },
    ];
    let load = |bytes: &[u8], geometry: &[NativeFootprint<'_>]| {
        session.store.update(|sim_world| {
            StormSchedule::restore_native(&session.store, weather_key(7), true, 4, bytes, geometry, sim_world)
        })
    };
    session.store.update(|world| world.restore_gameplay_seed(0x87ae));
    assert!(load(data, &footprints[..1]).is_err());
    assert!(load(&data[..data.len() - 1], &footprints).is_err());
    assert!(session.store.inspect(|w| w.storms.enabled_manager()).is_none());
    let mut restored = load(data, &footprints).unwrap();
    assert!(load(data, &footprints).is_err());
    assert_eq!(session.store.inspect(|world| world.gameplay_seed()), 0x87ae);
    assert_eq!((restored.max_storms, restored.next_step, restored.interval), (4, 7001, 550));
    for shape in &footprints {
        let state = session.store.inspect(|w| w.storms.storm_state(weather_key(7), shape.effect as usize)).unwrap();
        assert_eq!(state.center, shape.center);
        assert_eq!(state.tiles, shape.tiles);
        assert_eq!((state.fields.state, state.request), (8, None));
    }
    let updates = session.advance(weather_key(7), 7001, &mut restored);
    assert_eq!(updates.len(), 2);
    assert!(updates.iter().all(|u| u.state.fields.state == 2 && u.state.request.is_some()));
}

#[test]
fn invalid_checkpoint_never_installs_partial_storms() {
    let origin = Session::new();
    let target = Session::new();
    install_terrain(&origin.store);
    install_terrain(&target.store);
    origin.store.update(|world| world.storms.install_manager(weather_key(7)));
    let state = StormState { fields: new_fields(StormKind::Snow), ..Default::default() };
    origin.store.update(|world| world.storms.add_state(weather_key(7), 11, state.clone()));
    let schedule = StormSchedule::default();
    let bytes = schedule.checkpoint(&origin.store, weather_key(7)).unwrap();
    origin.store.update(|world| world.storms.add_state(weather_key(7), 11, state));
    assert!(schedule.checkpoint(&origin.store, weather_key(7)).is_err());
    reseed(&target.store, 37);
    let mut bad_flag = bytes.clone();
    bad_flag[0] = 2;
    let mut path = bytes.clone();
    path[5..9].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut trailing = bytes.clone();
    trailing.push(1);
    for data in [&bad_flag[..], &path, &trailing, &bytes[..bytes.len() - 1]] {
        assert!(target.store.update(|sim_world| StormSchedule::restore_checkpoint(
            &target.store,
            weather_key(4),
            3,
            data,
            sim_world
        )
        .is_err()));
        assert_eq!(seed(&target.store), 37);
        assert!(target.store.inspect(|world| world.storms.enabled_manager()).is_none());
        assert!(target.store.inspect(|world| world.storms.storm_state(weather_key(4), 11)).is_none());
    }
    target.store.update(|sim_world| {
        StormSchedule::restore_checkpoint(&target.store, weather_key(4), 3, &bytes, sim_world).unwrap()
    });
    assert_eq!(target.store.inspect(|world| world.storms.enabled_manager()), Some(weather_key(4)));
    assert!(target.store.update(|sim_world| StormSchedule::restore_checkpoint(
        &target.store,
        weather_key(8),
        3,
        &bytes,
        sim_world
    )
    .is_err()));
    assert_eq!(target.store.inspect(|world| world.storms.enabled_manager()), Some(weather_key(4)));
}

#[test]
fn invalid_route_descriptors_leave_the_session_available_for_installation() {
    use ee_sim::app::storm::{StormContinent, StormSector, StormTerrain};
    use ee_sim::astar::continent_grid::TilePoint;
    let session = Session::new();
    for (grid, neighbors) in [(&[1; 143][..], &[][..]), (&[1; 144][..], &[2][..]), (&[0; 144][..], &[][..])] {
        let setup = StormTerrain {
            continents: &[StormContinent { category: ContinentCategory::Land, tiles: &[TilePoint { x: 2, y: 6 }] }],
            sectors: &[StormSector { center: [2, 6], location: [2, 6], kind: TileKind::Land, neighbors }],
            grid,
        };
        assert!(session.store.update(|world| setup.install(world)).is_err());
    }
    install_terrain(&session.store);
}

/// A directed chain takes more than one graph budget. The two storm
/// requests rotate in the queue at a different rate from the weather list.
#[path = "support/route.rs"]
mod route;

fn extended_route(changed: bool) -> Session {
    let session = Session::new();
    route::install(&session.store, changed);
    session
}

fn advance_paths(session: &Session) {
    route::advance(&session.store)
}

#[test]
fn partially_expanded_storms_resume_the_shared_graph_budget_in_queue_order() {
    let live = extended_route(false);
    live.store.update(|world| world.storms.install_manager(weather_key(1)));
    let mut schedule = StormSchedule::default();
    for (effect, kind) in [(33, StormKind::Rain), (22, StormKind::Snow)] {
        let mut state = StormState {
            fields: new_fields(kind),
            route: StormRoute { start: [0, 0], goal: [11, 11] },
            ..Default::default()
        };
        live.store.update(|sim_world| state.begin(&live.store, vec![[0, 0]], sim_world));
        live.store.update(|world| world.storms.add_state(weather_key(1), effect, state));
    }
    let first = schedule.checkpoint(&live.store, weather_key(1)).unwrap();
    advance_paths(&live);
    let bytes = schedule.checkpoint(&live.store, weather_key(1)).unwrap();
    assert_ne!(bytes, first);
    let changed = extended_route(true);
    assert!(changed.store.update(|sim_world| StormSchedule::restore_checkpoint(
        &changed.store,
        weather_key(2),
        3,
        &bytes,
        sim_world
    )
    .is_err()));
    assert!(changed.store.inspect(|world| world.storms.enabled_manager()).is_none());

    let restored = extended_route(false);
    reseed(&restored.store, seed(&live.store));
    let mut invalid = bytes.clone();
    let at = invalid.len() - 4;
    invalid[at..].copy_from_slice(&499i32.to_le_bytes());
    assert!(restored.store.update(|sim_world| StormSchedule::restore_checkpoint(
        &restored.store,
        weather_key(2),
        3,
        &invalid,
        sim_world
    )
    .is_err()));
    assert!(restored.store.inspect(|world| world.storms.enabled_manager()).is_none());
    let mut resumed = restored.store.update(|sim_world| {
        StormSchedule::restore_checkpoint(&restored.store, weather_key(2), 3, &bytes, sim_world).unwrap()
    });
    let mut done = false;
    for tick in 1..=16 {
        assert_eq!(
            schedule.checkpoint(&live.store, weather_key(1)).unwrap(),
            resumed.checkpoint(&restored.store, weather_key(2)).unwrap()
        );
        advance_paths(&live);
        advance_paths(&restored);
        let a = live.advance(weather_key(1), tick, &mut schedule);
        let b = restored.advance(weather_key(2), tick, &mut resumed);
        assert_eq!(a.len(), b.len());
        for (original, replay) in a.iter().zip(&b) {
            assert_eq!(original.handle, replay.handle);
            assert_eq!(original.state.fields, replay.state.fields);
            assert_eq!(original.state.path, replay.state.path);
            assert_eq!(original.state.request.is_none(), replay.state.request.is_none());
        }
        assert_eq!(seed(&live.store), seed(&restored.store));
        if a.iter().all(|entry| entry.state.request.is_none()) {
            done = true;
            break;
        }
    }
    assert!(done);

    // When path updates finish before the next weather sweep, the archived
    // state is still 2 but there is no queue left to resume. The pre-existing
    // checkpoint format must continue to represent this case.
    let ready = extended_route(false);
    ready.store.update(|sim_world| {
        StormSchedule::restore_checkpoint(&ready.store, weather_key(3), 3, &bytes, sim_world).unwrap()
    });
    for _ in 0..16 {
        advance_paths(&ready);
    }
    let completed = StormSchedule::default().checkpoint(&ready.store, weather_key(3)).unwrap();
    assert_eq!(&bytes[..completed.len()], completed);
    assert!(completed.len() < bytes.len());
    let restored = extended_route(false);
    let mut schedule = restored.store.update(|sim_world| {
        StormSchedule::restore_checkpoint(&restored.store, weather_key(4), 3, &completed, sim_world).unwrap()
    });
    let results = restored.advance(weather_key(4), 1, &mut schedule);
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|p| p.state.fields.state == 3 && p.state.request.is_none() && p.state.path.len() > 90));
}

fn independent_graph(store: &WorldStore, goal: (i32, i32)) -> PathRequestId {
    use ee_sim::astar::{pm, request::EePathAsgFlags};
    store.update(|sim_world| {
        pm::call(
            store,
            pm::PathCall::RequestPath {
                from: (0, 0),
                to: goal,
                player: ee_sim::ids::PlayerId::new(1).unwrap().into(),
                flags: EePathAsgFlags { player: 1, flags: [true; 17] },
                kind: MachineType::LAND,
                revs: 500,
                modifier: None,
                unlimited: false,
            },
            sim_world,
        )
        .request()
        .unwrap()
    })
}

#[test]
fn mixed_graph_checkpoint_preserves_owners_completed_results_and_rotation() {
    use ee_sim::astar::request::take_completed;
    let live = extended_route(false);
    live.store.update(|world| world.storms.install_manager(weather_key(7)));
    let long = independent_graph(&live.store, (11, 11));
    let mut rain = StormState {
        fields: new_fields(StormKind::Rain),
        route: StormRoute { start: [0, 0], goal: [11, 11] },
        ..Default::default()
    };
    live.store.update(|sim_world| rain.begin(&live.store, vec![[0, 0]], sim_world));
    live.store.update(|world| world.storms.add_state(weather_key(7), 11, rain));
    let short = independent_graph(&live.store, (0, 1));
    let schedule = StormSchedule::default();
    advance_paths(&live);
    assert!(schedule.checkpoint(&live.store, weather_key(7)).is_err());
    assert!(schedule.checkpoint_with_requests(&live.store, weather_key(7), &[(10, short)]).is_err());
    assert!(schedule.checkpoint_with_requests(&live.store, weather_key(7), &[(10, long), (10, short)]).is_err());
    assert!(schedule.checkpoint_with_requests(&live.store, weather_key(7), &[(10, long), (11, long)]).is_err());

    // Keys are scoped to external owners and can coincide with effect IDs.
    let owners = [(45, short), (11, long)];
    let bytes = schedule.checkpoint_with_requests(&live.store, weather_key(7), &owners).unwrap();
    let other = extended_route(false);
    assert!(other.store.update(|sim_world| StormSchedule::restore_checkpoint(
        &other.store,
        weather_key(1),
        3,
        &bytes,
        sim_world
    )
    .is_err()));
    let (loaded, handles) = other.store.update(|sim_world| {
        StormSchedule::restore_checkpoint_with_requests(&other.store, weather_key(1), 3, &bytes, sim_world).unwrap()
    });
    assert_eq!(handles.len(), 2);
    let restored = [(11, handles[&11]), (45, handles[&45])];
    assert_eq!(bytes, loaded.checkpoint_with_requests(&other.store, weather_key(1), &restored).unwrap());
    for _ in 0..16 {
        advance_paths(&live);
        advance_paths(&other);
        assert_eq!(
            schedule.checkpoint_with_requests(&live.store, weather_key(7), &owners).unwrap(),
            loaded.checkpoint_with_requests(&other.store, weather_key(1), &restored).unwrap()
        );
    }
    for (key, handle) in owners {
        let a = live.store.update(|world| take_completed(world, handle)).unwrap();
        let b = other.store.update(|world| take_completed(world, handles[&key])).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.len() > 90, key == 11);
    }
    assert_eq!(
        schedule.checkpoint(&live.store, weather_key(7)).unwrap(),
        loaded.checkpoint(&other.store, weather_key(1)).unwrap()
    );
}

#[test]
fn match_archive_resumes_rain_and_snow_during_search_and_after_motion() {
    use ee_sim::{
        ids::PlayerId,
        units::tick_driver::{
            offline::{MatchArchive, MatchSections, MatchUnits, Roster, Seat, Server, Turn},
            WeatherManager,
        },
    };

    let live = Rc::new(extended_route(false).store);
    let seat = Seat::human(PlayerId::new(1).unwrap());
    let roster = Roster { seats: vec![seat], teams: vec![] };
    live.update(|world| roster.install(world)).unwrap();
    live.update(|world| {
        world.set_standalone_rate(1, 1.);
        world.install_legacy_physics(EeUnitsPhysicsSaved { ticks_to_process: 96, ..world.saved_physics() })
    });
    reseed(&live, 27);
    live.update(|world| world.storms.install_manager(weather_key(1)));
    // Keep both storms above the 45-tile dissipation threshold so each
    // follows the long route across several 15-second movement deadlines.
    for kind in [StormKind::Rain, StormKind::Snow] {
        let route = StormRoute { start: [0, 0], goal: [11, 11] };
        let handle = live.update(|sim_world| route.footprint(live.as_ref(), kind.into(), sim_world).handle);
        let mut state = StormState { fields: new_fields(kind), route, ..Default::default() };
        live.update(|sim_world| {
            state.begin(live.as_ref(), (0..7).flat_map(|x| (0..7).map(move |y| [x, y])).collect(), sim_world)
        });
        live.update(|world| world.storms.add_state(weather_key(1), handle as usize, state));
    }
    let schedule = StormSchedule { interval: 1000, ..Default::default() };
    let mut running =
        Server { weather: Some(WeatherManager::Installed { manager: weather_key(1), schedule }), ..Default::default() };
    let save = |store: &WorldStore, server: &Server| {
        let sections = MatchSections { terrain: true, units: MatchUnits::All, round: None, ai: false };
        MatchArchive::save(store, server, sections).unwrap()
    };
    let reload = |bytes: &[u8], manager| {
        let mut archive = MatchArchive::decode(bytes).unwrap();
        let mut world = World::new();
        archive.roster.install(&mut world).unwrap();
        archive.install_terrain_and_units(&mut world).unwrap();
        let store = Rc::new(WorldStore::new(world));
        let server = archive.restore_turn(&store, Some((manager, schedule.max_storms))).unwrap();
        assert_eq!(save(&store, &server), bytes);
        (store, server)
    };

    // The first physics tick spends part of the shared graph budget. No
    // direct path calls or clock and RNG copies participate in either reload.
    let first = running.step(&live, None, Turn::default()).tick.unwrap().unwrap().storms.unwrap();
    assert_eq!(first.changes.len(), 2);
    assert!(first.changes.iter().all(|entry| entry.state.request.is_some()));
    let bytes = save(&live, &running);
    assert!(bytes.windows(4).any(|tag| tag == b"SP01"));
    let (mut replay, mut resumed) = reload(&bytes, weather_key(2));
    let mut moves = [0; 2];
    let mut reloaded = false;
    for tick in 2..=96 {
        let a = running.step(&live, None, Turn::default());
        let b = resumed.step(&replay, None, Turn::default());
        assert_eq!(a.outputs, b.outputs, "ordered outputs at tick {tick}");
        let a = a.tick.unwrap().unwrap();
        let b = b.tick.unwrap().unwrap();
        assert_eq!(a.weather, b.weather);
        let left = a.storms.unwrap();
        let right = b.storms.unwrap();
        assert_eq!(left.schedule, right.schedule);
        assert_eq!(left.changes.len(), right.changes.len());
        for (x, y) in left.changes.iter().zip(&right.changes) {
            assert_eq!((x.handle, x.moved, x.expired), (y.handle, y.moved, y.expired));
            assert_eq!(x.state.center, y.state.center);
            assert_eq!(x.state.tiles, y.state.tiles);
            assert_eq!(x.state.path, y.state.path);
            if x.moved {
                moves[x.handle - 1] += 1;
            }
        }
        assert_eq!(running.checkpoint_turn(&live).unwrap(), resumed.checkpoint_turn(&replay).unwrap(), "tick {tick}");
        if !reloaded && moves.iter().all(|&n| n > 0) {
            (replay, resumed) = reload(&save(&replay, &resumed), weather_key(3));
            reloaded = true;
        }
    }
    assert!(reloaded && moves.iter().all(|&n| n >= 2));
    assert_eq!(save(&live, &running), save(&replay, &resumed));
    assert_eq!(next_effect(&live), next_effect(&replay));
}

#[test]
fn first_native_tick_always_turns_the_wind_but_only_enabled_due_weather_rolls() {
    use ee_sim::units::tick_driver::{CivilizationInputs, TickDriver, WeatherManager};
    for (enabled, deadline, due) in [(false, 0, false), (true, 1501, false), (true, 1500, true)] {
        let session = Session::new();
        install_terrain(&session.store);
        session.store.update(|world| {
            world.install_legacy_physics(EeUnitsPhysicsSaved {
                game_clock: 1000.,
                ticks_to_process: 1,
                time_of_day_runs: true,
                time_of_day_step: 0.125,
                ..world.saved_physics()
            });
        });
        let mut file = MemoryBuffer::new(128, true, 1);
        save_storms(&mut file, std::iter::empty()).unwrap();
        EeEnvironmentFields {
            next_step: deadline,
            interval: 2000,
            wind: 1.25e-6,
            wind_target: 1.25e-6,
            ..Default::default()
        }
        .save_weather_fields(&mut file)
        .unwrap();
        reseed(&session.store, 8);
        let schedule = session.store.update(|sim_world| {
            StormSchedule::restore_native(&session.store, weather_key(1), enabled, 3, file.contents(), &[], sim_world)
                .unwrap()
        });
        let manager = WeatherManager::Installed { manager: weather_key(1), schedule };
        let tick = TickDriver::begin(&session.store, 0).unwrap();
        let (resources, _) =
            session.store.update(|sim_world| tick.civilization(CivilizationInputs::default(), sim_world));
        let (storms, weather) = session
            .store
            .update(|sim_world| resources.after_civilization(sim_world).weather(0.5, 0., Some(manager), sim_world));
        let mut expected = URandom::new(8);
        expected.generate(); // tick
        let yaw = (expected.generate() * 2. - 1.) * 500. * 0.005;
        assert_eq!(weather.yaw, yaw);
        assert_eq!(weather.daylight, Some(0.5 + (0.125 + 0.5 * 0.0016666667)));
        assert_eq!(weather.environment_ms, due.then_some(1500));
        assert_eq!(seed(&session.store), expected.seed);
        let (_paths, update) = session.store.update(|sim_world| storms.advance_storms(sim_world));
        assert_eq!(update.is_some(), due);
        if let Some(update) = update {
            assert!(expected.generate() < 0.19);
            expected.generate(); // successful rain roll
            assert_eq!(update.schedule.target, expected.generate_range(1.25e-6, 1.4285714e-6));
            assert_eq!(update.schedule.next_step, 4500);
        }
        assert_eq!(seed(&session.store), expected.seed);
    }
}
