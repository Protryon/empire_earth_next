//! The volcano (kind 0x20) whole in Rust on `EEE3DRust` (`EEE3DVolcano`, 0xfe553..0x101c34, deleted): a mesh over the
//! 6 x 6 area around its point that rises from the terrain into a cone over the effect's time 1 (jittered near the
//! centre every time 2 while it rises), holds for the duration and sinks again. Its mesh is a Rust list the record
//! owns (`volcano.mesh`, freed with the record). The host's `volcano_build` shapes it over the terrain and places the
//! effect (`BuildModel`); the queue stores it in the model. The queue's morph reads and writes the model's vertices through the
//! raster table (`vertex_count`, `vertex_point`, `set_vertex_point`, `model_bounds`, `model_normals`); its jitter
//! uses a local sample keyed by the effect and tick.
//!
//! Step, Load and Save are simulation-side state (the growth and timers are saved): RUST_PLAN 2.1, the C++'s f32
//! operations in its order.

use crate::gestate::{BlendFactor, ZBufferMode};
use crate::gfx::effect_kinds::EffectKind;
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::random::float_to_long;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts, Effect3DHost, NOT_SHOWN};
use crate::gfx::effect_state::{load_point, save_point, EeGfxEffectRecord, EffectFile};
use crate::gfx::lighting::EeGfxLighting;
use crate::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex};
use crate::gfx::raster::EeGfxModel;
use crate::gfx::volcano::{sizes, EeGfxVolcanoArea};
use crate::renderer::built_models::ModelCounts;

/// `kEffect3DVolcano`
pub const EE_GFX_EFFECT_KIND_VOLCANO: EffectKind = EffectKind(0x20);

const OK: i32 = 0;

/// The mesh's terrain points (`mPoints`) and cone heights (`mHeights`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeGfxVolcanoMesh {
    pub points: Vec<Ge3DPoint>,
    pub heights: Vec<f32>,
    /// The mesh as shaped, until the queue stores it in the model.
    pub due: Option<EeGfxVolcanoShape>,
    /// Last rise time displayed with jitter. This belongs to the model, not the save.
    last_jitter: i32,
}

/// A volcano's mesh on the terrain.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeGfxVolcanoShape {
    pub vertices: Vec<EeGfxMeshVertex>,
    pub triangles: Vec<EeGfxMeshTriangle>,
    /// Whether it wears the graphic object's texture 0.
    pub textured: bool,
}

/// The volcano's state.
#[derive(Clone, Debug, PartialEq)]
pub struct EeGfxEffectVolcano {
    /// `mArea` and `mCenter` (saved)
    pub area: EeGfxVolcanoArea,
    /// `mGrowth`: 0 on the terrain .. 1 the cone (saved)
    pub growth: f32,
    /// `mTimeLeft` (saved)
    pub time_left: i32,
    /// `mTime`: elapsed rise ms (saved, advanced only by Step)
    pub time: i32,
    /// `mGrown` (saved)
    pub grown: bool,
    /// `mDone`: the mesh is at its growth
    pub done: bool,
    /// The model the queue made of the mesh, referenced.
    pub model: EeGfxModel,
    /// the mesh (made on first use; owned by the record)
    pub mesh: Option<Box<EeGfxVolcanoMesh>>,
}

impl Default for EeGfxEffectVolcano {
    fn default() -> EeGfxEffectVolcano {
        EeGfxEffectVolcano {
            area: EeGfxVolcanoArea::default(),
            growth: 0.0,
            time_left: 0,
            time: 0,
            grown: false,
            done: false,
            model: EeGfxModel::NULL,
            mesh: None,
        }
    }
}

/// `BuildModel` (0xfe79d): the mesh's lists sized for the area (as `resize`, keeping what they held), then the host's.
fn build<H: Effect3DHost>(r: &mut EeGfxEffectRecord, h: &mut H) -> i32 {
    let n = sizes(r.volcano.area.right - r.volcano.area.left).vertices.max(0) as usize;
    let mut m = r.volcano.mesh.take().unwrap_or_default();
    m.points.resize(n, Ge3DPoint::default());
    m.heights.resize(n, 0.0);
    let result = h.volcano_build(r, &mut m);
    r.volcano.mesh = Some(m);
    result
}

/// The mesh that waits for its model stored in a new one; whether the volcano can be drawn.
fn store<H: Effect3DHost>(v: &mut EeGfxEffectVolcano, h: &mut H, x: &mut DrawList) -> bool {
    let Some(mesh) = v.mesh.as_mut().filter(|m| m.due.is_some()) else { return true };
    if !h.media_loaded() {
        return false;
    }
    let shape = mesh.due.take().expect("the mesh is due");
    let (polygons, vertices) = (shape.triangles.len() as u32, shape.vertices.len() as u32);
    if !v.model.is_null() {
        x.model_dereference(v.model);
    }
    let model = x.create_model(ModelCounts { polygons, vertices, sub_models: 0 }, "volcano model", 1);
    v.model = model;
    x.model_reference(model);
    x.material_ranges(model, polygons, vertices);
    x.store_mesh(model, &shape.vertices, &shape.triangles);
    x.model_normals(model);
    x.model_bounds(model);
    x.model_transform(model, &GeTransformation::IDENTITY);
    if shape.textured {
        let texture = h.texture_at(0);
        x.model_texture(model, texture);
    }
    true
}

/// The volcano's virtuals.
pub fn volcano<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EeGfxEffectRecord,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> i32 {
    match op {
        // 0xfe596: the 6 x 6 area around the point, its centre one tile up in y
        EeGfxEffect3DOp::CreateAt => {
            let p = r.aged.location;
            let v = &mut r.volcano;
            v.area.left = p.x - 3.0;
            v.area.top = p.y + 3.0;
            v.area.right = p.x + 3.0;
            v.area.bottom = p.y - 3.0;
            v.area.center.x = (v.area.right - v.area.left) * 0.5 + v.area.left;
            v.area.center.y = (v.area.bottom - v.area.top) * 0.5 + v.area.top + 1.0;
            v.growth = 0.0;
            v.grown = false;
            v.done = false;
            v.time = 0;
            v.time_left = 0;
            0
        }
        // 0x500a25: the media, then the mesh
        EeGfxEffect3DOp::SetUp => {
            let result = h.load_media();
            if result == OK {
                build(r, h)
            } else {
                result
            }
        }
        // 0x500be2: after the base's pointers (`EEE3DRust::RepairPointers`), the mesh again
        EeGfxEffect3DOp::Repair => build(r, h),
        // 0x50068a: the mesh morphed to the growth (jittered every time 2 while rising), render queue 2
        EeGfxEffect3DOp::Queue => {
            let result = h.base_queue(r);
            if result == OK {
                if !store(&mut r.volcano, h, x) {
                    return NOT_SHOWN;
                }
                if !r.volcano.done {
                    let model = r.volcano.model;
                    let mut random = r.frame_random(g.game_time_bits);
                    let v = &mut r.volcano;
                    let mut m = v.mesh.take().unwrap_or_default();
                    let growth = v.growth;
                    if v.time.wrapping_sub(m.last_jitter) > g.time2 {
                        m.last_jitter = v.time;
                        let mut center = v.area.center;
                        let mut point = Ge3DPoint { x: v.area.center.x, y: v.area.top - 0.2, z: v.area.center.z };
                        let amplitude = g.start_size;
                        let scale = 1.0 / v.area.center.distance_to_squared(point);
                        let mut i = 0;
                        while i < x.vertex_count(model) {
                            point = x.vertex_point(model, i);
                            let p = m.points[i as usize];
                            center.z = p.z;
                            let mut factor = 1.0 - center.distance_to_squared(p) * scale;
                            // the original's tests (a NaN factor stays NaN; `clamp` would too, but keep its form)
                            #[allow(clippy::manual_clamp)]
                            if factor >= 1.0 {
                                factor = 1.0;
                            } else if factor <= 0.0 {
                                factor = 0.0;
                            }
                            point.x = (random.generate() * 2.0 - 1.0) * (1.0 - growth) * factor * amplitude + p.x;
                            point.y = (random.generate() * 2.0 - 1.0) * (1.0 - growth) * factor * amplitude + p.y;
                            point.z = (1.0 - growth) * p.z + m.heights[i as usize] * growth;
                            x.set_vertex_point(model, i, &point);
                            i += 1;
                        }
                    } else {
                        let mut i = 0;
                        while i < x.vertex_count(model) {
                            let mut point = x.vertex_point(model, i);
                            point.z = (1.0 - growth) * m.points[i as usize].z + growth * m.heights[i as usize];
                            x.set_vertex_point(model, i, &point);
                            i += 1;
                        }
                    }
                    x.model_bounds(model);
                    x.model_normals(model);
                    if growth == 1.0 {
                        v.done = true;
                    }
                    v.mesh = Some(m);
                }
                h.queue(2);
            }
            result
        }
        // 0x500a47: vertex colours, z written, at depth range 0..1 (left there for the draws that follow)
        EeGfxEffect3DOp::DrawPass4 => {
            x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
            x.depth_range(0.0, 1.0);
            x.set_zbuffer(ZBufferMode::TestAndWrite);
            x.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
            x.set_shading_source(1);
            x.lighting(EeGfxLighting::Terrain);
            let result = x.model_draw(r.volcano.model, 1.0);
            x.depth_range(0.0, 1.0);
            x.set_zbuffer(ZBufferMode::TestAndWrite);
            result
        }
        // 0x500c7e: rise over time 1, hold for the duration, sink over time 1; 7 when the time is out
        EeGfxEffect3DOp::Step => {
            let v = &mut r.volcano;
            let mut elapsed = float_to_long(g.tick_time);
            if elapsed <= 0 {
                elapsed = 1;
            }
            let mut result = OK;
            if !v.grown {
                v.growth += g.tick_time / g.time1 as f32;
                v.time = v.time.wrapping_add(elapsed);
                if v.growth >= 1.0 {
                    v.growth = 1.0;
                    v.time_left = g.duration.wrapping_add(g.time1) as i32;
                    v.grown = true;
                }
            } else {
                v.time_left = v.time_left.wrapping_sub(elapsed);
                if v.time_left < g.time1 as i32 {
                    v.done = false;
                    v.growth = v.time_left as f32 / g.time1 as f32;
                }
                if v.time_left < 0 {
                    result = 7;
                }
            }
            result
        }
        _ => 0,
    }
}

/// `GERectangle::Load` of the area's edges.
pub(crate) fn load_area<F: EffectFile>(f: &mut F, a: &mut EeGfxVolcanoArea) -> i32 {
    if !f.is_open() {
        return 4; // kErrorNotOpen
    }
    let mut res = f.read_f32(&mut a.left);
    if res == OK {
        res = f.read_f32(&mut a.top);
        if res == OK {
            res = f.read_f32(&mut a.right);
            if res == OK {
                res = f.read_f32(&mut a.bottom);
            }
        }
    }
    res
}

/// `GERectangle::Save` of the area's edges.
pub(crate) fn save_area<F: EffectFile>(f: &mut F, a: &EeGfxVolcanoArea) -> i32 {
    if !f.is_open() {
        return 4; // kErrorNotOpen
    }
    let mut res = f.write_f32(a.left);
    if res == OK {
        res = f.write_f32(a.top);
        if res == OK {
            res = f.write_f32(a.right);
            if res == OK {
                res = f.write_f32(a.bottom);
            }
        }
    }
    res
}

/// `Load` (0x500b46) and `Save` (0x500bf7) after `EEEffect3D`'s, whose result both ignore: the area, centre, growth,
/// time left, rise timer and grown flag; the first error. The load loads the media (its result ignored) and marks
/// the mesh for reshaping.
pub fn volcano_file<H: Effect3DHost, F: EffectFile>(
    load: bool,
    r: &mut EeGfxEffectRecord,
    f: &mut F,
    h: &mut H,
) -> i32 {
    let v = &mut r.volcano;
    if load {
        h.load_media();
        v.done = false;
        let mut res = load_area(f, &mut v.area);
        if res != OK {
            return res;
        }
        res = load_point(f, &mut v.area.center);
        if res != OK {
            return res;
        }
        res = f.read_f32(&mut v.growth);
        if res != OK {
            return res;
        }
        res = f.read_i32(&mut v.time_left);
        if res != OK {
            return res;
        }
        res = f.read_i32(&mut v.time);
        if res == OK {
            res = f.read_bool(&mut v.grown);
        }
        res
    } else {
        let mut res = save_area(f, &v.area);
        if res != OK {
            return res;
        }
        res = save_point(f, &v.area.center);
        if res != OK {
            return res;
        }
        res = f.write_f32(v.growth);
        if res != OK {
            return res;
        }
        res = f.write_i32(v.time_left);
        if res != OK {
            return res;
        }
        res = f.write_i32(v.time);
        if res == OK {
            res = f.write_bool(v.grown);
        }
        res
    }
}

#[cfg(test)]
#[path = "effect_volcano_tests.rs"]
mod tests;
