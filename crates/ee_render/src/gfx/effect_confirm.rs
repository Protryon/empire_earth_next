//! The command confirmation (kind 0x41) whole in Rust (`EEE3DCommandConfirmation`, deleted: despite
//! its name an `EEEffect2D`): the ring under a commanded unit or at a commanded point.
//! - Made on a unit for one of its goal queues (state 2, no size), or at a point (moved there).
//! - Set up: the state is int param 1; the colour by the state (4 attack: yellow, red on an enemy's unit; 3 green;
//!   2 yellow; 1 red; 0 the unit's goal: red where it cannot stand on a seen tile, green for a forced move, else
//!   orange; without a goal yellow while unloading a transport, else pink); on a unit the sizes are its selection
//!   circle's (x 1.25: the start size a fraction of it); the graphic's media loaded (its result ignored).
//! - Each step it ages by the game speed (ms); a unit's ring (not state 0) follows the unit (a tree: an id-based spot
//!   on its tile on the ground; a unit without hit points: its model's top point); its animation 0 advances (looping
//!   with flag 1, else 7 at its end); 7 past the duration.
//! - Queued with the terrain (after `EEEffect::Queue`) with its age, frame and state; drawn as the ring at its place
//!   facing the camera (yaw - pi/4), swelling and fading on a half sine of its life, without fog, z tested less, alpha
//!   blended, white lit, in its colour, with the command texture for its state (state 3's animated); fog and z state
//!   restored.
//! - Not saved: Load, Save and RepairPointers return 0 (not even the base's).

use crate::gestate::CompareFunction;
use crate::gfx::effect_draw::EffectQueue;
use crate::gfx::effect_host::{EffectHost, FramesHost, PlaceHost};
use crate::gfx::effect_record::EffectBase;
use ee_base::fs::Result;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::math::um;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_draw::{EffectPictures, Look, Shown};
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart};
use crate::gfx::effect_state::{EffectOf, OpResult, Stop};
use crate::gfx::effects::EeGfxColor;
use crate::gfx::lighting::EeGfxLighting;

const GREEN: EeGfxColor = EeGfxColor { red: 0.37, green: 1.0, blue: 0.37 };
const ORANGE: EeGfxColor = EeGfxColor { red: 0.94, green: 0.61, blue: 0.26 };
const RED: EeGfxColor = EeGfxColor { red: 1.0, green: 0.15, blue: 0.15 };
const YELLOW: EeGfxColor = EeGfxColor { red: 1.0, green: 1.0, blue: 0.1 };
const PINK: EeGfxColor = EeGfxColor { red: 1.0, green: 0.5, blue: 1.0 };
/// `GEColor()`
const WHITE: EeGfxColor = EeGfxColor { red: 1.0, green: 1.0, blue: 1.0 };

/// Which command a confirmation answers: its row's first whole number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Confirms {
    /// a move: coloured by the goal that it left with the unit
    Move,
    Attack,
    #[default]
    GatherOrOther,
    /// a click on the ground
    Click,
    /// a click on a unit
    ClickUnit,
}

impl Confirms {
    /// The command of a row's number; none for a number that the game does not know. Such a ring is white and as large as
    /// its row says.
    fn of(number: i32) -> Option<Self> {
        Some(match number {
            0 => Self::Move,
            1 => Self::Attack,
            2 => Self::GatherOrOther,
            3 => Self::Click,
            4 => Self::ClickUnit,
            _ => return None,
        })
    }
}

/// The pictures that the confirmations are drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandPicture {
    Unit,
    Path,
    Click,
}

/// The command confirmation's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeGfxEffectConfirm {
    /// `color`
    pub color: EeGfxColor,
    /// the command it answers, and the queue's copy
    pub confirms: Option<Confirms>,
    pub draw_confirms: Option<Confirms>,
    /// `mAge` (ms) and the queue's copy
    pub age: f32,
    pub draw_age: f32,
    pub start_size: f32,
    pub end_size: f32,
    /// `time`: ms into the frame
    pub time: f32,
    pub frame: u32,
    pub draw_frame: u32,
    /// `mGoalIndex`: the unit's goal queue
    pub goal_index: u32,
}

impl Default for EeGfxEffectConfirm {
    fn default() -> Self {
        EeGfxEffectConfirm {
            color: WHITE,
            confirms: Some(Confirms::default()),
            draw_confirms: None,
            age: 0.0,
            draw_age: 0.0,
            start_size: 0.0,
            end_size: 0.0,
            time: 0.0,
            frame: 0,
            draw_frame: 0,
            goal_index: 0,
        }
    }
}

/// The goal that a confirmed move left with its unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EeGfxConfirmGoal {
    /// no unit or no complex unit
    #[default]
    NoUnit,
    /// a location goal on a tile the unit cannot stand on and its player sees
    Blocked,
    /// a forced move
    Forced,
    /// another location goal
    Move,
    /// no location goal, unloading a transport
    Unloading,
    /// no location goal
    Other,
}

/// Where the unit stands for the confirmation: its position; a tree's id, class tile size and tile; else whether it
/// has no hit points, a complex unit and a model (`dead_top`) and then the model's top point and the scale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxConfirmUnit {
    pub position: Ge3DPoint,
    pub tree: bool,
    pub id: i32,
    pub tile_size: i32,
    pub tile_x: i32,
    pub tile_y: i32,
    pub dead_top: bool,
    pub top: Ge3DPoint,
    pub scale: f32,
}

/// What the command confirmation asks of the order it confirms.
pub trait ConfirmHost: EffectHost + PlaceHost + FramesHost {
    fn own_media(&mut self) -> Result<()>;
    fn selection_size(&mut self) -> f32;
    fn confirm_enemy(&mut self) -> bool;
    fn confirm_goal(&mut self, goal_index: u32, tile: [i32; 2]) -> EeGfxConfirmGoal;
    fn confirm_unit(&mut self) -> EeGfxConfirmUnit;
    fn terrain_z(&mut self, x: f32, y: f32) -> f32;
    fn effect_queue(&mut self, r: &mut EffectBase) -> OpResult;
}

/// The sizes of a ring on a unit: its selection circle's.
fn unit_sizes<H: ConfirmHost>(c: &mut EeGfxEffectConfirm, h: &mut H) {
    let selection = h.selection_size();
    c.start_size = selection * 1.25 * c.start_size;
    c.end_size = selection * 1.25;
}

/// `SetUp`.
fn set_up<H: ConfirmHost>(r: &mut EffectOf<'_, EeGfxEffectConfirm>, g: &EeGfxGraphicFacts, h: &mut H) -> OpResult {
    let c = &mut *r.own;
    c.start_size = g.start_size;
    let height = g.size;
    let confirms = Confirms::of(g.int_param1);
    c.end_size = g.size;
    let _ = h.own_media();
    let c = &mut *r.own;
    c.confirms = confirms;
    r.base.bounding_radius = height;
    match confirms {
        Some(Confirms::ClickUnit) => {
            r.own.color = YELLOW;
            if g.has_unit {
                unit_sizes(r.own, h);
                if h.confirm_enemy() {
                    r.own.color = RED;
                }
            }
        }
        Some(fixed @ (Confirms::Attack | Confirms::GatherOrOther | Confirms::Click)) => {
            r.own.color = match fixed {
                Confirms::Attack => RED,
                Confirms::Click => GREEN,
                _ => YELLOW,
            };
            if g.has_unit {
                unit_sizes(r.own, h);
            }
        }
        Some(Confirms::Move) => {
            let (index, position) = (r.own.goal_index, r.base.position);
            let goal = h.confirm_goal(index, [um::floor(position.x), um::floor(position.y)]);
            if goal != EeGfxConfirmGoal::NoUnit && index == 0 {
                unit_sizes(r.own, h);
            }
            r.own.color = match goal {
                EeGfxConfirmGoal::Blocked => RED,
                EeGfxConfirmGoal::Forced => GREEN,
                EeGfxConfirmGoal::Move => ORANGE,
                EeGfxConfirmGoal::Unloading => YELLOW,
                EeGfxConfirmGoal::NoUnit | EeGfxConfirmGoal::Other => PINK,
            };
        }
        None => {}
    }
    let start = h.frames(0).start;
    let c = &mut *r.own;
    c.time = 0.0;
    c.frame = start;
    c.draw_frame = 0;
    Ok(())
}

/// `Step`.
fn step<H: ConfirmHost>(r: &mut EffectOf<'_, EeGfxEffectConfirm>, g: &EeGfxGraphicFacts, h: &mut H) -> OpResult {
    let frames = h.frames(0);
    let current = r.own.frame;
    let mut frame = current;
    let age = {
        r.own.age += g.speed * 1000.0;
        r.own.age
    };
    let mut time = g.tick_time + r.own.time;
    if !(age <= g.duration as f32) {
        return Err(Stop::Ended);
    }
    if r.own.confirms != Some(Confirms::Move) && g.has_unit {
        let u = h.confirm_unit();
        let mut at = u.position;
        if u.tree {
            let (id, size) = (u.id, u.tile_size);
            at.x = (id % 3 - 1).wrapping_mul(size) as f32 * 0.125 + size as f32 * 0.5 + u.tile_x as f32;
            at.y = (id / 3 % 3 - 1).wrapping_mul(size) as f32 * 0.125 + size as f32 * 0.5 + u.tile_y as f32;
            at.z = h.terrain_z(at.x, at.y);
        } else if u.dead_top {
            let offset = Ge3DPoint { x: u.top.x * u.scale, y: u.top.y * u.scale, z: u.top.z };
            at = h.unit_location().apply_point(offset);
        }
        r.base.position = at;
        h.move_to_position(r.base);
    }
    if time >= frames.time as f32 {
        let n = um::lrintf(time / frames.time as f32);
        time -= (n as u32).wrapping_mul(frames.time) as f32;
        frame = (n as u32).wrapping_add(current);
        if frame > frames.last {
            if g.flag1 {
                frame = frames.start;
            } else {
                return Err(Stop::Ended);
            }
        }
    }
    let c = &mut *r.own;
    c.frame = frame;
    c.time = time;
    Ok(())
}

/// The ring, facing the camera, in its command's picture.
pub(crate) fn draw(
    r: Shown<'_, EeGfxEffectConfirm>,
    g: &EeGfxGraphicFacts,
    pictures: &dyn EffectPictures,
    x: &mut DrawList,
) {
    let model = pictures.plane();
    let (c, position) = (*r.own, r.base.position);
    // clamped as the original (a NaN stays NaN, as f32::clamp keeps it)
    let value = um::um_cos(1.5707964 - c.draw_age / g.duration as f32 * 3.1415927).clamp(0.0, 1.0);
    let size = (c.end_size - c.start_size) * value + c.start_size;
    if !(size > 0.0) {
        return;
    }
    x.set_fog(false);
    x.look(Look { lighting: EeGfxLighting::White, ..Look::BLENDED }, g);
    x.set_zcompare(CompareFunction::Less);
    let mut t = GeTransformation::default();
    t.place(&position);
    t.set_orientation(RotationOrder::Ypr, x.camera_yaw() - 0.7853982, 0.0, 0.0);
    t.m[3] = [0.0, 0.0, 0.0, 1.0];
    x.model_color(model, c.color);
    x.model_transform(model, &t);
    x.model_scale(model, size);
    x.model_opacity(model, value);
    let picture = match c.draw_confirms {
        Some(Confirms::Move) => CommandPicture::Path,
        Some(Confirms::Click) => CommandPicture::Click,
        _ => CommandPicture::Unit,
    };
    let texture = pictures.command_texture(x, picture);
    if picture == CommandPicture::Click {
        x.model_texture_at(model, texture, c.draw_frame);
    } else {
        x.model_texture(model, texture);
    }
    x.model_draw(model, 1.0);
}

/// The command confirmation's operations.
pub fn confirm<H: ConfirmHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectConfirm>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        EffectOp::Start(EffectStart::OnUnit(_)) | EffectOp::Start(EffectStart::At(_)) => {
            if let EffectOp::Start(EffectStart::At(at)) = op {
                r.base.position = at;
                h.move_to_position(r.base);
            }
            let c = &mut *r.own;
            c.age = 0.0;
            c.confirms = Some(Confirms::default());
            c.start_size = 0.0;
            c.end_size = 0.0;
            c.color = WHITE;
            Ok(())
        }
        EffectOp::SetUp => set_up(r, g, h),
        EffectOp::Queue => {
            h.effect_queue(r.base)?;
            let c = &mut *r.own;
            c.draw_age = c.age;
            c.draw_frame = c.frame;
            c.draw_confirms = c.confirms;
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        EffectOp::Step => step(r, g, h),
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

#[cfg(test)]
#[path = "effect_confirm_tests.rs"]
mod tests;
