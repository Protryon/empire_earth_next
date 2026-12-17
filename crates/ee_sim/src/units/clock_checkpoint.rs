//! Standalone physics clock at a quiescent server boundary. The legacy
//! save recomputes timing values and omits several live counters and flags.
//! EECL v1 stores every word little-endian and each flag as zero or one.
//! Host presentation time and stream observers belong to the receiver.
use super::{ClockState, EeUnitsPhysicsSaved};
use crate::World;

const MAGIC: &[u8] = b"EECL\x01";

struct ClockImage {
    saved: EeUnitsPhysicsSaved,
    speed: f32,
    seed: u32,
    effects: u32,
    jitter: u32,
}

impl World {
    fn checkpoint_state(&self) -> Result<std::sync::MutexGuard<'_, ClockState>, &'static str> {
        if !self.fixups.is_empty() || !self.restorables.is_empty() {
            return Err("pending load repairs");
        }
        if self.loaded_seed.is_some() {
            return Err("pending load seed");
        }
        let state = self.shared.clock.state.lock().unwrap_or_else(|e| e.into_inner());
        if self.shared.clock.published_time.game_ms().is_some() {
            return Err("clock is published");
        }
        Ok(state)
    }

    /// Call between standalone steps, even when a batch still owes ticks.
    /// The caller must pause all draws and load work during the snapshot.
    pub fn checkpoint_clock(&self) -> Result<Vec<u8>, &'static str> {
        let (saved, speed) = {
            let state = self.checkpoint_state()?;
            (state.saved, state.standalone_speed.ok_or("standalone rate not installed")?)
        };
        let image = ClockImage {
            saved,
            speed,
            seed: self.shared.random.seed(),
            effects: self.shared.effect_random.random_seed(),
            jitter: self.shared.effect_random.jitter().seed,
        };
        image.validate()?;
        Ok(image.encode())
    }

    /// Restore after session setup, before any new draws or queued repairs.
    /// Reject the entire image before changing either timing or randomness.
    pub fn restore_clock(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        let image = ClockImage::decode(bytes)?;
        image.validate()?;
        {
            let mut state = self.checkpoint_state()?;
            state.saved = image.saved;
            state.standalone_speed = Some(image.speed);
            self.shared.clock.publish_step(&state);
        }
        self.shared.random.set_seed(image.seed);
        self.shared.effect_random.set_random_seed(image.effects);
        self.shared.effect_random.jitter().seed = image.jitter;
        Ok(())
    }
}

impl ClockImage {
    fn validate(&self) -> Result<(), &'static str> {
        let s = &self.saved;
        if ![self.speed, s.mTicksPerGameSecond, s.mTickSeconds, s.mTickTime]
            .into_iter()
            .all(|x| x.is_finite() && x > 0.)
            || ![s.mGameClock, s.mTimeOfDayStep, s.mAreaEffectsClock, s.mShiftModeClock].into_iter().all(f32::is_finite)
        {
            return Err("invalid standalone timing");
        }
        Ok(())
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend(self.speed.to_le_bytes());
        out.extend(self.seed.to_le_bytes());
        out.extend(self.effects.to_le_bytes());
        out.extend(self.jitter.to_le_bytes());
        let s = &self.saved;
        out.extend(s.mCurrentTick.to_le_bytes());
        out.extend(s.mF84.to_le_bytes());
        out.extend(s.mTicksPerGameSecond.to_le_bytes());
        out.extend(s.mTickSeconds.to_le_bytes());
        out.extend(s.mTimeOfDayStep.to_le_bytes());
        out.extend(s.mGameClock.to_le_bytes());
        out.extend(s.mTickTime.to_le_bytes());
        out.extend(s.mAreaEffectsClock.to_le_bytes());
        out.extend(s.mShiftModeClock.to_le_bytes());
        out.extend(s.mTickTimeMs.to_le_bytes());
        out.extend(s.mTickStartTime.to_le_bytes());
        out.extend(s.mPreviousTickStartTime.to_le_bytes());
        out.extend(s.mTickRandom.to_le_bytes());
        out.extend(s.mNumTicksDone.to_le_bytes());
        out.extend(s.mTicksToProcess.to_le_bytes());
        out.extend(s.mTickGapSum.to_le_bytes());
        out.extend(s.mTickGapCount.to_le_bytes());
        out.extend(s.mTickWorkSum.to_le_bytes());
        out.extend(s.mTickWorkCount.to_le_bytes());
        out.extend(s.mAutoSaveClock.to_le_bytes());
        out.extend(s.mGameTime.to_le_bytes());
        out.extend(s.mLD4.to_le_bytes());
        out.extend(s.mAveragePhysicsUpdateTime.to_le_bytes());
        out.extend(s.mAverageTimeBetweenPhysicsTicks.to_le_bytes());
        out.extend(
            [
                s.mTimeOfDayRuns,
                s.mGameStarted,
                s.mBE2,
                s.mCivTimerRuns,
                s.mCivTimerFirstWarning,
                s.mCivTimerSecondWarning,
                s.mGameOver,
                s.mBE7,
                s.mResourceTimerPending,
            ]
            .map(u8::from),
        );
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let data = bytes.strip_prefix(MAGIC).ok_or("unknown clock version")?;
        let (mut body, flags) = data.split_last_chunk::<9>().ok_or("truncated clock")?;
        if flags.iter().any(|&b| b > 1) {
            return Err("invalid clock flags");
        }
        let mut word = || {
            let (value, tail) = body.split_first_chunk::<4>().ok_or("truncated clock")?;
            body = tail;
            Ok::<_, &'static str>(*value)
        };
        let speed = f32::from_le_bytes(word()?);
        let seed = u32::from_le_bytes(word()?);
        let effects = u32::from_le_bytes(word()?);
        let jitter = u32::from_le_bytes(word()?);
        let saved = EeUnitsPhysicsSaved {
            mCurrentTick: u32::from_le_bytes(word()?),
            mF84: f32::from_le_bytes(word()?),
            mTicksPerGameSecond: f32::from_le_bytes(word()?),
            mTickSeconds: f32::from_le_bytes(word()?),
            mTimeOfDayStep: f32::from_le_bytes(word()?),
            mGameClock: f32::from_le_bytes(word()?),
            mTickTime: f32::from_le_bytes(word()?),
            mAreaEffectsClock: f32::from_le_bytes(word()?),
            mShiftModeClock: f32::from_le_bytes(word()?),
            mTickTimeMs: i32::from_le_bytes(word()?),
            mTickStartTime: i32::from_le_bytes(word()?),
            mPreviousTickStartTime: i32::from_le_bytes(word()?),
            mTickRandom: i32::from_le_bytes(word()?),
            mNumTicksDone: u32::from_le_bytes(word()?),
            mTicksToProcess: u32::from_le_bytes(word()?),
            mTickGapSum: u32::from_le_bytes(word()?),
            mTickGapCount: u32::from_le_bytes(word()?),
            mTickWorkSum: u32::from_le_bytes(word()?),
            mTickWorkCount: u32::from_le_bytes(word()?),
            mAutoSaveClock: i32::from_le_bytes(word()?),
            mGameTime: i32::from_le_bytes(word()?),
            mLD4: i32::from_le_bytes(word()?),
            mAveragePhysicsUpdateTime: i32::from_le_bytes(word()?),
            mAverageTimeBetweenPhysicsTicks: i32::from_le_bytes(word()?),
            mTimeOfDayRuns: flags[0] != 0,
            mGameStarted: flags[1] != 0,
            mBE2: flags[2] != 0,
            mCivTimerRuns: flags[3] != 0,
            mCivTimerFirstWarning: flags[4] != 0,
            mCivTimerSecondWarning: flags[5] != 0,
            mGameOver: flags[6] != 0,
            mBE7: flags[7] != 0,
            mResourceTimerPending: flags[8] != 0,
        };
        if !body.is_empty() {
            return Err("trailing clock data");
        }
        Ok(Self { saved, speed, seed, effects, jitter })
    }
}
