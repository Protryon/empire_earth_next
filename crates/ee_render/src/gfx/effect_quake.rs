//! The earthquake's crack (kind 0x1a) whole in Rust on `EEE3DRust` (`EEE3DEarthquake`, 0xec6e4..0xed606, deleted): a
//! strip model from one ground point towards another (`quake.rs`'s triangles and texture rows), its front growing at
//! the speed that covers the length in the effect's duration, held 15 s, then closing. The queue makes, fills and
//! reshapes the model through its draw list (`create_model`, `store_mesh`, `set_vertex_point`); the record keeps its
//! handle (`quake.model`, released with the effect). The constructor's two points arrive in the record's
//! `shot.path.start` and `shot.location` (`EEE3DRust`'s two-point constructor).
//!
//! Growth and timers are saved, so the effect step checks for space even when the crack is off screen.

use crate::gfx::effect_draw::{EffectQueue, Look, Shown};
use crate::gfx::effect_host::{EffectHost, MeshHost};
use ee_base::fs::{Error, FileIo, Result};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DPoint, GeTransformation, GeVector};
use ee_base::math::um;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart};
use crate::gfx::effect_state::{EffectOf, OpResult, Stop};
use crate::gfx::effects::EeGfxTexCoord;
use crate::gfx::lighting::EeGfxLighting;
use crate::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex, EE_GFX_MESH_COORD, EE_GFX_MESH_POINT};
use crate::gfx::quake::{build_rows, hold_time, rows, segment_polygons, EE_GFX_QUAKE_ROW_U};
use crate::gfx::raster::EeGfxModel;
use crate::renderer::built_models::ModelCounts;

/// `kHeightEpsilon` (EECPAttackSubGroup.cpp): the reshaped rows' lift over the ground.
const HEIGHT_EPSILON: f32 = 0.01;

/// The crack's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeGfxEffectQuake {
    /// `model` ("earthquake model"), referenced; none until the crack is first queued
    pub model: EeGfxModel,
    /// `mDistance`: the front's distance from the start (saved)
    pub distance: f32,
    /// `speed`: the length over the duration
    pub speed: f32,
    /// `mLength` (saved)
    pub length: f32,
    /// `mSegmentCount`: the length rounded up (saved)
    pub segment_count: u32,
    /// `hold_time` (saved; 15000 once fully grown)
    pub hold_time: f32,
    /// `mGrowing`, `mClosing` (saved)
    pub growing: bool,
    pub closing: bool,
}

impl Default for EeGfxEffectQuake {
    fn default() -> EeGfxEffectQuake {
        EeGfxEffectQuake {
            model: EeGfxModel::NULL,
            distance: 0.0,
            speed: 0.0,
            length: 0.0,
            segment_count: 0,
            hold_time: 0.0,
            growing: false,
            closing: false,
        }
    }
}

/// What the earthquake's crack asks of the ground.
pub trait QuakeHost: EffectHost + MeshHost {
    fn ground_point(&mut self, point: &Ge3DPoint) -> Ge3DPoint;
    fn space_tile(&mut self, x: u32, y: u32) -> bool;
}

/// `UMCeil`: round to nearest, then up when below.
fn ceil(value: f32) -> i32 {
    let r = um::lrintf(value);
    if (r as f32) < value {
        r.wrapping_add(1)
    } else {
        r
    }
}

/// `BuildModel` (0x4ec8bc): five ground-hugging vertices across per row, eight triangles a segment, the first row on
/// the ground and the others at the origin until the queue moves them; textured with the graphic's first texture.
fn build<H: QuakeHost>(r: &mut EffectOf<'_, EeGfxEffectQuake>, h: &mut H, x: &mut DrawList) {
    let (t, segments) = (r.base.transformation, r.own.segment_count);
    let vertices = segments.wrapping_add(1).wrapping_mul(5);
    let polygons = segments.wrapping_mul(8);
    let model = x.create_model(ModelCounts { polygons, vertices }, "earthquake model", 1);
    r.own.model = model;
    x.model_reference(model);
    x.material_ranges(model, polygons, vertices);
    let mut v = vec![EeGfxMeshVertex::default(); vertices as usize];
    let mut tr = vec![EeGfxMeshTriangle::default(); polygons as usize];
    let mut point = Ge3DPoint::default();
    for (i, vertex) in v.iter_mut().take(5).enumerate() {
        point.x = i as f32 - 2.0;
        let ground = h.ground_point(&t.apply_point(point));
        point.z = ground.z;
        vertex.set = EE_GFX_MESH_POINT | EE_GFX_MESH_COORD;
        vertex.point = point;
        vertex.coord = EeGfxTexCoord { u: EE_GFX_QUAKE_ROW_U[i], v: 0.0 };
    }
    for vertex in v.iter_mut().skip(5) {
        vertex.set |= EE_GFX_MESH_POINT;
        vertex.point = Ge3DPoint::default();
    }
    let mut rows = vec![0.0f32; segments as usize];
    build_rows(&mut rows);
    for s in 0..segments {
        let p = segment_polygons(s);
        for k in 0..8 {
            tr[(s * 8 + k) as usize] =
                EeGfxMeshTriangle { set: 1, v: [p[k as usize * 3], p[k as usize * 3 + 1], p[k as usize * 3 + 2]] };
        }
        for (i, u) in EE_GFX_QUAKE_ROW_U.iter().enumerate() {
            let vertex = &mut v[(s * 5 + 5) as usize + i];
            vertex.set |= EE_GFX_MESH_COORD;
            vertex.coord = EeGfxTexCoord { u: *u, v: rows[s as usize] };
        }
    }
    x.store_mesh(model, &v, &tr);
    x.model_normals(model);
    x.model_bounds(model);
    x.model_transform(model, &t);
    let texture = h.texture_at(0);
    x.model_texture(model, texture);
    x.keep_look(model);
}

/// Sample the middle vertex of each distinct row. Ground projection only
/// changes z, so the transformed x/y are already the tile coordinates.
fn reaches_space(q: &EeGfxEffectQuake, t: &GeTransformation, h: &mut impl QuakeHost) -> bool {
    for row in rows(q.distance, q.segment_count as usize) {
        let point = t.apply_point(Ge3DPoint { x: 0.0, y: row.y, z: 0.0 });
        if h.space_tile(um::floor_unsigned(point.x), um::floor_unsigned(point.y)) {
            return true;
        }
        if row.y == q.distance {
            break;
        }
    }
    false
}

/// The crack's virtuals.
pub fn quake<H: QuakeHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectQuake>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> OpResult {
    match op {
        // 0x4ec727: from the start towards the end, one segment per unit of length, at the duration's speed
        EffectOp::Start(EffectStart::Between { from, to }) => {
            let mut direction = GeVector { x: to.x - from.x, y: to.y - from.y, z: 0.0 };
            let q = &mut *r.own;
            q.distance = 0.0;
            q.length = direction.magnitude();
            q.speed = q.length / g.duration as f32;
            q.segment_count = ceil(q.length) as f32 as u32;
            q.closing = false;
            q.growing = true;
            direction.normalize();
            let yaw = um::um_arctan2(-direction.x, direction.y);
            let mut t = GeTransformation::IDENTITY;
            t.m[0][3] = from.x;
            t.m[1][3] = from.y;
            t.m[2][3] = 0.0;
            t.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
            t.m[3] = [0.0, 0.0, 0.0, 1.0];
            let length = q.length;
            {
                r.base.transformation = t;
            }
            h.move_to_transformation(r.base);
            r.base.bounding_radius = length;
            Ok(())
        }
        // 0x4ed365: the graphic
        EffectOp::SetUp => Ok(h.load_media()?),
        // 0x4ed4d4: after the base's pointers, the speed (the original computed it in Load)
        EffectOp::Repair => {
            let q = &mut *r.own;
            q.speed = q.length / g.duration as f32;
            Ok(())
        }
        // 0x4ecf53: the model on first use, its rows reshaped over the ground up to the front
        EffectOp::Queue => {
            h.base_queue(r.base)?;
            if r.own.model.is_null() {
                if !h.media_loaded() {
                    return Err(Stop::Unseen);
                }
                build(r, h, x);
            }
            let (t, q) = (r.base.transformation, *r.own);
            let mut coords = vec![EeGfxMeshVertex::default(); q.segment_count.wrapping_add(1).wrapping_mul(5) as usize];
            let mut point = Ge3DPoint::default();
            for (s, row) in rows(q.distance, q.segment_count as usize).enumerate() {
                let vertex = s as u32 * 5 + 5;
                point.y = row.y;
                for i in 0..5u32 {
                    point.z = 0.0;
                    point.x = i as f32 - 2.0;
                    let ground = h.ground_point(&t.apply_point(point));
                    point.z = ground.z + HEIGHT_EPSILON;
                    x.set_vertex_point(q.model, vertex + i, &point);
                }
                for (i, u) in EE_GFX_QUAKE_ROW_U.iter().enumerate() {
                    let c = &mut coords[vertex as usize + i];
                    c.set = EE_GFX_MESH_COORD;
                    c.coord = EeGfxTexCoord { u: *u, v: row.front_v };
                }
            }
            x.store_mesh(q.model, &coords, &[]);
            x.model_normals(q.model);
            x.model_bounds(q.model);
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        // 0x4ed56c: grow, hold 15 s, close; 7 once closed
        EffectOp::Step => {
            let q = &mut *r.own;
            if q.growing {
                q.distance += g.tick_time * q.speed;
                if q.distance > q.length {
                    q.growing = false;
                    q.hold_time = 15000.0;
                } else if reaches_space(q, &r.base.transformation, h) {
                    q.growing = false;
                    q.hold_time = hold_time(q.length, q.distance, q.speed);
                }
                Ok(())
            } else if q.closing {
                q.distance -= g.tick_time * q.speed;
                if q.distance < 0.0 {
                    Err(Stop::Ended)
                } else {
                    Ok(())
                }
            } else {
                q.hold_time -= g.tick_time;
                if q.hold_time < 0.0 {
                    q.closing = true;
                }
                Ok(())
            }
        }
        EffectOp::Start(_) | EffectOp::Rebuild => Ok(()),
    }
}

/// A crack has a segment for each tile of its length, and no map is as wide as this.
const MAX_SEGMENTS: u32 = 0x4000;

/// `Load` (0x4ed424: the graphic reloaded, the crack's state; the speed waits for `Repair`) or `Save` (0x4ed4e9)
/// after the base's, whose result both ignore.
pub fn quake_file<H: QuakeHost, F: FileIo>(
    load: bool,
    r: &mut EffectOf<'_, EeGfxEffectQuake>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    let q = &mut *r.own;
    if load {
        let _ = h.load_media();
        q.distance = f.read_f32()?;
        q.length = f.read_f32()?;
        q.segment_count = f.read_u32()?;
        if q.segment_count > MAX_SEGMENTS {
            return Err(Error::Failed);
        }
        q.hold_time = f.read_f32()?;
        q.growing = f.read_bool()?;
        q.closing = f.read_bool()?;
        Ok(())
    } else {
        f.write_f32(q.distance)?;
        f.write_f32(q.length)?;
        f.write_u32(q.segment_count)?;
        f.write_f32(q.hold_time)?;
        f.write_bool(q.growing)?;
        f.write_bool(q.closing)
    }
}

/// The crack, blended over the ground in the terrain's light (0x4ed384).
pub(crate) fn draw(r: Shown<'_, EeGfxEffectQuake>, g: &EeGfxGraphicFacts, x: &mut DrawList) {
    x.look(Look { lighting: EeGfxLighting::Terrain, ..Look::BLENDED }, g);
    x.model_draw(r.own.model, 1.0);
}

#[cfg(test)]
#[path = "effect_quake_tests.rs"]
mod tests;
