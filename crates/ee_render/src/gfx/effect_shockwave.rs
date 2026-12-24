//! The 2D shockwave (kind 0x12) whole in Rust on `EEE2DRust` (`EEE2DShockwave`, 0xe6192..0xe6600, deleted): an
//! additive camera-facing sprite on a unit (at a random one of its kind 4 tag points, or at the unit) or at a point,
//! swelling from the effect's start size to its size over the duration (eased in under flag 1, else out) and fading
//! over its second half. Its age is the aged record's (`effect_state::aged_step`, `load_aged`, `save_aged`); the C++
//! host places it (`spawn_point`), loads the media (`object_media`) and keeps `EEEffect2D`'s queue, Load and Save.

use crate::gestate::{BlendFactor, ZBufferMode};
use crate::renderer::scene_state::ShadingSource;
use ee_base::fs::{FileIo, Result};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DPoint, GeTransformation};

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_2d::Effect2DHost;
use crate::gfx::effect_draw::{EffectPictures, Shown};
use crate::gfx::effect_reads::TagKind;
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts};
use crate::gfx::effect_state::EeGfxEffectAged;
use crate::gfx::effect_state::{aged_step, load_aged, save_aged, EffectOf, OpResult, Stop};
use crate::gfx::effects::EeGfxColor;
use crate::gfx::lighting::EeGfxLighting;
use ee_sim::world::effect_store::lifetime::AgeStep;

/// The shockwave's virtuals.
pub fn shockwave<H: Effect2DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, EeGfxEffectAged>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        // 0xe6192 on a unit
        EeGfxEffect3DOp::Create(_) => {
            r.own.draw_age = 0.0;
            Ok(())
        }
        // 0xe61e2 at a point: `SetPosition`
        EeGfxEffect3DOp::CreateAt(at) => {
            {
                r.own.draw_age = 0.0;
                r.base.position = at;
            }
            h.move_to_position(r.base);
            Ok(())
        }
        // 0xe6259: a unit's at one of its kind 4 tag points; the radius; the media
        EeGfxEffect3DOp::SetUp => {
            if g.has_unit {
                let p = h.spawn_point(TagKind::SHOCKWAVE);
                r.base.position = p;
                h.move_to_position(r.base);
            }
            r.base.bounding_radius = g.size;
            Ok(h.object_media()?)
        }
        // `EEEffect2D::Queue`, then the draw copy and the water's queue
        EeGfxEffect3DOp::Queue => {
            h.base_queue(r.base)?;
            r.own.draw_age = r.own.age;
            h.queue(r.base.kind.queue());
            Ok(())
        }
        // 0xe65e2
        EeGfxEffect3DOp::Step => {
            if aged_step(r, g.tick_seconds, g.duration) == AgeStep::Finished {
                return Err(Stop::Ended);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// `Load` (0xe6585: the media again, its result ignored) and `Save` (0xe65bc) after `EEEffect2D`'s, whose result both
/// ignore: the age.
pub fn shockwave_file<H: Effect2DHost, F: FileIo>(
    load: bool,
    r: &mut EffectOf<'_, EeGfxEffectAged>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    if load {
        let _ = h.object_media();
        load_aged(r, f)
    } else {
        save_aged(r, f)
    }
}

/// The shockwave: additive, facing the camera, dimming over the second half of its age.
pub(crate) fn draw(
    r: Shown<'_, EeGfxEffectAged>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    let model = pictures.plane();
    x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
    let fog = x.get_fog();
    let age = r.own.draw_age;
    let fade = (1.0 - age) * (1.0 - age);
    let factor = if g.flag1 { fade * fade } else { 1.0 - fade * fade };
    x.set_zbuffer(ZBufferMode::TestOnly);
    x.set_blending(BlendFactor::One, BlendFactor::One);
    x.set_shading_source(ShadingSource::Material);
    x.lighting(EeGfxLighting::White);
    let texture = pictures.texture(0);
    x.model_texture(model, texture);
    let mut t = GeTransformation::default();
    t.set_orientation(RotationOrder::Ypr, x.camera_yaw(), 0.0, 0.0);
    let p: Ge3DPoint = r.base.position;
    t.m[0][3] = p.x;
    t.m[1][3] = p.y;
    t.m[2][3] = p.z;
    t.m[3] = [0.0, 0.0, 0.0, 1.0];
    x.model_transform(model, &t);
    x.model_scale(model, (g.size - g.start_size) * factor + g.start_size);
    let value = x.fog_factor(&p, fog);
    let light = if age < 0.5 { value } else { (1.0 - age) * value * 2.0 };
    x.set_ambient(EeGfxColor { red: light, green: light, blue: light });
    x.model_draw(model, 1.0);
    x.set_fog(fog);
}

#[cfg(test)]
#[path = "effect_shockwave_tests.rs"]
mod tests;
