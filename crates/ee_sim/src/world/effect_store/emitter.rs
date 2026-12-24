//! Emitter motion policy, lifetime and particle bursts. Line generation
//! reads the effect stream one child at a time, including on the first tick.

use crate::world::effects::EffectRandom;
use ee_base::math::types::{Ge3DPoint, GeTransformation, GeVector};

/// `EEE3DParticleEmitter`'s state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Emitter {
    /// `mVelocity` (saved)
    pub velocity: Ge3DPoint,
    /// `mTagPoint`: the unit's tag point it follows (saved)
    pub tag_point: u32,
    /// `mTime`: ms running (saved)
    pub time: f32,
    /// `mEmitTime`: ms to the next burst (saved)
    pub emit_time: f32,
    /// not `mIsFirstStep`: the emitter has stepped (its first step starts its animation sound afresh)
    pub stepped: bool,
}

/// What an emitter's step reads of its unit (`EEE3DParticleEmitter::Step`, 0xf6417; `emitter_unit`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EmitterUnit {
    /// the effect has a unit, a complex one
    pub has_unit: bool,
    pub complex: bool,
    /// the complex unit's command is the dead one (`kActionDead`); the unit's hit points (`GetHitPoints`)
    pub dead: bool,
    pub hit_points: i32,
    /// a complex unit followed (the graphic effect's flag 1): whether its turret part has no such tag point, the tag
    /// point's location at the unit's frame in its scaled location (its position without a tag point list), and that
    /// location
    pub tag_missing: bool,
    pub location: Ge3DPoint,
    pub transformation: GeTransformation,
}

/// What the emitter's burst reads: the graphic effect's `mIntParam3` (particles a burst), `emit_position_spread`,
/// `is_emit_flat`, `GetParam1()`..`GetParam6()` (pitch, yaw and speed: centre and spread), `mIntParam1`/`mIntParam2`
/// (the countdown's centre and spread).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EmitterBurst {
    pub count: u32,
    pub position_spread: f32,
    pub flat: bool,
    pub param1: f32,
    pub param2: f32,
    pub param3: f32,
    pub param4: f32,
    pub param5: f32,
    pub param6: f32,
    pub int_param1: i32,
    pub int_param2: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    FollowTag,
    Fixed,
    Drift { keep_orientation: bool },
}

impl EmitterUnit {
    pub fn path(&self, follow: bool) -> Path {
        if self.has_unit && follow {
            if self.complex {
                Path::FollowTag
            } else {
                Path::Fixed
            }
        } else {
            Path::Drift { keep_orientation: self.has_unit && self.complex }
        }
    }

    pub fn expired(&self, time: f32, duration: u32, until_dead: bool, ends_with_unit: bool) -> bool {
        let over = time > duration as f32;
        if !self.has_unit {
            over
        } else if until_dead {
            if self.complex {
                self.dead
            } else {
                self.hit_points <= 0
            }
        } else {
            over || (ends_with_unit && self.hit_points <= 0)
        }
    }
}

impl Emitter {
    pub fn begin(&mut self, seconds: f32) -> f32 {
        let delta = seconds * 1000.0;
        self.time += delta;
        delta
    }

    pub fn burst_due(&mut self, delta: f32) -> bool {
        self.emit_time -= delta;
        self.emit_time <= 0.0
    }

    /// Draw the next countdown only after the last line's child has run,
    /// including when the current burst is empty.
    pub fn reset_countdown(&mut self, rng: &EffectRandom, b: &EmitterBurst) {
        self.emit_time = spread(rng, b.int_param2 as f32, b.int_param1 as f32);
    }
}

fn spread(rng: &EffectRandom, spread: f32, center: f32) -> f32 {
    (0.5 - rng.random()) * spread + center
}

impl EmitterBurst {
    pub fn lines<'a>(
        &'a self,
        rng: &'a EffectRandom,
        location: Ge3DPoint,
        transformation: GeTransformation,
    ) -> impl Iterator<Item = (Ge3DPoint, Ge3DPoint)> + 'a {
        (0..self.count).map(move |_| {
            let p = Ge3DPoint {
                x: spread(rng, self.position_spread, location.x),
                y: spread(rng, self.position_spread, location.y),
                z: if self.flat { location.z } else { spread(rng, self.position_spread, location.z) },
            };
            let pitch = spread(rng, self.param2, self.param1);
            let yaw = spread(rng, self.param4, self.param3);
            let speed = spread(rng, self.param6, self.param5);
            let mut turn = transformation;
            turn.revolve(yaw, pitch, 0.0);
            let d = turn.apply_vector(GeVector { x: 0.0, y: 0.0, z: 1.0 });
            (p, Ge3DPoint { x: speed * d.x, y: speed * d.y, z: speed * d.z })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complex_followers_use_tag_transform_and_command_death() {
        let complex = EmitterUnit { has_unit: true, complex: true, ..Default::default() };
        assert_eq!(complex.path(true), Path::FollowTag);
        assert_eq!(complex.path(false), Path::Drift { keep_orientation: true });
        assert!(!complex.expired(501.0, 500, true, true));
        assert!(complex.expired(500.0, 500, false, true));
        assert!(!complex.expired(500.0, 500, false, false));
        let simple = EmitterUnit { complex: false, ..complex };
        assert_eq!(simple.path(true), Path::Fixed);
        assert!(simple.expired(0.0, 500, true, false));
        let detached = EmitterUnit::default();
        assert_eq!(detached.path(true), Path::Drift { keep_orientation: false });
        assert!(detached.expired(501.0, 500, true, false));
    }

    #[test]
    fn burst_interleaves_child_draws_before_countdown() {
        let rng = EffectRandom::default();
        let expected = EffectRandom::default();
        let mut emitter = Emitter::default();
        let b = EmitterBurst {
            count: 2,
            position_spread: 1.0,
            flat: true,
            int_param1: 50,
            int_param2: 10,
            ..Default::default()
        };
        let delta = emitter.begin(0.1);
        assert!(emitter.burst_due(delta));
        let lines = b.lines(&rng, Ge3DPoint::default(), GeTransformation::default());
        assert_eq!(rng.random_seed(), expected.random_seed());
        for (point, _) in lines {
            assert_eq!(point.x, 0.5 - expected.random());
            for _ in 0..4 {
                expected.random();
            }
            assert_eq!(rng.random(), expected.random());
        }
        emitter.reset_countdown(&rng, &b);
        assert_eq!(emitter.emit_time, (0.5 - expected.random()) * 10.0 + 50.0);
        assert!(!emitter.burst_due(10.0));
    }
}
