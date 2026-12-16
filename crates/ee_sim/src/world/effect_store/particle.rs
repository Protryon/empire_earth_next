//! Particle motion is calculated at queue time. The next physics step
//! consumes the pending position exactly once. Terrain queries stay with
//! the caller, with each query determined by the previous result.

use super::lifetime::Motion;
use crate::world::effects::EffectRandom;
use crate::world::graphic_effects::GraphicKind;
use ee_base::math::types::Ge3DPoint;
use ee_base::math::um;

pub const MODEL: GraphicKind = GraphicKind(0x39);

/// `EEE2DParticle`'s and `EEE3DParticle`'s state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Particle {
    /// `mVelocity` (saved)
    pub velocity: Ge3DPoint,
    /// the renderer's moved position (2D `mDrawPosition`, 3D `mPosition`)
    pub draw_position: Ge3DPoint,
    /// 0..1 (2D `mDrawAge`, 3D `mLifeFraction`)
    pub draw_age: f32,
    /// `mAge`: ms (saved)
    pub age: f32,
    /// 2D `mRotation`, 3D `mYaw` (saved), 3D `mPitch`, `mRoll` (saved)
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    /// `mBrightness` (saved)
    pub brightness: f32,
    /// `mLastTime`: the game clock at the last move (saved)
    pub last_time: f32,
    /// `mDuration`
    pub duration: f32,
    /// `mMoved`: the renderer moved it (the tick applies the position)
    pub moved: bool,
}

/// What a particle's set-up reads from its graphic effect: `mIntParam1` (0: random turn), `GetParam2()`,
/// `GetParam3()` and (the 3D particle's other spelling of the same values) `mParam2`, `mParam3`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParticleSetUp {
    pub int_param1: i32,
    pub param2: f32,
    pub param3: f32,
}

/// What a particle's move reads (the C++ fills it per call).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParticleTick {
    /// `gPhysics->mGameClock`, `mGameOver`
    pub now: f32,
    pub game_over: bool,
    /// `gWorld.mWindDirection`
    pub wind: Ge3DPoint,
    /// the effect's position (2D: `mPosition`; 3D: the transformation's)
    pub position: Ge3DPoint,
    /// the graphic effect's `mDuration`, `mParam4`, `mParam8`, `GetParam9()`, `GetParam10()`, `mParam11`, `mFlag2`
    pub duration: u32,
    pub param4: f32,
    pub param8: f32,
    pub param9: f32,
    pub param10: f32,
    pub param11: f32,
    pub flag2: bool,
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

    pub fn resolve(mut self, p: &mut Particle, bounce: Option<(f32, Ge3DPoint)>) {
        if let Some((height, n)) = bounce {
            let speed = dot(n, p.velocity);
            if speed < 0.0 {
                self.position.z = height;
                let scale = speed * (-1.0 - self.restitution) / dot(n, n);
                let v = p.velocity;
                p.velocity = Ge3DPoint { x: n.x * scale + v.x, y: n.y * scale + v.y, z: n.z * scale + v.z };
            }
        }
        p.queue(self.position, self.duration);
    }
}

impl Particle {
    pub fn set_up(&mut self, kind: GraphicKind, rng: &EffectRandom, s: &ParticleSetUp) {
        let turn = || if s.int_param1 == 0 { rng.random() * std::f32::consts::TAU } else { 0.0 };
        self.age = 0.0;
        self.yaw = turn();
        let maximum = if kind == MODEL {
            self.pitch = turn();
            self.roll = turn();
            s.param3 + s.param2
        } else {
            s.param2 + s.param3
        };
        let minimum = s.param2 - s.param3;
        let b = rng.random() * (maximum - minimum) + minimum;
        self.brightness = if b > 0.0 { b.min(1.0) } else { 0.0 };
    }

    fn queue(&mut self, position: Ge3DPoint, duration: f32) {
        self.draw_age = self.age / duration;
        self.draw_position = position;
        self.moved = true;
    }

    pub fn update(&mut self, kind: GraphicKind, t: &ParticleTick) -> Update {
        let model = kind == MODEL;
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
        let step = elapsed / 1000.0;
        let drag = -t.param11;
        let v = self.velocity;
        let fall = -t.param8 + v.z * drag;
        self.velocity = Ge3DPoint { x: v.x * drag * step + v.x, y: v.y * drag * step + v.y, z: fall * step + v.z };
        let position = Ge3DPoint {
            x: t.param9 * t.wind.x * step + self.velocity.x * step + t.position.x,
            y: t.param9 * t.wind.y * step + self.velocity.y * step + t.position.y,
            z: t.param9 * t.wind.z * step + t.param4 * step + self.velocity.z * step + t.position.z,
        };
        if t.flag2 {
            let tile = [um::floor_unsigned(position.x), um::floor_unsigned(position.y)];
            Update::Terrain(Contact { position, tile, model, duration, restitution: t.param10 })
        } else {
            self.queue(position, duration);
            Update::Complete
        }
    }

    pub fn step(&mut self, kind: GraphicKind, now: f32) -> Motion {
        let age = now - self.last_time + self.age;
        // Model particles survive an unordered comparison, sprites do not.
        if age > self.duration || (kind != MODEL && (age.is_nan() || self.duration.is_nan())) {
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
        let tick = ParticleTick { duration: 1000, now: 500.0, flag2: true, param10: 0.5, ..Default::default() };
        let Update::Terrain(contact) = p.update(MODEL, &tick) else { panic!("expected terrain query") };
        assert_eq!(contact.position.z, -1.0);
        assert_eq!(contact.off_map(), Update::Complete);
        assert_eq!(contact.surface(-2.0), Surface::AboveGround);
        assert_eq!(contact.surface(0.0), Surface::Solid);
        assert!(!p.moved);
        contact.resolve(&mut p, Some((0.0, Ge3DPoint { x: 0.0, y: 0.0, z: 1.0 })));
        assert_eq!((p.draw_age, p.draw_position.z, p.velocity.z), (0.5, 0.0, 1.0));
        assert_eq!(p.step(MODEL, 1000.0), Motion::Moved);
        assert_eq!(p.step(MODEL, 1000.0), Motion::Stationary);
        assert_eq!(p.step(MODEL, 1001.0), Motion::Finished);
    }
    #[test]
    fn sprites_check_space_and_expire_off_map() {
        let mut p = Particle::default();
        let tick = ParticleTick { duration: 1000, now: 500.0, flag2: true, ..Default::default() };
        let Update::Terrain(contact) = p.update(GraphicKind(0x2e), &tick) else { panic!("expected terrain query") };
        assert_eq!(contact.surface(0.0), Surface::CheckSpace);
        assert_eq!(contact.off_map(), Update::Finished);
        assert!(!p.moved);
    }

    #[test]
    fn sprite_and_model_expiry_differ_on_unordered_time() {
        let mut p = Particle::default();
        assert_eq!(p.step(MODEL, f32::NAN), Motion::Stationary);
        assert_eq!(p.step(GraphicKind(0x2e), f32::NAN), Motion::Finished);
    }
}
