//! The 3D particle, the particle emitter and the marching line.
//!
//! - The particle (kind 0x39): placed at a point or a line's start (moving along its direction), set up with a random
//!   turn and brightness, moved by the render queue (drag, gravity, wind, rise, a bounce off the terrain), drawn
//!   after the water growing and fading (or additive), its position applied by the step (`effect_particle.rs` has how it
//!   flies).
//! - The emitter (kind 0x3a): at a point, along a line, or on a unit's tag point; each step it follows its unit's tag
//!   point (the host's `emitter_unit`) or moves itself, ends with its unit or duration, plays its animation sound and
//!   launches bursts of line particles (`emitter_burst`). It draws nothing (its queue answers 10).
//! - The marching line (kind 0x2d): a waypoint line between two points (or units), registered in the map's effect
//!   regions along it (the C++'s), drawn with the terrain as a screen line fading from opaque to 0.3; its age, its ends
//!   and its files.
//!
//! The particles' and the emitter's steps, set-ups and files are simulation-side (the effects' random draws:
//! RUST_PLAN 2.1); the queues and draws are the renderer's.

use crate::gestate::CompareFunction;
use crate::gfx::effect_draw::{EffectPictures, EffectQueue, Look, Shown};
use crate::gfx::effect_host::{EffectHost, ParticleHost, RandomHost};
use crate::gfx::effect_particle::{
    load_particle, particle_set_up, particle_step, particle_update, save_particle, EeGfxParticleSetUp, Ground,
    ParticleGround,
};
use crate::gfx::effect_state::{identity, load_point, save_point, EffectBase, EffectOf, OpResult, SaveVersion, Stop};
use crate::renderer::scene_state::ShadingSource;
use ee_base::fs::{FileIo, Result};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation};
pub use ee_sim::world::effect_store::emitter::{Emitter as EeGfxEffectEmitter, EmitterBurst as EeGfxEmitterBurst};
use ee_sim::world::effect_store::emitter::{EmitterUnit as EeGfxEmitterUnit, Path};
use ee_sim::world::effect_store::particle;
pub use ee_sim::world::effect_store::particle::ParticleMotion as EeGfxEmitterMove;
use ee_sim::world::effects::EffectRandom;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart};
use crate::gfx::effect_record::ParticleState;
use crate::gfx::effects::EeGfxColor;
use crate::gfx::lighting::EeGfxLighting;

/// A marching line's end: the unit it starts at or the one it goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnd {
    From,
    To,
}

impl LineEnd {
    /// both ends, in the save's order
    pub const BOTH: [LineEnd; 2] = [LineEnd::From, LineEnd::To];
}

/// A marching line's state (`EEE3DMarchingLine`'s plain members).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxEffectMarch {
    /// `mFrom`, `mTo`: the ends without units
    pub from: Ge3DPoint,
    pub to: Ge3DPoint,
    /// `mDrawFrom`, `mDrawTo`: the ends `Queue` took for the draw (the units' positions, else the points)
    pub draw_from: Ge3DPoint,
    pub draw_to: Ge3DPoint,
    /// `mCC` (saved; nothing else reads it) and `time` (ms; saved)
    pub cc: f32,
    pub time: f32,
}

/// What the particle emitter asks.
pub trait ParticleEmitterHost: EffectHost + RandomHost + ParticleHost + EmitterHost {
    fn emitter_place(&mut self, r: &mut EffectBase);
    fn emitter_unit(&mut self, tag_point: u32) -> EeGfxEmitterUnit;
    fn emitter_sound(&mut self, location: &Ge3DPoint, first: bool);
}

/// What the marching line asks of the units at its ends.
pub trait MarchingLineHost: EffectHost {
    fn effect_queue(&mut self, r: &mut EffectBase) -> OpResult;
    fn march_media(&mut self);
    fn march_ends(&mut self, from: &Ge3DPoint, to: &Ge3DPoint) -> [Ge3DPoint; 2];
    fn march_set_unit(&mut self, end: LineEnd, id: u32);
    fn march_unit_id(&mut self, end: LineEnd) -> Option<u32>;
}

/// The particles' and the emitter's ground through the host.
fn ground<H: ParticleHost>(h: &mut H) -> crate::gfx::effect_particle::EeGfxParticleGround<'_> {
    h.particle_ground()
}

/// The record's position.
fn position(r: &EffectBase) -> Ge3DPoint {
    let t = r.transformation;
    Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] }
}

/// The effect moved to a fresh transformation at `p` (`SetTransformation`).
fn place<H: EffectHost>(r: &mut EffectBase, h: &mut H, p: Ge3DPoint) {
    let mut t = identity();
    t.m[0][3] = p.x;
    t.m[1][3] = p.y;
    t.m[2][3] = p.z;
    r.transformation = t;
    h.move_to_transformation(r);
}

/// The 3D particle's virtuals.
pub(crate) fn particle<H: EffectHost + RandomHost + ParticleHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, ParticleState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        // 0x4f4d77 / 0x4f4e27: at the point or along the line, the game clock, the graphic effect's duration
        EffectOp::Start(EffectStart::At(p)) | EffectOp::Start(EffectStart::Along(Ge3DLine { start: p, .. })) => {
            if let EffectOp::Start(EffectStart::Along(Ge3DLine { direction: d, .. })) = op {
                r.own.particle.velocity = Ge3DPoint { x: d.x, y: d.y, z: d.z };
            }
            place(r.base, h, p);
            let now = h.particle_tick(p).now;
            {
                let s = &mut r.own.particle;
                s.draw_position = p;
                s.last_time = now;
                s.duration = g.duration as f32;
            }
            Ok(())
        }
        // 0x4f4f56: the turn and brightness, the radius, the media
        EffectOp::SetUp => {
            let s =
                EeGfxParticleSetUp { fixed_turn: g.int_param1 != 0, brightness: g.param2, brightness_spread: g.param3 };
            {
                particle_set_up(&h.effect_random(), r, &s);
                r.base.bounding_radius = g.size;
            }
            Ok(h.load_media()?)
        }
        // 0x4f4d0f: the base's, the move (0x4f50b2), the water's queue
        EffectOp::Queue => {
            h.base_queue(r.base)?;
            let p = r.base.display_position(position(r.base));
            let tick = h.particle_tick(p);
            let table = ground(h);
            particle_update(r, &tick, &mut Ground(&table))?;
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        // 0x4f588d: 7 once outlived; the moved position applied
        EffectOp::Step => {
            let p = position(r.base);
            let now = h.particle_tick(p).now;
            if let Some(at) = particle_step(r, now)? {
                h.move_to(r.base, at);
            }
            Ok(())
        }
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

/// The particle's draw (0x4f556b): the model in the effect's colour growing from the start size, alpha blended
/// and fading with age (or additive and lit by the fog factor with the effect's flag 1), at the particle's turn and
/// position; the model's colour, opacity and the fog restored.
pub(crate) fn draw_particle(
    r: Shown<'_, ParticleState>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    let &EeGfxGraphicFacts { param1: opacity, param5: red, param6: green, param7: blue, flag1: glows, .. } = g;
    let p = r.own.display();
    let model = pictures.model();
    let color = EeGfxColor { red, green, blue };
    let size = (g.size - g.start_size) * p.draw_age + g.start_size;
    if !glows {
        x.look(Look::BLENDED, g);
        x.model_opacity(model, (1.0 - p.draw_age) * opacity);
        x.light(p.brightness);
    } else {
        let light = x.fog_factor(&p.draw_position);
        x.look(Look::ADDED, g);
        x.model_opacity(model, opacity);
        x.light((1.0 - p.draw_age) * p.brightness * light);
    }
    x.model_color(model, color);
    let texture = pictures.texture(0);
    x.model_texture(model, texture);
    let mut t = identity();
    t.set_orientation(RotationOrder::Ypr, p.yaw, p.pitch, p.roll);
    t.place(&p.draw_position);
    t.m[3] = [0.0, 0.0, 0.0, 1.0];
    x.model_transform(model, &t);
    x.model_scale(model, size);
    x.model_draw(model, 1.0);
}

/// The emitter's virtuals.
pub(crate) fn emitter<H: ParticleEmitterHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectEmitter>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        // 0x4f5dd7 / 0x4f5e82: at the point or along the line
        EffectOp::Start(EffectStart::At(p)) | EffectOp::Start(EffectStart::Along(Ge3DLine { start: p, .. })) => {
            if let EffectOp::Start(EffectStart::Along(Ge3DLine { direction: d, .. })) = op {
                r.own.velocity = Ge3DPoint { x: d.x, y: d.y, z: d.z };
            }
            place(r.base, h, p);
            Ok(())
        }
        // 0x4f5f23: on the unit (the C++ places it)
        EffectOp::Start(EffectStart::OnUnit(_)) => {
            h.emitter_place(r.base);
            Ok(())
        }
        // 0x4f634b: the timers
        EffectOp::SetUp => {
            {
                r.own.time = 0.0;
                r.own.emit_time = 0.0;
            }
            Ok(())
        }
        // nothing to draw (ICF-folded into 0x1020dc)
        EffectOp::Queue => Err(Stop::Unseen),
        EffectOp::Step => emitter_step(r, g, h),
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

/// `EEE3DParticleEmitter::Step` (0x4f6417): the place (the unit's tag point, else its own move), the end (its unit's
/// death or hit points, its duration), the transformation there, the animation sound, the burst.
fn emitter_step<H: ParticleEmitterHost>(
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
        let wind = h.particle_tick(*out).wind;
        let m = EeGfxEmitterMove {
            wind,
            rise: g.param4,
            gravity: g.param8,
            wind_share: g.param9,
            restitution: g.param10,
            drag: g.param11,
            bounces: g.flag2,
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
            pitch: g.param1,
            pitch_spread: g.param2,
            yaw: g.param3,
            yaw_spread: g.param4,
            speed: g.param5,
            speed_spread: g.param6,
            interval: g.int_param1,
            interval_spread: g.int_param2,
        };
        res = on_burst(r, delta, location, &transformation, &b, res, h);
    }
    r.own.stepped = true;
    res
}

/// The burst over a copy of the record (the lines it launches make other effects, not this one).
fn on_burst<H: ParticleEmitterHost>(
    r: &mut EffectOf<'_, EeGfxEffectEmitter>,
    delta: f32,
    location: Ge3DPoint,
    transformation: &GeTransformation,
    b: &EeGfxEmitterBurst,
    res: OpResult,
    h: &mut H,
) -> OpResult {
    emitter_burst(&h.effect_random(), r, delta, (location, transformation), b, res, h)
}

/// The marching line's virtuals.
pub(crate) fn march<H: MarchingLineHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectMarch>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        // 0x4f38a4: the timers, the graphic object's media
        EffectOp::SetUp => {
            {
                r.own.cc = 0.0;
                r.own.time = 0.0;
            }
            h.march_media();
            Ok(())
        }
        // 0x4f3ee8 after the base's: the saved units back, the media
        EffectOp::Repair => {
            h.march_media();
            Ok(())
        }
        // 0x4f3793: the base effect's (not the 3D one's), the ends for the draw, the terrain's queue
        EffectOp::Queue => {
            h.effect_queue(r.base)?;
            let (from, to) = (r.own.from, r.own.to);
            [r.own.draw_from, r.own.draw_to] = h.march_ends(&from, &to);
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        // 0x4f4068: 7 once a set duration is up
        EffectOp::Step => {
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
        EffectOp::Start(_) | EffectOp::Rebuild => Ok(()),
    }
}

/// `Load` or `Save` of the 3D particle after `EEEffect3D`'s (0x4f53bc / 0x4f57fc: its result is ignored, the media's
/// too).
pub(crate) fn particle_file<H: EffectHost + ParticleHost, F: FileIo>(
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
        r.own.particle.duration = h.particle_tick(r.own.particle.draw_position).duration as f32;
    }
    result
}

/// `Load` or `Save` of the marching line after `EEEffect3D`'s, whose result is `base` (0x4f3b66 / 0x4f3f56: the time,
/// mCC, then each end's unit: a flag and its id).
pub(crate) fn march_file<H: MarchingLineHost, F: FileIo>(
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

/// The marching line's reads after the base's: the time, mCC and the two units' ids (kept until
/// `RepairPointers`).
fn load_march<H: MarchingLineHost, F: FileIo>(
    r: &mut EffectOf<'_, EeGfxEffectMarch>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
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
fn save_march<H: MarchingLineHost, F: FileIo>(r: &EffectOf<'_, EeGfxEffectMarch>, f: &mut F, h: &mut H) -> Result<()> {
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

/// A line on the screen between the ends, from opaque to 0.3, without fog, over the terrain only (0x4f3c68).
pub(crate) fn draw_march(r: Shown<'_, EeGfxEffectMarch>, g: &EeGfxGraphicFacts, x: &mut DrawList) {
    let (from, to) = (r.own.draw_from, r.own.draw_to);
    let start = x.screen_point(&from);
    let end = x.screen_point(&to);
    x.set_fog(false);
    x.look(Look { shading: ShadingSource::Vertex, lighting: EeGfxLighting::White, ..Look::BLENDED }, g);
    x.set_zcompare(CompareFunction::Less);
    x.screen_line(start, end, 1.0, 0.3);
}

/// `EEE3DParticleEmitter::Step`'s start: the tick in ms (`GetTickSeconds() * 1000`) added to the running time;
/// returns it (the move takes it in seconds, `/ 1000`).
pub fn emitter_begin(r: &mut EffectOf<'_, EeGfxEffectEmitter>, tick_seconds: f32) -> f32 {
    r.own.begin(tick_seconds)
}

/// `EEE3DParticleEmitter::Move`: drag, gravity, wind and rise on the velocity, the next position from the
/// transformation's; with flag 2 a bounce off the terrain, 7 off the map.
pub fn emitter_move<G: ParticleGround>(
    r: &mut EffectOf<'_, EeGfxEffectEmitter>,
    seconds: f32,
    m: &EeGfxEmitterMove,
    ground: &mut G,
    out: &mut Ge3DPoint,
) -> OpResult {
    let t = r.base.transformation;
    let origin = Ge3DPoint { x: t.x(), y: t.y(), z: t.z() };
    let v = &mut r.own.velocity;
    *out = m.advance(v, origin, seconds);
    if let Some([x, y]) = m.terrain_tile(*out) {
        if !ground.is_valid_tile(x, y) {
            return Err(Stop::Ended);
        }
        let height = ground.mesh_z(out.x, out.y);
        if out.z <= height {
            let normal = ground.mesh_normal(out.x, out.y);
            particle::bounce(out, v, height, normal, m.restitution);
        }
    }
    Ok(())
}

/// The emitter's line effects (`CreateLineEffect(line, mLinkedEffect1, NULL)`; its result).
pub trait EmitterHost {
    fn line(&mut self, start: Ge3DPoint, direction: Ge3DPoint) -> OpResult;
}

/// `EEE3DParticleEmitter::Step`'s burst (when the effect goes on): the countdown by the tick; when it runs out,
/// `count` line particles from the location, each spread, turned by a random pitch and yaw from the transformation
/// and thrown at a random speed, then a new random countdown. Returns the last line's result (`result` without a
/// burst).
pub fn emitter_burst<H: EmitterHost>(
    rng: &EffectRandom,
    r: &mut EffectOf<'_, EeGfxEffectEmitter>,
    delta: f32,
    (location, transformation): (Ge3DPoint, &GeTransformation),
    b: &EeGfxEmitterBurst,
    result: OpResult,
    host: &mut H,
) -> OpResult {
    let mut result = result;
    if r.own.burst_due(delta) {
        for (start, direction) in b.lines(rng, location, *transformation) {
            result = host.line(start, direction);
        }
        r.own.reset_countdown(rng, b);
    }
    result
}

/// `EEE3DParticleEmitter::Load`'s own reads after `EEEffect3D::Load` (ignored): the velocity, running time,
/// countdown and tag point; the first error.
pub fn load_emitter<F: FileIo>(r: &mut EffectOf<'_, EeGfxEffectEmitter>, f: &mut F) -> Result<()> {
    let e = &mut *r.own;
    e.velocity = load_point(f)?;
    e.time = f.read_f32()?;
    e.emit_time = f.read_f32()?;
    e.tag_point = f.read_u32()?;
    Ok(())
}

/// `EEE3DParticleEmitter::Save`'s own writes.
pub fn save_emitter<F: FileIo>(r: &EffectOf<'_, EeGfxEffectEmitter>, f: &mut F) -> Result<()> {
    let e = &*r.own;
    save_point(f, &e.velocity)?;
    f.write_f32(e.time)?;
    f.write_f32(e.emit_time)?;
    f.write_u32(e.tag_point)
}

#[cfg(test)]
#[path = "effect_particles_tests.rs"]
mod tests;

/// The emitter's `Load` or `Save`; the base's result is ignored.
pub(crate) fn emitter_file<F: FileIo>(load: bool, r: &mut EffectOf<'_, EeGfxEffectEmitter>, f: &mut F) -> Result<()> {
    if load {
        load_emitter(r, f)
    } else {
        save_emitter(r, f)
    }
}
