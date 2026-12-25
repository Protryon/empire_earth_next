//! Smoke plume and velocity particle creation and movement.

use super::lifetime::Motion;
use crate::world::effects::EffectRandom;
use crate::world::graphic_effects::GraphicKind;
use ee_base::math::types::Ge3DPoint;

/// `EEE2DSmokePlume`'s state (kind 0xb) and the velocity particle's (kind 0xc, the original's
/// `EEE2DVelocityParticle`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plume {
    /// `mAge`: 0..1 (saved)
    pub age: f32,
    /// `start`: the puff's position (saved)
    pub start: Ge3DPoint,
    /// `mRotation`: random 0..2 pi (saved)
    pub rotation: f32,
    /// `brightness`: random round param 1 by param 2, clamped to 0..1 (saved)
    pub brightness: f32,
    /// `velocity` (kind 0xc only): the line's direction (saved)
    pub velocity: Ge3DPoint,
}

/// What a puff's tick reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlumeTick {
    /// `gPhysics->GetTickSeconds()` (the puff) and `GetTickTime()` (the velocity particle)
    pub tick_seconds: f32,
    pub tick_time: f32,
    /// `gWorld.wind_direction`
    pub wind: Ge3DPoint,
    /// the graphic effect's from here on
    pub duration: u32,
    /// how long (ms) a velocity particle keeps some of its own speed
    pub glide_time: i32,
    pub rise: f32,
    /// the puff stays where it was made
    pub still: bool,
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
        if kind == GraphicKind::VELOCITY_PARTICLE {
            let elapsed = t.tick_time;
            let step = elapsed * 0.125;
            let duration = t.duration as f32;
            self.age += elapsed / duration;
            if self.age <= 1.0 {
                let mut damping = 1.0 - self.age * duration / t.glide_time as f32;
                if damping < 0.0 {
                    damping = 0.0;
                }
                self.start.x += self.velocity.x * damping + t.wind.x * step;
                self.start.y += self.velocity.y * damping + t.wind.y * step;
                self.start.z += (1.0 - self.age) * t.rise * elapsed + self.velocity.z * damping + t.wind.z * step;
                return Motion::Moved;
            }
            return Motion::Finished;
        }
        let elapsed = t.tick_seconds * 1000.0;
        self.age += elapsed / t.duration as f32;
        if self.age <= 1.0 {
            if !t.still {
                let step = elapsed * 0.25;
                self.start.x += self.age * t.wind.x * step;
                self.start.y += t.wind.y * self.age * step;
                self.start.z += (1.0 - self.age) * t.rise * elapsed + t.wind.z * self.age * step;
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
            glide_time: 100,
            wind: Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 },
            ..Default::default()
        };
        let mut p = Plume::default();
        assert_eq!(p.step(GraphicKind::VELOCITY_PARTICLE, &tick), Motion::Moved);
        assert_eq!((p.age, p.start.x), (1.0, 12.5));
        assert_eq!(p.step(GraphicKind::VELOCITY_PARTICLE, &tick), Motion::Finished);
        assert_eq!(p.start.x, 12.5);
        let mut puff = Plume::default();
        assert_eq!(puff.step(GraphicKind::SMOKE_PLUME, &tick), Motion::Stationary);
        assert_eq!((puff.age, puff.start.x), (0.5, 6.25));
    }
}
