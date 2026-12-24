//! The 2D winter breath (kind 0x16, `EEE2DWinterBreath`) and 2D projectile (0x30, `EEE2DLinearProjectile`) whole in
//! Rust. The original's constructors read the shooter and the target (the weapon tag point, the target's model point,
//! the breath's mouth point and the unit's scaled location) and hand them over in the record; the rest is here.

use crate::gfx::effect_host::{EffectHost, FramesHost, RandomHost, WindHost};
use crate::gfx::effect_kinds::EffectKind;
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeVector};
use ee_base::math::um;

use crate::gfx::draw_list::{DrawList, SpriteKind};
use crate::gfx::effect_draw::{EffectPictures, Look, Shown};
use crate::gfx::effect_op::Breath;
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart};
use crate::gfx::effect_sprite::EeGfxEffectSprite;
use crate::gfx::effect_state::{load_point, save_point, EffectOf, OpResult, Stop};
use crate::gfx::effects::EeGfxColor;

/// `kEffect2DWinterBreath`, `kEffect2DLinearProjectile`.
pub const EE_GFX_EFFECT_KIND_WINTER_BREATH: EffectKind = EffectKind(0x16);
pub const EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE: EffectKind = EffectKind(0x30);

/// Whether `kind` is one of this file's: the winter breath or the 2D projectile.
pub fn is_trail(kind: EffectKind) -> bool {
    kind == EE_GFX_EFFECT_KIND_WINTER_BREATH || kind == EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE
}

/// The breath's rise per ms (before the 0.04 scale).
const BREATH_RISE: f32 = 0.0007;

/// The record's line (the projectile's path: `start` and the direction in `velocity`).
fn line(s: &EeGfxEffectSprite) -> Ge3DLine {
    Ge3DLine { start: s.start, direction: GeVector { x: s.velocity.x, y: s.velocity.y, z: s.velocity.z } }
}

/// The winter breath's and projectile's virtuals.
pub fn trail<H: EffectHost + RandomHost + FramesHost + WindHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectSprite>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    let breath = r.base.kind == EE_GFX_EFFECT_KIND_WINTER_BREATH;
    match op {
        // 0xe819b: the
        // timings (none without the tag list; shorter and faster on the move), the facing (0, 1, -1) through the
        // location, the place, the radius, a random rotation
        EffectOp::Start(EffectStart::Breath(Breath { at: p, location: t, tagged, moving })) if breath => {
            let s = &mut *r.own;
            s.duration = g.duration;
            s.speed = g.param1;
            s.slow_down = g.param2;
            s.fade = g.param3;
            if !tagged {
                s.fade = 0.0;
                s.speed = 0.0;
                s.slow_down = 0.0;
                s.duration = 0;
            }
            if moving {
                s.duration = um::lrintf(s.duration as f32 * 0.55) as u32;
                s.speed *= 1.05;
                s.slow_down *= 1.15;
            }
            let mut v = t.apply_vector(GeVector { x: 0.0, y: 1.0, z: -1.0 });
            v.normalize();
            s.velocity = Ge3DPoint { x: v.x, y: v.y, z: v.z };
            {
                h.set_position(r.base, p);
                r.base.bounding_radius = g.size;
            }
            let rotation = h.effect_random().random() * 6.283_185_5;
            let s = &mut *r.own;
            s.age = 0.0;
            s.rotation = rotation;
            Ok(())
        }
        // 0xe2f58 / 0xe31dd: the line from the weapon point to the target, at its start
        EffectOp::Start(EffectStart::Between { from: start, to: end }) if !breath => {
            {
                let s = &mut *r.own;
                s.start = start;
                s.age = 0.0;
                s.draw_age = 0.0;
                s.draw_position = Ge3DPoint::default();
                s.velocity = Ge3DPoint { x: end.x - start.x, y: end.y - start.y, z: end.z - start.z };
                h.set_position(r.base, start);
            }
            Ok(())
        }
        // 0xe6b62 (the muzzle blast's) / 0xe34c5: the media; the projectile at its first frame, its speed the duration
        // over the path's length
        EffectOp::SetUp => {
            let media = h.load_media();
            if !breath {
                let first = h.frames(0).start;
                let s = &mut *r.own;
                s.frame = first;
                s.time = 0.0;
                s.draw_frame = 0;
                r.base.bounding_radius = g.size;
                let s = &mut *r.own;
                let duration = g.duration as f32 * 0.00001;
                s.speed = duration / line(s).direction.magnitude();
            }
            Ok(media?)
        }
        // 0xe844d / 0xe3504: the age (the path's progress and frame) and position for the draw, the water's queue
        EffectOp::Queue => {
            h.base_queue(r.base)?;
            {
                let s = &mut *r.own;
                s.draw_age = s.age;
                if !breath {
                    s.draw_frame = s.frame;
                }
                s.draw_position = r.base.position;
            }
            h.queue(r.base.kind.queue());
            Ok(())
        }
        // 0xe88b5: moves along the slowing direction with the wind, rising; 7 once over
        EffectOp::Step if breath => {
            let wind = h.wind();
            let elapsed = g.tick_time;
            let s = &mut *r.own;
            let mut step = elapsed * s.speed / 1000.0;
            s.age += elapsed;
            if !(s.age <= s.duration as f32) {
                return Err(Stop::Ended);
            }
            let mut fade = 1.0 - s.age / s.slow_down;
            if fade < 0.0 {
                fade = 0.0;
            }
            step = fade * fade * step;
            let (v, at) = (s.velocity, r.base.position);
            let p = Ge3DPoint {
                x: v.x * step + wind.x * elapsed * 0.04 + at.x,
                y: v.y * step + wind.y * elapsed * 0.04 + at.y,
                z: (wind.z + BREATH_RISE) * elapsed * 0.04 + v.z * step + at.z,
            };
            h.set_position(r.base, p);
            Ok(())
        }
        // 0xe3840: along the path, looping the animation; 7 at its end
        EffectOp::Step => {
            let (frame, time) = (r.own.frame, r.own.time);
            let frames = h.frames(0);
            let t = {
                r.own.age += g.tick_time * r.own.speed;
                r.own.age
            };
            if !(t <= 1.0) {
                return Err(Stop::Ended);
            }
            let mut time = time + g.tick_time;
            let mut frame = frame;
            if time >= frames.time as f32 {
                let n = um::lrintf(time / frames.time as f32) as u32;
                time -= n.wrapping_mul(frames.time) as f32;
                frame = n.wrapping_add(frame) % frames.count;
            }
            let s = &mut *r.own;
            s.time = time;
            s.frame = frame;
            let p = line(s).point_at(t);
            h.set_position(r.base, p);
            Ok(())
        }
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

/// 0xe84c7: up to three turned sprites back along the direction (the later after their delays), growing with age and
/// fading by the breath's fade; 0.
fn draw_breath(r: Shown<'_, EeGfxEffectSprite>, g: &EeGfxGraphicFacts, x: &mut DrawList) {
    let s = *r.own;
    let white = EeGfxColor::WHITE;
    let mut p = s.draw_position;
    let age = s.draw_age / s.duration as f32;
    let size = (g.size - g.start_size) * age + g.start_size;
    let size2 = size * 0.95;
    let size3 = size * 0.85;
    let alpha = 1.0 - (age * s.fade + (1.0 - s.fade));
    let delay = s.draw_age - g.time1 as f32;
    let delay2 = s.draw_age - g.time1.wrapping_mul(2) as f32;
    let offset = -g.alpha;
    let reference = g.alpha_reference();
    x.sprite(SpriteKind::Blended, &p, white, s.rotation, size, alpha, 1.0, reference);
    if !(delay >= 0.0) {
        return;
    }
    p.x += s.velocity.x * offset;
    p.y += s.velocity.y * offset;
    p.z += s.velocity.z * offset;
    x.sprite(SpriteKind::Blended, &p, white, s.rotation + 1.047_197_6, size2, alpha, 1.0, reference);
    if !(delay2 >= 0.0) {
        return;
    }
    p.x += s.velocity.x * offset;
    p.y += s.velocity.y * offset;
    p.z += s.velocity.z * offset;
    x.sprite(SpriteKind::Blended, &p, white, s.rotation + 2.094_395_2, size3, alpha, 1.0, reference);
}

/// `Load` (`load`) or `Save` after `EEEffect2D`'s (whose result each ignores): the breath's direction, age, rotation,
/// drawn place and age, timings and rotation again (0xe85f1 / 0xe8725); the projectile's progress, speed, path, time,
/// frame and path again (0xe3561 / 0xe3780).
pub fn trail_file<H: EffectHost, F: FileIo>(
    load: bool,
    r: &mut EffectOf<'_, EeGfxEffectSprite>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    let breath = r.base.kind == EE_GFX_EFFECT_KIND_WINTER_BREATH;
    let s = &mut *r.own;
    if load {
        let _ = h.load_media();
        if breath {
            s.velocity = load_point(f)?;
            s.age = f.read_f32()?;
            s.rotation = f.read_f32()?;
            s.draw_position = load_point(f)?;
            s.draw_age = f.read_f32()?;
            s.duration = f.read_u32()?;
            s.fade = f.read_f32()?;
            s.speed = f.read_f32()?;
            s.slow_down = f.read_f32()?;
            s.rotation = f.read_f32()?;
        } else {
            s.age = f.read_f32()?;
            s.speed = f.read_f32()?;
            s.start = load_point(f)?;
            s.velocity = load_point(f)?;
            s.time = f.read_f32()?;
            s.frame = f.read_u32()?;
            s.start = load_point(f)?;
            s.velocity = load_point(f)?;
        }
    } else if breath {
        save_point(f, &s.velocity)?;
        f.write_f32(s.age)?;
        f.write_f32(s.rotation)?;
        save_point(f, &s.draw_position)?;
        f.write_f32(s.draw_age)?;
        f.write_u32(s.duration)?;
        f.write_f32(s.fade)?;
        f.write_f32(s.speed)?;
        f.write_f32(s.slow_down)?;
        f.write_f32(s.rotation)?;
    } else {
        f.write_f32(s.age)?;
        f.write_f32(s.speed)?;
        save_point(f, &s.start)?;
        save_point(f, &s.velocity)?;
        f.write_f32(s.time)?;
        f.write_u32(s.frame)?;
        save_point(f, &s.start)?;
        save_point(f, &s.velocity)?;
    }
    Ok(())
}

/// The 2D projectile: additive and lit by the fog, at the drawn position (0xe36a0).
fn draw_projectile(
    r: Shown<'_, EeGfxEffectSprite>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    let camera = x.camera();
    let model = pictures.plane();
    x.look(Look::ADDED, g);
    let texture = pictures.texture(0);
    let (frame, p) = (r.own.draw_frame, r.own.draw_position);
    x.model_texture_at(model, texture, frame);
    let value = x.fog_factor(&p);
    x.light(value);
    let mut t = camera;
    t.place(&p);
    x.model_transform(model, &t);
    x.model_scale(model, g.size);
    x.model_draw(model, 1.0);
}

/// The winter breath or the 2D projectile.
pub(crate) fn draw(
    r: Shown<'_, EeGfxEffectSprite>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    if r.base.kind == EE_GFX_EFFECT_KIND_WINTER_BREATH {
        draw_breath(r, g, x);
    } else {
        draw_projectile(r, g, pictures, x);
    }
}

#[cfg(test)]
#[path = "effect_trail_tests.rs"]
mod tests;
