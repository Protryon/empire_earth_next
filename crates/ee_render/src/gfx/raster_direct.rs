//! The raster table's model, material and texture operations (the graphics + LLE cluster's third round: the C++
//! table's lambdas, EERenderObject.cpp's `gEERustRaster`, each the lambda's statements in their order). The
//! rasterizer's state, the screen and the camera stay the table's.
//!
//! A loaded model (`EeGfxModel::Loaded`) is a node of the model cache (R4.5b step 6): its draws' setters write its
//! root's draw state there. A model built in Rust (`EeGfxModel::Built`, R4.5b step 3) is the renderer's: its
//! operations are the table's (`renderer::built_models`). The operations are [`RasterTables`]' methods: a draw list
//! hands them the renderer's tables (live, per item) or its test log's own; no state is the module's.

#![allow(clippy::unnecessary_cast)] // c_ulong and c_long are u64 and i64 on LP64

use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_sim::geom::model_handle::ModelHandle;

use crate::gfx::beam::{self, EeGfxBeamVertex};
use crate::gfx::effect_reads::Gobj;
use crate::gfx::effects::{EeGfxColor, EeGfxTexCoord};
use crate::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex};
use crate::gfx::raster::{EeGfxModel, EeGfxTexture, ModelVolumes};
use crate::gfx::ro_media::RoMedia;
use crate::gfx::tags::CacheModels;
use crate::model_cache::ModelCache;
use crate::openformats::model_info::ModelInfo;
use crate::renderer::built_models::{BuiltModelId, BuiltModels, ModelCounts, TexAxis};
use crate::renderer::model_store::{ModelDrawState, ModelStore};
use crate::renderer::models::AddressMode;
use crate::renderer::scene_state::SceneState;
use crate::renderer::textures::{AnimatedTextures, MaterialTexture, TexturesHeld};

/// The renderer's tables a draw list's model, material and texture operations act on: the models built in Rust, the
/// animated textures, the 3D scene's draw state and (live) the model store a built model's draws leave entries in.
/// The live ones are the renderer's ([`with_live`]); the tests' are a `LogRaster`'s own ([`TestTables`]).
pub(crate) struct RasterTables<'a> {
    pub(crate) built: &'a mut BuiltModels,
    pub(crate) animated: TexturesHeld<'a, AnimatedTextures>,
    pub(crate) scene: &'a mut SceneState,
    pub(crate) model_store: Option<&'a mut ModelStore>,
    pub(crate) media: &'a mut RoMedia,
    /// The loaded models (the session's model cache).
    pub(crate) models: &'a ModelCache,
}

/// `f` on the renderer's tables (the graphics thread's renderer, under the system's lock).
#[cfg(not(test))]
pub(crate) fn with_live<R>(f: impl FnOnce(&mut RasterTables<'_>) -> R) -> R {
    crate::renderer::system::with_renderer(|r| f(&mut r.raster_tables()))
}

// the test builds have no renderer: no live list is made there
#[cfg(test)]
pub(crate) fn with_live<R>(_: impl FnOnce(&mut RasterTables<'_>) -> R) -> R {
    crate::gfx::raster::no_system::locked()
}

/// The tests' tables (a `LogRaster`'s, shared by its draw lists).
#[cfg(test)]
#[derive(Default)]
pub struct TestTables {
    pub(crate) built: BuiltModels,
    pub(crate) textures: crate::renderer::textures::TextureLibrary,
    pub(crate) scene: SceneState,
    pub(crate) media: RoMedia,
}

#[cfg(test)]
impl std::fmt::Debug for TestTables {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TestTables")
    }
}

#[cfg(test)]
impl TestTables {
    pub(crate) fn tables(&mut self) -> RasterTables<'_> {
        RasterTables {
            built: &mut self.built,
            animated: self.textures.animated(),
            scene: &mut self.scene,
            model_store: None,
            media: &mut self.media,
            models: crate::model_cache::cache(),
        }
    }
}

/// A model's `Reference` (the effects' plane models: effect_obj.rs), on the renderer's tables.
pub(crate) fn reference(m: EeGfxModel) {
    match m {
        EeGfxModel::None => {}
        // TODO(r4-gfx threads the callers): the session's media, handed down
        EeGfxModel::Loaded(h) => crate::media::current().models.reference(h),
        EeGfxModel::Built(_) => with_live(|t| t.reference(m)),
    }
}

/// A built model's `Dereference` (effect_obj.rs), on the renderer's tables.
pub(crate) fn dereference_built(id: BuiltModelId) {
    with_live(|t| t.dereference_built(id));
}

/// `GetFrameTexture(frame)` (format 0) of a texture with `frame` in its frames: frame 0 is the texture itself, any
/// other that fixed frame of it.
fn frame_texture(t: EeGfxTexture, frame: u32) -> Option<MaterialTexture> {
    let m = t.material()?;
    Some(if frame == 0 { m } else { MaterialTexture { texture: m.texture, frame: Some(frame) } })
}

impl RasterTables<'_> {
    /// A loaded model's record (its facts as loaded: R4.5b step 4; a stale handle's, a model as constructed).
    fn info(&self, m: ModelHandle) -> std::sync::Arc<ModelInfo> {
        self.models.info(m).unwrap_or_else(ModelInfo::constructed)
    }

    fn with_built<R>(&mut self, f: impl FnOnce(&mut BuiltModels) -> R) -> R {
        f(&mut *self.built)
    }

    fn with_animated<R>(&mut self, f: impl FnOnce(&mut AnimatedTextures) -> R) -> R {
        f(&mut self.animated)
    }

    /// `CreateModel(polygons, vertices, 1, 0, 1, sub_models, name, flags)` as a model built in Rust (flags 1: a vertex
    /// array with colours).
    pub(crate) fn create_model(&mut self, counts: ModelCounts, name: &str, flags: u32) -> EeGfxModel {
        EeGfxModel::Built(self.with_built(|b| b.create(counts, name, flags == 1)))
    }

    /// `CreateSubModel(polygons, vertices, 1, 0, 1, 0, 0, 0, parent)` of a built model (none for any other).
    pub(crate) fn create_sub_model(&mut self, polygons: u32, vertices: u32, parent: EeGfxModel) -> EeGfxModel {
        match parent {
            EeGfxModel::Built(id) => {
                self.with_built(|b| b.create_sub(polygons, vertices, id)).map_or(EeGfxModel::NULL, EeGfxModel::Built)
            }
            EeGfxModel::None | EeGfxModel::Loaded(_) => EeGfxModel::NULL,
        }
    }

    /// A built mesh's set values into a built model (`EEEffectMesh::Store`).
    pub(crate) fn store_mesh(&mut self, m: EeGfxModel, vertices: &[EeGfxMeshVertex], triangles: &[EeGfxMeshTriangle]) {
        if let EeGfxModel::Built(id) = m {
            self.with_built(|b| b.store_mesh(id, vertices, triangles));
        }
    }

    /// `f` on the draw state a setter on `m` writes (its root's, at `m`'s sub-model path: R4.5b step 1, the draws'
    /// per-frame state as a `ModelDrawState` instead of the model's own fields); None for no model or a stale one.
    fn edit_draw<R>(&mut self, m: EeGfxModel, f: impl FnOnce(&mut ModelDrawState, &[u32]) -> R) -> Option<R> {
        match m {
            EeGfxModel::None => None,
            EeGfxModel::Loaded(h) => self.models.with_root_draw(h, f),
            EeGfxModel::Built(id) => self.with_built(|b| b.with_draw(id, f)),
        }
    }

    /// `m`'s own path from its root (`[]` for a root or a stale model).
    fn own_path(&mut self, m: EeGfxModel) -> Vec<u32> {
        self.edit_draw(m, |_, path| path.to_vec()).unwrap_or_default()
    }

    // The mesh operations below (the vertices, the bounding volumes, the normals, material 0's ranges) are the procedural
    // models' (R4.5b step 3): every one is built in Rust, so a loaded model has none of them done (0, nothing).

    /// The vertex array's size (`GetSize()`).
    pub(crate) fn vertex_count(&mut self, m: EeGfxModel) -> u32 {
        match m {
            EeGfxModel::Built(id) => self.with_built(|b| b.vertex_count(id)),
            EeGfxModel::None | EeGfxModel::Loaded(_) => 0,
        }
    }

    /// `GetVertexArray(0)->GetPoint(point, index)`.
    pub(crate) fn vertex_point(&mut self, m: EeGfxModel, index: u32) -> Ge3DPoint {
        match m {
            EeGfxModel::Built(id) => self.with_built(|b| b.vertex_point(id, index)),
            EeGfxModel::None | EeGfxModel::Loaded(_) => Ge3DPoint::default(),
        }
    }

    /// `GetVertexArray(0)->SetPoint(point, index)`.
    pub(crate) fn set_vertex_point(&mut self, m: EeGfxModel, index: u32, point: &Ge3DPoint) {
        if let EeGfxModel::Built(id) = m {
            self.with_built(|b| b.set_vertex_point(id, index, point));
        }
    }

    pub(crate) fn opacity(&mut self, m: EeGfxModel, opacity: f32) {
        self.edit_draw(m, |d, path| d.set_opacity(path, opacity));
    }

    pub(crate) fn transform(&mut self, m: EeGfxModel, t: &GeTransformation) {
        self.edit_draw(m, |d, path| d.set_post(path, t.m));
    }

    pub(crate) fn pre_transform(&mut self, m: EeGfxModel, t: &GeTransformation) {
        self.edit_draw(m, |d, path| d.set_pre(path, t.m));
    }

    /// The post-model transformation `t` scaled by (x, y, z) (`GETransformation::Scale`).
    pub(crate) fn transform_scaled(&mut self, m: EeGfxModel, t: &GeTransformation, x: f32, y: f32, z: f32) {
        let mut scaled = *t;
        scaled.scale(x, y, z);
        self.edit_draw(m, |d, path| d.set_post(path, scaled.m));
    }

    pub(crate) fn scale(&mut self, m: EeGfxModel, scale: f32) {
        self.edit_draw(m, |d, path| d.set_scale(path, scale));
    }

    pub(crate) fn frame(&mut self, m: EeGfxModel, frame: u32) {
        self.edit_draw(m, |d, path| d.set_frame(path, frame));
    }

    /// `SetGraphicsNextFrame(next)`, then `SetFractionalFramePosition(fraction)`.
    pub(crate) fn tween(&mut self, m: EeGfxModel, next: u32, fraction: f32) {
        self.edit_draw(m, |d, path| d.set_tween(path, next, fraction));
    }

    pub(crate) fn bounds(&mut self, m: EeGfxModel) {
        if let EeGfxModel::Built(id) = m {
            self.with_built(|b| b.compute_bounds(id));
        }
    }

    pub(crate) fn normals(&mut self, m: EeGfxModel) {
        if let EeGfxModel::Built(id) = m {
            self.with_built(|b| b.compute_normals(id));
        }
    }

    pub(crate) fn reference(&mut self, m: EeGfxModel) {
        match m {
            EeGfxModel::None => {}
            EeGfxModel::Loaded(h) => self.models.reference(h),
            EeGfxModel::Built(id) => self.with_built(|b| b.reference(id)),
        }
    }

    pub(crate) fn dereference(&mut self, m: EeGfxModel) {
        match m {
            EeGfxModel::None => {}
            EeGfxModel::Loaded(h) => self.models.dereference(h),
            EeGfxModel::Built(id) => self.dereference_built(id),
        }
    }

    /// `GetSubModel(i)`.
    pub(crate) fn sub_model(&mut self, m: EeGfxModel, i: u32) -> EeGfxModel {
        match m {
            EeGfxModel::None => EeGfxModel::NULL,
            EeGfxModel::Loaded(h) => EeGfxModel::loaded(self.models.sub_model(h, i)),
            EeGfxModel::Built(id) => {
                self.with_built(|b| b.sub_model(id, i)).map_or(EeGfxModel::NULL, EeGfxModel::Built)
            }
        }
    }

    /// `GetBoundingRadius(0)`.
    pub(crate) fn bounding_radius(&mut self, m: EeGfxModel) -> f32 {
        match m {
            EeGfxModel::None => 0.0,
            EeGfxModel::Loaded(h) => self.info(h).radius(0).unwrap_or_default(),
            EeGfxModel::Built(id) => self.with_built(|b| b.bounding_radius(id)),
        }
    }

    /// A built model's centre, radius and box (None for a loaded model or a stale one).
    pub(crate) fn bounding_volumes(&mut self, m: EeGfxModel) -> Option<ModelVolumes> {
        match m {
            EeGfxModel::Built(id) => self.with_built(|b| b.bounding_volumes(id)),
            EeGfxModel::None | EeGfxModel::Loaded(_) => None,
        }
    }

    /// `GetMaterial(0)->SetTexture(texture, screen)` (in the draw state: R4.5b step 2).
    pub(crate) fn material_texture(&mut self, m: EeGfxModel, t: EeGfxTexture) {
        let texture = t.material();
        self.edit_draw(m, |d, path| d.set_material_texture(path, 0, texture));
    }

    /// `SetTexture(texture, screen)`: every material's, the sub-models' too (in the draw state).
    pub(crate) fn own_texture(&mut self, m: EeGfxModel, t: EeGfxTexture) {
        let texture = t.material();
        // the paths of `m` and of all its sub-models below it, each with its material count
        let paths = match m {
            EeGfxModel::None => return,
            EeGfxModel::Loaded(h) => {
                let mut paths = Vec::new();
                let mut queue = vec![(self.info(h), self.own_path(m))];
                while let Some((node, path)) = queue.pop() {
                    for (j, sub) in node.sub_models.iter().enumerate() {
                        let mut sub_path = path.clone();
                        sub_path.push(j as u32);
                        // (an empty slot: the original called through it)
                        queue.push((sub.clone().unwrap_or_else(ModelInfo::constructed), sub_path));
                    }
                    paths.push((path, node.materials.len()));
                }
                paths
            }
            EeGfxModel::Built(id) => self.with_built(|b| b.material_paths(id)),
        };
        self.edit_draw(m, |d, _| {
            for (path, count) in &paths {
                for i in 0..*count {
                    d.set_material_texture(path, i, texture);
                }
            }
        });
    }

    /// `GetMaterial(0)->SetColor(color)` (in the draw state: R4.5b step 2).
    pub(crate) fn color(&mut self, m: EeGfxModel, c: EeGfxColor) {
        self.edit_draw(m, |d, path| d.set_material_color(path, 0, [c.red, c.green, c.blue]));
    }

    /// `GetMaterial(0)->SetOpacity(opacity)` (in the draw state).
    pub(crate) fn material_opacity(&mut self, m: EeGfxModel, opacity: f32) {
        self.edit_draw(m, |d, path| d.set_material_opacity(path, 0, opacity));
    }

    /// Material 0's ranges: polygons from 0 (LOD 0), vertices from 0.
    pub(crate) fn material_ranges(&mut self, m: EeGfxModel, polygons: u32, vertices: u32) {
        if let EeGfxModel::Built(id) = m {
            self.with_built(|b| b.material_ranges(id, polygons, vertices));
        }
    }

    /// Vertex array 0's points (and normals) copied from `from` to `to`, as many as both have (the farm's ground and
    /// crops into their draw copies).
    pub(crate) fn copy_vertices(&mut self, from: EeGfxModel, to: EeGfxModel, with_normals: bool) {
        if let (EeGfxModel::Built(from), EeGfxModel::Built(to)) = (from, to) {
            self.with_built(|b| b.copy_vertices(from, to, with_normals));
        }
    }

    /// A loaded model's frame-0 points and texture coordinates as the draws show them now: its draw-state vertex edit's,
    /// else the loaded ones.
    fn shown_vertices(&mut self, h: ModelHandle) -> (Vec<[f32; 3]>, Vec<[f32; 2]>) {
        let (mut points, mut uvs) = self.models.mesh(h).map(|mesh| mesh.frame0_vertices()).unwrap_or_default();
        let m = EeGfxModel::Loaded(h);
        self.edit_draw(m, |d, path| {
            if let Some(e) = d.vertex_edit(path) {
                if let Some(edited) = &e.shown.points {
                    points.clone_from(edited);
                }
                if let Some(edited) = &e.shown.uvs {
                    uvs.clone_from(edited);
                }
            }
        });
        (points, uvs)
    }

    /// Each vertex's coordinate `axis` moved by `delta`; with `keep`, given back by [`restore`] after the draw. A loaded
    /// model's scroll is a vertex edit in its draw state (R4.5b step 6: the loaded mesh is never written); a built model's
    /// is its own mesh's.
    fn scroll(&mut self, m: EeGfxModel, axis: TexAxis, delta: f32, keep: bool) {
        match m {
            EeGfxModel::None => {}
            EeGfxModel::Loaded(h) => {
                let (_, mut uvs) = self.shown_vertices(h);
                let which = axis.index();
                for uv in &mut uvs {
                    uv[which] += delta;
                }
                if keep {
                    self.edit_draw(m, |d, path| d.push_vertex_edit(path, None, uvs));
                } else {
                    self.edit_draw(m, |d, path| d.set_vertex_uvs(path, uvs));
                }
            }
            EeGfxModel::Built(id) => self.with_built(|b| b.scroll(id, axis, delta, keep)),
        }
    }

    fn restore(&mut self, m: EeGfxModel, axis: TexAxis) {
        match m {
            EeGfxModel::None => {}
            EeGfxModel::Loaded(_) => {
                self.edit_draw(m, |d, path| d.pop_vertex_edit(path));
            }
            EeGfxModel::Built(id) => self.with_built(|b| b.restore(id, axis)),
        }
    }

    pub(crate) fn scroll_v(&mut self, m: EeGfxModel, delta: f32) {
        self.scroll(m, TexAxis::V, delta, true);
    }

    pub(crate) fn restore_v(&mut self, m: EeGfxModel) {
        self.restore(m, TexAxis::V);
    }

    pub(crate) fn scroll_u(&mut self, m: EeGfxModel, delta: f32) {
        self.scroll(m, TexAxis::U, delta, true);
    }

    pub(crate) fn restore_u(&mut self, m: EeGfxModel) {
        self.restore(m, TexAxis::U);
    }

    /// The v coordinates moved by `delta`, nothing kept.
    pub(crate) fn shift_v(&mut self, m: EeGfxModel, delta: f32) {
        self.scroll(m, TexAxis::V, delta, false);
    }

    /// The draw-state paths of a loaded model's sub-models (its own path, then each sub-model's index).
    fn sub_paths(&mut self, m: ModelHandle) -> Vec<Vec<u32>> {
        let own = self.own_path(EeGfxModel::Loaded(m));
        (0..self.info(m).sub_models.len() as u32)
            .map(|j| {
                let mut path = own.clone();
                path.push(j);
                path
            })
            .collect()
    }

    /// EEE3DTracerBeam::DrawPass6's self.stretch (0xfca9b): frame 0's vertices stretched (beam.rs) and the sub-models'
    /// frame-0 internal ys stretched, both in the draw state (the model's mesh and transforms untouched), the bounding
    /// volumes. The beam is a loaded model: nothing for a built one.
    pub(crate) fn stretch(&mut self, m: EeGfxModel, length: f32, width: f32, scroll: f32) {
        let EeGfxModel::Loaded(p) = m else { return };
        let (points, uvs) = self.shown_vertices(p);
        let mut stretched: Vec<EeGfxBeamVertex> = points
            .iter()
            .zip(&uvs)
            .map(|(&[x, y, z], &[u, v])| EeGfxBeamVertex {
                point: Ge3DPoint { x, y, z },
                coord: EeGfxTexCoord { u, v },
            })
            .collect();
        beam::stretch(&mut stretched, length, width, scroll);
        let points = stretched.iter().map(|v| [v.point.x, v.point.y, v.point.z]).collect();
        let uvs = stretched.iter().map(|v| [v.coord.u, v.coord.v]).collect();
        self.edit_draw(m, |d, path| d.push_vertex_edit(path, Some(points), uvs));
        let node = self.info(p);
        for (j, path) in self.sub_paths(p).into_iter().enumerate() {
            let mut t = node.sub_model(j).and_then(|sub| sub.internal(0)).unwrap_or(GeTransformation::IDENTITY);
            t.m[1][3] = beam::stretch_y(t.y(), length);
            self.edit_draw(m, |d, _| d.set_internal_frame0(&path, Some(t.m)));
        }
        self.bounds(m);
    }

    /// The stretch put back: the vertices, the sub-models' internal transforms.
    pub(crate) fn unstretch(&mut self, m: EeGfxModel) {
        let EeGfxModel::Loaded(p) = m else { return };
        self.edit_draw(m, |d, path| d.pop_vertex_edit(path));
        for path in self.sub_paths(p) {
            self.edit_draw(m, |d, _| d.set_internal_frame0(&path, None));
        }
    }

    /// A gate side's sub-model 0 placed against its internal offset (EEROUnits::DrawUnitModel): its post-model
    /// transformation's position minus the internal one's times `scale`; the transformation set (in the draw state). A
    /// unit's loaded model: the identity for a built one.
    pub(crate) fn sub_model_offset(&mut self, m: EeGfxModel, scale: f32) -> GeTransformation {
        let EeGfxModel::Loaded(p) = m else { return GeTransformation::IDENTITY };
        let path = self.sub_paths(p).swap_remove(0);
        // (a model's post-model transformation is the identity until a draw sets one)
        let mut t = self
            .edit_draw(m, |d, _| d.post(&path))
            .flatten()
            .map_or(GeTransformation::IDENTITY, |m| GeTransformation { m });
        let i = self.info(p).sub_model(0).and_then(|sub| sub.internal(0)).unwrap_or(GeTransformation::IDENTITY);
        // (the C++'s `* -1.0f`: a negation, bit for bit)
        t.m[0][3] = -(i.x() * scale);
        t.m[1][3] = -(i.y() * scale);
        t.m[2][3] = -(i.z() * scale);
        self.edit_draw(m, |d, _| d.set_post(&path, t.m));
        t
    }

    /// `GetFrameCount` of a texture: its animated texture's frames; a fixed frame of one has none of its own (the
    /// original's frame textures had no frame array).
    fn frame_count(&mut self, t: EeGfxTexture) -> u32 {
        match t.material() {
            Some(m) if m.frame.is_none() => self.with_animated(|a| a.frame_count(m.texture)),
            _ => 0,
        }
    }

    /// A unit model's frame textures (EEROUnits::DrawUnitModel 0x515cc7: past the frame count, frame 0): for each
    /// material after the first, its frame of `texture`, then every sub-model's materials' frames (those in range), in
    /// the draw state. (The original set the sub-models' frames again for each material after the first: the same
    /// frames each time.) A unit's loaded model: nothing for a built one (one material).
    pub(crate) fn frame_textures(&mut self, m: EeGfxModel, t: EeGfxTexture) {
        let EeGfxModel::Loaded(p) = m else { return };
        // the materials' texture indices: the model's record's (R4.5b step 4)
        let node = self.info(p);
        let count = node.materials.len();
        if t.is_none() || count <= 1 {
            return;
        }
        let own = self.own_path(m);
        let frames = self.frame_count(t);
        let mut sets = Vec::new();
        for (i, material) in node.materials.iter().enumerate().skip(1) {
            let index = material.texture_index;
            // (past the frames, frame 0: none for a fixed frame's texture, which has no frames)
            let frame =
                if index < frames { frame_texture(t, index) } else { frame_texture(t, 0).filter(|_| frames > 0) };
            sets.push((own.clone(), i, frame));
        }
        for (s, sub) in node.sub_models.iter().enumerate() {
            let Some(sub) = sub else { continue };
            let mut path = own.clone();
            path.push(s as u32);
            for (j, material) in sub.materials.iter().enumerate() {
                let index = material.texture_index;
                if index < frames {
                    sets.push((path.clone(), j, frame_texture(t, index)));
                }
            }
        }
        self.edit_draw(m, |d, _| {
            for (path, i, texture) in &sets {
                d.set_material_texture(path, *i, *texture);
            }
        });
    }

    /// `SetFrame(frame)`: the frame the renderer's texture shows from now (a fixed frame's texture follows no frame).
    pub(crate) fn texture_frame(&mut self, t: EeGfxTexture, frame: u32) {
        if let Some(m) = t.material().filter(|m| m.frame.is_none()) {
            self.with_animated(|a| a.set_frame(m.texture, frame));
        }
    }

    /// `SetStageTextureAddressingMode(kAddressingWrap)`: the renderer's texture sampled wrapped from now.
    pub(crate) fn texture_wrap(&mut self, t: EeGfxTexture) {
        if let Some(m) = t.material() {
            self.with_animated(|a| a.set_address_mode(m.texture, AddressMode::Wrap));
        }
    }

    /// A built model's `Dereference` (it goes at its last: its draws' store entries with it).
    pub(crate) fn dereference_built(&mut self, id: BuiltModelId) {
        for model in self.built.dereference(id) {
            if let Some(store) = self.model_store.as_deref_mut() {
                store.remove(model);
            }
        }
    }
}

impl RasterTables<'_> {
    /// `SetGroupColor(color, part)` of a graphic object (`EEGraphicObject*`): its tag store's colour groups (tags.rs).
    pub(crate) fn group_color(&mut self, object: Gobj, c: EeGfxColor, part: u32) {
        if let Some(tags) = object.tags() {
            tags.set_color(&CacheModels(self.models), part as usize, [c.red, c.green, c.blue]);
        }
    }
}

// ---- the 3D scene's draw state (the renderer's, R4 step 5 part 2)

/// The 3D scene's draw state, to read or set (the effects' and units' render states, ambient and fog): the renderer's,
/// for the callers outside a draw list (effect_batch.rs's recorder, the table's scene reads).
#[cfg(not(test))]
pub(crate) fn scene<R>(f: impl FnOnce(&mut SceneState) -> R) -> R {
    crate::gx::ffi::with_renderer(|r| f(r.scene_state_mut()))
}

// the test builds have no renderer: the tests' recorders carry their own scene state (effect_batch.rs)
#[cfg(test)]
pub(crate) fn scene<R>(_: impl FnOnce(&mut SceneState) -> R) -> R {
    crate::gfx::raster::no_system::locked()
}

#[cfg(test)]
#[path = "raster_direct_tests.rs"]
mod tests;
