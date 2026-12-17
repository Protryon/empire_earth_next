//! Standalone clock sections resume the same draws and timed work without
//! a published physics worker or a second rate configuration.
use ee_sim::units::physics_tick::PhysicsTick;
use ee_sim::{world::restore::Restorable, World};

#[test]
fn resumes_debt_and_timer_phase_with_independent_random_streams() {
    let mut live = World::new();
    let mut other = World::new();
    live.shared.clock.set_standalone_rate(3, 1.125);
    live.shared.random.set_seed(0);
    live.shared.effect_random.set_random_seed(987);
    live.shared.effect_random.jitter().seed = 456;
    live.shared.clock.update(|s| {
        s.mCurrentTick = 52;
        s.mNumTicksDone = 50;
        s.mTicksToProcess = 2;
        s.mTickRandom = -37;
        s.mF84 = -0.;
        s.mGameClock = 18200.625;
        s.mGameTime = 18200;
        s.mShiftModeClock = 3700.;
        s.mAreaEffectsClock = 1450.;
        s.mTimeOfDayStep = -0.002;
        s.mLD4 = -90;
        s.mAutoSaveClock = 781;
        s.mGameStarted = true;
        s.mBE2 = true;
        s.mBE7 = true;
        s.mCivTimerRuns = true;
        s.mCivTimerFirstWarning = true;
        s.mResourceTimerPending = true;
    });
    let image = live.checkpoint_clock().unwrap();
    other.shared.clock.set_presentation_ms(100);
    other.restore_clock(&image).unwrap();
    assert!(other.shared.clock.snapshot().is_none());
    assert_eq!(other.shared.clock.presentation_ms(), 100);
    assert_eq!(other.shared.random.seed(), 0);
    assert_eq!(other.shared.clock.saved(), live.shared.clock.saved());
    assert_eq!(other.checkpoint_clock().unwrap(), image);
    // EECL v1 stores the pending start as the second of nine trailing flags.
    assert_eq!(image[image.len() - 8], 1);
    for (shift_due, game_started) in [(true, true), (false, false)] {
        let tick = |world: &mut World| {
            let session = &world.shared;
            assert!(PhysicsTick::begin(session, 3).is_some());
            session.clock.update(|saved| {
                assert_eq!(saved.shift_check_due(), shift_due);
                assert_eq!(saved.area_check_due(), !shift_due);
            });
            assert_eq!(world.finish_physics_tick(9), game_started);
            (world.shared.effect_random.random(), world.shared.effect_random.jitter().generate())
        };
        assert_eq!(tick(&mut live), tick(&mut other));
        let restored = other.checkpoint_clock().unwrap();
        assert_eq!(restored[image.len() - 8], 0);
        assert_eq!(restored, live.checkpoint_clock().unwrap());
    }
    assert!(PhysicsTick::begin(&other.shared, 0).is_none());
    live.shared.clock.update(|s| s.mGameOver = true);
    assert!(!other.shared.clock.saved().mGameOver);
    other.restore_clock(&live.checkpoint_clock().unwrap()).unwrap();
    assert!(other.shared.clock.saved().mGameOver);
}

#[test]
fn invalid_images_and_staged_loads_leave_clock_and_seeds_untouched() {
    let source = World::new();
    assert!(source.checkpoint_clock().is_err());
    source.shared.clock.set_standalone_rate(16, 1.);
    source.shared.random.set_seed(9);
    source.shared.effect_random.set_random_seed(10);
    source.shared.effect_random.jitter().seed = 11;
    let bytes = source.checkpoint_clock().unwrap();
    let mut target = World::new();
    target.shared.clock.set_standalone_rate(2, 0.75);
    let before = target.checkpoint_clock().unwrap();
    for len in 0..bytes.len() {
        assert!(target.restore_clock(&bytes[..len]).is_err());
    }
    for position in [4, bytes.len() - 1] {
        let mut bad = bytes.clone();
        bad[position] = 2;
        assert!(target.restore_clock(&bad).is_err());
    }
    let mut bad = bytes.clone();
    bad[5..9].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(target.restore_clock(&bad).is_err());
    let mut long = bytes.clone();
    long.push(0);
    assert!(target.restore_clock(&long).is_err());
    assert_eq!(target.checkpoint_clock().unwrap(), before);
    let rejected = |target: &mut World| {
        assert!(target.checkpoint_clock().is_err());
        assert!(target.restore_clock(&bytes).is_err());
    };
    target.shared.clock.publish();
    rejected(&mut target);
    target.set_loaded_seed(Some(19));
    target.retire_clock();
    target.restore_loaded_seed();
    assert_eq!(target.checkpoint_clock().unwrap(), before);
    target.set_loaded_seed(Some(27));
    rejected(&mut target);
    target.restore_loaded_seed();
    assert_eq!(target.shared.random.seed(), 27);
    target.shared.random.set_seed(1);
    target.fixups.restore_tick(100, 200);
    rejected(&mut target);
    target.abandon_load();
    target.restorables.push(Restorable::Effects(7));
    rejected(&mut target);
    target.abandon_load();
    assert_eq!(target.checkpoint_clock().unwrap(), before);
}

#[test]
fn turn_checkpoint_keeps_the_next_daylight_action_and_owed_tick() {
    use ee_sim::{
        netmsg::bodies::DaylightCommand,
        units::tick_driver::{
            offline::{Server, Turn},
            WeatherManager,
        },
        world::game_hooks::WorldStore,
    };
    use std::sync::Arc;
    let live = Arc::new(WorldStore::default());
    let session = live.shared();
    session.clock.set_standalone_rate(4, 1.);
    session.random.set_seed(42);
    session.clock.update(|s| {
        s.mCurrentTick = 17;
        s.mNumTicksDone = 16;
        s.mTicksToProcess = 1;
        s.mAreaEffectsClock = 350.;
    });
    live.update(ee_sim::World::start_offline_projectiles);
    let mut reference = Server {
        weather: Some(WeatherManager::ClockOnly { deadline: 20_000 }),
        yaw: 0.75,
        time_of_day: 0.17,
        ..Default::default()
    };
    reference.cursor.selection[1] = 19;
    reference.cursor.processed = 14;
    reference.cursor.pending_daylight.push(DaylightCommand::Snap);
    let settings = ee_sim::units::tick::CollisionSettings::from_saved(51, 6).unwrap();
    live.update(|w| w.restore_collision(settings, std::num::NonZeroU32::new(7).unwrap()));
    let bytes = reference.checkpoint_turn(&live).unwrap();
    let legacy = [b"EETR\x01".as_slice(), &bytes[17..]].concat();
    let old = WorldStore::default();
    Server::restore_turn(&old, &legacy, None).unwrap();
    old.inspect(|w| assert_eq!(w.collision_settings, Default::default()));
    for (at, bad) in [(9, 16_u32), (13, 0)] {
        let mut invalid = bytes.clone();
        invalid[at..at + 4].copy_from_slice(&bad.to_le_bytes());
        assert!(Server::restore_turn(&WorldStore::default(), &invalid, None).is_err());
    }
    let restored = Arc::new(WorldStore::default());
    for cut in 0..bytes.len() {
        assert!(Server::restore_turn(&restored, &bytes[..cut], None).is_err());
    }
    assert!(Server::restore_turn(&restored, &bytes, Some((1, 4))).is_err());
    let mut resumed = Server::restore_turn(&restored, &bytes, None).unwrap();
    restored.inspect(|w| assert_eq!((w.collision_settings, w.collision_period()), (settings, 7)));
    assert_eq!(resumed.checkpoint_turn(&restored).unwrap(), bytes);
    for (driver, store) in [(&mut reference, &live), (&mut resumed, &restored)] {
        let step = driver.step(store, None, Turn::default());
        assert!(step.tick.unwrap().is_some());
        assert!(step.outputs.is_empty());
        assert_eq!(store.shared().clock.saved().mTicksToProcess, 0);
        assert!(driver.cursor.pending_daylight.is_empty());
        assert_eq!(driver.time_of_day, 0.35);
    }
    assert_eq!(reference.checkpoint_turn(&live).unwrap(), resumed.checkpoint_turn(&restored).unwrap());
}

#[test]
fn activation_samples_the_local_civilization_choice_only_for_admitted_ticks() {
    use ee_sim::{
        ids::PlayerId,
        units::tick_driver::offline::{advance, Inputs},
        world::{game_hooks::WorldStore, Player},
    };
    let store = std::sync::Arc::new(WorldStore::default());
    let id = PlayerId::new(1).unwrap();
    store.update(|world| {
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = 1;
        player.lists = Some(Box::default());
        world.set_player(id, player);
        world.initialize_player_groups(id);
    });
    let session = store.shared();
    session.clock.set_standalone_rate(4, 1.);
    session.clock.update(|s| s.mCivTimerRuns = true);
    assert!(advance(&store, Inputs::default()).unwrap().is_none());
    assert!(session.clock.saved().mCivTimerRuns);
    for (local, chosen, observer, scenario_game, blink) in [
        (Some(id), false, false, false, true),
        (None, false, false, false, false),
        (Some(id), true, false, false, false),
        (Some(id), false, true, false, false),
        (Some(id), false, false, true, false),
    ] {
        store.update(|world| {
            let player = world.player_mut(id).unwrap();
            player.saved.mCivilizationChosen = chosen;
            player.rts.mObserverMode = observer;
        });
        session.clock.update(|s| {
            s.mCivTimerRuns = true;
            s.mTicksToProcess = 1;
        });
        let outcome = advance(&store, Inputs { local, scenario_game, ..Default::default() }).unwrap().unwrap();
        assert_eq!(outcome.civilization.blink, blink);
    }
}
