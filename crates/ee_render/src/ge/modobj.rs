//! `GEModel` as the model manager's loaded model (R4.3, ninth part; R4.5b step 4): the meshes a load stores (each
//! frame's vertex array, a shared frame's its source's, the levels of detail's polygon arrays), the sub-models and
//! the parent, the loaded model's record ([`ModelInfo`]: the facts the readers read), its collision geometry's and its
//! renderer entries' handles and the draw state the raster table's setters write.
//!
//! The C++ `GEModel` stays the type the game's records hold (`EEGraphicObject::mModels`, the tag points, the placed
//! models); its methods are one-line forwarders and its only member is this object. The calls a model makes on other
//! objects (the rasterizer's arrays, its sub-models, its manager) are one host operation each (`EeGeModOp`). The
//! facts the original kept in arrays beside the meshes (the transforms, boxes, radii, tag points, names, materials)
//! are the record's since R4.5b step 4, made once at the load; the original's setters and computations over them
//! (`ComputeBoundingVolumes`, `RemoveScale`, `SortTagPoints`, `LoadTexturesForScreen`, the frame setters, ...) had no
//! caller left in the game and went with them.

use std::ffi::c_void;
use std::ptr;
use std::sync::Arc;

use crate::ge::cppobj;
use crate::ge::model_ffi::EeGeSharedFrames;
use crate::ge::model_geom;
use crate::ge::model_store::CemModel;
use crate::geval::viewport::GeViewport;
use crate::openformats::model_info::ModelInfo;
use crate::renderer::model_store::VertexEdit;
use ee_base::math::types::{Ge3DPoint, GeTransformation};

/// The pointers' size in `SizeOf`'s estimate (`sizeof(GEModel*)` and the like).
const POINTER: u32 = std::mem::size_of::<usize>() as u32;

/// The calls a model makes on other objects. `obj` is the object called; `a`..`c` as each says.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeGeModOp {
    /// `GERasterizer::GetActiveRasterizer()`.
    RasterActive = 1,
    /// `obj->CreateVertexArray(a, b)` (flags, count).
    RasterVertexArray,
    /// `obj->CreatePolygonArray(a)`.
    RasterPolygonArray,
    /// `delete (GEVertexArray*)obj`.
    VertexDelete,
    /// `obj->GetPoint(((GE3DPoint*)b)[i], i)` for `i < a`.
    VertexGather,
    /// `obj->SetPoint(*(const GE3DPoint*)b, a)`.
    VertexSetPoint,
    /// `obj->SetNormal(*(const GEVector*)b, a)`.
    VertexSetNormal,
    /// `obj->SetTextureCoordinate(GETextureCoordinate(b[0], b[1]), a)` (`b` two floats).
    VertexSetUv,
    /// `obj->SizeOf()`.
    VertexSizeOf,
    /// `delete (GEPolygonArray*)obj`.
    PolygonDelete,
    /// `GetVertexIndex1`, `2` and `3` of each polygon `i < a` into `((uint32_t*)b)[3 i ..]`.
    PolygonGather,
    /// `obj->SetVertexIndex{c}(a, b)` (`c` 1, 2 or 3).
    PolygonSetIndex,
    /// `obj->SizeOf()`.
    PolygonSizeOf,
    /// `new GEModel((GEModelManager*)obj)`.
    ModelNew,
    /// `obj->UReferenceCounter::Dereference()`.
    ModelBaseDereference,
    /// `((GEModelManager*)obj)->RemoveModel((GEModel*)a)`.
    ManagerRemove,
}

/// The host: `owner` is the C++ model of the object calling.
pub type EeGeModHostFn =
    unsafe fn(owner: *mut c_void, op: EeGeModOp, obj: *mut c_void, a: isize, b: isize, c: isize) -> isize;

struct CachedMeshKey {
    va0_handle: usize,
    va0_rev: u64,
    pa0_handle: usize,
    pa0_rev: u64,
    path: Vec<u32>,
    /// The draws' vertex edit the key was hashed with.
    edit: Option<VertexEdit>,
    key: crate::renderer::models::MeshKey,
}

/// A draw-state vertex edit's points and texture coordinates for vertex `i` (`None` where the edit leaves it).
fn edited(edit: Option<&VertexEdit>, i: usize) -> (Option<[f32; 3]>, Option<[f32; 2]>) {
    let Some(e) = edit else { return (None, None) };
    let shown = &e.shown;
    (shown.points.as_ref().and_then(|p| p.get(i).copied()), shown.uvs.as_ref().and_then(|u| u.get(i).copied()))
}

/// The model.
pub struct EeGeModel {
    host: EeGeModHostFn,
    /// The C++ model (`this`).
    owner: usize,
    /// `mSharedFrames` (frame -> offset to the frame whose arrays it uses), sorted by frame as the `std::map`.
    shared: Vec<(u32, i32)>,
    manager: usize,
    parent: usize,
    subs: Option<Vec<usize>>,
    polygons: Option<Vec<usize>>,
    vertices: Option<Vec<usize>>,
    sub_count: u32,
    frame_count: u32,
    polygon_count: u32,
    vertex_count: u32,
    lod_count: u32,
    /// Generational handle in `World::collision` (NULL for an unloaded model).
    collision_id: ee_sim::geom::collision::CollisionModelId,
    /// Generational handle in `Renderer::model_store` for static (glTF/CEM) models (`None` until registered).
    render_model_id: Option<crate::renderer::model_store::ModelId>,
    /// Separate generational handle in `Renderer::model_store` for dynamic/effect draws, so drawing a static model
    /// through `RecordTarget::Effects` never overwrites its static `render_model_id`.
    dynamic_render_model_id: Option<crate::renderer::model_store::ModelId>,
    /// `true` once a root model has been populated by `store_loaded` (glTF/CEM load). Allows lazy static
    /// registration on first draw when `store_loaded` ran before DirectDraw/device initialization, without allocating
    /// renderer meshes in headless `ee-sim`.
    static_loaded: bool,
    /// Cached `MeshKey` tagged with the frame-0 vertex array and LOD-0 polygon array write revisions so steady
    /// dynamic/Effects frames reuse the key in O(1) without re-hashing every vertex.
    cached_mesh_key: Option<CachedMeshKey>,
    /// What the draws set on this model as a root (R4.5b step 1): the per-frame transforms, scale, opacity, frames
    /// and fraction of it and of its sub-models (sparse `NodeOverride`s), kept until set again as the original's
    /// fields were. The raster table's setters write it ([`Self::with_root_draw`]); the draw reads it whole.
    draw: crate::renderer::model_store::ModelDrawState,
    /// The model's facts as loaded (R4.5b step 4: the readers' record, GE-free; a constructed model's until
    /// `store_loaded`, a sub-model's its root's node).
    info: Arc<ModelInfo>,
    #[cfg(test)]
    mesh_key_computes: u32,
}

/// `v[i]` of an optional array (0 past it or without it: the original read past its arrays).
fn at<T: Copy + Default>(v: &Option<Vec<T>>, i: u32) -> T {
    v.as_ref().and_then(|v| v.get(i as usize).copied()).unwrap_or_default()
}

/// `v[i] = value` where the array has an `i` (the original wrote past its arrays).
fn put<T>(v: &mut Option<Vec<T>>, i: u32, value: T) {
    if let Some(slot) = v.as_mut().and_then(|v| v.get_mut(i as usize)) {
        *slot = value;
    }
}

/// The model's calls that are one call of a Rust object: the rasterizer's arrays made and freed, a sub-model made
/// and released, its manager's removal (`cppobj.rs`). Made here rather than through the C++ host (a test's fake
/// host answers them instead).
///
/// # Safety
/// The operation's objects and arguments are as `EeGeModOp` describes.
unsafe fn direct_op(op: EeGeModOp, obj: usize, a: isize, b: isize) -> Option<isize> {
    if cfg!(test) {
        return None;
    }
    Some(match op {
        EeGeModOp::RasterActive => 0,
        EeGeModOp::RasterVertexArray => cppobj::made::vertex_array_make(a as u32, b as u32) as isize,
        EeGeModOp::RasterPolygonArray => cppobj::made::polygon_array_make(a as u32) as isize,
        EeGeModOp::VertexDelete => {
            cppobj::made::vertex_array_free(obj as *mut c_void);
            0
        }
        EeGeModOp::PolygonDelete => {
            cppobj::made::polygon_array_free(obj as *mut c_void);
            0
        }
        EeGeModOp::ModelBaseDereference => {
            cppobj::release(obj);
            0
        }
        EeGeModOp::ModelNew => cppobj::made::model_make_empty(obj as *mut c_void) as isize,
        EeGeModOp::ManagerRemove => {
            crate::ge::manobj::ee_ge_modman_remove(cppobj::plain(obj), a as *mut c_void);
            0
        }
        _ => return None,
    })
}

impl EeGeModel {
    /// A host call made by this model.
    ///
    /// # Safety
    /// The operation's arguments are as `EeGeModOp` describes.
    unsafe fn op(&self, op: EeGeModOp, obj: usize, a: isize, b: isize, c: isize) -> isize {
        if let Some(r) = Self::array_op(op, obj, a, b, c) {
            return r;
        }
        if let Some(r) = direct_op(op, obj, a, b) {
            return r;
        }
        (self.host)(self.owner as *mut c_void, op, obj as *mut c_void, a, b, c)
    }

    /// A vertex or polygon array's call (`EeGeModOp::VertexGather` .. `PolygonSizeOf`, but the deletes) on the C++
    /// array's Rust array (`vertarr.rs`), as the C++ class's members make it; None for any other operation or an array
    /// without one (the tests' handles), which the host answers.
    ///
    /// # Safety
    /// `obj` is the operation's array: a live C++ `GEVertexArray` or `GEPolygonArray` (or a handle of at least
    /// [`cppobj::CppArray`]'s size whose Rust array is NULL); the arguments are as `EeGeModOp` describes.
    #[allow(clippy::unnecessary_cast)] // c_ulong is u64 on LP64
    unsafe fn array_op(op: EeGeModOp, obj: usize, a: isize, b: isize, c: isize) -> Option<isize> {
        use crate::ge::vertarr::{self as va, EeGeVaField as F};
        use EeGeModOp as O;
        let array = matches!(
            op,
            O::VertexGather
                | O::VertexSetPoint
                | O::VertexSetNormal
                | O::VertexSetUv
                | O::VertexSizeOf
                | O::PolygonGather
                | O::PolygonSetIndex
                | O::PolygonSizeOf
        );
        if !array || obj == 0 {
            return None;
        }
        let rust = (*(obj as *const cppobj::CppArray)).rust;
        if rust.is_null() {
            return None;
        }
        let (v, pa) = (rust.cast::<va::EeGeVertexArray>(), rust.cast::<va::EeGePolygonArray>());
        let (index, value) = (a as u32, b as *mut f32);
        match op {
            O::VertexGather => {
                let v = &*v;
                for i in 0..a as u32 {
                    let mut p = [0.0f32; 3];
                    va::ee_ge_va_get(v, F::Point, i, &mut p);
                    *(b as *mut Ge3DPoint).add(i as usize) = Ge3DPoint { x: p[0], y: p[1], z: p[2] };
                }
            }
            O::VertexSetPoint => va::ee_ge_va_set(&mut *v, F::Point, index, std::slice::from_raw_parts(value, 3)),
            O::VertexSetNormal => va::ee_ge_va_set(&mut *v, F::Normal, index, std::slice::from_raw_parts(value, 3)),
            O::VertexSetUv => va::ee_ge_va_set(&mut *v, F::Uv, index, std::slice::from_raw_parts(value, 2)),
            O::VertexSizeOf => return Some(va::ee_ge_va_size(&*v, true) as isize),
            O::PolygonGather => {
                let pa = &*pa;
                for i in 0..a as u32 {
                    for k in 0..3u32 {
                        *(b as *mut u32).add(i as usize * 3 + k as usize) = va::ee_ge_pa_index(pa, i, k);
                    }
                }
            }
            O::PolygonSetIndex => {
                let corner = match c {
                    1 => 0,
                    2 => 1,
                    _ => 2,
                };
                va::ee_ge_pa_set_index(&mut *pa, index, corner, b as u32);
            }
            _ => return Some(va::ee_ge_pa_size(&*pa, true) as isize),
        }
        Some(0)
    }

    /// The Rust object of model `model` (`self` for `self.owner`).
    ///
    /// # Safety
    /// `model` is a live model.
    unsafe fn obj(&self, model: usize) -> *mut Self {
        if model == self.owner {
            return ptr::from_ref(self).cast_mut();
        }
        cppobj::counted(model)
    }

    /// The sub-models' Rust objects (a NULL entry skipped: the original called through it).
    ///
    /// # Safety
    /// Every non-zero entry in `self.subs` is a live model.
    unsafe fn sub_objects(&self) -> Vec<*mut Self> {
        let mut out = Vec::new();
        for i in 0..self.sub_count {
            let sub = at(&self.subs, i);
            if sub != 0 {
                out.push(self.obj(sub));
            }
        }
        out
    }

    /// A frame's points (`GetPoint` of each of `count`), through the host.
    ///
    /// # Safety
    /// `array` is a vertex array or NULL.
    unsafe fn gather_points(&self, array: usize, count: u32) -> Vec<Ge3DPoint> {
        let mut points = vec![Ge3DPoint::default(); count as usize];
        if count > 0 && array != 0 {
            self.op(EeGeModOp::VertexGather, array, count as isize, points.as_mut_ptr() as isize, 0);
        }
        points
    }

    /// A polygon array's vertex indices, three per polygon.
    ///
    /// # Safety
    /// `array` is a polygon array or NULL.
    unsafe fn gather_indices(&self, array: usize, count: u32) -> Vec<u32> {
        let mut indices = vec![0u32; count as usize * 3];
        if count > 0 && array != 0 {
            self.op(EeGeModOp::PolygonGather, array, count as isize, indices.as_mut_ptr() as isize, 0);
        }
        indices
    }

    /// `GEModel(manager)`: an empty model with one LOD and no data.
    ///
    /// # Safety
    /// `host` serves `owner` from now on.
    pub unsafe fn create(host: EeGeModHostFn, owner: usize, manager: usize) -> *mut Self {
        Box::into_raw(Box::new(Self {
            host,
            owner,
            shared: Vec::new(),
            manager,
            parent: 0,
            subs: None,
            polygons: None,
            vertices: None,
            sub_count: 0,
            frame_count: 0,
            polygon_count: 0,
            vertex_count: 0,
            lod_count: 1,
            collision_id: ee_sim::geom::collision::CollisionModelId::NULL,
            render_model_id: None,
            dynamic_render_model_id: None,
            static_loaded: false,
            cached_mesh_key: None,
            draw: crate::renderer::model_store::ModelDrawState::default(),
            info: ModelInfo::constructed(),
            #[cfg(test)]
            mesh_key_computes: 0,
        }))
    }

    /// The destructor: its collision geometry and renderer entries released, the frames' vertex arrays (a shared
    /// frame's once, with its source), the LOD polygon arrays, the sub-models (`SetSubModel(NULL, i)`); the object
    /// freed.
    ///
    /// # Safety
    /// `p` is live; it is freed.
    pub unsafe fn destroy(p: *mut Self) {
        let mut m = Box::from_raw(p);
        if !m.collision_id.is_null() {
            let cid = m.collision_id;
            ee_sim::world::game_hooks::with_world(|w| {
                w.collision().remove(cid);
            });
            m.collision_id = ee_sim::geom::collision::CollisionModelId::NULL;
        }
        // Unconditionally clear both model handles before unregistering. Use `with_initialized_renderer` rather than
        // `with_active_renderer` so destroying a model after DirectDraw teardown (mode switch / shutdown) still removes
        // its `ModelId` from `ModelStore` without leaking, while headless `ee-sim` (where GX is never initialized)
        // remains a no-op.
        let static_id = m.render_model_id.take();
        let dyn_id = m.dynamic_render_model_id.take();
        if static_id.is_some() || dyn_id.is_some() {
            with_initialized_renderer(|r| {
                for id in [static_id, dyn_id].into_iter().flatten() {
                    r.unregister_model(id);
                }
            });
        }
        for i in 0..m.frame_count {
            if !m.is_shared(i) {
                let array = at(&m.vertices, i);
                if array != 0 {
                    m.op(EeGeModOp::VertexDelete, array, 0, 0, 0);
                }
            }
        }
        if m.polygons.is_some() {
            for i in 0..m.lod_count {
                let array = at(&m.polygons, i);
                if array != 0 {
                    m.op(EeGeModOp::PolygonDelete, array, 0, 0, 0);
                }
            }
        }
        m.polygons = None;
        m.vertices = None;
        if m.subs.is_some() {
            for i in 0..m.sub_count {
                m.set_sub_model(0, i);
            }
            m.subs = None;
        }
    }

    /// Whether frame `i` is in `mSharedFrames`.
    fn is_shared(&self, i: u32) -> bool {
        self.shared.binary_search_by_key(&i, |e| e.0).is_ok()
    }

    /// `AllocateInternalData`'s arrays the meshes need: a vertex array per frame not shared (a shared frame's taken
    /// from the frame at its offset), the LOD 0 polygon array, the sub-model slots.
    ///
    /// # Safety
    /// The model's host is live.
    unsafe fn allocate(&mut self, shared: &[(u32, i32)]) {
        self.invalidate_mesh_key();
        let rasterizer = self.op(EeGeModOp::RasterActive, 0, 0, 0, 0) as usize;
        let frames = self.frame_count;
        let mut sorted = shared.to_vec();
        sorted.sort_by_key(|e| e.0);
        sorted.dedup_by_key(|e| e.0);
        self.vertices = Some(vec![0; frames as usize]);
        for i in 0..frames {
            if sorted.binary_search_by_key(&i, |e| e.0).is_err() {
                let count = self.vertex_count;
                let array = self.op(EeGeModOp::RasterVertexArray, rasterizer, 0, count as isize, 0) as usize;
                put(&mut self.vertices, i, array);
            }
        }
        let lods = self.lod_count;
        self.polygons = Some(vec![0; lods as usize]);
        let count = self.polygon_count;
        let array = self.op(EeGeModOp::RasterPolygonArray, rasterizer, count as isize, 0, 0) as usize;
        put(&mut self.polygons, 0, array);
        self.shared = sorted;
        self.subs = Some(vec![0; self.sub_count as usize]);
        for k in 0..self.shared.len() {
            let (i, offset) = self.shared[k];
            if i >= frames {
                continue;
            }
            let source = (offset as u32).wrapping_add(i);
            let array = at(&self.vertices, source);
            put(&mut self.vertices, i, array);
        }
    }

    /// `StoreLoaded`: the arrays allocated from the decoded model's counts, then its LOD polygons and each frame's
    /// vertices stored where the original's `.cem` chunk readers stored them, then each decoded sub-model into a new
    /// model (its result ignored); the collision geometry, and for a root the record of the whole model and its
    /// renderer entry. A model the reader refused is left as constructed. Returns the model's result.
    ///
    /// # Safety
    /// The model's host is live.
    pub unsafe fn store_loaded(&mut self, model: &CemModel, shared: &[(u32, i32)]) -> i32 {
        let Some(c) = model.counts else {
            return model.result;
        };
        self.invalidate_mesh_key();
        self.polygon_count = c.polygon;
        self.vertex_count = c.vertex;
        self.frame_count = c.frame;
        self.sub_count = c.sub_model;
        self.lod_count = c.lod;
        self.allocate(shared);
        let rasterizer = self.op(EeGeModOp::RasterActive, 0, 0, 0, 0) as usize;
        for i in 0..self.lod_count {
            let Some(lod) = model.lods.get(i as usize) else { continue };
            if let Some(count) = lod.created {
                let array = self.op(EeGeModOp::RasterPolygonArray, rasterizer, count as isize, 0, 0) as usize;
                put(&mut self.polygons, i, array);
            }
            for (k, index) in lod.indices.iter().enumerate() {
                let array = at(&self.polygons, i);
                if array == 0 {
                    break;
                }
                let which = (k % 3 + 1) as isize;
                self.op(EeGeModOp::PolygonSetIndex, array, (k / 3) as isize, *index as isize, which);
            }
        }
        for i in 0..self.frame_count {
            let Some(frame) = model.frames.get(i as usize) else { continue };
            let array = at(&self.vertices, frame.target);
            for (k, point) in frame.points.iter().enumerate().filter(|_| array != 0) {
                self.op(EeGeModOp::VertexSetPoint, array, k as isize, ptr::from_ref(point) as isize, 0);
            }
            for (k, normal) in frame.normals.iter().enumerate().filter(|_| array != 0) {
                self.op(EeGeModOp::VertexSetNormal, array, k as isize, ptr::from_ref(normal) as isize, 0);
            }
            for (k, uv) in frame.uvs.iter().enumerate().filter(|_| array != 0) {
                self.op(EeGeModOp::VertexSetUv, array, k as isize, uv.as_ptr() as isize, 0);
            }
        }
        for (i, sub) in model.sub_models.iter().enumerate() {
            let created = self.op(EeGeModOp::ModelNew, self.manager, 0, 0, 0) as usize;
            put(&mut self.subs, i as u32, created);
            let object = &mut *self.obj(created);
            object.parent = self.owner;
            object.store_loaded(sub, shared);
        }
        let mut sub_ids = Vec::with_capacity(self.sub_count as usize);
        if let Some(subs) = self.subs.as_ref() {
            for &sub in subs {
                let id = if sub != 0 {
                    (*self.obj(sub)).collision_id
                } else {
                    ee_sim::geom::collision::CollisionModelId::NULL
                };
                sub_ids.push(id);
            }
        }
        if let Some(collision) =
            crate::openformats::find::cem_to_collision_model(model, shared, self.parent != 0, sub_ids)
        {
            let old = self.collision_id;
            self.collision_id =
                ee_sim::world::game_hooks::with_world(|w| w.collision().insert_or_replace(old, collision));
        }
        // A root: its record (R4.5b step 4, headless `ee-sim` included), marked statically loaded, and registered in
        // the renderer when the graphics device is active. If loaded before DirectDraw exists, `render_model_id`
        // stays `None` and the first draw registers it lazily as static via `Renderer::register_static_loaded`
        // (while headless `ee-sim`, which never draws, allocates nothing).
        if self.parent == 0 {
            self.static_loaded = true;
            self.attach_info(ModelInfo::from_cem(model, shared));
            let old_static = self.render_model_id.take();
            let old_dyn = self.dynamic_render_model_id.take();
            if old_static.is_some() || old_dyn.is_some() {
                with_initialized_renderer(|r| {
                    for id in [old_static, old_dyn].into_iter().flatten() {
                        r.unregister_model(id);
                    }
                });
            }
            with_active_renderer(|r| {
                self.render_model_id = r.register_cem_model(model, shared);
            });
        }
        model.result
    }

    /// The record of this node and of its sub-models (theirs its own sub-models' nodes, by slot).
    ///
    /// # Safety
    /// The model's sub-models are live.
    unsafe fn attach_info(&mut self, info: Arc<ModelInfo>) {
        for i in 0..self.sub_count {
            let sub = at(&self.subs, i);
            if let (true, Some(node)) = (sub != 0, info.sub_model(i as usize)) {
                (*self.obj(sub)).attach_info(Arc::clone(node));
            }
        }
        self.info = info;
    }

    /// `Dereference`: one reference dropped while others remain; at the last outside reference (the manager holds
    /// one) the model removes itself from its manager.
    ///
    /// # Safety
    /// `p` is live; it may be freed.
    pub unsafe fn dereference(p: *mut Self) {
        let m = &*p;
        let owner = m.owner;
        let count = cppobj::reference_count(owner);
        if count > 2 {
            m.op(EeGeModOp::ModelBaseDereference, owner, 0, 0, 0);
        } else {
            let manager = m.manager;
            let host = m.host;
            if count > 1 {
                m.op(EeGeModOp::ModelBaseDereference, owner, 0, 0, 0);
            }
            if direct_op(EeGeModOp::ManagerRemove, manager, owner as isize, 0).is_none() {
                host(owner as *mut c_void, EeGeModOp::ManagerRemove, manager as *mut c_void, owner as isize, 0, 0);
            }
        }
    }

    /// `SetSubModel`: the old sub-model's parent cleared and its reference dropped, the new one referenced and
    /// parented.
    ///
    /// # Safety
    /// `model` is a live model or 0.
    unsafe fn set_sub_model(&mut self, model: usize, index: u32) {
        let old = at(&self.subs, index);
        if old != 0 {
            (*self.obj(old)).parent = 0;
            self.op(EeGeModOp::ModelBaseDereference, old, 0, 0, 0);
        }
        if model != 0 {
            cppobj::reference(model);
            (*self.obj(model)).parent = self.owner;
        }
        put(&mut self.subs, index, model);
    }

    /// `SizeOf`: the model manager's estimate of the model's and its sub-models' memory (`unsigned long`, wrapping):
    /// the object, its shared frames, sub-model slots, polygon and vertex arrays, and its record's names and frames.
    /// (The original's sum also counted the C++ name strings and materials the record replaced; the manager only
    /// keeps the total, which nothing shows.)
    ///
    /// # Safety
    /// The model's arrays and sub-models are live.
    pub unsafe fn size_of(&self) -> u32 {
        let info = &self.info;
        let names = info.tag_point_names.iter().chain(std::iter::once(&info.name));
        let mut size = 0xd8u32;
        size = size.wrapping_add(names.map(|n| n.len() as u32 + 1).fold(0, u32::wrapping_add));
        size = size.wrapping_add((self.shared.len() as u32).wrapping_mul(8));
        size = size.wrapping_add(self.frame_count.wrapping_mul(0x40 + 0x24 + 4 + POINTER));
        size = size.wrapping_add(self.sub_count.wrapping_mul(POINTER));
        for sub in self.sub_objects() {
            size = size.wrapping_add((*sub).size_of());
        }
        size = size.wrapping_add(self.lod_count.wrapping_mul(POINTER));
        for j in 0..self.lod_count {
            let array = at(&self.polygons, j);
            if array != 0 {
                size = size.wrapping_add(self.op(EeGeModOp::PolygonSizeOf, array, 0, 0, 0) as u32);
            }
        }
        let first = at(&self.vertices, 0);
        let vertex_size = if first != 0 { self.op(EeGeModOp::VertexSizeOf, first, 0, 0, 0) as u32 } else { 0 };
        let own_frames = self.frame_count.wrapping_sub(self.shared.len() as u32);
        size = size.wrapping_add(own_frames.wrapping_mul(vertex_size));
        let tags = info.tag_count() as u32;
        size.wrapping_add(own_frames.wrapping_mul(tags).wrapping_mul(0xc))
    }

    /// `Verify`: false when a frame's LOD 0 triangle has two equal corners within a material's range; then the
    /// sub-models', to the first that fails.
    ///
    /// # Safety
    /// The model's arrays and sub-models are live.
    pub unsafe fn verify(&self) -> bool {
        let polygons = at(&self.polygons, 0);
        let indices = self.gather_indices(polygons, self.polygon_count);
        let ranges: Vec<[u32; 3]> = self
            .info
            .materials
            .iter()
            .map(|m| {
                let (start, length) = m.lod_ranges.first().copied().unwrap_or_default();
                [start, length, m.vertex_start]
            })
            .collect();
        let mut result = true;
        for i in 0..self.frame_count {
            let array = at(&self.vertices, i);
            let points = self.gather_points(array, self.vertex_count);
            if !model_geom::frame_is_sound(&points, &indices, &ranges) {
                result = false;
            }
        }
        if result {
            for sub in self.sub_objects() {
                result = (*sub).verify();
                if !result {
                    break;
                }
            }
        }
        result
    }
}

// ---- the C++ forwarders' entry points

/// `GEModel(manager)`.
///
/// # Safety
/// `host` serves `owner` until `crate::ge::modobj::EeGeModel::destroy`.
pub unsafe fn ee_ge_mod_new(host: EeGeModHostFn, owner: *mut c_void, manager: *mut c_void) -> *mut EeGeModel {
    EeGeModel::create(host, owner as usize, manager as usize)
}

/// `StoreLoaded(model, shared frames)`.
///
/// # Safety
/// `p` is live; `model` a decoded model; `shared` is NULL or its frames hold its count of entries.
pub unsafe fn ee_ge_mod_store_loaded(
    p: *mut EeGeModel,
    model: *const CemModel,
    shared: *const EeGeSharedFrames,
) -> i32 {
    let entries: Vec<(u32, i32)> = EeGeSharedFrames::entries(shared).iter().map(|e| (e.frame, e.offset)).collect();
    (*p).store_loaded(&*model, &entries)
}

/// `Dereference` (GEModel's own).
///
/// # Safety
/// `p` is live; it may be freed.
pub unsafe fn ee_ge_mod_dereference(p: *mut EeGeModel) {
    EeGeModel::dereference(p);
}

/// The record of the C++ model `model` (R4.5b step 4: the facts its load made), as the readers that hold the model
/// read it.
///
/// # Safety
/// `model` is a live `GEModel`.
pub unsafe fn info_of(model: usize) -> Arc<ModelInfo> {
    Arc::clone((*cppobj::counted::<EeGeModel>(model)).info())
}

/// `GEPhysicalModel::SetModel` (and its constructor's, assignment's and destructor's model): the old model in
/// `slot` released (`Dereference`), the new one stored and referenced; NULL for none. Returns the new model's
/// [`ee_sim::geom::collision::CollisionModelId`].
///
/// # Safety
/// `slot` is a placed model's model member; the models are NULL or live C++ `GEModel`s.
pub unsafe fn ee_ge_pm_set_model(
    slot: *mut *mut c_void,
    model: *mut c_void,
) -> ee_sim::geom::collision::CollisionModelId {
    let old = *slot;
    if !old.is_null() {
        ee_ge_mod_dereference(crate::ge::cppobj::counted::<EeGeModel>(old as usize));
    }
    *slot = model;
    if !model.is_null() {
        crate::ge::cppobj::reference(model as usize);
        (*crate::ge::cppobj::counted::<EeGeModel>(model as usize)).collision_id
    } else {
        ee_sim::geom::collision::CollisionModelId::NULL
    }
}

/// A `GEPhysicalModel`'s members (lle/GEPhysicalModel.h, field for field): the location, the model (referenced), the
/// scale and the frame.
#[repr(C)]
pub struct PlacedModel {
    pub location: GeTransformation,
    pub model: *mut c_void,
    pub scale: f32,
    pub frame: u32,
}

/// `GEPhysicalModel::Intersects(viewport, orthographic)`: whether the placed model can be visible in the viewport
/// (`physical::model_visible`: its bounding sphere against the planes, or its box against the orthographic rectangle),
/// at its frame's internal transform, bounding radius and box (the model's record).
///
/// # Safety
/// `p` is a live `GEPhysicalModel` with a model; `viewport` is valid.
pub unsafe fn ee_ge_pm_visible(p: *const c_void, viewport: *const GeViewport, orthographic: bool) -> bool {
    let p = &*p.cast::<PlacedModel>();
    let info = (*cppobj::counted::<EeGeModel>(p.model as usize)).info();
    let frame = &info.frames[p.frame as usize];
    crate::ge::physical::model_visible(
        &p.location,
        p.scale,
        &frame.internal,
        info.center,
        frame.radius,
        &frame.bbox,
        &*viewport,
        orthographic,
    )
}

impl EeGeModel {
    pub fn vertex_count(&self) -> u32 {
        self.vertex_count
    }
    pub fn frame_count(&self) -> u32 {
        self.frame_count
    }
    pub fn polygon_count(&self) -> u32 {
        self.polygon_count
    }
    pub fn lod_count(&self) -> u32 {
        self.lod_count
    }
    pub fn vertex_array_handle(&self, frame: u32) -> usize {
        at(&self.vertices, frame)
    }
    pub fn polygon_array_handle(&self, lod: u32) -> usize {
        at(&self.polygons, lod)
    }

    /// The Rust vertex array of `frame` (None for a missing frame or a C++ array without one).
    ///
    /// # Safety
    /// The frame's vertex array handle, when not 0, is a live `CppArray` whose Rust array is an
    /// [`crate::geval::vertarr::EeGeVertexArray`] that outlives the borrow of `self`.
    unsafe fn vertex_array(&self, frame: u32) -> Option<&crate::geval::vertarr::EeGeVertexArray> {
        let handle = self.vertex_array_handle(frame);
        if handle == 0 {
            return None;
        }
        let arr = &*core::ptr::with_exposed_provenance::<cppobj::CppArray>(handle);
        arr.rust.cast::<crate::geval::vertarr::EeGeVertexArray>().as_ref()
    }

    /// The Rust polygon array of level of detail `lod` (None for a missing level or a C++ array without one).
    ///
    /// # Safety
    /// The level's polygon array handle, when not 0, is a live `CppArray` whose Rust array is an
    /// [`crate::geval::vertarr::EeGePolygonArray`] that outlives the borrow of `self`.
    unsafe fn polygon_array(&self, lod: u32) -> Option<&crate::geval::vertarr::EeGePolygonArray> {
        let handle = self.polygon_array_handle(lod);
        if handle == 0 {
            return None;
        }
        let arr = &*core::ptr::with_exposed_provenance::<cppobj::CppArray>(handle);
        arr.rust.cast::<crate::geval::vertarr::EeGePolygonArray>().as_ref()
    }

    /// Frame 0's points and texture coordinates as loaded (none without a frame-0 array): what the draws' vertex
    /// edits start from.
    ///
    /// # Safety
    /// The frame-0 vertex array, when there is one, is live.
    pub unsafe fn frame0_vertices(&self) -> (Vec<[f32; 3]>, Vec<[f32; 2]>) {
        use crate::geval::vertarr::EeGeVertexArray;
        match self.vertex_array(0) {
            Some(EeGeVertexArray::Standard(a)) => a.vertices().iter().map(|v| ([v.x, v.y, v.z], [v.tu, v.tv])).unzip(),
            Some(EeGeVertexArray::Color(a)) => a.vertices().iter().map(|v| ([v.x, v.y, v.z], [v.tu, v.tv])).unzip(),
            None => (Vec::new(), Vec::new()),
        }
    }

    /// `mSubModels`: the C++ sub-models (0 for an empty slot).
    pub fn sub_model_handles(&self) -> &[usize] {
        self.subs.as_deref().unwrap_or(&[])
    }
    /// Yields `(index, ptr)` for each non-null child `GEModel*` handle without exposing raw integer round-trips to callers.
    pub fn sub_model_ptrs(&self) -> impl Iterator<Item = (usize, crate::dx7::draw::Handle)> + '_ {
        self.sub_model_handles()
            .iter()
            .enumerate()
            .filter(|&(_, &addr)| addr != 0)
            .map(|(i, &addr)| (i, core::ptr::with_exposed_provenance_mut(addr)))
    }
    pub fn render_model_id(&self) -> Option<crate::renderer::model_store::ModelId> {
        self.render_model_id
    }
    pub fn set_render_model_id(&mut self, id: Option<crate::renderer::model_store::ModelId>) {
        self.render_model_id = id;
    }
    pub fn dynamic_render_model_id(&self) -> Option<crate::renderer::model_store::ModelId> {
        self.dynamic_render_model_id
    }
    pub fn set_dynamic_render_model_id(&mut self, id: Option<crate::renderer::model_store::ModelId>) {
        self.dynamic_render_model_id = id;
    }
    pub fn is_static_loaded(&self) -> bool {
        self.static_loaded
    }

    /// `GetParentModel()`: the C++ model this one is a sub-model of (0 for a root).
    pub fn parent_handle(&self) -> usize {
        self.parent
    }

    /// The model's facts as loaded (the readers' record: R4.5b step 4).
    pub fn info(&self) -> &Arc<ModelInfo> {
        &self.info
    }

    /// The draw state the draws set on this model as a root ([`Self::with_root_draw`]).
    pub fn draw_state(&self) -> &crate::renderer::model_store::ModelDrawState {
        &self.draw
    }

    /// `f` on the draw state a setter on model `p` writes: its root's (up the `parent` links), with `p`'s sub-model
    /// path from that root (empty for a root). A parent that does not list `p` ends the walk there.
    ///
    /// # Safety
    /// `p` is live, and so is every parent up its `parent` links.
    pub unsafe fn with_root_draw<R>(
        p: *mut Self,
        f: impl FnOnce(&mut crate::renderer::model_store::ModelDrawState, &[u32]) -> R,
    ) -> R {
        let mut path = Vec::new();
        let mut node = p;
        while (*node).parent != 0 {
            let parent: *mut Self = cppobj::counted((*node).parent);
            let me = (*node).owner;
            let Some(index) = (*parent).sub_model_handles().iter().position(|&h| h == me) else {
                break;
            };
            path.push(index as u32);
            node = parent;
        }
        path.reverse();
        f(&mut (*node).draw, &path)
    }
    #[cfg(test)]
    pub fn has_parent(&self) -> bool {
        self.parent != 0
    }
    #[cfg(test)]
    pub fn collision_id(&self) -> ee_sim::geom::collision::CollisionModelId {
        self.collision_id
    }

    /// Invalidates any cached `MeshKey` on this model.
    pub fn invalidate_mesh_key(&mut self) {
        self.cached_mesh_key = None;
    }

    /// Number of times `mesh_key` performed a full vertex/index hash on this model (test inspection).
    #[cfg(test)]
    pub(crate) fn mesh_key_computes(&self) -> u32 {
        self.mesh_key_computes
    }

    /// This GE model's mesh key: its name, its sub-model indices from the root, its vertex, frame and polygon counts,
    /// and a 64-bit content hash over its centre, level and material counts, frame-0 vertices and LOD-0 indices so
    /// distinct models with identical node names and counts (such as maple vs spruce tree variants) never collide.
    ///
    /// Cached on `self` against the frame-0 vertex array and LOD-0 polygon array write revisions and the draws'
    /// vertex edit, so steady frames reuse the key without re-hashing every vertex (the record's facts never change).
    /// The hash covers frame 0's vertices as `edit` shows them (R4.5b step 6: the scrolls and the beam's stretch are
    /// draw-state edits, no longer written into the arrays).
    ///
    /// # Safety
    /// The model's vertex arrays and polygon arrays are live.
    pub unsafe fn mesh_key(&mut self, path: &[u32], edit: Option<&VertexEdit>) -> crate::renderer::models::MeshKey {
        use crate::geval::vertarr::EeGeVertexArray;
        use crate::renderer::models::MeshHasher;
        let va0_handle = self.vertex_array_handle(0);
        let va0_rev = self.vertex_array(0).map_or(0, EeGeVertexArray::revision);
        let pa0_handle = self.polygon_array_handle(0);
        let pa0_rev = self.polygon_array(0).map_or(0, |a| a.0.revision());
        if let Some(cached) = self.cached_mesh_key.as_ref() {
            if cached.va0_handle == va0_handle
                && cached.va0_rev == va0_rev
                && cached.pa0_handle == pa0_handle
                && cached.pa0_rev == pa0_rev
                && cached.path.as_slice() == path
                && cached.edit.as_ref() == edit
            {
                return cached.key.clone();
            }
        }

        #[cfg(test)]
        {
            self.mesh_key_computes += 1;
        }

        let info = Arc::clone(&self.info);
        let (va0, pa0) = (self.vertex_array(0), self.polygon_array(0));
        let mut hasher = MeshHasher::default();
        for c in [info.center.x, info.center.y, info.center.z] {
            hasher.write_f32(c);
        }
        hasher.write_u32(self.lod_count);
        hasher.write_u32(info.materials.len() as u32);
        match va0 {
            Some(EeGeVertexArray::Standard(a)) => {
                hasher.write_u32(0);
                for (i, v) in a.vertices().iter().enumerate() {
                    let (point, uv) = edited(edit, i);
                    for c in point.unwrap_or([v.x, v.y, v.z]) {
                        hasher.write_f32(c);
                    }
                    hasher.write_f32(v.nx);
                    hasher.write_f32(v.ny);
                    hasher.write_f32(v.nz);
                    for c in uv.unwrap_or([v.tu, v.tv]) {
                        hasher.write_f32(c);
                    }
                }
            }
            Some(EeGeVertexArray::Color(a)) => {
                hasher.write_u32(1);
                for (i, v) in a.vertices().iter().enumerate() {
                    let (point, uv) = edited(edit, i);
                    for c in point.unwrap_or([v.x, v.y, v.z]) {
                        hasher.write_f32(c);
                    }
                    hasher.write_f32(v.nx);
                    hasher.write_f32(v.ny);
                    hasher.write_f32(v.nz);
                    hasher.write_u32(v.color);
                    for c in uv.unwrap_or([v.tu, v.tv]) {
                        hasher.write_f32(c);
                    }
                }
            }
            None => {}
        }
        if let Some(a) = pa0 {
            for &idx in a.0.indices() {
                hasher.write_u16(idx);
            }
        }
        let key = crate::renderer::models::MeshKey {
            name: info.name.clone(),
            path: path.to_vec(),
            vertices: self.vertex_count,
            frames: self.frame_count,
            polygons: self.polygon_count,
            content_hash: hasher.finish(),
        };
        self.cached_mesh_key = Some(CachedMeshKey {
            va0_handle,
            va0_rev,
            pa0_handle,
            pa0_rev,
            path: path.to_vec(),
            edit: edit.cloned(),
            key: key.clone(),
        });
        key
    }

    /// This GE model's mesh: every frame's vertex array (standard ones white, as the classic's copy), every level of
    /// detail's polygon array; the draws' vertex `edit` on frame 0 and on the frames that share frame 0's array.
    ///
    /// # Safety
    /// The model's vertex arrays and polygon arrays are live (see [`Self::vertex_array`], [`Self::polygon_array`]).
    pub unsafe fn mesh_data(&self, edit: Option<&VertexEdit>) -> crate::renderer::models::MeshData {
        use crate::geval::vertarr::EeGeVertexArray;
        use crate::renderer::models::{MeshData, ModelVertex};
        let vertex_count = self.vertex_count();
        let frame_count = self.frame_count();
        let lod_count = self.lod_count();
        let mut data = MeshData { vertex_count, frame_count, ..MeshData::default() };
        for frame in 0..frame_count {
            let mut vertices: Vec<ModelVertex> = match self.vertex_array(frame) {
                Some(EeGeVertexArray::Standard(a)) => a
                    .vertices()
                    .iter()
                    .map(|v| ModelVertex {
                        position: [v.x, v.y, v.z],
                        normal: [v.nx, v.ny, v.nz],
                        color: 0xffff_ffff,
                        uv: [v.tu, v.tv],
                    })
                    .collect(),
                Some(EeGeVertexArray::Color(a)) => a
                    .vertices()
                    .iter()
                    .map(|v| ModelVertex {
                        position: [v.x, v.y, v.z],
                        normal: [v.nx, v.ny, v.nz],
                        color: v.color,
                        uv: [v.tu, v.tv],
                    })
                    .collect(),
                None => Vec::new(),
            };
            vertices.resize(vertex_count as usize, ModelVertex::default());
            if edit.is_some() && self.vertex_array_handle(frame) == self.vertex_array_handle(0) {
                for (i, v) in vertices.iter_mut().enumerate() {
                    let (point, uv) = edited(edit, i);
                    v.position = point.unwrap_or(v.position);
                    v.uv = uv.unwrap_or(v.uv);
                }
            }
            data.vertices.extend(vertices);
        }
        for lod in 0..lod_count {
            let start = data.indices.len() as u32;
            if let Some(a) = self.polygon_array(lod) {
                data.indices.extend_from_slice(a.0.indices());
            }
            data.lods.push(start..data.indices.len() as u32);
        }
        data
    }

    /// Builds a [`crate::renderer::gltf_mesh::LoadedNode`] for this model node (without sub-models), uploading or
    /// reusing its mesh in `meshes` under `key` ([`Self::mesh_data`] with the draws' vertex `edit` on a `MeshTable`
    /// miss), its materials, bounding
    /// volumes and internal transforms from the record (the colour, opacity and texture are the loader's: white,
    /// opaque, none).
    ///
    /// # Safety
    /// The model's vertex and polygon arrays are live.
    pub unsafe fn build_loaded_node(
        &self,
        key: &crate::renderer::models::MeshKey,
        edit: Option<&VertexEdit>,
        meshes: &mut crate::renderer::models::MeshTable,
    ) -> crate::renderer::gltf_mesh::LoadedNode {
        use crate::renderer::gltf_mesh::{LoadedMaterial, LoadedNode, ModelBounds};

        let mesh = meshes.id(key.clone(), || self.mesh_data(edit));
        let lods = meshes.get(mesh).map(|e| e.lods.clone()).unwrap_or_default();
        let info = &self.info;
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
            frame_count: self.frame_count(),
            vertex_count: self.vertex_count(),
            sub_models: Vec::new(),
        }
    }
}

fn with_initialized_renderer<R>(f: impl FnOnce(&mut crate::renderer::Renderer) -> R) -> Option<R> {
    #[cfg(not(test))]
    {
        crate::gx::ffi::with_initialized_renderer(f)
    }
    #[cfg(test)]
    {
        tests::with_initialized_test_renderer(f)
    }
}

fn with_active_renderer<R>(f: impl FnOnce(&mut crate::renderer::Renderer) -> R) -> Option<R> {
    #[cfg(not(test))]
    {
        crate::gx::ffi::with_active_renderer(f)
    }
    #[cfg(test)]
    {
        tests::with_active_test_renderer(f)
    }
}

#[cfg(test)]
#[path = "modobj_tests.rs"]
pub(crate) mod tests;
