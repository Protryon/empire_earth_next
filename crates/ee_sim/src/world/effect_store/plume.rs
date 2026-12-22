//! Smoke plume and velocity particle creation and movement.

use super::lifetime::Motion;
use crate::world::effects::EffectRandom;
use crate::world::graphic_effects::GraphicKind;
use ee_base::math::types::Ge3DPoint;

pub const VELOCITY_PARTICLE: GraphicKind = GraphicKind(0xc);

/// `EEE2DSmokePlume`'s state (kind 0xb) and the velocity particle's (kind 0xc, the original's
/// `EEE2DVelocityParticle`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plume {
    /// `mAge`: 0..1 (saved)
    pub age: f32,
    /// `mStart`: the puff's position (saved)
    pub start: Ge3DPoint,
    /// `mRotation`: random 0..2 pi (saved)
    pub rotation: f32,
    /// `mBrightness`: random round param 1 by param 2, clamped to 0..1 (saved)
    pub brightness: f32,
    /// `mVelocity` (kind 0xc only): the line's direction (saved)
    pub velocity: Ge3DPoint,
}

/// What a puff's tick reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlumeTick {
    /// `gPhysics->GetTickSeconds()` (the puff) and `GetTickTime()` (the velocity particle)
    pub tick_seconds: f32,
    pub tick_time: f32,
    /// `gWorld.mWindDirection`
    pub wind: Ge3DPoint,
    /// the graphic effect's `mDuration`, `mIntParam1`, `GetParam3()`, `mFlag1`
    pub duration: u32,
    pub int_param1: i32,
    pub param3: f32,
    pub flag1: bool,
}

impl Plume {
    /// Rotation and brightness consume exactly two draws in this order.
    pub fn new(rng: &EffectRandom, start: Ge3DPoint, brightness: f32, spread: f32, velocity: Ge3DPoint) -> Self {
        let minimum = brightness - spread;
        let maximum = brightness + spread;
        let rotation = rng.random() * std::f32::consts::TAU;
        let b = rng.random() * (maximum - minimum) + minimum;
        // Preserve the original comparisons on unordered inputs.
        let brightness = if b > 0.0 { b.min(1.0) } else { 0.0 };
        Self { start, age: 0.0, rotation, brightness, velocity }
    }

    /// Only a velocity particle also moves its owning effect. A normal
    /// puff can drift independently of its origin.
    pub fn step(&mut self, kind: GraphicKind, t: &PlumeTick) -> Motion {
        if kind == VELOCITY_PARTICLE {
            let elapsed = t.tick_time;
            let step = elapsed * 0.125;
            let duration = t.duration as f32;
            self.age += elapsed / duration;
            if self.age <= 1.0 {
                let mut damping = 1.0 - self.age * duration / t.int_param1 as f32;
                if damping < 0.0 {
                    damping = 0.0;
                }
                self.start.x += self.velocity.x * damping + t.wind.x * step;
                self.start.y += self.velocity.y * damping + t.wind.y * step;
                self.start.z += (1.0 - self.age) * t.param3 * elapsed + self.velocity.z * damping + t.wind.z * step;
                return Motion::Moved;
            }
            return Motion::Finished;
        }
        let elapsed = t.tick_seconds * 1000.0;
        self.age += elapsed / t.duration as f32;
        if self.age <= 1.0 {
            if !t.flag1 {
                let step = elapsed * 0.25;
                self.start.x += self.age * t.wind.x * step;
                self.start.y += t.wind.y * self.age * step;
                self.start.z += (1.0 - self.age) * t.param3 * elapsed + t.wind.z * self.age * step;
            }
            Motion::Stationary
        } else {
            Motion::Finished
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn particle_and_puff_use_their_own_clock_and_motion() {
        let tick = PlumeTick {
            tick_time: 100.0,
            tick_seconds: 0.05,
            duration: 100,
            int_param1: 100,
            wind: Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 },
            ..Default::default()
        };
        let mut p = Plume::default();
        assert_eq!(p.step(VELOCITY_PARTICLE, &tick), Motion::Moved);
        assert_eq!((p.age, p.start.x), (1.0, 12.5));
        assert_eq!(p.step(VELOCITY_PARTICLE, &tick), Motion::Finished);
        assert_eq!(p.start.x, 12.5);
        let mut puff = Plume::default();
        assert_eq!(puff.step(GraphicKind(0xb), &tick), Motion::Stationary);
        assert_eq!((puff.age, puff.start.x), (0.5, 6.25));
    }
}
