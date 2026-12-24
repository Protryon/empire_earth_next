//! The water splash (kind 0x1b) and the screen flash (kind 0x46) whole in Rust (`EEE3DWaterSplash`,
//! `EEE3DScreenFlash`, deleted): two effects on the aged record (`aged.age` 0..1 over the duration, `aged_step`;
//! `load_aged`/`save_aged`). The splash is placed at a point and drawn after the water growing from its start size,
//! eased, flattening with age and fading over its last tenth; the flash sits at its unit's position (from `SetUp`) and
//! is drawn after the water as the standing plane facing the camera, additively in front of everything (the viewport's
//! depth range 0..0), dimmed by the fog and the square of its age. `EEE3DRust` holds the graphic object and answers the
//! world (`effect_live.rs`); the draws go through the rasterizer table (`raster.rs`).

use crate::gestate::CompareFunction;
use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_draw::{EffectPictures, EffectQueue, Look, Shown};
use crate::gfx::effect_host::EffectHost;
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart};
use crate::gfx::effect_record::EffectBase;
use crate::gfx::effect_state::{identity, load_transformation, save_transformation, EffectOf, OpResult, Stop};
use crate::gfx::effects::EeGfxColor;
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_sim::world::effect_store::lifetime;
pub use ee_sim::world::effect_store::lifetime::TimedTick as EeGfxTimedTick;
use ee_sim::world::effect_store::lifetime::{AgeStep, Motion};
use ee_sim::world::graphic_effects::GraphicKind;

/// The splash's graphics scale when its eased size is zero.
const SPLASH_MIN_SCALE: f32 = 0.00001;

/// What the splash and the flash ask.
pub trait AgedHost: EffectHost {
    fn complex_position(&mut self) -> Ge3DPoint;
}

/// The water splash's and the screen flash's virtuals.
pub(crate) fn aged<H: AgedHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectAged>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    let flash = r.base.kind == GraphicKind::SCREEN_FLASH;
    match op {
        // the flash on its unit: its age starts at zero
        EffectOp::Start(EffectStart::OnUnit(_)) => {
            r.own.age = 0.0;
            Ok(())
        }
        // the splash at a point
        EffectOp::Start(EffectStart::At(p)) => {
            let mut t = identity();
            t.m[0][3] = p.x;
            t.m[1][3] = p.y;
            t.m[2][3] = p.z;
            r.base.transformation = t;
            h.move_to_transformation(r.base);
            Ok(())
        }
        EffectOp::SetUp => {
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
        EffectOp::Queue => {
            h.base_queue(r.base)?;
            r.own.draw_age = r.own.age;
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        EffectOp::Step => {
            if aged_step(r, g.tick_seconds, g.duration) == AgeStep::Finished {
                return Err(Stop::Ended);
            }
            Ok(())
        }
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

/// The splash's draw.
fn draw_splash(r: Shown<'_, EeGfxEffectAged>, g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList) {
    let (t, draw_age) = (r.base.transformation, r.own.draw_age);
    let flatness = 1.0 - draw_age * draw_age;
    let model = pictures.model();
    x.look(Look::BLENDED, g);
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
    let (t, draw_age) = (r.base.transformation, r.own.draw_age);
    let location = t.position();
    x.look(Look::ADDED, g);
    let mut value = x.fog_factor(&location);
    value *= 1.0 - draw_age * draw_age;
    x.light(value);
    x.depth_range(0.0, 0.0);
    x.set_zcompare(CompareFunction::Less);
    x.model_color(model, EeGfxColor::WHITE);
    x.model_material_opacity(model, 1.0);
    camera.place(&location);
    x.model_transform(model, &camera);
    x.model_scale(model, g.size);
    let texture = pictures.texture(0);
    x.model_texture(model, texture);
    x.model_draw(model, 1.0);
}

/// The water splash or the screen flash.
pub(crate) fn draw(
    r: Shown<'_, EeGfxEffectAged>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    if r.base.kind == GraphicKind::SCREEN_FLASH {
        draw_flash(r, g, pictures, x);
    } else {
        draw_splash(r, g, pictures, x);
    }
}

/// The aged effects' state (water splash, shock wave, screen flash, water ripple, blast wave; the teleport's and the
/// time warp's age in milliseconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeGfxEffectAged {
    /// `mAge`: 0..1 over the duration, the teleport's and time warp's in ms (saved)
    pub age: f32,
    /// the water ripple's own `transformation`, at water level (saved)
    pub transformation: GeTransformation,
    /// the blast wave's `mIsAging` (saved)
    pub aging: bool,
    /// the teleport's and time warp's age and place for the draw (`Queue` copies them; not saved)
    pub draw_age: f32,
    pub location: Ge3DPoint,
}

impl Default for EeGfxEffectAged {
    fn default() -> EeGfxEffectAged {
        EeGfxEffectAged {
            age: 0.0,
            transformation: identity(),
            aging: false,
            draw_age: 0.0,
            location: Ge3DPoint::default(),
        }
    }
}

/// The aged effects' `Step`: the age by the tick in ms over the duration; finished once past 1 (the screen flash
/// at 1). The ripple, still young, sits at water level and asks whether its tile is blocked: it ends unless it is.
pub fn aged_step(r: &mut EffectOf<'_, EeGfxEffectAged>, tick_seconds: f32, duration: u32) -> AgeStep {
    let a = &mut *r.own;
    lifetime::age_step(r.base.kind, &mut a.age, &mut a.transformation, tick_seconds, duration)
}

/// The blast wave's, teleport's and time warp's `Step` (the blast wave follows its unit first, in the caller):
/// - the blast wave, while aging, ages by the tick over the duration; it ends once past 1;
/// - the teleport and the time warp age by the tick in ms and, within the duration, move down (flag 1) or up by the
///   speed times the tick in seconds; they end past the duration.
///
/// True when it moved: the caller moves it to its new transformation's region.
pub fn timed_step(
    base: &mut EffectBase,
    a: &mut EeGfxEffectAged,
    t: &EeGfxTimedTick,
) -> std::result::Result<bool, Stop> {
    match t.step(base.kind, &mut a.age, a.aging, &mut base.transformation.m[2][3]) {
        Motion::Moved => Ok(true),
        Motion::Finished => Err(Stop::Ended),
        Motion::Stationary => Ok(false),
    }
}

/// The aged effects' own Load after the base's and the media load: the ripple's transformation, then the age, then
/// the blast wave's aging flag; the first error.
pub fn load_aged<F: FileIo>(r: &mut EffectOf<'_, EeGfxEffectAged>, f: &mut F) -> Result<()> {
    let a = &mut *r.own;
    if r.base.kind == GraphicKind::WATER_RIPPLE {
        // the original ignores its result
        let _ = load_transformation(f, &mut a.transformation);
    }
    a.age = f.read_f32()?;
    if r.base.kind == GraphicKind::BLAST_WAVE {
        a.aging = f.read_bool()?;
    }
    Ok(())
}

/// The aged effects' own Save.
pub fn save_aged<F: FileIo>(r: &EffectOf<'_, EeGfxEffectAged>, f: &mut F) -> Result<()> {
    let a = &*r.own;
    if r.base.kind == GraphicKind::WATER_RIPPLE {
        let _ = save_transformation(f, &a.transformation);
    }
    f.write_f32(a.age)?;
    if r.base.kind == GraphicKind::BLAST_WAVE {
        f.write_bool(a.aging)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "effect_aged_tests.rs"]
mod tests;

/// `Load` or `Save`; the base's and the media's results are ignored.
pub(crate) fn aged_file<H: EffectHost, F: FileIo>(
    load: bool,
    r: &mut EffectOf<'_, EeGfxEffectAged>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    if load {
        let _ = h.load_media();
        load_aged(r, f)
    } else {
        save_aged(r, f)
    }
}
