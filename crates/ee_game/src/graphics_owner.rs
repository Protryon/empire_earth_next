//! Graphics lifetime shared by the window loop and its workers.
use ee_render::renderer::system::Graphics;
use std::sync::Arc;

pub(crate) fn start() -> Arc<Graphics> {
    let media = ee_render::media::GameMedia::new();
    ee_render::media::install(media.clone());
    Graphics::start(media)
}

pub(crate) fn with_gx<R>(f: impl FnOnce(&mut ee_render::dx7::gx::SystemGx<'_>) -> R) -> R {
    Graphics::active().access(|system| f(&mut system.gx()))
}
