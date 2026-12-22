//! Lifetime and movement for transient effects. Keep normalized ages
//! separate from the millisecond clocks used for rising effects.

use crate::world::graphic_effects::GraphicKind;
use ee_base::math::types::GeTransformation;
use ee_base::math::um;

pub const SCREEN_FLASH: GraphicKind = GraphicKind(0x46);
pub const WATER_RIPPLE: GraphicKind = GraphicKind(0x22);
pub const BLAST_WAVE: GraphicKind = GraphicKind(0x18);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgeStep {
    Active,
    Finished,
    CheckBlocked([i32; 2]),
}

/// Standard splash, shockwave and battlefield ambient effects live through age one.
pub fn expired(age: &mut f32, elapsed_ms: f32, duration: u32) -> bool {
    *age += elapsed_ms / duration as f32;
    *age > 1.0
}

pub fn age_step(
    kind: GraphicKind,
    age: &mut f32,
    transform: &mut GeTransformation,
    seconds: f32,
    duration: u32,
) -> AgeStep {
    let past_end = expired(age, seconds * 1000.0, duration);
    if kind == WATER_RIPPLE {
        if *age <= 1.0 {
            transform.m[2][3] = 0.0;
            let y = um::floor(transform.m[1][3]);
            let x = um::floor(transform.m[0][3]);
            return AgeStep::CheckBlocked([x, y]);
        }
        return AgeStep::Finished;
    }
    if past_end || (kind == SCREEN_FLASH && *age == 1.0) {
        AgeStep::Finished
    } else {
        AgeStep::Active
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Stationary,
    Moved,
    Finished,
}

/// What the timed effects' `Step` reads: the tick in seconds and in ms (`GetTickSeconds`, `GetTickTime`), the
/// graphic effect's duration (ms), the speed (the time warp's param 1, the teleport's param 2) and flag 1 (sinking).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TimedTick {
    pub tick_seconds: f32,
    pub tick_time: f32,
    pub duration: u32,
    pub speed: f32,
    pub sinking: bool,
}

impl TimedTick {
    pub fn step(&self, kind: GraphicKind, age: &mut f32, aging: bool, z: &mut f32) -> Motion {
        if kind == BLAST_WAVE {
            if aging && expired(age, self.tick_time, self.duration) {
                return Motion::Finished;
            }
            return Motion::Stationary;
        }
        *age += self.tick_seconds * 1000.0;
        if *age <= self.duration as f32 {
            if self.sinking {
                *z -= self.speed * self.tick_seconds;
            } else {
                *z += self.speed * self.tick_seconds;
            }
            Motion::Moved
        } else {
            Motion::Finished
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flash_ends_on_boundary_and_ripple_checks_the_tile() {
        let mut t = GeTransformation::default();
        t.m[2][3] = 3.0;
        t.m[1][3] = 5.5;
        let mut age = 0.5;
        assert_eq!(age_step(SCREEN_FLASH, &mut age, &mut t, 0.5, 1000), AgeStep::Finished);
        assert_eq!(age_step(WATER_RIPPLE, &mut age, &mut t, 0.0, 1000), AgeStep::CheckBlocked([0, 5]));
        assert_eq!(t.m[2][3], 0.0);
        assert_eq!(age_step(WATER_RIPPLE, &mut age, &mut t, 0.01, 1000), AgeStep::Finished);
    }

    #[test]
    fn blast_waits_for_aging_and_rising_effects_move_through_expiry_boundary() {
        let tick = TimedTick { tick_seconds: 0.25, tick_time: 500.0, duration: 500, speed: 4.0, sinking: true };
        let mut age = 0.0;
        let mut z = 1.0;
        assert_eq!(tick.step(BLAST_WAVE, &mut age, false, &mut z), Motion::Stationary);
        assert_eq!(age, 0.0);
        assert_eq!(tick.step(BLAST_WAVE, &mut age, true, &mut z), Motion::Stationary);
        assert_eq!(age, 1.0);
        assert_eq!(tick.step(BLAST_WAVE, &mut age, true, &mut z), Motion::Finished);
        age = 250.0;
        assert_eq!(tick.step(GraphicKind(0x44), &mut age, false, &mut z), Motion::Moved);
        assert_eq!((age, z), (500.0, 0.0));
        assert_eq!(tick.step(GraphicKind(0x44), &mut age, false, &mut z), Motion::Finished);
        assert_eq!(z, 0.0);
    }
}
