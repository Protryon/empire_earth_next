//! The 3D effects with orbiting parts whole in Rust: the linear projectile (kind 0x25, `EEE3DLinearProjectile`,
//! deleted): a model flying straight from one point to another in about the effect's duration (+-12.5% at random),
//! drawn among the units alpha blended with its orbiting parts turned and fading over the last fifth of its path; the
//! disease (0x23, `EEE3DDisease`) and the virus (0x42, `EEE3DVirus`), both deleted: the graphic's model on a unit
//! playing its animation 13 over the effect's duration with the animation's sound (the host's), the disease at the
//! unit's location, the virus at its first tag point with its texture scrolled in u, drawn among the units alpha
//! blended with z writes, unit lit, their orbitals turned, fading over the last tenth of their life.
//!
//! The hurricane (`effect_hurricane.rs`) shares the orbitals and the animation.
//!
//! The orbitals (`EEOrbital`) are copies of the graphic object's (the host's `orbital`): each a part model of the
//! graphic's model, turning at its speed (radians a second, `EEOrbital::Update`), set as that model's pre-model
//! transformation (`SetOrientationYPR(angle, 0, 0)`) before the draw. They are owned by the record
//! (`EeGfxEffectOrbit::orbitals`, made on first use, freed with it). `EEE3DRust` holds the graphic object and answers
//! the world (`EeGfxEffect3DHost`); the draws go through the rasterizer table (`raster.rs`).
//!
//! The record is reached through its raw pointer field by field: the C++ reads it during the host calls (the region
//! move), so no Rust reference to it lives across one.

use crate::gestate::{BlendFactor, ZBufferMode};
use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_record::OrbitState;
use crate::renderer::scene_state::ShadingSource;
use ee_base::fs::{FileIo, Result};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeVector};

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_draw::{EffectPictures, Shown};
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts, Effect3DHost};
use crate::gfx::effect_shot::{load_line, save_line};
use crate::gfx::effect_state::{identity, EffectOf, OpResult, Stop};
use crate::gfx::lighting::EeGfxLighting;
use crate::gfx::raster::EeGfxModel;
use ee_base::math::um::lrintf;

/// `kEffect3DLinearProjectile`.
pub const EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE: EffectKind = EffectKind(0x25);
/// `kEffect3DDisease`, `kEffect3DVirus`.
pub const EE_GFX_EFFECT_KIND_DISEASE: EffectKind = EffectKind(0x23);
pub const EE_GFX_EFFECT_KIND_VIRUS: EffectKind = EffectKind(0x42);

/// The graphic object's animation 13 (`start_frames[13]`, `frame_times[13]` in ms, `frame_counts[13]`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeGfxAnimation {
    pub start: u32,
    pub frame_time: u32,
    pub frame_count: u32,
}

use ee_base::math::um::{advance_orbital, TWO_PI};

/// One orbiting part (`EEOrbital`): its speed (radians a second) and its angle. A drawing asks the host for its model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeGfxOrbital {
    pub speed: f32,
    pub angle: f32,
}

impl EeGfxOrbital {
    /// `EEOrbital::Update`: the angle advanced by the speed over the tick, wrapped to -pi..pi.
    pub fn update(&mut self, tick_seconds: f32) {
        self.angle = advance_orbital(self.angle, self.speed, tick_seconds);
    }
}

/// The effect's orbitals (`orbitals`, copies of the graphic's) and the angles the draw uses (`mAngles`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeGfxOrbitals {
    pub list: Vec<EeGfxOrbital>,
    pub angles: Vec<f32>,
}

/// The orbiting effects' state beyond the shot's and the aged record's.
#[derive(Clone, Debug, PartialEq)]
pub struct EeGfxEffectOrbit {
    /// owned: made on first use, freed with the record
    pub orbitals: Option<Box<EeGfxOrbitals>>,
    /// `mOrbitalCount`: the graphic's orbital count when they were copied
    pub count: i32,
    /// the disease's and virus's `time` (ms into the frame) and `frame` (both saved), the draw's frame
    pub time: f32,
    pub frame: u32,
    pub draw_frame: u32,
    /// the virus's `mScroll` (the texture's u offset, saved) and the draw's copy
    pub scroll: f32,
    pub draw_scroll: f32,
    /// the hurricane's (`effect_hurricane.rs`) `mSpawnTime` (ms until its next linked effect) and `scale` (0.1..1),
    /// both saved, and the draw's scale
    pub spawn_time: f32,
    pub scale: f32,
    pub draw_scale: f32,
}

impl Default for EeGfxEffectOrbit {
    fn default() -> EeGfxEffectOrbit {
        EeGfxEffectOrbit {
            orbitals: None,
            count: 0,
            time: 0.0,
            frame: 0,
            draw_frame: 0,
            scroll: 0.0,
            draw_scroll: 0.0,
            spawn_time: 0.0,
            scale: 0.0,
            draw_scale: 0.0,
        }
    }
}

/// The orbitals (made on first use).
pub(crate) fn orbitals(o: &mut EeGfxEffectOrbit) -> &mut EeGfxOrbitals {
    o.orbitals.get_or_insert_with(Box::default)
}

/// Copies the graphic's orbitals (`GetOrbitalCount`, `GetOrbital`), at random starting angles when `turn`
/// (`GetRandom() * 2 pi`, one draw each in order).
pub(crate) fn copy_orbitals<H: Effect3DHost>(orbit: &mut EeGfxEffectOrbit, h: &mut H, turn: bool) {
    let count = h.orbital_count();
    let rng = (turn && count > 0).then(|| h.effect_random());
    {
        orbit.count = count as i32;
        let o = orbitals(orbit);
        o.angles.resize(count as usize, 0.0);
        for i in 0..count {
            let orbital = h.orbital(i);
            o.list.push(orbital);
            if let Some(rng) = &rng {
                o.list[i as usize].angle = rng.random() * TWO_PI;
            }
        }
    }
}

/// `Update` of each orbital.
pub(crate) fn update_orbitals(orbit: &mut EeGfxEffectOrbit, tick_seconds: f32) {
    {
        let count = orbit.count;
        let o = orbitals(orbit);
        for i in 0..count.max(0) as usize {
            o.list[i].update(tick_seconds);
        }
    }
}

/// `Queue`'s copy of the orbitals' angles.
pub(crate) fn keep_angles(orbit: &mut EeGfxEffectOrbit) {
    {
        let count = orbit.count;
        let o = orbitals(orbit);
        for i in 0..count.max(0) as usize {
            o.angles[i] = o.list[i].angle;
        }
    }
}

/// Each orbital's model turned to its kept angle (its pre-model transformation).
pub(crate) fn turn_orbitals(orbit: &EeGfxEffectOrbit, pictures: &dyn EffectPictures, x: &mut DrawList) {
    let Some(o) = &orbit.orbitals else { return };
    let mut t = identity();
    for (i, angle) in (0..orbit.count).zip(&o.angles) {
        t.set_orientation(RotationOrder::Ypr, *angle, 0.0, 0.0);
        x.model_pre_transform(pictures.orbital_model(i as u32), &t);
    }
}

/// The draw of the model at `opacity` (fading below 1).
fn draw_faded(x: &mut DrawList, model: EeGfxModel, opacity: Option<f32>) {
    if let Some(o) = opacity {
        x.model_opacity(model, o);
    }
    x.model_draw(model, 1.0);
}

/// The orbiting effects' virtuals.
pub(crate) fn orbit<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, OrbitState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    if r.base.kind != EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE {
        return sick(op, r, g, h);
    }
    match op {
        // from `shot.path.start` to `shot.location` (the C++ constructor's points)
        EeGfxEffect3DOp::CreateBetween { from, to } => {
            let mut t = identity();
            {
                let direction = GeVector { x: to.x - from.x, y: to.y - from.y, z: to.z - from.z };
                r.own.shot.path = Ge3DLine { start: from, direction };
                t.m[0][3] = from.x;
                t.m[1][3] = from.y;
                t.m[2][3] = from.z;
                r.base.transformation = t;
            }
            h.move_to_transformation(r.base);
            let duration = g.duration as f32;
            {
                r.base.bounding_radius = g.size;
                r.own.shot.speed =
                    1000.0 / (((h.effect_random().random() - 0.5) * duration) * 0.25 + duration) / 1000.0;
            }
            Ok(())
        }
        EeGfxEffect3DOp::SetUp => {
            let media = h.load_media();
            copy_orbitals(&mut r.own.orbit, h, true);
            Ok(media?)
        }
        EeGfxEffect3DOp::Queue => {
            h.base_queue(r.base)?;
            {
                r.own.shot.draw_position = r.own.shot.position;
                let t = r.base.transformation;
                r.own.shot.location = Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] };
                keep_angles(&mut r.own.orbit);
            }
            h.queue(r.base.kind.queue());
            Ok(())
        }
        EeGfxEffect3DOp::Step => {
            update_orbitals(&mut r.own.orbit, g.tick_seconds);
            let position = {
                r.own.shot.position += g.tick_time * r.own.shot.speed;
                r.own.shot.position
            };
            if position <= 1.0 {
                let point = r.own.shot.path.point_at(position);
                let mut t = identity();
                t.m[0][3] = point.x;
                t.m[1][3] = point.y;
                t.m[2][3] = point.z;
                r.base.transformation = t;
                h.move_to_transformation(r.base);
                Ok(())
            } else {
                r.own.shot.position = 1.0;
                Err(Stop::Ended)
            }
        }
        _ => Ok(()),
    }
}

/// The projectile's draw.
fn draw_projectile(r: Shown<'_, OrbitState>, g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList) {
    let model = pictures.model();
    x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
    x.set_zbuffer(ZBufferMode::TestOnly);
    x.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
    x.lighting(EeGfxLighting::Prelit);
    let (location, draw_position) = (r.own.shot.location, r.own.shot.draw_position);
    let mut t = identity();
    t.m[0][3] = location.x;
    t.m[1][3] = location.y;
    t.m[2][3] = location.z;
    x.model_transform(model, &t);
    x.set_shading_source(ShadingSource::Material);
    x.model_scale(model, g.size);
    turn_orbitals(&r.own.orbit, pictures, x);
    let texture = pictures.texture(0);
    x.model_own_texture(model, texture);
    draw_faded(x, model, if draw_position >= 0.8 { Some((1.0 - draw_position) * 5.0) } else { None });
}

/// `Load` after the base's (the projectile's): the media and the orbitals (at random angles; both results ignored),
/// then the position, speed and path; the first read error. The disease's and virus's: `load_sick`.
pub(crate) fn load_orbit<H: Effect3DHost, F: FileIo>(
    r: &mut EffectOf<'_, OrbitState>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    if r.base.kind != EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE {
        return load_sick(r, f, h);
    }
    let _ = h.load_media();
    copy_orbitals(&mut r.own.orbit, h, true);
    let s = &mut r.own.shot;
    s.position = f.read_f32()?;
    s.speed = f.read_f32()?;
    load_line(f, &mut s.path)
}

/// `Save` after the base's (ignored): the position, speed and path; the first write error.
pub(crate) fn save_orbit<F: FileIo>(r: &EffectOf<'_, OrbitState>, f: &mut F) -> Result<()> {
    if r.base.kind != EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE {
        return save_sick(r, f);
    }
    let s = &r.own.shot;
    f.write_f32(s.position)?;
    f.write_f32(s.speed)?;
    save_line(f, &s.path)
}

/// The disease's and the virus's virtuals: a model on a unit playing the graphic's animation 13 over the effect's
/// duration, its orbitals turning, with the animation's sound at the unit (the host's); the disease stands on its
/// unit's location, the virus on its first tag point (`FollowUnit`) with its texture scrolled in u.
fn sick<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, OrbitState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    let virus = r.base.kind == EE_GFX_EFFECT_KIND_VIRUS;
    match op {
        EeGfxEffect3DOp::SetUp => {
            let media = h.load_media();
            let animation = h.animation();
            {
                r.own.orbit.frame = animation.start;
                r.own.orbit.time = 0.0;
                r.own.aged.age = 0.0;
                copy_orbitals(&mut r.own.orbit, h, false);
            }
            if virus {
                h.follow_unit(r.base);
            } else {
                let location = h.unit_location();
                r.base.transformation = location;
                h.move_to_transformation(r.base);
            }
            r.base.bounding_radius = g.size;
            Ok(media?)
        }
        EeGfxEffect3DOp::Queue => {
            h.base_queue(r.base)?;
            {
                r.own.orbit.draw_frame = r.own.orbit.frame;
                r.own.aged.draw_age = r.own.aged.age;
                if virus {
                    r.own.orbit.draw_scroll = r.own.orbit.scroll;
                }
                let t = r.base.transformation;
                r.own.aged.location = Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] };
                keep_angles(&mut r.own.orbit);
            }
            h.queue(r.base.kind.queue());
            Ok(())
        }
        EeGfxEffect3DOp::Step => step_sick(r, g, h, virus),
        _ => Ok(()),
    }
}

/// The disease's and the virus's step: 7 once the unit is dead or the duration is over.
fn step_sick<H: Effect3DHost>(
    r: &mut EffectOf<'_, OrbitState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    virus: bool,
) -> OpResult {
    let animation = h.animation();
    let (old, mut time) = (r.own.orbit.frame, r.own.orbit.time);
    let mut frame = old;
    let start = frame == animation.start && time == 0.0;
    if g.unit_hit_points <= 0 {
        return Err(Stop::Ended);
    }
    let age = {
        r.own.aged.age += g.tick_time / g.duration as f32;
        r.own.aged.age
    };
    if age > 1.0 {
        return Err(Stop::Ended);
    }
    if virus {
        {
            let o = &mut r.own.orbit;
            o.scroll += g.param1 * g.tick_time;
            if o.scroll > 1.0 {
                o.scroll -= 1.0;
            }
            if o.scroll < 0.0 {
                o.scroll += 1.0;
            }
        }
        h.follow_unit(r.base);
    } else {
        let location = h.unit_location();
        r.base.transformation = location;
        h.move_to_transformation(r.base);
    }
    time = g.tick_time + time;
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
    Ok(())
}

/// The disease's and the virus's draw.
fn draw_sick(r: Shown<'_, OrbitState>, g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList) {
    let model = pictures.model();
    x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
    x.set_zbuffer(ZBufferMode::TestAndWrite);
    x.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
    x.set_shading_source(ShadingSource::Material);
    x.lighting(EeGfxLighting::Unit);
    let (location, draw_frame, draw_age, draw_scroll) =
        (r.own.aged.location, r.own.orbit.draw_frame, r.own.aged.draw_age, r.own.orbit.draw_scroll);
    let mut t = identity();
    t.m[0][3] = location.x;
    t.m[1][3] = location.y;
    t.m[2][3] = location.z;
    x.model_transform(model, &t);
    x.model_frame(model, draw_frame);
    x.model_scale(model, g.size);
    if r.base.kind == EE_GFX_EFFECT_KIND_VIRUS {
        x.model_scroll_u(model, draw_scroll);
    }
    turn_orbitals(&r.own.orbit, pictures, x);
    let texture = pictures.texture(0);
    x.model_own_texture(model, texture);
    draw_faded(x, model, if draw_age >= 0.9 { Some((1.0 - draw_age) * 10.0) } else { None });
}

/// The disease's and the virus's `Load` after the base's: the media and the orbitals (both results ignored), then
/// the time, frame, age and (the virus's) scroll; the first read error.
fn load_sick<H: Effect3DHost, F: FileIo>(r: &mut EffectOf<'_, OrbitState>, f: &mut F, h: &mut H) -> Result<()> {
    let _ = h.load_media();
    copy_orbitals(&mut r.own.orbit, h, false);
    r.own.orbit.time = f.read_f32()?;
    r.own.orbit.frame = f.read_u32()?;
    r.own.aged.age = f.read_f32()?;
    if r.base.kind == EE_GFX_EFFECT_KIND_VIRUS {
        r.own.orbit.scroll = f.read_f32()?;
    }
    Ok(())
}

/// The disease's and the virus's `Save` after the base's (ignored).
fn save_sick<F: FileIo>(r: &EffectOf<'_, OrbitState>, f: &mut F) -> Result<()> {
    f.write_f32(r.own.orbit.time)?;
    f.write_u32(r.own.orbit.frame)?;
    f.write_f32(r.own.aged.age)?;
    if r.base.kind == EE_GFX_EFFECT_KIND_VIRUS {
        f.write_f32(r.own.orbit.scroll)?;
    }
    Ok(())
}

// ---- EEOrbital's members (EEOrbital.cpp 0x208c9b..0x208e6b, the Graphics + LLE cluster's round 1)

/// The projectile, the disease or the virus.
pub(crate) fn draw(r: Shown<'_, OrbitState>, g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList) {
    if r.base.kind == EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE {
        draw_projectile(r, g, pictures, x);
    } else {
        draw_sick(r, g, pictures, x);
    }
}

#[cfg(test)]
#[path = "effect_orbit_tests.rs"]
mod tests;
