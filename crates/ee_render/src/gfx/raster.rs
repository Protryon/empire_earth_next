//! What a draw names: a model, a texture and its load, a label, a line, the fog. The draws themselves go through a
//! [`DrawList`](crate::gfx::draw_list::DrawList); the tests log one (`DrawList::log_lines` into a `LogRaster`, the
//! tests' answers).
//!
//! Drawn only (the renderer's thread).

#[cfg(test)]
use crate::gestate::{BlendFactor, CompareFunction, CullMode, ZBufferMode};
#[cfg(test)]
use ee_base::math::types::GeTransformation;
use ee_base::math::types::{Ge2DPoint, GeRectangle};

#[cfg(test)]
use crate::gfx::draw_list::{DrawList, FogAnswer, Resources, SceneReads, ScreenAnswer};
use crate::gfx::effects::EeGfxColor;
#[cfg(test)]
use crate::gfx::lighting::EeGfxLightingInputs;
#[cfg(test)]
use crate::gfx::raster_direct;
use crate::renderer::built_models::BuiltModelId;
pub use crate::renderer::built_models::ModelCounts;
use crate::renderer::models::AddressMode;
use crate::renderer::texture_files::TextureRequest;
use crate::renderer::textures::{AnimatedTextureId, MaterialTexture, TextureStage};
use ee_sim::geom::model_handle::ModelHandle;

/// The effect quads of `sprite`: `AddGlowSprite` (the camera batch), `AddGroundSprite`, `AddBlendedSprite`.
pub const EE_GFX_SPRITE_GLOW: u32 = 0;
pub const EE_GFX_SPRITE_GROUND: u32 = 1;
pub const EE_GFX_SPRITE_BLENDED: u32 = 2;

/// A model to draw: none, a loaded one (a node of the model cache: the units' and effects' models, R4.5b step 6) or
/// one built in Rust (the procedural models: R4.5b step 3, `renderer::built_models`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeGfxModel {
    None,
    Loaded(ModelHandle),
    Built(BuiltModelId),
}

impl EeGfxModel {
    /// No model.
    pub const NULL: EeGfxModel = EeGfxModel::None;

    /// A model built in Rust, none for none.
    pub fn built(model: Option<BuiltModelId>) -> EeGfxModel {
        model.map_or(EeGfxModel::None, EeGfxModel::Built)
    }

    /// The loaded model a record keeps (a graphic object's models, an orbital's, a turret's), none for none.
    pub fn loaded(model: Option<ModelHandle>) -> EeGfxModel {
        model.map_or(EeGfxModel::None, EeGfxModel::Loaded)
    }

    /// Whether this is no model.
    pub fn is_null(self) -> bool {
        self == EeGfxModel::None
    }

    /// The tests' stand-in for a loaded model (`n` its index, the log's number).
    #[cfg(test)]
    pub fn test_loaded(n: u32) -> EeGfxModel {
        EeGfxModel::Loaded(ModelHandle::new(n, std::num::NonZeroU32::MIN))
    }
}

impl Default for EeGfxModel {
    fn default() -> EeGfxModel {
        EeGfxModel::NULL
    }
}

/// A texture a draw uses: one of the renderer's animated textures (`renderer::textures`), at a fixed frame or at the
/// frame it shows when drawn; none draws untextured. The texture handle of the `Raster` trait (R4.5b step 5): a typed
/// id into the renderer's table, never an address. Its frame and stage are the renderer's (`texture_frame`,
/// `texture_wrap`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeGfxTexture(Option<MaterialTexture>);

impl EeGfxTexture {
    /// No texture.
    pub const NONE: EeGfxTexture = EeGfxTexture(None);

    /// The renderer's texture `texture` (none: no texture).
    pub fn new(texture: Option<MaterialTexture>) -> EeGfxTexture {
        EeGfxTexture(texture)
    }

    /// A loaded texture (a graphic object's: none, or the renderer's animated texture) at the frame it shows when
    /// drawn.
    pub fn loaded(texture: Option<AnimatedTextureId>) -> EeGfxTexture {
        EeGfxTexture(texture.map(MaterialTexture::current))
    }

    /// What a material holding this texture samples (None: untextured).
    pub fn material(self) -> Option<MaterialTexture> {
        self.0
    }

    /// Whether this is no texture.
    pub fn is_none(self) -> bool {
        self.0.is_none()
    }

    /// A test texture numbered `n` (its id's index; 0 none), as the tests' logs print it ([`EeGfxTexture::log_value`]).
    #[cfg(test)]
    pub(crate) fn for_test(n: usize) -> EeGfxTexture {
        let id = crate::renderer::ids::Id::from_raw(n as u64 + 1).filter(|_| n != 0);
        EeGfxTexture(id.map(MaterialTexture::current))
    }

    /// The number the tests' logs print for this texture (0 none).
    #[cfg(test)]
    pub(crate) fn log_value(self) -> usize {
        self.0.map_or(0, |m| m.texture.index() as usize)
    }
}

/// A texture's load: what is asked of the texture manager, and how the texture's materials sample it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxTextureLoad {
    pub request: TextureRequest,
    pub stage: TextureStage,
}

impl EeGfxTextureLoad {
    /// The effects' common load: 16 bits, alpha and MIP maps biased by -1, modulated, `address_mode` as given.
    pub fn effect(address_mode: AddressMode) -> EeGfxTextureLoad {
        EeGfxTextureLoad {
            request: TextureRequest {
                pixel_depth: 16,
                has_alpha: true,
                mip_maps: true,
                drop_levels: 0,
                frame_format: 0,
                use_pack: true,
            },
            stage: TextureStage { mip_map_bias: -1.0, address_mode, ..TextureStage::default() },
        }
    }
}

/// The labels' font, Tahoma at one of three sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LabelFont {
    #[default]
    Tahoma10,
    Tahoma12,
    Tahoma16,
}

impl LabelFont {
    /// Its height in pixels.
    pub fn height(self) -> u8 {
        match self {
            LabelFont::Tahoma10 => 10,
            LabelFont::Tahoma12 => 12,
            LabelFont::Tahoma16 => 16,
        }
    }
}

/// A unit's label (`EEROUnits::DrawLabels`, 0x516692): transparent, centred, the UTF-8 `text` in the labels' `font` and `color` at
/// (`x`, `y`), the clip targets `view` and `strip` and the bottom edge `label_targets` reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeGfxLabel<'a> {
    pub text: &'a [u8],
    pub x: f32,
    pub y: f32,
    pub color: EeGfxColor,
    pub font: LabelFont,
    pub view: &'a GeRectangle,
    pub strip: &'a GeRectangle,
    pub bottom: f32,
}

/// The rasterizer's fog (`GERFogAttributes`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxFogAttributes {
    pub kind: u32,
    pub color: EeGfxColor,
    pub start: f32,
    pub end: f32,
    /// `mScale` (the linear fade a unit of distance)
    pub scale: f32,
}

/// One screen line of a batch (`screen_lines`): its colour and ends.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxScreenLine {
    pub color: EeGfxColor,
    pub start: Ge2DPoint,
    pub end: Ge2DPoint,
}

/// The tests' rasterizer: its answers to a draw list's reads and the log of every item (`DrawList::log_lines`).
#[cfg(test)]
#[derive(Default)]
pub struct LogRaster {
    pub calls: Vec<String>,
    pub fog: bool,
    pub ambient: EeGfxColor,
    pub fog_value: f32,
    pub camera: GeTransformation,
    pub culling: CullMode,
    /// vertex array 0's points
    pub vertices: Vec<ee_base::math::types::Ge3DPoint>,
    /// the alpha reference `get_alpha_ref` answers
    pub alpha_ref: f32,
    /// the models made (`create_model`) in the order made; they are built in `tables`
    pub made: Vec<EeGfxModel>,
    /// the log's raster tables (the built models, the animated textures), which its draw lists share
    pub tables: std::rc::Rc<std::cell::RefCell<raster_direct::TestTables>>,
    /// what `get_alpha_testing`, `get_fog_attributes` answer
    pub alpha_testing: bool,
    pub fog_attributes: EeGfxFogAttributes,
}

#[cfg(test)]
impl LogRaster {
    /// The model behind a handle `create_model` gave.
    pub fn model(&self, model: EeGfxModel) -> crate::renderer::built_models::BuiltView {
        match model {
            EeGfxModel::Built(id) => self.tables.borrow().built.view(id).expect("a live built model"),
            EeGfxModel::None | EeGfxModel::Loaded(_) => panic!("not a built model"),
        }
    }
    /// The names of the models made, in the order made.
    pub fn made_names(&self) -> Vec<String> {
        self.made.iter().map(|&m| self.model(m).name).collect()
    }
}

/// A model's number in the log: a built one's slot + 1 (the order made, while none went), a loaded one's index (0 for
/// none).
#[cfg(test)]
pub(crate) fn log_id(model: EeGfxModel) -> usize {
    match model {
        EeGfxModel::Built(id) => id.index() as usize + 1,
        EeGfxModel::Loaded(h) => h.index() as usize,
        EeGfxModel::None => 0,
    }
}

#[cfg(test)]
impl LogRaster {
    /// The log's fixed answers as a draw list's (they do not follow the list's changes here either: a getter after a
    /// change answers the list's tracked value, which a pin would show).
    pub fn scene_reads(&self) -> SceneReads {
        let mut state = crate::renderer::scene_state::SceneState::default();
        state.camera = crate::renderer::scene_state::SceneCamera { transformation: self.camera, yaw: 0.25, pitch: 0.0 };
        state.fog_on = self.fog;
        state.set_ambient_color([self.ambient.red, self.ambient.green, self.ambient.blue]);
        state.culling = self.culling;
        state.alpha_ref = self.alpha_ref;
        state.alpha_testing = self.alpha_testing;
        state.blending = (BlendFactor::InvDestAlpha, BlendFactor::DestColor);
        state.z_buffer = ZBufferMode::Disabled;
        state.z_compare = CompareFunction::Never;
        let f = self.fog_attributes;
        state.fog = crate::renderer::scene_state::FogAttributes {
            kind: f.kind,
            color: [f.color.red, f.color.green, f.color.blue],
            start: f.start,
            end: f.end,
            scale: f.scale,
        };
        SceneReads {
            state,
            camera_inverse: GeTransformation::IDENTITY,
            standing_plane: EeGfxModel::NULL,
            lighting: EeGfxLightingInputs::default(),
            fog: FogAnswer::Fixed(self.fog_value),
            screen: ScreenAnswer::Scaled(10.0),
        }
    }

    /// How the tests' lists build models (the log's tables, logged only) and load textures.
    pub fn resources(&self) -> Resources {
        Resources::Log { tables: self.tables.clone(), vertices: self.vertices.clone() }
    }

    /// A list on the log's answers (`draws`: with reads), as the table's `list`.
    pub fn list(&self, draws: bool) -> DrawList<'static> {
        if draws {
            DrawList::new(self.resources(), self.scene_reads())
        } else {
            DrawList::unread(self.resources())
        }
    }

    /// `f`'s list logged (`DrawList::log_lines`); `f`'s result.
    pub fn drawn<T>(&mut self, draws: bool, f: impl FnOnce(&mut DrawList) -> T) -> T {
        let mut list = self.list(draws);
        let result = f(&mut list);
        list.log_lines(self);
        result
    }
}
