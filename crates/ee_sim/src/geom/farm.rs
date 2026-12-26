//! Farm collision and terrain geometry. The same ordered vertex writes can
//! populate a presentation mesh, but the simulation never reads it back.

use ee_base::fs::{Error, FsFile, FsWrite, Result};
use ee_base::math::types::{Ge3DPoint, GeBoundingBox, GeVector};
use ee_base::math::um;

use super::bounds;
use super::collision::{CollisionFrame, CollisionMaterial, CollisionModel};
use crate::ids::UnitHandle;
use crate::world::unit::{BuiltModel, ModelVolumes};
use std::sync::{Arc, OnceLock};

/// Optional projection of the geometry into the presentation model.
pub trait FarmMesh {
    fn point(&mut self, index: i64, point: Ge3DPoint);
    fn normal(&mut self, index: i64, normal: GeVector);
    fn coord(&mut self, index: i64, u: f32, v: f32);
    fn opacity(&mut self, index: i64, opacity: f32);
    fn triangle(&mut self, index: i64, vertices: [i64; 3]);
}

/// `kFarmEpsilon`: the ground's lift over the terrain.
const FARM_EPSILON: f32 = 0.001;

/// The terrain under a field (`GETerrainMesh`'s point rows).
pub trait FarmTerrain {
    /// `GetZ(x, y)`.
    fn z(&self, x: u32, y: u32) -> f32;
    /// `*GetVertexNormal(x, y)`.
    fn normal(&self, x: u32, y: u32) -> GeVector;
    /// `GetMeshZ(x, y)`.
    fn mesh_z(&self, x: f32, y: f32) -> f32;
}

impl FarmTerrain for crate::terrain::TerrainField {
    fn z(&self, x: u32, y: u32) -> f32 {
        self.z(x, y)
    }
    fn normal(&self, x: u32, y: u32) -> GeVector {
        *self.point(x, y).normal.expect("a quantized normal")
    }
    fn mesh_z(&self, x: f32, y: f32) -> f32 {
        // A stalk on the right edge needs only the two vertices on
        // that edge. The tile to its right can be outside the diamond.
        let (tx, ty) = (um::floor_unsigned(x), um::floor_unsigned(y));
        if x == tx as f32 && !self.is_valid_tile(tx, ty) && tx > 0 && self.is_valid_tile(tx - 1, ty) {
            let t = y - ty as f32;
            return self.z(tx, ty) * (1.0 - t) + self.z(tx, ty + 1) * t;
        }
        self.mesh_z(x, y)
    }
}

/// The first drop site's tile chooses a crop variant when a field is built.
/// A saved field keeps its own variant even if the drop site has changed.
pub fn crop_variant(site: Option<(i32, i32)>) -> i32 {
    const VARIANTS: [[i32; 4]; 4] = [[0, 1, 2, 4], [4, 3, 0, 2], [1, 2, 4, 0], [2, 0, 3, 1]];
    site.map_or(0, |(x, y)| VARIANTS[((x >> 1) & 3) as usize][((y >> 1) & 3) as usize])
}

/// The crop animation controls whether the collision mesh sways.
pub fn crop_frame(variant: i32) -> u32 {
    const FRAMES: [u32; 5] = [13, 7, 8, 11, 9];
    usize::try_from(variant).ok().and_then(|i| FRAMES.get(i)).copied().unwrap_or(FRAMES[0])
}

/// A field: its tile area (`area`), vertex row length (`mRowLength`) and the farm's tile size (as a float).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FarmField {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub row_length: i32,
    pub tile_size: f32,
}

/// The models' place (`SetPosition`'s x, y and z: the field's centre over the height at its bottom left).
pub type FarmPlace = Ge3DPoint;

struct Frame {
    scale: f32,
    x_offset: f32,
    y_offset: f32,
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
    base_z: f32,
}

fn frame(f: &FarmField, terrain: &dyn FarmTerrain) -> Frame {
    let scale = 1.0 / f.tile_size;
    let x_offset = (f.right - f.left + 1.0) * -0.5;
    let y_offset = (f.bottom - f.top + 1.0) * -0.5;
    let left = um::floor(f.left);
    let right = um::floor(f.right);
    let top = um::floor(f.top);
    let base_z = terrain.z(um::floor_unsigned(f.left), um::floor_unsigned(f.bottom));
    Frame { scale, x_offset, y_offset, left, right, top, bottom: um::floor(f.bottom), base_z }
}

fn place(f: &FarmField, fr: &Frame) -> FarmPlace {
    Ge3DPoint { x: f.left - fr.x_offset, y: f.top - fr.y_offset, z: fr.base_z }
}

/// `BuildGroundModel`'s mesh into `mesh` (`mRowLength`² vertices, two triangles per tile); returns the place.
pub fn ground(f: &FarmField, terrain: &dyn FarmTerrain, mesh: &mut dyn FarmMesh) -> FarmPlace {
    let fr = frame(f, terrain);
    let rl = f.row_length;
    let step = 1.0 / (rl.wrapping_sub(1)) as f32;
    let mut vertex: i32 = 0;
    let mut polygon: i32 = 0;
    let mut v = 0.0f32;
    let mut y = fr.bottom;
    while y >= fr.top {
        let mut u = 0.0f32;
        let y1 = (y.wrapping_sub(fr.top).wrapping_add(1) as f32 + fr.y_offset) * fr.scale;
        let y0 = (y.wrapping_sub(fr.top) as f32 + fr.y_offset) * fr.scale;
        let mut x = fr.left;
        while x <= fr.right {
            let (xu, yu) = (x as u32, y as u32);
            let (x1, y1u) = (x.wrapping_add(1) as u32, y.wrapping_add(1) as u32);
            let z0 = terrain.z(xu, yu) - fr.base_z + FARM_EPSILON;
            let z1 = terrain.z(xu, y1u) - fr.base_z + FARM_EPSILON;
            let z2 = terrain.z(x1, y1u) - fr.base_z + FARM_EPSILON;
            let z3 = terrain.z(x1, yu) - fr.base_z + FARM_EPSILON;
            let n0 = terrain.normal(xu, yu);
            let n1 = terrain.normal(xu, y1u);
            let n2 = terrain.normal(x1, y1u);
            let n3 = terrain.normal(x1, yu);
            let xa = (x.wrapping_sub(fr.left) as f32 + fr.x_offset) * fr.scale;
            let xb = (x.wrapping_sub(fr.left).wrapping_add(1) as f32 + fr.x_offset) * fr.scale;
            let (a, b, c, d) = corners(vertex, rl);
            mesh.point(c, Ge3DPoint { x: xa, y: y0, z: z0 * fr.scale });
            mesh.point(a, Ge3DPoint { x: xa, y: y1, z: z1 * fr.scale });
            mesh.point(b, Ge3DPoint { x: xb, y: y1, z: z2 * fr.scale });
            mesh.point(d, Ge3DPoint { x: xb, y: y0, z: z3 * fr.scale });
            mesh.normal(c, n0);
            mesh.normal(a, n1);
            mesh.normal(b, n2);
            mesh.normal(d, n3);
            mesh.coord(a, u, v);
            mesh.coord(b, u + step, v);
            mesh.coord(c, u, v + step);
            mesh.coord(d, u + step, v + step);
            let p = polygon as i64;
            mesh.triangle(p, [c, b, d]);
            mesh.triangle(p + 1, [c, a, b]);
            polygon = polygon.wrapping_add(2);
            u += step;
            vertex = vertex.wrapping_add(1);
            x = x.wrapping_add(1);
        }
        vertex = vertex.wrapping_add(1);
        v += step;
        y = y.wrapping_sub(1);
    }
    place(f, &fr)
}

/// A tile's four vertices: `vertex`, `vertex + 1`, `vertex + row`, `vertex + row + 1` (the original's `long`s).
fn corners(vertex: i32, rl: i32) -> (i64, i64, i64, i64) {
    let c = vertex.wrapping_add(rl);
    (vertex as i64, vertex.wrapping_add(1) as i64, c as i64, c.wrapping_add(1) as i64)
}

/// `BuildCrops`' mesh into `mesh`: `rows` (the effect's first int parameter, as the original's unsigned long) crop
/// rows per tile row, each `height` (the effect's size) tall; returns the place.
pub fn crops(f: &FarmField, rows: u32, height: f32, terrain: &dyn FarmTerrain, mesh: &mut dyn FarmMesh) -> FarmPlace {
    let mut normal = GeVector { x: 1.0, y: -1.0, z: 1.0 };
    let stalk_step = 1.0 / rows as f32;
    normal.normalize();
    let fr = frame(f, terrain);
    let rl = f.row_length;
    let mut vertex: i32 = 0;
    let mut polygon: i32 = 0;
    let mut y = fr.bottom;
    while y >= fr.top {
        let mut stalk_y = y as f32 - stalk_step + 1.0;
        for _ in 0..rows {
            let mut u = 0.0f32;
            let row_y = (fr.y_offset + stalk_y - fr.top as f32) * fr.scale;
            let mut x = fr.left;
            while x <= fr.right {
                let z0 = terrain.mesh_z(x as f32, stalk_y) - fr.base_z + FARM_EPSILON;
                let z1 = terrain.mesh_z(x.wrapping_add(1) as f32, stalk_y) - fr.base_z + FARM_EPSILON;
                let xa = (x.wrapping_sub(fr.left) as f32 + fr.x_offset) * fr.scale;
                let xb = (x.wrapping_sub(fr.left).wrapping_add(1) as f32 + fr.x_offset) * fr.scale;
                let (a, b, c, d) = corners(vertex, rl);
                for i in [a, b, c, d] {
                    mesh.opacity(i, 1.0);
                }
                mesh.point(c, Ge3DPoint { x: xa, y: row_y, z: z0 * fr.scale });
                mesh.point(a, Ge3DPoint { x: xa, y: row_y, z: (z0 + height) * fr.scale });
                mesh.point(b, Ge3DPoint { x: xb, y: row_y, z: (z1 + height) * fr.scale });
                mesh.point(d, Ge3DPoint { x: xb, y: row_y, z: z1 * fr.scale });
                for i in [c, a, b, d] {
                    mesh.normal(i, normal);
                }
                mesh.coord(a, u, 1.0);
                mesh.coord(b, u + 2.0, 1.0);
                mesh.coord(c, u, 0.0);
                mesh.coord(d, u + 2.0, 0.0);
                let p = polygon as i64;
                mesh.triangle(p, [c, a, d]);
                mesh.triangle(p + 1, [a, b, d]);
                polygon = polygon.wrapping_add(2);
                u += 2.0;
                vertex = vertex.wrapping_add(1);
                x = x.wrapping_add(1);
            }
            stalk_y -= stalk_step;
            vertex = vertex.wrapping_add(rl).wrapping_add(1);
        }
        y = y.wrapping_sub(1);
    }
    place(f, &fr)
}

impl FarmField {
    pub fn ground_counts(&self) -> (u32, u32) {
        let width = um::floor(self.right - self.left + 1.0);
        (width.wrapping_mul(width).wrapping_mul(2) as u32, self.row_length.wrapping_mul(self.row_length) as u32)
    }
    pub fn crop_counts(&self, rows: u32) -> (u32, u32) {
        let width = um::floor(self.right - self.left + 1.0) as u32;
        (
            width.wrapping_mul(width).wrapping_mul(rows).wrapping_mul(2),
            width.wrapping_mul(self.row_length as u32).wrapping_mul(rows).wrapping_mul(2),
        )
    }
}

/// A field's collision geometry: the ground, and the crops as its only sub-model. It never changes; a farm whose
/// surfaces moved makes another one.
#[derive(Debug)]
pub struct FieldMesh {
    pub ground: Arc<CollisionModel>,
    crops: Crops,
    /// The crops' model, made when a walk first meets the field: the stalks move many times a second and few shots or
    /// clicks ever come near them.
    crop_model: OnceLock<CollisionModel>,
}

impl FieldMesh {
    pub fn new(ground: CollisionModel, crops: CollisionModel) -> Self {
        Self { ground: Arc::new(ground), crops: Crops::default(), crop_model: OnceLock::from(crops) }
    }
    pub fn crops(&self) -> &CollisionModel {
        self.crop_model.get_or_init(|| self.crops.model())
    }
}

/// The crops as sown and how far the wind bends them.
#[derive(Clone, Debug, Default)]
struct Crops {
    sown: Arc<Surface>,
    bend: Option<Bend>,
}

/// Where the upper ends of the two sets of stalks stand from their feet.
#[derive(Clone, Copy, Debug)]
struct Bend {
    offsets: [(f32, f32); 2],
    row_length: u32,
    tile_size: u32,
}

impl Crops {
    /// Only the upper row of each pair of rows moves, so a pose follows from the sown points alone.
    fn points(&self) -> Vec<Ge3DPoint> {
        let mut points = self.sown.points.clone();
        let Some(Bend { offsets, row_length, tile_size }) = self.bend else { return points };
        let span = row_length.wrapping_mul(2);
        for i in 0..points.len() as u32 {
            if i.checked_rem(span).unwrap_or(0) > tile_size {
                continue;
            }
            let base = points.get(row_length.wrapping_add(i) as usize).copied().unwrap_or_default();
            let (cx, cy) = offsets[(i & 1) as usize];
            let p = &mut points[i as usize];
            p.x = base.x + cx;
            p.y = base.y + cy;
        }
        points
    }

    fn heights(&self) -> Option<SurfaceHeights> {
        (!self.is_placeholder()).then(|| self.sown.heights())
    }

    fn is_placeholder(&self) -> bool {
        self.sown.placeholder && self.bend.is_none()
    }

    fn model(&self) -> CollisionModel {
        // The placeholder never had its bounds recomputed before the crops were built.
        self.sown.model(self.points(), true, self.is_placeholder()).1
    }
}

/// One generated surface.
#[derive(Debug, Default)]
pub struct Surface {
    base_z: f32,
    points: Vec<Ge3DPoint>,
    indices: Vec<u16>,
    placeholder: bool,
}

/// A farm samples the terrain when each mesh is built. Later changes
/// to the terrain need not move the existing field. Sway changes only x/y.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceHeights {
    pub base_z: f32,
    pub vertices: Box<[f32]>,
}

/// Triangle indices in a generated mesh are 16-bit.
pub const MAX_SURFACE_VERTICES: u32 = u16::MAX as u32 + 1;

#[derive(Clone, Debug, PartialEq)]
pub struct FarmHeights {
    pub ground: SurfaceHeights,
    pub crops: Option<SurfaceHeights>,
}

impl FarmHeights {
    /// Native and standalone saves keep the ground and optional crop
    /// heights together. A field with no ground has no crop record.
    pub fn read(f: &mut impl FsFile) -> Result<Option<Self>> {
        let Some(ground) = read_surface(f)? else { return Ok(None) };
        Ok(Some(Self { ground, crops: read_surface(f)? }))
    }

    pub fn write(f: &mut impl FsWrite, heights: Option<&Self>) -> Result<()> {
        write_surface(f, heights.map(|h| &h.ground))?;
        if let Some(h) = heights {
            write_surface(f, h.crops.as_ref())?;
        }
        Ok(())
    }
}

// A zero count denotes an absent mesh. Each present surface has a
// world-space origin followed by one local height per vertex.
fn read_surface(f: &mut impl FsFile) -> Result<Option<SurfaceHeights>> {
    let count = f.read_u32()?;
    if count == 0 {
        return Ok(None);
    }
    if count > MAX_SURFACE_VERTICES {
        return Err(Error::Failed);
    }
    let mut read = || Some(f.read_f32()?).filter(|value| value.is_finite()).ok_or(Error::Failed);
    let base_z = read()?;
    let vertices = (0..count).map(|_| read()).collect::<Result<_>>()?;
    Ok(Some(SurfaceHeights { base_z, vertices }))
}

fn write_surface(f: &mut impl FsWrite, surface: Option<&SurfaceHeights>) -> Result<()> {
    let Some(surface) = surface else { return f.write_u32(0) };
    if surface.vertices.is_empty() || surface.vertices.len() > MAX_SURFACE_VERTICES as usize {
        return Err(Error::Failed);
    }
    f.write_u32(surface.vertices.len() as u32)?;
    for z in std::iter::once(&surface.base_z).chain(&surface.vertices) {
        if !z.is_finite() {
            return Err(Error::Failed);
        }
        f.write_f32(*z)?;
    }
    Ok(())
}

struct Builder<'a> {
    surface: Surface,
    output: Option<&'a mut dyn FarmMesh>,
}
impl<'a> Builder<'a> {
    fn new((polygons, vertices): (u32, u32), output: Option<&'a mut dyn FarmMesh>) -> Self {
        Self {
            surface: Surface {
                base_z: 0.0,
                points: vec![Ge3DPoint::default(); vertices as usize],
                indices: vec![0; polygons as usize * 3],
                placeholder: false,
            },
            output,
        }
    }
}
impl FarmMesh for Builder<'_> {
    fn point(&mut self, index: i64, point: Ge3DPoint) {
        if let Some(p) = self.surface.points.get_mut(index as usize) {
            *p = point;
        }
        if let Some(m) = &mut self.output {
            m.point(index, point);
        }
    }
    fn triangle(&mut self, index: i64, [a, b, c]: [i64; 3]) {
        if let Some(t) = self.surface.indices.as_chunks_mut::<3>().0.get_mut(index as usize) {
            *t = [a as u16, b as u16, c as u16];
        }
        if let Some(m) = &mut self.output {
            m.triangle(index, [a, b, c]);
        }
    }
    fn normal(&mut self, index: i64, normal: GeVector) {
        if let Some(m) = &mut self.output {
            m.normal(index, normal);
        }
    }
    fn opacity(&mut self, index: i64, opacity: f32) {
        if let Some(m) = &mut self.output {
            m.opacity(index, opacity);
        }
    }
    fn coord(&mut self, index: i64, u: f32, v: f32) {
        if let Some(m) = &mut self.output {
            m.coord(index, u, v);
        }
    }
}

impl Surface {
    pub fn ground(
        field: &FarmField,
        terrain: &dyn FarmTerrain,
        output: Option<&mut dyn FarmMesh>,
    ) -> (Self, Ge3DPoint) {
        let mut builder = Builder::new(field.ground_counts(), output);
        let place = ground(field, terrain, &mut builder);
        builder.surface.base_z = place.z;
        (builder.surface, place)
    }
    pub fn crops(
        field: &FarmField,
        rows: u32,
        height: f32,
        terrain: &dyn FarmTerrain,
        output: Option<&mut dyn FarmMesh>,
    ) -> (Self, Ge3DPoint) {
        let mut builder = Builder::new(field.crop_counts(rows), output);
        let place = crops(field, rows, height, terrain, &mut builder);
        builder.surface.base_z = place.z;
        (builder.surface, place)
    }

    fn heights(&self) -> SurfaceHeights {
        SurfaceHeights { base_z: self.base_z, vertices: self.points.iter().map(|p| p.z).collect() }
    }

    /// Apply the saved local heights to both collision and presentation
    /// before computing bounds, attaching the child or restoring sway.
    pub fn restore_heights(&mut self, heights: &SurfaceHeights, place: &mut Ge3DPoint, mesh: &mut dyn FarmMesh) {
        self.restore_collision_heights(heights);
        place.z = heights.base_z;
        for (i, &point) in self.points.iter().enumerate() {
            mesh.point(i as i64, point);
        }
    }

    pub(crate) fn restore_collision_heights(&mut self, heights: &SurfaceHeights) {
        assert_eq!(heights.vertices.len(), self.points.len());
        self.base_z = heights.base_z;
        for (point, &z) in self.points.iter_mut().zip(&heights.vertices) {
            point.z = z;
        }
    }

    pub fn radius(&self) -> f32 {
        bounds::radius(bounds::center(&[bounds::frame_box(&self.points)]), &self.points)
    }
    /// The bounds and collision model of this surface with its vertices at `points`.
    fn model(&self, points: Vec<Ge3DPoint>, has_parent: bool, unit_box: bool) -> (ModelVolumes, CollisionModel) {
        let (bbox, center, radius) = if unit_box {
            let unit = GeBoundingBox::new(Ge3DPoint::default(), Ge3DPoint::new(1.0, 1.0, 1.0));
            (unit, Ge3DPoint::default(), 0.0)
        } else {
            let bbox = bounds::frame_box(&points);
            let center = bounds::center(&[bbox]);
            (bbox, center, bounds::radius(center, &points))
        };
        let model = CollisionModel {
            has_parent,
            center,
            lod_count: 1,
            materials: vec![CollisionMaterial {
                vertex_start: 0,
                lod_ranges: vec![(0, (self.indices.len() / 3) as u32)],
            }]
            .into(),
            lod_indices: vec![self.indices.clone()].into(),
            vertex_arrays: vec![points].into(),
            frames: vec![CollisionFrame {
                internal_transform: ee_base::math::types::GeTransformation::IDENTITY,
                radius,
                bbox,
                vertex_slot: Some(0),
            }]
            .into(),
        };
        (ModelVolumes { center, bbox, radius }, model)
    }
}

/// The first farm to step in a session supplies the radius for all its fields.
#[derive(Debug)]
pub struct SwayCircle([(f32, f32); 64]);

impl SwayCircle {
    pub fn new(size: f32, radius: f32) -> Self {
        let radius = 1.0 / size * radius;
        let mut angle = 0.0f32;
        Self(std::array::from_fn(|_| {
            let x = um::um_cos(angle) * radius;
            let y = um::um_cos(std::f32::consts::FRAC_PI_2 - angle) * radius;
            angle += 0.098_174_77;
            (x, y)
        }))
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Sway {
    pub phase: f32,
    /// Both sets of stalks start upright, then trace the same circle in opposite
    /// directions. Frame zero after a complete revolution is a tilted pose.
    pub frame: Option<u8>,
}

impl Sway {
    /// Game saves distinguish upright (-1) from frame zero, reached after 64 steps.
    pub fn from_saved(phase: f32, frame: i32) -> Option<Self> {
        if !phase.is_finite() || phase < 0.0 || !(-1..64).contains(&frame) {
            return None;
        }
        Some(Self { phase, frame: u8::try_from(frame).ok() })
    }

    pub fn saved_frame(self) -> i32 {
        self.frame.map_or(-1, i32::from)
    }
}

/// Simulation geometry retained for the field's lifetime.
#[derive(Debug)]
pub struct FarmGeometry {
    ground: Surface,
    volumes: ModelVolumes,
    /// The two surfaces as they are, which the farm's unit holds too.
    mesh: Arc<FieldMesh>,
}

impl FarmGeometry {
    pub fn new(ground: Surface) -> Self {
        // Before completion the child is a single invisible placeholder triangle.
        let crops = Surface {
            base_z: 0.0,
            points: vec![
                Ge3DPoint::default(),
                Ge3DPoint { x: 0.0001, y: 0.0, z: 0.0 },
                Ge3DPoint { x: 0.0, y: 0.0001, z: 0.0 },
            ],
            indices: vec![0, 1, 2],
            placeholder: true,
        };
        let crops = Crops { sown: Arc::new(crops), bend: None };
        let (volumes, model) = ground.model(ground.points.clone(), false, false);
        let mesh = FieldMesh { ground: Arc::new(model), crops, crop_model: OnceLock::new() };
        Self { ground, volumes, mesh: Arc::new(mesh) }
    }
    pub fn heights(&self) -> FarmHeights {
        FarmHeights { ground: self.ground.heights(), crops: self.mesh.crops.heights() }
    }
    pub fn replace_crops(&mut self, crops: Surface) {
        self.show(Crops { sown: Arc::new(crops), bend: None });
    }
    fn show(&mut self, crops: Crops) {
        let ground = Arc::clone(&self.mesh.ground);
        self.mesh = Arc::new(FieldMesh { ground, crops, crop_model: OnceLock::new() });
    }
    /// The field for its unit's physical model: the ground's volumes and the mesh of both surfaces.
    pub fn model(&self) -> BuiltModel {
        BuiltModel { volumes: self.volumes, mesh: Some(Arc::clone(&self.mesh)) }
    }
    pub(crate) fn owns(&self, model: &BuiltModel) -> bool {
        model.mesh.as_ref().is_some_and(|held| Arc::ptr_eq(held, &self.mesh))
    }

    /// The field ends: its unit has no triangles from here on, whoever else still holds the mesh. A field another farm
    /// placed on the unit since stays.
    pub fn end(self, unit: Option<UnitHandle>, world: &mut crate::World) {
        let units = world.units_mut();
        let Some(complex) = units.get_by_handle(unit).and_then(|u| u.unit.complex_unit) else { return };
        let Some(built) = units.get_mut(complex).and_then(|u| u.physical_model.built.as_mut()) else { return };
        if self.owns(built) {
            built.mesh = None;
        }
    }
    /// The crops' vertices, for the presentation mesh.
    pub fn crop_points(&self) -> Vec<Ge3DPoint> {
        self.mesh.crops.points()
    }
    /// Advance once at most per tick. Only the upper row of each pair moves.
    pub fn sway(&mut self, circle: &SwayCircle, state: &mut Sway, delta: f32, field: &FarmField) -> bool {
        state.phase += delta;
        if state.phase <= 1.0 || state.phase.is_nan() {
            return false;
        }
        state.phase -= 1.0;
        state.frame = Some(state.frame.unwrap_or(0).wrapping_add(1) % 64);
        self.apply_sway(circle, state, field)
    }

    /// Bend the stalks from their feet without ticking
    /// the animation. A loaded farm needs this pose before the next shot.
    pub fn apply_sway(&mut self, circle: &SwayCircle, state: &Sway, field: &FarmField) -> bool {
        let Some(frame) = state.frame else { return false };
        let bend = Bend {
            offsets: [circle.0[usize::from(frame % 64)], circle.0[usize::from(frame.wrapping_neg() % 64)]],
            row_length: field.row_length as u32,
            tile_size: field.tile_size as u32,
        };
        self.show(Crops { sown: Arc::clone(&self.mesh.crops.sown), bend: Some(bend) });
        true
    }
}

/// Replace the complex unit's model and generated collision volumes together.
#[cfg(not(test))]
pub use crate::units::host_fwd::place_farm as install;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_on_last_tile_uses_only_the_two_edge_heights() {
        let mut terrain = crate::terrain::TerrainField::new(42);
        terrain.create_flat_mesh(32, 32);
        let y = terrain.tile_row_count() as u32 / 2;
        let x = (1..128).find(|&x| terrain.is_valid_tile(x - 1, y) && !terrain.is_valid_tile(x, y)).unwrap();
        terrain.set_z(x, y, 2.);
        terrain.set_z(x, y + 1, 6.);
        assert_eq!(FarmTerrain::mesh_z(&terrain, x as f32, y as f32 + 0.25), 3.);
    }

    struct Flat;
    impl FarmTerrain for Flat {
        fn z(&self, _: u32, _: u32) -> f32 {
            0.0
        }
        fn normal(&self, _: u32, _: u32) -> GeVector {
            GeVector { x: 0.0, y: 0.0, z: 1.0 }
        }
        fn mesh_z(&self, _: f32, _: f32) -> f32 {
            0.0
        }
    }

    #[test]
    fn farm_collision_tracks_crop_motion_and_replacement_without_rendering() {
        let field = FarmField { left: 10.0, top: 20.0, right: 11.0, bottom: 21.0, row_length: 3, tile_size: 2.0 };
        let (ground, _) = Surface::ground(&field, &Flat, None);
        let mut farm = FarmGeometry::new(ground);
        let first = farm.model();
        let empty = first.mesh.unwrap();
        assert!(!empty.ground.has_parent && empty.crops().has_parent);
        assert_eq!(empty.crops().frames[0].radius, 0.0);
        assert!(Arc::ptr_eq(&farm.model().mesh.unwrap(), &empty));

        let (crops, _) = Surface::crops(&field, 2, 0.25, &Flat, None);
        farm.replace_crops(crops);
        let upright = farm.model();
        assert_eq!(upright.volumes, first.volumes);
        let before = upright.mesh.unwrap();
        let circle = SwayCircle::new(2.0, 0.5);
        let mut sway = Sway::default();
        assert!(!farm.sway(&circle, &mut sway, 1.0, &field));
        assert!(farm.sway(&circle, &mut sway, 0.25, &field));
        let swayed = farm.model();
        assert_eq!(swayed.volumes, first.volumes);
        let after = swayed.mesh.unwrap();
        let points = |mesh: &FieldMesh| mesh.crops().vertex_arrays[0].clone();
        assert_ne!(points(&before)[0], points(&after)[0]);
        assert_eq!(points(&before)[3], points(&after)[3]);
        assert!(Arc::ptr_eq(&before.ground, &after.ground));
    }

    #[test]
    fn a_farm_that_ends_takes_its_own_mesh_from_its_unit_but_not_a_later_farms() {
        let field = FarmField { left: 0.0, top: 0.0, right: 1.0, bottom: 1.0, row_length: 3, tile_size: 2.0 };
        let new_farm = || FarmGeometry::new(Surface::ground(&field, &Flat, None).0);
        let mut world = crate::World::new();
        let (id, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let handle = world.units().key_of(id);
        world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
        let place = |world: &mut crate::World, built| {
            world.units_mut().get_mut(id).unwrap().physical_model.built = Some(built);
        };
        let (old, new) = (new_farm(), new_farm());
        place(&mut world, old.model());
        place(&mut world, new.model());
        old.end(handle, &mut world);
        let held = |world: &crate::World| world.units().get(id).unwrap().physical_model.built.clone().unwrap();
        // As the picker holds the mesh of its frame.
        let picked = held(&world).mesh.expect("the later farm's field");
        let volumes = held(&world).volumes;
        new.end(handle, &mut world);
        assert!(held(&world).mesh.is_none());
        assert_eq!(held(&world).volumes, volumes);
        assert_eq!(Arc::strong_count(&picked), 1);
    }
}
