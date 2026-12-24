//! The render objects' media (the units', the terrain's and the shadows' textures and built models: were statics of
//! ro_units.rs, ro_terrain.rs and shadows.rs, the original's 0x5294e0.., 0x5293f4.. and 0x529098): the renderer's,
//! reached through a draw list's tables ([`crate::gfx::draw_list::DrawList::media`]).

use crate::gfx::raster::{EeGfxModel, EeGfxTexture};
use crate::renderer::built_models::BuiltModelId;

/// The segments of an area-effect ring.
pub(crate) const AREA_RING_SEGMENTS: usize = 7;

/// The media the render objects load and draw with.
#[derive(Debug, Default)]
pub struct RoMedia {
    /// the units' (ro_units.rs `LoadMedia`): the command, line, selection and area textures
    pub(crate) units_textures: [EeGfxTexture; 6],
    /// the area-effect rings by strength, from 1: that many segments in the ring's colour, the rest highlighted
    pub(crate) area_rings: [Option<BuiltModelId>; AREA_RING_SEGMENTS],
    /// the selection rings, the small one first
    pub(crate) selection_rings: [Option<BuiltModelId>; 3],
    /// the terrain's (ro_terrain.rs `CreateSkyModel`): the cloud, star and two area-effect textures
    pub(crate) terrain_textures: [EeGfxTexture; 4],
    /// the shadows' shared quad (shadows.rs `CreateShadowModel`), referenced while it lives
    pub(crate) shadow_model: Option<BuiltModelId>,
}

/// A kept model as the draws name it (none: `EeGfxModel::NULL`).
pub(crate) fn model(kept: Option<BuiltModelId>) -> EeGfxModel {
    kept.map_or(EeGfxModel::NULL, EeGfxModel::Built)
}

/// A model to keep (a built one; any other keeps none).
pub(crate) fn keep(model: EeGfxModel) -> Option<BuiltModelId> {
    match model {
        EeGfxModel::Built(id) => Some(id),
        EeGfxModel::None | EeGfxModel::Loaded(_) => None,
    }
}
