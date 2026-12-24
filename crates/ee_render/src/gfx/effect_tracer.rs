//! Tracer endpoint lookup, event delivery, queued draw data and save format.
//! The simulation owns beam geometry and the transition for each tick.

use crate::gestate::{BlendFactor, ZBufferMode};
use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_record::TracerState;
use crate::gfx::effect_state::{OpResult, SaveVersion, Stop};
use crate::renderer::scene_state::ShadingSource;
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::{Ge3DPoint, GeTransformation};

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts, Effect3DHost};
use crate::gfx::effect_state::{load_point, save_point, EffectOf};
use crate::gfx::lighting::EeGfxLighting;
use ee_sim::world::effect_store::tracer::{self, TracerTick};

/// `kEffect3DTracerBeam`
pub const EE_GFX_EFFECT_KIND_TRACER_BEAM: EffectKind = EffectKind(0x40);

pub use ee_sim::world::effect_store::tracer::Tracer as EeGfxEffectTracer;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TracerDraw {
    pub age: f32,
    pub length: f32,
    pub scroll: f32,
    pub width: f32,
}

/// The beam's two ends as the C++ finds them on the units (`Aim` before `tracer::aim`), and whether it has a target unit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxTracerEnds {
    pub start: Ge3DPoint,
    pub end: Ge3DPoint,
    pub has_target: bool,
}

/// `Aim`: the ends from the host, the beam between them at the record's age (grown by param 5, shrunk after param
/// 6), its length and transformation (`SetTransformation`: the record's, then the host's `move_to`); whether the beam
/// has a target unit.
fn aim<H: Effect3DHost>(r: &mut EffectOf<'_, TracerState>, g: &EeGfxGraphicFacts, h: &mut H) -> bool {
    let ends = h.tracer_ends(r.own.tracer.weapon_tag_point as u32, r.own.tracer.target_point);
    let a = tracer::aim(ends.start, ends.end, r.own.tracer.age, g.param5, g.param6);
    {
        r.own.tracer.length = a.length;
        r.base.transformation = a.transform;
    }
    h.move_to_transformation(r.base);
    ends.has_target
}

/// The tracer beam's virtuals (`RepairPointers` is the C++'s: the target's saved id).
pub fn tracer<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, TracerState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> OpResult {
    match op {
        // both constructors (0xfc3c5 on a unit, 0xfc49d at a point): the C++ set the target point and the weapon tag
        // point
        EeGfxEffect3DOp::Create(_) => {
            r.own.tracer.restart();
            r.own.draw.age = 0.0;
            aim(r, g, h);
            Ok(())
        }
        // 0xfca62: the media, timed unless flag 1, the width from param 4, the radius from the size
        EeGfxEffect3DOp::SetUp => {
            let media = h.load_media();
            r.own.tracer.set_up(g.flag1, g.param4);
            r.base.bounding_radius = g.size;
            Ok(media?)
        }
        // 0xfc9d7: the draw copies, render queue 4
        EeGfxEffect3DOp::Queue => {
            h.base_queue(r.base)?;
            let b = r.own.tracer;
            r.own.draw = TracerDraw { age: b.age, length: b.length, scroll: b.scroll, width: b.width };
            h.queue(4);
            Ok(())
        }
        // 0xfca9b: the beam model stretched, its fog and its vertices restored after
        EeGfxEffect3DOp::DrawPass6 => {
            let model = h.model();
            x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
            let fog = x.get_fog();
            x.set_zbuffer(ZBufferMode::TestOnly);
            x.set_shading_source(ShadingSource::Material);
            if g.flag2 {
                x.set_blending(BlendFactor::One, BlendFactor::One);
            } else {
                x.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
            }
            x.lighting(EeGfxLighting::White);
            let texture = h.texture();
            x.model_own_texture(model, texture);
            let (t, b) = (r.base.transformation, r.own.draw);
            if g.flag2 {
                x.fog_factor(&Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] }, fog);
            }
            let mut scale = GeTransformation::default();
            scale.set_scale(g.size, g.size, g.size);
            x.model_transform(model, &t.compose(&scale));
            x.model_stretch(model, b.length, b.width, b.scroll);
            x.model_draw(model, 1.0);
            x.set_fog(fog);
            Ok(())
        }
        // 0xfd140: aimed again, then `Tracer::step`'s events
        EeGfxEffect3DOp::Step => {
            let has_target = aim(r, g, h);
            let tick = TracerTick {
                tick_time: g.tick_time,
                scroll_rate: g.param1,
                width_rate: g.param2,
                restart_width: g.param3,
                max_width: g.param4,
                hit_age: g.param5,
                impact_age: g.param7,
                duration: g.duration,
                has_impact: g.has_linked1,
                has_target,
            };
            let events = if let Some(tracer::ProjectileFrame::Beam(frame)) = g.projectile {
                r.own.tracer.project(&tick, frame)
            } else {
                r.own.tracer.step(&tick)
            };
            if events.finished {
                Err(Stop::Ended)
            } else {
                Ok(())
            }
        }
        _ => Ok(()),
    }
}

/// `Load` (0xfcf21) and `Save` (0xfd04e) after `EEEffect3D`'s (`base`): the load ignores the base's result and stops at
/// the media's error (the weapon tag point then 0); the read target id goes to the host. The save stops at the base's
/// error.
pub fn tracer_file<H: Effect3DHost, F: FileIo>(
    load: bool,
    base: Result<()>,
    r: &mut EffectOf<'_, TracerState>,
    f: &mut F,
    version: SaveVersion,
    h: &mut H,
) -> Result<()> {
    if !load {
        base?;
        return save_tracer(r, f, h.tracer_target_id());
    }
    r.own.tracer.weapon_tag_point = 0;
    h.load_media()?;
    let target = f.read_u32()?;
    let result = load_tracer(r, f, version);
    h.tracer_saved_target(target);
    result
}

/// `EEE3DTracerBeam::Load`'s own reads after the graphic's media load and the target's saved id: the age, the timing,
/// the length, the scroll, the width, the target point and (0.250 on) the weapon tag point, which is 0 otherwise or
/// after an earlier error; the first error.
pub fn load_tracer<F: FileIo>(r: &mut EffectOf<'_, TracerState>, f: &mut F, version: SaveVersion) -> Result<()> {
    let b = &mut r.own.tracer;
    b.weapon_tag_point = 0;
    b.age = f.read_f32()?;
    b.timed = f.read_bool()?;
    b.length = f.read_f32()?;
    b.scroll = f.read_f32()?;
    b.width = f.read_f32()?;
    b.target_point = load_point(f)?;
    if version >= SaveVersion::minor(0xfa) {
        b.weapon_tag_point = f.read_i32()?;
    }
    Ok(())
}

/// `EEE3DTracerBeam::Save`'s own writes after `EEEffect3D::Save`'s (`id`: the target's, -1 for none).
pub fn save_tracer<F: FileIo>(r: &EffectOf<'_, TracerState>, f: &mut F, id: u32) -> Result<()> {
    let b = &r.own.tracer;
    f.write_u32(id)?;
    f.write_f32(b.age)?;
    f.write_bool(b.timed)?;
    f.write_f32(b.length)?;
    f.write_f32(b.scroll)?;
    f.write_f32(b.width)?;
    save_point(f, &b.target_point)?;
    f.write_i32(b.weapon_tag_point)
}

#[cfg(test)]
#[path = "effect_tracer_tests.rs"]
mod virtual_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::effect_file_mock::TypedFile;
    use crate::gfx::effect_record::{of, own, own_mut, seen};
    use crate::gfx::effect_state::EeGfxEffectRecord;
    use ee_base::fs::{Error, FsFile};

    #[test]
    fn save_and_load_with_and_without_the_weapon_tag_point() {
        let mut r = EeGfxEffectRecord::new(EffectKind(0x40));
        own_mut!(r, Tracer).tracer = EeGfxEffectTracer {
            target_point: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 },
            scroll: 0.25,
            age: 0.5,
            length: 7.0,
            width: 0.2,
            timed: true,
            impact_created: true,
            weapon_tag_point: 3,
        };
        let mut m = TypedFile::default();
        assert_eq!(save_tracer(seen!(r, Tracer), &mut m, 0xffff_ffff), Ok(()));
        let types: String = m.items.iter().map(|x| x.0).collect();
        assert_eq!(types, "ufbffffffi");
        let mut back = EeGfxEffectRecord::new(EffectKind(0x40));
        assert_eq!(m.read_u32(), Ok(0xffff_ffff));
        assert_eq!(load_tracer(of!(back, Tracer), &mut m, SaveVersion::minor(0xfa)), Ok(()));
        let mut want = own!(r, Tracer).tracer;
        want.impact_created = false;
        assert_eq!(own!(back, Tracer).tracer, want);
        // before 0.250: no weapon tag point read, it is 0
        m.at = 1;
        let mut old = EeGfxEffectRecord::new(EffectKind(0x40));
        own_mut!(old, Tracer).tracer.weapon_tag_point = 9;
        assert_eq!(load_tracer(of!(old, Tracer), &mut m, SaveVersion::minor(0xf9)), Ok(()));
        assert_eq!(own!(old, Tracer).tracer.weapon_tag_point, 0);
        assert_eq!(m.at, 9);
        // an empty file: the tag point 0
        let mut e = TypedFile::default();
        let mut none = EeGfxEffectRecord::new(EffectKind(0x40));
        own_mut!(none, Tracer).tracer.weapon_tag_point = 9;
        assert_eq!(load_tracer(of!(none, Tracer), &mut e, SaveVersion::new(1, 0)), Err(Error::EndOfFile));
        assert_eq!(own!(none, Tracer).tracer.weapon_tag_point, 0);
    }
}
