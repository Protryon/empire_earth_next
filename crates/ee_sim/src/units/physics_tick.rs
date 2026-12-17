//! Physics clock transitions shared by the game and standalone drivers.
//! The caller supplies wall times for diagnostics. Only simulation time
//! and the owning session's random stream determine weather and tick draws.

use super::physics_save::{EeUnitsPhysicsSaved, SessionClock};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{GeTransformation, GeVector};
use ee_base::math::um::lrintf;
use ee_base::random::RandomStream;
#[cfg(test)]
use std::sync::Arc;

pub(crate) struct TickStart {
    pub clock_ms: f32,
    pub game_over: bool,
}

impl SessionClock {
    /// Legacy saves divide the base frequency by the current game speed.
    /// Use the saved speed before applying the next cinematic speed change.
    pub fn restored_tick_rate(&self, previous_speed: f32) -> u32 {
        self.saved().restored_tick_rate(previous_speed)
    }
}

/// Host inputs sampled after the game-start notification has returned.
pub struct Autosave {
    pub interval_ms: u32,
    pub threshold_ms: std::num::NonZeroU32,
    pub cinematic: bool,
    pub manager: Option<crate::ids::ScenarioManagerId>,
}

impl crate::World {
    /// Change the frequency and multiplier without changing the clock mode.
    pub fn set_physics_rate(&mut self, ticks_per_second: u32, speed: f32) {
        self.shared.clock.configure_rate(ticks_per_second, speed, false);
    }

    /// Configure timing without a game header. Storm movement can use
    /// the installed map. Supply the original speed when restoring a match.
    pub fn set_standalone_rate(&mut self, ticks_per_second: u32, speed: f32) {
        self.shared.clock.configure_rate(ticks_per_second, speed, true);
    }

    /// Record completion after pending outputs have reached the driver.
    pub fn finish_physics_tick(&mut self, end_ms: u32) -> bool {
        self.shared.clock.update(|saved| saved.finish_tick(end_ms))
    }

    /// A live header's timer can reenter after debt admission. Only the
    /// original session may consume the returned rate. No timer callbacks
    /// or header reads occur while editing this world.
    pub fn admit_timer_rate(
        &mut self,
        receiver: &crate::world::game_hooks::SharedWorld,
        ticks_per_second: u32,
        multiplier: f32,
    ) {
        if std::ptr::eq(receiver, self.shared.as_ref()) {
            self.set_physics_rate(ticks_per_second, multiplier);
        }
    }

    /// Count every enabled server interval, including time spent in a
    /// cinematic or dialog. Reset only when the caller should post a save.
    pub fn take_autosave(&mut self, input: Autosave) -> bool {
        self.shared.clock.update(|saved| {
            if !saved.autosave_due(input.interval_ms, input.threshold_ms.get()) || input.cinematic {
                return false;
            }
            let manager = input.manager.and_then(|id| self.scenario().manager(id)).expect("live scenario manager");
            if manager.fields.mShowingDialog.is_some() {
                return false;
            }
            saved.mAutoSaveClock = 0;
            true
        })
    }

    /// A fresh match cancels the prior multiplayer seed and resets its
    /// timer as one destination edit. No old repair can reseed the new game.
    pub fn reset_physics(&mut self, start: i32, previous: i32) {
        self.set_loaded_seed(None);
        self.shared.clock.update(|saved| saved.reset_match(start, previous));
    }
}

impl EeUnitsPhysicsSaved {
    /// Match initialization preserves the host autosave accumulator.
    /// The two wall-time samples can straddle a counter wrap.
    fn reset_match(&mut self, start: i32, previous: i32) {
        *self = Self {
            mTickStartTime: start,
            mPreviousTickStartTime: previous,
            mAutoSaveClock: self.mAutoSaveClock,
            mCivTimerRuns: true,
            mResourceTimerPending: true,
            ..Default::default()
        };
    }

    pub(super) fn restart_timer(&mut self, now: i32) {
        self.mTickStartTime = now;
        self.mPreviousTickStartTime = now;
    }

    fn autosave_due(&mut self, interval: u32, threshold: u32) -> bool {
        self.mAutoSaveClock = self.mAutoSaveClock.wrapping_add(interval as i32);
        self.mAutoSaveClock as u32 > threshold
    }

    pub(super) fn configure_rate(&mut self, ticks_per_second: u32, speed: f32) {
        self.mTicksPerGameSecond = ticks_per_second as f32 / speed;
        self.mTickSeconds = 1.0 / self.mTicksPerGameSecond;
        self.mTickTime = self.mTickSeconds * 1000.0;
        self.mTickTimeMs = lrintf(self.mTickTime);
    }

    pub(super) fn restored_tick_rate(&self, previous_speed: f32) -> u32 {
        (self.mTicksPerGameSecond * previous_speed).round() as u32
    }

    fn start_tick(&mut self) -> Option<TickStart> {
        if self.mTicksToProcess == 0 {
            return None;
        }
        self.mGameClock += self.mTickTime;
        self.mGameTime = self.mGameClock as i32;
        Some(TickStart { clock_ms: self.mGameClock, game_over: self.mGameOver })
    }

    fn consume_tick(&mut self, start_ms: u32, draw: i32) {
        self.mTickRandom = draw;
        self.mPreviousTickStartTime = self.mTickStartTime;
        self.mTickStartTime = start_ms as i32;
        self.mTicksToProcess = self.mTicksToProcess.wrapping_sub(1);
    }

    fn finish_tick(&mut self, end_ms: u32) -> bool {
        let start = self.mTickStartTime as u32;
        let gap = start.wrapping_sub(self.mPreviousTickStartTime as u32);
        accumulate(
            &mut self.mTickWorkSum,
            &mut self.mTickWorkCount,
            &mut self.mAveragePhysicsUpdateTime,
            end_ms.wrapping_sub(start),
        );
        accumulate(&mut self.mTickGapSum, &mut self.mTickGapCount, &mut self.mAverageTimeBetweenPhysicsTicks, gap);
        self.mNumTicksDone = self.mNumTicksDone.wrapping_add(1);
        std::mem::take(&mut self.mGameStarted)
    }
}

fn accumulate(sum: &mut u32, count: &mut u32, average: &mut i32, elapsed: u32) {
    *sum = sum.wrapping_add(elapsed);
    *count = count.wrapping_add(1);
    if *sum >= 1000 {
        *average = (*sum / *count) as i32;
        *sum = 0;
        *count = 0;
    }
}

impl EeUnitsPhysicsSaved {
    pub fn advance_daylight(&mut self, current: f32) -> Option<f32> {
        if !self.mTimeOfDayRuns {
            return None;
        }
        self.mTimeOfDayStep += self.mTickSeconds * 0.0016666667;
        if self.mTimeOfDayStep >= 0.0 {
            let next = self.mTimeOfDayStep + current;
            self.mTimeOfDayStep = 0.0;
            return Some(if next >= 1.0 { 0.0 } else { next });
        }
        None
    }

    pub fn advance_wind(&self, previous_yaw: f32, random: &RandomStream) -> (f32, GeVector) {
        wind(previous_yaw, self.mTickTime, random.generate())
    }

    /// Commit daylight and retain only the timing needed across the wind draw.
    pub(super) fn prepare_weather(&mut self, current: f32, deadline: Option<u32>) -> WeatherSample {
        let daylight = self.advance_daylight(current);
        let now = self.mGameTime as u32;
        let environment_ms = deadline.is_some_and(|due| due <= now).then_some(now);
        WeatherSample { daylight, environment_ms, elapsed: self.mTickTime }
    }
}

fn wind(previous_yaw: f32, elapsed: f32, draw: f32) -> (f32, GeVector) {
    let yaw = ((draw * 2.0 - 1.0) * elapsed) * 0.005 + previous_yaw;
    let mut transform = GeTransformation::IDENTITY;
    transform.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
    (yaw, transform.apply_vector(GeVector::new(0.0, 0.001, 0.0)))
}

pub(super) struct WeatherSample {
    daylight: Option<f32>,
    environment_ms: Option<u32>,
    elapsed: f32,
}

impl WeatherSample {
    pub(super) fn finish(self, previous_yaw: f32, draw: f32) -> Weather {
        let (yaw, wind) = wind(previous_yaw, self.elapsed, draw);
        Weather { daylight: self.daylight, yaw, wind, environment_ms: self.environment_ms }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CivNotice {
    Warning,
    Expired,
}

#[derive(Default, Debug, Eq, PartialEq)]
pub struct CivTimer {
    pub blink: bool,
    pub notice: Option<CivNotice>,
}

impl EeUnitsPhysicsSaved {
    pub(super) fn civilization(&mut self, server: bool, can_buy: bool, needs_choice: bool) -> CivTimer {
        let mut result = CivTimer::default();
        if !self.mCivTimerRuns {
            return result;
        }
        result.blink = can_buy && needs_choice && (!server || self.mTickWorkCount == 0);
        if !server || !can_buy {
            self.mCivTimerRuns = false;
            return result;
        }
        // Preserve strict cutoffs and priority after a load that skipped a warning.
        let now = self.mGameTime as u32;
        result.notice = if now > 300_000 {
            self.mCivTimerRuns = false;
            Some(CivNotice::Expired)
        } else if now > 270_000 && !self.mCivTimerSecondWarning {
            self.mCivTimerSecondWarning = true;
            Some(CivNotice::Warning)
        } else if now > 240_000 && !self.mCivTimerFirstWarning {
            self.mCivTimerFirstWarning = true;
            Some(CivNotice::Warning)
        } else {
            None
        };
        result
    }

    pub(super) fn resource_timer_due(&mut self, delay_seconds: i32) -> bool {
        let due = self.mResourceTimerPending && delay_seconds.wrapping_mul(1000) as f32 <= self.mGameClock;
        if due {
            self.mResourceTimerPending = false;
        }
        due
    }

    pub fn area_check_due(&mut self) -> bool {
        advance_interval(&mut self.mAreaEffectsClock, self.mTickTime, PhysicsTick::AREA_PERIOD_MS)
    }

    pub fn shift_check_due(&mut self) -> bool {
        advance_interval(&mut self.mShiftModeClock, self.mTickTime, 4000.0)
    }

    pub(super) fn player_tick(&self) -> super::player_tick::PlayerTick {
        super::player_tick::PlayerTick {
            game_time: self.mGameTime as u32,
            tick_ms: self.mTickTimeMs,
            elapsed: self.mTickTime,
        }
    }
}

/// Service one period per pass, retaining any excess for the next tick.
fn advance_interval(clock: &mut f32, elapsed: f32, period: f32) -> bool {
    *clock += elapsed;
    let due = *clock >= period;
    if due {
        *clock -= period;
    }
    due
}

/// World fields to publish before stepping the environment manager.
/// With no daylight change, the existing sun and moon directions stay valid.
#[derive(Debug, PartialEq)]
pub struct Weather {
    pub daylight: Option<f32>,
    pub yaw: f32,
    pub wind: GeVector,
    pub environment_ms: Option<u32>,
}

#[cfg(not(test))]
impl Weather {
    pub(super) fn unchanged(yaw: f32) -> Self {
        let (_, wind) = wind(yaw, 0., 0.5);
        Self { daylight: None, yaw, wind, environment_ms: None }
    }
}

/// The admitted HUD time survives callbacks. Further clock samples and
/// edits use the session held by the driver that admitted this tick.
#[must_use]
pub struct PhysicsTick {
    pub clock_ms: f32,
}

impl PhysicsTick {
    pub const AREA_PERIOD_MS: f32 = 2000.0;

    /// Advance a detached world. A driver with a store releases its borrow
    /// between publication and consumption so a draw can reenter the arena.
    pub fn begin(world: &mut crate::World, start_ms: u32) -> Option<Self> {
        let start = world.start_physics_tick()?;
        let draw = world.shared.random.generate();
        world.consume_physics_tick(start, start_ms, draw)
    }
}

#[cfg(not(test))]
impl crate::World {
    pub(super) fn civilization_timer(&mut self, server: bool, can_buy: bool, pending: bool) -> CivTimer {
        self.shared.clock.update(|saved| saved.civilization(server, can_buy, can_buy && pending))
    }

    pub(super) fn resource_timer_due(&mut self, delay_seconds: i32) -> bool {
        self.shared.clock.update(|saved| saved.resource_timer_due(delay_seconds))
    }

    pub(super) fn area_check_due(&mut self) -> bool {
        self.shared.clock.update(EeUnitsPhysicsSaved::area_check_due)
    }

    pub(super) fn shift_check_due(&mut self) -> bool {
        self.shared.clock.update(EeUnitsPhysicsSaved::shift_check_due)
    }

    pub(super) fn prepare_weather(&mut self, current: f32, deadline: Option<u32>) -> WeatherSample {
        self.shared.clock.update(|saved| saved.prepare_weather(current, deadline))
    }
}

impl crate::World {
    pub(crate) fn start_physics_tick(&mut self) -> Option<TickStart> {
        self.shared.clock.update(EeUnitsPhysicsSaved::start_tick)
    }

    pub(crate) fn consume_physics_tick(&mut self, start: TickStart, start_ms: u32, draw: f32) -> Option<PhysicsTick> {
        self.shared.clock.update(|saved| saved.consume_tick(start_ms, lrintf(draw)));
        (!start.game_over).then_some(PhysicsTick { clock_ms: start.clock_ms })
    }
}

#[test]
fn civilization_thresholds_are_strict_and_expiry_is_final() {
    let mut clock = EeUnitsPhysicsSaved { mCivTimerRuns: true, ..Default::default() };
    for (time, notice) in [
        (240000, None),
        (240001, Some(CivNotice::Warning)),
        (270000, None),
        (270001, Some(CivNotice::Warning)),
        (300000, None),
        (300001, Some(CivNotice::Expired)),
        (300002, None),
    ] {
        clock.mGameTime = time;
        assert_eq!(clock.civilization(true, true, true).notice, notice);
    }
    clock.mCivTimerRuns = true;
    clock.mTickWorkCount = 8;
    assert_eq!(clock.civilization(false, true, true), CivTimer { blink: true, notice: None });
    assert!(!clock.mCivTimerRuns);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn physics_reset_preserves_only_autosave_and_uses_both_clock_samples() {
        let saved = EeUnitsPhysicsSaved {
            mGameClock: 2001.125,
            mTicksToProcess: 3,
            mGameOver: true,
            mGameStarted: true,
            mAutoSaveClock: 55,
            mTickRandom: 99,
            ..Default::default()
        };
        let mut world = crate::World::new();
        world.set_loaded_seed(Some(77));
        world.install_legacy_physics(saved);
        world.reset_physics(i32::MAX, i32::MIN);
        world.restore_loaded_seed();
        assert_eq!(world.shared.random.seed(), 1);
        assert_eq!(
            world.shared.clock.saved(),
            EeUnitsPhysicsSaved {
                mTickStartTime: i32::MAX,
                mPreviousTickStartTime: i32::MIN,
                mAutoSaveClock: 55,
                mCivTimerRuns: true,
                mResourceTimerPending: true,
                ..Default::default()
            }
        );
    }

    #[test]
    fn resume_preserves_pending_start_and_deferred_autosave() {
        let mut saved = EeUnitsPhysicsSaved { mGameStarted: true, mAutoSaveClock: 900, ..Default::default() };
        saved.restart_timer(-1);
        assert_eq!((saved.mTickStartTime, saved.mPreviousTickStartTime), (-1, -1));
        assert!(saved.finish_tick(0));
        assert!(!saved.finish_tick(1));
        assert!(!saved.autosave_due(100, 1000));
        assert!(saved.autosave_due(1, 1000));
        assert!(saved.autosave_due(1, 1000));
        saved.mAutoSaveClock = i32::MAX;
        assert!(saved.autosave_due(1, i32::MAX as u32));
        assert!(!saved.autosave_due(1 << 31, 1000));
    }

    #[test]
    fn rate_returned_after_timer_callbacks_respects_replacement_and_debt() {
        let mut world = crate::World::new();
        let mut replacement = crate::World::new();
        let receiver = world.shared.clone();
        for debt in [0, 3] {
            let tick = receiver.clock.saved().mCurrentTick;
            world.admit_live_batch(debt);
            // A timer callback changes the multiplier and may replace the session.
            world.set_physics_rate(16, 0.5);
            replacement.admit_timer_rate(&receiver, 16, 1.5);
            assert_eq!(replacement.shared.clock.saved(), Default::default());
            assert_eq!(receiver.clock.saved().mTicksPerGameSecond, 32.);
            world.admit_timer_rate(&receiver, 16, 1.5);
            let saved = receiver.clock.saved();
            assert_eq!(saved.mTicksPerGameSecond, 16.0 / 1.5);
            assert_eq!(saved.mTickTime, 93.75);
            assert_eq!(saved.mTicksToProcess, u32::from(debt));
            assert_eq!(saved.mCurrentTick, tick.wrapping_add(u32::from(debt)));
            assert_eq!(receiver.clock.standalone_speed(), None);
        }
    }

    #[test]
    fn a_normal_rate_change_does_not_opt_in_to_standalone_weather() {
        let mut world = crate::World::new();
        let clock = world.shared.clock.clone();
        world.set_physics_rate(2, 1.);
        assert_eq!(clock.standalone_speed(), None);
        world.set_standalone_rate(3, 1.5);
        assert_eq!(clock.standalone_speed(), Some(1.5));
        world.set_physics_rate(2, 1.);
        assert_eq!(clock.standalone_speed(), Some(1.));
    }

    #[test]
    fn scheduling_uses_only_the_borrowed_session_and_preserves_interval_debt() {
        let mut world = crate::World::new();
        let other = crate::World::new();
        let untouched = other.shared.random.seed();
        let session = world.shared.clone();
        world.set_physics_rate(2, 1.0);
        world.install_legacy_physics(EeUnitsPhysicsSaved {
            mTicksToProcess: 1,
            mAreaEffectsClock: 4100.,
            mShiftModeClock: 3500.,
            ..session.clock.saved()
        });
        let clocks = Arc::strong_count(&session.clock);
        let streams = Arc::strong_count(&session.random);
        let tick = PhysicsTick::begin(&mut world, 7).unwrap();
        assert_eq!(Arc::strong_count(&session.clock), clocks);
        assert_eq!(Arc::strong_count(&session.random), streams);
        assert_eq!(tick.clock_ms, 500.);
        let mut saved = world.physics_snapshot(None);
        assert!(saved.area_check_due());
        assert!(saved.shift_check_due());
        let player = saved.player_tick();
        world.install_legacy_physics(saved);
        assert_eq!((player.game_time, player.tick_ms, player.elapsed), (500, 500, 500.));
        world.finish_physics_tick(16);
        let saved = session.clock.saved();
        assert_eq!(saved.mAreaEffectsClock, 2600.);
        assert_eq!(saved.mShiftModeClock, 0.);
        assert_eq!(saved.mNumTicksDone, 1);
        assert_eq!(other.shared.clock.saved().mNumTicksDone, 0);
        assert_eq!(other.shared.random.seed(), untouched);
    }

    #[test]
    fn resource_timer_uses_the_current_clock_once_at_the_deadline() {
        let mut saved = EeUnitsPhysicsSaved { mResourceTimerPending: true, mGameClock: 999.5, ..Default::default() };
        assert!(!saved.resource_timer_due(1));
        saved.mGameClock = 1000.;
        assert!(saved.resource_timer_due(1));
        assert!(!saved.resource_timer_due(1));
    }

    #[test]
    fn idle_ticks_do_not_draw_and_final_ticks_consume_one_draw() {
        let mut world = crate::World::new();
        let seed = world.shared.random.seed();
        world.set_physics_rate(16, 1.0);
        assert!(PhysicsTick::begin(&mut world, 90).is_none());
        assert_eq!(world.shared.random.seed(), seed);
        world.finish_match();
        world.admit_live_batch(1);
        assert!(PhysicsTick::begin(&mut world, 91).is_none());
        let saved = world.physics_snapshot(None);
        assert!(saved.mGameOver);
        assert_eq!(saved.mGameClock, 62.5);
        assert_eq!(saved.mGameTime, 62);
        assert_eq!(saved.mTicksToProcess, 0);
        let mut expected = ee_base::random::LcgRandom::default();
        expected.generate();
        assert_eq!(world.shared.random.seed(), expected.seed);
    }

    #[test]
    fn draw_observers_see_committed_time_and_can_change_the_next_phase() {
        let mut world = crate::World::new();
        world.set_physics_rate(16, 1.);
        world.admit_live_batch(1);
        let store = Arc::new(crate::world::game_hooks::WorldStore::new(world));
        let session = store.shared();
        let clock = &session.clock;
        clock.publish();
        let during_start = Arc::downgrade(&store);
        session.random.set_trace(Some(Arc::new(move |_, _| {
            during_start.upgrade().unwrap().update(|world| {
                assert_eq!(world.shared.clock.published_time().game_ms(), Some(62));
                let mut saved = world.physics_snapshot(None);
                assert_eq!(saved.mTicksToProcess, 1);
                saved.mTicksToProcess = 4;
                saved.mTickStartTime = 12;
                saved.mGameOver = true;
                saved.mTimeOfDayRuns = true;
                saved.mTimeOfDayStep = 0.125;
                world.install_legacy_physics(saved);
            });
        })));
        let start = store.update(crate::World::start_physics_tick).unwrap();
        let draw = session.random.generate();
        let tick = store.update(|world| world.consume_physics_tick(start, 14, draw)).unwrap();
        assert_eq!(tick.clock_ms, 62.5);
        let after_start = clock.saved();
        assert_eq!(after_start.mTicksToProcess, 3);
        assert_eq!(after_start.mPreviousTickStartTime, 12);
        assert_eq!(after_start.mTickStartTime, 14);
        assert!(after_start.mGameOver);

        let during_wind = Arc::downgrade(&store);
        session.random.set_trace(Some(Arc::new(move |_, _| {
            during_wind.upgrade().unwrap().update(|world| {
                let mut saved = world.physics_snapshot(None);
                assert_eq!(saved.mTimeOfDayStep, 0.);
                saved.mGameTime = 900;
                saved.mTimeOfDayStep = -0.25;
                world.install_legacy_physics(saved);
                world.set_physics_rate(2, 1.);
            });
        })));
        let sample = store.update(|world| {
            let mut saved = world.physics_snapshot(None);
            let sample = saved.prepare_weather(0.25, Some(62));
            world.install_legacy_physics(saved);
            sample
        });
        let weather = sample.finish(0., session.random.generate());
        session.random.set_trace(None);
        assert_eq!(weather.environment_ms, Some(62));
        assert_eq!(weather.daylight, Some(0.25 + (0.125 + 0.0625 * 0.0016666667)));
        let mut expected = ee_base::random::LcgRandom::default();
        expected.generate();
        let yaw = ((expected.generate() * 2.0 - 1.0) * 62.5) * 0.005;
        assert_eq!(weather.yaw.to_bits(), yaw.to_bits());
        assert_eq!(session.random.seed(), expected.seed);
        assert_eq!(clock.saved().mTimeOfDayStep, -0.25);
        let player = clock.saved().player_tick();
        assert_eq!((player.game_time, player.tick_ms), (900, 500));
        store.update(|world| world.finish_physics_tick(15));
    }

    #[test]
    fn clock_wrap_and_average_thresholds_are_independent() {
        let mut world = crate::World::new();
        world.install_legacy_physics(EeUnitsPhysicsSaved {
            mPreviousTickStartTime: -1010,
            mTickStartTime: -10,
            mTickWorkSum: 979,
            mTickWorkCount: 1,
            mNumTicksDone: u32::MAX,
            ..Default::default()
        });
        world.finish_physics_tick(11);
        let s = world.physics_snapshot(None);
        assert_eq!((s.mTickWorkSum, s.mTickWorkCount, s.mAveragePhysicsUpdateTime), (0, 0, 500));
        assert_eq!((s.mTickGapSum, s.mTickGapCount, s.mAverageTimeBetweenPhysicsTicks), (0, 0, 1000));
        assert_eq!(s.mNumTicksDone, 0);
    }
}
