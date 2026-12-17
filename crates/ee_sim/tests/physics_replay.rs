//! Check the standalone physics fixture against connected delivery and
//! independent expectations for the clock, RNG, units, and event order.
#[path = "../examples/support/physics.rs"]
mod physics;
use ee_base::random::RandomStream;
use ee_sim::app::{active::StepList, active_ffi::active_set_list_in};
use ee_sim::ids::PlayerId;
use ee_sim::units::physics_tick::CivNotice;
use ee_sim::units::tick_driver::{CivilizationInputs, TickDriver};
use ee_sim::world::effects::EffectHandle;
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::world::Player;
use ee_sim::World;
use physics::{Driver, Event, AMBIENT, DECAY_MS, TICKS};

#[test]
fn standalone_and_connected_ticks_match_through_a_mid_fire_reload() {
    let mut connected = Driver::new(123);
    let mut standalone = Driver::new(123);
    let mut unrelated = Driver::new(456);
    let draws = RandomStream::default();
    draws.set_seed(123);
    let mut yaw = 0.;
    let mut stock = 0;
    let [first, second] = AMBIENT;
    let mut remaining = DECAY_MS;
    for n in 1..=TICKS {
        let expected = connected.step(true);
        let other = unrelated.step(false);
        assert_ne!(expected.seed, other.seed);
        let actual = standalone.step(false);
        assert_eq!(actual, expected, "tick {n}");
        assert_eq!(actual.clock.mNumTicksDone, n);
        let paused = (6..9).contains(&n);
        if paused {
            assert_eq!(actual.order, [second]);
        } else {
            assert_eq!(actual.order, if n < 6 { AMBIENT } else { [second, first] });
            remaining[0] = (remaining[0] - 1000).max(0);
        }
        remaining[1] -= 1000;
        assert_eq!(actual.timers, remaining);
        // Arena and player always retain the unit. The active set and
        // update list each retain it once more while it is stepping.
        assert_eq!(actual.holders, [if paused { 2 } else { 4 }, 4]);
        assert_eq!(actual.heal_ms, 10_000. - (n % 10) as f32 * 1000.);
        assert_eq!(actual.weather.environment_ms, (n % 7 == 2).then_some(238_000 + n * 1000));
        if n == 1 {
            assert_eq!(actual.weather.daylight, None);
            assert_ne!(actual.weather.wind, other.weather.wind);
        } else if n == 2 {
            assert_eq!(actual.weather.daylight, Some(0.));
        }
        assert_eq!(actual.area_due, n.is_multiple_of(2));
        assert_eq!(actual.shift_due, n.is_multiple_of(4));
        assert_eq!(actual.resources_due, n == 26);
        let notice = match n {
            3 | 33 => Some(CivNotice::Warning),
            63 => Some(CivNotice::Expired),
            _ => None,
        };
        assert_eq!(actual.civ.notice, notice);
        // Preserve the previous host's draw order independently of both drivers.
        let tick_draw = ee_base::math::um::lrintf(draws.generate());
        assert_eq!(actual.clock.mTickRandom, tick_draw);
        let (angle, wind) = actual.clock.advance_wind(yaw, &draws);
        assert_eq!((actual.weather.yaw, actual.weather.wind), (angle, wind));
        yaw = angle;
        stock += draws.generate_int(10, 20) - if actual.area_due { 12 } else { 0 };
        assert_eq!(actual.stock, stock);
        assert_eq!(actual.seed, draws.seed());
        if n == 24 {
            assert_eq!(actual.events, [Event::Ignite(0, EffectHandle(5)), Event::Ignite(1, EffectHandle(6))]);
            standalone = Driver::restore(standalone.checkpoint(&actual));
        } else if n == 25 {
            assert_eq!(actual.events, [Event::Finish(EffectHandle(6)), Event::Finish(EffectHandle(5))]);
        }
    }
    assert!(TickDriver::begin(&standalone.store, 99_000).is_none());
}

#[test]
fn restored_units_step_backwards_through_the_saved_order() {
    use std::fs::{self, File};
    use std::io::BufWriter;
    struct TraceFile(std::path::PathBuf);
    impl Drop for TraceFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let path = std::env::temp_dir().join(format!("ee-physics-{}-ustm", std::process::id()));
    let file = File::create_new(&path).unwrap();
    let trace = TraceFile(path);
    let mut original = Driver::new(123);
    for _ in 1..24 {
        original.step(true);
    }
    let checkpoint = original.step(true);
    assert_eq!(checkpoint.order, [AMBIENT[1], AMBIENT[0]]);
    let mut restored = Driver::restore(original.checkpoint(&checkpoint));
    // Finish the saved fire before tracing a tick with only unit updates.
    let before = restored.step(false);

    // The USTM digest exposes actual call order even though independent
    // timers would end with the same values in either traversal direction.
    let tag = u32::from_le_bytes(*b"USTM");
    let shared = restored.store.shared();
    shared.recording.attach(BufWriter::new(file), &[]).unwrap();
    shared.recording.only(&[tag]);
    let frame = restored.step(false);
    shared.recording.flush().unwrap();
    drop(shared);
    drop(restored);
    let bytes = fs::read(&trace.0).unwrap();

    // The rotting leaf records kind, unit ID, previous time, tick and new time.
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for (i, id) in AMBIENT.into_iter().enumerate() {
        let words = [5, id, before.timers[i] as u32, 1000, frame.timers[i] as u32];
        for byte in words.into_iter().flat_map(u32::to_le_bytes) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    }
    let mut payload = Vec::from(before.clock.mNumTicksDone.to_le_bytes());
    payload.extend(2_u32.to_le_bytes());
    payload.extend(hash.to_le_bytes());
    assert_eq!(bytes, ee_sim::app::capture::record_bytes(tag, &payload));
}

#[test]
fn restored_computer_can_scan_before_collection_without_a_game_driver() {
    use ee_sim::ai::next_game::schedule::Tick;

    let mut world = World::new();
    let slot = PlayerId::new(1).unwrap();
    world.set_player(slot, Box::new(Player::new()));
    assert!(Tick::begin_in(&world, 10_000, false, &7).is_none());

    // A restored computer can already have micro work before the published
    // roster gets rebuilt. With no VM, its scan finishes in a single edit.
    let mut restored = World::new();
    let mut seat = Box::new(Player::new_computer());
    seat.rts.mPlayerID = 1;
    restored.set_player(slot, seat);
    let tick = Tick::begin_in(&restored, 10_000, true, &7).expect("unscheduled computer");
    assert!(tick.trace_line().is_none());
    let mut run = tick.start(None);
    assert!(Tick::begin_in(&world, 11_000, false, &8).is_none());
    assert!(!run.advance_in(&mut restored));
    assert!(Tick::begin_in(&restored, 11_000, false, &8).is_some());
}

#[test]
fn empty_and_missing_slots_commit_one_tick_without_an_extra_unit_phase() {
    use ee_sim::units::player_tick::PlayerTick;
    use std::sync::atomic::Ordering;

    let store = WorldStore::new(World::new());
    let shared = store.shared();
    store.update(|world| world.collision_settings.set_unit(16));
    let tick = PlayerTick { game_time: 0, elapsed: 0.0, tick_ms: 16 };
    for (expected_ticks, ids) in [(1, &[][..]), (2, &AMBIENT[..])] {
        store.update(|world| active_set_list_in(world, StepList::Update, ids));
        shared.stepping_unit.store(42, Ordering::Relaxed);
        let mut updates = tick.update_units(None);
        let mut phases = 0;
        while let Some(phase) = updates.run(&store) {
            store.update(|world| phase.prepare(world));
            phases += 1;
        }
        updates.finish().unwrap();
        assert_eq!(phases, ids.len().max(1));
        assert_eq!(store.inspect(World::tick_count), expected_ticks);
        assert_eq!(shared.stepping_unit.load(Ordering::Relaxed), 0);
    }
}

#[test]
fn shared_tick_reads_shift_after_area_and_publishes_completion_last() {
    let store = WorldStore::new(World::new());
    store.update(|world| ee_sim::astar::pm::install(world, |_, _| panic!("no queued paths")));
    let shared = store.shared();
    shared.clock.set_rate(2, 1.);
    shared.clock.update(|clock| {
        clock.mTicksToProcess = 1;
        clock.mAreaEffectsClock = 1800.;
        clock.mShiftModeClock = 0.;
    });
    let tick = TickDriver::begin(&store, 1).unwrap();
    let (resources, _) = tick.civilization(CivilizationInputs::default());
    let (paths, _) = resources.after_civilization().weather(0., 0., None);
    let area = paths.after_weather();
    assert!(area.area_due);
    assert!(ee_sim::astar::pm::PathUpdate::begin(&store).is_some(), "path queues still held during area check");
    assert_eq!(shared.clock.saved().mAreaEffectsClock, 300.);
    assert_eq!(shared.clock.saved().mShiftModeClock, 0.);
    shared.clock.update(|clock| clock.mShiftModeClock = 3700.);
    let players = area.after_area();
    assert!(players.shift_due);
    assert_eq!(shared.clock.saved().mShiftModeClock, 200.);
    assert_eq!(store.inspect(World::tick_count), 0);
    let (completion, capture) = players.update_units(None);
    capture.unwrap();
    assert_eq!(store.inspect(World::tick_count), 1);
    assert_eq!(shared.clock.saved().mNumTicksDone, 0);
    completion.finish(10);
    assert_eq!(shared.clock.saved().mNumTicksDone, 1);
    assert!(TickDriver::begin(&store, 11).is_none());
}

#[test]
fn terminal_tick_consumes_the_draw_without_admitting_active_units() {
    use ee_sim::app::active_ffi::active_list_in;
    let store = WorldStore::new(World::new());
    store.update(|world| active_set_list_in(world, StepList::Activate, &AMBIENT));
    let shared = store.shared();
    shared.clock.set_rate(2, 1.);
    shared.clock.update(|clock| {
        clock.mTicksToProcess = 1;
        clock.mGameOver = true;
    });
    let seed = shared.random.seed();
    assert!(TickDriver::begin(&store, 7).is_none());
    assert_ne!(shared.random.seed(), seed);
    assert_eq!(shared.clock.saved().mTicksToProcess, 0);
    assert_eq!(store.inspect(|world| active_list_in(world, StepList::Activate)), AMBIENT);
    assert_eq!(store.inspect(World::tick_count), 0);
}

#[test]
fn civil_and_weather_boundaries_resample_the_clock_in_the_admitted_session() {
    // Each session has the same immutable 264-second deadline. Delivering
    // the first server notice moves only its own clock to that deadline.
    let first = Driver::new(37);
    let other = Driver::new(37);
    for driver in [&first, &other] {
        driver.store.shared().clock.update(|clock| clock.mGameClock = 240_000.);
    }
    let shared = first.store.shared();
    let untouched = other.store.shared();
    let seed = untouched.random.seed();
    let tick = TickDriver::begin(&first.store, 5).unwrap();
    assert_eq!(tick.clock_ms(), 241_000.);
    assert!(tick.civilization_pending());
    let mut observer = Player::new();
    observer.rts.mObserverMode = true;
    let (resources, notice) =
        tick.civilization(CivilizationInputs { server: true, local: Some(&observer), ..Default::default() });
    assert!(!notice.blink);
    assert_eq!(notice.notice, Some(CivNotice::Warning));
    assert!(shared.clock.saved().mResourceTimerPending);
    shared.clock.update(|clock| clock.mGameClock = 264_000.);
    let weather = resources.after_civilization();
    assert!(weather.resources_due);
    assert!(!weather.manufacturing_notice(4, None));
    assert!(!shared.clock.saved().mResourceTimerPending);
    shared.clock.update(|clock| clock.mGameTime = 265_000);
    let (paths, result) = weather.weather(0., 0., Some(265_000));
    assert_eq!(result.environment_ms, Some(265_000));
    let (completion, capture) = paths.after_weather().after_area().update_units(None);
    capture.unwrap();
    completion.finish(10);
    assert_eq!(untouched.random.seed(), seed);
    assert_eq!(untouched.clock.saved().mGameClock, 240_000.);
    assert!(untouched.clock.saved().mResourceTimerPending);

    let tick = TickDriver::begin(&other.store, 5).unwrap();
    let (resources, timer) =
        tick.civilization(CivilizationInputs { server: true, scenario_game: true, ..Default::default() });
    assert_eq!(timer.notice, None);
    assert!(!untouched.clock.saved().mCivTimerRuns);
    let weather = resources.after_civilization();
    assert!(!weather.resources_due);
    let (paths, result) = weather.weather(0., 0., Some(265_000));
    assert_eq!(result.environment_ms, None);
    let (completion, capture) = paths.after_weather().after_area().update_units(None);
    capture.unwrap();
    completion.finish(10);
}
