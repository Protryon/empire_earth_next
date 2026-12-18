//! The game's media: the model cache and the texture library, one object the session owns (plan "the model cache as
//! owned state", agreed with r4-gx). ee_game makes it at start-up and hands it down; [`current`] is the transitional
//! way in for the callers not yet handed it (ee_render's gfx and texture callers), deleted with its last caller.

use std::sync::Arc;

use crate::model_cache::ModelCache;
use crate::renderer::textures::TextureLibrary;

/// The model cache and the texture library (shared by the UI/sim thread's loaders and the graphics thread's draws).
#[derive(Clone, Default)]
pub struct GameMedia {
    pub models: Arc<ModelCache>,
    pub textures: Arc<TextureLibrary>,
}

impl GameMedia {
    pub fn new() -> GameMedia {
        GameMedia::default()
    }
}

/// The session's media for the callers not yet handed it: the installed one (made at first use until the start-up
/// installs it). Under `cargo test` each thread has its own.
#[cfg(not(test))]
pub fn current() -> &'static GameMedia {
    CURRENT.get_or_init(GameMedia::new)
}

#[cfg(not(test))]
static CURRENT: std::sync::OnceLock<GameMedia> = std::sync::OnceLock::new();

/// Installs the session's media as [`current`]. Panics when one is already in use (installed or made at a first use).
#[cfg(not(test))]
pub fn install(media: GameMedia) {
    if CURRENT.set(media).is_err() {
        panic!("the game's media is installed once, before any use");
    }
}

#[cfg(test)]
pub fn current() -> &'static GameMedia {
    thread_local! {
        static CURRENT: &'static GameMedia = Box::leak(Box::new(GameMedia::new()));
    }
    CURRENT.with(|c| *c)
}
