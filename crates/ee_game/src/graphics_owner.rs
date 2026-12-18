//! Graphics lifetime shared by the window loop and its workers.
use ee_render::renderer::system::Graphics;
use std::sync::Arc;

// Legacy startup and platform callbacks have no graphics record. Keep only a weak registration
// here so the driver and its worker determine the lifetime of the display and caches.
static ACTIVE: std::sync::Mutex<std::sync::Weak<Graphics>> = std::sync::Mutex::new(std::sync::Weak::new());

pub(crate) fn start() -> Arc<Graphics> {
    let media = ee_render::media::GameMedia::new();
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

pub(crate) fn media() -> ee_render::media::GameMedia {
    active().media().clone()
}

pub(crate) fn with_gx<R>(f: impl FnOnce(&mut ee_render::dx7::gx::SystemGx<'_>) -> R) -> R {
    active().access(|system| f(&mut system.gx()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_retains_its_display_and_media_only_for_its_run() {
        let owner = Arc::new(Graphics::new(ee_render::media::GameMedia::new()));
        let models = Arc::downgrade(&owner.media().models);
        let textures = Arc::downgrade(&owner.media().textures);
        owner.settings().release_map();
        let worker = owner.clone();
        drop(owner);
        std::thread::spawn(move || {
            worker.access(|g| {
                assert!(g.settings().take_map_released());
                assert!(Arc::ptr_eq(&worker.media().models, &g.renderer().media().models));
                assert!(Arc::ptr_eq(&worker.media().textures, &g.renderer().media().textures));
            });
            worker.access(|g| assert!(!g.settings().take_map_released()));
        })
        .join()
        .unwrap();
        assert!(models.upgrade().is_none());
        assert!(textures.upgrade().is_none());
    }

    #[test]
    #[should_panic(expected = "the graphics system is locked again")]
    fn nested_access_fails_before_waiting_for_the_same_display() {
        let owner = Graphics::new(ee_render::media::GameMedia::new());
        owner.access(|_| owner.access(|_| ()));
    }
}
