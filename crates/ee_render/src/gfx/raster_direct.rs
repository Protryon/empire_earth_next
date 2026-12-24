//! What a draw list changes in the renderer's tables: the models built in Rust (`renderer::built_models`) made, filled
//! and counted, and the animated textures' addressing. The operations are [`RasterTables`]' methods: a draw list hands
//! them the renderer's tables (live) or its test log's own; no state is the module's.

#![allow(clippy::unnecessary_cast)] // c_ulong and c_long are u64 and i64 on LP64

use ee_base::math::types::Ge3DPoint;

use crate::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex};
use crate::gfx::raster::{EeGfxModel, EeGfxTexture};
use crate::gfx::ro_media::SceneMedia;
use crate::model_cache::ModelCache;
use crate::renderer::built_models::{BuiltModelId, BuiltModels, ModelCounts};
use crate::renderer::model_store::ModelStore;
use crate::renderer::models::AddressMode;
use crate::renderer::textures::{AnimatedTextures, TexturesHeld};

/// The renderer's tables a draw list's model, material and texture operations act on: the models built in Rust, the
/// animated textures and (live) the model store a built model's draws leave entries in.
/// The live ones are the renderer's; the tests' are a `LogRaster`'s own ([`TestTables`]).
pub(crate) struct RasterTables<'a> {
    pub(crate) built: &'a mut BuiltModels,
    pub(crate) animated: TexturesHeld<'a, AnimatedTextures>,
    pub(crate) model_store: Option<&'a mut ModelStore>,
    pub(crate) media: &'a mut SceneMedia,
    /// The loaded models (the session's model cache).
    pub(crate) models: &'a ModelCache,
}

/// The tests' tables (a `LogRaster`'s, shared by its draw lists).
#[cfg(test)]
#[derive(Default)]
pub struct TestTables {
    models: ModelCache,
    pub(crate) built: BuiltModels,
    pub(crate) textures: crate::renderer::textures::TextureLibrary,
    pub(crate) media: SceneMedia,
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
            model_store: None,
            media: &mut self.media,
            models: &self.models,
        }
    }
}

impl RasterTables<'_> {
    fn with_built<R>(&mut self, f: impl FnOnce(&mut BuiltModels) -> R) -> R {
        f(&mut *self.built)
    }

    fn with_animated<R>(&mut self, f: impl FnOnce(&mut AnimatedTextures) -> R) -> R {
        f(&mut self.animated)
    }

    /// `CreateModel(polygons, vertices, 1, 0, 1, 0, name, flags)` as a model built in Rust (flags 1: a vertex
    /// array with colours).
    pub(crate) fn create_model(&mut self, counts: ModelCounts, name: &str, flags: u32) -> EeGfxModel {
        EeGfxModel::Built(self.with_built(|b| b.create(counts, name, flags == 1)))
    }

    /// A built mesh's set values into a built model (`EEEffectMesh::Store`).
    pub(crate) fn store_mesh(&mut self, m: EeGfxModel, vertices: &[EeGfxMeshVertex], triangles: &[EeGfxMeshTriangle]) {
        if let EeGfxModel::Built(id) = m {
            self.with_built(|b| b.store_mesh(id, vertices, triangles));
        }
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

    /// Material 0's ranges: polygons from 0 (LOD 0), vertices from 0.
    pub(crate) fn material_ranges(&mut self, m: EeGfxModel, polygons: u32, vertices: u32) {
        if let EeGfxModel::Built(id) = m {
            self.with_built(|b| b.material_ranges(id, polygons, vertices));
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
        if let Some(model) = self.built.dereference(id) {
            if let Some(store) = self.model_store.as_deref_mut() {
                store.remove(model);
            }
        }
    }
}
