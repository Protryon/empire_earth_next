//! The scene's own media: the textures and the built models of the units' rings, the sky and the shadows. The renderer
//! has them, and a draw list reaches them through its tables ([`crate::scene::draw_list::DrawList::media`]).

use crate::renderer::built_models::BuiltModelId;
use crate::scene::draw_names::{DrawnModel, DrawnTexture};

/// The segments of an area-effect ring.
pub(crate) const AREA_RING_SEGMENTS: usize = 7;

/// The scene's media (nothing before they are loaded and after their release).
#[derive(Debug, Default)]
pub struct SceneMedia {
    /// the pictures of the command confirmations, by [`CommandPicture`](crate::effects::confirm::CommandPicture)
    pub(crate) command_pictures: [DrawnTexture; 3],
    /// the texture of the selection rings
    pub(crate) selection_texture: DrawnTexture,
    /// the texture of the area effects' rings
    pub(crate) area_ring_texture: DrawnTexture,
    /// the area-effect rings by strength, from 1: that many segments in the ring's colour, the rest highlighted
    pub(crate) area_rings: [Option<BuiltModelId>; AREA_RING_SEGMENTS],
    /// the selection rings, the small one first
    pub(crate) selection_rings: [Option<BuiltModelId>; 3],
    /// the sky's (none without clouds until they are turned on)
    pub(crate) clouds: DrawnTexture,
    pub(crate) stars: DrawnTexture,
    /// the quad that every ground shadow is drawn with, referenced while it lives
    pub(crate) shadow_model: Option<BuiltModelId>,
}

/// A kept model as the draws name it (none: `DrawnModel::None`).
pub(crate) fn model(kept: Option<BuiltModelId>) -> DrawnModel {
    kept.map_or(DrawnModel::None, DrawnModel::Built)
}

/// A model to keep (a built one; any other keeps none).
pub(crate) fn keep(model: DrawnModel) -> Option<BuiltModelId> {
    match model {
        DrawnModel::Built(id) => Some(id),
        DrawnModel::None | DrawnModel::Loaded(_) => None,
    }
}
