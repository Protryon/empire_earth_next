//! The 2D sprites made of parts, one for each tag point of the effect's kind on the unit: the explosion, the fire and the
//! exhaust trail. Also the smoke muzzle blast (no parts: its puffs trail back along its direction) and the smoke puffs.

use crate::gfx::effect_draw::{EffectPictures, EffectQueue, Look, Shown};
use crate::gfx::effect_host::{EffectHost, RandomHost, WindHost};
use crate::gfx::effect_record::PlumeState;
use crate::gfx::effect_sprite::{EeGfx2DPoint, EeGfxEffectSprite};
use crate::gfx::effect_vent::EeGfxFrames;
use ee_base::fs::{FileIo, Result};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation, GeVector};
use ee_base::math::um;
use ee_sim::world::effect_store::lifetime::Motion;
pub use ee_sim::world::effect_store::plume::{Plume as EeGfxEffectPlume, PlumeTick as EeGfxPlumeTick};
use ee_sim::world::effects::EffectRandom;
use ee_sim::world::graphic_effects::GraphicKind;

use crate::gfx::draw_list::{DrawList, SpriteKind};
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart};
use crate::gfx::effect_state::{load_point, save_point, EffectOf, OpResult, Stop};
use crate::gfx::effects::EeGfxColor;
use crate::gfx::lighting::EeGfxLighting;

/// What the effects made of parts ask.
pub trait PartsHost: EffectHost + RandomHost + WindHost {
    fn create_parts(&mut self, lift: f32) -> EeGfx2DPlace;
    fn part_count(&mut self) -> u32;
    fn part(&mut self, index: u32) -> EeGfx2DPart;
    fn set_part(&mut self, index: u32, part: &EeGfx2DPart);
    fn part_frames(&mut self, index: u32) -> EeGfxFrames;
    fn parts_snapshot(&mut self);
    fn part_follow(&mut self, index: u32) -> EeGfx2DPoint;
    fn max_hit_points(&mut self) -> i32;
    fn unit_point(&mut self) -> Ge3DPoint;
    fn part_sound(&mut self, location: Ge3DPoint, frame: u32, changed: bool, part0: bool);
}

/// Whether `kind` is one of this file's: the exhaust trail, explosion, fire, the two smoke puffs and the smoke muzzle
/// blast.
pub fn is_parts(kind: GraphicKind) -> bool {
    matches!(
        kind,
        GraphicKind::EXHAUST_TRAIL
            | GraphicKind::EXPLOSION
            | GraphicKind::FIRE
            | GraphicKind::SMOKE_PLUME
            | GraphicKind::VELOCITY_PARTICLE
            | GraphicKind::SMOKE_MUZZLE_BLAST
    )
}

/// The explosion's parts' lift (0x43fb24); the exhaust trail's growth (0x43fb18); the muzzle blast's rise per ms.
const EXPLOSION_LIFT: f32 = 0.4;
const EXHAUST_GROWTH: f32 = 6.0;
const BLAST_RISE: f32 = 0.00035;

/// One part as the host reads and writes it (`EEEffect2DPart` without its graphic object).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfx2DPart {
    pub position: Ge3DPoint,
    /// the tag point's index (10000: the unit's own position)
    pub tag: u32,
    pub frame: u32,
    pub draw_frame: u32,
    pub time: f32,
    pub done: bool,
}

/// `CreateParts`' place: the position and the height (the farthest part plus the effect's size).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfx2DPlace {
    pub position: Ge3DPoint,
    pub height: f32,
}

/// `SetUp` of the explosion and exhaust trail: the parts `lift` above a buried unit, the position and radius; 0.
fn make_parts<H: PartsHost>(r: &mut EffectOf<'_, EeGfxEffectSprite>, lift: f32, h: &mut H) -> EeGfx2DPlace {
    let place = h.create_parts(lift);
    h.set_position(r.base, place.position);
    place
}

/// The parts' virtuals.
pub fn parts<H: PartsHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectSprite>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    let kind = r.base.kind;
    match (kind, op) {
        // 0xdf6d0: a random spin direction
        (GraphicKind::EXHAUST_TRAIL, EffectOp::Start(EffectStart::OnUnit(_))) => {
            let clockwise = h.effect_random().random() < 0.5;
            let s = &mut *r.own;
            s.angle = 0.0;
            s.draw_angle = 0.0;
            s.flag = clockwise;
            Ok(())
        }
        // 0xdfdd2 / 0xdf7f2: the parts, 0.4 up for the explosion
        (GraphicKind::EXPLOSION | GraphicKind::EXHAUST_TRAIL, EffectOp::SetUp) => {
            let lift = if kind == GraphicKind::EXPLOSION { EXPLOSION_LIFT } else { 0.0 };
            let place = make_parts(r, lift, h);
            r.base.bounding_radius = place.height;
            Ok(())
        }
        // 0xe0498: the parts raised by half the size, each on a random frame of its animation
        (GraphicKind::FIRE, EffectOp::SetUp) => {
            let offset = g.size * 0.5;
            let place = h.create_parts(0.0);
            let rng = h.effect_random();
            for i in 0..h.part_count() {
                let mut part = h.part(i);
                part.position.z += offset;
                let frames = h.part_frames(i);
                part.frame = frames.start.wrapping_add(rng.random_long(0, frames.count.wrapping_sub(1) as i32) as u32);
                h.set_part(i, &part);
            }
            {
                h.set_position(r.base, place.position);
                r.base.bounding_radius = place.height;
            }
            Ok(())
        }
        // 0xdfdf5 / 0xdf776: the parts' frames for the draw, the water's queue (the units' for the trail, its spin
        // copied)
        (GraphicKind::EXPLOSION | GraphicKind::EXHAUST_TRAIL, EffectOp::Queue) => {
            h.base_queue(r.base)?;
            if kind == GraphicKind::EXHAUST_TRAIL {
                r.own.draw_angle = r.own.angle;
            }
            h.parts_snapshot();
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        // 0xe042c: queued while the unit is alive and damaged to the threshold, more parts the more damaged; else 9
        (GraphicKind::FIRE, EffectOp::Queue) => {
            let &EeGfxGraphicFacts { param2: health_limit, .. } = g;
            let count = h.part_count();
            h.base_queue(r.base)?;
            h.parts_snapshot();
            let health = g.unit_hit_points as f32 / h.max_hit_points() as f32;
            if health <= health_limit && g.unit_hit_points > 0 {
                let damage = 1.0 - health / health_limit;
                let shown = um::lrintf(count as f32 * damage);
                let last = count as i32 - 1;
                r.own.last_part = if shown < last { shown } else { last };
                h.queue(EffectQueue::of(r.base.kind));
                Ok(())
            } else {
                Err(Stop::NothingShown)
            }
        }
        // 0xe0123 / 0xdfa66: the unfinished parts animate (the exhaust trail spinning a turn a second); 7 once all are
        // done
        (GraphicKind::EXPLOSION | GraphicKind::EXHAUST_TRAIL, EffectOp::Step) => {
            if kind == GraphicKind::EXHAUST_TRAIL {
                let spin = g.tick_seconds * 6.283_185_5;
                let s = &mut *r.own;
                if s.flag {
                    s.angle += spin;
                    if s.angle > 3.141_592_7 {
                        s.angle -= 6.283_185_5;
                    }
                } else {
                    s.angle -= spin;
                    if s.angle < -3.141_592_7 {
                        s.angle += 6.283_185_5;
                    }
                }
            }
            let count = h.part_count();
            let mut done = 0;
            for i in 0..count {
                let mut part = h.part(i);
                if !part.done {
                    if kind == GraphicKind::EXPLOSION {
                        explosion_part(r, i, &mut part, g, h);
                    } else {
                        exhaust_part(i, &mut part, g, h);
                    }
                }
                if part.done {
                    done += 1;
                }
            }
            if done == count {
                Err(Stop::Ended)
            } else {
                Ok(())
            }
        }
        // 0xe076f: follows the unit and animates every part while it is alive and damaged enough; else 7
        (GraphicKind::FIRE, EffectOp::Step) => {
            let &EeGfxGraphicFacts { param2: health_limit, .. } = g;
            let location = h.unit_point();
            let count = h.part_count();
            if r.base.position != location {
                h.set_position(r.base, location);
            }
            if g.unit_hit_points as f32 / h.max_hit_points() as f32 <= health_limit && g.unit_hit_points > 0 {
                for i in 0..count {
                    fire_part(r, i, g, h);
                }
                Ok(())
            } else {
                Err(Stop::Ended)
            }
        }
        (GraphicKind::SMOKE_MUZZLE_BLAST, _) => blast(op, r, g, h),
        _ => Ok(()),
    }
}

/// The explosion's part `i` (0xe01b6): its frame by the tick, done past the last; the first part's sound.
fn explosion_part<H: PartsHost>(
    r: &mut EffectOf<'_, EeGfxEffectSprite>,
    i: u32,
    part: &mut EeGfx2DPart,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) {
    let location = r.base.position;
    let (time, old) = (part.time, part.frame);
    let frames = h.part_frames(i);
    let start = part.frame == frames.start && time == 0.0;
    let mut frame = old;
    let mut time = g.tick_time + time;
    let mut done = false;
    if time >= frames.time as f32 {
        let n = um::lrintf(time / frames.time as f32) as u32;
        time -= n.wrapping_mul(frames.time) as f32;
        frame = n.wrapping_add(old);
        done = frame > frames.last;
        part.done = done;
        h.set_part(i, part);
    }
    if !done {
        part.frame = frame;
        part.time = time;
        h.set_part(i, part);
        if i == 0 {
            h.part_sound(location, frame, start || frame != old, true);
        }
    }
}

/// The exhaust trail's part `i` (0xdfb2e): its frame by the tick, done past the last.
fn exhaust_part<H: PartsHost>(i: u32, part: &mut EeGfx2DPart, g: &EeGfxGraphicFacts, h: &mut H) {
    let frames = h.part_frames(i);
    let mut frame = part.frame;
    let mut time = g.tick_time + part.time;
    if time >= frames.time as f32 {
        let n = um::lrintf(time / frames.time as f32) as u32;
        time -= n.wrapping_mul(frames.time) as f32;
        frame = n.wrapping_add(frame);
        let done = frame > frames.last;
        part.done = done;
        if done {
            h.set_part(i, part);
            return;
        }
    }
    part.frame = frame;
    part.time = time;
    h.set_part(i, part);
}

/// The fire's part `i` (0xe0a22): to its tag point on the unit, half the size up; its frame looping over the
/// animation; the first part's sound.
fn fire_part<H: PartsHost>(r: &mut EffectOf<'_, EeGfxEffectSprite>, i: u32, g: &EeGfxGraphicFacts, h: &mut H) {
    let location = r.base.position;
    let mut half = g.size * 0.5;
    let mut part = h.part(i);
    let (time, old) = (part.time, part.frame);
    let frames = h.part_frames(i);
    let start = part.frame == frames.start && time == 0.0;
    let placed = h.part_follow(i);
    if placed.has {
        part.position = placed.point;
        half += part.position.z;
        part.position.z = half;
    }
    let mut frame = old;
    let mut time = g.tick_time + time;
    if time >= frames.time as f32 {
        let n = um::lrintf(time / frames.time as f32) as u32;
        time -= n.wrapping_mul(frames.time) as f32;
        frame = frames.start.wrapping_add(n.wrapping_add(old).wrapping_sub(frames.start) % frames.count);
    }
    part.frame = frame;
    part.time = time;
    h.set_part(i, &part);
    if i == 0 {
        h.part_sound(location, frame, start || frame != old, true);
    }
}

/// The smoke muzzle blast.
fn blast<H: PartsHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectSprite>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        // 0xe6664 between two units / 0xe6a07 at a point, from the weapon point to the target: the direction, the place, the radius, a random rotation
        EffectOp::Start(EffectStart::Between { from: start, to: end }) => {
            let mut v = GeVector { x: end.x - start.x, y: end.y - start.y, z: end.z - start.z };
            v.normalize();
            {
                let s = &mut *r.own;
                s.velocity = Ge3DPoint { x: v.x, y: v.y, z: v.z };
                h.set_position(r.base, start);
                r.base.bounding_radius = g.size;
            }
            let rotation = h.effect_random().random() * 6.283_185_5;
            let s = &mut *r.own;
            s.age = 0.0;
            s.rotation = rotation;
            Ok(())
        }
        // 0xe6b26
        EffectOp::SetUp => Ok(h.load_media()?),
        // 0xe844d (the winter breath's): the age and position for the draw, the water's queue
        EffectOp::Queue => {
            h.base_queue(r.base)?;
            {
                let s = &mut *r.own;
                s.draw_age = s.age;
                s.draw_position = r.base.position;
            }
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        // 0xe6d9b: ages and moves along the direction, slowing to a stop at parameter 2's age, drifting with the wind
        // and rising; 7 once its duration is over
        EffectOp::Step => {
            let &EeGfxGraphicFacts { param1: speed, param2: stop_age, .. } = g;
            let wind = h.wind();
            let elapsed = g.tick_seconds * 1000.0;
            let mut step = speed * g.tick_seconds;
            let age = {
                r.own.age += elapsed;
                r.own.age
            };
            if !(age <= g.duration as f32) {
                return Err(Stop::Ended);
            }
            let mut fade = 1.0 - age / stop_age;
            if fade < 0.0 {
                fade = 0.0;
            }
            step = fade * fade * step;
            let (v, at) = (r.own.velocity, r.base.position);
            let p = Ge3DPoint {
                x: v.x * step + wind.x * elapsed / 10.0 + at.x,
                y: v.y * step + wind.y * elapsed / 10.0 + at.y,
                z: (wind.z + BLAST_RISE) * elapsed / 10.0 + v.z * step + at.z,
            };
            h.set_position(r.base, p);
            Ok(())
        }
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

/// The smoke puffs.
pub(crate) fn plume<H: PartsHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, PlumeState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        // 0xe6f35 at a point / the velocity particle along a line: a random rotation and brightness
        EffectOp::Start(EffectStart::At(at)) => {
            plume_new(&h.effect_random(), r, at, g.param1, g.param2, Ge3DPoint::default());
            Ok(())
        }
        EffectOp::Start(EffectStart::Along(Ge3DLine { start, direction: d })) => {
            plume_new(&h.effect_random(), r, start, g.param1, g.param2, Ge3DPoint { x: d.x, y: d.y, z: d.z });
            Ok(())
        }
        // 0xe7049: the media; at the puff, the radius
        EffectOp::SetUp => {
            let media = h.load_media();
            {
                h.set_position(r.base, r.own.plume.start);
                r.base.bounding_radius = g.size;
            }
            Ok(media?)
        }
        // 0xe70b2: the age and the puff's point for the draw, the water's queue
        EffectOp::Queue => {
            h.base_queue(r.base)?;
            {
                r.own.draw_age = r.own.plume.age;
                r.own.draw_position = r.own.plume.start;
            }
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        // 0xe7243: ages and drifts the puff (`plume_step`); the effect follows a velocity particle
        EffectOp::Step => {
            let tick = EeGfxPlumeTick {
                tick_seconds: g.tick_seconds,
                tick_time: g.tick_time,
                wind: h.wind(),
                duration: g.duration,
                glide_time: g.int_param1,
                rise: g.param3,
                still: g.flag1,
            };
            let mut moved = false;
            let res = plume_step(r, &tick, &mut moved);
            if moved {
                h.set_position(r.base, r.own.plume.start);
            }
            res
        }
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

/// `Load` or `Save` of the puff's kinds after `EEEffect2D`'s and the media's (their results ignored).
pub(crate) fn plume_file<H: PartsHost, F: FileIo>(
    load: bool,
    r: &mut EffectOf<'_, PlumeState>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    if load {
        let _ = h.load_media();
        load_plume(r, f)
    } else {
        save_plume(r, f)
    }
}

/// `Load` (`load`) or `Save` of the parts' kinds after `EEEffect2D`'s: the fire's shown parts, the trail's angle and
/// direction, the muzzle blast's direction, age and rotation (the explosion has none: its C++ returns the base's).
pub fn parts_file<H: PartsHost, F: FileIo>(
    load: bool,
    r: &mut EffectOf<'_, EeGfxEffectSprite>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    let s = &mut *r.own;
    match r.base.kind {
        GraphicKind::FIRE => {
            if load {
                s.last_part = f.read_i32()?;
            } else {
                f.write_i32(s.last_part)?;
            }
        }
        GraphicKind::EXHAUST_TRAIL => {
            if load {
                s.angle = f.read_f32()?;
                s.flag = f.read_bool()?;
            } else {
                f.write_f32(s.angle)?;
                f.write_bool(s.flag)?;
            }
        }
        GraphicKind::SMOKE_MUZZLE_BLAST => {
            if load {
                let _ = h.load_media();
                s.velocity = load_point(f)?;
                s.age = f.read_f32()?;
                s.rotation = f.read_f32()?;
            } else {
                save_point(f, &s.velocity)?;
                f.write_f32(s.age)?;
                f.write_f32(s.rotation)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Each (shown) part of the explosion or the fire, additive and lit by the fog, the fire facing the camera
/// (0xdfe62, 0xe0526).
fn draw_flames(
    r: Shown<'_, EeGfxEffectSprite>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    let fire = r.base.kind == GraphicKind::FIRE;
    let mut t = if fire { GeTransformation::IDENTITY } else { x.camera() };
    let model = pictures.plane();
    let count = if fire { (r.own.last_part as u32).wrapping_add(1) } else { pictures.part_count() };
    if fire {
        t.set_orientation(RotationOrder::Ypr, x.camera_yaw(), 0.0, 0.0);
    }
    x.look(Look::ADDED, g);
    for i in 0..count {
        let texture = pictures.part_texture(i);
        let part = pictures.part(i);
        x.model_texture_at(model, texture, part.draw_frame);
        let value = x.fog_factor(&part.position);
        x.light(value);
        t.place(&part.position);
        x.model_transform(model, &t);
        x.model_scale(model, g.size);
        x.model_draw(model, 1.0);
    }
}

/// The exhaust trail: each part blended and turned by the angle, growing to seven times the size as the first part
/// animates (0xdf856).
fn draw_exhaust(
    r: Shown<'_, EeGfxEffectSprite>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    let model = pictures.plane();
    let height = g.size;
    let first = pictures.part(0);
    let frames = pictures.part_frames(0);
    let growth = (first.draw_frame as f32 - frames.start as i32 as f32) / frames.count as i32 as f32 * height;
    let scale = growth * EXHAUST_GROWTH + height;
    let count = pictures.part_count();
    let mut spin = GeTransformation::IDENTITY;
    spin.set_orientation(RotationOrder::Ypr, 0.0, 0.0, r.own.draw_angle);
    let mut t = x.camera().compose(&spin);
    x.look(Look { lighting: EeGfxLighting::Prelit, ..Look::BLENDED }, g);
    for i in 0..count {
        let texture = pictures.part_texture(i);
        let part = pictures.part(i);
        x.model_texture_at(model, texture, part.draw_frame);
        t.place(&part.position);
        x.model_transform(model, &t);
        x.model_scale(model, scale);
        x.model_draw(model, 1.0);
    }
}

/// The muzzle smoke: a growing, fading puff, then up to two smaller turned puffs back along the direction once their
/// delays (time 1, twice time 1) have passed (0xe6b44).
fn draw_blast(r: Shown<'_, EeGfxEffectSprite>, g: &EeGfxGraphicFacts, x: &mut DrawList) {
    let &EeGfxGraphicFacts { time1: puff_delay, param3: fading, alpha: puff_distance, .. } = g;
    let s = *r.own;
    let white = EeGfxColor::WHITE;
    let mut p = s.draw_position;
    let age = s.draw_age / g.duration as f32;
    let size = (g.size - g.start_size) * age + g.start_size;
    let size2 = size * 0.7;
    let size3 = size * 0.55;
    let delay = s.draw_age - puff_delay as f32;
    let delay2 = s.draw_age - puff_delay as f32 * 2.0;
    let alpha = 1.0 - (fading * age + (1.0 - fading));
    let offset = -puff_distance;
    let reference = g.alpha_reference();
    x.sprite(SpriteKind::Blended, &p, white, s.rotation, size, alpha, 1.0, reference);
    if !(delay >= 0.0) {
        return;
    }
    p.x += s.velocity.x * offset;
    p.y += s.velocity.y * offset;
    p.z += s.velocity.z * offset;
    x.sprite(SpriteKind::Blended, &p, white, s.rotation + 1.047_197_6, size2, alpha, 1.0, reference);
    if !(delay2 >= 0.0) {
        return;
    }
    p.x += s.velocity.x * offset;
    p.y += s.velocity.y * offset;
    p.z += s.velocity.z * offset;
    x.sprite(SpriteKind::Blended, &p, white, s.rotation + 2.094_395_2, size3, alpha, 1.0, reference);
}

/// The smoke puff: growing from the start size and fading with age (0xe711b).
pub(crate) fn draw_plume(r: Shown<'_, PlumeState>, g: &EeGfxGraphicFacts, x: &mut DrawList) {
    let s = *r.own;
    let p = s.plume;
    let size = (g.size - g.start_size) * s.draw_age + g.start_size;
    let white = EeGfxColor::WHITE;
    x.sprite(
        SpriteKind::Blended,
        &s.draw_position,
        white,
        p.rotation,
        size,
        (1.0 - s.draw_age) * g.alpha,
        p.brightness,
        g.alpha_reference(),
    );
}

/// The effect's parts, or the muzzle smoke, which has none.
pub(crate) fn draw(
    r: Shown<'_, EeGfxEffectSprite>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    match r.base.kind {
        GraphicKind::EXHAUST_TRAIL => draw_exhaust(r, g, pictures, x),
        GraphicKind::SMOKE_MUZZLE_BLAST => draw_blast(r, g, x),
        _ => draw_flames(r, g, pictures, x),
    }
}

/// `EEE2DSmokePlume::Load`'s own reads after `EEEffect2D::Load` (result ignored) and the C++'s media load: the
/// point, age, rotation, brightness, the first error; kind 0xc then the velocity, whose result it returns (the
/// puff's ignored).
pub fn load_plume<F: FileIo>(r: &mut EffectOf<'_, PlumeState>, f: &mut F) -> Result<()> {
    let p = &mut r.own.plume;
    let puff = load_point(f).and_then(|start| {
        p.start = start;
        p.age = f.read_f32()?;
        p.rotation = f.read_f32()?;
        p.brightness = f.read_f32()?;
        Ok(())
    });
    if r.base.kind != GraphicKind::VELOCITY_PARTICLE {
        return puff;
    }
    p.velocity = load_point(f)?;
    Ok(())
}

/// `EEE2DSmokePlume::Save`'s own writes after `EEEffect2D::Save` (result ignored); kind 0xc then the velocity.
pub fn save_plume<F: FileIo>(r: &EffectOf<'_, PlumeState>, f: &mut F) -> Result<()> {
    let p = &r.own.plume;
    let puff = save_point(f, &p.start).and_then(|()| {
        f.write_f32(p.age)?;
        f.write_f32(p.rotation)?;
        f.write_f32(p.brightness)
    });
    if r.base.kind == GraphicKind::VELOCITY_PARTICLE {
        return save_point(f, &p.velocity);
    }
    puff
}

/// `EEE2DSmokePlume(point, ...)`: at the point, a random rotation, then a random brightness in param 1 +- param 2
/// clamped to 0..1 (the original's `max`/`min` macros); the velocity particle's velocity.
pub fn plume_new(
    rng: &EffectRandom,
    r: &mut EffectOf<'_, PlumeState>,
    start: Ge3DPoint,
    param1: f32,
    param2: f32,
    velocity: Ge3DPoint,
) {
    r.own.plume = EeGfxEffectPlume::new(rng, start, param1, param2, velocity);
}

/// `EEE2DSmokePlume::Step` (and `EEE2DVelocityParticle::Step`): 7 once its life is over; `moved`: the velocity
/// particle moved (the C++ then sets the effect's position to the puff's point: `SetPosition(start)`).
pub fn plume_step(r: &mut EffectOf<'_, PlumeState>, t: &EeGfxPlumeTick, moved: &mut bool) -> OpResult {
    let motion = r.own.plume.step(r.base.kind, t);
    *moved = motion == Motion::Moved;
    if motion == Motion::Finished {
        Err(Stop::Ended)
    } else {
        Ok(())
    }
}

#[cfg(test)]
#[path = "effect_parts_tests.rs"]
mod tests;
