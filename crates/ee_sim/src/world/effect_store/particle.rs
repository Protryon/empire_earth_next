//! Particle motion is calculated at queue time. The next physics step
//! consumes the pending position exactly once. Terrain queries stay with
//! the caller, with each query determined by the previous result.

use super::lifetime::Motion;
use crate::world::effects::EffectRandom;
use crate::world::graphic_effects::GraphicKind;
use ee_base::math::types::Ge3DPoint;
use ee_base::math::um;

/// `EEE2DParticle`'s and `EEE3DParticle`'s state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Particle {
    /// `velocity` (saved)
    pub velocity: Ge3DPoint,
    /// the renderer's moved position (2D `mDrawPosition`, 3D `position`)
    pub draw_position: Ge3DPoint,
    /// 0..1 (2D `mDrawAge`, 3D `mLifeFraction`)
    pub draw_age: f32,
    /// `mAge`: ms (saved)
    pub age: f32,
    /// 2D `mRotation`, 3D `mYaw` (saved), 3D `pitch`, `roll` (saved)
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    /// `brightness` (saved)
    pub brightness: f32,
    /// `mLastTime`: the game clock at the last move (saved)
    pub last_time: f32,
    /// `duration`
    pub duration: f32,
    /// `mMoved`: the renderer moved it (the tick applies the position)
    pub moved: bool,
}

/// What a particle's set-up reads from its graphic effect. The brightness is drawn at random within the spread on both
/// sides.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParticleSetUp {
    pub fixed_turn: bool,
    pub brightness: f32,
    pub brightness_spread: f32,
}

/// What a particle's move reads (the C++ fills it per call).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParticleTick {
    /// `gPhysics->mGameClock`, `game_over`
    pub now: f32,
    pub game_over: bool,
    /// `gWorld.wind_direction`
    pub wind: Ge3DPoint,
    /// the effect's position (2D: `position`; 3D: the transformation's)
    pub position: Ge3DPoint,
    /// the graphic effect's from here on (see [`ParticleMotion`])
    pub duration: u32,
    pub rise: f32,
    pub gravity: f32,
    pub wind_share: f32,
    pub restitution: f32,
    pub drag: f32,
    pub bounces: bool,
}

/// What a particle's or an emitter's move reads: the wind and the graphic effect's own numbers, in tiles and seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParticleMotion {
    pub wind: Ge3DPoint,
    /// how fast it rises whatever its velocity
    pub rise: f32,
    pub gravity: f32,
    /// how much of the wind carries it
    pub wind_share: f32,
    /// how much of its speed a bounce gives back
    pub restitution: f32,
    pub drag: f32,
    /// off the ground; it then also ends off the map
    pub bounces: bool,
}

impl ParticleMotion {
    pub fn advance(&self, velocity: &mut Ge3DPoint, origin: Ge3DPoint, step: f32) -> Ge3DPoint {
        let drag = -self.drag;
        let v = *velocity;
        let fall = -self.gravity + v.z * drag;
        *velocity = Ge3DPoint { x: v.x * drag * step + v.x, y: v.y * drag * step + v.y, z: fall * step + v.z };
        Ge3DPoint {
            x: self.wind_share * self.wind.x * step + velocity.x * step + origin.x,
            y: self.wind_share * self.wind.y * step + velocity.y * step + origin.y,
            z: self.wind_share * self.wind.z * step + self.rise * step + velocity.z * step + origin.z,
        }
    }

    pub fn terrain_tile(&self, position: Ge3DPoint) -> Option<[u32; 2]> {
        self.bounces.then(|| [um::floor_unsigned(position.x), um::floor_unsigned(position.y)])
    }
}

/// Snap to the surface only when moving into it. The velocity projection
/// uses z, y, x order to preserve the original rounding.
pub fn bounce(position: &mut Ge3DPoint, velocity: &mut Ge3DPoint, height: f32, n: Ge3DPoint, restitution: f32) {
    let speed = dot(n, *velocity);
    if speed < 0.0 {
        position.z = height;
        let scale = speed * (-1.0 - restitution) / dot(n, n);
        let v = *velocity;
        *velocity = Ge3DPoint { x: n.x * scale + v.x, y: n.y * scale + v.y, z: n.z * scale + v.z };
    }
}

/// `GEVector::DotProduct` (`v.z * n.z + v.y * n.y + v.x * n.x`).
fn dot(n: Ge3DPoint, v: Ge3DPoint) -> f32 {
    v.z * n.z + v.y * n.y + v.x * n.x
}

/// The only terrain inputs needed are the answers to the queries issued.
/// Supplying a normal ends the query chain even for a glancing bounce.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Update {
    Complete,
    Finished,
    Terrain(Contact),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub position: Ge3DPoint,
    pub tile: [u32; 2],
    model: bool,
    duration: f32,
    restitution: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    AboveGround,
    CheckSpace,
    Solid,
}

impl Contact {
    pub fn off_map(self) -> Update {
        if self.model {
            Update::Complete
        } else {
            Update::Finished
        }
    }

    /// Sprites ignore space tiles. Models bounce on all valid terrain.
    pub fn surface(&self, height: f32) -> Surface {
        if self.position.z <= height {
            if self.model {
                Surface::Solid
            } else {
                Surface::CheckSpace
            }
        } else {
            Surface::AboveGround
        }
    }

    pub fn resolve(mut self, p: &mut Particle, surface: Option<(f32, Ge3DPoint)>) {
        if let Some((height, n)) = surface {
            bounce(&mut self.position, &mut p.velocity, height, n, self.restitution);
        }
        p.queue(self.position, self.duration);
    }
}

impl Particle {
    pub fn set_up(&mut self, kind: GraphicKind, rng: &EffectRandom, s: &ParticleSetUp) {
        let turn = || if !s.fixed_turn { rng.random() * std::f32::consts::TAU } else { 0.0 };
        self.age = 0.0;
        self.yaw = turn();
        let maximum = if kind == GraphicKind::PARTICLE_3D {
            self.pitch = turn();
            self.roll = turn();
            s.brightness_spread + s.brightness
        } else {
            s.brightness + s.brightness_spread
        };
        let minimum = s.brightness - s.brightness_spread;
        let b = rng.random() * (maximum - minimum) + minimum;
        self.brightness = if b > 0.0 { b.min(1.0) } else { 0.0 };
    }

    fn queue(&mut self, position: Ge3DPoint, duration: f32) {
        self.draw_age = self.age / duration;
        self.draw_position = position;
        self.moved = true;
    }

    pub fn update(&mut self, kind: GraphicKind, t: &ParticleTick) -> Update {
        let model = kind == GraphicKind::PARTICLE_3D;
        let elapsed = t.now - self.last_time;
        if elapsed.is_nan() || elapsed.abs() <= 0.0001 || (!model && t.game_over) {
            return Update::Complete;
        }
        self.last_time = t.now;
        self.age += elapsed;
        let duration = t.duration as f32;
        if self.age.is_nan() || self.age > duration {
            return Update::Finished;
        }
        let motion = ParticleMotion {
            wind: t.wind,
            rise: t.rise,
            gravity: t.gravity,
            wind_share: t.wind_share,
            restitution: t.restitution,
            drag: t.drag,
            bounces: t.bounces,
        };
        let position = motion.advance(&mut self.velocity, t.position, elapsed / 1000.0);
        if let Some(tile) = motion.terrain_tile(position) {
            Update::Terrain(Contact { position, tile, model, duration, restitution: t.restitution })
        } else {
            self.queue(position, duration);
            Update::Complete
        }
    }

    pub fn step(&mut self, kind: GraphicKind, now: f32) -> Motion {
        let age = now - self.last_time + self.age;
        // Model particles survive an unordered comparison, sprites do not.
        if age > self.duration || (kind != GraphicKind::PARTICLE_3D && (age.is_nan() || self.duration.is_nan())) {
            Motion::Finished
        } else if std::mem::take(&mut self.moved) {
            Motion::Moved
        } else {
            Motion::Stationary
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contact_and_step_consume_a_bounce_once() {
        let mut p =
            Particle { duration: 1000.0, velocity: Ge3DPoint { x: 0.0, y: 0.0, z: -2.0 }, ..Default::default() };
        let tick = ParticleTick { duration: 1000, now: 500.0, bounces: true, restitution: 0.5, ..Default::default() };
        let Update::Terrain(contact) = p.update(GraphicKind::PARTICLE_3D, &tick) else {
            panic!("expected terrain query")
        };
        assert_eq!(contact.position.z, -1.0);
        assert_eq!(contact.off_map(), Update::Complete);
        assert_eq!(contact.surface(-2.0), Surface::AboveGround);
        assert_eq!(contact.surface(0.0), Surface::Solid);
        assert!(!p.moved);
        contact.resolve(&mut p, Some((0.0, Ge3DPoint { x: 0.0, y: 0.0, z: 1.0 })));
        assert_eq!((p.draw_age, p.draw_position.z, p.velocity.z), (0.5, 0.0, 1.0));
        assert_eq!(p.step(GraphicKind::PARTICLE_3D, 1000.0), Motion::Moved);
        assert_eq!(p.step(GraphicKind::PARTICLE_3D, 1000.0), Motion::Stationary);
        assert_eq!(p.step(GraphicKind::PARTICLE_3D, 1001.0), Motion::Finished);
    }
    #[test]
    fn sprites_check_space_and_expire_off_map() {
        let mut p = Particle::default();
        let tick = ParticleTick { duration: 1000, now: 500.0, bounces: true, ..Default::default() };
        let Update::Terrain(contact) = p.update(GraphicKind::PARTICLE_2D, &tick) else {
            panic!("expected terrain query")
        };
        assert_eq!(contact.surface(0.0), Surface::CheckSpace);
        assert_eq!(contact.off_map(), Update::Finished);
        assert!(!p.moved);
    }

    #[test]
    fn sprite_and_model_expiry_differ_on_unordered_time() {
        let mut p = Particle::default();
        assert_eq!(p.step(GraphicKind::PARTICLE_3D, f32::NAN), Motion::Stationary);
        assert_eq!(p.step(GraphicKind::PARTICLE_2D, f32::NAN), Motion::Finished);
    }
}
