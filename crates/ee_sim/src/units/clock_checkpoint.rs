//! Standalone physics clock at a quiescent server boundary. The legacy
//! save recomputes timing values and omits several live counters and flags.
//! EECL v1 stores every word little-endian and each flag as zero or one.
//! Host presentation time and stream observers belong to the receiver.
use super::{ClockState, EeUnitsPhysicsSaved};
use crate::World;

const MAGIC: &[u8] = b"EECL\x01";

struct StandaloneTiming {
    saved: EeUnitsPhysicsSaved,
    speed: f32,
}

struct ClockImage {
    timing: StandaloneTiming,
    seed: u32,
    effects: u32,
    jitter: u32,
}

impl World {
    fn check_pending_load(&self) -> Result<(), &'static str> {
        if !self.fixups.is_empty() || !self.restorables.is_empty() {
            return Err("pending load repairs");
        }
        if self.loaded_seed.is_some() {
            return Err("pending load seed");
        }
        Ok(())
    }

    /// Call between standalone steps, even when a batch still owes ticks.
    /// The caller must pause all draws and load work during the snapshot.
    pub fn checkpoint_clock(&self) -> Result<Vec<u8>, &'static str> {
        self.check_pending_load()?;
        let clock = &self.shared.clock;
        let timing = clock.read_state(|state| state.checkpoint_timing(clock.published_time.game_ms().is_some()))?;
        let image = ClockImage {
            timing,
            seed: self.shared.random.seed(),
            effects: self.shared.effect_random.random_seed(),
            jitter: self.shared.effect_random.jitter().seed,
        };
        Ok(image.encode())
    }

    /// Restore after session setup, before any new draws or queued repairs.
    /// Reject the entire image before changing either timing or randomness.
    pub fn restore_clock(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        let image = ClockImage::decode(bytes)?;
        self.check_pending_load()?;
        let clock = &self.shared.clock;
        clock.try_update_state(|state| state.restore_timing(clock.published_time.game_ms().is_some(), image.timing))?;
        self.shared.random.set_seed(image.seed);
        self.shared.effect_random.set_random_seed(image.effects);
        self.shared.effect_random.jitter().seed = image.jitter;
        Ok(())
    }
}

impl ClockState {
    // Sample publication inside the same session guard as the state access.
    fn require_unpublished(published: bool) -> Result<(), &'static str> {
        if published {
            return Err("clock is published");
        }
        Ok(())
    }

    fn checkpoint_timing(&self, published: bool) -> Result<StandaloneTiming, &'static str> {
        Self::require_unpublished(published)?;
        StandaloneTiming::checked(self.saved, self.standalone_speed.ok_or("standalone rate not installed")?)
    }

    fn restore_timing(&mut self, published: bool, timing: StandaloneTiming) -> Result<(), &'static str> {
        Self::require_unpublished(published)?;
        self.saved = timing.saved;
        self.standalone_speed = Some(timing.speed);
        Ok(())
    }
}

impl StandaloneTiming {
    fn checked(saved: EeUnitsPhysicsSaved, speed: f32) -> Result<Self, &'static str> {
        let s = &saved;
        if ![speed, s.mTicksPerGameSecond, s.mTickSeconds, s.mTickTime].into_iter().all(|x| x.is_finite() && x > 0.)
            || ![s.mGameClock, s.mTimeOfDayStep, s.mAreaEffectsClock, s.mShiftModeClock].into_iter().all(f32::is_finite)
        {
            return Err("invalid standalone timing");
        }
        Ok(Self { saved, speed })
    }
}

impl ClockImage {
    fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend(self.timing.speed.to_le_bytes());
        out.extend(self.seed.to_le_bytes());
        out.extend(self.effects.to_le_bytes());
        out.extend(self.jitter.to_le_bytes());
        let s = &self.timing.saved;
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
        Ok(Self { timing: StandaloneTiming::checked(saved, speed)?, seed, effects, jitter })
    }
}

/// Modern EE-SIM multiplayer chunks start with RTSPhysics. Only the
/// simulation seed belongs in a standalone clock. The host timer's interval,
/// flags and counters never start or modify a worker here.
struct Multiplayer<'a> {
    bytes: &'a [u8],
    seed: u32,
}

impl Multiplayer<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (field, rest) = self.bytes.split_first_chunk()?;
        self.bytes = rest;
        Some(*field)
    }

    fn read(&mut self, field: super::super::save_prim::Primitive<'_>) -> Option<()> {
        use super::super::save_prim::Primitive::*;
        match field {
            ReadU32(v) => *v = u32::from_le_bytes(self.take()?),
            ReadI32(v) => *v = i32::from_le_bytes(self.take()?),
            ReadF32(v) => *v = f32::from_le_bytes(self.take()?),
            ReadBool(v) => {
                *v = match self.take()? {
                    [0] => false,
                    [1] => true,
                    _ => return None,
                }
            }
            _ => return None,
        }
        Some(())
    }
}

impl super::SaveIo for Multiplayer<'_> {
    fn transfer(&mut self, field: super::super::save_prim::Primitive<'_>) -> i32 {
        i32::from(self.read(field).is_none())
    }
}

impl super::PhysicsSave for Multiplayer<'_> {
    fn load_rts(&mut self) -> i32 {
        // Seed, L28, running, seconds/tick, interval, ticks/sec,
        // ticks run, default ticks/sec, stop, slow playback.
        let Some(base) = self.take::<31>() else { return 1 };
        self.seed = u32::from_le_bytes(base[..4].try_into().unwrap());
        i32::from(base[8] > 1 || base[29] > 1 || base[30] > 1)
    }
    fn save_rts(&mut self) -> i32 {
        1
    }
}

impl World {
    /// Restore a current (0.250+) chunk 8 payload. Supply the game speed
    /// from the world settings, not the host timer's seconds per tick.
    /// Return all eight transport counters for the caller's role. As in a
    /// game load, fields absent from the legacy record retain their setup
    /// values. The entire chunk is checked before applying the new clock.
    pub fn restore_native_clock(&mut self, multiplayer: &[u8], speed: f32) -> Result<[u32; 8], &'static str> {
        self.check_pending_load()?;
        let mut input = Multiplayer { bytes: multiplayer, seed: 0 };
        let clock = &self.shared.clock;
        let mut saved = clock.saved();
        if super::load(&mut input, &mut saved, 0, 250) != 0 {
            return Err("invalid native physics record");
        }
        let mut counters = [0; 8];
        for value in &mut counters {
            *value = u32::from_le_bytes(input.take().ok_or("truncated native network counters")?);
        }
        if !input.bytes.is_empty() {
            return Err("trailing native multiplayer bytes");
        }
        let timing = StandaloneTiming::checked(saved, speed)?;
        clock.try_update_state(|state| state.restore_timing(clock.published_time.game_ms().is_some(), timing))?;
        self.shared.random.set_seed(input.seed);
        Ok(counters)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    #[test]
    fn timing_transfer_works_without_session_observers() {
        let mut source = ClockState::default();
        source.configure_rate(16, 1.5, true);
        source.saved.mTicksToProcess = 7;
        let mut target = ClockState::default();
        assert_eq!(target.restore_timing(true, source.checkpoint_timing(false).unwrap()), Err("clock is published"));
        assert!(target.standalone_speed.is_none());
        assert_eq!(target.saved, EeUnitsPhysicsSaved::default());
        target.restore_timing(false, source.checkpoint_timing(false).unwrap()).unwrap();
        assert_eq!(target.saved, source.saved);
        assert_eq!(target.standalone_speed, source.standalone_speed);
        target.saved.mShiftModeClock = f32::INFINITY;
        assert!(target.checkpoint_timing(false).is_err());
    }

    #[test]
    fn only_a_successful_clock_install_updates_the_capture_step() {
        let mut world = World::new();
        world.shared.clock.set_standalone_rate(16, 1.5);
        world.shared.clock.update(|saved| saved.mNumTicksDone = 37);
        let step = world.shared.clock.capture_step.clone();
        // A distinct sentinel detects even republication of the unchanged record.
        step.store(91, Ordering::Release);
        let image = world.checkpoint_clock().unwrap();
        assert_eq!(step.load(Ordering::Acquire), 91);
        world.shared.clock.update(|saved| saved.mNumTicksDone = 10);
        world.shared.clock.publish();
        step.store(91, Ordering::Release);
        let mut invalid = image.clone();
        invalid[MAGIC.len()..MAGIC.len() + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(world.restore_clock(&invalid), Err("invalid standalone timing"));
        assert_eq!(world.restore_clock(&image), Err("clock is published"));
        assert_eq!(step.load(Ordering::Acquire), 91);
        assert_eq!(world.shared.clock.saved().mNumTicksDone, 10);
        world.retire_clock();
        world.restore_clock(&image).unwrap();
        assert_eq!(step.load(Ordering::Acquire), 37);
        assert_eq!(world.checkpoint_clock().unwrap(), image);
    }
}
