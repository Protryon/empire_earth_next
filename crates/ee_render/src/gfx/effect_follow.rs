//! The blast wave (kind 0x18) and the shield (kind 0x45) whole in Rust (`EEE3DBlastWave`, `EEE3DShield`, deleted):
//! models that follow their unit's first tag point of type 0x12 (`FollowUnit`, the C++'s host call). The blast wave
//! grows (or, flag 1, shrinks) additively over its duration and dims over its second half; the shield scrolls its
//! texture between params 2 and 3, flashes to param 6 when its unit loses hit points and fades towards param 5,
//! fading out over its last tenth. Both on `EEE3DRust` like `effect_rising.rs`.
//!
//! The record is reached through its raw pointer field by field, as there: the C++ reads it in the host calls.

use crate::gestate::{BlendFactor, ZBufferMode};
use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_record::FollowState;
use crate::gfx::effect_state::{OpResult, SaveVersion, Stop};
use crate::renderer::scene_state::ShadingSource;
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::Ge3DPoint;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_draw::{EffectPictures, Shown};
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts, Effect3DHost};
use crate::gfx::effect_state::{identity, timed_step, EeGfxTimedTick, EffectOf, EE_GFX_EFFECT_KIND_BLAST_WAVE};
use crate::gfx::effects::EeGfxColor;
use crate::gfx::lighting::EeGfxLighting;

/// The shield.
pub const EE_GFX_EFFECT_KIND_SHIELD: EffectKind = EffectKind(0x45);

/// The blast wave's and shield's smallest scale.
const MIN_SCALE: f32 = 0.1;

/// `max(a, b)` as the Windows macro: `a > b ? a : b`.
fn win_max(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

/// The blast wave's and shield's virtuals.
pub(crate) fn follow<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, FollowState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    let blast = r.base.kind == EE_GFX_EFFECT_KIND_BLAST_WAVE;
    match op {
        EeGfxEffect3DOp::Create(_) => {
            if blast {
                {
                    r.own.aged.aging = true;
                    r.own.aged.age = 0.0;
                    r.own.aged.draw_age = 0.0;
                    r.base.bounding_radius = g.size;
                }
            }
            Ok(())
        }
        EeGfxEffect3DOp::CreateAt(p) => {
            // the blast wave at a point
            {
                let mut t = identity();
                t.m[0][3] = p.x;
                t.m[1][3] = p.y;
                t.m[2][3] = p.z;
                r.own.aged.aging = true;
                r.own.aged.age = 0.0;
                r.own.aged.draw_age = 0.0;
                r.base.bounding_radius = g.size;
                r.base.transformation = t;
            }
            h.move_to_transformation(r.base);
            Ok(())
        }
        EeGfxEffect3DOp::SetUp => {
            let media = h.load_media();
            if blast {
                if g.has_unit {
                    h.follow_unit(r.base);
                }
            } else {
                {
                    r.own.aged.age = 0.0;
                    let s = &mut r.own.shield;
                    s.hit_points = g.unit_hit_points;
                    s.draw_opacity = g.param5;
                    s.opacity = g.param5;
                    s.scrolling_down = false;
                    s.scroll = 0.0;
                    s.draw_scroll = 0.0;
                }
                h.follow_unit(r.base);
                r.base.bounding_radius = g.size;
            }
            Ok(media?)
        }
        EeGfxEffect3DOp::Queue => {
            h.base_queue(r.base)?;
            {
                r.own.aged.draw_age = r.own.aged.age;
                if !blast {
                    r.own.shield.draw_opacity = r.own.shield.opacity;
                    r.own.shield.draw_scroll = r.own.shield.scroll;
                    let t = r.base.transformation;
                    r.own.aged.location = Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] };
                }
            }
            h.queue(r.base.kind.queue());
            Ok(())
        }
        EeGfxEffect3DOp::Step if blast => {
            if g.has_unit {
                h.follow_unit(r.base);
            }
            let tick = EeGfxTimedTick {
                tick_seconds: g.tick_seconds,
                tick_time: g.tick_time,
                duration: g.duration,
                speed: 0.0,
                sinking: false,
            };
            timed_step(r.base, &mut r.own.aged, &tick).map(|_| ())
        }
        EeGfxEffect3DOp::Step => {
            if g.unit_hit_points <= 0 {
                return Err(Stop::Ended);
            }
            let elapsed = g.tick_time;
            let age = {
                r.own.aged.age += elapsed / g.duration as f32;
                let s = &mut r.own.shield;
                if s.scrolling_down {
                    if g.param2 > s.scroll {
                        s.scrolling_down = false;
                    }
                } else if g.param3 < s.scroll {
                    s.scrolling_down = true;
                }
                if s.scrolling_down {
                    s.scroll -= g.param1 * elapsed;
                } else {
                    s.scroll += g.param1 * elapsed;
                }
                r.own.aged.age
            };
            if age <= 1.0 {
                h.follow_unit(r.base);
                {
                    let s = &mut r.own.shield;
                    s.opacity = if s.hit_points > g.unit_hit_points {
                        g.param6
                    } else {
                        win_max(g.param5, s.opacity - g.param4)
                    };
                    s.hit_points = g.unit_hit_points;
                }
                Ok(())
            } else {
                Err(Stop::Ended)
            }
        }
        _ => Ok(()),
    }
}

/// The shield's own Load after the base's and the media load (both ignored): the age, opacity, hit points, scroll
/// and, from version 0.180, the scroll direction; the first error.
pub fn load_shield<F: FileIo>(r: &mut EffectOf<'_, FollowState>, f: &mut F, version: SaveVersion) -> Result<()> {
    r.own.aged.age = f.read_f32()?;
    let s = &mut r.own.shield;
    s.opacity = f.read_f32()?;
    s.hit_points = f.read_i32()?;
    s.scroll = f.read_f32()?;
    if version >= SaveVersion::minor(0xb4) {
        s.scrolling_down = f.read_bool()?;
    }
    Ok(())
}

/// The shield's own Save after the base's (ignored).
pub fn save_shield<F: FileIo>(r: &EffectOf<'_, FollowState>, f: &mut F) -> Result<()> {
    let s = &r.own.shield;
    f.write_f32(r.own.aged.age)?;
    f.write_f32(s.opacity)?;
    f.write_i32(s.hit_points)?;
    f.write_f32(s.scroll)?;
    f.write_bool(s.scrolling_down)
}

/// The blast wave: growing (or shrinking with flag 1), additive, dimming over the second half of its age.
fn draw_blast(r: Shown<'_, FollowState>, g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList) {
    let t = r.base.transformation;
    let draw_age = r.own.aged.draw_age;
    let model = pictures.model();
    let mut scale = g.size;
    x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
    let fog = x.get_fog();
    let mut fade = 1.0 - draw_age;
    fade = fade * fade;
    if g.flag1 {
        scale = fade * fade * scale;
        if scale < MIN_SCALE {
            scale = MIN_SCALE;
        }
    } else {
        scale = win_max(MIN_SCALE, 1.0 - fade * fade) * scale;
    }
    x.set_zbuffer(ZBufferMode::TestOnly);
    x.set_blending(BlendFactor::One, BlendFactor::One);
    x.set_shading_source(ShadingSource::Material);
    x.lighting(EeGfxLighting::White);
    let texture = pictures.texture(0);
    x.model_texture(model, texture);
    let location = Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] };
    let value = x.fog_factor(&location, fog);
    x.model_transform(model, &t);
    x.model_scale(model, scale);
    let light = if draw_age >= 0.5 { (1.0 - draw_age) * value * 2.0 } else { value };
    x.set_ambient(EeGfxColor { red: light, green: light, blue: light });
    x.model_draw(model, 1.0);
    x.set_fog(fog);
}

/// The shield: blended at its opacity, its texture scrolled in v, fading over the last tenth of its age.
fn draw_shield(r: Shown<'_, FollowState>, g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList) {
    let (location, draw_age, s) = (r.own.aged.location, r.own.aged.draw_age, r.own.shield);
    let model = pictures.model();
    x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
    x.set_zbuffer(ZBufferMode::TestAndWrite);
    x.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
    x.set_shading_source(ShadingSource::Material);
    x.lighting(EeGfxLighting::Unit);
    let mut t = identity();
    t.m[0][3] = location.x;
    t.m[1][3] = location.y;
    t.m[2][3] = location.z;
    x.model_transform(model, &t);
    x.model_scale(model, g.size);
    x.model_scroll_v(model, s.draw_scroll);
    let texture = pictures.texture(0);
    x.model_texture(model, texture);
    x.model_opacity(model, if draw_age >= 0.9 { (1.0 - draw_age) * 10.0 } else { s.draw_opacity });
    x.model_draw(model, 1.0);
}

/// The blast wave or the shield.
pub(crate) fn draw(r: Shown<'_, FollowState>, g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList) {
    if r.base.kind == EE_GFX_EFFECT_KIND_SHIELD {
        draw_shield(r, g, pictures, x);
    } else {
        draw_blast(r, g, pictures, x);
    }
}

#[cfg(test)]
#[path = "effect_follow_tests.rs"]
mod tests;
