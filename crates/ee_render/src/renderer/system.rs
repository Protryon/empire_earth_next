//! The graphics system: the [`Renderer`] and the old display it still shares the device with (GX, the
//! DirectDraw/Direct3D emulation the old UI's 2D and the present go through until `iced` Phase 3), behind one lock
//! on the graphics thread. Not in `cargo test` (GX's display imports the platform layer).
//!
//! docs/progress/renderer-simplification-plan.md "The target": the renderer owns the device, surface and frame
//! targets; this is the owner the display moves into, piece by piece ("Design note: the graphics system without a
//! global" is the way off the global).
//!
//! The lock is not re-entrant: a call holding the system (a renderer closure, a display call, a pass) borrows the
//! parts it needs from the one guard and calls nothing that locks again. Locking twice on one thread is a bug, and
//! [`lock`] panics on it rather than deadlock.

use std::cell::Cell;
use std::ops::{Deref, DerefMut};
use std::sync::OnceLock;

use parking_lot::{Mutex, MutexGuard};

use crate::gx::ffi::Display;
use crate::gx::gx::{OverlayTarget, PresentHook, PresentRequest, PresentedFrame};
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

static SYSTEM: OnceLock<Mutex<System>> = OnceLock::new();

thread_local! {
    /// Whether this thread holds the system.
    static HELD: Cell<bool> = const { Cell::new(false) };
}

/// The system, locked by this thread.
pub(crate) struct SystemGuard(MutexGuard<'static, System>);

impl Deref for SystemGuard {
    type Target = System;
    fn deref(&self) -> &System {
        &self.0
    }
}

impl DerefMut for SystemGuard {
    fn deref_mut(&mut self) -> &mut System {
        &mut self.0
    }
}

impl Drop for SystemGuard {
    fn drop(&mut self) {
        HELD.set(false);
    }
}

fn guard(system: &'static Mutex<System>) -> SystemGuard {
    assert!(
        !HELD.replace(true),
        "the graphics system is locked again on the thread that holds it (a renderer or display call inside another)"
    );
    SystemGuard(system.lock())
}

/// The system (made on first use).
pub(crate) fn lock() -> SystemGuard {
    guard(SYSTEM.get_or_init(|| {
        Mutex::new(System { renderer: Renderer::default(), display: Display::new(), presenter: Presenter::new(gx_log) })
    }))
}

/// The system if it was made: headless `ee-sim` never makes it.
fn lock_made() -> Option<SystemGuard> {
    SYSTEM.get().map(guard)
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
    f(&mut lock())
}

/// The renderer, on the graphics thread. `f` must not call the display's entry points except through
/// [`draw_into_frame`].
pub fn with_renderer<R>(f: impl FnOnce(&mut Renderer) -> R) -> R {
    f(&mut lock().renderer)
}

/// Runs `f` on the renderer only when the game has an active graphics device (skips headless `ee-sim`, which never
/// starts the display).
pub fn with_active_renderer<R>(f: impl FnOnce(&mut Renderer) -> R) -> Option<R> {
    let mut system = lock_made()?;
    if !system.display.active() {
        return None;
    }
    Some(f(&mut system.renderer))
}

/// Runs `f` on the renderer whenever the system exists, even with the display torn down (a mode switch, shutdown).
/// `None` in headless `ee-sim`, which never starts it.
pub fn with_initialized_renderer<R>(f: impl FnOnce(&mut Renderer) -> R) -> Option<R> {
    Some(f(&mut lock_made()?.renderer))
}

/// One of the renderer's passes at its place in the frame: the display's work so far submitted, then `draw` gets
/// the renderer and the scene's targets. False when there is no scene yet.
pub fn draw_into_frame(draw: &mut dyn FnMut(&mut Renderer, &FrameTargets<'_>)) -> bool {
    lock().draw_into_frame(draw)
}

/// The UI overlay (iced): `draw` gets the back buffer of the frame being built; false when there is none yet.
/// `draw` must not call the display.
pub fn draw_overlay(draw: &mut dyn FnMut(&OverlayTarget<'_>)) -> bool {
    lock().draw_overlay(draw)
}

/// A frame for its window: the capture hook sees it first (it may read the frame back), then the display makes it
/// current on the GPU and the presenter shows it.
pub(crate) fn present(system: &mut System, request: &PresentRequest) {
    let System { display, presenter, .. } = system;
    if let Some(hook) = presenter.hook {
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

/// TEST ONLY: the capture hook, run before every presented frame (ee_game's fixture writes `frame.bmp` from it).
pub fn set_capture_hook(hook: Option<PresentHook>) {
    lock().presenter.hook = hook;
}

/// A line in the game's log (the debugger's output): the renderer's stats.
pub fn log_line(line: &str) {
    crate::gx::plat::gx_log(line);
}
