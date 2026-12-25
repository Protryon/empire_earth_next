//! The battlefield decal (shell holes and blood stains on level ground, fading over the last fifth of their time) and
//! the 2D particle (a glow or a blended sprite, growing and fading): their set-up, steps, draws and saves. Where a
//! decal goes (an impact, an animal's track) is in `effect_placement.rs`, how a particle flies in `effect_particle.rs`.

use crate::gfx::effect_draw::{EffectQueue, Shown};
use crate::gfx::effect_host::{EffectHost, ParticleHost, RandomHost};
use crate::gfx::effect_particle::{
    load_particle, particle_set_up, particle_step, particle_update, save_particle, EeGfxParticleSetUp, Ground,
    ParticleGround,
};
use crate::gfx::effect_state::{
    identity, load_point, load_transformation, save_point, save_transformation, EffectOf, OpResult, SaveVersion, Stop,
};
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::math::um;
use ee_sim::world::effect_store::lifetime;
use ee_sim::world::effects::EffectRandom;

use crate::gfx::draw_list::{DrawList, SpriteKind};
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp};
use crate::gfx::effect_record::ParticleState;
use crate::gfx::effects::EeGfxColor;

/// The decal's and the particle's virtuals.
pub fn decal<H: EffectHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectAmbient>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        // 0xdeb58: the media, the effect at its transformation's position, the effect's size as its radius
        EffectOp::SetUp => {
            let media = h.load_media();
            {
                let t = r.own.transformation;
                r.base.position = Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] };
            }
            h.move_to_position(r.base);
            r.base.bounding_radius = g.size;
            Ok(media?)
        }
        // 0xdeab2: the age and size for the draw (flag 2: growing over the first tenth of life), the ground's queue
        EffectOp::Queue => {
            h.base_queue(r.base)?;
            {
                let a = &mut *r.own;
                a.draw_age = a.age;
                a.draw_size = if g.flag2 && a.age < 0.1 { (a.age * 10.0) * a.size } else { a.size };
            }
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        // 0xdee2b: aged by the tick over the duration; 7 once over
        EffectOp::Step => ambient_step(r, g.tick_seconds, g.duration),
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

/// The particle's virtuals.
pub(crate) fn particle<H: EffectHost + RandomHost + ParticleHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, ParticleState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        // 0xe4b47: the size as the radius, age 0, a random turn (int param 1 of 0) and brightness, the media
        EffectOp::SetUp => {
            let s =
                EeGfxParticleSetUp { fixed_turn: g.int_param1 != 0, brightness: g.param2, brightness_spread: g.param3 };
            {
                r.base.bounding_radius = g.size;
                particle_set_up(&h.effect_random(), r, &s);
            }
            Ok(h.load_media()?)
        }
        // 0xe4833: moved by the game time since the last move (`Update`), then the water's queue; 7 once it dies
        EffectOp::Queue => {
            h.base_queue(r.base)?;
            let tick = h.particle_tick(r.base.display_position(r.base.position));
            let ground = h.particle_ground();
            particle_update(r, &tick, &mut Ground(&ground))?;
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        // 0xe520d: 7 once its duration is over; else at the position the move left
        EffectOp::Step => {
            let now = h.particle_tick(r.base.position).now;
            if let Some(at) = particle_step(r, now)? {
                h.move_to(r.base, at);
            }
            Ok(())
        }
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

/// `Load` or `Save` of the decal after `EEEffect2D`'s and the media's (their results ignored).
pub fn decal_file<H: EffectHost, F: FileIo>(
    load: bool,
    r: &mut EffectOf<'_, EeGfxEffectAmbient>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    if load {
        let _ = h.load_media();
        load_ambient(r, f)
    } else {
        save_ambient(r, f)
    }
}

/// `Load` or `Save` of the 2D particle after `EEEffect2D`'s and the media's (their results ignored).
pub(crate) fn particle_file<H: EffectHost + ParticleHost, F: FileIo>(
    load: bool,
    r: &mut EffectOf<'_, ParticleState>,
    f: &mut F,
    version: SaveVersion,
    h: &mut H,
) -> Result<()> {
    if !load {
        return save_particle(r, f);
    }
    let _ = h.load_media();
    let mut loaded = false;
    let result = load_particle(r, f, version, &mut loaded);
    if loaded {
        r.own.particle.draw_position = r.base.position;
        r.own.particle.duration = h.particle_tick(r.base.position).duration as i32 as f32;
    }
    result
}

/// The decal: flat on the ground, fading over the last fifth of its life, nothing while hidden (0xdebba).
pub(crate) fn draw_decal(r: Shown<'_, EeGfxEffectAmbient>, g: &EeGfxGraphicFacts, x: &mut DrawList) {
    let &EeGfxGraphicFacts { param1: brightness, alpha: opacity, .. } = g;
    let a = *r.own;
    if a.hidden != 0.0 {
        return;
    }
    let fade = if a.draw_age >= 0.8 { (1.0 - a.draw_age) * 5.0 } else { 1.0 };
    let t = a.transformation;
    let p = t.position();
    let white = EeGfxColor::WHITE;
    x.sprite(SpriteKind::Ground, &p, white, a.rotation, a.draw_size, opacity * fade, brightness, g.alpha_reference());
}

/// The particle: in the effect's colour, from the start size to the size, fading with age, glowing with flag 1
/// (0xe5078).
pub(crate) fn draw_particle(r: Shown<'_, ParticleState>, g: &EeGfxGraphicFacts, x: &mut DrawList) {
    let &EeGfxGraphicFacts { param1: opacity, param5: red, param6: green, param7: blue, flag1: glows, .. } = g;
    let p = r.own.display();
    let color = EeGfxColor { red, green, blue };
    let size = (g.size - g.start_size) * p.draw_age + g.start_size;
    let kind = if glows { SpriteKind::Glow } else { SpriteKind::Blended };
    x.sprite(
        kind,
        &p.draw_position,
        color,
        p.yaw,
        size,
        (1.0 - p.draw_age) * opacity,
        p.brightness,
        g.alpha_reference(),
    );
}

/// `EEE2DBattlefieldAmbient`'s state (a ground decal: shell holes, blood stains).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeGfxEffectAmbient {
    /// `kind`: the graphic effect's int param 1 (saved)
    pub kind: u32,
    /// `mOnSlope`: 1 when the corners are not level (saved)
    pub on_slope: u32,
    /// `center` (saved)
    pub center: Ge3DPoint,
    /// `mCorners`: on the terrain (saved)
    pub corners: [Ge3DPoint; 4],
    /// `transformation`: its position is the centre (saved)
    pub transformation: GeTransformation,
    /// `mAge`: 0..1 over the effect's duration (saved)
    pub age: f32,
    /// `mRotation`, `size` (saved)
    pub rotation: f32,
    pub size: f32,
    /// `mHidden`: 1 off the map or on a slope
    pub hidden: f32,
    /// the queue's copy of the age and the size it draws (`mDrawAge`, `mDrawSize`)
    pub draw_age: f32,
    pub draw_size: f32,
}

impl Default for EeGfxEffectAmbient {
    fn default() -> EeGfxEffectAmbient {
        EeGfxEffectAmbient {
            kind: 0,
            on_slope: 0,
            center: Ge3DPoint::default(),
            corners: [Ge3DPoint::default(); 4],
            transformation: identity(),
            age: 0.0,
            rotation: 0.0,
            size: 0.0,
            hidden: 0.0,
            draw_age: 0.0,
            draw_size: 0.0,
        }
    }
}

/// What a decal's constructor reads from its graphic effect: `GetStartSize()`, `GetSize()`, `int_param1`, `flag1`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxAmbientNew {
    pub start_size: f32,
    pub size: f32,
    pub int_param1: i32,
    pub flag1: bool,
}

/// `EEE2DBattlefieldAmbient(point, ...)`: a random size, the four corners on the terrain; off the map or not level
/// (a rise over 0.03) it is hidden and expires at once (age 1), else a random turn when flag 1 asks and the
/// transformation at the point. The original's on-slope branch cannot run (an uneven corner hides the decal first):
/// kept.
pub fn ambient_new<G: ParticleGround>(
    rng: &EffectRandom,
    a: &mut EeGfxEffectAmbient,
    at: Ge3DPoint,
    n: &EeGfxAmbientNew,
    ground: &mut G,
) {
    a.age = 0.0;
    a.hidden = 0.0;
    a.kind = n.int_param1 as u32;
    a.size = n.start_size + rng.random() * (n.size - n.start_size);
    a.center = at;
    let h = a.size * 0.5;
    a.corners[0].x = at.x - h;
    a.corners[0].y = at.y - h;
    a.corners[1].x = at.x + h;
    a.corners[1].y = at.y - h;
    a.corners[2].x = at.x + h;
    a.corners[2].y = at.y + h;
    a.corners[3].x = at.x - h;
    a.corners[3].y = at.y + h;
    let mut level = true;
    let mut first = 0.0f32;
    for i in 0..4 {
        let x = um::floor_unsigned(a.corners[i].x);
        let y = um::floor_unsigned(a.corners[i].y);
        if !ground.is_valid_tile(x, y) {
            a.hidden = 1.0;
            break;
        }
        a.corners[i].z = ground.mesh_z(a.corners[i].x, a.corners[i].y);
        let z = a.corners[i].z;
        if i == 0 {
            first = a.corners[0].z;
        } else if level {
            let rise = z - first;
            if rise > 0.03 || rise < -0.03 {
                level = false;
                a.hidden = 1.0;
            }
        }
    }
    if a.hidden != 0.0 {
        a.age = 1.0;
    } else {
        if level {
            a.on_slope = 0;
            a.rotation = if n.flag1 { rng.random() * 6.2831855 } else { 0.0 };
        } else {
            a.on_slope = 1;
            a.rotation = 0.0;
        }
        a.transformation.m[0][3] = at.x;
        a.transformation.m[1][3] = at.y;
        a.transformation.m[2][3] = at.z;
    }
}

/// `EEE2DBattlefieldAmbient::Step`: the age by the tick over the duration; 7 past 1.
pub fn ambient_step(r: &mut EffectOf<'_, EeGfxEffectAmbient>, tick_seconds: f32, duration: u32) -> OpResult {
    if lifetime::expired(&mut r.own.age, tick_seconds * 1000.0, duration) {
        Err(Stop::Ended)
    } else {
        Ok(())
    }
}

/// `EEE2DBattlefieldAmbient::Load`'s own reads after the base's (ignored) and the media load: the transformation,
/// age, centre, type, rotation, size, slope flag and corners, each after the last succeeded; hidden by the slope
/// flag whatever was read.
pub fn load_ambient<F: FileIo>(r: &mut EffectOf<'_, EeGfxEffectAmbient>, f: &mut F) -> Result<()> {
    let a = &mut *r.own;
    let mut read = || {
        load_transformation(f, &mut a.transformation)?;
        a.age = f.read_f32()?;
        a.center = load_point(f)?;
        a.kind = f.read_i32()? as u32;
        a.rotation = f.read_f32()?;
        a.size = f.read_f32()?;
        a.on_slope = f.read_i32()? as u32;
        for corner in &mut a.corners {
            *corner = load_point(f)?;
        }
        Ok(())
    };
    let result = read();
    a.hidden = if a.on_slope != 0 { 1.0 } else { 0.0 };
    result
}

/// `EEE2DBattlefieldAmbient::Save`'s own writes after the base's (ignored).
pub fn save_ambient<F: FileIo>(r: &EffectOf<'_, EeGfxEffectAmbient>, f: &mut F) -> Result<()> {
    let a = &*r.own;
    save_transformation(f, &a.transformation)?;
    f.write_f32(a.age)?;
    save_point(f, &a.center)?;
    f.write_i32(a.kind as i32)?;
    f.write_f32(a.rotation)?;
    f.write_f32(a.size)?;
    f.write_i32(a.on_slope as i32)?;
    a.corners.iter().try_for_each(|corner| save_point(f, corner))
}

#[cfg(test)]
#[path = "effect_decal_tests.rs"]
mod tests;
