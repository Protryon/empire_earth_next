//! Standalone physics clock at a quiescent server boundary. The legacy
//! save recomputes timing values and omits several live counters and flags.
//! EECL v1 stores every word little-endian and each flag as zero or one.
//! Host presentation time and stream observers belong to the receiver.
use super::{ClockState, EeUnitsPhysicsSaved};
use crate::save_versions::SaveVersion;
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
        let timing = self.sampled_timing().checkpoint_timing()?;
        let image = ClockImage {
            timing,
            seed: self.gameplay_seed(),
            effects: self.shared.effect_random.random_seed(),
            jitter: self.shared.effect_random.jitter_seed(),
        };
        Ok(image.encode())
    }

    /// Restore after session setup, before any new draws or queued repairs.
    /// Reject the entire image before changing either timing or randomness.
    pub fn restore_clock(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        self.restore_turn_clock(bytes, None)
    }

    /// A turn carries the area timer twice. Compare both saved words before
    /// installing seeds, creating holders or delivering any template loads.
    pub(crate) fn restore_turn_clock(&mut self, bytes: &[u8], area_ms: Option<f32>) -> Result<(), &'static str> {
        let image = ClockImage::decode(bytes)?;
        if area_ms.is_some_and(|phase| phase.to_bits() != image.timing.saved.area_effects_clock.to_bits()) {
            return Err("inconsistent area clock");
        }
        self.check_pending_load()?;
        self.try_update_timing(|state| state.restore_timing(image.timing))?;
        self.restore_gameplay_seed(image.seed);
        self.shared.effect_random.set_random_seed(image.effects);
        self.shared.effect_random.set_jitter_seed(image.jitter);
        Ok(())
    }
}

impl ClockState {
    fn require_unpublished(&self) -> Result<(), &'static str> {
        if self.live {
            return Err("clock is published");
        }
        Ok(())
    }

    fn checkpoint_timing(&self) -> Result<StandaloneTiming, &'static str> {
        self.require_unpublished()?;
        StandaloneTiming::checked(self.saved, self.standalone_speed.ok_or("standalone rate not installed")?)
    }

    fn restore_timing(&mut self, timing: StandaloneTiming) -> Result<(), &'static str> {
        self.require_unpublished()?;
        self.saved = timing.saved;
        self.standalone_speed = Some(timing.speed);
        Ok(())
    }
}

impl StandaloneTiming {
    fn checked(saved: EeUnitsPhysicsSaved, speed: f32) -> Result<Self, &'static str> {
        if !(speed.is_finite() && speed > 0. && saved.goes_on()) {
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
        out.extend(s.current_tick.to_le_bytes());
        out.extend(s.f84.to_le_bytes());
        out.extend(s.ticks_per_game_second.to_le_bytes());
        out.extend(s.tick_seconds.to_le_bytes());
        out.extend(s.time_of_day_step.to_le_bytes());
        out.extend(s.game_clock.to_le_bytes());
        out.extend(s.tick_time.to_le_bytes());
        out.extend(s.area_effects_clock.to_le_bytes());
        out.extend(s.shift_mode_clock.to_le_bytes());
        out.extend(s.tick_time_ms.to_le_bytes());
        out.extend(s.tick_start_time.to_le_bytes());
        out.extend(s.previous_tick_start_time.to_le_bytes());
        out.extend(s.tick_random.to_le_bytes());
        out.extend(s.num_ticks_done.to_le_bytes());
        out.extend(s.ticks_to_process.to_le_bytes());
        out.extend(s.tick_gap_sum.to_le_bytes());
        out.extend(s.tick_gap_count.to_le_bytes());
        out.extend(s.tick_work_sum.to_le_bytes());
        out.extend(s.tick_work_count.to_le_bytes());
        out.extend(s.auto_save_clock.to_le_bytes());
        out.extend(s.game_time.to_le_bytes());
        out.extend(s.ld4.to_le_bytes());
        out.extend(s.average_physics_update_time.to_le_bytes());
        out.extend(s.average_time_between_physics_ticks.to_le_bytes());
        out.extend(
            [
                s.time_of_day_runs,
                s.game_started,
                s.be2,
                s.civ_timer_runs,
                s.civ_timer_first_warning,
                s.civ_timer_second_warning,
                s.game_over,
                s.be7,
                s.resource_timer_pending,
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
            current_tick: u32::from_le_bytes(word()?),
            f84: f32::from_le_bytes(word()?),
            ticks_per_game_second: f32::from_le_bytes(word()?),
            tick_seconds: f32::from_le_bytes(word()?),
            time_of_day_step: f32::from_le_bytes(word()?),
            game_clock: f32::from_le_bytes(word()?),
            tick_time: f32::from_le_bytes(word()?),
            area_effects_clock: f32::from_le_bytes(word()?),
            shift_mode_clock: f32::from_le_bytes(word()?),
            tick_time_ms: i32::from_le_bytes(word()?),
            tick_start_time: i32::from_le_bytes(word()?),
            previous_tick_start_time: i32::from_le_bytes(word()?),
            tick_random: i32::from_le_bytes(word()?),
            num_ticks_done: u32::from_le_bytes(word()?),
            ticks_to_process: u32::from_le_bytes(word()?),
            tick_gap_sum: u32::from_le_bytes(word()?),
            tick_gap_count: u32::from_le_bytes(word()?),
            tick_work_sum: u32::from_le_bytes(word()?),
            tick_work_count: u32::from_le_bytes(word()?),
            auto_save_clock: i32::from_le_bytes(word()?),
            game_time: i32::from_le_bytes(word()?),
            ld4: i32::from_le_bytes(word()?),
            average_physics_update_time: i32::from_le_bytes(word()?),
            average_time_between_physics_ticks: i32::from_le_bytes(word()?),
            time_of_day_runs: flags[0] != 0,
            game_started: flags[1] != 0,
            be2: flags[2] != 0,
            civ_timer_runs: flags[3] != 0,
            civ_timer_first_warning: flags[4] != 0,
            civ_timer_second_warning: flags[5] != 0,
            game_over: flags[6] != 0,
            be7: flags[7] != 0,
            resource_timer_pending: flags[8] != 0,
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
    fields: crate::units::save_prim::NativeFields<'a>,
    seed: u32,
}

impl super::SaveIo for Multiplayer<'_> {
    fn transfer(&mut self, field: crate::units::save_prim::Primitive<'_>) -> ee_base::fs::Result<()> {
        self.fields.transfer(field)
    }
}

impl super::PhysicsSave for Multiplayer<'_> {
    fn load_rts(&mut self) -> ee_base::fs::Result<()> {
        // Seed, L28, running, seconds/tick, interval, ticks/sec,
        // ticks run, default ticks/sec, stop, slow playback.
        let base = self.fields.take::<31>().ok_or(ee_base::fs::Error::Native)?;
        self.seed = u32::from_le_bytes(base[..4].try_into().unwrap());
        if base[8] > 1 || base[29] > 1 || base[30] > 1 {
            return Err(ee_base::fs::Error::Native);
        }
        Ok(())
    }
    fn save_rts(&mut self) -> ee_base::fs::Result<()> {
        Err(ee_base::fs::Error::Native)
    }
}

impl World {
    /// Restore a current (0.250+) chunk 8 payload. Supply the game speed
    /// from the world settings, not the host timer's seconds per tick.
    /// Return all eight transport counters for the caller's role. As in a
    /// game load, fields absent from the legacy record retain their setup
    /// values. The entire chunk is checked before applying the new clock.
    pub fn restore_native_clock(
        &mut self,
        multiplayer: &[u8],
        speed: f32,
        version: SaveVersion,
    ) -> Result<[u32; 8], &'static str> {
        self.check_pending_load()?;
        let mut input = Multiplayer { fields: crate::units::save_prim::NativeFields(multiplayer), seed: 0 };
        let mut saved = self.saved_physics();
        if super::load(&mut input, &mut saved, version).is_err() {
            return Err("invalid native physics record");
        }
        let mut counters = [0; 8];
        for value in &mut counters {
            *value = u32::from_le_bytes(input.fields.take().ok_or("truncated native network counters")?);
        }
        if !input.fields.0.is_empty() {
            return Err("trailing native multiplayer bytes");
        }
        let timing = StandaloneTiming::checked(saved, speed)?;
        self.try_update_timing(|state| state.restore_timing(timing))?;
        self.restore_gameplay_seed(input.seed);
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
        source.saved.ticks_to_process = 7;
        let mut target = ClockState { live: true, ..Default::default() };
        assert_eq!(target.restore_timing(source.checkpoint_timing().unwrap()), Err("clock is published"));
        assert!(target.standalone_speed.is_none());
        assert_eq!(target.saved, EeUnitsPhysicsSaved::default());
        target.live = false;
        target.restore_timing(source.checkpoint_timing().unwrap()).unwrap();
        assert_eq!(target.saved, source.saved);
        assert_eq!(target.standalone_speed, source.standalone_speed);
        target.saved.shift_mode_clock = f32::INFINITY;
        assert!(target.checkpoint_timing().is_err());
    }

    #[test]
    fn only_a_successful_clock_install_updates_the_capture_step() {
        let mut world = World::new();
        world.set_standalone_rate(16, 1.5);
        world.update_physics(|saved| saved.num_ticks_done = 37);
        let step = world.shared.clock.capture_step.clone();
        // A distinct sentinel detects even republication of the unchanged record.
        step.store(91, Ordering::Release);
        let image = world.checkpoint_clock().unwrap();
        assert_eq!(step.load(Ordering::Acquire), 91);
        world.update_physics(|saved| saved.num_ticks_done = 10);
        world.publish_clock();
        step.store(91, Ordering::Release);
        let mut invalid = image.clone();
        invalid[MAGIC.len()..MAGIC.len() + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(world.restore_clock(&invalid), Err("invalid standalone timing"));
        assert_eq!(world.restore_clock(&image), Err("clock is published"));
        assert_eq!(step.load(Ordering::Acquire), 91);
        assert_eq!(world.saved_physics().num_ticks_done, 10);
        world.retire_clock();
        world.restore_clock(&image).unwrap();
        assert_eq!(step.load(Ordering::Acquire), 37);
        assert_eq!(world.checkpoint_clock().unwrap(), image);
    }
}
