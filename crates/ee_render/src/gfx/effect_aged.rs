//! The water splash (kind 0x1b) and the screen flash (kind 0x46) whole in Rust (`EEE3DWaterSplash`,
//! `EEE3DScreenFlash`, deleted): two effects on the aged record (`aged.age` 0..1 over the duration, `aged_step`;
//! `load_aged`/`save_aged`). The splash is placed at a point and drawn after the water growing from its start size,
//! eased, flattening with age and fading over its last tenth; the flash sits at its unit's position (from `SetUp`) and
//! is drawn after the water as the standing plane facing the camera, additively in front of everything (the viewport's
//! depth range 0..0), dimmed by the fog and the square of its age. `EEE3DRust` holds the graphic object and answers the
//! world (`EeGfxEffect3DHost`); the draws go through the rasterizer table (`raster.rs`).
//!
//! The record is reached through its raw pointer field by field: the C++ reads it during the host calls (the region
//! move), so no Rust reference to it lives across one.

use crate::gestate::{BlendFactor, CompareFunction, ZBufferMode};
use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_draw::{EffectPictures, Shown};
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts, Effect3DHost};
use crate::gfx::effect_state::EeGfxEffectAged;
use crate::gfx::effect_state::{aged_step, identity, EffectOf, OpResult, Stop, EE_GFX_EFFECT_KIND_SCREEN_FLASH};
use crate::gfx::effects::EeGfxColor;
use crate::gfx::lighting::EeGfxLighting;
use crate::renderer::scene_state::ShadingSource;
use ee_sim::world::effect_store::lifetime::AgeStep;

/// The splash's graphics scale when its eased size is zero.
const SPLASH_MIN_SCALE: f32 = 0.00001;

/// The water splash's and the screen flash's virtuals.
pub(crate) fn aged<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, EeGfxEffectAged>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    let flash = r.base.kind == EE_GFX_EFFECT_KIND_SCREEN_FLASH;
    match op {
        // the flash on its unit: its age starts at zero
        EeGfxEffect3DOp::Create(_) => {
            r.own.age = 0.0;
            Ok(())
        }
        // the splash at a point
        EeGfxEffect3DOp::CreateAt(p) => {
            let mut t = identity();
            t.m[0][3] = p.x;
            t.m[1][3] = p.y;
            t.m[2][3] = p.z;
            r.base.transformation = t;
            h.move_to_transformation(r.base);
            Ok(())
        }
        EeGfxEffect3DOp::SetUp => {
            if flash {
                let p = h.complex_position();
                let mut t = identity();
                t.m[0][3] = p.x;
                t.m[1][3] = p.y;
                t.m[2][3] = p.z;
                r.base.transformation = t;
                h.move_to_transformation(r.base);
                r.base.bounding_radius = g.size;
            }
            Ok(h.load_media()?)
        }
        EeGfxEffect3DOp::Queue => {
            h.base_queue(r.base)?;
            r.own.draw_age = r.own.age;
            h.queue(r.base.kind.queue());
            Ok(())
        }
        EeGfxEffect3DOp::Step => {
            if aged_step(r, g.tick_seconds, g.duration) == AgeStep::Finished {
                return Err(Stop::Ended);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The splash's draw.
fn draw_splash(r: Shown<'_, EeGfxEffectAged>, g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList) {
    let (t, draw_age) = (r.base.transformation, r.own.draw_age);
    let flatness = 1.0 - draw_age * draw_age;
    let model = pictures.model();
    x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
    x.set_zbuffer(ZBufferMode::TestOnly);
    x.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
    x.set_shading_source(ShadingSource::Material);
    x.lighting(EeGfxLighting::Unit);
    let texture = pictures.texture(0);
    x.model_texture(model, texture);
    let left = 1.0 - draw_age;
    let eased = 1.0 - left * left;
    let scale = (g.size - g.start_size) * eased + g.start_size;
    x.model_scale(model, if scale != 0.0 { scale } else { SPLASH_MIN_SCALE });
    x.model_transform_scaled(model, &t, 1.0, 1.0, flatness);
    x.model_opacity(model, if eased >= 0.9 { (1.0 - eased) * 10.0 } else { 1.0 });
    x.model_draw(model, 1.0);
}

/// The flash's draw.
fn draw_flash(r: Shown<'_, EeGfxEffectAged>, g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList) {
    let mut camera = x.camera();
    let model = x.standing_plane();
    x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
    let fog = x.get_fog();
    let (t, draw_age) = (r.base.transformation, r.own.draw_age);
    let location = ee_base::math::types::Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] };
    x.lighting(EeGfxLighting::White);
    let mut value = x.fog_factor(&location, fog);
    value *= 1.0 - draw_age * draw_age;
    x.set_ambient(EeGfxColor { red: value, green: value, blue: value });
    x.set_blending(BlendFactor::One, BlendFactor::One);
    x.set_shading_source(ShadingSource::Material);
    x.depth_range(0.0, 0.0);
    x.set_zbuffer(ZBufferMode::TestOnly);
    x.set_zcompare(CompareFunction::Less);
    x.model_color(model, EeGfxColor { red: 1.0, green: 1.0, blue: 1.0 });
    x.model_material_opacity(model, 1.0);
    camera.m[0][3] = location.x;
    camera.m[1][3] = location.y;
    camera.m[2][3] = location.z;
    x.model_transform(model, &camera);
    x.model_scale(model, g.size);
    let texture = pictures.texture(0);
    x.model_texture(model, texture);
    x.model_draw(model, 1.0);
    x.set_fog(fog);
    x.depth_range(0.0, 1.0);
    x.set_zbuffer(ZBufferMode::TestAndWrite);
    x.set_zcompare(CompareFunction::LessEqual);
}

/// The water splash or the screen flash.
pub(crate) fn draw(
    r: Shown<'_, EeGfxEffectAged>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    if r.base.kind == EE_GFX_EFFECT_KIND_SCREEN_FLASH {
        draw_flash(r, g, pictures, x);
    } else {
        draw_splash(r, g, pictures, x);
    }
}

#[cfg(test)]
#[path = "effect_aged_tests.rs"]
mod tests;
