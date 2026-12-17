//! Physics clock transitions shared by the game and standalone drivers.
//! The caller supplies wall times for diagnostics. Only simulation time
//! and the owning session's random stream determine weather and tick draws.

use super::physics_save::{EeUnitsPhysicsSaved, SessionClock};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{GeTransformation, GeVector};
use ee_base::math::um::lrintf;
use ee_base::random::RandomStream;
use std::sync::Arc;

pub struct TickStart {
    pub clock_ms: f32,
    pub game_over: bool,
}

impl SessionClock {
    /// Legacy saves divide the base frequency by the current game speed.
    /// Use the saved speed before applying the next cinematic speed change.
    pub fn restored_tick_rate(&self, previous_speed: f32) -> u32 {
        (self.saved().mTicksPerGameSecond * previous_speed).round() as u32
    }

    pub fn set_rate(&self, ticks_per_second: u32, speed: f32) {
        self.configure_rate(ticks_per_second, speed, false);
    }

    /// Configure a session without a published game header. Storm movement
    /// then uses the installed simulation map. Call again on restore with
    /// the original speed. Further set_rate calls update the same clock.
    /// This does not install a roster or a path manager for new storm routes.
    pub fn set_standalone_rate(&self, ticks_per_second: u32, speed: f32) {
        self.configure_rate(ticks_per_second, speed, true);
    }

    fn configure_rate(&self, ticks_per_second: u32, speed: f32, standalone: bool) {
        self.update_rate(speed, standalone, |s| {
            s.mTicksPerGameSecond = ticks_per_second as f32 / speed;
            s.mTickSeconds = 1.0 / s.mTicksPerGameSecond;
            s.mTickTime = s.mTickSeconds * 1000.0;
            s.mTickTimeMs = lrintf(s.mTickTime);
        });
    }

    /// The physics worker is the sole tick producer. Publish game time
    /// before drawing so observers see the current tick without a lock cycle.
    pub fn begin_tick(&self, random: &RandomStream, start_ms: u32) -> Option<TickStart> {
        let mut start = None;
        self.update(|s| {
            if s.mTicksToProcess != 0 {
                s.mGameClock += s.mTickTime;
                s.mGameTime = s.mGameClock as i32;
                start = Some(TickStart { clock_ms: s.mGameClock, game_over: s.mGameOver });
            }
        });
        let start = start?;
        let draw = lrintf(random.generate());
        self.update(|s| {
            s.mTickRandom = draw;
            s.mPreviousTickStartTime = s.mTickStartTime;
            s.mTickStartTime = start_ms as i32;
            s.mTicksToProcess = s.mTicksToProcess.wrapping_sub(1);
        });
        Some(start)
    }

    pub fn finish_tick(&self, end_ms: u32) {
        self.update(|s| {
            let start = s.mTickStartTime as u32;
            let gap = start.wrapping_sub(s.mPreviousTickStartTime as u32);
            accumulate(
                &mut s.mTickWorkSum,
                &mut s.mTickWorkCount,
                &mut s.mAveragePhysicsUpdateTime,
                end_ms.wrapping_sub(start),
            );
            accumulate(&mut s.mTickGapSum, &mut s.mTickGapCount, &mut s.mAverageTimeBetweenPhysicsTicks, gap);
            s.mNumTicksDone = s.mNumTicksDone.wrapping_add(1);
        });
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
        let yaw = ((random.generate() * 2.0 - 1.0) * self.mTickTime) * 0.005 + previous_yaw;
        let mut transform = GeTransformation::IDENTITY;
        transform.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
        (yaw, transform.apply_vector(GeVector::new(0.0, 0.001, 0.0)))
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

impl SessionClock {
    fn civilization(&self, server: bool, can_buy: bool, needs_choice: bool) -> CivTimer {
        let mut result = CivTimer::default();
        self.update(|s| {
            if !s.mCivTimerRuns {
                return;
            }
            result.blink = can_buy && needs_choice && (!server || s.mTickWorkCount == 0);
            if !server || !can_buy {
                s.mCivTimerRuns = false;
                return;
            }
            // Preserve strict cutoffs and priority after a load that skipped a warning.
            let now = s.mGameTime as u32;
            result.notice = if now > 300_000 {
                s.mCivTimerRuns = false;
                Some(CivNotice::Expired)
            } else if now > 270_000 && !s.mCivTimerSecondWarning {
                s.mCivTimerSecondWarning = true;
                Some(CivNotice::Warning)
            } else if now > 240_000 && !s.mCivTimerFirstWarning {
                s.mCivTimerFirstWarning = true;
                Some(CivNotice::Warning)
            } else {
                None
            };
        });
        result
    }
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

/// Timing for one playable tick. Only the clock and physics draws are
/// available here. The driver runs reentrant gameplay between clock phases.
#[must_use]
pub struct PhysicsTick {
    clock: Arc<SessionClock>,
    random: Arc<RandomStream>,
    pub clock_ms: f32,
}

impl PhysicsTick {
    pub const AREA_PERIOD_MS: f32 = 2000.0;

    /// Consume an owed tick before the driver processes active units.
    pub fn begin(session: &crate::world::game_hooks::SharedWorld, start_ms: u32) -> Option<Self> {
        let start = session.clock.begin_tick(&session.random, start_ms)?;
        if start.game_over {
            return None;
        }
        Some(Self { clock: session.clock.clone(), random: session.random.clone(), clock_ms: start.clock_ms })
    }

    #[cfg(not(test))]
    pub(super) fn civilization_pending(&self) -> bool {
        self.clock.saved().mCivTimerRuns
    }

    pub fn civilization(&self, server: bool, can_buy: bool, needs_choice: bool) -> CivTimer {
        self.clock.civilization(server, can_buy, needs_choice)
    }

    pub fn resource_timer_due(&self, delay_seconds: i32) -> bool {
        let mut due = false;
        self.clock.update(|s| {
            if s.mResourceTimerPending && delay_seconds.wrapping_mul(1000) as f32 <= s.mGameClock {
                s.mResourceTimerPending = false;
                due = true;
            }
        });
        due
    }

    /// Wind consumes exactly one session draw even with a stopped day clock
    /// and a disabled environment. A disabled manager has no deadline.
    pub fn advance_weather(&self, time_of_day: f32, yaw: f32, environment_due: Option<u32>) -> Weather {
        let mut clock = self.clock.saved();
        let daylight = clock.advance_daylight(time_of_day);
        if clock.mTimeOfDayRuns {
            self.clock.update(|s| s.mTimeOfDayStep = clock.mTimeOfDayStep);
        }
        let (yaw, wind) = clock.advance_wind(yaw, &self.random);
        let time = clock.mGameTime as u32;
        let environment_ms = environment_due.is_some_and(|deadline| deadline <= time).then_some(time);
        Weather { daylight, yaw, wind, environment_ms }
    }

    /// Process at most one interval per step even if a long step left debt.
    /// Sample after path callbacks, which can change the clock.
    pub fn area_check_due(&self) -> bool {
        let mut due = false;
        self.clock.update(|s| {
            s.mAreaEffectsClock += s.mTickTime;
            if s.mAreaEffectsClock >= Self::AREA_PERIOD_MS {
                s.mAreaEffectsClock -= Self::AREA_PERIOD_MS;
                due = true;
            }
        });
        due
    }

    pub fn shift_check_due(&self) -> bool {
        let mut due = false;
        self.clock.update(|s| {
            s.mShiftModeClock += s.mTickTime;
            if s.mShiftModeClock >= 4000.0 {
                s.mShiftModeClock -= 4000.0;
                due = true;
            }
        });
        due
    }

    #[cfg(not(test))]
    pub(super) fn elapsed(&self) -> f32 {
        self.clock.saved().mTickTime
    }

    #[cfg(not(test))]
    pub(super) fn game_time(&self) -> u32 {
        self.clock.saved().mGameTime as u32
    }

    /// Freeze the player sweep time only when that phase starts.
    pub fn player_tick(&self) -> super::player_tick::PlayerTick {
        let s = self.clock.saved();
        super::player_tick::PlayerTick { game_time: s.mGameTime as u32, tick_ms: s.mTickTimeMs, elapsed: s.mTickTime }
    }

    /// Publish completion after pending unit changes have been flushed.
    pub fn finish(self, end_ms: u32) {
        self.clock.finish_tick(end_ms);
    }
}

#[test]
fn civilization_thresholds_are_strict_and_expiry_is_final() {
    let clock = SessionClock::default();
    clock.update(|s| s.mCivTimerRuns = true);
    for (time, notice) in [
        (240000, None),
        (240001, Some(CivNotice::Warning)),
        (270000, None),
        (270001, Some(CivNotice::Warning)),
        (300000, None),
        (300001, Some(CivNotice::Expired)),
        (300002, None),
    ] {
        clock.update(|s| s.mGameTime = time);
        assert_eq!(clock.civilization(true, true, true).notice, notice);
    }
    clock.update(|s| {
        s.mCivTimerRuns = true;
        s.mTickWorkCount = 8;
    });
    assert_eq!(clock.civilization(false, true, true), CivTimer { blink: true, notice: None });
    assert!(!clock.saved().mCivTimerRuns);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_normal_rate_change_does_not_opt_in_to_standalone_weather() {
        let clock = SessionClock::default();
        clock.set_rate(2, 1.);
        assert_eq!(clock.standalone_speed(), None);
        clock.set_standalone_rate(3, 1.5);
        assert_eq!(clock.standalone_speed(), Some(1.5));
        clock.set_rate(2, 1.);
        assert_eq!(clock.standalone_speed(), Some(1.));
    }

    #[test]
    fn scheduling_uses_only_the_borrowed_session_and_preserves_interval_debt() {
        let world = crate::World::new();
        let other = crate::World::new();
        let untouched = other.shared.random.seed();
        let session = &world.shared;
        session.clock.set_rate(2, 1.0);
        session.clock.update(|s| {
            s.mTicksToProcess = 1;
            s.mAreaEffectsClock = 4100.;
            s.mShiftModeClock = 3500.;
        });
        let tick = PhysicsTick::begin(session, 7).unwrap();
        assert!(tick.area_check_due());
        assert!(tick.shift_check_due());
        let player = tick.player_tick();
        assert_eq!((player.game_time, player.tick_ms, player.elapsed), (500, 500, 500.));
        tick.finish(16);
        let saved = session.clock.saved();
        assert_eq!(saved.mAreaEffectsClock, 2600.);
        assert_eq!(saved.mShiftModeClock, 0.);
        assert_eq!(saved.mNumTicksDone, 1);
        assert_eq!(other.shared.clock.saved().mNumTicksDone, 0);
        assert_eq!(other.shared.random.seed(), untouched);
    }

    #[test]
    fn idle_ticks_do_not_draw_and_final_ticks_consume_one_draw() {
        let clock = SessionClock::default();
        let random = RandomStream::default();
        let seed = random.seed();
        clock.set_rate(16, 1.0);
        assert!(clock.begin_tick(&random, 90).is_none());
        assert_eq!(random.seed(), seed);
        clock.update(|s| {
            s.mGameOver = true;
            s.mTicksToProcess = 1;
        });
        let start = clock.begin_tick(&random, 91).unwrap();
        assert!(start.game_over);
        assert_eq!(start.clock_ms, 62.5);
        assert_eq!(clock.saved().mGameTime, 62);
        assert_eq!(clock.saved().mTicksToProcess, 0);
        assert_ne!(random.seed(), seed);
    }

    #[test]
    fn clock_wrap_and_average_thresholds_are_independent() {
        let clock = SessionClock::default();
        clock.update(|s| {
            s.mPreviousTickStartTime = -1010;
            s.mTickStartTime = -10;
            s.mTickWorkSum = 979;
            s.mTickWorkCount = 1;
            s.mNumTicksDone = u32::MAX;
        });
        clock.finish_tick(11);
        let s = clock.saved();
        assert_eq!((s.mTickWorkSum, s.mTickWorkCount, s.mAveragePhysicsUpdateTime), (0, 0, 500));
        assert_eq!((s.mTickGapSum, s.mTickGapCount, s.mAverageTimeBetweenPhysicsTicks), (0, 0, 1000));
        assert_eq!(s.mNumTicksDone, 0);
    }
}
