//! Graphics lifetime shared by the window loop and its workers.
use ee_render::renderer::system::Graphics;
use std::sync::Arc;

// Legacy startup and platform callbacks have no graphics record. Keep only a weak registration
// here so the driver and its worker determine the lifetime of the display and caches.
static ACTIVE: std::sync::Mutex<std::sync::Weak<Graphics>> = std::sync::Mutex::new(std::sync::Weak::new());

pub(crate) fn start() -> Arc<Graphics> {
    let media = ee_render::media::GameMedia::new();
    ee_render::media::install(media.clone());
    let owner = Arc::new(Graphics::new(media));
    let mut slot = ACTIVE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    assert_eq!(slot.strong_count(), 0, "a graphics run is already active");
    *slot = Arc::downgrade(&owner);
    owner
}

#[cfg(not(test))]
pub(crate) fn active() -> Arc<Graphics> {
    ACTIVE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .upgrade()
        .expect("graphics callback outside the game run")
}

#[cfg(test)]
pub(crate) fn active() -> Arc<Graphics> {
    thread_local! {
        static OWNER: Arc<Graphics> = Arc::new(Graphics::new(ee_render::media::GameMedia::new()));
    }
    OWNER.with(Arc::clone)
}

pub(crate) fn with_gx<R>(f: impl FnOnce(&mut ee_render::dx7::gx::SystemGx<'_>) -> R) -> R {
    active().access(|system| f(&mut system.gx()))
}
