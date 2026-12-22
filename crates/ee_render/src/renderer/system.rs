//! The game run owns the renderer, display and presenter. The headless driver need not construct a display.
use std::sync::Arc;

use parking_lot::Mutex;

use crate::gx::ffi::Display;
use crate::gx::gx::{DisplaySettings, OverlayTarget, PresentRequest, PresentedFrame};
use crate::gx::plat::gx_log;
use crate::renderer::present::{Present, PresentStats, Presenter, Profile};
use crate::renderer::{FrameTargets, Renderer};

/// The renderer, the display and the presenter: a call borrows the ones it needs (a pass gets the first two). The
/// game's frame hands it down (`&mut System`) to what draws.
pub struct System {
    pub(crate) renderer: Renderer,
    pub(crate) display: Display,
    pub(crate) presenter: Presenter,
}

/// The graphics worker retains its run's owner. Startup and shutdown borrow the same owner.
pub struct Graphics {
    system: Mutex<Option<System>>,
    media: crate::media::GameMedia,
    settings: Arc<DisplaySettings>,
}

impl Graphics {
    pub fn new(media: crate::media::GameMedia) -> Self {
        Self { system: Mutex::new(None), media, settings: Arc::default() }
    }

    pub fn settings(&self) -> &DisplaySettings {
        &self.settings
    }

    pub fn media(&self) -> &crate::media::GameMedia {
        &self.media
    }

    pub fn with_gx<R>(&self, f: impl FnOnce(&mut crate::dx7::gx::SystemGx<'_>) -> R) -> R {
        self.access(|system| f(&mut system.gx()))
    }

    pub fn access<R>(&self, f: impl FnOnce(&mut System) -> R) -> R {
        thread_local! {
            static HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                HELD.set(false);
            }
        }
        assert!(!HELD.replace(true), "the graphics system is locked again on this thread");
        let _reset = Reset;
        crate::media::not_in_a_tick("the graphics system");
        let mut slot = self.system.lock();
        f(slot.get_or_insert_with(|| System {
            renderer: Renderer::with_media(self.media.clone()),
            display: Display::new(self.settings.clone()),
            presenter: Presenter::new(gx_log),
        }))
    }
}

impl System {
    /// Opt in for one raster-show operation. The normal path takes no timestamps.
    pub fn begin_present_profile(&mut self) {
        self.presenter.profile = Some(Profile::start());
    }

    pub fn end_present_profile(&mut self) -> PresentStats {
        self.presenter.profile.take().map(|p| p.stats).unwrap_or_default()
    }

    pub fn settings(&self) -> &DisplaySettings {
        &self.display.gx.settings
    }

    /// The renderer.
    pub fn renderer(&mut self) -> &mut Renderer {
        &mut self.renderer
    }

    /// One of the renderer's passes at its place in the frame: the display's work so far submitted, then `draw` gets
    /// the renderer and the scene's targets. False when there is no scene yet.
    pub fn draw_into_frame(&mut self, draw: &mut dyn FnMut(&mut Renderer, &FrameTargets<'_>)) -> bool {
        let System { renderer, display, .. } = self;
        display.gx.draw_into_frame(&mut |targets| draw(renderer, targets))
    }

    /// The UI overlay (iced): `draw` gets the back buffer of the frame being built; false when there is none yet.
    pub fn draw_overlay(&mut self, draw: &mut dyn FnMut(&OverlayTarget<'_>)) -> bool {
        self.display.gx.draw_overlay(draw)
    }
}

/// A frame for its window: the capture hook sees it first (it may read the frame back), then the display makes it
/// current on the GPU and the presenter shows it.
pub(crate) fn present(system: &mut System, request: &PresentRequest) {
    let System { display, presenter, .. } = system;
    if let Some(p) = &mut presenter.profile {
        p.lap();
    }
    if let Some(hook) = display.gx.settings.capture_hook() {
        let source = request.source;
        hook(PresentedFrame::new(&mut || {
            if let Some(p) = &mut presenter.profile {
                p.stats.readbacks += 1;
            }
            display.gx.read_frame(source)
        }));
    }
    if let Some(p) = &mut presenter.profile {
        p.stats.hook += p.lap();
    }
    let Some(frame) = display.gx.prepare_present(request) else { return };
    let backend = &display.gx.backend;
    let (Some(gpu), Some((view, frame_size))) = (backend.gpu(), backend.sampled_view(frame.texture)) else { return };
    if let Some(p) = &mut presenter.profile {
        p.stats.prepare += p.lap();
    }
    presenter.present(
        gpu,
        &Present {
            window: frame.window,
            client: frame.client,
            frame: view,
            frame_size,
            wait: frame.wait,
            gamma: frame.gamma,
            frame_limit: frame.frame_limit,
        },
    );
}

/// A line in the game's log (the debugger's output): the renderer's stats.
pub fn log_line(line: &str) {
    crate::gx::plat::gx_log(line);
}
