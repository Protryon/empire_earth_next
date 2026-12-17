//! Standalone clock sections resume the same draws and timed work without
//! a published physics worker or a second rate configuration.
use ee_sim::units::physics_tick::PhysicsTick;
use ee_sim::world::{game_hooks::SharedWorld, restore::Restorable};

#[test]
fn resumes_debt_and_timer_phase_with_independent_random_streams() {
    let live = SharedWorld::default();
    let other = SharedWorld::default();
    live.clock.set_standalone_rate(3, 1.125);
    live.random.set_seed(0);
    live.effect_random.set_random_seed(987);
    live.effect_random.jitter().seed = 456;
    live.clock.update(|s| {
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
    other.clock.set_presentation_ms(100);
    other.restore_clock(&image).unwrap();
    assert!(other.clock.snapshot().is_none());
    assert_eq!(other.clock.presentation_ms(), 100);
    assert_eq!(other.random.seed(), 0);
    assert_eq!(other.clock.saved(), live.clock.saved());
    assert_eq!(other.checkpoint_clock().unwrap(), image);
    for shift_due in [true, false] {
        let tick = |session: &SharedWorld| {
            let tick = PhysicsTick::begin(session, 3).unwrap();
            assert_eq!(tick.shift_check_due(), shift_due);
            assert_eq!(tick.area_check_due(), !shift_due);
            tick.finish(9);
            (session.effect_random.random(), session.effect_random.jitter().generate())
        };
        assert_eq!(tick(&live), tick(&other));
        assert_eq!(other.checkpoint_clock().unwrap(), live.checkpoint_clock().unwrap());
    }
    assert!(PhysicsTick::begin(&other, 0).is_none());
    live.clock.update(|s| s.mGameOver = true);
    assert!(!other.clock.saved().mGameOver);
    other.restore_clock(&live.checkpoint_clock().unwrap()).unwrap();
    assert!(other.clock.saved().mGameOver);
}

#[test]
fn invalid_images_and_staged_loads_leave_clock_and_seeds_untouched() {
    let source = SharedWorld::default();
    assert!(source.checkpoint_clock().is_err());
    source.clock.set_standalone_rate(16, 1.);
    source.random.set_seed(9);
    source.effect_random.set_random_seed(10);
    source.effect_random.jitter().seed = 11;
    let bytes = source.checkpoint_clock().unwrap();
    let target = SharedWorld::default();
    target.clock.set_standalone_rate(2, 0.75);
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
    let rejected = || {
        assert!(target.checkpoint_clock().is_err());
        assert!(target.restore_clock(&bytes).is_err());
    };
    target.clock.publish();
    rejected();
    target.clock.retire();
    target.set_loaded_seed(Some(27));
    rejected();
    target.restore_loaded_seed();
    assert_eq!(target.random.seed(), 27);
    target.random.set_seed(1);
    target.fixups.restore_tick(100, 200);
    rejected();
    target.abandon_load();
    target.restorables.push(Restorable::Effects(7));
    rejected();
    target.abandon_load();
    assert_eq!(target.checkpoint_clock().unwrap(), before);
}
