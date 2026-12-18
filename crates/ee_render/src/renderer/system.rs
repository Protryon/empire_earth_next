//! The game run owns the renderer, display and presenter. The headless driver need not construct a display.
use std::sync::{Arc, Weak};

use parking_lot::Mutex;

use crate::gx::ffi::Display;
use crate::gx::gx::{OverlayTarget, PresentRequest, PresentedFrame};
use crate::gx::plat::gx_log;
use crate::renderer::present::{Present, Presenter};
use crate::renderer::{FrameTargets, Renderer};

/// The renderer, the display and the presenter: a call borrows the ones it needs (a pass gets the first two). The
/// game's frame hands it down (`&mut System`) to what draws.
pub struct System {
    pub(crate) renderer: Renderer,
    pub(crate) display: Display,
    pub(crate) presenter: Presenter,
}

/// The graphics worker retains its run's owner. Startup, shutdown and legacy callbacks without a worker
/// borrow the same owner through a weak registration. The registration never retains media or GPU resources.
pub struct Graphics {
    system: Mutex<Option<System>>,
    media: crate::media::GameMedia,
}

static ACTIVE: Mutex<Weak<Graphics>> = Mutex::new(Weak::new());

impl Graphics {
    pub fn start(media: crate::media::GameMedia) -> Arc<Self> {
        let mut active = ACTIVE.lock();
        assert_eq!(active.strong_count(), 0, "a graphics run is already active");
        let owner = Arc::new(Self { system: Mutex::new(None), media });
        *active = Arc::downgrade(&owner);
        owner
    }

    pub fn active() -> Arc<Self> {
        ACTIVE.lock().upgrade().expect("graphics callback outside the game run")
    }

    pub fn media(&self) -> &crate::media::GameMedia {
        &self.media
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
        let mut slot = self.system.lock();
        f(slot.get_or_insert_with(|| System {
            renderer: Renderer::with_textures(Arc::clone(&self.media.textures)),
            display: Display::new(),
            presenter: Presenter::new(gx_log),
        }))
    }
}

impl System {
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

/// `f` on the graphics system, locked: a top-level caller's way in until the frame driver owns the system and hands
/// it down (design note "the graphics system without a global", step (c); deleted in (d)). Nothing `f` calls may lock
/// it again.
pub fn with_system<R>(f: impl FnOnce(&mut System) -> R) -> R {
    Graphics::active().access(f)
}

/// The renderer, on the graphics thread. `f` must not call the display's entry points except through
/// [`System::draw_into_frame`].
pub fn with_renderer<R>(f: impl FnOnce(&mut Renderer) -> R) -> R {
    Graphics::active().access(|g| f(g.renderer()))
}

/// A frame for its window: the capture hook sees it first (it may read the frame back), then the display makes it
/// current on the GPU and the presenter shows it.
pub(crate) fn present(system: &mut System, request: &PresentRequest) {
    let System { display, presenter, .. } = system;
    if let Some(hook) = display.gx.settings.capture_hook() {
        let source = request.source;
        hook(PresentedFrame::new(&mut || display.gx.read_frame(source)));
    }
    let Some(frame) = display.gx.prepare_present(request) else { return };
    let backend = &display.gx.backend;
    let (Some(gpu), Some((view, frame_size))) = (backend.gpu(), backend.sampled_view(frame.texture)) else { return };
    let shown = presenter.present(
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
    display.gx.presented(shown);
}

/// A line in the game's log (the debugger's output): the renderer's stats.
pub fn log_line(line: &str) {
    crate::gx::plat::gx_log(line);
}
