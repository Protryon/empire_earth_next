//! Direct glTF 2.0 / GLB -> [`MeshTable`] loading (R4.1, `docs/progress/renderer-simplification-plan.md`).
//!
//! Decodes `.glb` / `.gltf` assets via [`crate::openformats`] into [`MeshData`] and [`MeshKey`] entries inside
//! [`MeshTable`] without routing mesh geometry through `GEModel` or `dx7/draw_ffi::ge_mesh_data`.
//!
//! The [`MeshKey`] content hash and vertex/index layouts match `ge_mesh_key` / `ge_mesh_data` bit-for-bit (including
//! shared frames and per-LOD index ranges), so models preloaded directly from glTF hit [`MeshTable`] on their first
//! draw while the classic fallback stays intact through R4.4.

use std::ops::Range;

use ee_base::png::Failure;

use super::models::{MeshData, MeshHasher, MeshId, MeshKey, MeshTable, ModelVertex};
use crate::ge::model_store::{CemModel, SharedFrames};
use crate::openformats::find::{find_model, OpenFormatHost};
use crate::openformats::{gltf_to_model, Resolver};

/// Material metadata decoded from a glTF model node (matching `CemMaterial` values).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadedMaterial {
    pub name: Vec<u8>,
    pub texture_filename: Vec<u8>,
    pub texture_index: u32,
    /// Per-LOD `(polygon_start, polygon_length)` triangle ranges.
    pub lod_ranges: Vec<(u32, u32)>,
    pub vertex_start: u32,
    pub vertex_count: u32,
}

/// One node of a glTF model hierarchy loaded into [`MeshTable`].
#[derive(Clone, Debug, PartialEq)]
pub struct LoadedNode {
    pub mesh: MeshId,
    pub key: MeshKey,
    pub name: Vec<u8>,
    pub center: [f32; 3],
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

    /// Total number of meshes in this subtree (self plus all descendants).
    pub fn mesh_count(&self) -> usize {
        1 + self.sub_models.iter().map(LoadedNode::mesh_count).sum::<usize>()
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
pub fn parse_materials(model: &CemModel, lod_count: u32) -> Vec<LoadedMaterial> {
    let lods = lod_count as usize;
    model
        .materials
        .iter()
        .map(|mat| {
            let texture_index = mat.values.first().copied().unwrap_or(0);
            let mut lod_ranges = Vec::with_capacity(lods);
            for lod in 0..lods {
                let start = mat.values.get(1 + lod * 2).copied().unwrap_or(0);
                let len = mat.values.get(2 + lod * 2).copied().unwrap_or(0);
                lod_ranges.push((start, len));
            }
            let vertex_start = mat.values.get(1 + 2 * lods).copied().unwrap_or(0);
            let vertex_count = mat.values.get(2 + 2 * lods).copied().unwrap_or(0);
            LoadedMaterial {
                name: mat.name.clone(),
                texture_filename: mat.texture_filename.clone(),
                texture_index,
                lod_ranges,
                vertex_start,
                vertex_count,
            }
        })
        .collect()
}

/// Converts one [`CemModel`] node directly into its [`MeshKey`] and [`MeshData`].
///
/// Mirrors `EeGeModel::allocate(0, shared)` + `EeGeModel::store_loaded` and `ge_mesh_key` / `ge_mesh_data` exactly:
/// - non-shared frames allocate their own `Standard` vertex buffers (white `0xffff_ffff` colour);
/// - shared frames alias the vertex buffer at `(offset as u32).wrapping_add(frame)`;
/// - each frame writes into `frame.target`'s vertex buffer;
/// - LOD 0 has `polygon_count * 3` `u16` indices; later LODs have `created * 3` `u16` indices when present.
pub fn cem_to_mesh(model: &CemModel, path: &[u32], shared: &[(u32, i32)]) -> Option<(MeshKey, MeshData)> {
    let counts = model.counts?;
    let vertex_count = counts.vertex;
    let frame_count = counts.frame;
    let polygon_count = counts.polygon;
    let lod_count = counts.lod;
    let material_count = counts.material;

    let mut center = [0.0f32; 3];
    for (dst, &src) in center.iter_mut().zip(&model.center) {
        *dst = src;
    }

    // 1. Frame slot allocation matching `EeGeModel::allocate(0, shared)`.
    let mut sorted = shared.to_vec();
    sorted.sort_by_key(|e| e.0);
    sorted.dedup_by_key(|e| e.0);

    let default_std = ModelVertex { position: [0.0; 3], normal: [0.0; 3], color: 0xffff_ffff, uv: [0.0; 2] };
    let mut slots: Vec<Vec<ModelVertex>> = Vec::new();
    let mut frame_slot: Vec<Option<usize>> = vec![None; frame_count as usize];
    for i in 0..frame_count {
        if sorted.binary_search_by_key(&i, |e| e.0).is_err() {
            let slot_idx = slots.len();
            slots.push(vec![default_std; vertex_count as usize]);
            frame_slot[i as usize] = Some(slot_idx);
        }
    }
    for &(i, offset) in &sorted {
        if i >= frame_count {
            continue;
        }
        let source = (offset as u32).wrapping_add(i);
        frame_slot[i as usize] = frame_slot.get(source as usize).copied().flatten();
    }

    // 2. Populate frame vertices matching `EeGeModel::store_loaded`.
    for i in 0..frame_count {
        let Some(frame) = model.frames.get(i as usize) else { continue };
        let Some(slot_idx) = frame_slot.get(frame.target as usize).copied().flatten() else { continue };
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
    let mut vertices = Vec::with_capacity(vertex_count as usize * frame_count as usize);
    for slot in &frame_slot {
        match *slot {
            Some(si) => vertices.extend_from_slice(&slots[si]),
            None => vertices.resize(vertices.len() + vertex_count as usize, ModelVertex::default()),
        }
    }

    // 4. Build per-LOD index ranges matching `EeGeModel::allocate` + `store_loaded`.
    let mut indices = Vec::new();
    let mut lods = Vec::with_capacity(lod_count as usize);
    for lod_idx in 0..lod_count {
        let start = indices.len() as u32;
        if let Some(lod) = model.lods.get(lod_idx as usize) {
            let tri_count = if lod_idx == 0 { Some(polygon_count) } else { lod.created };
            if let Some(tris) = tri_count {
                let len = (tris as usize).saturating_mul(3);
                let mut lod_indices = vec![0u16; len];
                for (dst, &src) in lod_indices.iter_mut().zip(&lod.indices) {
                    *dst = src as u16;
                }
                indices.extend_from_slice(&lod_indices);
            }
        }
        lods.push(start..indices.len() as u32);
    }

    // 5. Compute `MeshKey` content hash matching `dx7::draw_ffi::ge_mesh_key`.
    let mut hasher = MeshHasher::default();
    for c in center {
        hasher.write_f32(c);
    }
    hasher.write_u32(lod_count);
    hasher.write_u32(material_count);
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
        vertices: vertex_count,
        frames: frame_count,
        polygons: polygon_count,
        content_hash: hasher.finish(),
    };
    let data = MeshData { vertex_count, frame_count, vertices, indices, lods };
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
    let mut center = [0.0f32; 3];
    for (dst, &src) in center.iter_mut().zip(&model.center) {
        *dst = src;
    }
    let materials = parse_materials(model, counts.lod);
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
        lods,
        materials,
        frame_count: counts.frame,
        vertex_count: counts.vertex,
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

    /// Looks up `<name>.glb` / `<name>.gltf` via an [`OpenFormatHost`] and loads the decoded hierarchy straight into
    /// this table.
    pub fn load_gltf_from_host<H: OpenFormatHost>(
        &mut self,
        host: &H,
        name: &[u8],
        shared: &[(u32, i32)],
    ) -> (i32, Option<LoadedModel>) {
        let (status, model) = find_model(host, name, shared);
        let loaded = model.and_then(|cem| self.load_cem_model(&cem, shared));
        (status, loaded)
    }
}
