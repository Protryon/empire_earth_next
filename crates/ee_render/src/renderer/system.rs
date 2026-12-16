//! The graphics system: the [`Renderer`] and the old display it still shares the device with (GX, the
//! DirectDraw/Direct3D emulation the old UI's 2D and the present go through until `iced` Phase 3), behind one
//! re-entrant lock on the graphics thread. Not in `cargo test` (GX's display imports the platform layer).
//!
//! docs/progress/renderer-simplification-plan.md "The target": the renderer owns the device, surface and frame
//! targets; this is the owner the display moves into, piece by piece.

use std::cell::RefCell;
use std::sync::OnceLock;

use parking_lot::{ReentrantMutex, ReentrantMutexGuard};

use crate::gx::ffi::Display;
use crate::gx::gx::{OverlayTarget, PresentHook, PresentRequest, PresentedFrame};
use crate::gx::plat::gx_log;
use crate::renderer::present::{Present, Presenter};
use crate::renderer::{FrameTargets, Renderer};

/// The renderer, the display and the presenter, each borrowed on its own (a pass gets the first two).
pub(crate) struct System {
    pub(crate) renderer: RefCell<Renderer>,
    pub(crate) display: RefCell<Display>,
    pub(crate) presenter: RefCell<Presenter>,
}

// SAFETY: every access holds the system's lock (below); the wgpu objects are Send, and the platform window pointers
// the display keeps are only used under the lock on the graphics thread.
unsafe impl Send for System {}

static SYSTEM: OnceLock<ReentrantMutex<System>> = OnceLock::new();

pub(crate) fn lock() -> ReentrantMutexGuard<'static, System> {
    SYSTEM
        .get_or_init(|| {
            ReentrantMutex::new(System {
                renderer: RefCell::new(Renderer::default()),
                display: RefCell::new(Display::new()),
                presenter: RefCell::new(Presenter::new(gx_log)),
            })
        })
        .lock()
}

/// The renderer, on the graphics thread. `f` must not call the display's entry points except through
/// [`draw_into_frame`].
pub fn with_renderer<R>(f: impl FnOnce(&mut Renderer) -> R) -> R {
    let guard = lock();
    let mut renderer = guard.renderer.borrow_mut();
    f(&mut renderer)
}

/// Runs `f` on the renderer only when the game has an active graphics device (skips headless `ee-sim`, which never
/// starts the display).
pub fn with_active_renderer<R>(f: impl FnOnce(&mut Renderer) -> R) -> Option<R> {
    let guard = SYSTEM.get()?.lock();
    if !guard.display.borrow().active() {
        return None;
    }
    let mut renderer = guard.renderer.borrow_mut();
    Some(f(&mut renderer))
}

/// Runs `f` on the renderer whenever the system exists, even with the display torn down (a mode switch, shutdown).
/// `None` in headless `ee-sim`, which never starts it.
pub fn with_initialized_renderer<R>(f: impl FnOnce(&mut Renderer) -> R) -> Option<R> {
    let guard = SYSTEM.get()?.lock();
    let mut renderer = guard.renderer.borrow_mut();
    Some(f(&mut renderer))
}

/// One of the renderer's passes at its place in the frame: the display's work so far submitted, then `draw` gets
/// the renderer and the scene's targets. False when there is no scene yet.
pub fn draw_into_frame(draw: &mut dyn FnMut(&mut Renderer, &FrameTargets<'_>)) -> bool {
    let guard = lock();
    let mut renderer = guard.renderer.borrow_mut();
    let mut display = guard.display.borrow_mut();
    display.gx.draw_into_frame(&mut |targets| draw(&mut renderer, targets))
}

/// The UI overlay (iced): `draw` gets the back buffer of the frame being built; false when there is none yet.
/// `draw` must not call the display.
pub fn draw_overlay(draw: &mut dyn FnMut(&OverlayTarget<'_>)) -> bool {
    let guard = lock();
    let mut display = guard.display.borrow_mut();
    display.gx.draw_overlay(draw)
}

/// A frame for its window: the capture hook sees it first (with nothing borrowed: it reads the frame back), then
/// the display makes it current on the GPU and the presenter shows it.
pub(crate) fn present(system: &System, request: &PresentRequest) {
    let hook = system.presenter.borrow().hook;
    if let Some(hook) = hook {
        hook(PresentedFrame(request.source));
    }
    let mut display = system.display.borrow_mut();
    let Some(frame) = display.gx.prepare_present(request) else { return };
    let backend = &display.gx.backend;
    let (Some(gpu), Some((view, frame_size))) = (backend.gpu(), backend.sampled_view(frame.texture)) else { return };
    let shown = system.presenter.borrow_mut().present(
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

/// TEST ONLY: the capture hook, run before every presented frame (ee_game's fixture writes `frame.bmp` from it).
pub fn set_capture_hook(hook: Option<PresentHook>) {
    lock().presenter.borrow_mut().hook = hook;
}

/// A line in the game's log (the debugger's output): the renderer's stats.
pub fn log_line(line: &str) {
    crate::gx::plat::gx_log(line);
}
