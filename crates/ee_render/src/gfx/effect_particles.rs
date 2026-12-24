//! The 3D particle, the particle emitter and the marching line whole in Rust on `EEE3DRust` (`EEE3DParticle`
//! 0xf4bf3..0xf5d94, `EEE3DParticleEmitter` 0xf5d94..0xf69e3, `EEE3DMarchingLine` 0xf3580..0xf4247, deleted).
//!
//! - The particle (kind 0x39): placed at a point or a line's start (moving along its direction), set up with a random
//!   turn and brightness, moved by the render queue (drag, gravity, wind, rise, a bounce off the terrain), drawn in
//!   pass 6 growing and fading (or additive), its position applied by the step. Its set-up, move, tick and files were
//!   already `effect_state.rs`'s; the original's memory pool is gone (a `new` effect each).
//! - The emitter (kind 0x3a): at a point, along a line, or on a unit's tag point; each step it follows its unit's tag
//!   point (the host's `emitter_unit`) or moves itself, ends with its unit or duration, plays its animation sound and
//!   launches bursts of line particles (`emitter_burst`). It draws nothing (its queue answers 10).
//! - The marching line (kind 0x2d): a waypoint line between two points (or units), registered in the map's effect
//!   regions along it (the C++'s), drawn in pass 4 as a screen line fading from opaque to 0.3; its age, its ends and
//!   its files.
//!
//! The particles' and the emitter's steps, set-ups and files are simulation-side (the effects' random draws:
//! RUST_PLAN 2.1); the queues and draws are the renderer's.

use crate::gestate::{BlendFactor, CompareFunction, ZBufferMode};
use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_state::{OpResult, SaveVersion, Stop};
use crate::renderer::scene_state::ShadingSource;
use ee_base::fs::{FileIo, Result};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation};
pub use ee_sim::world::effect_store::emitter::EmitterUnit as EeGfxEmitterUnit;
use ee_sim::world::effect_store::emitter::Path;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_common::Ground;
use crate::gfx::effect_record::ParticleState;
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts, Effect3DHost, LineEnd};
use crate::gfx::effect_state::{
    emitter_begin, emitter_burst, emitter_move, identity, load_particle, particle_set_up, particle_step,
    particle_update, save_particle, EeGfxEffectEmitter, EeGfxEmitterBurst, EeGfxEmitterMove, EeGfxParticleSetUp,
    EffectBase, EffectOf, EmitterHost,
};
use crate::gfx::effects::EeGfxColor;
use crate::gfx::lighting::EeGfxLighting;

/// The particle emitter (`EEE3DParticleEmitter`).
pub const EE_GFX_EFFECT_KIND_EMITTER: EffectKind = EffectKind(0x3a);
/// The marching line (`EEE3DMarchingLine`).
pub const EE_GFX_EFFECT_KIND_MARCHING_LINE: EffectKind = EffectKind(0x2d);

/// A marching line's state (`EEE3DMarchingLine`'s plain members).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxEffectMarch {
    /// `mFrom`, `mTo`: the ends without units
    pub from: Ge3DPoint,
    pub to: Ge3DPoint,
    /// `mDrawFrom`, `mDrawTo`: the ends `Queue` took for the draw (the units' positions, else the points)
    pub draw_from: Ge3DPoint,
    pub draw_to: Ge3DPoint,
    /// `mCC` (saved; nothing else reads it) and `mTime` (ms; saved)
    pub cc: f32,
    pub time: f32,
}

/// The particles' and the emitter's ground through the host.
fn ground<H: Effect3DHost>(h: &mut H) -> crate::gfx::effect_common::EeGfxParticleGround<'_> {
    h.particle_ground()
}

/// The record's position.
fn position(r: &EffectBase) -> Ge3DPoint {
    let t = r.transformation;
    Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] }
}

/// The effect moved to a fresh transformation at `p` (`SetTransformation`).
fn place<H: Effect3DHost>(r: &mut EffectBase, h: &mut H, p: Ge3DPoint) {
    let mut t = identity();
    t.m[0][3] = p.x;
    t.m[1][3] = p.y;
    t.m[2][3] = p.z;
    r.transformation = t;
    h.move_to_transformation(r);
}

/// The emitter's lines through the host (`CreateLineEffect` of the graphic effect's linked effect 1).
struct Lines<'a, H: Effect3DHost>(&'a mut H);

impl<H: Effect3DHost> EmitterHost for Lines<'_, H> {
    fn line(&mut self, start: Ge3DPoint, direction: Ge3DPoint) -> OpResult {
        self.0.emitter_line(&start, &direction)
    }
}

/// The 3D particle's virtuals.
pub(crate) fn particle<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, ParticleState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> OpResult {
    match op {
        // 0x4f4d77 / 0x4f4e27: at the point or along the line, the game clock, the graphic effect's duration
        EeGfxEffect3DOp::CreateAt(p) | EeGfxEffect3DOp::CreateLine(Ge3DLine { start: p, .. }) => {
            if let EeGfxEffect3DOp::CreateLine(Ge3DLine { direction: d, .. }) = op {
                r.own.particle.velocity = Ge3DPoint { x: d.x, y: d.y, z: d.z };
            }
            place(r.base, h, p);
            let now = h.particle_tick(&p).now;
            {
                let s = &mut r.own.particle;
                s.draw_position = p;
                s.last_time = now;
                s.duration = g.duration as f32;
            }
            Ok(())
        }
        // 0x4f4f56: the turn and brightness, the radius, the media
        EeGfxEffect3DOp::SetUp => {
            let s = EeGfxParticleSetUp { int_param1: g.int_param1, param2: g.param2, param3: g.param3 };
            {
                particle_set_up(&h.effect_random(), r, &s);
                r.base.bounding_radius = g.size;
            }
            Ok(h.load_media()?)
        }
        // 0x4f4d0f: the base's, the move (0x4f50b2), render queue 4
        EeGfxEffect3DOp::Queue => {
            h.base_queue(r.base)?;
            let p = r.base.display_position(position(r.base));
            let tick = h.particle_tick(&p);
            let table = ground(h);
            particle_update(r, &tick, &mut Ground(&table))?;
            h.queue(4);
            Ok(())
        }
        EeGfxEffect3DOp::DrawPass6 => particle_draw(r, g, h, x),
        // 0x4f588d: 7 once outlived; the moved position applied
        EeGfxEffect3DOp::Step => {
            let p = position(r.base);
            let now = h.particle_tick(&p).now;
            if let Some(at) = particle_step(r, now)? {
                h.move_to(r.base, at);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// `EEE3DParticle::DrawPass6` (0x4f556b): the model in the effect's colour growing from the start size, alpha blended
/// and fading with age (or additive and lit by the fog factor with the effect's flag 1), at the particle's turn and
/// position; the model's colour, opacity and the fog restored.
fn particle_draw<H: Effect3DHost>(
    r: &mut EffectOf<'_, ParticleState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> OpResult {
    let p = r.own.display();
    let model = h.model();
    let color = EeGfxColor { red: g.param5, green: g.param6, blue: g.param7 };
    let size = (g.size - g.start_size) * p.draw_age + g.start_size;
    x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
    let fog = x.get_fog();
    x.set_zbuffer(ZBufferMode::TestOnly);
    x.set_shading_source(ShadingSource::Material);
    if !g.flag1 {
        x.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
        x.lighting(EeGfxLighting::Unit);
        x.model_opacity(model, (1.0 - p.draw_age) * g.param1);
        x.set_ambient(EeGfxColor { red: p.brightness, green: p.brightness, blue: p.brightness });
    } else {
        let light = x.fog_factor(&p.draw_position, fog);
        x.set_blending(BlendFactor::One, BlendFactor::One);
        x.lighting(EeGfxLighting::White);
        x.model_opacity(model, g.param1);
        let v = (1.0 - p.draw_age) * p.brightness * light;
        x.set_ambient(EeGfxColor { red: v, green: v, blue: v });
    }
    x.model_color(model, color);
    let texture = h.texture();
    x.model_texture(model, texture);
    let mut t = identity();
    t.set_orientation(RotationOrder::Ypr, p.yaw, p.pitch, p.roll);
    t.m[0][3] = p.draw_position.x;
    t.m[1][3] = p.draw_position.y;
    t.m[2][3] = p.draw_position.z;
    t.m[3] = [0.0, 0.0, 0.0, 1.0];
    x.model_transform(model, &t);
    x.model_scale(model, size);
    x.model_draw(model, 1.0);
    x.set_fog(fog);
    Ok(())
}

/// The emitter's virtuals.
pub(crate) fn emitter<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, EeGfxEffectEmitter>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        // 0x4f5dd7 / 0x4f5e82: at the point or along the line
        EeGfxEffect3DOp::CreateAt(p) | EeGfxEffect3DOp::CreateLine(Ge3DLine { start: p, .. }) => {
            if let EeGfxEffect3DOp::CreateLine(Ge3DLine { direction: d, .. }) = op {
                r.own.velocity = Ge3DPoint { x: d.x, y: d.y, z: d.z };
            }
            place(r.base, h, p);
            Ok(())
        }
        // 0x4f5f23: on the unit (the C++ places it)
        EeGfxEffect3DOp::Create(_) => {
            h.emitter_place(r.base);
            Ok(())
        }
        // 0x4f634b: the timers
        EeGfxEffect3DOp::SetUp => {
            {
                r.own.time = 0.0;
                r.own.emit_time = 0.0;
            }
            Ok(())
        }
        // nothing to draw (ICF-folded into 0x1020dc)
        EeGfxEffect3DOp::Queue => Err(Stop::Unseen),
        EeGfxEffect3DOp::Step => emitter_step(r, g, h),
        _ => Ok(()),
    }
}

/// `EEE3DParticleEmitter::Step` (0x4f6417): the place (the unit's tag point, else its own move), the end (its unit's
/// death or hit points, its duration), the transformation there, the animation sound, the burst.
fn emitter_step<H: Effect3DHost>(
    r: &mut EffectOf<'_, EeGfxEffectEmitter>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    let delta = emitter_begin(r, g.tick_seconds);
    let seconds = delta / 1000.0;
    let mut location = Ge3DPoint::default();
    let mut transformation = identity();
    let unit = h.emitter_unit(r.own.tag_point);
    // `Move` (0x4f60f5): drag, gravity, wind and rise; a bounce off the terrain (7 off the map with it)
    let step = |r: &mut EffectOf<'_, EeGfxEffectEmitter>, h: &mut H, out: &mut Ge3DPoint| {
        let wind = h.particle_tick(out).wind;
        let m = EeGfxEmitterMove {
            wind,
            param4: g.param4,
            param8: g.param8,
            param9: g.param9,
            param10: g.param10,
            param11: g.param11,
            flag2: g.flag2,
        };
        let table = ground(h);
        emitter_move(r, seconds, &m, &mut Ground(&table), out)
    };
    let mut res = match unit.path(g.flag1) {
        Path::FollowTag => {
            transformation = unit.transformation;
            location = unit.location;
            if unit.tag_missing {
                Err(ee_base::fs::Error::NotFound.into())
            } else {
                Ok(())
            }
        }
        Path::Fixed => {
            location = position(r.base);
            Ok(())
        }
        Path::Drift { keep_orientation } => {
            let moved = step(r, h, &mut location);
            if keep_orientation {
                transformation = r.base.transformation;
            }
            moved
        }
    };
    if unit.expired(r.own.time, g.duration, g.flag2, g.ends_with_unit) {
        res = Err(Stop::Ended);
    }
    if res != Err(Stop::Ended) {
        transformation.m[0][3] = location.x;
        transformation.m[1][3] = location.y;
        transformation.m[2][3] = location.z;
        r.base.transformation = transformation;
        h.move_to_transformation(r.base);
        let first = !r.own.stepped;
        h.emitter_sound(&location, first);
        let b = EeGfxEmitterBurst {
            count: g.int_param3 as u32,
            position_spread: g.emit_spread,
            flat: g.emit_flat,
            param1: g.param1,
            param2: g.param2,
            param3: g.param3,
            param4: g.param4,
            param5: g.param5,
            param6: g.param6,
            int_param1: g.int_param1,
            int_param2: g.int_param2,
        };
        res = on_burst(r, delta, location, &transformation, &b, res, h);
    }
    r.own.stepped = true;
    res
}

/// The burst over a copy of the record (the lines it launches make other effects, not this one).
fn on_burst<H: Effect3DHost>(
    r: &mut EffectOf<'_, EeGfxEffectEmitter>,
    delta: f32,
    location: Ge3DPoint,
    transformation: &GeTransformation,
    b: &EeGfxEmitterBurst,
    res: OpResult,
    h: &mut H,
) -> OpResult {
    emitter_burst(&h.effect_random(), r, delta, (location, transformation), b, res, &mut Lines(h))
}

/// The marching line's virtuals.
pub(crate) fn march<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, EeGfxEffectMarch>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> OpResult {
    match op {
        // 0x4f38a4: the timers, the graphic object's media
        EeGfxEffect3DOp::SetUp => {
            {
                r.own.cc = 0.0;
                r.own.time = 0.0;
            }
            h.march_media();
            Ok(())
        }
        // 0x4f3ee8 after the base's: the saved units back, the media
        EeGfxEffect3DOp::Repair => {
            h.march_media();
            Ok(())
        }
        // 0x4f3793: the base effect's (not the 3D one's), the ends for the draw, render queue 2
        EeGfxEffect3DOp::Queue => {
            h.effect_queue(r.base)?;
            let (from, to) = (r.own.from, r.own.to);
            [r.own.draw_from, r.own.draw_to] = h.march_ends(&from, &to);
            h.queue(2);
            Ok(())
        }
        // 0x4f3c68: a screen line between the projected ends, opaque to 0.3, without fog, depth test only
        EeGfxEffect3DOp::DrawPass4 => {
            x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
            let (from, to) = (r.own.draw_from, r.own.draw_to);
            let start = x.screen_point(&from);
            let end = x.screen_point(&to);
            let fog = x.get_fog();
            let zbuffer = x.get_zbuffer();
            let zcompare = x.get_zcompare();
            x.set_fog(false);
            x.set_zbuffer(ZBufferMode::TestOnly);
            x.set_zcompare(CompareFunction::Less);
            x.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
            x.set_shading_source(ShadingSource::Vertex);
            x.lighting(EeGfxLighting::White);
            x.screen_line(start, end, 1.0, 0.3);
            x.set_fog(fog);
            x.set_zbuffer(zbuffer);
            x.set_zcompare(zcompare);
            Ok(())
        }
        // 0x4f4068: 7 once a set duration is up
        EeGfxEffect3DOp::Step => {
            let time = {
                r.own.time += g.tick_time;
                r.own.time
            };
            if time >= g.duration as f32 && g.duration != 0 {
                Err(Stop::Ended)
            } else {
                Ok(())
            }
        }
        _ => Ok(()),
    }
}

/// `Load` or `Save` of the 3D particle after `EEEffect3D`'s (0x4f53bc / 0x4f57fc: its result is ignored, the media's
/// too).
pub(crate) fn particle_file<H: Effect3DHost, F: FileIo>(
    load: bool,
    r: &mut EffectOf<'_, ParticleState>,
    f: &mut F,
    version: SaveVersion,
    h: &mut H,
) -> Result<()> {
    if !load {
        return save_particle(r, f);
    }
    let _ = h.load_media();
    let mut loaded = false;
    let result = load_particle(r, f, version, &mut loaded);
    if loaded {
        r.own.particle.draw_position = position(r.base);
        r.own.particle.duration = h.effect_duration() as f32;
    }
    result
}

/// `Load` or `Save` of the marching line after `EEEffect3D`'s, whose result is `base` (0x4f3b66 / 0x4f3f56: the time,
/// mCC, then each end's unit: a flag and its id).
pub(crate) fn march_file<H: Effect3DHost, F: FileIo>(
    load: bool,
    base: Result<()>,
    r: &mut EffectOf<'_, EeGfxEffectMarch>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    base?;
    if load {
        load_march(r, f, h)
    } else {
        save_march(r, f, h)
    }
}

/// The marching line's reads after the base's: the time, mCC and the two units' ids (kept by the C++ until
/// `RepairPointers`).
fn load_march<H: Effect3DHost, F: FileIo>(r: &mut EffectOf<'_, EeGfxEffectMarch>, f: &mut F, h: &mut H) -> Result<()> {
    r.own.time = f.read_f32()?;
    r.own.cc = f.read_f32()?;
    for end in LineEnd::BOTH {
        if f.read_bool()? {
            h.march_set_unit(end, f.read_u32()?);
        }
    }
    Ok(())
}

/// The marching line's writes after the base's: the time, mCC and each end unit's flag and id.
fn save_march<H: Effect3DHost, F: FileIo>(r: &EffectOf<'_, EeGfxEffectMarch>, f: &mut F, h: &mut H) -> Result<()> {
    f.write_f32(r.own.time)?;
    f.write_f32(r.own.cc)?;
    for end in LineEnd::BOTH {
        let id = h.march_unit_id(end);
        f.write_bool(id.is_some())?;
        if let Some(id) = id {
            f.write_u32(id)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "effect_particles_tests.rs"]
mod tests;
