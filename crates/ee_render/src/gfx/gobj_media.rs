//! `EEGraphicObject`'s media (EEGraphicObject.cpp 0xd85ed LoadMedia, 0xd907e UnloadMedia, 0xd8b09 LoadTexture,
//! 0xd76a1 CollectParts; the graphics + LLE cluster's third round): the first use loads the shared model, the shadow
//! model and texture, each part's texture and model (the animated parts that share frames with the frames their
//! model shares), the parts' tag points (tags.rs), the sounds and the part scan; the last use releases them in the
//! original's order.
//!
//! The game lends the renderer only the fields touched during a load or unload.
//! Part lists, model handles, texture IDs and tag storage stay with the allocation.

use std::collections::BTreeMap;

use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_data::tables::{graphic_frame_maps, EeDataGraphicObjectFields, GraphicFramePart, EE_DATA_GRAPHIC_STATES};

use crate::gestate::StageOperation;
use crate::gfx::effect_orbit::is_orbital_name;
use crate::gfx::raster::{EeGfxTextureLoad, ADDRESSING_WRAP, MIP_FILTER_POINT};
use crate::gfx::tags::{CacheModels, EeGfxGraphicTags, ScanPoints};
use crate::model_cache::ModelCache;
use crate::openformats::model_info::ModelInfo;
use crate::renderer::textures::AnimatedTextureId;
pub use ee_sim::geom::graphic::PartModels;
use ee_sim::geom::graphic::{is_turret_name, scan_parts};
use ee_sim::geom::graphic_store::{EeOrbital, EeTurretPart, GraphicParts};
use ee_sim::geom::model_handle::ModelHandle;
use ee_sim::world::unit_fields::EeUnitsWheel;
use std::sync::Arc;

/// The parts of a graphic object (`EEGraphicObject::mModels`, `mTextures`, the names, the sounds).
const PARTS: usize = EE_DATA_GRAPHIC_STATES;

/// Media fields lent to the renderer during the exclusive step of acquire or release.
/// The use counter remains borrowed by the game and is deliberately outside this view.
pub struct GraphicMedia<'a> {
    pub fields: &'a EeDataGraphicObjectFields,
    pub tags: &'a mut Option<Box<EeGfxGraphicTags>>,
    pub default_point: &'a mut Ge3DPoint,
    pub top_point: &'a mut Ge3DPoint,
    pub bar: &'a mut Ge3DPoint,
    pub model_name: &'a [u8],
    pub texture_name: &'a [u8],
    pub shadow_model_name: &'a [u8],
    pub shadow_texture_name: &'a [u8],
    pub model_names: [&'a [u8]; PARTS],
    pub texture_names: [&'a [u8]; PARTS],
    pub textures: &'a mut [Option<AnimatedTextureId>; PARTS],
    pub models: &'a mut [Option<ModelHandle>; PARTS],
    pub model: &'a mut Option<ModelHandle>,
    pub texture: &'a mut Option<AnimatedTextureId>,
    pub shadow_model: &'a mut Option<ModelHandle>,
    pub shadow_texture: &'a mut Option<AnimatedTextureId>,
    pub sounds: [&'a [usize; PARTS]; 2],
}

impl GraphicMedia<'_> {
    fn visit_sounds(&self, visit: fn(usize)) {
        for part in 0..PARTS {
            for sounds in self.sounds {
                let sound = sounds[part];
                if sound != 0 {
                    visit(sound);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct EeGfxGobjHost {
    pub sound_load: fn(usize),
    pub sound_unload: fn(usize),
    /// The renderer's texture `name` loaded as `load` asks (`gTextureManager->LoadTexture` and the stage settings
    /// made on it): one use of it; None when its file is not found
    pub load_texture: fn(name: &str, load: &EeGfxTextureLoad) -> Option<AnimatedTextureId>,
    /// One use of a texture `load_texture` loaded given back (`Dereference`)
    pub release_texture: fn(texture: AnimatedTextureId),
}

/// One load's world: the data path the models are found on (`gDataPath`, an `FSPath`), the texture settings
/// (`gTexturePixelDepth`, `gTextureMipLevelsToDrop`, `gTrilinearFilter`) and the host.
#[derive(Clone, Copy)]
pub struct EeGfxGobjLoad<'a> {
    pub collision: &'a ee_sim::geom::collision::CollisionStore,
    pub data_path: Option<&'a std::sync::Mutex<ee_base::fs::path_obj::FsPath>>,
    pub pixel_depth: u32,
    pub mip_levels_to_drop: u32,
    pub trilinear: bool,
    pub host: &'a EeGfxGobjHost,
    /// The session's model cache the models load into.
    pub models: &'a ModelCache,
}

// ---- the decisions (no C++ object)

/// The shared-frame maps of the 14 parts (`std::map<unsigned long, long> theFrames[15]`, the shared model's last):
/// each slot's entries in frame order, a frame's first value kept (`std::map::insert`); and each part's slot.
#[allow(clippy::unnecessary_cast)] // c_ulong and c_long are u64 and i64 on LP64
pub fn frame_maps(parts: &[GraphicFramePart<'_>]) -> (Vec<Vec<(u32, i32)>>, Vec<i32>) {
    let mut maps: Vec<BTreeMap<u32, i32>> = vec![BTreeMap::new(); PARTS + 1];
    let slots = graphic_frame_maps(parts, |slot, frame, value| {
        maps[slot as usize].entry(frame).or_insert(value);
    });
    let frames =
        maps.iter().map(|m| m.iter().map(|(&frame, &offset)| (frame as u32, offset as i32)).collect()).collect();
    (frames, slots)
}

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

/// What a model of the part scan is, by its name: a turret part ("turret_", case kept), an orbital ("orbital_cw_"
/// or "orbital_ccw_", any case), else possibly a wheel (the host's `EEIsWheelModel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    Turret,
    Orbital,
    Other,
}

pub fn part_kind(name: &[u8]) -> PartKind {
    if is_turret_name(name) {
        PartKind::Turret
    } else if is_orbital_name(name) {
        PartKind::Orbital
    } else {
        PartKind::Other
    }
}

/// What the part scan found, in its order.
pub trait PartSink {
    fn turret(&mut self, position: Ge3DPoint, at: &GeTransformation, model: ModelHandle);
    fn orbital(&mut self, model: ModelHandle, info: &ModelInfo);
    /// A wheel when the model is one (`EEIsWheelModel`).
    fn maybe_wheel(&mut self, model: ModelHandle, info: &ModelInfo);
}

impl PartSink for GraphicParts {
    fn turret(
        &mut self,
        position: ee_base::math::types::Ge3DPoint,
        at: &ee_base::math::types::GeTransformation,
        model: ModelHandle,
    ) {
        let part = EeTurretPart { mPosition: position, mTransformation: *at, mModel: Some(model) };
        self.turrets.push(part);
    }

    fn orbital(&mut self, model: ModelHandle, info: &ModelInfo) {
        let speed = crate::gfx::effect_orbit::orbital_speed(&info.name);
        self.orbitals.push(EeOrbital { mModel: Some(model), mSpeed: speed, mAngle: 0.0 });
    }

    fn maybe_wheel(&mut self, model: ModelHandle, info: &ModelInfo) {
        if info.name.len() < 5 || !info.name[..5].eq_ignore_ascii_case(b"wheel") {
            return;
        }
        let radius = info.bounding_box(0).unwrap_or_default().height * 0.5;
        self.wheels.push(EeUnitsWheel { model: Some(model), radius, angle: 0.0 });
    }
}

/// `CollectParts(model, parent)` (0xd76a1): the model under the parent's transformation, then its sub-models under
/// that one, depth first (`info`: a model's record).
pub fn collect_parts(
    models: &impl PartModels,
    info: impl Fn(ModelHandle) -> Arc<ModelInfo>,
    sink: &mut impl PartSink,
    model: ModelHandle,
    parent: &GeTransformation,
) {
    scan_parts(models, model, parent, &mut |model, name, at| match part_kind(name) {
        PartKind::Turret => sink.turret(at.apply_point(Ge3DPoint::default()), at, model),
        PartKind::Orbital => sink.orbital(model, &info(model)),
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

impl PartModels for CacheParts<'_> {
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

fn load_model(load: &EeGfxGobjLoad<'_>, name: &[u8], shared: &[(u32, i32)]) -> Option<ModelHandle> {
    let model = load.models.load(load.collision, load.data_path, name, shared).ok()?;
    load.models.reference(model);
    Some(model)
}

fn load_texture(host: &EeGfxGobjHost, slot: &mut Option<AnimatedTextureId>, name: &[u8], load: &EeGfxTextureLoad) {
    if slot.is_none() && !name.is_empty() {
        *slot = (host.load_texture)(&String::from_utf8_lossy(name), load);
    }
}

/// The texture load and stage settings of the object's textures: `has_alpha`, the MIP chain and drop given, modulated,
/// bilinear (trilinear with the setting), biased by `bias`, wrapped.
fn texture_load(load: &EeGfxGobjLoad<'_>, has_alpha: bool, mip_maps: bool, drop: i32, bias: f32) -> EeGfxTextureLoad {
    EeGfxTextureLoad {
        pixel_depth: load.pixel_depth,
        mip_levels_to_drop: drop as u32,
        frame_format: 0,
        volatility: 1,
        use_pack: true,
        has_alpha,
        mip_maps,
        alpha_mode: StageOperation::Modulate,
        color_mode: StageOperation::Modulate,
        min_filter: 1,
        mag_filter: 1,
        mip_filter: if load.trilinear { MIP_FILTER_LINEAR } else { MIP_FILTER_POINT },
        mip_bias: bias,
        addressing: ADDRESSING_WRAP,
    }
}

/// `kMipFilterLinear`.
const MIP_FILTER_LINEAR: u32 = 2;

/// Gameplay attachment points share tag arrays exactly like the renderer.
pub(crate) fn graphic_frames(f: &EeDataGraphicObjectFields, names: [&[u8]; PARTS]) -> (Vec<Vec<(u32, i32)>>, Vec<i32>) {
    let parts = std::array::from_fn::<_, PARTS, _>(|i| GraphicFramePart {
        frame_count: f.mFrameCounts[i],
        shares: f.mSharesFrames[i],
        start: f.mStartFrames[i],
        last: f.mLastFrames[i],
        model: Some(names[i]),
    });
    frame_maps(&parts)
}

impl GraphicMedia<'_> {
    /// Load the shared resources, per-animation resources, sounds and parts.
    pub fn load_media(&mut self, sink: &mut impl PartSink, load: &EeGfxGobjLoad<'_>) -> i32 {
        let host = load.host;
        let f = self.fields;
        let mut result = 0;
        let tags = self.tags.get_or_insert_with(Box::default);
        let (frames, slots) = graphic_frames(f, self.model_names);
        if self.model.is_none() && !self.model_name.is_empty() {
            *self.model = load_model(load, self.model_name, &frames[PARTS]);
        }
        if self.shadow_model.is_none() && !self.shadow_model_name.is_empty() {
            *self.shadow_model = load_model(load, self.shadow_model_name, &[]);
            if self.shadow_model.is_none() {
                result = 9;
            }
        }
        let bias = f.mMipMapBias;
        let drop = mip_levels_to_drop(f.mNumMipLevelsToDrop, load.mip_levels_to_drop, f.mMaxMipLevelsToDrop);
        let d = texture_load(load, f.mHasAlpha, f.mCreateMipMaps, drop, bias);
        let shadow = texture_load(load, true, true, 0, bias);
        load_texture(host, self.texture, self.texture_name, &d);
        load_texture(host, self.shadow_texture, self.shadow_texture_name, &shadow);
        let identity = GeTransformation::IDENTITY;
        for (part, &slot) in slots.iter().enumerate() {
            if !self.texture_names[part].is_empty() {
                load_texture(host, &mut self.textures[part], self.texture_names[part], &d);
            } else if self.texture.is_some() {
                self.textures[part] = *self.texture;
            }
            let name = self.model_names[part];
            if !name.is_empty() {
                let shares = f.mFrameCounts[part] > 4 && f.mSharesFrames[part];
                let shared: &[(u32, i32)] = if shares { &frames[slot as usize] } else { &[] };
                let model = load_model(load, name, shared);
                self.models[part] = model;
                if model.is_none() {
                    result = 9;
                }
            } else {
                if let Some(shared_model) = *self.model {
                    load.models.reference(shared_model);
                }
                self.models[part] = *self.model;
            }
            if let Some(model) = self.models[part] {
                let mut out = ScanPoints { default_point: *self.default_point, top: *self.top_point, bar: *self.bar };
                tags.collect(
                    &CacheModels(load.models),
                    part,
                    model,
                    &identity,
                    self.models[0],
                    f.mLastFrames[5],
                    &mut out,
                );
                *self.default_point = out.default_point;
                *self.top_point = out.top;
                *self.bar = out.bar;
            }
        }
        self.visit_sounds(host.sound_load);
        if let Some(shared_model) = *self.model {
            let parts = CacheParts(load.models);
            collect_parts(&parts, |m| parts.info(m), sink, shared_model, &identity);
        }
        result
    }
}

impl GraphicMedia<'_> {
    /// Release each weapon list before its model, then drop the remaining tag
    /// lists before giving up the shared model and textures.
    pub fn unload_media(&mut self, host: &EeGfxGobjHost, models: &ModelCache) {
        if let Some(shadow) = self.shadow_model.take() {
            models.dereference(shadow);
        }
        for i in 0..PARTS {
            if let Some(texture) = self.textures[i].take() {
                if !self.texture_names[i].is_empty() {
                    (host.release_texture)(texture);
                }
            }
            if let Some(tags) = self.tags.as_mut() {
                tags.clear_weapon(&CacheModels(models), i);
            }
            if let Some(model) = self.models[i].take() {
                models.dereference(model);
            }
        }
        if let Some(mut tags) = self.tags.take() {
            tags.clear(&CacheModels(models));
        }
        if let Some(model) = self.model.take() {
            models.dereference(model);
        }
        if let Some(texture) = self.texture.take() {
            (host.release_texture)(texture);
        }
        if let Some(texture) = self.shadow_texture.take() {
            (host.release_texture)(texture);
        }
        self.visit_sounds(host.sound_unload);
    }
}

#[cfg(test)]
#[path = "gobj_media_tests.rs"]
mod tests;
