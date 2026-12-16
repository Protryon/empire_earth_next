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
                s.mGameClock = s.mTickTime + s.mGameClock;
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
