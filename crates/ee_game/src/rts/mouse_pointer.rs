//! The mouse-pointer thread (was the C++ class `RTSMousePointer`, `src/RTS Engine/Graphics/RTSMousePointer.cpp`,
//! RTTI RTSMousePointer, vtable 0x441c8c; LLE round 8 moved its bodies, game headers round 8 the class): the pointer
//! drawn straight to the screen while the graphics thread does not draw it, its construction, teardown and messages.
//!
//! The object is Rust's ([`Pointer`], in `gMousePointer`'s storage, gamecpp globals.rs); the thread and the events are
//! Rust objects (ee_base ts). The C++ calls left (the thread's name, the mouse and the window) are one-statement
//! shims of `RTSMouse.cpp` ([`PointerCpp`]).

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use ee_base::ts::{Event, MessageThread};

#[cfg(not(test))]
use ee_base::math::types::Ge2DPoint;

/// The pointer thread's object (were `RTSMousePointer`'s members, the vtable pointer's 0x20 bytes).
pub struct Pointer {
    /// +0x08 the thread (a `TSThread`), published before it starts
    pub thread: OnceLock<Arc<MessageThread>>,
    /// +0x0c the thread's start event
    pub created: Option<Event>,
    /// +0x10 the thread's end event
    pub done: Option<Event>,
    /// +0x04 the surface the pointer is drawn on (a `GESurface*`, message 0x405)
    pub surface: AtomicUsize,
    /// +0x14 the `RTSMouse*`
    pub mouse: usize,
    /// +0x1c drawing enabled (volatile in the original)
    pub shown: AtomicBool,
    /// +0x1d message 0x401: the thread ends
    pub quit: AtomicBool,
}

impl Pointer {
    /// Hidden with no surface, no thread yet.
    pub fn new(mouse: usize) -> Self {
        Pointer {
            thread: OnceLock::new(),
            created: None,
            done: None,
            surface: AtomicUsize::new(0),
            mouse,
            shown: AtomicBool::new(false),
            quit: AtomicBool::new(false),
        }
    }
}

const MESSAGE_QUIT: u32 = 0x401;

#[cfg(not(test))]
fn verify(ok: bool, line: u32, expression: &'static [u8]) {
    if !ok {
        ee_base::error::verify_bytes(b"C:\\EEX\\RTS Engine\\Graphics\\RTSMousePointer.cpp", line, expression);
    }
}

/// `RTSMousePointer::RTSMousePointer`: the events, the thread (waited for).
#[cfg(not(test))]
pub fn construct(pointer: &mut Pointer, priority: i32) {
    pointer.created = Some(Event::new(true));
    pointer.done = Some(Event::new(true));
    let param = core::ptr::from_mut(pointer) as usize;
    let slot = &pointer.thread;
    let spawned = ee_base::ts::SCHEDULER.spawn_with(
        0,
        |thread| {
            let _ = slot.set(Arc::clone(thread));
        },
        move || {
            ffi::ee_rts_mouse_pointer_main(param as *mut c_void);
        },
    );
    verify(
        spawned.is_ok(),
        54,
        b"TSScheduler::CreateThread(this->mThread, RTSMousePointer::Main, (void*)this) == keseOK",
    );
    let Ok(thread) = spawned else {
        return;
    };
    thread.set_priority(priority);
    if let Some(ev) = &pointer.created {
        ev.wait();
    }
    thread.set_name(&crate::rts::ge_direct::pointer_thread_name_str());
}

/// `RTSMousePointer::~RTSMousePointer`: the events and the thread.
#[cfg(not(test))]
pub fn destruct(pointer: &mut Pointer) {
    pointer.created = None;
    pointer.done = None;
    if let Some(thread) = pointer.thread.take() {
        let _ = ee_base::ts::SCHEDULER.unregister(Arc::as_ptr(&thread));
    }
}

/// `RTSMousePointer::Main`: while shown with a surface, the input mouse updated and, when the pointer moved, the
/// pointer redrawn (restore, save, draw: at the window's client origin unless full screen); every 25 ms.
#[cfg(not(test))]
pub fn main_loop(me: &Pointer) -> u32 {
    use crate::rts::ge_direct as gd;
    let mut last = Ge2DPoint { x: -1.0, y: -1.0 };
    if let Some(ev) = &me.created {
        ev.set();
    }
    ee_base::util::ee_util_fp_set_precision(0x10000);
    // published by the creator before the thread started
    let Some(thread) = me.thread.get() else {
        return 0;
    };
    while !me.quit.load(Ordering::Acquire) {
        let taken = thread.receive(&ee_base::ts::SCHEDULER);
        if ee_base::util::ee_util_fp_precision() != 0x10000 {
            ee_base::util::ee_util_fp_set_precision(0x10000);
        }
        if ee_base::util::ee_util_fp_rounding() != 0 {
            ee_base::util::ee_util_fp_set_rounding(0);
        }
        if let Ok(m) = taken {
            handle_message(me, m.message, m.first);
        }
        let surface = me.surface.load(Ordering::Acquire);
        if me.shown.load(Ordering::Acquire) && !me.quit.load(Ordering::Acquire) && surface != 0 {
            // the input mouse (RTSGetInputMouse, the game's gMouse) updated under its lock
            gd::mouse_input_enter();
            gd::mouse_refresh_xy();
            gd::mouse_update();
            gd::mouse_input_leave();
            let position = ee_render::gfx::input_views::mouse_position().unwrap_or_default();
            if position != last {
                gd::mouse_begin_frame(me.mouse);
                last = position;
                let origin = if gd::full_screen(surface) { Ge2DPoint::default() } else { gd::client_origin() };
                gd::redraw_pointer(me.mouse, surface, origin);
                gd::mouse_end_frame(me.mouse);
            }
        }
        ee_base::plat_core::time::PlatSleep(0x19);
    }
    if let Some(ev) = &me.done {
        ev.set();
    }
    0
}

/// `RTSMousePointer::HandleMessage`: quit, hide (0x402), show (0x404), the surface to draw on (0x405).
pub fn handle_message(pointer: &Pointer, message: u32, first: usize) {
    match message {
        MESSAGE_QUIT => pointer.quit.store(true, Ordering::Release),
        0x402 => pointer.shown.store(false, Ordering::Release),
        0x404 => pointer.shown.store(true, Ordering::Release),
        0x405 => pointer.surface.store(first, Ordering::Release),
        _ => {}
    }
}

/// The live pointer (`gMousePointer`), or NULL.
fn current() -> *mut Pointer {
    crate::gamecpp::globals::get!(gMousePointer).cast()
}

/// The live pointer reference (callers require `exists()`).
fn current_ref() -> &'static Pointer {
    crate::gamecpp::records::at_head_mut(current() as usize, 0)
}

/// `gMousePointer != NULL`.
pub fn exists() -> bool {
    !current().is_null()
}

/// `gMousePointer->mThread->Post(message, first, NULL, true)`.
pub fn post(message: u32, first: *mut c_void) {
    if let Some(thread) = current_ref().thread.get() {
        thread.post(message, first as usize, 0, true);
    }
}

/// `gMousePointer->mThread->Post(message, NULL, NULL, true)`.
pub fn post_message(message: u32) {
    post(message, core::ptr::null_mut())
}

/// `gMousePointer->mIsShown`.
pub fn shown() -> bool {
    current_ref().shown.load(Ordering::Acquire)
}

/// The thread's Shutdown: the quit message posted, its end awaited.
pub fn shutdown() {
    post_message(MESSAGE_QUIT);
    if let Some(done) = &current_ref().done {
        done.wait();
    }
}

/// Start the thread for the current mouse and publish its handle.
#[cfg(not(test))]
pub fn create() {
    use crate::gamecpp::globals::{get, set};
    let pointer = Box::into_raw(Box::new(Pointer::new(get!(gMouse) as usize)));
    construct(crate::gamecpp::records::at_head_mut(pointer as usize, 0), 0);
    set!(gMousePointer, pointer.cast());
}

/// `delete std::exchange(gMousePointer, nullptr)` (after [`shutdown`]).
#[cfg(not(test))]
pub fn delete() {
    let pointer = current();
    crate::gamecpp::globals::set!(gMousePointer, core::ptr::null_mut());
    // SAFETY: the object create made, its thread ended
    let mut boxed = crate::gamecpp::take_boxed::<Pointer>(pointer as usize);
    destruct(&mut boxed);
}

/// The tests run no C++ (and make no thread).
#[cfg(test)]
pub fn create() {
    panic!("no mouse pointer thread in the tests")
}

/// The tests run no C++.
#[cfg(test)]
pub fn delete() {
    panic!("no mouse pointer thread in the tests")
}

/// `gMousePointer->mThread->Post(message, surface, NULL, true)` (the C++ callers that pass the primary surface).
pub fn ee_rts_mouse_pointer_post(message: u32, surface: *mut c_void) {
    post(message, surface)
}

#[cfg(not(test))]
mod ffi {
    use super::*;

    /// `RTSMousePointer::Main` (the thread's function).
    pub fn ee_rts_mouse_pointer_main(pointer: *mut c_void) -> u32 {
        main_loop(crate::gamecpp::records::at_head_mut(pointer as usize, 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_show_hide_quit_and_set_the_surface() {
        let pointer = Pointer::new(1);
        handle_message(&pointer, 0x404, 0);
        assert!(pointer.shown.load(Ordering::Relaxed));
        handle_message(&pointer, 0x402, 0);
        assert!(!pointer.shown.load(Ordering::Relaxed));
        handle_message(&pointer, 0x405, 0x33);
        assert_eq!(pointer.surface.load(Ordering::Relaxed), 0x33);
        assert!(!pointer.quit.load(Ordering::Relaxed));
        handle_message(&pointer, 0x401, 0);
        assert!(pointer.quit.load(Ordering::Relaxed));
    }
}
