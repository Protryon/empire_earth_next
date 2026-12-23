//! The game session shares its model cache and texture library with its renderer.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::model_cache::ModelCache;
use crate::renderer::built_models::BuiltCounts;
use crate::renderer::textures::TextureLibrary;

/// The model cache and the texture library (shared by the UI/sim thread's loaders and the graphics thread's draws).
#[derive(Clone, Default)]
pub struct GameMedia {
    pub models: Arc<ModelCache>,
    pub textures: Arc<TextureLibrary>,
    /// These are the resources used by unlocked draws and asset loaders.
    pub camera: Arc<crate::camera::GameCamera>,
    /// Counts of the renderer's built models, changed by threads that do not hold the renderer.
    pub built_counts: Arc<BuiltCounts>,
    /// Whether a scene has started and not ended yet. The threads that start and end one, or wait for its end, share it.
    pub scene_started: Arc<AtomicBool>,
    /// The effects alive, their map regions and render queues.
    pub effects: Arc<crate::gfx::effect_arena::LiveEffects>,
}

impl GameMedia {
    /// Empty media whose effects ask the game that made `effects`.
    pub fn new(effects: crate::gfx::effect_arena::LiveEffects) -> GameMedia {
        GameMedia { effects: Arc::new(effects), ..GameMedia::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::Renderer;

    #[test]
    fn renderer_and_raster_tables_share_only_their_own_sessions_media() {
        let first = GameMedia::default();
        let second = GameMedia::default();
        let mut a = Renderer::with_media(first.clone());
        let mut b = Renderer::with_media(second.clone());
        assert!(Arc::ptr_eq(a.texture_library(), &first.textures));
        assert!(Arc::ptr_eq(b.texture_library(), &second.textures));
        assert!(std::ptr::eq(a.raster_tables().models, first.models.as_ref()));
        assert!(std::ptr::eq(b.raster_tables().models, second.models.as_ref()));
        assert!(!Arc::ptr_eq(&a.media().models, &b.media().models));
        assert!(Arc::ptr_eq(&a.media().scene_started, &first.scene_started));
        assert!(!Arc::ptr_eq(&a.media().scene_started, &b.media().scene_started));
    }
}
