//! `RTSMousePointer`'s bodies (LLE round 8, from `src/RTS Engine/Graphics/RTSMousePointer.cpp`): the mouse-pointer
//! thread (the pointer drawn straight to the screen while the graphics thread does not draw it), its construction,
//! teardown and messages.
//!
//! The class stays C++ (`ee/RTSMousePointer.h`: Empire Earth.cpp news it, the UI posts to its thread); its members are
//! the record [`EeRtsMousePointerFields`], a base of the class, which Rust reads and writes directly (the bodies are
//! handed the record; RTSMousePointer.cpp is gone). The thread and the events are Rust objects (ee_base ts), the
//! surface, its screen and the window Rust's (ee_render dx7, ge); the mouse's calls are `RTSMouse`'s and
//! `RTSGraphics`' shims ([`PointerCpp`]).

use core::ffi::{c_char, c_long, c_ulong, c_void};

use ee_base::math::types::Ge2DPoint;

use super::{EeCxxGeSurface, EeCxxGeWindow, EeCxxRtsMouse, EeCxxTsEvent, EeCxxTsThread};

/// `RTSMousePointer`'s members (`ee/RTSMousePointer.h`), in the class's order: a base of the class.
#[repr(C)]
#[allow(non_snake_case)]
pub struct EeRtsMousePointerFields {
    /// the surface the pointer is drawn on (message 0x405)
    pub mSurface: *mut EeCxxGeSurface,
    pub mThread: *mut EeCxxTsThread,
    pub mThreadCreated: *mut EeCxxTsEvent,
    pub mThreadDone: *mut EeCxxTsEvent,
    pub mMouse: *mut EeCxxRtsMouse,
    pub mWindow: *mut EeCxxGeWindow,
    /// drawing enabled (volatile: read by the other threads)
    pub mIsShown: bool,
    /// message 0x401: the thread ends
    pub mQuit: bool,
}

/// A live (or constructing) record.
type P_ = *mut EeRtsMousePointerFields;

ee_base::cpp_shims! {
    trait PointerCpp;
    fn mouse_input_enter() = ee_rtsgcpp_mouse_input_enter;
    fn mouse_input_leave() = ee_rtsgcpp_mouse_input_leave;
    fn mouse_refresh_xy() = ee_rtsgcpp_mouse_refresh_xy;
    fn mouse_update() = ee_rtsgcpp_mouse_update;
    fn mouse_position(mouse: usize) -> *mut Ge2DPoint = ee_rtsmcpp_position;
    fn mouse_begin_frame(mouse: usize) = ee_rtsgcpp_mouse_begin_frame;
    fn mouse_frame_call(mouse: usize, op: u32, surface: usize, origin: *const Ge2DPoint, flag: bool) -> c_long = ee_rtsmcpp_frame_call;
    fn mouse_end_frame(mouse: usize) = ee_rtsgcpp_mouse_end_frame;
}

/// `RTSMouse`' frame calls (ee_gfx mouse_frame.rs's ops): save under, draw, restore under.
const FRAME_SAVE: u32 = 1;
const FRAME_DRAW: u32 = 2;
const FRAME_RESTORE: u32 = 3;

/// The platform's calls (Thread System, floating-point control, sleep).
pub trait PointerPlat {
    fn event_new(&mut self, slot: *mut *mut c_void) -> c_long;
    fn event_free(&mut self, event: *mut c_void);
    fn event_set(&mut self, event: *mut c_void);
    fn event_wait(&mut self, event: *mut c_void);
    fn thread_new(&mut self, slot: *mut *mut c_void, parameter: usize) -> c_long;
    fn thread_free(&mut self, thread: *mut c_void);
    fn thread_set_priority(&mut self, thread: *mut c_void, priority: i32) -> c_long;
    fn thread_set_name(&mut self, thread: *mut c_void, name: *const c_char);
    fn thread_receive(
        &mut self,
        thread: *mut c_void,
        message: &mut c_ulong,
        first: &mut usize,
        second: &mut usize,
    ) -> c_long;
    fn fp_precision53(&mut self);
    fn fp_check53(&mut self);
    fn sleep(&mut self, milliseconds: u32);
    /// `gMousePointerThreadName`'s characters
    fn thread_name(&mut self) -> *const c_char;
    /// `inSurface->GetParentScreen()->GetIsFullScreen()`
    fn full_screen(&mut self, surface: usize) -> bool;
    /// `inWindow->GetClientOrigin()`
    fn client_origin(&mut self, window: usize) -> Ge2DPoint;
    fn verify(&mut self, ok: bool, line: c_ulong, expression: &'static [u8]);
}

const OK: c_long = 0;
const MESSAGE_QUIT: c_ulong = 0x401;

/// `RTSMousePointer::RTSMousePointer` (after `mWindow`): the events, hidden with no surface, the thread (waited
/// for).
///
/// # Safety
/// `pointer` is the C++ object's record under construction.
pub unsafe fn construct<P: PointerPlat>(p: &mut P, pointer: P_, mouse: usize, priority: c_long) {
    unsafe {
        let r = p.event_new(core::ptr::addr_of_mut!((*pointer).mThreadCreated).cast());
        p.verify(r == OK, 44, b"TSScheduler::CreateEvent(this->mThreadCreated) == keseOK");
        let r = p.event_new(core::ptr::addr_of_mut!((*pointer).mThreadDone).cast());
        p.verify(r == OK, 45, b"TSScheduler::CreateEvent(this->mThreadDone) == keseOK");
        (*pointer).mSurface = core::ptr::null_mut();
        (*pointer).mMouse = mouse as *mut EeCxxRtsMouse;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*pointer).mIsShown), false);
        (*pointer).mQuit = false;
        let r = p.thread_new(core::ptr::addr_of_mut!((*pointer).mThread).cast(), pointer as usize);
        p.verify(
            r == OK,
            54,
            b"TSScheduler::CreateThread(this->mThread, RTSMousePointer::Main, (void*)this) == keseOK",
        );
        let thread = (*pointer).mThread.cast::<c_void>();
        let r = p.thread_set_priority(thread, priority as i32);
        p.verify(r == OK, 55, b"this->mThread->SetPriority(inThreadPriority) == keseOK");
        p.event_wait((*pointer).mThreadCreated.cast());
        let name = p.thread_name();
        p.thread_set_name(thread, name);
    }
}

/// `RTSMousePointer::~RTSMousePointer`: the events and the thread.
///
/// # Safety
/// `pointer` is the C++ object's record being destroyed.
pub unsafe fn destruct<P: PointerPlat>(p: &mut P, pointer: P_) {
    unsafe {
        p.event_free((*pointer).mThreadCreated.cast());
        p.event_free((*pointer).mThreadDone.cast());
        p.thread_free((*pointer).mThread.cast());
    }
}

/// `RTSMousePointer::Main`: while shown with a surface, the input mouse updated and, when the pointer moved, the
/// pointer redrawn (restore, save, draw: at the window's client origin unless full screen); every 25 ms.
///
/// # Safety
/// `pointer` is the live object's record.
pub unsafe fn main_loop<C: PointerCpp, P: PointerPlat>(c: &mut C, p: &mut P, pointer: P_) -> c_ulong {
    let mut last = Ge2DPoint { x: -1.0, y: -1.0 };
    let (mut message, mut first, mut second) = (0 as c_ulong, 0usize, 0usize);
    let _ = &mut second;
    unsafe {
        p.event_set((*pointer).mThreadCreated.cast());
        p.fp_precision53();
        while !quitting(pointer) {
            let r = p.thread_receive((*pointer).mThread.cast(), &mut message, &mut first, &mut second);
            p.fp_check53();
            if r == OK {
                handle_message(pointer, message, first);
            }
            let shown = core::ptr::read_volatile(core::ptr::addr_of!((*pointer).mIsShown));
            if shown && !quitting(pointer) && !(*pointer).mSurface.is_null() {
                // the input mouse (RTSGetInputMouse, the game's gMouse) updated under its lock
                c.mouse_input_enter();
                c.mouse_refresh_xy();
                c.mouse_update();
                c.mouse_input_leave();
                let mouse = (*pointer).mMouse as usize;
                let position = *c.mouse_position(mouse);
                if position != last {
                    c.mouse_begin_frame(mouse);
                    last = position;
                    let surface = (*pointer).mSurface as usize;
                    let mut origin = Ge2DPoint { x: 0.0, y: 0.0 };
                    if !p.full_screen(surface) {
                        origin = p.client_origin((*pointer).mWindow as usize);
                    }
                    // RestoreUnder(surface, origin, false), SaveUnder, Draw
                    c.mouse_frame_call(mouse, FRAME_RESTORE, surface, &origin, false);
                    c.mouse_frame_call(mouse, FRAME_SAVE, surface, &origin, false);
                    c.mouse_frame_call(mouse, FRAME_DRAW, surface, &origin, false);
                    c.mouse_end_frame(mouse);
                }
            }
            p.sleep(0x19);
        }
        p.event_set((*pointer).mThreadDone.cast());
    }
    0
}

/// `mQuit` (set by [`handle_message`] on the thread itself).
///
/// # Safety
/// `pointer` is the live object's record.
unsafe fn quitting(pointer: P_) -> bool {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*pointer).mQuit)) }
}

/// `RTSMousePointer::HandleMessage`: quit, hide (0x402), show (0x404), the surface to draw on (0x405).
///
/// # Safety
/// `pointer` is the live object's record.
pub unsafe fn handle_message(pointer: P_, message: c_ulong, first: usize) {
    unsafe {
        match message {
            MESSAGE_QUIT => (*pointer).mQuit = true,
            0x402 => core::ptr::write_volatile(core::ptr::addr_of_mut!((*pointer).mIsShown), false),
            0x404 => core::ptr::write_volatile(core::ptr::addr_of_mut!((*pointer).mIsShown), true),
            0x405 => (*pointer).mSurface = first as *mut EeCxxGeSurface,
            _ => {}
        }
    }
}

#[cfg(not(test))]
mod ffi {
    use super::*;
    use ee_base::shim::ShimFfi as Ffi;

    struct Plat;
    impl PointerPlat for Plat {
        fn event_new(&mut self, slot: *mut *mut c_void) -> c_long {
            // SAFETY: the C++ object's event slot
            unsafe { ee_base::ts::ee_ts_event_new(slot.cast(), true) }
        }
        fn event_free(&mut self, event: *mut c_void) {
            // SAFETY: an event the constructor made
            unsafe { ee_base::ts::ee_ts_event_free(event.cast()) }
        }
        fn event_set(&mut self, event: *mut c_void) {
            // SAFETY: a live event
            unsafe { ee_base::ts::ee_ts_event_set(event.cast()) };
        }
        fn event_wait(&mut self, event: *mut c_void) {
            // SAFETY: a live event
            unsafe { ee_base::ts::ee_ts_event_wait(event.cast(), u32::MAX) };
        }
        fn thread_new(&mut self, slot: *mut *mut c_void, parameter: usize) -> c_long {
            // SAFETY: the C++ object's thread slot
            unsafe {
                ee_base::ts::ee_ts_thread_new(
                    slot.cast(),
                    Some(ee_rts_mouse_pointer_main),
                    parameter as *mut c_void,
                    0,
                    false,
                )
            }
        }
        fn thread_free(&mut self, thread: *mut c_void) {
            // SAFETY: the constructor's thread
            unsafe { ee_base::ts::ee_ts_thread_free(thread.cast()) };
        }
        fn thread_set_priority(&mut self, thread: *mut c_void, priority: i32) -> c_long {
            // SAFETY: a live thread
            unsafe { ee_base::ts::ee_ts_thread_set_priority(thread.cast(), priority) }
        }
        fn thread_set_name(&mut self, thread: *mut c_void, name: *const c_char) {
            // SAFETY: a live thread, a C string
            unsafe { ee_base::ts::ee_ts_thread_set_name(thread.cast(), name) }
        }
        fn thread_receive(
            &mut self,
            thread: *mut c_void,
            message: &mut c_ulong,
            first: &mut usize,
            second: &mut usize,
        ) -> c_long {
            let (mut a, mut b) = (core::ptr::null_mut::<c_void>(), core::ptr::null_mut::<c_void>());
            // SAFETY: a live thread
            let r = unsafe { ee_base::ts::ee_ts_thread_receive(thread.cast(), message, &mut a, &mut b) };
            *first = a as usize;
            *second = b as usize;
            r
        }
        fn fp_precision53(&mut self) {
            ee_base::util::ee_util_fp_set_precision(0x10000);
        }
        fn fp_check53(&mut self) {
            if ee_base::util::ee_util_fp_precision() != 0x10000 {
                ee_base::util::ee_util_fp_set_precision(0x10000);
            }
            if ee_base::util::ee_util_fp_rounding() != 0 {
                ee_base::util::ee_util_fp_set_rounding(0);
            }
        }
        fn sleep(&mut self, milliseconds: u32) {
            ee_base::plat_core::time::PlatSleep(milliseconds);
        }
        fn thread_name(&mut self) -> *const c_char {
            // SAFETY: the global UString (constructed by Empire Earth.cpp before the pointer is made)
            unsafe {
                ee_render::ge::cppobj::str_text(core::ptr::addr_of!(
                    crate::gamecpp::global_objects::gMousePointerThreadName
                ) as usize)
            }
        }
        fn full_screen(&mut self, surface: usize) -> bool {
            use ee_render::dx7::surfobj::{ee_dx7sf_parent, EeDx7Surface};
            // SAFETY: a live surface over its Rust surface; its parent a C++ GEScreen (cppobj.rs CppScreen)
            unsafe {
                let screen = ee_dx7sf_parent(ee_render::ge::cppobj::counted::<EeDx7Surface>(surface));
                let dx7 = (*(screen as *const ee_render::ge::cppobj::CppScreen)).dx7;
                ee_render::dx7::scrobj::ee_dx7sc_flag(dx7.cast(), 1)
            }
        }
        fn client_origin(&mut self, window: usize) -> Ge2DPoint {
            use ee_render::ge::smallobj::{ee_ge_win_origin, EeGeWin};
            // SAFETY: the live game window (a C++ object that is its Rust window alone)
            unsafe { *ee_ge_win_origin(ee_render::ge::cppobj::plain::<EeGeWin>(window)) }
        }
        fn verify(&mut self, ok: bool, line: c_ulong, expression: &'static [u8]) {
            if !ok {
                let mut e = expression.to_vec();
                e.push(0);
                // SAFETY: C strings
                unsafe {
                    ee_base::error::ee_error_verify(
                        c"C:\\EEX\\RTS Engine\\Graphics\\RTSMousePointer.cpp".as_ptr(),
                        line,
                        e.as_ptr().cast(),
                    )
                };
            }
        }
    }

    /// `RTSMousePointer::RTSMousePointer`.
    ///
    /// # Safety
    /// `pointer` is the C++ object's record under construction.
    #[no_mangle]
    pub unsafe extern "C" fn ee_rts_mouse_pointer_construct(
        pointer: *mut EeRtsMousePointerFields,
        mouse: *mut c_void,
        priority: c_long,
    ) {
        unsafe { construct(&mut Plat, pointer, mouse as usize, priority) }
    }

    /// `RTSMousePointer::~RTSMousePointer`.
    ///
    /// # Safety
    /// `pointer` is the C++ object's record being destroyed.
    #[no_mangle]
    pub unsafe extern "C" fn ee_rts_mouse_pointer_destruct(pointer: *mut EeRtsMousePointerFields) {
        unsafe { destruct(&mut Plat, pointer) }
    }

    /// `RTSMousePointer::Main` (the thread's function).
    ///
    /// # Safety
    /// `pointer` is the live object's record (the thread's parameter).
    #[no_mangle]
    pub unsafe extern "C" fn ee_rts_mouse_pointer_main(pointer: *mut c_void) -> c_ulong {
        unsafe { main_loop(&mut Ffi, &mut Plat, pointer.cast()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> EeRtsMousePointerFields {
        EeRtsMousePointerFields {
            mSurface: core::ptr::null_mut(),
            mThread: core::ptr::null_mut(),
            mThreadCreated: core::ptr::null_mut(),
            mThreadDone: core::ptr::null_mut(),
            mMouse: core::ptr::null_mut(),
            mWindow: core::ptr::null_mut(),
            mIsShown: false,
            mQuit: false,
        }
    }

    #[test]
    fn messages_show_hide_quit_and_set_the_surface() {
        let mut r = record();
        let p: P_ = &mut r;
        unsafe {
            handle_message(p, 0x404, 0);
            assert!((*p).mIsShown);
            handle_message(p, 0x402, 0);
            assert!(!(*p).mIsShown);
            handle_message(p, 0x405, 0x33);
            handle_message(p, 0x401, 0);
        }
        assert!(r.mQuit);
        assert_eq!(r.mSurface as usize, 0x33);
    }
}
