//! The marching icons, on a circle or a square: icons circling a unit while an area effect of a kind is on it, shown to
//! the unit's owner while its type is selected or ghost units are placed, each drawn on the ground where the owner's
//! area effect of that kind does not already cover the spot. The host answers the unit, its area effects, the selection
//! and the ground.

use crate::gestate::BlendFactor;
use crate::gfx::effect_draw::{EffectPictures, EffectQueue, Look};
use crate::gfx::effect_host::{EffectHost, PlaceHost};
use crate::renderer::scene_state::ShadingSource;
use ee_base::fs::{FileIo, Result};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation};
use ee_base::math::um;
use ee_sim::ids::PlayerId;
use ee_sim::world::effect_store::IconFrame;
use ee_sim::world::graphic_effects::GraphicKind;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart};
use crate::gfx::effect_state::{EffectOf, OpResult, Stop};

/// The degrees-to-radians factor's first half (0x43fe2c, loaded from memory: `1 / 180`).
const DEGREES_TO_PI: f32 = 1.0 / 180.0;
/// How high above the ground the icons are drawn (`GetHeightOffset`).
const HEIGHT_OFFSET: f32 = 0.05;
/// The most icons a layout makes (the C++'s stack buffer).
const MAX_ICONS: usize = 64;

/// The icons' offsets and the frame's copy (owned by the record).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeGfxMarchingLists {
    /// The angle shown: begins at the saved one and advances only while shown.
    pub(super) angle: f32,
    /// `mOffsets`: the shown icons' offsets from the unit (`LayOutIcons`)
    pub offsets: Vec<Ge3DPoint>,
    /// `mShown`: the queue's copy, drawn
    pub shown: Vec<Ge3DPoint>,
}

/// The marching icons' state.
#[derive(Clone, Debug, PartialEq)]
pub struct EeGfxEffectMarching {
    /// the offsets (made on first use; owned by the record)
    pub lists: Option<Box<EeGfxMarchingLists>>,
    /// `mAreaEffectType` (saved)
    pub area_type: i32,
    /// `location`: the unit's position for the draw
    pub location: Ge3DPoint,
    /// `mAngularOffset`, `mRotationSpeed` (radians per second) (saved)
    pub angle: f32,
    pub speed: f32,
    /// `mIconCount` (saved)
    pub count: u32,
    /// `mVisible`
    pub visible: bool,
}

impl Default for EeGfxEffectMarching {
    fn default() -> EeGfxEffectMarching {
        EeGfxEffectMarching {
            lists: None,
            area_type: 0,
            location: Ge3DPoint::default(),
            angle: 0.0,
            speed: 0.0,
            count: 0,
            visible: false,
        }
    }
}

/// What `IsIconShown` reads of the effect's unit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxIconUnit {
    /// the effect has a unit
    pub has_unit: bool,
    /// its class is a land building, and its tile size
    pub land_building: bool,
    pub tile_size: i32,
    pub player: Option<PlayerId>,
    /// its complex unit's location's x and y
    pub x: f32,
    pub y: f32,
}

/// What the marching icons ask.
pub trait MarchingIconsHost: EffectHost + PlaceHost {
    fn icon_unit(&mut self) -> EeGfxIconUnit;
    /// whether `at` is under an area effect of `area_type` of `player` (the unit's own left out)
    fn area_effect(&mut self, area_type: i32, at: Ge2DPoint, player: PlayerId) -> bool;
}

/// The record's lists.
fn lists<'a>(r: &'a mut EffectOf<'_, EeGfxEffectMarching>) -> &'a mut EeGfxMarchingLists {
    let EffectOf { base, own } = r;
    let angle = own.angle;
    own.lists.get_or_insert_with(|| {
        base.show_at(base.position);
        Box::new(EeGfxMarchingLists { angle, ..Default::default() })
    })
}

/// A transformation's translation.
fn translation(t: &GeTransformation) -> Ge3DPoint {
    Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] }
}

/// `IsIconShown` (0xe3cdf): the unit has an owner, and the spot is not already under the owner's area effect of the
/// icons' type (always, with no type).
fn icon_shown<H: MarchingIconsHost>(area_type: i32, offset: Ge3DPoint, h: &mut H) -> bool {
    let u = h.icon_unit();
    let Some(player) = u.player.filter(|_| u.has_unit) else { return false };
    let radius = if u.land_building { u.tile_size as f32 * 0.5 } else { 0.0 };
    let at = Ge2DPoint { x: offset.x + (radius + u.x), y: offset.y + (radius + u.y) };
    area_type == 0 || !h.area_effect(area_type, at, player)
}

/// `LayOutIcons` (0xe42db): the shown offsets at the current angle, the angle advanced by the tick (kept within a
/// turn either way), the effect on the unit.
fn lay_out<H: MarchingIconsHost>(r: &mut EffectOf<'_, EeGfxEffectMarching>, g: &EeGfxGraphicFacts, h: &mut H) {
    let (kind, count, area_type) = (r.base.kind, r.own.count, r.own.area_type);
    let layout = lists(r);
    layout.offsets.clear();
    let angle = layout.angle;
    let count = count as i32;
    if count > 0 {
        let mut candidates = [Ge3DPoint::default(); MAX_ICONS];
        let radius = r.base.bounding_radius;
        let made = marching_offsets_into(kind, count, angle, radius, g.param1, &mut candidates);
        for p in &candidates[..made] {
            if icon_shown(area_type, *p, h) {
                lists(r).offsets.push(*p);
            }
        }
    }
    {
        let speed = r.own.speed;
        let m = lists(r);
        m.angle += speed * (g.tick_time * 0.001);
        if m.angle > 6.283_185_5 {
            m.angle -= 6.283_185_5;
        } else if m.angle < -6.283_185_5 {
            m.angle += 6.283_185_5;
        }
    }
    let p = translation(&h.unit_location());
    r.base.show_at(p);
    h.move_to(r.base, p);
}

/// The marching icons' virtuals.
pub fn marching<H: MarchingIconsHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectMarching>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        // 0xe3b1d on the unit: the icon count, the spin (degrees per second) and the area effect type from the
        // graphic effect, hidden; the radius: the circle's param 1, the square's half diagonal
        EffectOp::Start(EffectStart::OnUnit(_)) => {
            {
                let kind = r.base.kind;
                let m = &mut *r.own;
                m.count = g.int_param1 as u32;
                m.lists = None;
                r.base.shown = None;
                m.angle = 0.0;
                m.speed = g.int_param2 as f32 * DEGREES_TO_PI * std::f32::consts::PI;
                m.area_type = g.int_param3;
                m.visible = false;
                r.base.bounding_radius =
                    if kind == GraphicKind::SQUARE_ICONS { square_radius(g.param1) } else { g.param1 };
            }
            Ok(())
        }
        // 0xe3df8: the graphic's media
        EffectOp::SetUp => Ok(h.load_media()?),
        // 0xe3c32: the unit's position and the offsets for the draw, the water's queue, while visible; 10 while hidden
        EffectOp::Queue => {
            let seen = h.base_queue(r.base);
            if let Some(layout) = &mut r.own.lists {
                layout.shown.clear();
            }
            seen?;
            if !r.own.visible {
                return Err(Stop::Unseen);
            }
            r.own.location = translation(&h.unit_location());
            let l = lists(r);
            l.shown.clone_from(&l.offsets);
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        // 0xe41ef: the simulation settles death and pending effects
        // before asking us to hide a retiring icon or lay out a survivor.
        EffectOp::Step => {
            if g.icon == IconFrame::Retire {
                r.own.visible = false;
                return Err(Stop::Ended);
            }
            if g.icon == IconFrame::Visible {
                lay_out(r, g, h);
                r.own.visible = true;
            } else {
                r.own.visible = false;
            }
            Ok(())
        }
        EffectOp::Start(_) | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

/// The icons' draw (0xe3e92): one model an icon.
pub(crate) fn draw(g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList) {
    let model = pictures.plane();
    let mut scale = g.size;
    if scale <= 0.0 {
        scale = 1.0;
    }
    let blending = (BlendFactor::One, BlendFactor::Zero);
    x.look(Look { blending, shading: ShadingSource::Vertex, ..Look::ADDED }, g);
    let texture = pictures.texture(0);
    x.model_texture(model, texture);
    let mut t = GeTransformation::IDENTITY;
    for ground in pictures.grounds() {
        t.set_orientation(RotationOrder::Ypr, x.camera_yaw() * 0.5, 0.0, 0.0);
        if ground.has {
            let mut p = ground.point;
            p.z += HEIGHT_OFFSET;
            let value = x.fog_factor(&p);
            x.light(value);
            t.place(&p);
            x.model_transform(model, &t);
            x.model_scale(model, scale);
            x.model_draw(model, 1.0);
        }
    }
}

/// `Load` (`load`) or `Save` of the icons after `EEEffect2D`'s (the caller returns a failed base save itself; a load
/// ignores the base's): the media (a load), the angle, speed, icon count and area effect type.
pub fn marching_file<H: MarchingIconsHost, F: FileIo>(
    load: bool,
    r: &mut EffectOf<'_, EeGfxEffectMarching>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    let m = &mut *r.own;
    if load {
        // 0xe3e0f: no type until it reads one
        m.lists = None;
        r.base.shown = None;
        m.visible = false;
        m.area_type = 0;
        h.load_media()?;
        m.angle = f.read_f32()?;
        m.speed = f.read_f32()?;
        m.count = f.read_u32()?;
        m.area_type = f.read_u32()? as i32;
        Ok(())
    } else {
        // 0xe4182
        f.write_f32(m.angle)?;
        f.write_f32(m.speed)?;
        f.write_u32(m.count)?;
        f.write_u32(m.area_type as u32)
    }
}

/// `ComputeOffsets`' candidates in order (the caller keeps those `IsIconShown` takes): `count` icons spaced evenly from
/// `angle`, on the circle of `radius` (the effect's bounding radius) or the square of half side `half_side` (the
/// graphic effect's param 1).
pub fn marching_offsets(kind: GraphicKind, count: i32, angle: f32, radius: f32, half_side: f32) -> Vec<Ge3DPoint> {
    let mut out = vec![Ge3DPoint::default(); count.max(0) as usize];
    let n = marching_offsets_into(kind, count, angle, radius, half_side, &mut out);
    out.truncate(n);
    out
}

/// `marching_offsets` into `out` (no allocation: the tick makes none the original did not); the count written.
pub fn marching_offsets_into(
    kind: GraphicKind,
    count: i32,
    angle: f32,
    radius: f32,
    half_side: f32,
    out: &mut [Ge3DPoint],
) -> usize {
    if count <= 0 {
        return 0;
    }
    let step = 6.2831855 / count as f32;
    let mut n = 0;
    for i in 0..count {
        if n == out.len() {
            break;
        }
        let a = angle + i as f32 * step;
        out[n] = if kind == GraphicKind::SQUARE_ICONS { square_icon(a, half_side) } else { circle_icon(a, radius) };
        n += 1;
    }
    n
}

/// `EEE2DCircularMarchingIcons::AddIcon`'s point (the exe's pi/2, not `UMSin`'s).
fn circle_icon(angle: f32, radius: f32) -> Ge3DPoint {
    Ge3DPoint { x: um::um_cos(angle) * radius, y: um::um_cos(1.5707964 - angle) * radius, z: 0.0 }
}

/// `EEE2DSquareMarchingIcons::AddIcon`'s point: the angle mapped onto the square's perimeter, one side per quarter.
pub(super) fn square_icon(angle: f32, radius: f32) -> Ge3DPoint {
    let mut angle = angle;
    let sign: i32 = if angle >= 0.0 { 1 } else { -1 };
    while sign as f32 * angle > 6.2831855 {
        angle -= sign as f32 * 6.2831855;
    }
    let mut fraction = angle.abs() * 0.15915494;
    let mut p = Ge3DPoint::default();
    if fraction > 0.875 || fraction <= 0.125 {
        p.x = radius;
        fraction += 0.125;
        if fraction > 1.0 {
            fraction -= 1.0;
        }
        p.y = (fraction * 4.0 - 0.5) * radius * 2.0;
    } else if fraction <= 0.375 {
        p.y = radius;
        p.x = -(((fraction - 0.125) * 4.0 - 0.5) * radius * 2.0);
    } else if fraction <= 0.625 {
        p.x = -radius;
        p.y = -(((fraction - 0.375) * 4.0 - 0.5) * radius * 2.0);
    } else {
        p.y = -radius;
        p.x = ((fraction - 0.625) * 4.0 - 0.5) * radius * 2.0;
    }
    p
}

/// The square's bounding radius: its half diagonal (`sqrt` through `double`).
pub fn square_radius(half_side: f32) -> f32 {
    um::sqrt(half_side * half_side + half_side * half_side)
}

#[cfg(test)]
#[path = "effect_icons_tests.rs"]
mod tests;
