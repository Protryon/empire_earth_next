//! Physics clock transitions shared by the game and standalone drivers.
//! The caller supplies wall times for diagnostics. Only simulation time
//! and the owning session's random stream determine weather and tick draws.

use super::physics_save::{EeUnitsPhysicsSaved, SessionClock};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{GeTransformation, GeVector};
use ee_base::math::um::lrintf;
use ee_base::random::RandomStream;

pub struct TickStart {
    pub clock_ms: f32,
    pub game_over: bool,
}

impl SessionClock {
    pub fn set_rate(&self, ticks_per_second: u32, speed: f32) {
        self.update(|s| {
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

/// One owed, playable step. The host supplies external facts between phases
/// without holding a World borrow across input, rendering or networking.
#[cfg(not(test))]
#[must_use]
pub struct PhysicsTick<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    shared: std::sync::Arc<crate::world::game_hooks::SharedWorld>,
    pub clock_ms: f32,
}

#[cfg(not(test))]
impl<'a> PhysicsTick<'a> {
    pub const AREA_PERIOD_MS: f32 = 2000.0;

    pub fn begin(owner: &'a dyn crate::world::game_hooks::GameWorld, start_ms: u32) -> Option<Self> {
        let shared = owner.inspect(|world| world.shared.clone());
        let start = shared.clock.begin_tick(&shared.random, start_ms)?;
        if start.game_over {
            return None;
        }
        crate::app::active::update_active_units(owner);
        Some(Self { owner, shared, clock_ms: start.clock_ms })
    }

    pub fn civilization(&self, server: bool, can_buy: bool, needs_choice: bool) -> CivTimer {
        self.shared.clock.civilization(server, can_buy, needs_choice)
    }

    pub fn resource_timer_due(&self, delay_seconds: i32) -> bool {
        let mut due = false;
        self.shared.clock.update(|s| {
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
        let mut clock = self.shared.clock.saved();
        let daylight = clock.advance_daylight(time_of_day);
        if clock.mTimeOfDayRuns {
            self.shared.clock.update(|s| s.mTimeOfDayStep = clock.mTimeOfDayStep);
        }
        let (yaw, wind) = clock.advance_wind(yaw, &self.shared.random);
        let time = clock.mGameTime as u32;
        let environment_ms = environment_due.is_some_and(|deadline| deadline <= time).then_some(time);
        Weather { daylight, yaw, wind, environment_ms }
    }

    /// Process at most one interval per step even if a long step left debt.
    pub fn advance_paths(&self) -> bool {
        crate::astar::pm::update(self.owner);
        let mut due = false;
        self.shared.clock.update(|s| {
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
        self.shared.clock.update(|s| {
            s.mShiftModeClock += s.mTickTime;
            if s.mShiftModeClock >= 4000.0 {
                s.mShiftModeClock -= 4000.0;
                due = true;
            }
        });
        due
    }

    /// Use the live roster when published. A standalone session walks the
    /// installed player slots directly, without creating game records.
    pub fn update_units(
        &self,
        roster: Option<crate::world::WorldView<'_>>,
        detection_unit: u32,
    ) -> Result<(), crate::app::capture::Divergence> {
        let s = self.shared.clock.saved();
        let tick = super::player_tick::PlayerTick {
            game_time: s.mGameTime as u32,
            tick_ms: s.mTickTimeMs,
            elapsed: s.mTickTime,
        };
        tick.update_units(self.owner, roster, detection_unit)
    }

    pub fn finish(self, end_ms: u32) {
        crate::app::active::flush_world(self.owner);
        self.shared.clock.finish_tick(end_ms);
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
