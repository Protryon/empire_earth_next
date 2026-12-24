//! Smoke generators decide emission and expiry on the simulation clock.
//! Random draws for tag points and destruction lines are lazy because
//! creating each child can also consume the session effect stream.

use crate::world::effects::EffectRandom;
use crate::world::graphic_effects::GraphicKind;
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::math::um;

pub const DEAD: i32 = 0x1773;

/// `EEE3DSmokeGenerator`'s state (and the destruction smoke's radius, kind 0x1e).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Smoke {
    /// `time`: milliseconds alive (saved)
    pub time: f32,
    /// `mSinceEmit`: milliseconds since the last puff (saved)
    pub since_emit: f32,
    /// `radius` (kind 0x1e only): half the unit class's scale (saved)
    pub radius: f32,
}

/// What a smoke generator's tick reads (the C++ fills it from the world; the unit's fields only with a unit).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SmokeTick {
    /// `gPhysics->GetTickSeconds()`
    pub tick_seconds: f32,
    /// `gPhysics->GetTickTime()`
    pub tick_time: f32,
    pub has_unit: bool,
    /// the unit's position (its physical model's location)
    pub unit_position: Ge3DPoint,
    /// the unit's command type (`GetCommandType()`; the damage smoke's: its command's `kind`, 0 without one)
    pub unit_command: i32,
    /// the unit's hit points and its stats' maximum (the damage smoke)
    pub hit_points: i32,
    pub max_hit_points: i32,
    /// the graphic effect's `duration`, `time1`, `time2`, `GetParam1()`, `GetParam2()`
    pub duration: u32,
    pub time1: u32,
    pub time2: i32,
    pub param1: f32,
    pub param2: f32,
    /// the damage smoke's tag points of kind 0 (in the unit's frame and scaled location): whether the list exists
    /// and its size
    pub has_tag_points: bool,
    pub tag_point_count: u32,
}

/// The destruction smoke's set-up reads: the graphic effect's `param2` (the speed), `GetParam1()` and
/// `int_param1`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SmokeSetUp {
    pub param1: f32,
    pub param2: f32,
    pub int_param1: i32,
}

#[derive(Debug, PartialEq)]
pub enum Emission {
    None,
    /// A plain generator ignores the result of child creation.
    Puff(Ge3DPoint),
    /// Damage smoke propagates the final child result. A missing list
    /// emits at the unit while an empty list emits nothing.
    DamageAtUnit(Ge3DPoint),
    DamageAtTags(u32),
}

#[derive(Debug, PartialEq)]
pub struct SmokeStep {
    pub expired: bool,
    pub emission: Emission,
    interval: Option<f32>,
}

impl SmokeStep {
    /// Consume exactly one interval after all children have been placed.
    pub fn complete(self, smoke: &mut Smoke) {
        if let Some(interval) = self.interval {
            smoke.since_emit -= interval;
        }
    }
}

impl Smoke {
    pub fn step(&mut self, kind: GraphicKind, origin: Ge3DPoint, t: &SmokeTick, rng: &EffectRandom) -> SmokeStep {
        if kind == GraphicKind::DAMAGE_SMOKE {
            return self.damage_step(t);
        }
        let delta = t.tick_seconds * 1000.0;
        self.time += delta;
        self.since_emit += delta;
        let (center, expired) = if t.has_unit {
            (t.unit_position, t.unit_command == DEAD)
        } else {
            (origin, self.time > t.duration as f32)
        };
        let mut step = SmokeStep { expired, emission: Emission::None, interval: None };
        let interval = t.time1 as f32;
        if self.since_emit >= interval {
            // A destruction puff still consumes all three random draws.
            let p = Ge3DPoint {
                x: t.param1 * (0.5 - rng.random()) + center.x,
                y: (0.5 - rng.random()) * t.param1 + center.y,
                z: (0.5 - rng.random()) * t.param1 + center.z,
            };
            if kind != GraphicKind::DESTRUCTION_SMOKE {
                step.emission = Emission::Puff(p);
            }
            step.interval = Some(interval);
        }
        step
    }

    fn damage_step(&mut self, t: &SmokeTick) -> SmokeStep {
        let health = t.hit_points as f32 / t.max_hit_points as f32;
        self.since_emit += t.tick_time;
        let mut step = SmokeStep { expired: true, emission: Emission::None, interval: None };
        if t.unit_command != DEAD && health < t.param2 {
            step.expired = false;
            // Mixed signed/unsigned subtraction in the original wraps at 32 bits.
            let span = (t.time2 as u32).wrapping_sub(t.time1) as f32;
            let interval = um::lrintf(span * (health / t.param2) + t.time1 as f32) as u32;
            if self.since_emit >= interval as f32 {
                step.emission = if t.has_tag_points {
                    Emission::DamageAtTags(t.tag_point_count)
                } else {
                    Emission::DamageAtUnit(t.unit_position)
                };
                step.interval = Some(interval as f32);
            }
        }
        step
    }
}

impl SmokeTick {
    pub fn damage_puff(&self, center: Ge3DPoint, rng: &EffectRandom) -> Ge3DPoint {
        let spread = |v| (0.5 - rng.random()) * self.param1 + v;
        Ge3DPoint { x: spread(center.x), y: spread(center.y), z: spread(center.z) }
    }
}

impl SmokeSetUp {
    /// Generate one line at a time so each child can run before the next draw.
    pub fn lines<'a>(
        &self,
        kind: GraphicKind,
        radius: f32,
        center: Ge3DPoint,
        rng: &'a EffectRandom,
    ) -> impl Iterator<Item = (Ge3DPoint, Ge3DPoint)> + 'a {
        let count = if kind == GraphicKind::DESTRUCTION_SMOKE {
            um::lrintf(radius / self.param1 * self.int_param1 as f32) as u32
        } else {
            0
        };
        let speed = self.param2;
        let mut turn = GeTransformation::default();
        for i in 0..4 {
            turn.m[i][i] = 1.0;
        }
        (0..count).map(move |_| {
            let a = rng.random();
            let b = rng.random();
            let distance = (1.0 - a * b) * radius;
            let yaw = rng.random() * std::f32::consts::TAU;
            turn.set_orientation(ee_base::math::transform::RotationOrder::Ypr, yaw, 0.0, 0.0);
            let rotated = turn.apply_point(Ge3DPoint { x: distance, y: 0.0, z: 0.0 });
            let start = Ge3DPoint { x: rotated.x + center.x, y: rotated.y + center.y, z: center.z };
            let direction = Ge3DPoint { x: rotated.x * speed, y: rotated.y * speed, z: 0.0 };
            (start, direction)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn final_puff_still_draws_and_consumes_only_one_interval() {
        let rng = EffectRandom::default();
        let mut smoke = Smoke::default();
        let tick = SmokeTick { tick_seconds: 0.5, time1: 100, duration: 300, ..Default::default() };
        let step = smoke.step(GraphicKind::SMOKE_GENERATOR, Ge3DPoint::default(), &tick, &rng);
        assert!(step.expired);
        assert!(matches!(step.emission, Emission::Puff(_)));
        assert_eq!(smoke.since_emit, 500.0);
        step.complete(&mut smoke);
        assert_eq!(smoke.since_emit, 400.0);
        let mut destruction = Smoke::default();
        let other = EffectRandom::default();
        let step = destruction.step(GraphicKind::DESTRUCTION_SMOKE, Ge3DPoint::default(), &tick, &other);
        assert_eq!(step.emission, Emission::None);
        assert_eq!(other.random_seed(), rng.random_seed());
    }
    #[test]
    fn damage_smoke_distinguishes_missing_and_empty_tags() {
        let rng = EffectRandom::default();
        let mut smoke = Smoke::default();
        let tick = SmokeTick {
            tick_time: 300.0,
            hit_points: 25,
            max_hit_points: 100,
            param2: 0.5,
            time1: 100,
            time2: 500,
            ..Default::default()
        };
        let step = smoke.step(GraphicKind::DAMAGE_SMOKE, Ge3DPoint::default(), &tick, &rng);
        assert_eq!(step.emission, Emission::DamageAtUnit(tick.unit_position));
        step.complete(&mut smoke);
        assert_eq!(smoke.since_emit, 0.0);
        let empty = SmokeTick { has_tag_points: true, ..tick };
        assert_eq!(
            smoke.step(GraphicKind::DAMAGE_SMOKE, Ge3DPoint::default(), &empty, &rng).emission,
            Emission::DamageAtTags(0)
        );
        let healed = SmokeTick { hit_points: 50, ..tick };
        assert!(smoke.step(GraphicKind::DAMAGE_SMOKE, Ge3DPoint::default(), &healed, &rng).expired);
    }
}
