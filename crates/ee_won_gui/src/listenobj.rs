//! A component's listener as a Rust object (R6 WON GUI round 43): the original's ComponentListener and its two
//! subclasses, ComponentListenerComp (the events handed on to a component's HandleComponentEvent) and
//! ComponentListenerFunc (the events handed to a function), are one C++ RefCount without a vtable
//! (`RefCount::Release` gives its last reference to `ee_won_gstr_free`, which frees it by its kind). The extra data's
//! listener holds it as it held the C++ one; compobj.rs's `bubble` hands it the event.

use std::ffi::c_void;

/// The kind of a Rust-made RefCount that is a listener (guistrobj.rs's texts are 0, wmobj.rs's events 1, soundobj.rs's
/// sounds 2, wrapobj.rs's wrapped texts 3).
pub const EE_WON_RC_LISTENER: u32 = ee_won_net::rckind::EeWonRcKind::Listener.raw();

/// The listener: a component to hand the events on to, or a function.
#[repr(C)]
pub struct EeWonListener {
    vtable: *const c_void,
    refs: i32,
    kind: u32,
    /// the component (borrowed, as ComponentListenerComp's `mComponent`), or 0
    comp: isize,
    /// the function (ComponentListenerFunc's `mCallback`), or none
    func: Option<unsafe extern "C" fn(*mut c_void)>,
}

fn new_listener(comp: isize, func: Option<unsafe extern "C" fn(*mut c_void)>) -> *mut c_void {
    let l = EeWonListener { vtable: std::ptr::null(), refs: 0, kind: EE_WON_RC_LISTENER, comp, func };
    Box::into_raw(Box::new(l)) as *mut c_void
}

/// `new ComponentListenerComp(comp)`: a listener that hands the events on to the component (no reference yet).
#[no_mangle]
pub extern "C" fn ee_won_listener_comp(comp: *mut c_void) -> *mut c_void {
    new_listener(comp as isize, None)
}

/// `new ComponentListenerFunc(func)`: a listener that calls the function with each event (no reference yet).
#[no_mangle]
pub extern "C" fn ee_won_listener_func(func: Option<unsafe extern "C" fn(*mut c_void)>) -> *mut c_void {
    new_listener(0, func)
}

/// Whether `l` (0 or a live RefCount) is a Rust listener.
///
/// # Safety
/// `l` is 0 or a live RefCount object.
pub(crate) unsafe fn is_listener(l: isize) -> bool {
    // SAFETY: the contract: its vtable slot, then (for one without a vtable) its kind
    l != 0 && unsafe { *(l as *const usize) == 0 && (*(l as *const EeWonListener)).kind == EE_WON_RC_LISTENER }
}

/// What a Rust listener does with an event: Some(component) to hand it on to, or None after calling its function.
///
/// # Safety
/// `l` is a live Rust listener, `ev` a live event.
pub(crate) unsafe fn handle(l: isize, ev: isize) -> Option<isize> {
    // SAFETY: the contract
    let l = unsafe { &*(l as *const EeWonListener) };
    if let Some(f) = l.func {
        // SAFETY: the function the listener was made with, given the event as ComponentListenerFunc did
        unsafe { f(ev as *mut c_void) };
        return None;
    }
    Some(l.comp)
}

/// A listener freed at its last reference.
///
/// # Safety
/// `l` came from `ee_won_listener_comp` or `ee_won_listener_func` and is not used again.
pub(crate) unsafe fn free_listener(l: *mut c_void) {
    // SAFETY: the contract: made by Box
    drop(unsafe { Box::from_raw(l as *mut EeWonListener) });
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" fn seen(ev: *mut c_void) {
        SEEN.with(|s| s.set(ev as isize));
    }
    thread_local! { static SEEN: std::cell::Cell<isize> = const { std::cell::Cell::new(0) }; }

    #[test]
    fn a_listener_hands_on_or_calls() {
        let c = ee_won_listener_comp(0x40 as *mut c_void) as isize;
        let f = ee_won_listener_func(Some(seen)) as isize;
        // SAFETY: the listeners just made
        unsafe {
            assert!(is_listener(c) && is_listener(f) && !is_listener(0));
            assert_eq!(handle(c, 0x99), Some(0x40));
            assert_eq!(handle(f, 0x77), None);
            free_listener(c as *mut c_void);
            free_listener(f as *mut c_void);
        }
        assert_eq!(SEEN.with(|s| s.get()), 0x77);
    }
}
