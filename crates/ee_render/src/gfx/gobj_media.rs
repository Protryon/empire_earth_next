//! `EEGraphicObject`'s media (EEGraphicObject.cpp 0xd85ed LoadMedia, 0xd907e UnloadMedia, 0xd8b09 LoadTexture,
//! 0xd76a1 CollectParts; the graphics + LLE cluster's third round): the first use loads the shared model, the shadow
//! model and texture, each part's texture and model (the animated parts that share frames with the frames their
//! model shares), the sounds and the part scan; the last use releases them in the
//! original's order.
//!
//! The row's definition never changes. What a load leaves is in [`LoadedGraphic`], behind the row's own lock.

#[cfg(test)]
use ee_data::tables::GraphicFramePart;
pub use ee_sim::geom::graphic::frame_maps;

use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_data::tables::EE_DATA_GRAPHIC_STATES;

use crate::gestate::StageOperation;
use crate::gfx::raster::{EeGfxTextureLoad, ADDRESSING_WRAP, MIP_FILTER_POINT};
use crate::model_cache::ModelCache;
use crate::openformats::model_info::ModelInfo;
use crate::renderer::textures::AnimatedTextureId;
pub use ee_sim::geom::graphic::PartModels;
use ee_sim::geom::graphic::{part_kind, row_models, scan_parts, wheel_radius, ModelKey, PartKind};
use ee_sim::geom::graphic_store::{GraphicDefinition, GraphicRow, RowMedia};
use ee_sim::geom::model_handle::ModelHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// The parts of a graphic object (`EEGraphicObject::mModels`, `mTextures`, the names, the sounds).
const PARTS: usize = EE_DATA_GRAPHIC_STATES;

/// The parts of the loaded shared model.
#[derive(Default)]
pub struct GraphicParts {
    pub turrets: Vec<EeTurretPart>,
    pub orbitals: Vec<ModelHandle>,
    pub wheels: Vec<ModelHandle>,
}

/// `EETurretPart` (ee/EEGraphicObject.h).
#[allow(non_snake_case)]
#[derive(Clone, Copy)]
pub struct EeTurretPart {
    pub mPosition: Ge3DPoint,
    pub mTransformation: GeTransformation,
    pub mModel: Option<ModelHandle>,
}

/// A material that takes the player's colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerMaterial {
    pub model: ModelHandle,
    pub material: usize,
}

/// The "player color" materials of `model` and its sub-models, depth first.
fn player_materials(models: &ModelCache, model: ModelHandle, found: &mut Vec<PlayerMaterial>) {
    let info = models.info(model).unwrap_or_else(ModelInfo::constructed);
    for (material, _) in info.materials.iter().enumerate().filter(|(_, m)| m.name.as_slice() == b"player color") {
        found.push(PlayerMaterial { model, material });
    }
    for sub in models.sub_models(model).into_iter().flatten() {
        player_materials(models, sub, found);
    }
}

/// What the renderer loads for a graphic.
#[allow(non_snake_case)]
#[derive(Default)]
pub struct LoadedGraphic {
    /// The "player color" materials of each animation's model.
    pub colors: [Vec<PlayerMaterial>; PARTS],
    pub mTextures: [Option<AnimatedTextureId>; PARTS],
    pub mModels: [Option<ModelHandle>; PARTS],
    pub mModel: Option<ModelHandle>,
    pub mTexture: Option<AnimatedTextureId>,
    pub mShadowModel: Option<ModelHandle>,
    pub mShadowTexture: Option<AnimatedTextureId>,
    pub parts: GraphicParts,
}

/// Loads and releases a row's media. The game supplies it with the table.
pub trait GraphicMediaLoader: Send + Sync {
    /// Have [`GraphicMedia::load`] called for the row. Never waits: the caller may hold the World.
    fn want(&self, row: Arc<GraphicRow>);
    fn load(&self, row: &GraphicRow) -> LoadedGraphic;
    fn unload(&self, row: &GraphicRow, loaded: LoadedGraphic);
}

/// The renderer's side of a graphic row. Its media is loaded once, by the first one who asks, and stays until the row's
/// table is replaced and nothing holds the row any more.
pub struct GraphicMedia {
    /// None once the row is retired: the loader keeps the renderer's caches alive.
    loader: Mutex<Option<Arc<dyn GraphicMediaLoader>>>,
    /// None until the load is done.
    loaded: Mutex<Option<LoadedGraphic>>,
    asked: AtomicBool,
}

impl RowMedia for GraphicMedia {}

impl GraphicMedia {
    pub fn new(loader: Arc<dyn GraphicMediaLoader>) -> Self {
        Self { loader: Mutex::new(Some(loader)), loaded: Default::default(), asked: Default::default() }
    }

    /// Media that is loaded already and has no loader.
    #[cfg(test)]
    pub fn with_loaded(loaded: LoadedGraphic) -> Box<dyn RowMedia> {
        Box::new(Self { loader: Default::default(), loaded: Mutex::new(Some(loaded)), asked: Default::default() })
    }

    /// The media of `row`, in a table the game made.
    pub fn of(row: &GraphicRow) -> Option<&Self> {
        let media: &dyn std::any::Any = row.media()?;
        media.downcast_ref()
    }

    /// Whether nothing asked for the row before. The one who did sees that it loads.
    pub fn first_request(&self) -> bool {
        !self.asked.swap(true, Ordering::Relaxed)
    }

    /// Have the row loaded, unless someone asked before.
    pub fn ask(&self, row: &Arc<GraphicRow>) {
        if self.first_request() {
            let loader = self.loader.lock().unwrap().clone();
            if let Some(loader) = loader {
                loader.want(row.clone());
            }
        }
    }

    /// Load the row on this thread, after its first request. The caller holds the row, so that nobody retires it.
    pub fn load(&self, row: &GraphicRow) {
        let loader = self.loader.lock().unwrap().clone();
        if let Some(loader) = loader {
            // Drawings read `loaded` while they hold the World: load outside it.
            let loaded = loader.load(row);
            *self.loaded() = Some(loaded);
        }
    }

    /// Held only to read or to replace what is loaded, never during a load.
    pub fn loaded(&self) -> MutexGuard<'_, Option<LoadedGraphic>> {
        crate::media::not_in_a_tick("a graphic's media");
        self.loaded.lock().unwrap()
    }

    /// What is loaded, for a drawing. The first drawing of a row that nobody asked for asks for it and gets nothing yet:
    /// the row appears in the first frame after its load.
    pub fn drawn(&self, row: &Arc<GraphicRow>) -> MutexGuard<'_, Option<LoadedGraphic>> {
        let loaded = self.loaded();
        if loaded.is_some() {
            return loaded;
        }
        drop(loaded);
        self.ask(row);
        self.loaded()
    }

    /// Release what a row has loaded that nothing can reach any more.
    pub fn retire(&self, row: &GraphicRow) {
        let Some(loader) = self.loader.lock().unwrap().take() else { return };
        let loaded = self.loaded().take();
        if let Some(loaded) = loaded {
            loader.unload(row, loaded);
        }
    }
}

#[derive(Clone, Copy)]
pub struct EeGfxGobjHost<'a> {
    pub textures: &'a crate::renderer::textures::TextureLibrary,
    /// The renderer's texture `name` loaded as `load` asks (`gTextureManager->LoadTexture` and the stage settings
    /// made on it): one use of it; None when its file is not found
    pub load_texture: fn(
        &crate::renderer::textures::TextureLibrary,
        name: &str,
        load: &EeGfxTextureLoad,
    ) -> Option<AnimatedTextureId>,
    /// One use of a texture `load_texture` loaded given back (`Dereference`)
    pub release_texture: fn(&crate::renderer::textures::TextureLibrary, texture: AnimatedTextureId),
}

/// One load's world: the data path the models are found on (`gDataPath`, an `FSPath`), the texture settings
/// (`gTexturePixelDepth`, `gTextureMipLevelsToDrop`, `gTrilinearFilter`) and the host.
#[derive(Clone, Copy)]
pub struct EeGfxGobjLoad<'a> {
    pub data_path: Option<&'a std::sync::Mutex<ee_base::fs::path_obj::FsPath>>,
    pub pixel_depth: u32,
    pub mip_levels_to_drop: u32,
    pub trilinear: bool,
    pub host: &'a EeGfxGobjHost<'a>,
    /// The session's model cache the models load into.
    pub models: &'a ModelCache,
}

// ---- the decisions (no C++ object)

/// The parts' texture's mip levels to drop: the record's and the settings' sum (unsigned, as the C++'s mixed sum)
/// while below the record's maximum, else the maximum.
pub fn mip_levels_to_drop(record: i32, settings: u32, maximum: u32) -> i32 {
    let sum = (record as u32).wrapping_add(settings);
    if sum < maximum {
        sum as i32
    } else {
        maximum as i32
    }
}

/// What the part scan found, in its order.
pub trait PartSink {
    fn turret(&mut self, position: Ge3DPoint, at: &GeTransformation, model: ModelHandle);
    fn orbital(&mut self, model: ModelHandle);
    /// A wheel when the model is one (`EEIsWheelModel`).
    fn maybe_wheel(&mut self, model: ModelHandle, info: &ModelInfo);
}

impl PartSink for GraphicParts {
    fn turret(&mut self, position: Ge3DPoint, at: &GeTransformation, model: ModelHandle) {
        let part = EeTurretPart { mPosition: position, mTransformation: *at, mModel: Some(model) };
        self.turrets.push(part);
    }

    fn orbital(&mut self, model: ModelHandle) {
        self.orbitals.push(model);
    }

    fn maybe_wheel(&mut self, model: ModelHandle, info: &ModelInfo) {
        if wheel_radius(info).is_some() {
            self.wheels.push(model);
        }
    }
}

/// `CollectParts(model, parent)` (0xd76a1): the model under the parent's transformation, then its sub-models under
/// that one, depth first (`info`: a model's record).
pub fn collect_parts(
    models: &impl PartModels<ModelHandle>,
    info: impl Fn(ModelHandle) -> Arc<ModelInfo>,
    sink: &mut impl PartSink,
    model: ModelHandle,
    parent: &GeTransformation,
) {
    scan_parts(models, model, parent, &mut |model, name, at| match part_kind(name) {
        PartKind::Turret => sink.turret(at.apply_point(Ge3DPoint::default()), at, model),
        PartKind::Orbital => sink.orbital(model),
        PartKind::Other => sink.maybe_wheel(model, &info(model)),
    });
}

// ---- the C++ object

/// The model cache's nodes as the part scan reads them.
struct CacheParts<'a>(&'a ModelCache);

impl CacheParts<'_> {
    /// The model's record (its facts as loaded: R4.5b step 4).
    fn info(&self, model: ModelHandle) -> Arc<ModelInfo> {
        self.0.info(model).unwrap_or_else(ModelInfo::constructed)
    }
}

impl PartModels<ModelHandle> for CacheParts<'_> {
    fn name(&self, model: ModelHandle) -> Vec<u8> {
        self.info(model).name.clone()
    }
    fn internal0(&self, model: ModelHandle) -> GeTransformation {
        self.info(model).internal(0).unwrap_or(GeTransformation::IDENTITY)
    }
    fn sub_models(&self, model: ModelHandle) -> Vec<ModelHandle> {
        self.0.sub_models(model).into_iter().flatten().collect()
    }
}

fn load_model(load: &EeGfxGobjLoad<'_>, key: &ModelKey) -> Option<ModelHandle> {
    let model = load.models.load(load.data_path, key).ok()?;
    load.models.reference(model);
    Some(model)
}

fn load_texture(host: &EeGfxGobjHost, slot: &mut Option<AnimatedTextureId>, name: &[u8], load: &EeGfxTextureLoad) {
    if slot.is_none() && !name.is_empty() {
        *slot = (host.load_texture)(host.textures, &String::from_utf8_lossy(name), load);
    }
}

/// The texture load and stage settings of the object's textures: `has_alpha`, the MIP chain and drop given, modulated,
/// bilinear (trilinear with the setting), biased by `bias`, wrapped.
fn texture_load(load: &EeGfxGobjLoad<'_>, has_alpha: bool, mip_maps: bool, drop: i32, bias: f32) -> EeGfxTextureLoad {
    EeGfxTextureLoad {
        pixel_depth: load.pixel_depth,
        mip_levels_to_drop: drop as u32,
        ..object_texture_load(load.trilinear, has_alpha, mip_maps, bias)
    }
}

/// The settings of an object's texture, but for its depth and the MIP levels dropped.
pub fn object_texture_load(trilinear: bool, has_alpha: bool, mip_maps: bool, bias: f32) -> EeGfxTextureLoad {
    EeGfxTextureLoad {
        pixel_depth: 0,
        mip_levels_to_drop: 0,
        frame_format: 0,
        volatility: 1,
        use_pack: true,
        has_alpha,
        mip_maps,
        alpha_mode: StageOperation::Modulate,
        color_mode: StageOperation::Modulate,
        min_filter: 1,
        mag_filter: 1,
        mip_filter: if trilinear { MIP_FILTER_LINEAR } else { MIP_FILTER_POINT },
        mip_bias: bias,
        addressing: ADDRESSING_WRAP,
    }
}

/// `kMipFilterLinear`.
const MIP_FILTER_LINEAR: u32 = 2;

// The files of a row: the shared model and texture, a texture and a model for each animation, the shadow's two.
const SHADOW_MODEL: usize = 30;
const SHADOW_TEXTURE: usize = 31;

fn texture_name(row: &GraphicDefinition, part: usize) -> &[u8] {
    &row.names[2 + 2 * part]
}

fn model_names(row: &GraphicDefinition) -> [&[u8]; PARTS] {
    std::array::from_fn(|part| &row.names[3 + 2 * part][..])
}

impl LoadedGraphic {
    /// Load the shared resources, per-animation resources and parts. A file that is not found leaves its place empty.
    pub fn load(row: &GraphicDefinition, load: &EeGfxGobjLoad<'_>) -> Self {
        let mut new = Self::default();
        let host = load.host;
        let f = &row.fields;
        let (shared, named) = row_models(&row.names[0], model_names(row), f);
        if !row.names[0].is_empty() {
            new.mModel = load_model(load, &shared);
        }
        if !row.names[SHADOW_MODEL].is_empty() {
            new.mShadowModel = load_model(load, &ModelKey::unshared(&row.names[SHADOW_MODEL]));
        }
        let bias = f.mMipMapBias;
        let drop = mip_levels_to_drop(f.mNumMipLevelsToDrop, load.mip_levels_to_drop, f.mMaxMipLevelsToDrop);
        let d = texture_load(load, f.mHasAlpha, f.mCreateMipMaps, drop, bias);
        let shadow = texture_load(load, true, true, 0, bias);
        load_texture(host, &mut new.mTexture, &row.names[1], &d);
        load_texture(host, &mut new.mShadowTexture, &row.names[SHADOW_TEXTURE], &shadow);
        let identity = GeTransformation::IDENTITY;
        for (part, own) in named.iter().enumerate() {
            let texture = texture_name(row, part);
            if !texture.is_empty() {
                load_texture(host, &mut new.mTextures[part], texture, &d);
            } else if new.mTexture.is_some() {
                new.mTextures[part] = new.mTexture;
            }
            new.mModels[part] = match own {
                Some(key) => load_model(load, key),
                None => {
                    if let Some(shared_model) = new.mModel {
                        load.models.reference(shared_model);
                    }
                    new.mModel
                }
            };
            if let Some(model) = new.mModels[part] {
                player_materials(load.models, model, &mut new.colors[part]);
            }
        }
        if let Some(shared_model) = new.mModel {
            let models = CacheParts(load.models);
            collect_parts(&models, |m| models.info(m), &mut new.parts, shared_model, &identity);
        }
        new
    }

    /// Give back every model and texture the load took.
    pub fn unload(mut self, row: &GraphicDefinition, host: &EeGfxGobjHost, models: &ModelCache) {
        if let Some(shadow) = self.mShadowModel.take() {
            models.dereference(shadow);
        }
        for i in 0..PARTS {
            if let Some(texture) = self.mTextures[i].take() {
                if !texture_name(row, i).is_empty() {
                    (host.release_texture)(host.textures, texture);
                }
            }
            if let Some(model) = self.mModels[i].take() {
                models.dereference(model);
            }
        }
        if let Some(model) = self.mModel.take() {
            models.dereference(model);
        }
        for texture in [self.mTexture.take(), self.mShadowTexture.take()].into_iter().flatten() {
            (host.release_texture)(host.textures, texture);
        }
    }

    /// `SetGroupColor(color, part)`: the player's colour for the model of animation `part`.
    pub fn set_color(&self, models: &ModelCache, part: usize, color: [f32; 3]) {
        for &PlayerMaterial { model, material } in &self.colors[part] {
            models.with_root_draw(model, |draw, path| draw.set_material_color(path, material, color));
        }
    }
}

#[cfg(test)]
#[path = "gobj_media_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "catalog_tests.rs"]
mod catalog_tests;
