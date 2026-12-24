//! The damage vent (kind 0x35) whole in Rust (`EEE3DDamageVent`, deleted): jets of smoke or fire from a damaged
//! unit's vent tag points (kind 5, aimed at the same index of kind 0x38), more of them the lower its hit points.
//! - Every 2 s the number of jets is matched to the damage below param 2 (one per vent at most; a new jet on a free
//!   vent from a random one, its speed random in param 3..4).
//! - Each step the jets grow or shrink towards the damage scale times their speed (by param 5 a second), animate
//!   through the graphic's animation 0, follow the unit (re-aimed each step under flag 1) and, with a linked effect 1,
//!   place it near their vent every param 6..7 ms (spread by param 8). 7 once the unit is dead, healed or gone.
//! - The water's queue with the jets' draw copies; drawn as each jet's model scaled by its length at its frame,
//!   additive under flag 2 (fog factor read at the effect, which turns the fog off) else alpha blended, white lit; the
//!   fog restored.
//! - Load: the base's result ignored, the media's; Save: the base's.
//!
//! The jets are a list the record owns (`vent.parts`, made on first use, freed with the record). The host answers the
//! tag points (`vent_count`, `vent_offsets`, `vent_points`) and places the sub-effects.

use crate::gfx::effect_draw::{EffectPictures, EffectQueue, Look, Shown};
use crate::gfx::effect_host::{EffectHost, FramesHost, PlaceHost, RandomHost};
use ee_base::fs::Result;
use ee_base::math::types::{Ge3DPoint, GeTransformation, GeVector};
use ee_base::math::um;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp};
use crate::gfx::effect_state::{identity, EffectOf, OpResult, Stop};
use crate::gfx::lighting::EeGfxLighting;

/// ms between two matches of the jets to the damage.
const COUNT_CHECK_TIME: f32 = 2000.0;

/// The jets' base orientation (x stays, y -> z, z -> -y).
const VENT_ROTATION: [[f32; 4]; 4] =
    [[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, -1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// One jet (`EEE3DDamageVentPart`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeGfxVentPart {
    /// the vent's tag point index
    pub tag: i32,
    /// the unit's location moved along the jet
    pub transformation: GeTransformation,
    pub speed: f32,
    /// the current length
    pub length: f32,
    pub frame: u32,
    /// ms left in the frame
    pub time: f32,
    /// ms to the next sub-effect
    pub next_sub: f32,
    /// the orientation from the vent towards its aim (`Aim`)
    pub orientation: GeTransformation,
    /// the queue's copies
    pub draw_length: f32,
    pub draw_frame: u32,
    pub draw_transformation: GeTransformation,
    pub draw_orientation: GeTransformation,
}

impl EeGfxVentPart {
    /// A new jet on `tag` (the implicit constructor's identities; the C++ left the draw copies unset).
    fn new(tag: i32, speed: f32) -> EeGfxVentPart {
        EeGfxVentPart {
            tag,
            transformation: identity(),
            speed,
            length: 0.0,
            frame: 0,
            time: 0.0,
            next_sub: 0.0,
            orientation: identity(),
            draw_length: 0.0,
            draw_frame: 0,
            draw_transformation: identity(),
            draw_orientation: identity(),
        }
    }
}

/// The jets (`mParts`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeGfxVentParts {
    pub list: Vec<EeGfxVentPart>,
}

/// The damage vent's state.
#[derive(Clone, Debug, PartialEq)]
pub struct EeGfxEffectVent {
    /// `mParts` (made on first use; owned by the record)
    pub parts: Option<Box<EeGfxVentParts>>,
    /// `mDrawCount`: the queue's jet count
    pub draw_count: u32,
    /// `mNextCountCheckTime`: ms to the next match of the jets to the damage
    pub next_count_time: f32,
}

impl Default for EeGfxEffectVent {
    fn default() -> EeGfxEffectVent {
        EeGfxEffectVent { parts: None, draw_count: 0, next_count_time: 0.0 }
    }
}

/// The damage vent's unit: its command is to die; its maximum hit points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxVentUnit {
    pub dead: bool,
    pub max_hit_points: f32,
}

/// A jet's places on the unit (the C++'s tag points at frame 0 around the unit's location scaled by its stats): its
/// vent, its aim, and the vent's offset from the model's centre turned by that location.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxVentPoints {
    pub from: Ge3DPoint,
    pub to: Ge3DPoint,
    pub translation: GeVector,
}

/// A graphic object's animation `index`: its start frame, frame time (ms), frame count and last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxFrames {
    pub start: u32,
    pub time: u32,
    pub count: u32,
    pub last: u32,
}

/// What the damage vent asks of its unit.
pub trait VentHost: EffectHost + RandomHost + PlaceHost + FramesHost {
    fn unit_position(&mut self) -> Ge3DPoint;
    fn place_linked(&mut self, point: &Ge3DPoint);
    fn vent_unit(&mut self) -> EeGfxVentUnit;
    fn vent_count(&mut self) -> u32;
    fn vent_offsets(&mut self, tag: i32) -> (Ge3DPoint, Ge3DPoint);
    fn vent_points(&mut self, tag: i32) -> EeGfxVentPoints;
    fn unit_class_scale(&mut self) -> f32;
}

/// The record's jets (made on first use).
pub(crate) fn parts<'a>(r: &'a mut EffectOf<'_, EeGfxEffectVent>) -> &'a mut Vec<EeGfxVentPart> {
    &mut r.own.parts.get_or_insert_with(Box::default).list
}

/// `Aim`: the jet's orientation from its vent's offset towards its aim's, turned to the jet axis.
fn aim<H: VentHost>(tag: i32, h: &mut H) -> GeTransformation {
    let (from, to) = h.vent_offsets(tag);
    let rotation = GeTransformation { m: VENT_ROTATION };
    let mut look = GeTransformation::default();
    look.make_look_at(from, to);
    look.compose(&rotation)
}

/// `Step` while the unit lives damaged: follows the unit, matches the jets to the damage every 2 s, moves them.
fn step<H: VentHost>(r: &mut EffectOf<'_, EeGfxEffectVent>, g: &EeGfxGraphicFacts, health: f32, h: &mut H) -> OpResult {
    let &EeGfxGraphicFacts {
        param2: health_limit,
        param5: growth_speed,
        param6: shortest_interval,
        param7: longest_interval,
        param8: spread,
        flag1: aims,
        ..
    } = g;
    let rng = h.effect_random();
    let position = h.unit_position();
    let mut t = identity();
    t.m[0][3] = position.x;
    t.m[1][3] = position.y;
    t.m[2][3] = position.z;
    t.set_orientation(ee_base::math::transform::RotationOrder::Ypr, 0.0, 0.0, 0.0);
    t.m[3] = [0.0, 0.0, 0.0, 1.0];
    r.base.transformation = t;
    h.move_to_transformation(r.base);
    let elapsed = g.tick_time;
    let due = {
        r.own.next_count_time -= elapsed;
        r.own.next_count_time <= 0.0
    };
    if due {
        let &EeGfxGraphicFacts { param3: least, param4: most, .. } = g;
        r.own.next_count_time = COUNT_CHECK_TIME;
        let count = h.vent_count();
        let have = parts(r).len() as u32;
        let mut wanted = um::floor((health_limit - health) * count as f32 / health_limit).wrapping_add(1) as u32;
        if wanted > count {
            wanted = count;
        }
        if have > wanted {
            let list = parts(r);
            for _ in 0..have - wanted {
                list.pop();
            }
        } else if have < wanted {
            let mut tag = rng.random_long(0, count.wrapping_sub(1) as i32);
            let list = parts(r);
            let mut other = 0;
            while other < list.len() {
                if tag != list[other].tag {
                    other += 1;
                } else {
                    tag += 1;
                    if tag == count as i32 {
                        tag = 0;
                    }
                    other = 0;
                }
            }
            let mut part = EeGfxVentPart::new(tag, rng.random_float(least, most));
            if !aims {
                part.orientation = aim(tag, h);
            }
            parts(r).push(part);
        }
    }
    let n = parts(r).len();
    if n == 0 {
        return Ok(());
    }
    let scale = (health_limit - health) / health_limit * (g.size - g.start_size) + g.start_size;
    for i in 0..n {
        let tag = {
            let p = &mut parts(r)[i];
            let target = scale * p.speed;
            if target > p.length {
                p.length += growth_speed * elapsed / 1000.0;
                if p.length > target {
                    p.length = target;
                }
            } else if target < p.length {
                p.length -= growth_speed * elapsed / 1000.0;
                if p.length < target {
                    p.length = target;
                }
            }
            p.time -= elapsed;
            p.tag
        };
        if parts(r)[i].time <= 0.0 {
            let frames = h.frames(0);
            let p = &mut parts(r)[i];
            p.frame = p.frame.wrapping_add(1);
            if p.frame >= frames.count {
                p.frame = 0;
            }
            p.time = frames.time as f32;
        }
        if aims {
            let orientation = aim(tag, h);
            let list = parts(r);
            list[i].orientation = orientation;
        }
        let location = h.unit_location();
        let points = h.vent_points(tag);
        let length = parts(r)[i].length;
        let mut direction =
            GeVector::new(points.to.x - points.from.x, points.to.y - points.from.y, points.to.z - points.from.z);
        direction.normalize();
        direction.x = direction.x * length;
        direction.y = direction.y * length;
        direction.z = direction.z * length;
        let mut moved = location;
        moved.m[0][3] += direction.x;
        moved.m[1][3] += direction.y;
        moved.m[2][3] += direction.z;
        moved.m[0][3] += points.translation.x;
        moved.m[1][3] += points.translation.y;
        moved.m[2][3] += points.translation.z;
        let list = parts(r);
        list[i].transformation = moved;
        if !g.has_linked1 {
            continue;
        }
        let place = {
            let p = &mut parts(r)[i];
            p.next_sub -= elapsed;
            if !(p.next_sub <= 0.0) {
                continue;
            }
            p.next_sub = rng.random_float(shortest_interval, longest_interval);
            let z = (0.5 - rng.random()) * spread + points.from.z;
            let y = (0.5 - rng.random()) * spread + points.from.y;
            let x = (0.5 - rng.random()) * spread + points.from.x;
            Ge3DPoint { x, y, z }
        };
        h.place_linked(&place);
    }
    Ok(())
}

/// The damage vent's virtuals.
pub fn damage_vent<H: VentHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectVent>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        EffectOp::SetUp => {
            let media = h.load_media();
            let radius = h.unit_class_scale() + g.size;
            r.base.bounding_radius = radius;
            Ok(media?)
        }
        EffectOp::Queue => {
            h.base_queue(r.base)?;
            let list = parts(r);
            for p in list.iter_mut() {
                p.draw_length = p.length;
                p.draw_frame = p.frame;
                p.draw_transformation = p.transformation;
                p.draw_orientation = p.orientation;
            }
            let n = list.len() as u32;
            r.own.draw_count = n;
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        EffectOp::Step => {
            let &EeGfxGraphicFacts { param2: health_limit, .. } = g;
            if !g.has_unit {
                return Err(Stop::Ended);
            }
            let unit = h.vent_unit();
            let mut health = g.unit_hit_points as f32;
            health /= unit.max_hit_points;
            if !unit.dead && health < health_limit {
                step(r, g, health, h)
            } else {
                Err(Stop::Ended)
            }
        }
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

/// Each jet: the model turned along it, as long as it is now.
pub(crate) fn draw(
    r: Shown<'_, EeGfxEffectVent>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    let model = pictures.model();
    let texture = pictures.texture(0);
    x.look(if g.flag2 { Look::ADDED } else { Look { lighting: EeGfxLighting::White, ..Look::BLENDED } }, g);
    if g.flag2 {
        let t = r.base.transformation;
        x.fog_factor(&t.position());
    }
    let jets = r.own.parts.iter().flat_map(|parts| &parts.list);
    for p in jets.take(r.own.draw_count as usize) {
        x.model_pre_transform(model, &p.draw_orientation);
        let mut scale = GeTransformation::default();
        scale.set_scale(p.draw_length, p.draw_length, p.draw_length);
        x.model_transform(model, &p.draw_transformation.compose(&scale));
        x.model_own_texture(model, texture.at(p.draw_frame));
        x.model_draw(model, 1.0);
    }
}

#[cfg(test)]
#[path = "effect_vent_tests.rs"]
mod tests;

/// `Load` or `Save`, which keep nothing of their own: the media's result on loading, else the base's.
pub(crate) fn vent_file<H: EffectHost>(load: bool, before: Result<()>, h: &mut H) -> Result<()> {
    if load {
        h.load_media()
    } else {
        before
    }
}
