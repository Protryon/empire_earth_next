//! Direct glTF 2.0 / GLB -> [`MeshTable`] loading (R4.1, `docs/progress/renderer-simplification-plan.md`).
//!
//! Decodes `.glb` / `.gltf` assets via [`crate::openformats`] into [`MeshData`] and [`MeshKey`] entries inside
//! [`MeshTable`] without routing mesh geometry through the model cache's meshes.
//!
//! The [`MeshKey`] content hash and vertex/index layouts match the model cache's `NodeMesh::key` / `NodeMesh::data`
//! bit-for-bit (including shared frames and per-LOD index ranges), so static models preloaded directly from glTF hit
//! [`MeshTable`] and [`super::model_store::ModelStore`] on their first draw.

use std::ops::Range;

use ee_base::png::Failure;

use super::models::{MeshData, MeshHasher, MeshId, MeshKey, MeshTable, ModelVertex};
use super::textures::MaterialTexture;
use crate::openformats::{gltf_to_model, Resolver};
use ee_sim::geom::model_store::{CemModel, SharedFrames};

/// Identity 4x4 transform matrix (rows, column vectors).
pub const IDENTITY_TRANSFORM: [[f32; 4]; 4] =
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// Axis-aligned bounding box in model-local space (`min` = bottom-left-front, `max` = top-right-back).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelBounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl ModelBounds {
    /// Unit bounding box `[0..1]^3`, matching `GEBoundingBox()`'s default constructor.
    pub const UNIT: Self = Self { min: [0.0; 3], max: [1.0; 3] };
}

impl Default for ModelBounds {
    fn default() -> Self {
        Self::UNIT
    }
}

/// Material metadata decoded from a glTF model node (matching `CemMaterial` values and renderer material properties).
#[derive(Clone, Debug, PartialEq)]
pub struct LoadedMaterial {
    pub name: Vec<u8>,
    pub texture_filename: Vec<u8>,
    pub texture_index: u32,
    /// Per-LOD `(polygon_start, polygon_length)` triangle ranges.
    pub lod_ranges: Vec<(u32, u32)>,
    pub vertex_start: u32,
    pub vertex_count: u32,
    /// The texture the material shows unless a draw sets another (an animated texture of
    /// [`super::textures::AnimatedTextures`], sampled with its own stage).
    pub texture: Option<MaterialTexture>,
    /// Material diffuse & ambient RGB colour (default white `[1.0; 3]`).
    pub diffuse: [f32; 3],
    /// Material opacity (default `1.0`).
    pub opacity: f32,
    /// Material specular RGB colour (default `[0.0; 3]`).
    pub specular: [f32; 3],
    /// Material specular power (default `0.0`).
    pub specular_power: f32,
}

impl Default for LoadedMaterial {
    fn default() -> Self {
        Self {
            name: Vec::new(),
            texture_filename: Vec::new(),
            texture_index: 0,
            lod_ranges: Vec::new(),
            vertex_start: 0,
            vertex_count: 0,
            texture: None,
            diffuse: [1.0; 3],
            opacity: 1.0,
            specular: [0.0; 3],
            specular_power: 0.0,
        }
    }
}

impl LoadedMaterial {
    /// `(polygon_start, polygon_length)` for `lod`, or `(0, 0)` when out of range.
    pub fn lod_range(&self, lod: u32) -> (u32, u32) {
        self.lod_ranges.get(lod as usize).copied().unwrap_or((0, 0))
    }
}

/// One node of a glTF model hierarchy loaded into [`MeshTable`].
#[derive(Clone, Debug, PartialEq)]
pub struct LoadedNode {
    pub mesh: MeshId,
    pub key: MeshKey,
    pub name: Vec<u8>,
    pub center: [f32; 3],
    /// Per-frame bounding radius about `center`.
    pub frame_radii: Vec<f32>,
    /// Per-frame local-space bounding box.
    pub frame_boxes: Vec<ModelBounds>,
    /// Per-frame internal transform (rows, column vectors).
    pub internal_transforms: Vec<[[f32; 4]; 4]>,
    pub lods: Vec<Range<u32>>,
    pub materials: Vec<LoadedMaterial>,
    pub frame_count: u32,
    pub vertex_count: u32,
    pub sub_models: Vec<LoadedNode>,
}

impl LoadedNode {
    /// Looks up a descendant node by its sub-model index path (`&[]` returns `self`).
    pub fn node_at(&self, path: &[u32]) -> Option<&LoadedNode> {
        let mut cur = self;
        for &idx in path {
            cur = cur.sub_models.get(idx as usize)?;
        }
        Some(cur)
    }

    /// [`LoadedNode::node_at`], mutable.
    pub fn node_at_mut(&mut self, path: &[u32]) -> Option<&mut LoadedNode> {
        let mut cur = self;
        for &idx in path {
            cur = cur.sub_models.get_mut(idx as usize)?;
        }
        Some(cur)
    }

    /// Total number of meshes in this subtree (self plus all descendants).
    pub fn mesh_count(&self) -> usize {
        1 + self.sub_models.iter().map(LoadedNode::mesh_count).sum::<usize>()
    }

    /// Bounding radius of `frame` (or `0.0` if out of range).
    pub fn frame_radius(&self, frame: u32) -> f32 {
        self.frame_radii.get(frame as usize).copied().unwrap_or(0.0)
    }

    /// Local bounding box of `frame` (or [`ModelBounds::UNIT`] if out of range).
    pub fn frame_box(&self, frame: u32) -> ModelBounds {
        self.frame_boxes.get(frame as usize).copied().unwrap_or(ModelBounds::UNIT)
    }

    /// Internal transform of `frame` (or [`IDENTITY_TRANSFORM`] if out of range).
    pub fn internal_transform(&self, frame: u32) -> [[f32; 4]; 4] {
        self.internal_transforms.get(frame as usize).copied().unwrap_or(IDENTITY_TRANSFORM)
    }
}

/// A complete glTF model hierarchy loaded directly into [`MeshTable`].
#[derive(Clone, Debug, PartialEq)]
pub struct LoadedModel {
    pub root: LoadedNode,
}

impl LoadedModel {
    /// Looks up a node by its sub-model index path (`&[]` returns the root).
    pub fn node_at(&self, path: &[u32]) -> Option<&LoadedNode> {
        self.root.node_at(path)
    }

    /// Total number of meshes loaded across the hierarchy.
    pub fn mesh_count(&self) -> usize {
        self.root.mesh_count()
    }
}

/// Decodes a `CemModel`'s material metadata (texture index, per-LOD polygon ranges, vertex range).
pub fn parse_materials(model: &CemModel, lod_count: usize) -> Vec<LoadedMaterial> {
    model
        .materials
        .iter()
        .map(|mat| {
            let mut lod_ranges = vec![(0, 0); lod_count];
            for (range, &value) in lod_ranges.iter_mut().zip(&mat.lod_ranges) {
                *range = value;
            }
            LoadedMaterial {
                name: mat.name.clone(),
                texture_filename: mat.texture_filename.clone(),
                texture_index: mat.texture_index,
                lod_ranges,
                vertex_start: mat.vertex_start,
                vertex_count: mat.vertex_count,
                ..LoadedMaterial::default()
            }
        })
        .collect()
}

/// Converts one [`CemModel`] node directly into its [`MeshKey`] and [`MeshData`].
///
/// Mirrors the model cache's `NodeMesh::store` and `NodeMesh::key` / `NodeMesh::data` exactly:
/// - non-shared frames allocate their own `Standard` vertex buffers (white `0xffff_ffff` colour);
/// - shared frames alias the vertex buffer at `(offset as u32).wrapping_add(frame)`;
/// - each frame writes into `frame.target`'s vertex buffer;
/// - LOD 0 has `polygon_count * 3` `u16` indices; later LODs have `created * 3` `u16` indices when present.
pub fn cem_to_mesh(model: &CemModel, path: &[u32], shared: &[(u32, i32)]) -> Option<(MeshKey, MeshData)> {
    let counts = model.counts?;
    // the mesh key and data keep the GE's 32-bit counts (the key's hash writes them as such)
    let vertex_count = counts.vertex;
    let frame_count = counts.frame;
    let polygon_count = counts.polygon;
    let lod_count = counts.lod;
    let material_count = counts.material;

    let center = [model.center.x, model.center.y, model.center.z];

    // 1. Frame slot allocation matching `NodeMesh::store`.
    let mut sorted = shared.to_vec();
    sorted.sort_by_key(|e| e.0);
    sorted.dedup_by_key(|e| e.0);

    let default_std = ModelVertex { position: [0.0; 3], normal: [0.0; 3], color: 0xffff_ffff, uv: [0.0; 2] };
    let mut slots: Vec<Vec<ModelVertex>> = Vec::new();
    let mut frame_slot: Vec<Option<usize>> = vec![None; frame_count];
    for (i, slot) in frame_slot.iter_mut().enumerate() {
        if sorted.binary_search_by_key(&(i as u32), |e| e.0).is_err() {
            *slot = Some(slots.len());
            slots.push(vec![default_std; vertex_count]);
        }
    }
    for &(i, offset) in &sorted {
        if i as usize >= frame_count {
            continue;
        }
        let source = (offset as u32).wrapping_add(i);
        frame_slot[i as usize] = frame_slot.get(source as usize).copied().flatten();
    }

    // 2. Populate frame vertices matching `NodeMesh::store`.
    for frame in model.frames.iter().take(frame_count) {
        let Some(slot_idx) = frame_slot.get(frame.target).copied().flatten() else { continue };
        let verts = &mut slots[slot_idx];
        for (k, p) in frame.points.iter().enumerate() {
            if let Some(v) = verts.get_mut(k) {
                v.position = [p.x, p.y, p.z];
            }
        }
        for (k, n) in frame.normals.iter().enumerate() {
            if let Some(v) = verts.get_mut(k) {
                v.normal = [n.x, n.y, n.z];
            }
        }
        for (k, uv) in frame.uvs.iter().enumerate() {
            if let Some(v) = verts.get_mut(k) {
                v.uv = *uv;
            }
        }
    }

    // 3. Flatten per-frame vertices into `MeshData::vertices`.
    let mut vertices = Vec::with_capacity(vertex_count * frame_count);
    for slot in &frame_slot {
        match *slot {
            Some(si) => vertices.extend_from_slice(&slots[si]),
            None => vertices.resize(vertices.len() + vertex_count, ModelVertex::default()),
        }
    }

    // 4. Build per-LOD index ranges matching `NodeMesh::store`.
    let mut indices = Vec::new();
    let mut lods = Vec::with_capacity(lod_count);
    for lod_idx in 0..lod_count {
        let start = indices.len() as u32;
        if let Some(lod) = model.lods.get(lod_idx) {
            let tri_count = if lod_idx == 0 { Some(polygon_count) } else { lod.created };
            if let Some(tris) = tri_count {
                let len = tris.saturating_mul(3);
                let mut lod_indices = vec![0u16; len];
                for (dst, &src) in lod_indices.iter_mut().zip(&lod.indices) {
                    *dst = src as u16;
                }
                indices.extend_from_slice(&lod_indices);
            }
        }
        lods.push(start..indices.len() as u32);
    }

    // 5. Compute `MeshKey` content hash matching `NodeMesh::key`.
    let mut hasher = MeshHasher::default();
    for c in center {
        hasher.write_f32(c);
    }
    hasher.write_u32(lod_count as u32);
    hasher.write_u32(material_count as u32);
    if let Some(Some(si)) = frame_slot.first() {
        hasher.write_u32(0); // Standard vertex array
        for v in &slots[*si] {
            hasher.write_f32(v.position[0]);
            hasher.write_f32(v.position[1]);
            hasher.write_f32(v.position[2]);
            hasher.write_f32(v.normal[0]);
            hasher.write_f32(v.normal[1]);
            hasher.write_f32(v.normal[2]);
            hasher.write_f32(v.uv[0]);
            hasher.write_f32(v.uv[1]);
        }
    }
    if let Some(lod0) = lods.first() {
        for &idx in &indices[lod0.start as usize..lod0.end as usize] {
            hasher.write_u16(idx);
        }
    }

    let key = MeshKey {
        name: model.name.clone(),
        path: path.to_vec(),
        vertices: vertex_count as u32,
        frames: frame_count as u32,
        polygons: polygon_count as u32,
        content_hash: hasher.finish(),
    };
    let data = MeshData { vertex_count: vertex_count as u32, frame_count: frame_count as u32, vertices, indices, lods };
    Some((key, data))
}

fn load_cem_node(
    table: &mut MeshTable,
    model: &CemModel,
    path: &mut Vec<u32>,
    shared: &[(u32, i32)],
) -> Option<LoadedNode> {
    let counts = model.counts?;
    let (key, data) = cem_to_mesh(model, path, shared)?;
    let lods = data.lods.clone();
    let mesh = table.id(key.clone(), || data);
    let center = [model.center.x, model.center.y, model.center.z];
    let materials = parse_materials(model, counts.lod);
    let mut frame_radii = vec![0.0f32; counts.frame];
    let mut frame_boxes = vec![ModelBounds::UNIT; counts.frame];
    let mut internal_transforms = vec![IDENTITY_TRANSFORM; counts.frame];
    for (i, frame) in model.frames.iter().enumerate().take(counts.frame) {
        frame_radii[i] = frame.radius;
        internal_transforms[i] = frame.transform.m;
        let [min, max] = frame.bbox;
        frame_boxes[i].min = [min.x, min.y, min.z];
        frame_boxes[i].max = [max.x, max.y, max.z];
    }
    let mut sub_models = Vec::with_capacity(model.sub_models.len());
    for (i, sub) in model.sub_models.iter().enumerate() {
        path.push(i as u32);
        if let Some(node) = load_cem_node(table, sub, path, shared) {
            sub_models.push(node);
        }
        path.pop();
    }
    Some(LoadedNode {
        mesh,
        key,
        name: model.name.clone(),
        center,
        frame_radii,
        frame_boxes,
        internal_transforms,
        lods,
        materials,
        frame_count: counts.frame as u32,
        vertex_count: counts.vertex as u32,
        sub_models,
    })
}

impl MeshTable {
    /// Loads a decoded [`CemModel`] hierarchy (root and all sub-models) directly into this table.
    pub fn load_cem_model(&mut self, model: &CemModel, shared: &[(u32, i32)]) -> Option<LoadedModel> {
        let mut path = Vec::new();
        let root = load_cem_node(self, model, &mut path, shared)?;
        Some(LoadedModel { root })
    }

    /// Decodes raw `.glb` or `.gltf` bytes via [`crate::openformats::gltf_to_model`] and loads the full hierarchy
    /// straight into this table.
    pub fn load_gltf(
        &mut self,
        input: &[u8],
        resolve: Option<&mut Resolver>,
        shared: &[(u32, i32)],
    ) -> Result<LoadedModel, Failure> {
        let cem = gltf_to_model(input, resolve, SharedFrames(shared))?;
        self.load_cem_model(&cem, shared).ok_or_else(|| Failure(b"decoded model has no geometry".to_vec()))
    }
}
