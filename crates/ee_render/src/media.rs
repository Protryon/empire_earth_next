//! The game session shares its model cache and texture library with its renderer.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::model_cache::ModelCache;
use crate::renderer::built_models::BuiltCounts;
use crate::renderer::textures::{TextureLibrary, TextureSource};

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
    /// Empty media whose effects ask the game that made `effects` and whose textures are in `pictures`.
    pub fn new(effects: crate::gfx::effect_arena::LiveEffects, pictures: Box<dyn TextureSource>) -> GameMedia {
        GameMedia {
            effects: Arc::new(effects),
            textures: Arc::new(TextureLibrary::new(pictures)),
            ..GameMedia::default()
        }
    }
}

thread_local! {
    static TICKING: Cell<bool> = const { Cell::new(false) };
    static TOLD: RefCell<BTreeSet<&'static str>> = const { RefCell::new(BTreeSet::new()) };
}

/// This thread runs a simulation tick until this is dropped. A tick holds the World, which the other threads want, and
/// the renderer holds its tables while it draws a frame, so a tick must not wait for one.
pub struct Ticking(());

impl Ticking {
    pub fn start() -> Self {
        TICKING.set(true);
        Self(())
    }
}

impl Drop for Ticking {
    fn drop(&mut self) {
        TICKING.set(false);
    }
}

/// Call before the lock of one of the renderer's tables. A tick that takes one is a bug: it stops the tests, and the
/// game log says once where it was.
pub(crate) fn not_in_a_tick(table: &'static str) {
    if TICKING.get() && TOLD.with_borrow_mut(|told| told.insert(table)) {
        #[cfg(debug_assertions)]
        panic!("a simulation tick waits for {table}");
        #[cfg(not(debug_assertions))]
        {
            let at = std::backtrace::Backtrace::force_capture();
            crate::renderer::system::log_line(&format!("a simulation tick waits for {table}:"));
            // One line of the log holds about 1 KB.
            at.to_string().lines().for_each(crate::renderer::system::log_line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tick_may_not_wait_for_the_renderers_tables() {
        let media = GameMedia::default();
        let refused = |lock: &dyn Fn()| {
            let _tick = Ticking::start();
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(lock)).is_err()
        };
        assert!(refused(&|| drop(media.textures.textures())));
        assert!(refused(&|| drop(media.models.dump_text())));
        // After the tick the thread may.
        drop(media.textures.textures());
    }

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
