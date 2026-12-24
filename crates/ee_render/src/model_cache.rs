//! The loaded models' cache (R4.5b step 6): what `GEModelManager` and `GEModel` were, whole in Rust. A load finds a
//! model's file, stores its meshes and its record ([`ModelInfo`]), one node per model and
//! sub-model, and caches the root by name; the records that hold a model keep its [`ModelHandle`] (no address). The
//! references keep the original's counting: the cache holds one on each root and a parent one on each sub-model, and
//! a root goes when its last outside reference is given back ([`ModelCache::dereference`]).
//!
//! What the draws need of a node is here too: its meshes (the draws build the renderer's model from them, frame 0 as
//! its root's draw state's vertex edits show it), its root's draw state and the renderer entries its draws made.
//!
//! The models a unit is hit by are the simulation's own ([`ee_sim::geom::catalog`]); nothing here reaches them.
//!
//! **Locks.** Acquire the model table before the draw map when both are needed, and either before the texture library's.
//! Release both before calling the graphics system. Loads have their own lock.

use crate::model_table::ModelTable;
use std::sync::Arc;

use ee_sim::geom::catalog::ModelCatalog;
use ee_sim::geom::graphic::ModelKey;
use ee_sim::geom::model_handle::ModelHandle;
use parking_lot::{Mutex, RwLock};
use rustc_hash::{FxBuildHasher, FxHashMap};

use crate::openformats::model_info::ModelInfo;
use crate::renderer::gltf_mesh::{LoadedMaterial, LoadedNode, ModelBounds};
use crate::renderer::model_store::{ModelDrawState, ModelId, VertexEdit};
use crate::renderer::models::{MeshData, MeshHasher, MeshKey, MeshTable, ModelVertex};
use ee_sim::geom::model_store::{CemModel, Counts};

/// One loaded vertex (a standard vertex array's: no colour of its own).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Vertex {
    point: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
}

/// A node's meshes as its load stored them (never written after: the draws' edits are their draw state's).
#[derive(Debug, Default, PartialEq)]
pub struct NodeMesh {
    vertex_count: u32,
    polygon_count: u32,
    lod_count: u32,
    /// Each frame's vertex array: an index into `arrays` (a shared frame its source's; none where its source has
    /// none).
    frames: Vec<Option<usize>>,
    arrays: Vec<Vec<Vertex>>,
    /// Each level of detail's triangle indices, three per polygon (none where the file made none).
    lods: Vec<Option<Vec<u16>>>,
}

/// A draw-state vertex edit's point and texture coordinate for vertex `i` (`None` where the edit leaves it).
fn edited(edit: Option<&VertexEdit>, i: usize) -> (Option<[f32; 3]>, Option<[f32; 2]>) {
    let Some(e) = edit else { return (None, None) };
    let shown = &e.shown;
    (shown.points.as_ref().and_then(|p| p.get(i).copied()), shown.uvs.as_ref().and_then(|u| u.get(i).copied()))
}

impl NodeMesh {
    /// `AllocateInternalData` + `StoreLoaded`'s arrays: a vertex array per frame not shared (a shared frame takes
    /// the array of the frame at its offset), level 0's polygon array; then each level's polygons (a level the file
    /// makes gets its own array) and each decoded frame's points, normals and texture coordinates in its target
    /// frame's array, where the original's chunk readers stored them. Indices keep their low 16 bits.
    fn store(model: &CemModel, c: Counts, shared: &[(u32, i32)]) -> NodeMesh {
        let mut sorted = shared.to_vec();
        sorted.sort_by_key(|e| e.0);
        sorted.dedup_by_key(|e| e.0);
        let is_shared = |i: u32| sorted.binary_search_by_key(&i, |e| e.0).is_ok();
        // the mesh keeps the GE's 32-bit counts (its key hashes them as such)
        let mut mesh = NodeMesh {
            vertex_count: c.vertex as u32,
            polygon_count: c.polygon as u32,
            lod_count: c.lod as u32,
            ..NodeMesh::default()
        };
        for i in 0..c.frame as u32 {
            mesh.frames.push((!is_shared(i)).then(|| {
                mesh.arrays.push(vec![Vertex::default(); c.vertex]);
                mesh.arrays.len() - 1
            }));
        }
        mesh.lods = vec![None; c.lod];
        if let Some(lod0) = mesh.lods.first_mut() {
            *lod0 = Some(vec![0; c.polygon * 3]);
        }
        for &(i, offset) in &sorted {
            if i as usize >= c.frame {
                continue;
            }
            let source = (offset as u32).wrapping_add(i);
            mesh.frames[i as usize] = mesh.frames.get(source as usize).copied().flatten();
        }
        for (i, lod) in model.lods.iter().enumerate().take(c.lod) {
            if let Some(count) = lod.created {
                mesh.lods[i] = Some(vec![0; count * 3]);
            }
            let Some(indices) = mesh.lods[i].as_mut() else { continue };
            for (slot, &index) in indices.iter_mut().zip(&lod.indices) {
                *slot = index as u16;
            }
        }
        for frame in model.frames.iter().take(c.frame) {
            let Some(array) = mesh.frames.get(frame.target).copied().flatten() else { continue };
            let array = &mut mesh.arrays[array];
            for (v, p) in array.iter_mut().zip(&frame.points) {
                v.point = [p.x, p.y, p.z];
            }
            for (v, n) in array.iter_mut().zip(&frame.normals) {
                v.normal = [n.x, n.y, n.z];
            }
            for (v, uv) in array.iter_mut().zip(&frame.uvs) {
                v.uv = *uv;
            }
        }
        mesh
    }

    /// A refused node's: no frames, one level of detail without polygons.
    fn refused() -> NodeMesh {
        NodeMesh { lod_count: 1, lods: vec![None], ..NodeMesh::default() }
    }

    fn frame_array(&self, frame: usize) -> Option<&[Vertex]> {
        Some(&self.arrays[(*self.frames.get(frame)?)?])
    }

    /// The levels of detail.
    pub fn lod_count(&self) -> u32 {
        self.lod_count
    }

    /// Level `lod`'s triangle indices (none where the file made none).
    pub fn lod_indices(&self, lod: u32) -> Option<&[u16]> {
        self.lods.get(lod as usize)?.as_deref()
    }

    /// Vertex `index`'s point at `frame` (none past the frames or the vertices, or for a frame without vertices).
    pub fn point(&self, frame: usize, index: usize) -> Option<[f32; 3]> {
        self.frame_array(frame)?.get(index).map(|v| v.point)
    }

    /// Frame 0's points and texture coordinates as loaded (none without a frame-0 array): what the draws' vertex
    /// edits start from.
    pub fn frame0_vertices(&self) -> (Vec<[f32; 3]>, Vec<[f32; 2]>) {
        self.frame_array(0).unwrap_or_default().iter().map(|v| (v.point, v.uv)).unzip()
    }

    /// The mesh's key: the node's name, its sub-model path from the root, its vertex, frame and polygon counts and a
    /// hash of its centre, level and material counts, frame-0 vertices (as `edit` shows them) and level-0 indices,
    /// so models with the same names and counts (the maple and spruce trees) never share a mesh.
    fn key(&self, info: &ModelInfo, path: &[u32], edit: Option<&VertexEdit>) -> MeshKey {
        let mut hasher = MeshHasher::default();
        for c in [info.center.x, info.center.y, info.center.z] {
            hasher.write_f32(c);
        }
        hasher.write_u32(self.lod_count);
        hasher.write_u32(info.materials.len() as u32);
        if let Some(array) = self.frame_array(0) {
            hasher.write_u32(0);
            for (i, v) in array.iter().enumerate() {
                let (point, uv) = edited(edit, i);
                point.unwrap_or(v.point).into_iter().chain(v.normal).for_each(|c| hasher.write_f32(c));
                uv.unwrap_or(v.uv).into_iter().for_each(|c| hasher.write_f32(c));
            }
        }
        for &index in self.lods.first().and_then(Option::as_deref).unwrap_or_default() {
            hasher.write_u16(index);
        }
        MeshKey {
            name: info.name.clone(),
            path: path.to_vec(),
            vertices: self.vertex_count,
            frames: self.frames.len() as u32,
            polygons: self.polygon_count,
            content_hash: hasher.finish(),
        }
    }

    /// The renderer's mesh: every frame's vertices (white, as the classic's copy of a standard array), every level's
    /// indices; the draws' vertex `edit` on frame 0 and on the frames that share frame 0's array.
    pub fn data(&self, edit: Option<&VertexEdit>) -> MeshData {
        let mut data =
            MeshData { vertex_count: self.vertex_count, frame_count: self.frames.len() as u32, ..MeshData::default() };
        for (frame, array) in self.frames.iter().enumerate() {
            let mut vertices: Vec<ModelVertex> = self
                .frame_array(frame)
                .unwrap_or_default()
                .iter()
                .map(|v| ModelVertex { position: v.point, normal: v.normal, color: 0xffff_ffff, uv: v.uv })
                .collect();
            vertices.resize(self.vertex_count as usize, ModelVertex::default());
            if edit.is_some() && *array == self.frames[0] {
                for (i, v) in vertices.iter_mut().enumerate() {
                    let (point, uv) = edited(edit, i);
                    v.position = point.unwrap_or(v.position);
                    v.uv = uv.unwrap_or(v.uv);
                }
            }
            data.vertices.extend(vertices);
        }
        for lod in &self.lods {
            let start = data.indices.len() as u32;
            data.indices.extend_from_slice(lod.as_deref().unwrap_or_default());
            data.lods.push(start..data.indices.len() as u32);
        }
        data
    }

    /// The renderer's node (without its sub-models): its mesh uploaded or found again in `meshes` under `key`, its
    /// materials, bounding volumes and internal transforms from the record (the colour, opacity and texture are the
    /// loader's: white, opaque, none).
    fn loaded_node(
        &self,
        info: &ModelInfo,
        key: &MeshKey,
        edit: Option<&VertexEdit>,
        meshes: &mut MeshTable,
    ) -> LoadedNode {
        let mesh = meshes.id(key.clone(), || self.data(edit));
        let lods = meshes.get(mesh).map(|e| e.lods.clone()).unwrap_or_default();
        let materials = info
            .materials
            .iter()
            .map(|m| LoadedMaterial {
                name: m.name.clone(),
                texture_filename: m.texture_filename.clone(),
                texture_index: m.texture_index,
                lod_ranges: m.lod_ranges.clone(),
                vertex_start: m.vertex_start,
                vertex_count: m.vertex_length,
                ..LoadedMaterial::default()
            })
            .collect();
        let frame_boxes = info
            .frames
            .iter()
            .map(|f| ModelBounds {
                min: [f.bbox.bottom_left_front.x, f.bbox.bottom_left_front.y, f.bbox.bottom_left_front.z],
                max: [f.bbox.top_right_back.x, f.bbox.top_right_back.y, f.bbox.top_right_back.z],
            })
            .collect();
        LoadedNode {
            mesh,
            name: key.name.clone(),
            key: key.clone(),
            center: [info.center.x, info.center.y, info.center.z],
            frame_radii: info.frames.iter().map(|f| f.radius).collect(),
            frame_boxes,
            internal_transforms: info.frames.iter().map(|f| f.internal.m).collect(),
            lods,
            materials,
            frame_count: self.frames.len() as u32,
            vertex_count: self.vertex_count,
            sub_models: Vec::new(),
        }
    }
}

/// A root's renderer entries: its static model (registered at its first static draw) and the entry its effects'
/// draws sync (kept apart, so an effect draw never overwrites the static one).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderEntries {
    pub static_id: Option<ModelId>,
    pub dynamic_id: Option<ModelId>,
}

/// A mesh key with what it was hashed for.
#[derive(Debug)]
struct CachedKey {
    path: Vec<u32>,
    edit: Option<VertexEdit>,
    key: MeshKey,
}

/// Draw state lives entirely in the renderer, keyed by model generation.
struct Node {
    mesh: Arc<NodeMesh>,
    render: RenderEntries,
    /// A root stored from a file (its static renderer entry can be registered at a draw).
    loaded: bool,
    /// What the draws set on this node as a root (a sub-model's setters write its root's, at its path).
    draw: ModelDrawState,
    key: Option<CachedKey>,
}

type DrawNodes = FxHashMap<ModelHandle, Box<Node>>;

/// The models' draw states held for a run of setters ([`ModelCache::hold_draws`]).
pub struct HeldDraws<'a> {
    table: parking_lot::RwLockReadGuard<'a, ModelTable>,
    draws: parking_lot::MutexGuard<'a, DrawNodes>,
}

impl HeldDraws<'_> {
    /// `f` on the draw state a setter on `h` writes: its root's, with `h`'s sub-model path from it (empty for a root)
    /// and `h`'s record; None for a stale handle.
    pub fn edit<R>(
        &mut self,
        h: ModelHandle,
        f: impl FnOnce(&mut ModelDrawState, &[u32], &ModelInfo) -> R,
    ) -> Option<R> {
        let (root, path) = root_path(&self.table, h)?;
        let info = &self.table.get(h)?.info;
        Some(f(&mut self.draws.get_mut(&root)?.draw, &path, info))
    }
}

/// `h`'s root and `h`'s sub-model path from it (empty for a root). A parent that does not list its child ends
/// the walk there.
fn root_path(table: &ModelTable, h: ModelHandle) -> Option<(ModelHandle, Vec<u32>)> {
    let mut path = Vec::new();
    let mut node = h;
    while let Some(parent) = table.get(node)?.parent {
        let Some(index) = table.get(parent)?.subs.iter().position(|&s| s == Some(node)) else { break };
        path.push(index as u32);
        node = parent;
    }
    path.reverse();
    Some((node, path))
}

/// Why [`ModelCache::remove`] or [`ModelCache::remove_all`] left a root cached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoveError {
    /// The handle names no cached root (the original's `kErrorNotFound`).
    NotCached,
    /// Someone besides the cache still holds the root (the original's "still in use").
    InUse,
}

/// Why [`ModelCache::load`] has no model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// No file of the name, or one that does not decode.
    Find(crate::openformats::find::FindError),
    /// The reader refused the model.
    Model(ee_sim::geom::model_store::ModelError),
}

/// The loaded models' cache.
pub struct ModelCache {
    /// Serializes the loads (the original's critical section around `LoadModel`).
    loading: Mutex<()>,
    table: RwLock<ModelTable>,
    draws: Mutex<DrawNodes>,
    /// The released roots' renderer entries, unregistered at the next frame ([`ModelCache::release_entries`]).
    released_entries: Mutex<Vec<ModelId>>,
}

impl Default for ModelCache {
    fn default() -> Self {
        ModelCache::new()
    }
}

/// The dump's heading.
const DUMP_HEADER: &[u8] = b"\n\n*********Model Manager - Current Loaded Files In Memory*********\n\n";

impl ModelCache {
    pub const fn new() -> ModelCache {
        ModelCache {
            loading: Mutex::new(()),
            table: RwLock::new(ModelTable::new()),
            draws: Mutex::new(FxHashMap::with_hasher(FxBuildHasher)),
            released_entries: Mutex::new(Vec::new()),
        }
    }

    /// The draw state of the nodes that went dropped, their renderer entries kept for [`Self::release_entries`].
    fn nodes(&self) -> parking_lot::RwLockReadGuard<'_, ModelTable> {
        crate::media::not_in_a_tick("the model table");
        self.table.read()
    }

    fn nodes_mut(&self) -> parking_lot::RwLockWriteGuard<'_, ModelTable> {
        crate::media::not_in_a_tick("the model table");
        self.table.write()
    }

    fn draws(&self) -> parking_lot::MutexGuard<'_, DrawNodes> {
        crate::media::not_in_a_tick("the models' drawing state");
        self.draws.lock()
    }

    fn drop_draws(&self, handles: Vec<ModelHandle>) {
        if handles.is_empty() {
            return;
        }
        let released: Vec<_> = {
            let mut draws = self.draws();
            handles.into_iter().filter_map(|h| draws.remove(&h)).collect()
        };
        let entries = released.iter().flat_map(|n| [n.render.static_id, n.render.dynamic_id]).flatten();
        self.released_entries.lock().extend(entries);
    }

    /// The released roots' renderer entries unregistered: the frame's start, with the renderer in hand.
    pub fn release_entries(&self, renderer: &mut crate::renderer::Renderer) {
        for id in std::mem::take(&mut *self.released_entries.lock()) {
            renderer.unregister_model(id);
        }
    }

    /// The cached root of `key`, else the model found on `path` (the data path's `FSPath`) with the frames it shares
    /// (frame -> offset to the frame whose vertices it uses), stored and cached. The original looked for the name alone
    /// (`LoadModel(name, shared)`), so a graphic could get the frame list of another one that had loaded first.
    pub fn load(&self, path: Option<&ee_base::fs::path_obj::FsPath>, key: &ModelKey) -> Result<ModelHandle, LoadError> {
        let _loading = self.loading.lock();
        if let Some(&h) = self.nodes().roots.get(key) {
            return Ok(h);
        }
        let model =
            crate::openformats::find::find_model_in_path(path, &key.name, &key.frames).map_err(LoadError::Find)?;
        self.store(key, &model).map_err(LoadError::Model)
    }

    /// A decoded model stored and cached as `key` (its nodes, its record and, with the graphics device up, its
    /// renderer entry); nothing is kept when the model is refused.
    pub fn store(
        &self,
        key: &ModelKey,
        model: &CemModel,
    ) -> Result<ModelHandle, ee_sim::geom::model_store::ModelError> {
        let mut meshes = Vec::new();
        collect_meshes(model, &key.frames, &mut meshes);
        let info = ModelInfo::from_cem(model, &key.frames);
        model.result?;
        let mut table = self.nodes_mut();
        let mut draws = self.draws();
        let handles = table.insert_tree(&info, None);
        let root = handles[0];
        assert_eq!(handles.len(), meshes.len());
        for (h, mesh) in handles.into_iter().zip(meshes) {
            draws.insert(
                h,
                Box::new(Node {
                    mesh: Arc::new(mesh),
                    render: RenderEntries::default(),
                    loaded: false,
                    draw: ModelDrawState::default(),
                    key: None,
                }),
            );
        }
        let node = draws.get_mut(&root).expect("a stored root");
        node.loaded = model.counts.is_some();
        table.roots.insert(key.clone(), root);
        Ok(root)
    }

    /// `obj->Reference()`.
    pub fn reference(&self, h: ModelHandle) {
        self.nodes_mut().reference(h);
    }

    /// `GEModel::Dereference`: one reference given back while others remain; at the last outside reference (the
    /// cache holds one on a root) the root leaves the cache and goes.
    pub fn dereference(&self, h: ModelHandle) {
        let released = self.nodes_mut().dereference(h);
        self.drop_draws(released);
    }

    /// `RemoveModel(h)`: the root `h` uncached and released when the cache holds its last reference.
    pub fn remove(&self, h: ModelHandle) -> Result<(), RemoveError> {
        let mut released = Vec::new();
        let result = self.nodes_mut().remove_root(h, &mut released);
        self.drop_draws(released);
        match result {
            Some(true) => Ok(()),
            Some(false) => Err(RemoveError::InUse),
            None => Err(RemoveError::NotCached),
        }
    }

    /// `RemoveAllModels`: every cached root no one else holds released and uncached, in name order; `InUse` when
    /// any root stayed.
    pub fn remove_all(&self) -> Result<(), RemoveError> {
        let mut released = Vec::new();
        let mut removed = true;
        {
            let mut table = self.nodes_mut();
            for (key, h) in table.roots.clone() {
                removed &= table.remove_entry(&key, h, &mut released);
            }
        }
        self.drop_draws(released);
        if removed {
            Ok(())
        } else {
            Err(RemoveError::InUse)
        }
    }

    /// `DumpAllLoadedMedia`'s text: the heading, then a line per cached model with its reference count.
    pub fn dump_text(&self) -> Vec<u8> {
        let table = self.nodes();
        let mut text = DUMP_HEADER.to_vec();
        for (key, &h) in &table.roots {
            let count = table.get(h).map_or(0, |n| n.references) as i32;
            text.extend(b"The ");
            text.extend(ee_base::ustring::until_nul(&key.name));
            text.extend(format!(" model file is loaded in memory with a reference count of {count}.\n").bytes());
        }
        text
    }

    /// The node's record (its facts as loaded); None for a stale handle.
    pub fn info(&self, h: ModelHandle) -> Option<Arc<ModelInfo>> {
        self.nodes().get(h).map(|n| Arc::clone(&n.info))
    }

    /// The node's meshes; None for a stale handle.
    pub fn mesh(&self, h: ModelHandle) -> Option<Arc<NodeMesh>> {
        self.nodes().get(h)?;
        self.draws().get(&h).map(|n| Arc::clone(&n.mesh))
    }

    /// `GetParentModel()`.
    pub fn parent(&self, h: ModelHandle) -> Option<ModelHandle> {
        self.nodes().get(h).and_then(|n| n.parent)
    }

    /// `mSubModels`: the sub-model slots (none for an empty one).
    pub fn sub_models(&self, h: ModelHandle) -> Vec<Option<ModelHandle>> {
        self.nodes().get(h).map(|n| n.subs.clone()).unwrap_or_default()
    }

    /// `GetSubModel(i)`.
    pub fn sub_model(&self, h: ModelHandle, i: u32) -> Option<ModelHandle> {
        self.nodes().get(h).and_then(|n| n.subs.get(i as usize).copied().flatten())
    }

    /// `mReferenceCount` (0 for a stale handle).
    pub fn references(&self, h: ModelHandle) -> u32 {
        self.nodes().get(h).map_or(0, |n| n.references)
    }

    /// Whether the handle is a live node.
    pub fn is_live(&self, h: ModelHandle) -> bool {
        self.nodes().get(h).is_some()
    }

    /// `f` on the draw state a setter on `h` writes: its root's, with `h`'s sub-model path from it (empty for a
    /// root); None for a stale handle.
    pub fn with_root_draw<R>(&self, h: ModelHandle, f: impl FnOnce(&mut ModelDrawState, &[u32]) -> R) -> Option<R> {
        self.hold_draws().edit(h, |draw, path, _| f(draw, path))
    }

    /// The draw states held for several setters, so that a unit's draw locks once and not for each of them.
    pub fn hold_draws(&self) -> HeldDraws<'_> {
        HeldDraws { table: self.nodes(), draws: self.draws() }
    }

    /// The root's renderer entries, and whether it was stored from a file (its static one can be registered at a
    /// static draw); None for a stale handle.
    pub fn render_entries(&self, h: ModelHandle) -> Option<(RenderEntries, bool)> {
        self.with_root(h, |_, entries, loaded| (entries, loaded))
    }

    /// `f` on the root's draw state, its renderer entries and whether it was stored from a file; None for a stale
    /// handle. `f` runs in the draw states' lock.
    pub fn with_root<R>(&self, h: ModelHandle, f: impl FnOnce(&ModelDrawState, RenderEntries, bool) -> R) -> Option<R> {
        let table = self.nodes();
        table.get(h)?;
        self.draws().get(&h).map(|n| f(&n.draw, n.render, n.loaded))
    }

    /// The root's renderer entries set.
    pub fn set_render_entries(&self, h: ModelHandle, entries: RenderEntries) {
        if !self.is_live(h) {
            return;
        }
        if let Some(n) = self.draws().get_mut(&h) {
            n.render = entries;
        }
    }

    /// What a draw that makes the root's renderer entry needs from the cache: its draw state and every node of its
    /// hierarchy in the walk's order (the root, then breadth first by slot), each with its mesh key (cached on the node
    /// for the path and vertex edit it was hashed with). None for a stale handle.
    pub fn draw_view(&self, h: ModelHandle) -> Option<DrawView> {
        let table = self.nodes();
        table.get(h)?;
        let mut draws = self.draws();
        let root = draws.get(&h)?;
        let mut view = DrawView { draw: root.draw.clone(), nodes: Vec::new() };
        let mut queue = vec![(h, None, Vec::new())];
        let mut at = 0;
        while at < queue.len() {
            let (node_h, parent, path) = queue[at].clone();
            let edit = view.draw.vertex_edit(&path);
            let Some(node) = table.get(node_h) else {
                at += 1;
                continue;
            };
            let info = Arc::clone(&node.info);
            let draw_node = draws.get_mut(&node_h)?;
            let cached =
                draw_node.key.as_ref().filter(|c| c.path == path && c.edit.as_ref() == edit).map(|c| c.key.clone());
            let key = cached.unwrap_or_else(|| {
                let key = draw_node.mesh.key(&info, &path, edit);
                draw_node.key = Some(CachedKey { path: path.clone(), edit: edit.cloned(), key: key.clone() });
                key
            });
            let index = view.nodes.len();
            view.nodes.push(DrawNode { parent, path: path.clone(), key, info, mesh: Arc::clone(&draw_node.mesh) });
            for (i, sub) in node.subs.iter().enumerate() {
                if let Some(sub) = sub {
                    let mut sub_path = path.clone();
                    sub_path.push(i as u32);
                    queue.push((*sub, Some(index), sub_path));
                }
            }
            at += 1;
        }
        Some(view)
    }
}

/// What a draw of a root needs ([`ModelCache::draw_view`]).
pub struct DrawView {
    pub draw: ModelDrawState,
    pub nodes: Vec<DrawNode>,
}

/// One node of a drawn hierarchy: its parent's index in the walk, its path, its mesh key, record and meshes.
pub struct DrawNode {
    pub parent: Option<usize>,
    pub path: Vec<u32>,
    pub key: MeshKey,
    info: Arc<ModelInfo>,
    mesh: Arc<NodeMesh>,
}

impl DrawView {
    /// The mesh keys of the nodes, in the walk's order.
    pub fn keys(&self) -> Vec<MeshKey> {
        self.nodes.iter().map(|n| n.key.clone()).collect()
    }

    /// The renderer's model of the hierarchy, its meshes uploaded or found again in `meshes` (each node's frame 0 as
    /// the draw state's vertex edits show it); None without nodes.
    pub fn loaded_model(&self, meshes: &mut MeshTable) -> Option<crate::renderer::gltf_mesh::LoadedModel> {
        let mut built: Vec<Option<LoadedNode>> = self
            .nodes
            .iter()
            .map(|n| Some(n.mesh.loaded_node(&n.info, &n.key, self.draw.vertex_edit(&n.path), meshes)))
            .collect();
        for at in (1..built.len()).rev() {
            if let Some(mut child) = built[at].take() {
                child.sub_models.reverse();
                if let Some(parent) = self.nodes[at].parent.and_then(|p| built[p].as_mut()) {
                    parent.sub_models.push(child);
                }
            }
        }
        let mut root = built.first_mut()?.take()?;
        root.sub_models.reverse();
        Some(crate::renderer::gltf_mesh::LoadedModel { root })
    }
}

/// Meshes use the same parent-first order as the simulation handles.
fn collect_meshes(model: &CemModel, shared: &[(u32, i32)], meshes: &mut Vec<NodeMesh>) {
    let Some(c) = model.counts else {
        meshes.push(NodeMesh::refused());
        return;
    };
    meshes.push(NodeMesh::store(model, c, shared));
    for sub in model.sub_models.iter().take(c.sub_model) {
        collect_meshes(sub, shared, meshes);
    }
}

/// A placed model (`GEPhysicalModel`: a unit's or a picked object's): its location, its model, its scale and its frame.
#[derive(Clone, Copy, Debug)]
pub struct PlacedModel {
    pub location: ee_base::math::types::GeTransformation,
    pub model: Option<ee_sim::geom::catalog::ModelId>,
    pub scale: f32,
    pub frame: u32,
}

impl PlacedModel {
    /// `GEPhysicalModel::Intersects(viewport, orthographic)`: whether the placed model can be visible in the viewport
    /// (`ee_sim::geom::visibility::model_visible`: its bounding sphere against the planes, or its box against the orthographic
    /// rectangle), at its frame's internal transform, bounding radius and box (the model's record). None without a
    /// model in `models`.
    pub fn visible(
        &self,
        models: &ModelCatalog,
        viewport: &ee_sim::geom::viewport::GeViewport,
        orthographic: bool,
    ) -> Option<bool> {
        let info = models.info(self.model?)?;
        Some(ee_sim::geom::visibility::frame_visible(
            &self.location,
            self.scale,
            info,
            self.frame,
            viewport,
            orthographic,
        ))
    }
}

#[cfg(test)]
#[path = "model_cache_tests.rs"]
pub(crate) mod tests;
