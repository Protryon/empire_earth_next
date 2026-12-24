//! Models built in Rust (R4.5b step 3, docs/progress/renderer-simplification-plan.md): the procedural models the
//! draws make (the effects' planes, the selection and area-effect rings, the ground shadows' quad, the farm's, the
//! volcano's and the earthquake's meshes, rain and snow, the sky's) as renderer-owned meshes in a table of typed
//! generational ids, apart from the Graphics Engine's model manager (which now only loads models).
//!
//! A built model keeps what `GEModelManager::CreateModel` made of its counts (one frame, one material, one level of
//! detail, `polygons` triangles over `vertices` vertices, a vertex array with colours or without), the operations the
//! draws make on it (the mesh stored, a vertex moved, the normals and the bounding volumes computed, material 0's
//! ranges) and its draw state ([`ModelDrawState`]). Its draw is its [`LoadedModel`] in the [`super::model_store::ModelStore`] (a dynamic
//! entry, rebuilt when the model changed since), walked as every other model is.
//!
//! The geometry is `GEModel`'s (`crate::renderer::model_geom`), in the same `f32` order.

use ee_base::math::types::{Ge3DPoint, GeBoundingBox};

use crate::gfx::mesh::{
    EeGfxMeshTriangle, EeGfxMeshVertex, EE_GFX_MESH_COLOR, EE_GFX_MESH_COORD, EE_GFX_MESH_NORMAL, EE_GFX_MESH_OPACITY,
    EE_GFX_MESH_POINT,
};
use crate::renderer::model_geom;
use crate::renderer::vertex_color::{unit_to_byte, with_alpha, with_rgb};

use super::gltf_mesh::{LoadedMaterial, LoadedModel, LoadedNode, ModelBounds, IDENTITY_TRANSFORM};
use super::ids::{Id, Table};
use super::model_store::{ModelDrawState, ModelId};
use super::models::{MeshData, MeshHasher, MeshKey, MeshTable, ModelVertex};

/// The typed id of a [`BuiltModel`] in [`BuiltModels`].
pub type BuiltModelId = Id<BuiltModel>;

/// A change of a built model's reference count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CountChange {
    Reference,
    Dereference,
}

/// Reference counts changed by threads that do not hold the renderer. An effect starts and ends inside a simulation
/// tick, which holds the World: it must not wait there for the frame being drawn. The renderer applies the changes, in
/// their order, before its next use of the built models. A change to a model that is gone does nothing.
///
/// The effects' shared plane models are here too: an effect takes its plane and references it in one step.
#[derive(Debug, Default)]
pub struct BuiltCounts {
    shared: parking_lot::Mutex<SharedBuilt>,
    /// Whether changes wait: set with the lock held, so that the renderer, which looks before each of its uses, locks
    /// only for a change.
    waiting: std::sync::atomic::AtomicBool,
}

#[derive(Debug, Default)]
struct SharedBuilt {
    changes: Vec<(BuiltModelId, CountChange)>,
    ground_plane: Option<BuiltModelId>,
    standing_plane: Option<BuiltModelId>,
}

/// One of the effects' shared plane models.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectPlane {
    /// On the ground, facing up (0x4e8df4).
    Ground,
    /// Standing, facing -y (0x4e8df8, the 2D effects' quad).
    Standing,
}

impl EffectPlane {
    pub const ALL: [EffectPlane; 2] = [EffectPlane::Ground, EffectPlane::Standing];
}

impl SharedBuilt {
    fn plane(&mut self, plane: EffectPlane) -> &mut Option<BuiltModelId> {
        match plane {
            EffectPlane::Ground => &mut self.ground_plane,
            EffectPlane::Standing => &mut self.standing_plane,
        }
    }
}

impl BuiltCounts {
    fn add(&self, shared: &mut SharedBuilt, id: BuiltModelId, change: CountChange) {
        shared.changes.push((id, change));
        self.waiting.store(true, std::sync::atomic::Ordering::Release);
    }

    pub fn reference(&self, id: BuiltModelId) {
        self.add(&mut self.shared.lock(), id, CountChange::Reference);
    }

    pub fn dereference(&self, id: BuiltModelId) {
        self.add(&mut self.shared.lock(), id, CountChange::Dereference);
    }

    /// An effects' plane model (none before it is made).
    pub fn effect_plane(&self, plane: EffectPlane) -> Option<BuiltModelId> {
        *self.shared.lock().plane(plane)
    }

    /// The plane model replaced; returns the last one.
    pub fn set_effect_plane(&self, plane: EffectPlane, model: Option<BuiltModelId>) -> Option<BuiltModelId> {
        std::mem::replace(self.shared.lock().plane(plane), model)
    }

    /// An effects' plane model with a reference for the caller.
    pub fn reference_effect_plane(&self, plane: EffectPlane) -> Option<BuiltModelId> {
        let mut shared = self.shared.lock();
        let model = *shared.plane(plane);
        if let Some(id) = model {
            self.add(&mut shared, id, CountChange::Reference);
        }
        model
    }

    /// Applies the changes to `built`: the store entries of the models that went, to drop.
    #[must_use]
    pub(crate) fn apply(&self, built: &mut BuiltModels) -> Vec<ModelId> {
        if !self.waiting.load(std::sync::atomic::Ordering::Acquire) {
            return Vec::new();
        }
        let changes = {
            let mut shared = self.shared.lock();
            self.waiting.store(false, std::sync::atomic::Ordering::Relaxed);
            std::mem::take(&mut shared.changes)
        };
        let mut gone = Vec::new();
        for (id, change) in changes {
            match change {
                CountChange::Reference => built.reference(id),
                CountChange::Dereference => gone.extend(built.dereference(id)),
            }
        }
        gone
    }
}

/// What a model is made with: its triangles and its vertices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModelCounts {
    pub polygons: u32,
    pub vertices: u32,
}

/// A texture coordinate the scrolls move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TexAxis {
    U,
    V,
}

impl TexAxis {
    /// The coordinate's place in a vertex's (u, v).
    pub fn index(self) -> usize {
        match self {
            TexAxis::U => 0,
            TexAxis::V => 1,
        }
    }
}

/// One vertex of a built model: what `GEVertexArray` keeps of it (a vertex array without colours reads white).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct BuiltVertex {
    point: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    /// the packed ARGB colour (`GXVERTEX_STD_COLOR`'s; 0 as made, as the GE array's)
    color: u32,
}

impl BuiltVertex {
    fn bits(&self) -> [u32; 9] {
        let [x, y, z] = self.point.map(f32::to_bits);
        let [nx, ny, nz] = self.normal.map(f32::to_bits);
        let [u, v] = self.uv.map(f32::to_bits);
        [x, y, z, nx, ny, nz, u, v, self.color]
    }
}

/// Material 0's ranges (`GEMaterial`'s, LOD 0): white, opaque, untextured unless a draw sets otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct BuiltMaterial {
    polygon_start: u32,
    polygon_length: u32,
    vertex_start: u32,
    vertex_length: u32,
}

/// A model built in Rust (see the module's documentation).
#[derive(Debug)]
pub struct BuiltModel {
    /// the name it was made with (its mesh's key)
    name: Vec<u8>,
    /// a vertex array with colours and opacities (`CreateModel`'s flags 1), else without (reads white, opaque)
    colored: bool,
    vertices: Vec<BuiltVertex>,
    /// three per triangle
    indices: Vec<u16>,
    material: BuiltMaterial,
    /// the bounding volumes as `ComputeBoundingVolumes` left them (the unit box, the origin and 0 before)
    center: Ge3DPoint,
    radius: f32,
    bounds: GeBoundingBox,
    /// the references from outside (it goes at the dereference of its last one, or of none)
    references: u32,
    /// the draws' state of the model
    draw: ModelDrawState,
    /// bumped by every change of the mesh, the bounding volumes or the ranges: the draw rebuilds its [`LoadedModel`]
    /// when it moved since the last
    revision: u64,
    /// its entry in the model store and the revision it was built at
    synced: Option<(ModelId, u64)>,
    /// what the last kept scroll of each texture axis changed (u, v), put back by its restore
    kept: [Vec<f32>; 2],
}

impl BuiltModel {
    fn new(name: Vec<u8>, counts: ModelCounts, colored: bool) -> BuiltModel {
        let ModelCounts { polygons, vertices } = counts;
        BuiltModel {
            name,
            colored,
            vertices: vec![BuiltVertex::default(); vertices as usize],
            indices: vec![0; polygons as usize * 3],
            material: BuiltMaterial::default(),
            center: Ge3DPoint::default(),
            radius: 0.0,
            bounds: GeBoundingBox::new(Ge3DPoint::default(), Ge3DPoint::new(1.0, 1.0, 1.0)),
            references: 0,
            draw: ModelDrawState::default(),
            revision: 0,
            synced: None,
            kept: [Vec::new(), Vec::new()],
        }
    }

    fn points(&self) -> Vec<Ge3DPoint> {
        self.vertices.iter().map(|v| Ge3DPoint { x: v.point[0], y: v.point[1], z: v.point[2] }).collect()
    }

    /// What a draw uploads: the vertices (white without colours), the triangles.
    fn mesh_data(&self) -> MeshData {
        let white = !self.colored;
        let vertices = self
            .vertices
            .iter()
            .map(|v| ModelVertex {
                position: v.point,
                normal: v.normal,
                color: if white { 0xffff_ffff } else { v.color },
                uv: v.uv,
            })
            .collect();
        MeshData {
            vertex_count: self.vertices.len() as u32,
            frame_count: 1,
            vertices,
            indices: self.indices.clone(),
            lods: std::iter::once(0..self.indices.len() as u32).collect(),
        }
    }

    /// The mesh's key: the name, the counts and a hash of the vertices and triangles.
    fn mesh_key(&self, data: &MeshData) -> MeshKey {
        let mut hasher = MeshHasher::default();
        for v in &data.vertices {
            for &f in v.position.iter().chain(&v.normal).chain(&v.uv) {
                hasher.write_f32(f);
            }
            hasher.write_u32(v.color);
        }
        for &i in &data.indices {
            hasher.write_u16(i);
        }
        MeshKey {
            name: self.name.clone(),
            path: Vec::new(),
            vertices: data.vertex_count,
            frames: 1,
            polygons: (self.indices.len() / 3) as u32,
            content_hash: hasher.finish(),
        }
    }
}

/// The renderer's table of built models.
#[derive(Default)]
pub struct BuiltModels {
    models: Table<BuiltModel>,
}

impl BuiltModels {
    /// `CreateModel(polygons, vertices, 1 material, 0 tag points, 1 frame, 0 sub-models, name, flags)`: a vertex
    /// array with colours for `colored` (flags 1). No reference is taken.
    pub fn create(&mut self, counts: ModelCounts, name: &str, colored: bool) -> BuiltModelId {
        self.models.insert(BuiltModel::new(name.as_bytes().to_vec(), counts, colored))
    }

    /// `Reference`: a reference from outside.
    pub fn reference(&mut self, id: BuiltModelId) {
        if let Some(m) = self.models.get_mut(id) {
            m.references += 1;
        }
    }

    /// `Dereference`: the model goes at the dereference of its last reference (or of none); its store entry, to drop.
    pub fn dereference(&mut self, id: BuiltModelId) -> Option<ModelId> {
        let m = self.models.get_mut(id)?;
        if m.references > 1 {
            m.references -= 1;
            return None;
        }
        self.models.remove(id)?.synced.map(|(model, _)| model)
    }

    /// Whether `id` is a live model.
    pub fn contains(&self, id: BuiltModelId) -> bool {
        self.models.get(id).is_some()
    }

    /// The revision of `id` moved on: its draw rebuilds.
    fn changed(&mut self, id: BuiltModelId) {
        if let Some(m) = self.models.get_mut(id) {
            m.revision += 1;
        }
    }

    /// `EEEffectMesh::Store`: a built mesh's set values into the vertices (colours and opacities only where the
    /// vertices have them, packed as `GEVertexArray` packs them) and the triangles (16-bit, as the polygon array's);
    /// a value past the arrays is dropped. A store of what the model has already is no change: the units' area rings
    /// are stored again for every unit, most of them alike.
    pub fn store_mesh(&mut self, id: BuiltModelId, vertices: &[EeGfxMeshVertex], triangles: &[EeGfxMeshTriangle]) {
        let Some(m) = self.models.get_mut(id) else { return };
        let colored = m.colored;
        let mut changed = false;
        for (v, stored) in vertices.iter().zip(m.vertices.iter_mut()) {
            let mut new = *stored;
            let out = &mut new;
            if v.set & EE_GFX_MESH_POINT != 0 {
                out.point = [v.point.x, v.point.y, v.point.z];
            }
            if v.set & EE_GFX_MESH_NORMAL != 0 {
                out.normal = [v.normal.x, v.normal.y, v.normal.z];
            }
            if v.set & EE_GFX_MESH_COORD != 0 {
                out.uv = [v.coord.u, v.coord.v];
            }
            if colored && v.set & EE_GFX_MESH_COLOR != 0 {
                out.color = with_rgb(out.color, [v.color.red, v.color.green, v.color.blue].map(unit_to_byte));
            }
            if colored && v.set & EE_GFX_MESH_OPACITY != 0 {
                out.color = with_alpha(out.color, unit_to_byte(v.opacity));
            }
            // (by its bits: a NaN is not another value each time, and 0 and -0 are two)
            if new.bits() != stored.bits() {
                *stored = new;
                changed = true;
            }
        }
        for (t, out) in triangles.iter().zip(m.indices.as_chunks_mut::<3>().0) {
            if t.set != 0 {
                let new = t.v.map(|i| i as u16);
                changed |= *out != new;
                *out = new;
            }
        }
        if changed {
            self.changed(id);
        }
    }

    /// Material 0's ranges: polygons from 0, vertices from 0.
    pub fn material_ranges(&mut self, id: BuiltModelId, polygons: u32, vertices: u32) {
        let Some(m) = self.models.get_mut(id) else { return };
        m.material =
            BuiltMaterial { polygon_start: 0, polygon_length: polygons, vertex_start: 0, vertex_length: vertices };
        self.changed(id);
    }

    /// The vertex count (0 for a stale model).
    pub fn vertex_count(&self, id: BuiltModelId) -> u32 {
        self.models.get(id).map_or(0, |m| m.vertices.len() as u32)
    }

    /// `GetPoint(index)` (the origin past the vertices or for a stale model).
    pub fn vertex_point(&self, id: BuiltModelId, index: u32) -> Ge3DPoint {
        let p = self.models.get(id).and_then(|m| m.vertices.get(index as usize)).map_or([0.0; 3], |v| v.point);
        Ge3DPoint { x: p[0], y: p[1], z: p[2] }
    }

    /// `SetPoint(point, index)` (none past the vertices).
    pub fn set_vertex_point(&mut self, id: BuiltModelId, index: u32, p: &Ge3DPoint) {
        let Some(v) = self.models.get_mut(id).and_then(|m| m.vertices.get_mut(index as usize)) else { return };
        v.point = [p.x, p.y, p.z];
        self.changed(id);
    }

    /// `ComputeBoundingVolumes`: the box, the centre (the box's) and the radius about it.
    pub fn compute_bounds(&mut self, id: BuiltModelId) {
        let Some(m) = self.models.get_mut(id) else { return };
        let points = m.points();
        m.bounds = model_geom::frame_box(&points);
        m.center = model_geom::center(std::slice::from_ref(&m.bounds));
        m.radius = model_geom::radius(m.center, &points);
        self.changed(id);
    }

    /// `ComputeModelNormals`: the vertex normals from the triangles.
    pub fn compute_normals(&mut self, id: BuiltModelId) {
        let Some(m) = self.models.get_mut(id) else { return };
        let points = m.points();
        if points.is_empty() {
            return;
        }
        let indices: Vec<u32> = m.indices.iter().map(|&i| u32::from(i)).collect();
        let normals = model_geom::vertex_normals(&points, &indices);
        for (j, v) in m.vertices.iter_mut().enumerate() {
            let n = normals.get(j).copied().unwrap_or_default();
            v.normal = [n.x, n.y, n.z];
        }
        self.changed(id);
    }

    /// Every vertex's texture coordinate `axis` moved by `delta`; with `keep`, the old values kept for
    /// [`Self::restore`].
    pub fn scroll(&mut self, id: BuiltModelId, axis: TexAxis, delta: f32, keep: bool) {
        let which = axis.index();
        let Some(m) = self.models.get_mut(id) else { return };
        let old = m
            .vertices
            .iter_mut()
            .map(|v| {
                let old = v.uv[which];
                v.uv[which] = old + delta;
                old
            })
            .collect();
        if keep {
            m.kept[which] = old;
        }
        self.changed(id);
    }

    /// The texture coordinates `axis` put back to what the last kept [`Self::scroll`] changed.
    pub fn restore(&mut self, id: BuiltModelId, axis: TexAxis) {
        let which = axis.index();
        let Some(m) = self.models.get_mut(id) else { return };
        for (v, &k) in m.vertices.iter_mut().zip(&m.kept[which]) {
            v.uv[which] = k;
        }
        self.changed(id);
    }

    /// `f` on the draw state a setter on `id` writes. None for a stale model.
    pub fn with_draw<R>(&mut self, id: BuiltModelId, f: impl FnOnce(&mut ModelDrawState) -> R) -> Option<R> {
        Some(f(&mut self.models.get_mut(id)?.draw))
    }

    /// A model's store entry as its last draw left it (None: none yet, or a stale model).
    pub fn entry(&self, id: BuiltModelId) -> Option<ModelId> {
        self.models.get(id)?.synced.map(|(model, _)| model)
    }

    /// A model's store entry when it was built at the model's revision (None: none, or a change since).
    pub fn current_entry(&self, id: BuiltModelId) -> Option<ModelId> {
        let m = self.models.get(id)?;
        m.synced.filter(|&(_, at)| at == m.revision).map(|(model, _)| model)
    }

    /// The model as its draw walks it, its mesh in `meshes` (made there when new). None for a stale model.
    pub fn loaded(&self, id: BuiltModelId, meshes: &mut MeshTable) -> Option<LoadedModel> {
        let m = self.models.get(id)?;
        let data = m.mesh_data();
        let key = m.mesh_key(&data);
        let mesh = meshes.id(key.clone(), || data);
        let lods = meshes.get(mesh).map(|e| e.lods.clone()).unwrap_or_default();
        let material = LoadedMaterial {
            lod_ranges: vec![(m.material.polygon_start, m.material.polygon_length)],
            vertex_start: m.material.vertex_start,
            vertex_count: m.material.vertex_length,
            ..LoadedMaterial::default()
        };
        let b = m.bounds;
        let p = |p: Ge3DPoint| [p.x, p.y, p.z];
        let root = LoadedNode {
            mesh,
            name: key.name.clone(),
            key,
            center: p(m.center),
            frame_radii: vec![m.radius],
            frame_boxes: vec![ModelBounds { min: p(b.bottom_left_front), max: p(b.top_right_back) }],
            internal_transforms: vec![IDENTITY_TRANSFORM],
            lods,
            materials: vec![material],
            frame_count: 1,
            vertex_count: m.vertices.len() as u32,
            sub_models: Vec::new(),
        };
        Some(LoadedModel { root })
    }

    /// The store entry `model` holds the model at its revision now.
    pub fn set_entry(&mut self, id: BuiltModelId, model: ModelId) {
        if let Some(m) = self.models.get_mut(id) {
            m.synced = Some((model, m.revision));
        }
    }

    /// A model's draw state replaced by `draw` (a draw that gives the whole state: the command arrow's).
    pub fn set_draw_state(&mut self, id: BuiltModelId, draw: ModelDrawState) {
        if let Some(m) = self.models.get_mut(id) {
            m.draw = draw;
        }
    }

    /// A model's draw state (None for a stale model).
    pub fn draw_state(&self, id: BuiltModelId) -> Option<&ModelDrawState> {
        Some(&self.models.get(id)?.draw)
    }

    /// The tests' view of a model: its name, points, normals, opacities and triangles.
    #[cfg(test)]
    pub fn view(&self, id: BuiltModelId) -> Option<BuiltView> {
        let m = self.models.get(id)?;
        Some(BuiltView {
            name: String::from_utf8_lossy(&m.name).into_owned(),
            points: m.points(),
            uvs: m.vertices.iter().map(|v| v.uv).collect(),
            normals: m
                .vertices
                .iter()
                .map(|v| ee_base::math::types::GeVector::new(v.normal[0], v.normal[1], v.normal[2]))
                .collect(),
            opacities: m
                .vertices
                .iter()
                .map(|v| if m.colored { (v.color >> 24) as f32 / 255.0 } else { 1.0 })
                .collect(),
            triangles: m.indices.as_chunks::<3>().0.iter().map(|t| t.map(u32::from)).collect(),
            references: m.references,
        })
    }

    /// The number of live models.
    pub fn len(&self) -> usize {
        self.models.len()
    }

    pub fn is_empty(&self) -> bool {
        self.models.is_empty()
    }
}

/// What the tests read of a built model ([`BuiltModels::view`]).
#[cfg(test)]
#[derive(Clone, Debug, PartialEq)]
pub struct BuiltView {
    pub name: String,
    pub points: Vec<Ge3DPoint>,
    pub uvs: Vec<[f32; 2]>,
    pub normals: Vec<ee_base::math::types::GeVector>,
    pub opacities: Vec<f32>,
    pub triangles: Vec<[u32; 3]>,
    pub references: u32,
}

#[cfg(test)]
#[path = "built_models_tests.rs"]
mod tests;
