//! The scene's own media: the textures and the built models of the units' rings, the sky and the shadows. The renderer
//! has them, and a draw list reaches them through its tables ([`crate::scene::draw_list::DrawList::media`]).

use crate::renderer::built_models::BuiltModelId;
use crate::scene::draw_names::{EeGfxModel, EeGfxTexture};

/// The segments of an area-effect ring.
pub(crate) const AREA_RING_SEGMENTS: usize = 7;

/// The scene's media (nothing before they are loaded and after their release).
#[derive(Debug, Default)]
pub struct SceneMedia {
    /// the pictures of the command confirmations, by [`CommandPicture`](crate::effects::confirm::CommandPicture)
    pub(crate) command_pictures: [EeGfxTexture; 3],
    /// the texture of the selection rings
    pub(crate) selection_texture: EeGfxTexture,
    /// the texture of the area effects' rings
    pub(crate) area_ring_texture: EeGfxTexture,
    /// the area-effect rings by strength, from 1: that many segments in the ring's colour, the rest highlighted
    pub(crate) area_rings: [Option<BuiltModelId>; AREA_RING_SEGMENTS],
    /// the selection rings, the small one first
    pub(crate) selection_rings: [Option<BuiltModelId>; 3],
    /// the sky's (none without clouds until they are turned on)
    pub(crate) clouds: EeGfxTexture,
    pub(crate) stars: EeGfxTexture,
    /// the quad that every ground shadow is drawn with, referenced while it lives
    pub(crate) shadow_model: Option<BuiltModelId>,
}

/// A kept model as the draws name it (none: `EeGfxModel::None`).
pub(crate) fn model(kept: Option<BuiltModelId>) -> EeGfxModel {
    kept.map_or(EeGfxModel::None, EeGfxModel::Built)
}

/// A model to keep (a built one; any other keeps none).
pub(crate) fn keep(model: EeGfxModel) -> Option<BuiltModelId> {
    match model {
        EeGfxModel::Built(id) => Some(id),
        EeGfxModel::None | EeGfxModel::Loaded(_) => None,
    }
}
