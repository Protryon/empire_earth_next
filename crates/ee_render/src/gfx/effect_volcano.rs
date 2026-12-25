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

use crate::gfx::effect_draw::{EffectQueue, Look, Shown};
use crate::gfx::effect_host::{EffectHost, MeshHost};
use crate::renderer::scene_state::ShadingSource;
use ee_base::fs::{Error, FileIo, Result};
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::random::float_to_long;
use ee_sim::geom::bounds;
use std::ops::RangeInclusive;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_game::EffectGame;
use crate::gfx::effect_obj::{set_transformation_in, EeGfxEffectAsk};
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart};
use crate::gfx::effect_reads::{terrain, EffectScope};
use crate::gfx::effect_state::{load_point, save_point, EffectBase, EffectOf, OpResult, Stop};
use crate::gfx::effects::EeGfxColor;
use crate::gfx::lighting::EeGfxLighting;
use crate::gfx::mesh::{Mesh, MeshTriangle, MeshVertex};
use crate::gfx::raster::EeGfxModel;
use crate::gfx::volcano::{self, sizes, EeGfxVolcanoArea, VolcanoTerrain};
use crate::renderer::built_models::ModelCounts;

/// The mesh's terrain points (`mPoints`) and cone heights (`heights`).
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
    pub vertices: Vec<MeshVertex>,
    pub triangles: Vec<MeshTriangle>,
    /// Whether it wears the graphic object's texture 0.
    pub textured: bool,
}

/// The volcano's state.
#[derive(Clone, Debug, PartialEq)]
pub struct EeGfxEffectVolcano {
    /// `area` and `center` (saved)
    pub area: EeGfxVolcanoArea,
    /// `growth`: 0 on the terrain .. 1 the cone (saved)
    pub growth: f32,
    /// `mTimeLeft` (saved)
    pub time_left: i32,
    /// `time`: elapsed rise ms (saved, advanced only by Step)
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

/// What the volcano asks of the ground.
pub trait VolcanoHost: EffectHost + MeshHost {
    fn volcano_build(
        &mut self,
        r: &mut EffectBase,
        area: &mut EeGfxVolcanoArea,
        mesh: &mut EeGfxVolcanoMesh,
    ) -> OpResult;
}

/// `BuildModel` (0xfe79d): the mesh's lists sized for the area (as `resize`, keeping what they held), then the host's.
fn build<H: VolcanoHost>(r: &mut EffectOf<'_, EeGfxEffectVolcano>, h: &mut H) -> OpResult {
    let n = sizes(r.own.area.right - r.own.area.left).vertices.max(0) as usize;
    let mut m = r.own.mesh.take().unwrap_or_default();
    m.points.resize(n, Ge3DPoint::default());
    m.heights.resize(n, 0.0);
    let built = h.volcano_build(r.base, &mut r.own.area, &mut m);
    r.own.mesh = Some(m);
    built
}

/// The mesh that waits for its model stored in a new one; whether the volcano can be drawn.
fn store<H: VolcanoHost>(v: &mut EeGfxEffectVolcano, h: &mut H, x: &mut DrawList) -> bool {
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
pub fn volcano<H: VolcanoHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectVolcano>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> OpResult {
    match op {
        // 0xfe596: the 6 x 6 area around the point, its centre one tile up in y
        EffectOp::Start(EffectStart::At(p)) => {
            let v = &mut *r.own;
            v.area.left = p.x - SIDE / 2.0;
            v.area.top = p.y + SIDE / 2.0;
            v.area.right = p.x + SIDE / 2.0;
            v.area.bottom = p.y - SIDE / 2.0;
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
        EffectOp::SetUp => {
            h.load_media()?;
            build(r, h)
        }
        // 0x500be2: after the base's pointers (`EEE3DRust::RepairPointers`), the mesh again
        EffectOp::Repair => build(r, h),
        // 0x50068a: the mesh morphed to the growth (jittered every time 2 while rising), the terrain's queue
        EffectOp::Queue => {
            h.base_queue(r.base)?;
            if !store(r.own, h, x) {
                return Err(Stop::Unseen);
            }
            if !r.own.done {
                let model = r.own.model;
                let mut random = r.base.frame_random(g.game_time_bits);
                let v = &mut *r.own;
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
            h.queue(EffectQueue::of(r.base.kind));
            Ok(())
        }
        // 0x500c7e: rise over time 1, hold for the duration, sink over time 1; 7 when the time is out
        EffectOp::Step => {
            let &EeGfxGraphicFacts { time1: growth_time, .. } = g;
            let v = &mut *r.own;
            let mut elapsed = float_to_long(g.tick_time);
            if elapsed <= 0 {
                elapsed = 1;
            }
            if !v.grown {
                v.growth += g.tick_time / growth_time as f32;
                v.time = v.time.wrapping_add(elapsed);
                if v.growth >= 1.0 {
                    v.growth = 1.0;
                    v.time_left = g.duration.wrapping_add(growth_time) as i32;
                    v.grown = true;
                }
            } else {
                v.time_left = v.time_left.wrapping_sub(elapsed);
                if v.time_left < growth_time as i32 {
                    v.done = false;
                    v.growth = v.time_left as f32 / growth_time as f32;
                }
                if v.time_left < 0 {
                    return Err(Stop::Ended);
                }
            }
            Ok(())
        }
        EffectOp::Start(_) | EffectOp::Rebuild => Ok(()),
    }
}

/// The tiles a side of the area.
const SIDE: f32 = 6.0;

/// Further from 0 than any edge of an area, on a map or off it.
const FAR_EDGE: f32 = 65536.0;

/// `GERectangle::Load` of the area's edges. The mesh has as many vertices as the area is long, so a width or a height
/// outside `sides` is an error, as is an edge no map has.
pub(crate) fn load_area<F: FileIo>(f: &mut F, a: &mut EeGfxVolcanoArea, sides: RangeInclusive<f32>) -> Result<()> {
    if !f.is_open() {
        return Err(Error::NotOpen);
    }
    a.left = f.read_f32()?;
    a.top = f.read_f32()?;
    a.right = f.read_f32()?;
    a.bottom = f.read_f32()?;
    let near = [a.left, a.top, a.right, a.bottom].into_iter().all(|edge| edge.abs() < FAR_EDGE);
    // the volcano's top is above its bottom, the farm's below it
    let fits = sides.contains(&(a.right - a.left)) && sides.contains(&(a.bottom - a.top).abs());
    (near && fits).then_some(()).ok_or(Error::Failed)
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
pub fn volcano_file<H: VolcanoHost, F: FileIo>(
    load: bool,
    r: &mut EffectOf<'_, EeGfxEffectVolcano>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    let v = &mut *r.own;
    if load {
        let _ = h.load_media();
        v.done = false;
        load_area(f, &mut v.area, 0.0..=SIDE + 0.5)?;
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
    (base, area): (&mut EffectBase, &mut EeGfxVolcanoArea),
    mesh: &mut EeGfxVolcanoMesh,
    world: &ee_sim::World,
) -> OpResult {
    let height_scale = token.graphic(ask.head().graphic_effect).fields().size;
    let sizes = volcano::sizes(area.right - area.left);
    let mut colors = vec![EeGfxColor::default(); sizes.vertices as usize];
    let row = volcano::EE_GFX_VOLCANO_IMAGE_SIDE;
    let loaded = ask.effect.game().volcano_picture(row);
    // BuildModel returns the lookup's status, and none for a picture that does not decode (its volcano is black, flat)
    let not_found = Error::NotFound;
    let result = if loaded == Err(not_found.code()) { Err(not_found.into()) } else { Ok(()) };
    let pixels = loaded.unwrap_or_default();
    volcano::image(height_scale, sizes.side, &pixels, row, &mut colors, &mut mesh.heights);
    let mut vertices = vec![MeshVertex::default(); sizes.vertices as u32 as usize];
    let mut triangles = vec![None; sizes.polygons as u32 as usize];
    let built = volcano::build(
        area,
        &colors,
        &mut MapTerrain { terrain: terrain(world), game: ask.effect.game() },
        &mut mesh.points,
        &mut mesh.heights,
        &mut Mesh::new(&mut vertices, &mut triangles),
    );
    area.center.z = built.center_z;
    let points: Vec<Ge3DPoint> = vertices.iter().map(|v| v.point.unwrap_or_default()).collect();
    let center = bounds::center(&[bounds::frame_box(&points)]);
    let mut transformation = GeTransformation::IDENTITY;
    (transformation.m[0][3], transformation.m[1][3], transformation.m[2][3]) = (center.x, center.y, center.z);
    set_transformation_in(ask.effect, base, transformation);
    let top = Ge3DPoint::new(center.x, center.y, height_scale + built.maximum);
    let mut radius = center.distance_to(top);
    let bound = bounds::radius(center, &points);
    if radius <= bound {
        radius = bound;
    }
    base.bounding_radius = radius;
    mesh.due = Some(EeGfxVolcanoShape { vertices, triangles, textured: result.is_ok() });
    result
}

/// The cone in its vertex colours, z written (0x500a47).
pub(crate) fn draw(r: Shown<'_, EeGfxEffectVolcano>, g: &EeGfxGraphicFacts, x: &mut DrawList) {
    x.depth_range(0.0, 1.0);
    x.look(Look { shading: ShadingSource::Vertex, lighting: EeGfxLighting::Terrain, ..Look::SOLID }, g);
    x.model_draw(r.own.model, 1.0);
}

#[cfg(test)]
#[path = "effect_volcano_tests.rs"]
mod tests;
