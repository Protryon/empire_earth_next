//! The additive pass (kind 0x27) whole in Rust (`EEE3DAdditivePass`, deleted): its unit's own model drawn again
//! over it among the units, additively (one-one blending, z test only), with the effect's texture on the model's first
//! material and lit white by the fog factor at its place. It follows its unit's location and scale every step and
//! ends (7) when the unit has no hit points. Its Save is the base's alone; its Load the base's, then the media's.
//! `EEE3DRust` holds the graphic object and the unit's model (`unit_model_media`, unloaded by its destructor) and
//! answers the world (`effect_live.rs`); the draw goes through the rasterizer table (`raster.rs`).

use crate::gfx::effect_host::{EffectHost, PlaceHost};
use crate::gfx::effect_kinds::EffectKind;
use ee_base::fs::Result;
use ee_base::math::types::GeTransformation;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_draw::{EffectPictures, Look, Shown};
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts};
use crate::gfx::effect_state::{identity, EffectOf, OpResult, Stop};

/// `kEffect3DAdditivePass`.
pub const EE_GFX_EFFECT_KIND_ADDITIVE_PASS: EffectKind = EffectKind(0x27);

/// The unit's physical model's frame and its complex unit's animation (`animation`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeGfxUnitFrame {
    pub frame: u32,
    pub animation: u32,
}

/// The additive pass's state (none of it saved).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeGfxEffectPass {
    /// `mDrawTransformation`: `Queue` copies the effect's transformation
    pub draw_transformation: GeTransformation,
    /// `frame`, `mModelIndex`: the unit's frame and animation (`Queue` takes them; the draw's model is the unit
    /// model's model of that animation)
    pub frame: u32,
    pub model_index: u32,
    /// `scale`: the unit's stats' scale, and the draw's copy
    pub scale: f32,
    pub draw_scale: f32,
}

impl Default for EeGfxEffectPass {
    fn default() -> EeGfxEffectPass {
        EeGfxEffectPass { draw_transformation: identity(), frame: 0, model_index: 0, scale: 0.0, draw_scale: 0.0 }
    }
}

/// What the additive pass asks of the unit whose model it draws again.
pub trait AdditiveHost: EffectHost + PlaceHost {
    fn unit_model_media(&mut self) -> Result<()>;
    fn unit_scale(&mut self) -> f32;
    fn unit_model_radius(&mut self) -> f32;
    fn unit_frame(&mut self) -> EeGfxUnitFrame;
}

/// Follows the unit: its stats' scale, its location (`SetTransformation`) and the radius of the unit's model at it.
fn follow_unit<H: AdditiveHost>(r: &mut EffectOf<'_, EeGfxEffectPass>, h: &mut H) {
    let scale = h.unit_scale();
    let location = h.unit_location();
    {
        r.own.scale = scale;
        r.base.transformation = location;
    }
    h.move_to_transformation(r.base);
    let radius = h.unit_model_radius();
    r.base.bounding_radius = radius * r.own.scale;
}

/// The additive pass's virtuals.
pub(crate) fn additive<H: AdditiveHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, EeGfxEffectPass>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        // the graphic's media (its result ignored), then the unit's model's
        EeGfxEffect3DOp::SetUp => {
            let _ = h.load_media();
            let media = h.unit_model_media();
            follow_unit(r, h);
            Ok(media?)
        }
        EeGfxEffect3DOp::Queue => {
            h.base_queue(r.base)?;
            let frame = h.unit_frame();
            {
                r.own.draw_transformation = r.base.transformation;
                r.own.frame = frame.frame;
                r.own.model_index = frame.animation;
                r.own.draw_scale = r.own.scale;
            }
            h.queue(r.base.kind.queue());
            Ok(())
        }
        // after a load: the unit's model and scale
        EeGfxEffect3DOp::Repair => {
            let media = h.unit_model_media();
            let scale = h.unit_scale();
            r.own.scale = scale;
            Ok(media?)
        }
        EeGfxEffect3DOp::Step => {
            if g.unit_hit_points == 0 {
                Err(Stop::Ended)
            } else {
                follow_unit(r, h);
                Ok(())
            }
        }
        _ => Ok(()),
    }
}

/// The unit's model of its animation, additively.
pub(crate) fn draw(
    r: Shown<'_, EeGfxEffectPass>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    let p = *r.own;
    let model = pictures.unit_model_at(p.model_index);
    x.look(Look::ADDED, g);
    let t = p.draw_transformation;
    let position = t.position();
    let light = x.fog_factor(&position);
    x.light(light);
    x.model_as_drawn(model);
    let texture = pictures.texture(0);
    x.model_texture(model, texture);
    x.model_frame(model, p.frame);
    x.model_scale(model, p.draw_scale);
    x.model_transform(model, &t);
    x.model_draw(model, 1.0);
}

#[cfg(test)]
#[path = "effect_additive_tests.rs"]
mod tests;

/// `Load` or `Save`, which keep nothing of their own: the base's error, else the media's on loading.
pub(crate) fn additive_file<H: EffectHost>(load: bool, before: Result<()>, h: &mut H) -> Result<()> {
    before?;
    if load {
        h.load_media()?;
    }
    Ok(())
}
