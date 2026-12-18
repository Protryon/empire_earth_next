//! Standalone clock sections resume the same draws and timed work without
//! a published physics worker or a second rate configuration.
use ee_sim::units::physics_tick::PhysicsTick;
use ee_sim::{world::restore::Restorable, World};

#[test]
fn resumes_debt_and_timer_phase_with_independent_random_streams() {
    let mut live = World::new();
    let mut other = World::new();
    live.set_standalone_rate(3, 1.125);
    live.shared.random.set_seed(0);
    live.shared.effect_random.set_random_seed(987);
    live.shared.effect_random.jitter().seed = 456;
    live.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
        mCurrentTick: 52,
        mNumTicksDone: 50,
        mTicksToProcess: 2,
        mTickRandom: -37,
        mF84: -0.,
        mGameClock: 18200.625,
        mGameTime: 18200,
        mShiftModeClock: 3700.,
        mAreaEffectsClock: 1450.,
        mTimeOfDayStep: -0.002,
        mLD4: -90,
        mAutoSaveClock: 781,
        mGameStarted: true,
        mBE2: true,
        mBE7: true,
        mCivTimerRuns: true,
        mCivTimerFirstWarning: true,
        mResourceTimerPending: true,
        ..live.shared.clock.saved()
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
            assert!(PhysicsTick::begin(world, 3).is_some());
            let mut saved = world.physics_snapshot(None);
            assert_eq!(saved.shift_check_due(), shift_due);
            assert_eq!(saved.area_check_due(), !shift_due);
            world.install_legacy_physics(saved);
            assert_eq!(world.finish_physics_tick(9), game_started);
            (world.shared.effect_random.random(), world.shared.effect_random.jitter().generate())
        };
        assert_eq!(tick(&mut live), tick(&mut other));
        let restored = other.checkpoint_clock().unwrap();
        assert_eq!(restored[image.len() - 8], 0);
        assert_eq!(restored, live.checkpoint_clock().unwrap());
    }
    assert!(PhysicsTick::begin(&mut other, 0).is_none());
    live.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
        mGameOver: true,
        ..live.shared.clock.saved()
    });
    assert!(!other.shared.clock.saved().mGameOver);
    other.restore_clock(&live.checkpoint_clock().unwrap()).unwrap();
    assert!(other.shared.clock.saved().mGameOver);
}

#[test]
fn invalid_images_and_staged_loads_leave_clock_and_seeds_untouched() {
    let mut source = World::new();
    assert!(source.checkpoint_clock().is_err());
    source.set_standalone_rate(16, 1.);
    source.shared.random.set_seed(9);
    source.shared.effect_random.set_random_seed(10);
    source.shared.effect_random.jitter().seed = 11;
    let bytes = source.checkpoint_clock().unwrap();
    let mut target = World::new();
    target.set_standalone_rate(2, 0.75);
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
    live.update(|world| {
        world.set_standalone_rate(4, 1.);
        world.shared.random.set_seed(42);
        world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
            mCurrentTick: 17,
            mNumTicksDone: 16,
            mTicksToProcess: 1,
            mAreaEffectsClock: 350.,
            ..world.shared.clock.saved()
        })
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
    let mut inconsistent = bytes.clone();
    let phase = inconsistent.windows(4).position(|w| w == b"ARE1").unwrap() + 4;
    inconsistent[phase..phase + 4].copy_from_slice(&351_f32.to_le_bytes());
    let rejected = WorldStore::default();
    rejected.shared().random.set_seed(77);
    let before = rejected.inspect(|w| w.saved_physics());
    assert!(matches!(Server::restore_turn(&rejected, &inconsistent, None), Err("inconsistent area clock")));
    assert_eq!(rejected.inspect(|w| w.saved_physics()), before);
    assert_eq!(rejected.shared().random.seed(), 77);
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
    store.update(|world| {
        world.set_standalone_rate(4, 1.);
        world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
            mCivTimerRuns: true,
            ..world.shared.clock.saved()
        })
    });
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
            world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
                mCivTimerRuns: true,
                mTicksToProcess: 1,
                ..world.shared.clock.saved()
            });
        });
        let outcome = advance(&store, Inputs { local, scenario_game, ..Default::default() }).unwrap().unwrap();
        assert_eq!(outcome.civilization.blink, blink);
    }
}

#[test]
fn standalone_activation_publishes_all_timers_between_tick_and_wind_draws() {
    use ee_sim::{
        units::{
            physics_tick::CivNotice,
            tick_driver::{
                offline::{advance, Inputs, Server, Turn},
                WeatherManager,
            },
        },
        world::game_hooks::WorldStore,
    };
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    for server in [false, true] {
        let store = Arc::new(WorldStore::default());
        store.update(|world| {
            world.set_standalone_rate(4, 1.);
            world.admit_live_batch(1);
        });
        let draws = Arc::new(AtomicUsize::new(0));
        let count = draws.clone();
        let weak = Arc::downgrade(&store);
        let shared = store.shared();
        shared.random.set_trace(Some(Arc::new(move |_, _| {
            let draw = count.fetch_add(1, Ordering::Relaxed);
            weak.upgrade().unwrap().update(|world| {
                let mut clock = world.shared.clock.saved();
                match draw {
                    0 => {
                        assert_eq!(clock.mTicksToProcess, 1);
                        clock.mGameClock = 301000.;
                        clock.mGameTime = 301000;
                        clock.mCivTimerRuns = true;
                        clock.mResourceTimerPending = true;
                        clock.mTimeOfDayRuns = true;
                        clock.mTimeOfDayStep = 0.25;
                        world.install_legacy_physics(clock);
                    }
                    1 => {
                        assert_eq!(clock.mTicksToProcess, 0);
                        assert!(!clock.mCivTimerRuns);
                        assert!(!clock.mResourceTimerPending);
                        assert_eq!(clock.mTimeOfDayStep, 0.);
                    }
                    _ => panic!("unexpected draw"),
                }
            });
        })));
        let weather = Some(WeatherManager::ClockOnly { deadline: 301000 });
        let result = if server {
            Server { weather, ..Default::default() }.step(&store, None, Turn::default()).tick.unwrap()
        } else {
            advance(&store, Inputs { authority: true, weather, ..Default::default() }).unwrap()
        }
        .unwrap();
        shared.random.set_trace(None);
        assert_eq!(draws.load(Ordering::Relaxed), 2);
        assert_eq!(result.civilization.notice, Some(CivNotice::Expired));
        assert!(result.resources_due);
        assert_eq!(result.weather.environment_ms, Some(301000));
        assert!(result.weather.daylight.unwrap() >= 0.25);
    }
}

#[test]
fn native_multiplayer_chunk_restores_only_after_the_network_tail() {
    let mut world = World::new();
    world.set_standalone_rate(8, 1.);
    world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
        mShiftModeClock: 14.,
        mGameStarted: true,
        ..world.shared.clock.saved()
    });
    world.shared.random.set_seed(27);
    let before = world.checkpoint_clock().unwrap();
    // RTSPhysics host timer and current RNG, followed by EEPhysics fields.
    let mut bytes = 0xab12cd34u32.to_le_bytes().to_vec();
    bytes.extend(0u32.to_le_bytes());
    bytes.push(1);
    bytes.extend(0.025f32.to_le_bytes());
    for value in [25u32, 40, 32, 1] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend([0, 1]);
    bytes.extend(33u32.to_le_bytes());
    for v in [0f32, 16., 0.0625, 0., 62.5] {
        bytes.extend(v.to_le_bytes());
    }
    for v in [72u32, 46, 32, 1, 12, 10, 4, 3] {
        bytes.extend(v.to_le_bytes());
    }
    bytes.extend(2000.75f32.to_le_bytes());
    bytes.extend(4u32.to_le_bytes());
    bytes.extend(18u32.to_le_bytes());
    bytes.push(0);
    bytes.extend(3.5f32.to_le_bytes());
    bytes.extend([1, 1, 0, 0, 1]);
    let counters = [0u32, 1, 2, 3, 4, 5, 6, 33];
    for v in counters {
        bytes.extend(v.to_le_bytes());
    }
    for cut in 0..bytes.len() {
        assert!(world.restore_native_clock(&bytes[..cut], 2.5).is_err());
    }
    assert!(world.restore_native_clock(&bytes, 0.).is_err());
    for (index, value) in [(8, 2), (108, 2)] {
        let mut bad = bytes.clone();
        bad[index] = value;
        assert!(world.restore_native_clock(&bad, 2.5).is_err());
    }
    assert_eq!(world.checkpoint_clock().unwrap(), before);
    assert_eq!(world.restore_native_clock(&bytes, 2.5).unwrap(), counters);
    let saved = world.shared.clock.saved();
    assert_eq!((saved.mCurrentTick, saved.mNumTicksDone, saved.mTicksToProcess), (33, 32, 1));
    assert_eq!((saved.mTickTimeMs, saved.mGameTime, saved.mShiftModeClock), (62, 2000, 14.));
    assert!(saved.mGameStarted && saved.mCivTimerFirstWarning && saved.mResourceTimerPending);
    assert_eq!(world.shared.random.seed(), 0xab12cd34);
    let mut replay = World::new();
    replay.restore_clock(&world.checkpoint_clock().unwrap()).unwrap();
    assert_eq!(replay.shared.clock.saved(), saved);
    assert_eq!(replay.shared.random.generate(), world.shared.random.generate());
}
