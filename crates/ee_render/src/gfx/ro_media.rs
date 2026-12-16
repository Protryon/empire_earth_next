//! The render objects' media (the units', the terrain's and the shadows' textures and built models: were statics of
//! ro_units.rs, ro_terrain.rs and shadows.rs, the original's 0x5294e0.., 0x5293f4.. and 0x529098): the renderer's,
//! reached through a draw list's tables ([`crate::gfx::draw_list::DrawList::media`]) or, outside one, [`live`].

use crate::gfx::raster::{EeGfxModel, EeGfxTexture};
use crate::gfx::raster_direct::RasterTables;
use crate::renderer::built_models::BuiltModelId;

/// The media the render objects load and draw with.
#[derive(Debug, Default)]
pub struct RoMedia {
    /// the units' (ro_units.rs `LoadMedia`): the command, line, selection and area textures, then the area ring and
    /// the three selection rings
    pub(crate) units_textures: [EeGfxTexture; 6],
    pub(crate) units_models: [Option<BuiltModelId>; 4],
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

/// `f` on the renderer's media (outside a draw list: the game's views, the effects' command textures).
pub(crate) fn live<R>(f: impl FnOnce(&mut RoMedia) -> R) -> R {
    crate::gfx::raster_direct::with_live(|t: &mut RasterTables<'_>| f(t.media))
}
