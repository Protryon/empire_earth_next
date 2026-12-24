//! The driver lends its graphics resources to the game for one run.
//! The published WorldCell outlives the driver. Detach before returning from
//! the driver, including early returns from initialization.
use ee_render::renderer::system::Graphics;
use std::sync::{Arc, Mutex};

pub(crate) fn start() -> Arc<Graphics> {
    let effects = crate::gamecpp::fx_world::live_effects();
    let pictures = Box::new(crate::gamecpp::pictures::GamePictures);
    Arc::new(Graphics::new(ee_render::media::GameMedia::new(effects, pictures)))
}

pub(crate) struct RunGraphics(Mutex<Option<Arc<Graphics>>>);

impl RunGraphics {
    pub(crate) fn new(owner: Arc<Graphics>) -> Self {
        Self(Mutex::new(Some(owner)))
    }

    pub(crate) fn retain(&self) -> Arc<Graphics> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .expect("graphics after driver shutdown")
            .clone()
    }

    pub(crate) fn driver(&self) -> Driver<'_> {
        Driver { run: self }
    }
}

pub(crate) struct Driver<'a> {
    run: &'a RunGraphics,
}

impl Drop for Driver<'_> {
    fn drop(&mut self) {
        let owner = self.run.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        drop(owner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_retains_its_display_and_media_only_for_its_run() {
        let run = RunGraphics::new(start());
        let driver = run.driver();
        let owner = run.retain();
        let models = Arc::downgrade(&owner.media().models);
        let textures = Arc::downgrade(&owner.media().textures);
        owner.settings().release_map();
        let worker = run.retain();
        drop(owner);
        drop(driver);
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
    fn isolated_worlds_only_retain_their_own_display() {
        let a = crate::sim_world::WorldCell::isolated();
        let b = crate::sim_world::WorldCell::isolated();
        let driver = a.graphics_run.driver();
        let owner = a.graphics();
        let weak = Arc::downgrade(&owner);
        owner.settings().release_map();
        assert!(!b.graphics().settings().take_map_released());
        assert!(a.graphics().settings().take_map_released());
        drop(owner);
        drop(driver);
        assert!(weak.upgrade().is_none());
        assert!(Arc::ptr_eq(&b.graphics(), &b.graphics()));
    }

    #[test]
    #[should_panic(expected = "the graphics system is locked again")]
    fn nested_access_fails_before_waiting_for_the_same_display() {
        let owner = Graphics::new(ee_render::media::GameMedia::default());
        owner.access(|_| owner.access(|_| ()));
    }
}
