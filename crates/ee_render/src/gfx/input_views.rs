//! The renderer borrows the runtime mouse fields and main viewport. Keep the
//! registration lock through each access so teardown cannot free an object while
//! an accessor is using it. The owning input and render threads remain responsible
//! for synchronizing direct writes to the underlying fields.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};

use ee_base::math::types::{Ge2DPoint, GeRectangle};

use crate::ge::viewport::GeViewport;
use crate::gfx::mouse;

/// Cursor controls shared by the simulation, UI and render threads. Each
/// value is independent and never publishes access to another record.
#[derive(Debug, Default)]
pub struct MouseSignals {
    pointer: AtomicI32,
    frozen: AtomicBool,
    shift: AtomicBool,
}

impl MouseSignals {
    pub fn pointer(&self) -> i32 {
        self.pointer.load(Ordering::Relaxed)
    }
    pub fn frozen(&self) -> bool {
        self.frozen.load(Ordering::Relaxed)
    }
    pub fn shift_mode(&self) -> bool {
        self.shift.load(Ordering::Relaxed)
    }

    pub fn set_pointer(&self, shape: i32) {
        self.pointer.store(shape, Ordering::Relaxed);
    }
    pub fn set_frozen(&self, frozen: bool) {
        self.frozen.store(frozen, Ordering::Relaxed);
    }
    pub fn set_shift_mode(&self, shift: bool) {
        self.shift.store(shift, Ordering::Relaxed);
    }
}

/// Where the mouse's members are (`&gMouse->mPosition`, ...).
#[derive(Debug)]
pub struct EeGfxMouseView {
    pub position: *mut Ge2DPoint,
    pub bounds: *mut GeRectangle,
    pub wheel: *mut i32,
    pub signals: Arc<MouseSignals>,
    pub overlay: *mut i32,
    pub sensitivity: *mut f32,
}

// SAFETY: registration requires the owner to keep these fields accessible
// to renderer threads until unregistration, including across thread handoffs.
unsafe impl Send for EeGfxMouseView {}

struct ViewportAt(*mut GeViewport);
// SAFETY: as above
unsafe impl Send for ViewportAt {}

static MOUSE: Mutex<Option<EeGfxMouseView>> = Mutex::new(None);
static VIEWPORT: Mutex<Option<ViewportAt>> = Mutex::new(None);

/// Publish the live mouse fields to renderer threads.
///
/// # Safety
/// All fields must remain valid and accessible across threads until
/// `unregister_mouse` returns or another view replaces this one.
pub unsafe fn register_mouse(view: EeGfxMouseView) {
    *MOUSE.lock().unwrap() = Some(view);
}

/// Wait for any outstanding access before releasing the owner's field pointers.
pub fn unregister_mouse() {
    *MOUSE.lock().unwrap() = None;
}

/// The main viewport registered (NULL: none).
///
/// # Safety
/// `viewport` is NULL or a `GEViewport` that lives until the next call.
pub unsafe fn ee_gfx_main_viewport_set(viewport: *mut GeViewport) {
    *VIEWPORT.lock().unwrap() = (!viewport.is_null()).then_some(ViewportAt(viewport));
}

fn with_mouse<T>(f: impl FnOnce(&EeGfxMouseView) -> T) -> Option<T> {
    MOUSE.lock().unwrap().as_ref().map(f)
}

fn read<T: Copy>(p: *mut T) -> T {
    // SAFETY: a registered member (the registration's contract); volatile as the C++'s volatile members
    unsafe { std::ptr::read_volatile(p) }
}

/// `gMouse->mPosition`.
pub fn mouse_position() -> Option<Ge2DPoint> {
    with_mouse(|m| read(m.position))
}

/// `gMouse->SetPosition(position)`: the position, clamped into the bounds (`ClampPosition`).
pub fn set_mouse_position(position: Ge2DPoint) {
    with_mouse(|m| {
        let p = mouse::clamp_position(position, &read(m.bounds));
        // SAFETY: the registered member
        unsafe { std::ptr::write_volatile(m.position, p) };
    });
}

/// `gMouse->mWheel`.
pub fn mouse_wheel() -> Option<i32> {
    with_mouse(|m| read(m.wheel))
}

/// `gMouse->mPointer` (the pointer picture: RTSMouse.cpp's and EEMouse.cpp's tables).
pub fn mouse_pointer() -> Option<i32> {
    with_mouse(|m| m.signals.pointer())
}

/// `gMouse->mPointer = pointer`.
pub fn set_mouse_pointer(pointer: i32) {
    with_mouse(|m| m.signals.set_pointer(pointer));
}

pub fn set_mouse_shift_mode(enabled: bool) {
    with_mouse(|m| m.signals.set_shift_mode(enabled));
}

pub fn set_mouse_frozen(frozen: bool) {
    with_mouse(|m| m.signals.set_frozen(frozen));
}

/// `gMouse->mOverlay`.
pub fn mouse_overlay() -> Option<i32> {
    with_mouse(|m| read(m.overlay))
}

/// `gMouse->mIsFrozen`.
pub fn mouse_frozen() -> Option<bool> {
    with_mouse(|m| m.signals.frozen())
}

/// `gMouse->mSensitivity`.
pub fn mouse_sensitivity() -> Option<f32> {
    with_mouse(|m| read(m.sensitivity))
}

/// A copy of `gViewport` (its rectangles, planes, camera and clipping distances).
pub fn main_viewport() -> Option<GeViewport> {
    VIEWPORT.lock().unwrap().as_ref().map(|v| read(v.0))
}

#[cfg(test)]
#[path = "input_views_tests.rs"]
mod tests;
