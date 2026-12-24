//! The hurricane (kind 0x24) whole in Rust (`EEE3DHurricane`, deleted): the graphic's model on a unit playing its
//! animation 13 with the animation's sound (the disease's shape, `effect_orbit.rs`), its orbiting parts turned, a
//! scale growing in from a tenth over the first 30% of the effect's duration and shrinking back after its unit dies
//! (7 at a tenth), and the graphic effect's linked effect 1 placed every so often (int params 1 and 2: the mean and
//! the spread, ms) at a random tag point of kind 6 of the graphic around the unit. Drawn after the water with clockwise
//! culling (restored after), z writes, alpha blended and unit lit.
//!
//! `EEE3DRust` holds the graphic object and the sound and answers the world (`effect_live.rs`); the draws go through
//! the rasterizer table (`raster.rs`).

use crate::gestate::CullMode;
use crate::gfx::effect_host::{EffectHost, OrbitalHost, PlaceHost, RandomHost};
use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_orbit::{copy_orbitals, keep_angles, turn_orbitals, update_orbitals, EeGfxAnimation};
use crate::gfx::effect_record::HurricaneState;
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::math::um::lrintf;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_draw::{EffectPictures, Look, Shown};
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp};
use crate::gfx::effect_state::{EffectOf, EffectRandom, OpResult, Stop};

/// `kEffect3DHurricane`.
pub const EE_GFX_EFFECT_KIND_HURRICANE: EffectKind = EffectKind(0x24);

/// The scale it starts at and shrinks back to.
const LEAST: f32 = 0.1;

/// What the hurricane asks.
pub trait HurricaneHost: EffectHost + RandomHost + PlaceHost + OrbitalHost {
    fn animation(&mut self) -> EeGfxAnimation;
    fn animation_sound(&mut self, frame: u32, changed: bool);
    fn spawn_count(&mut self) -> u32;
    fn spawn_at(&mut self, index: u32, frame: u32) -> Ge3DPoint;
    fn spawn(&mut self, point: &Ge3DPoint) -> OpResult;
}

/// The hurricane's virtuals.
pub(crate) fn hurricane<H: HurricaneHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, HurricaneState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        EffectOp::SetUp => {
            let media = h.load_media();
            let animation = h.animation();
            {
                let o = &mut r.own.orbit;
                o.frame = animation.start;
                o.time = 0.0;
                o.spawn_time = 0.0;
                o.draw_frame = 0;
                o.scale = LEAST;
                copy_orbitals(&mut r.own.orbit, h, None);
            }
            let location = h.unit_location();
            r.base.transformation = location;
            h.move_to_transformation(r.base);
            r.base.bounding_radius = g.size;
            Ok(media?)
        }
        EffectOp::Queue => {
            h.base_queue(r.base)?;
            {
                let o = &mut r.own.orbit;
                o.draw_frame = o.frame;
                o.draw_scale = o.scale;
                let t = r.base.transformation;
                r.own.location = ee_base::math::types::Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] };
                keep_angles(&mut r.own.orbit);
            }
            h.queue(r.base.kind.queue());
            Ok(())
        }
        EffectOp::Step => step(r, g, h),
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

/// The step: 7 once its unit is dead and it has shrunk to a tenth, else 0 or the linked effect's placement result.
fn step<H: HurricaneHost>(r: &mut EffectOf<'_, HurricaneState>, g: &EeGfxGraphicFacts, h: &mut H) -> OpResult {
    let (old, mut time) = (r.own.orbit.frame, r.own.orbit.time);
    let mut frame = old;
    let elapsed = g.tick_time;
    let animation = h.animation();
    let start = frame == animation.start && time == 0.0;
    if g.unit_hit_points == 0 {
        let o = &mut r.own.orbit;
        if o.scale <= LEAST {
            return Err(Stop::Ended);
        }
        let shrunk = o.scale - elapsed / 2000.0;
        o.scale = if LEAST > shrunk { LEAST } else { shrunk };
        return Ok(());
    }
    {
        r.own.age += elapsed / g.duration as f32;
        let o = &mut r.own.orbit;
        if r.own.age < 0.3 {
            let grown = elapsed / 2000.0 + o.scale;
            o.scale = if 1.0 < grown { 1.0 } else { grown };
        } else {
            o.scale = 1.0;
        }
    }
    let location = h.unit_location();
    r.base.transformation = location;
    h.move_to_transformation(r.base);
    time = elapsed + time;
    let spawn = {
        r.own.orbit.spawn_time -= elapsed;
        r.own.orbit.spawn_time
    };
    let mut placed = Ok(());
    if spawn <= 0.0 && g.has_linked1 {
        let rng = h.effect_random();
        let point = spawn_point(h, old, &rng);
        placed = h.spawn(&point);
        let spread = (0.5 - rng.random()) * g.int_param2 as f32 + g.int_param1 as f32;
        r.own.orbit.spawn_time = spread;
    }
    let frame_time = animation.frame_time as f32;
    if time >= frame_time {
        frame = lrintf(time / frame_time) as u32;
        time -= frame.wrapping_mul(animation.frame_time) as f32;
        // a graphic without frames in animation 13: frame 0 (the C++ divided by zero)
        frame = frame.wrapping_add(old).checked_rem(animation.frame_count).unwrap_or(0);
    }
    {
        r.own.orbit.time = time;
        r.own.orbit.frame = frame;
        update_orbitals(&mut r.own.orbit, g.tick_seconds);
    }
    h.animation_sound(frame, start || frame != old);
    placed
}

/// `GetSpawnPoint`: a random tag point of kind 6 of the graphic at `frame` around the unit (scaled by the graphic
/// effect's size); the origin when the graphic has none (no draw then).
fn spawn_point<H: HurricaneHost>(h: &mut H, frame: u32, rng: &EffectRandom) -> ee_base::math::types::Ge3DPoint {
    let count = h.spawn_count();
    if count == 0 {
        return ee_base::math::types::Ge3DPoint::default();
    }
    let mut index = lrintf(rng.random() * count as f32) as u32;
    if index == count {
        index = count - 1;
    }
    h.spawn_at(index, frame)
}

/// The pass-6 draw.
pub(crate) fn draw(
    r: Shown<'_, HurricaneState>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    let model = pictures.model();
    x.set_culling(CullMode::Cw);
    x.look(Look::SOLID, g);
    let (location, draw_frame, draw_scale) = (r.own.location, r.own.orbit.draw_frame, r.own.orbit.draw_scale);
    x.model_transform(model, &GeTransformation::at(&location));
    x.model_frame(model, draw_frame);
    x.model_scale(model, g.size * draw_scale);
    turn_orbitals(&r.own.orbit, pictures, x);
    let texture = pictures.texture(0);
    x.model_own_texture(model, texture);
    x.model_draw(model, 1.0);
}

/// `Load` after the base's (ignored): the media and the orbitals (both results ignored), then the time, frame, spawn
/// timer, age and scale; the first read error.
pub(crate) fn load_hurricane<H: EffectHost + OrbitalHost, F: FileIo>(
    r: &mut EffectOf<'_, HurricaneState>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    let _ = h.load_media();
    copy_orbitals(&mut r.own.orbit, h, None);
    let o = &mut r.own.orbit;
    o.time = f.read_f32()?;
    o.frame = f.read_u32()?;
    o.spawn_time = f.read_f32()?;
    r.own.age = f.read_f32()?;
    o.scale = f.read_f32()?;
    Ok(())
}

/// `Save` after the base's (ignored): the time, frame, spawn timer, age and scale; the first write error.
pub(crate) fn save_hurricane<F: FileIo>(r: &EffectOf<'_, HurricaneState>, f: &mut F) -> Result<()> {
    let o = &r.own.orbit;
    f.write_f32(o.time)?;
    f.write_u32(o.frame)?;
    f.write_f32(o.spawn_time)?;
    f.write_f32(r.own.age)?;
    f.write_f32(o.scale)
}

#[cfg(test)]
#[path = "effect_hurricane_tests.rs"]
mod tests;

/// `Load` or `Save`; the base's result is ignored.
pub(crate) fn hurricane_file<H: EffectHost + OrbitalHost, F: FileIo>(
    load: bool,
    r: &mut EffectOf<'_, HurricaneState>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    if load {
        load_hurricane(r, f, h)
    } else {
        save_hurricane(r, f)
    }
}
