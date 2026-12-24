//! The 2D vortex (kind 0x31, `EEE2DVortex`) whole in Rust on `EEE2DRust` (R4.4, twentieth round), its class deleted:
//! the graphic object's own model spun at a point, its orbitals (copied from the graphic only by a load, as the
//! original's: a Rust list the record owns, `effect_orbit.rs`'s) posed at the angles the draw keeps (all 0, as the
//! original's never set).

use crate::gestate::{BlendFactor, ZBufferMode};
use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_record::VortexState;
use crate::renderer::scene_state::ShadingSource;
use ee_base::fs::{FileIo, Result};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DPoint, GeTransformation};

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_2d::Effect2DHost;
use crate::gfx::effect_orbit::orbitals;
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts};
use crate::gfx::effect_state::{EffectOf, OpResult, Stop};
use crate::gfx::lighting::EeGfxLighting;

/// `kEffect2DVortex`.
pub const EE_GFX_EFFECT_KIND_VORTEX: EffectKind = EffectKind(0x31);

/// The vortex's virtuals.
pub fn vortex<H: Effect2DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, VortexState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> OpResult {
    match op {
        // 0xe777f at the point: age 0, frame 0, no orbitals
        EeGfxEffect3DOp::CreateAt(at) => {
            r.base.position = at;
            h.move_to_position(r.base);
            Ok(())
        }
        // 0xe790f: the media at age 0 and spin 0.1; the radius
        EeGfxEffect3DOp::SetUp => {
            let media = h.object_media();
            {
                let s = &mut r.own.sprite;
                s.age = 0.0;
                s.angle = 0.1;
                s.draw_angle = 0.1;
                r.base.bounding_radius = g.size;
            }
            Ok(media?)
        }
        // 0xe787e: the frame, age, spin and position for the draw, render queue 3
        EeGfxEffect3DOp::Queue => {
            h.base_queue(r.base)?;
            {
                let s = &mut r.own.sprite;
                s.draw_frame = s.frame;
                s.draw_age = s.age;
                s.draw_angle = s.angle;
                s.draw_position = r.base.position;
            }
            h.queue(3);
            Ok(())
        }
        // 0xe7949: the graphic's model 0.2 above the point with its orbitals posed, fading over the last tenth of life
        EeGfxEffect3DOp::DrawPass5 => {
            let model = h.object_model();
            x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
            x.set_zbuffer(ZBufferMode::TestAndWrite);
            x.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
            x.set_shading_source(ShadingSource::Material);
            x.lighting(EeGfxLighting::Unit);
            let s = r.own.sprite;
            let mut t = GeTransformation::IDENTITY;
            t.m[0][3] = s.draw_position.x;
            t.m[1][3] = s.draw_position.y;
            t.m[2][3] = s.draw_position.z + 0.2;
            x.model_transform(model, &t);
            x.model_frame(model, s.draw_frame);
            x.model_scale(model, g.size);
            let count = r.own.orbit.count;
            for i in 0..count.max(0) as usize {
                let angle = orbitals(&mut r.own.orbit).angles[i];
                let mut turn = GeTransformation::IDENTITY;
                turn.set_orientation(RotationOrder::Ypr, angle, 0.0, 0.0);
                x.model_pre_transform(h.orbital_model(i as u32), &turn);
            }
            let texture = h.object_texture(0);
            x.model_texture(model, texture);
            if s.draw_age >= 0.9 {
                x.model_opacity(model, (1.0 - s.draw_age) * 10.0);
            }
            x.model_draw(model, 1.0);
            Ok(())
        }
        // 0xe7c57: ages and spins; follows a unit with a complex unit; the orbitals turn; 7 once over
        EeGfxEffect3DOp::Step => {
            let age = {
                let s = &mut r.own.sprite;
                s.age += g.tick_time / g.duration as f32;
                s.angle += g.param1 * g.tick_time;
                if s.angle > 1.0 {
                    s.angle -= 1.0;
                }
                s.age
            };
            if !(age <= 1.0) {
                return Err(Stop::Ended);
            }
            if g.has_unit && h.has_complex() {
                let l = h.unit_location();
                r.base.position = Ge3DPoint { x: l.m[0][3], y: l.m[1][3], z: l.m[2][3] };
                h.move_to_position(r.base);
            }
            let count = r.own.orbit.count;
            for i in 0..count.max(0) as usize {
                orbitals(&mut r.own.orbit).list[i].update(g.tick_seconds);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// `Load` (0xe7b50: the media, the graphic's orbitals copied, the age and spin) or `Save` (0xe7c1c) after
/// `EEEffect2D`'s.
pub fn vortex_file<H: Effect2DHost, F: FileIo>(
    load: bool,
    r: &mut EffectOf<'_, VortexState>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    if load {
        let _ = h.object_media();
        let count = h.orbital_count();
        r.own.orbit.count = count as i32;
        let o = orbitals(&mut r.own.orbit);
        o.angles.resize(count as usize, 0.0);
        for i in 0..count {
            o.list.push(h.orbital(i));
        }
        r.own.sprite.age = f.read_f32()?;
        r.own.sprite.angle = f.read_f32()?;
        Ok(())
    } else {
        f.write_f32(r.own.sprite.age)?;
        f.write_f32(r.own.sprite.angle)
    }
}

#[cfg(test)]
#[path = "effect_vortex_tests.rs"]
mod tests;
