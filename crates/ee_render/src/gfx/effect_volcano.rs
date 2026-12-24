//! The volcano (kind 0x20) whole in Rust on `EEE3DRust` (`EEE3DVolcano`, 0xfe553..0x101c34, deleted): a mesh over the
//! 6 x 6 area around its point that rises from the terrain into a cone over the effect's time 1 (jittered near the
//! centre every time 2 while it rises), holds for the duration and sinks again. Its mesh is a Rust list the record
//! owns (`volcano.mesh`, freed with the record). The host's `volcano_build` shapes it over the terrain and places the
//! effect (`BuildModel`); the queue stores it in the model. The queue's morph reads and writes the model's vertices through the
//! draw list (`vertex_count`, `vertex_point`, `set_vertex_point`, `model_bounds`, `model_normals`); its jitter
//! uses a local sample keyed by the effect and tick.
//!
//! Step, Load and Save are simulation-side state (the growth and timers are saved): RUST_PLAN 2.1, the C++'s f32
//! operations in its order.

use crate::gestate::{BlendFactor, ZBufferMode};
use crate::gfx::effect_kinds::EffectKind;
use crate::renderer::scene_state::ShadingSource;
use ee_base::fs::{Error, FileIo, Result};
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::random::float_to_long;
use ee_sim::geom::bounds;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_game::EffectGame;
use crate::gfx::effect_obj::{set_transformation_in, EeGfxEffectAsk};
use crate::gfx::effect_reads::{terrain, EffectScope};
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts, Effect3DHost};
use crate::gfx::effect_state::{load_point, save_point, EeGfxEffectRecord, OpResult, Stop};
use crate::gfx::effects::EeGfxColor;
use crate::gfx::lighting::EeGfxLighting;
use crate::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex, Mesh};
use crate::gfx::raster::EeGfxModel;
use crate::gfx::volcano::{self, sizes, EeGfxVolcanoArea, VolcanoTerrain};
use crate::renderer::built_models::ModelCounts;

/// `kEffect3DVolcano`
pub const EE_GFX_EFFECT_KIND_VOLCANO: EffectKind = EffectKind(0x20);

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
fn build<H: Effect3DHost>(r: &mut EeGfxEffectRecord, h: &mut H) -> OpResult {
    let n = sizes(r.volcano.area.right - r.volcano.area.left).vertices.max(0) as usize;
    let mut m = r.volcano.mesh.take().unwrap_or_default();
    m.points.resize(n, Ge3DPoint::default());
    m.heights.resize(n, 0.0);
    let built = h.volcano_build(r, &mut m);
    r.volcano.mesh = Some(m);
    built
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
    let model = x.create_model(ModelCounts { polygons, vertices }, "volcano model", 1);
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
    x.keep_look(model);
    true
}

/// The volcano's virtuals.
pub fn volcano<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EeGfxEffectRecord,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> OpResult {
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
            Ok(())
        }
        // 0x500a25: the media, then the mesh
        EeGfxEffect3DOp::SetUp => {
            h.load_media()?;
            build(r, h)
        }
        // 0x500be2: after the base's pointers (`EEE3DRust::RepairPointers`), the mesh again
        EeGfxEffect3DOp::Repair => build(r, h),
        // 0x50068a: the mesh morphed to the growth (jittered every time 2 while rising), render queue 2
        EeGfxEffect3DOp::Queue => {
            h.base_queue(r)?;
            if !store(&mut r.volcano, h, x) {
                return Err(Stop::Unseen);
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
            Ok(())
        }
        // 0x500a47: vertex colours, z written, at depth range 0..1 (left there for the draws that follow)
        EeGfxEffect3DOp::DrawPass4 => {
            x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
            x.depth_range(0.0, 1.0);
            x.set_zbuffer(ZBufferMode::TestAndWrite);
            x.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
            x.set_shading_source(ShadingSource::Vertex);
            x.lighting(EeGfxLighting::Terrain);
            x.model_draw(r.volcano.model, 1.0);
            x.depth_range(0.0, 1.0);
            x.set_zbuffer(ZBufferMode::TestAndWrite);
            Ok(())
        }
        // 0x500c7e: rise over time 1, hold for the duration, sink over time 1; 7 when the time is out
        EeGfxEffect3DOp::Step => {
            let v = &mut r.volcano;
            let mut elapsed = float_to_long(g.tick_time);
            if elapsed <= 0 {
                elapsed = 1;
            }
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
                    return Err(Stop::Ended);
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// `GERectangle::Load` of the area's edges.
pub(crate) fn load_area<F: FileIo>(f: &mut F, a: &mut EeGfxVolcanoArea) -> Result<()> {
    if !f.is_open() {
        return Err(Error::NotOpen);
    }
    a.left = f.read_f32()?;
    a.top = f.read_f32()?;
    a.right = f.read_f32()?;
    a.bottom = f.read_f32()?;
    Ok(())
}

/// `GERectangle::Save` of the area's edges.
pub(crate) fn save_area<F: FileIo>(f: &mut F, a: &EeGfxVolcanoArea) -> Result<()> {
    if !f.is_open() {
        return Err(Error::NotOpen);
    }
    f.write_f32(a.left)?;
    f.write_f32(a.top)?;
    f.write_f32(a.right)?;
    f.write_f32(a.bottom)
}

/// `Load` (0x500b46) and `Save` (0x500bf7) after `EEEffect3D`'s, whose result both ignore: the area, centre, growth,
/// time left, rise timer and grown flag; the first error. The load loads the media (its result ignored) and marks
/// the mesh for reshaping.
pub fn volcano_file<H: Effect3DHost, F: FileIo>(
    load: bool,
    r: &mut EeGfxEffectRecord,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    let v = &mut r.volcano;
    if load {
        let _ = h.load_media();
        v.done = false;
        load_area(f, &mut v.area)?;
        v.area.center = load_point(f)?;
        v.growth = f.read_f32()?;
        v.time_left = f.read_i32()?;
        v.time = f.read_i32()?;
        v.grown = f.read_bool()?;
        Ok(())
    } else {
        save_area(f, &v.area)?;
        save_point(f, &v.area.center)?;
        f.write_f32(v.growth)?;
        f.write_i32(v.time_left)?;
        f.write_i32(v.time)?;
        f.write_bool(v.grown)
    }
}

// ---- the mesh on the map

/// The map's terrain under a volcano, in the game's colours.
struct MapTerrain<'a> {
    terrain: &'a ee_sim::terrain::TerrainField,
    game: &'a dyn EffectGame,
}

impl VolcanoTerrain for MapTerrain<'_> {
    fn z(&mut self, x: u32, y: u32) -> f32 {
        self.terrain.z(x, y)
    }

    fn color(&mut self, x: u32, y: u32) -> EeGfxColor {
        self.game.terrain_color(u32::from(self.terrain.tile(x, y).texture_set_id))
    }

    fn valid_tile(&mut self, x: u32, y: u32) -> bool {
        self.terrain.is_valid_tile(x, y)
    }

    /// `gWorld.mMap->GetVertexColor(x, y, corner)`: the terrain palette colour at the tile's corner (0 bottom-left,
    /// 1 bottom-right, 2 top-left, 3 top-right: its vertex one step right for 1 and 3, one step down for 0 and 1).
    fn light(&mut self, x: i32, y: i32, corner: volcano::Corner) -> EeGfxColor {
        let (dx, dy) = corner.vertex_offset();
        let vertex = self.terrain.point((x + dx) as u32, (y + dy) as u32);
        self.game.terrain_light(u32::from(vertex.color_table_index))
    }
}

/// The volcano's mesh (EEE3DVolcano::BuildModel, 0xfe79d): each tile of its area split 3x3, following the terrain,
/// coloured by terrain and lighting and blended into textures\Volcano.png near the centre, and the cone heights from the
/// image's alpha (ee_gfx volcano.rs); the effect placed at its centre, the bounding radius to the cone's top.
pub(crate) fn shape_on_map(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    record: &mut EeGfxEffectRecord,
    mesh: &mut EeGfxVolcanoMesh,
    world: &ee_sim::World,
) -> OpResult {
    let height_scale = token.graphic(ask.head().graphic_effect).fields().mSize;
    let area = record.volcano.area;
    let sizes = volcano::sizes(area.right - area.left);
    let mut colors = vec![EeGfxColor::default(); sizes.vertices as usize];
    let row = volcano::EE_GFX_VOLCANO_IMAGE_SIDE;
    let loaded = ask.effect.game().volcano_picture(row);
    // BuildModel returns the lookup's status, and none for a picture that does not decode (its volcano is black, flat)
    let not_found = Error::NotFound;
    let result = if loaded == Err(not_found.code()) { Err(not_found.into()) } else { Ok(()) };
    let pixels = loaded.unwrap_or_default();
    volcano::image(height_scale, sizes.side, &pixels, row, &mut colors, &mut mesh.heights);
    let mut vertices = vec![EeGfxMeshVertex::default(); sizes.vertices as u32 as usize];
    let mut triangles = vec![EeGfxMeshTriangle::default(); sizes.polygons as u32 as usize];
    let built = volcano::build(
        &area,
        &colors,
        &mut MapTerrain { terrain: terrain(world), game: ask.effect.game() },
        &mut mesh.points,
        &mut mesh.heights,
        &mut Mesh::new(&mut vertices, &mut triangles),
    );
    record.volcano.area.center.z = built.center_z;
    let points: Vec<Ge3DPoint> = vertices.iter().map(|v| v.point).collect();
    let center = bounds::center(&[bounds::frame_box(&points)]);
    let mut transformation = GeTransformation::IDENTITY;
    (transformation.m[0][3], transformation.m[1][3], transformation.m[2][3]) = (center.x, center.y, center.z);
    set_transformation_in(ask.effect, record, transformation);
    let top = Ge3DPoint::new(center.x, center.y, height_scale + built.maximum);
    let mut radius = center.distance_to(top);
    let bound = bounds::radius(center, &points);
    if radius <= bound {
        radius = bound;
    }
    record.bounding_radius = radius;
    mesh.due = Some(EeGfxVolcanoShape { vertices, triangles, textured: result.is_ok() });
    result
}

#[cfg(test)]
#[path = "effect_volcano_tests.rs"]
mod tests;
