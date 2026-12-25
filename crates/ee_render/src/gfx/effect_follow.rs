//! The blast wave (kind 0x18) and the shield (kind 0x45) whole in Rust (`EEE3DBlastWave`, `EEE3DShield`, deleted):
//! models that follow their unit's first tag point of type 0x12 (`FollowUnit`, the C++'s host call). The blast wave
//! grows (or, flag 1, shrinks) additively over its duration and dims over its second half; the shield scrolls its
//! texture between params 2 and 3, flashes to param 6 when its unit loses hit points and fades towards param 5,
//! fading out over its last tenth. Both on `EEE3DRust` like `effect_rising.rs`.

use crate::gfx::effect_aged::{load_aged, save_aged, timed_step, EeGfxTimedTick};
use crate::gfx::effect_draw::{EffectPictures, EffectQueue, Look, Shown};
use crate::gfx::effect_host::EffectHost;
use crate::gfx::effect_record::{EffectBase, FollowState};
use crate::gfx::effect_state::{identity, EffectOf, OpResult, SaveVersion, Stop};
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_sim::world::graphic_effects::GraphicKind;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart};

/// The blast wave's and shield's smallest scale.
const MIN_SCALE: f32 = 0.1;

/// What the shield and the blast wave ask.
pub trait FollowHost: EffectHost {
    fn follow_unit(&mut self, r: &mut EffectBase);
}

/// `max(a, b)` as the Windows macro: `a > b ? a : b`.
fn win_max(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

/// The blast wave's and shield's virtuals.
pub(crate) fn follow<H: FollowHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, FollowState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    let blast = r.base.kind == GraphicKind::BLAST_WAVE;
    match op {
        EffectOp::Start(EffectStart::OnUnit(_)) => {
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
        EffectOp::Start(EffectStart::At(p)) => {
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
        EffectOp::SetUp => {
            let media = h.load_media();
            if blast {
                if g.has_unit {
                    h.follow_unit(r.base);
                }
            } else {
                let &EeGfxGraphicFacts { param5: opacity, .. } = g;
                {
                    r.own.aged.age = 0.0;
                    let s = &mut r.own.shield;
                    s.hit_points = g.unit_hit_points;
                    s.draw_opacity = opacity;
                    s.opacity = opacity;
                    s.scrolling_down = false;
                    s.scroll = 0.0;
                    s.draw_scroll = 0.0;
                }
                h.follow_unit(r.base);
                r.base.bounding_radius = g.size;
            }
            Ok(media?)
        }
        EffectOp::Queue => {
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
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        EffectOp::Step if blast => {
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
        EffectOp::Step => {
            let &EeGfxGraphicFacts {
                param1: scroll_speed,
                param2: scroll_low,
                param3: scroll_high,
                param4: fading,
                param5: opacity,
                param6: hit_opacity,
                ..
            } = g;
            if g.unit_hit_points <= 0 {
                return Err(Stop::Ended);
            }
            let elapsed = g.tick_time;
            let age = {
                r.own.aged.age += elapsed / g.duration as f32;
                let s = &mut r.own.shield;
                if s.scrolling_down {
                    if scroll_low > s.scroll {
                        s.scrolling_down = false;
                    }
                } else if scroll_high < s.scroll {
                    s.scrolling_down = true;
                }
                if s.scrolling_down {
                    s.scroll -= scroll_speed * elapsed;
                } else {
                    s.scroll += scroll_speed * elapsed;
                }
                r.own.aged.age
            };
            if age <= 1.0 {
                h.follow_unit(r.base);
                {
                    let s = &mut r.own.shield;
                    s.opacity = if s.hit_points > g.unit_hit_points {
                        hit_opacity
                    } else {
                        win_max(opacity, s.opacity - fading)
                    };
                    s.hit_points = g.unit_hit_points;
                }
                Ok(())
            } else {
                Err(Stop::Ended)
            }
        }
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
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
    x.look(Look::ADDED, g);
    let texture = pictures.texture(0);
    x.model_texture(model, texture);
    let location = t.position();
    let value = x.fog_factor(&location);
    x.model_transform(model, &t);
    x.model_scale(model, scale);
    let light = if draw_age >= 0.5 { (1.0 - draw_age) * value * 2.0 } else { value };
    x.light(light);
    x.model_draw(model, 1.0);
}

/// The shield: blended at its opacity, its texture scrolled in v, fading over the last tenth of its age.
fn draw_shield(r: Shown<'_, FollowState>, g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList) {
    let (location, draw_age, s) = (r.own.aged.location, r.own.aged.draw_age, r.own.shield);
    let model = pictures.model();
    x.look(Look::SOLID, g);
    x.model_transform(model, &GeTransformation::at(&location));
    x.model_scale(model, g.size);
    x.model_scroll_v(model, s.draw_scroll);
    let texture = pictures.texture(0);
    x.model_texture(model, texture);
    x.model_opacity(model, if draw_age >= 0.9 { (1.0 - draw_age) * 10.0 } else { s.draw_opacity });
    x.model_draw(model, 1.0);
}

/// The blast wave or the shield.
pub(crate) fn draw(r: Shown<'_, FollowState>, g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList) {
    if r.base.kind == GraphicKind::SHIELD {
        draw_shield(r, g, pictures, x);
    } else {
        draw_blast(r, g, pictures, x);
    }
}

/// The shield's state (`effect_follow.rs`): its texture scroll and direction, its opacity, its unit's hit points at
/// the last tick, and the draw's copies.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxEffectShield {
    /// saved
    pub scroll: f32,
    pub draw_scroll: f32,
    /// saved
    pub opacity: f32,
    pub draw_opacity: f32,
    /// saved
    pub hit_points: i32,
    /// saved from version 0.180
    pub scrolling_down: bool,
}

#[cfg(test)]
#[path = "effect_follow_tests.rs"]
mod tests;

/// `Load` or `Save`. The shield ignores the base's and the media's results; the blast wave ignores the base's only when
/// it is loaded, and the media's error stops its load.
pub(crate) fn follow_file<H: EffectHost, F: FileIo>(
    load: bool,
    before: Result<()>,
    r: &mut EffectOf<'_, FollowState>,
    f: &mut F,
    version: SaveVersion,
    h: &mut H,
) -> Result<()> {
    if r.base.kind == GraphicKind::SHIELD {
        return if load {
            let _ = h.load_media();
            load_shield(r, f, version)
        } else {
            save_shield(r, f)
        };
    }
    let aged = &mut EffectOf { base: &mut *r.base, own: &mut r.own.aged };
    if load {
        h.load_media()?;
        load_aged(aged, f)
    } else {
        before?;
        save_aged(aged, f)
    }
}
