//! The marching icons (kinds 0x10 circle and 0xf square, `EEE2DMarchingIcons`) whole in Rust on `EEE2DRust` (R4.4,
//! twenty-first round), the class deleted: icons circling a unit while an area effect of a kind is on it, shown to
//! the unit's owner while its type is selected or ghost units are placed, each drawn on the ground where the
//! owner's area effect of that kind does not already cover the spot. The offsets are `effect_state.rs`'s layouts;
//! the C++ host answers the unit, its area effects, the selection and the ground.
//!
//! The original's `mAreaEffectIconCount` (the matching area effect template's id, taken by the constructor and
//! `RepairPointers`) was never read: it is gone with the walk that set it. `mL98` was always 0 (its `PrepareQueue`
//! call was empty).

use crate::gestate::{BlendFactor, ZBufferMode};
use ee_base::fs::{FileIo, Result};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation};
use ee_sim::world::effect_store::IconFrame;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_2d::Effect2DHost;
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts};
use crate::gfx::effect_state::{
    marching_offsets_into, square_radius, EffectOf, OpResult, Stop, EE_GFX_EFFECT_KIND_SQUARE_ICONS,
};
use crate::gfx::lighting::EeGfxLighting;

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
    /// `mLocation`: the unit's position for the draw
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
    /// it has a player, and the player's id
    pub has_player: bool,
    pub player: u32,
    /// its complex unit's location's x and y
    pub x: f32,
    pub y: f32,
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
fn icon_shown<H: Effect2DHost>(area_type: i32, offset: Ge3DPoint, h: &mut H) -> bool {
    let u = h.icon_unit();
    if !u.has_unit || !u.has_player {
        return false;
    }
    let radius = if u.land_building { u.tile_size as f32 * 0.5 } else { 0.0 };
    let at = Ge2DPoint { x: offset.x + (radius + u.x), y: offset.y + (radius + u.y) };
    area_type == 0 || !h.area_effect(area_type, at, u.player)
}

/// `LayOutIcons` (0xe42db): the shown offsets at the current angle, the angle advanced by the tick (kept within a
/// turn either way), the effect on the unit.
fn lay_out<H: Effect2DHost>(r: &mut EffectOf<'_, EeGfxEffectMarching>, g: &EeGfxGraphicFacts, h: &mut H) {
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
    h.move_to_point(r.base, p);
}

/// The marching icons' virtuals.
pub fn marching<H: Effect2DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, EeGfxEffectMarching>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> OpResult {
    match op {
        // 0xe3b1d on the unit: the icon count, the spin (degrees per second) and the area effect type from the
        // graphic effect, hidden; the radius: the circle's param 1, the square's half diagonal
        EeGfxEffect3DOp::Create(_) => {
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
                    if kind == EE_GFX_EFFECT_KIND_SQUARE_ICONS { square_radius(g.param1) } else { g.param1 };
            }
            Ok(())
        }
        // 0xe3df8: the graphic's media
        EeGfxEffect3DOp::SetUp => Ok(h.object_media()?),
        // 0xe3c32: the unit's position and the offsets for the draw, render queue 4, while visible; 10 while hidden
        EeGfxEffect3DOp::Queue => {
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
            h.queue(4);
            Ok(())
        }
        // 0xe3e92: an opaque fog-lit icon on the ground at each shown offset on a map tile
        EeGfxEffect3DOp::DrawPass6 => draw(r, g, h, x),
        // 0xe41ef: the simulation settles death and pending effects
        // before asking us to hide a retiring icon or lay out a survivor.
        EeGfxEffect3DOp::Step => {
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
        _ => Ok(()),
    }
}

/// The icons' pass 6 (0xe3e92): one model an icon.
fn draw<H: Effect2DHost>(
    r: &mut EffectOf<'_, EeGfxEffectMarching>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> OpResult {
    let model = h.model();
    let mut scale = g.size;
    x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
    let fog = x.get_fog();
    if scale <= 0.0 {
        scale = 1.0;
    }
    x.set_zbuffer(ZBufferMode::TestOnly);
    x.set_blending(BlendFactor::One, BlendFactor::Zero);
    x.lighting(EeGfxLighting::White);
    let texture = h.object_texture(0);
    x.model_texture(model, texture);
    let (location, shown) = (r.own.location, lists(r).shown.clone());
    let mut t = GeTransformation::IDENTITY;
    for offset in shown {
        t.set_orientation(RotationOrder::Ypr, x.camera_yaw() * 0.5, 0.0, 0.0);
        let at = Ge3DPoint { x: location.x + offset.x, y: location.y + offset.y, z: location.z + offset.z };
        let ground = h.ground_point(at);
        if ground.has {
            let mut p = ground.point;
            p.z += HEIGHT_OFFSET;
            let value = x.fog_factor(&p, fog);
            x.set_ambient(crate::gfx::effects::EeGfxColor { red: value, green: value, blue: value });
            t.m[0][3] = p.x;
            t.m[1][3] = p.y;
            t.m[2][3] = p.z;
            x.model_transform(model, &t);
            x.model_scale(model, scale);
            x.model_draw(model, 1.0);
        }
    }
    x.set_fog(fog);
    Ok(())
}

/// `Load` (`load`) or `Save` of the icons after `EEEffect2D`'s (the C++ returns a failed base save itself; a load
/// ignores the base's): the media (a load), the angle, speed, icon count and area effect type.
pub fn marching_file<H: Effect2DHost, F: FileIo>(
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
        h.object_media()?;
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

#[cfg(test)]
#[path = "effect_icons_tests.rs"]
mod tests;
