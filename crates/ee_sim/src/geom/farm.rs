//! Farm collision and terrain geometry. The same ordered vertex writes can
//! populate a presentation mesh, but the simulation never reads it back.

use ee_base::math::types::{Ge3DPoint, GeBoundingBox, GeVector};
use ee_base::math::um;

use super::bounds;
use super::collision::{CollisionFrame, CollisionMaterial, CollisionModel, CollisionModelId, CollisionStore};
use crate::world::unit::ModelVolumes;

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

/// A field: its tile area (`mArea`), vertex row length (`mRowLength`) and the farm's tile size (as a float).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxFarmField {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub row_length: i32,
    pub tile_size: f32,
}

/// The models' place (`SetPosition`'s x, y and z: the field's centre over the height at its bottom left).
pub type EeGfxFarmPlace = Ge3DPoint;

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

fn frame(f: &EeGfxFarmField, terrain: &dyn FarmTerrain) -> Frame {
    let scale = 1.0 / f.tile_size;
    let x_offset = (f.right - f.left + 1.0) * -0.5;
    let y_offset = (f.bottom - f.top + 1.0) * -0.5;
    let left = um::floor(f.left);
    let right = um::floor(f.right);
    let top = um::floor(f.top);
    let base_z = terrain.z(um::floor_unsigned(f.left), um::floor_unsigned(f.bottom));
    Frame { scale, x_offset, y_offset, left, right, top, bottom: um::floor(f.bottom), base_z }
}

fn place(f: &EeGfxFarmField, fr: &Frame) -> EeGfxFarmPlace {
    Ge3DPoint { x: f.left - fr.x_offset, y: f.top - fr.y_offset, z: fr.base_z }
}

/// `BuildGroundModel`'s mesh into `mesh` (`mRowLength`² vertices, two triangles per tile); returns the place.
pub fn ground(f: &EeGfxFarmField, terrain: &dyn FarmTerrain, mesh: &mut dyn FarmMesh) -> EeGfxFarmPlace {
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
pub fn crops(
    f: &EeGfxFarmField,
    rows: u32,
    height: f32,
    terrain: &dyn FarmTerrain,
    mesh: &mut dyn FarmMesh,
) -> EeGfxFarmPlace {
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

impl EeGfxFarmField {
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

struct Registration {
    store: CollisionStore,
    volumes: ModelVolumes,
    child: Option<CollisionModelId>,
}

impl Drop for Registration {
    fn drop(&mut self) {
        self.store.remove(self.volumes.collision_model);
    }
}

/// One generated mesh. Its collision handle is valid until it is replaced or dropped.
pub struct Surface {
    base_z: f32,
    points: Vec<Ge3DPoint>,
    indices: Vec<u16>,
    live: Option<Registration>,
    dirty: bool,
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
                live: None,
                dirty: true,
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
        field: &EeGfxFarmField,
        terrain: &dyn FarmTerrain,
        output: Option<&mut dyn FarmMesh>,
    ) -> (Self, Ge3DPoint) {
        let mut builder = Builder::new(field.ground_counts(), output);
        let place = ground(field, terrain, &mut builder);
        builder.surface.base_z = place.z;
        (builder.surface, place)
    }
    pub fn crops(
        field: &EeGfxFarmField,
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
        assert_eq!(heights.vertices.len(), self.points.len());
        self.base_z = heights.base_z;
        place.z = heights.base_z;
        for (i, (point, &z)) in self.points.iter_mut().zip(&heights.vertices).enumerate() {
            point.z = z;
            mesh.point(i as i64, *point);
        }
        self.dirty = true;
    }

    pub fn radius(&self) -> f32 {
        bounds::radius(bounds::center(&[bounds::frame_box(&self.points)]), &self.points)
    }
    fn sync(&mut self, store: &CollisionStore, child: Option<CollisionModelId>) -> ModelVolumes {
        if self.live.as_ref().is_some_and(|r| !r.store.shares_storage(store)) {
            self.live = None;
        }
        if let Some(r) = &self.live {
            if !self.dirty && r.child == child && store.contains(r.volumes.collision_model) {
                return r.volumes;
            }
        }
        // The placeholder never had its bounds recomputed before the crops were built.
        let (bbox, center, radius) = if self.placeholder {
            (GeBoundingBox::new(Ge3DPoint::default(), Ge3DPoint::new(1.0, 1.0, 1.0)), Ge3DPoint::default(), 0.0)
        } else {
            let bbox = bounds::frame_box(&self.points);
            let center = bounds::center(&[bbox]);
            (bbox, center, bounds::radius(center, &self.points))
        };
        // A field keeps its triangles for life. A crop that swayed only moved its vertices.
        if let Some(r) = self.live.as_mut().filter(|r| r.child == child) {
            let volumes = ModelVolumes { center, bbox, radius, ..r.volumes };
            if store.move_vertices(volumes.collision_model, &self.points, volumes) {
                r.volumes = volumes;
                self.dirty = false;
                return volumes;
            }
        }
        let model = CollisionModel {
            has_parent: child.is_none(),
            center,
            lod_count: 1,
            materials: vec![CollisionMaterial {
                vertex_start: 0,
                lod_ranges: vec![(0, (self.indices.len() / 3) as u32)],
            }]
            .into(),
            lod_indices: vec![self.indices.clone()].into(),
            vertex_arrays: vec![self.points.clone()].into(),
            frames: vec![CollisionFrame {
                internal_transform: ee_base::math::types::GeTransformation::IDENTITY,
                radius,
                bbox,
                vertex_slot: Some(0),
            }]
            .into(),
            sub_models: child.into_iter().collect(),
        };
        let old = self.live.as_ref().map_or(CollisionModelId::NULL, |r| r.volumes.collision_model);
        let collision_model = store.insert_or_replace(old, model);
        let volumes = ModelVolumes { collision_model, center, bbox, radius };
        if let Some(r) = &mut self.live {
            r.volumes = volumes;
            r.child = child;
        } else {
            self.live = Some(Registration { store: store.shared(), volumes, child });
        }
        self.dirty = false;
        volumes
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

/// Simulation geometry retained for the field's lifetime. The ground keeps a stable
/// handle while a crop replacement invalidates only the child's registration.
pub struct FarmGeometry {
    ground: Surface,
    crops: Surface,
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
            live: None,
            dirty: true,
            placeholder: true,
        };
        Self { ground, crops }
    }
    pub fn heights(&self) -> FarmHeights {
        FarmHeights { ground: self.ground.heights(), crops: (!self.crops.placeholder).then(|| self.crops.heights()) }
    }
    pub fn replace_crops(&mut self, crops: Surface) {
        self.crops = crops;
    }
    pub fn volumes(&mut self, store: &CollisionStore) -> ModelVolumes {
        let child = self.crops.sync(store, None);
        self.ground.sync(store, Some(child.collision_model))
    }
    /// The crops' vertices, for the presentation mesh.
    pub fn crop_points(&self) -> &[Ge3DPoint] {
        &self.crops.points
    }
    /// Advance once at most per tick. Only the upper row of each pair moves.
    pub fn sway(&mut self, circle: &SwayCircle, state: &mut Sway, delta: f32, field: &EeGfxFarmField) -> bool {
        state.phase += delta;
        if state.phase <= 1.0 || state.phase.is_nan() {
            return false;
        }
        state.phase -= 1.0;
        state.frame = Some(state.frame.unwrap_or(0).wrapping_add(1) % 64);
        self.apply_sway(circle, state, field)
    }

    /// Rebuild the vertices from the feet without ticking
    /// the animation. A loaded farm needs this pose before the next shot.
    pub fn apply_sway(&mut self, circle: &SwayCircle, state: &Sway, field: &EeGfxFarmField) -> bool {
        let Some(frame) = state.frame else { return false };
        let offsets = [circle.0[usize::from(frame % 64)], circle.0[usize::from(frame.wrapping_neg() % 64)]];
        let span = (field.row_length as u32).wrapping_mul(2);
        let points = &mut self.crops.points;
        for i in 0..points.len() as u32 {
            if i.checked_rem(span).unwrap_or(0) > field.tile_size as u32 {
                continue;
            }
            let base = points.get((field.row_length as u32).wrapping_add(i) as usize).copied().unwrap_or_default();
            let (cx, cy) = offsets[(i & 1) as usize];
            let p = &mut points[i as usize];
            p.x = base.x + cx;
            p.y = base.y + cy;
        }
        self.crops.placeholder = false;
        self.crops.dirty = true;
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
    fn farm_collision_tracks_crop_motion_replacement_and_release_without_rendering() {
        let field = EeGfxFarmField { left: 10.0, top: 20.0, right: 11.0, bottom: 21.0, row_length: 3, tile_size: 2.0 };
        let store = CollisionStore::new();
        let (ground, _) = Surface::ground(&field, &Flat, None);
        let mut farm = FarmGeometry::new(ground);
        let root = farm.volumes(&store);
        let child = || store.with_model(root.collision_model, |m| m.sub_models[0]).unwrap();
        let dummy = child();
        assert_eq!(store.len(), 2);
        assert_eq!(store.with_model(dummy, |m| m.frames[0].radius), Some(0.0));

        let (crops, _) = Surface::crops(&field, 2, 0.25, &Flat, None);
        farm.replace_crops(crops);
        assert!(!store.contains(dummy));
        assert_eq!(farm.volumes(&store), root);
        let stalks = child();
        let points = || store.with_model(stalks, |m| m.vertex_arrays[0].clone()).unwrap();
        let before = points();
        let circle = SwayCircle::new(2.0, 0.5);
        let mut sway = Sway::default();
        assert!(!farm.sway(&circle, &mut sway, 1.0, &field));
        assert!(farm.sway(&circle, &mut sway, 0.25, &field));
        assert_eq!(farm.volumes(&store), root);
        assert_eq!(child(), stalks);
        let after = points();
        assert_ne!(before[0], after[0]);
        assert_eq!(before[3], after[3]);
        assert_eq!(store.len(), 2);

        let next = CollisionStore::new();
        farm.volumes(&next);
        assert!(store.is_empty());
        assert_eq!(next.len(), 2);
        drop(farm);
        assert!(next.is_empty());
    }
}
