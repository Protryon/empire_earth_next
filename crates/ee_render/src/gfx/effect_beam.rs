//! The citizen beam (kind 0x33) whole in Rust (`EEE3DCitizenBeam`, deleted): a model from the unit's first tag point
//! towards a point (the constructor's, raised by param 1), shown while the unit plays the effect's animation between
//! its frames (int params 1-3) unless it is a cloaked enemy's, flickering its scale with the game time. Aimed when it
//! turns on, placing the linked effect half way. On `EEE3DRust` like `effect_rising.rs`; its state is the shot
//! part's (`effect_shot.rs`: the line, the draw location, the scale, and the beam's end, middle and flags).

use crate::gfx::effect_draw::{EffectPictures, EffectQueue, Look, Shown};
use crate::gfx::effect_host::EffectHost;
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::Ge3DPoint;
use ee_base::math::um::{um_arccos, um_arctan2};

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart};
use crate::gfx::effect_shot::{load_line, save_line, EeGfxEffectShot};
use crate::gfx::effect_state::{identity, load_point, save_point, EffectOf, OpResult};

/// The beam's unit as its step reads it (`EEE3DCitizenBeam::Step`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeGfxBeamUnit {
    /// the unit is a complex unit
    pub complex: bool,
    /// `animation`, `GetFrame()`
    pub animation: i32,
    pub frame: i32,
}

/// What the citizen's beam asks.
pub trait BeamHost: EffectHost {
    fn beam_start(&mut self) -> Ge3DPoint;
    fn beam_unit(&mut self) -> EeGfxBeamUnit;
    fn beam_hidden(&mut self) -> bool;
    fn place_linked(&mut self, point: &Ge3DPoint);
}

/// The beam's virtuals.
pub(crate) fn beam<H: BeamHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectShot>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        EffectOp::Start(EffectStart::OnUnit(_)) | EffectOp::Start(EffectStart::At(_)) => {
            let &EeGfxGraphicFacts { param1: raised, .. } = g;
            // the line is the original member's default (`GE3DLine()`: from the origin along +x) until the beam aims,
            // and an unaimed beam saves it so
            let s = &mut *r.own;
            if let EffectOp::Start(EffectStart::At(target)) = op {
                s.end = target;
            }
            s.end.z = raised + s.end.z;
            s.path.direction = ee_base::math::types::GeVector { x: 1.0, y: 0.0, z: 0.0 };
            s.active = false;
            Ok(())
        }
        EffectOp::SetUp => {
            let media = h.load_media();
            r.base.bounding_radius = g.size;
            Ok(media?)
        }
        EffectOp::Queue => {
            h.base_queue(r.base)?;
            {
                let t = r.base.transformation;
                let s = &mut *r.own;
                s.draw_active = s.active;
                s.location = Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] };
            }
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        EffectOp::Step => {
            let &EeGfxGraphicFacts { int_param1: animation, int_param2: first_frame, int_param3: end_frame, .. } = g;
            let mut active = false;
            let u = h.beam_unit();
            if u.complex && u.animation == animation && u.frame >= first_frame && u.frame < end_frame {
                active = true;
                if h.beam_hidden() {
                    active = false;
                } else if !r.own.active {
                    aim(r, h);
                    let middle = r.own.middle;
                    h.place_linked(&middle);
                }
            }
            {
                let s = &mut *r.own;
                s.active = active;
                if active {
                    s.scale = (1.0 - (g.game_time_bits & 7) as f32 * 0.03) * g.size;
                }
            }
            Ok(())
        }
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

/// `Aim`: the line from the unit's first tag point to the end, the transformation a quarter unit out along it
/// facing along it, the middle half a unit out.
fn aim<H: BeamHost>(r: &mut EffectOf<'_, EeGfxEffectShot>, h: &mut H) {
    let start = h.beam_start();
    let end = r.own.end;
    let mut d = ee_base::math::types::GeVector { x: end.x - start.x, y: end.y - start.y, z: end.z - start.z };
    r.own.path.start = start;
    r.own.path.direction = d;
    d.normalize();
    let yaw = um_arctan2(-d.x, d.y);
    let pitch = um_arccos(-d.z) - 1.5707964;
    let mut t = identity();
    t.m[0][3] = d.x * 0.25 + start.x;
    t.m[1][3] = d.y * 0.25 + start.y;
    t.m[2][3] = d.z * 0.25 + start.z;
    t.set_orientation(ee_base::math::transform::RotationOrder::Ypr, yaw, pitch, 0.0);
    r.base.transformation = t;
    h.move_to_transformation(r.base);
    r.own.middle = Ge3DPoint { x: d.x * 0.5 + start.x, y: d.y * 0.5 + start.y, z: d.z * 0.5 + start.z };
}

/// The beam's own Load after the base's (ignored) and the media load (whose result stops it): the unused float,
/// the end, the line, the middle and the active flag; the first error.
pub fn load_beam<F: FileIo>(r: &mut EffectOf<'_, EeGfxEffectShot>, f: &mut F) -> Result<()> {
    let s = &mut *r.own;
    s.unused = f.read_f32()?;
    s.end = load_point(f)?;
    load_line(f, &mut s.path)?;
    s.middle = load_point(f)?;
    s.active = f.read_bool()?;
    Ok(())
}

/// The beam's own Save after the base's (whose result stops it).
pub fn save_beam<F: FileIo>(r: &EffectOf<'_, EeGfxEffectShot>, f: &mut F) -> Result<()> {
    let s = &*r.own;
    f.write_f32(s.unused)?;
    save_point(f, &s.end)?;
    save_line(f, &s.path)?;
    save_point(f, &s.middle)?;
    f.write_bool(s.active)
}

/// The beam, additive and lit by the fog at its start.
pub(crate) fn draw(
    r: Shown<'_, EeGfxEffectShot>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    let (mut t, s) = (r.base.transformation, *r.own);
    let model = pictures.model();
    if !s.draw_active {
        return;
    }
    x.look(Look::ADDED, g);
    let texture = pictures.texture(0);
    x.model_own_texture(model, texture);
    let location = s.location;
    let value = x.fog_factor(&location);
    t.place(&location);
    x.model_transform(model, &t);
    x.model_scale(model, s.scale);
    x.light(value);
    x.model_draw(model, 1.0);
}

#[cfg(test)]
#[path = "effect_beam_tests.rs"]
mod tests;

/// `Load` or `Save`. The base's result is ignored on loading, where the media's error stops it.
pub(crate) fn beam_file<H: EffectHost, F: FileIo>(
    load: bool,
    before: Result<()>,
    r: &mut EffectOf<'_, EeGfxEffectShot>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    if load {
        h.load_media()?;
        load_beam(r, f)
    } else {
        before?;
        save_beam(r, f)
    }
}
