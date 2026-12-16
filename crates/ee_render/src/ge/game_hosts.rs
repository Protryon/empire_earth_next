//! The game's constructors of the GE objects that need its hosts: the texture manager over [`GameManagerHost`]
//! (crate::ge::texobj), the DX7 rasterizer and the game window the DX7 screen makes.
//!
//! [`GameManagerHost`]: crate::ge::texobj::GameManagerHost

#[cfg(not(test))]
use std::ffi::c_void;

/// `GETextureManager(path)` over the game's host.
#[cfg(not(test))]
pub fn new_texture_manager(owner: *mut c_void, path: *mut c_void) -> *mut crate::ge::texobj::EeGeTextureManager {
    use crate::ge::texobj::{EeGeTextureManager, GameManagerHost};
    Box::into_raw(EeGeTextureManager::new(&GameManagerHost, owner as usize, path as usize))
}

#[cfg(not(test))]
unsafe fn noop_dx7r_host(
    _: *mut c_void,
    _: crate::dx7::rastobj::EeDx7RastOp,
    _: *mut c_void,
    _: isize,
    _: isize,
) -> isize {
    0
}

#[cfg(not(test))]
unsafe fn dx7_window_error(error: *const std::ffi::c_char) {
    let msg = if error.is_null() { "" } else { std::ffi::CStr::from_ptr(error).to_str().unwrap_or("") };
    let mut line = Vec::with_capacity(16 + msg.len() + 1);
    line.extend_from_slice(b"CreateAWindow: ");
    line.extend_from_slice(msg.as_bytes());
    line.push(b'\n');
    ee_base::error::debug_out(&line);
}

#[cfg(not(test))]
unsafe fn probe_new_window(window: *mut c_void, width: u32, height: u32, style: u32) -> *mut c_void {
    use crate::ge::smallobj::{GameWindow, Platform};
    let _ = style;
    let b = Box::into_raw(Box::new(core::ptr::null_mut::<GameWindow>()));
    *b = Box::into_raw(Box::new(GameWindow::new(&Platform, b as usize, window, width, height, true)));
    b.cast()
}

#[cfg(not(test))]
unsafe fn dx7_game_obj_host(op: crate::dx7::surfobj::EeDx7ObjOp, obj: *mut c_void, a: isize, _: isize) -> isize {
    use crate::dx7::surfobj::EeDx7ObjOp;
    match op {
        EeDx7ObjOp::ProbeWindow => crate::dx7::scrobj::ee_dx7sc_create_window(
            ee_base::plat_core::sim::gPlatSimMode.get() != 0,
            0.0,
            0.0,
            16,
            16,
            "",
            2,
            a as *mut *mut c_void,
            probe_new_window,
            dx7_window_error,
        ) as isize,
        EeDx7ObjOp::WindowDelete => {
            if !obj.is_null() {
                drop(Box::from_raw(*Box::from_raw(obj as *mut *mut crate::ge::smallobj::GameWindow)));
            }
            0
        }
        _ => 0,
    }
}

/// `DX7Screen::CreateAWindow` for the game window (uses `gPlatSimMode`, `ESDebugOut` error logging, and Rust
/// `GEWindow` allocation).
///
/// # Safety
/// `out_window` is a valid pointer.
#[cfg(not(test))]
pub unsafe fn create_game_window(
    x: f32,
    y: f32,
    width: u32,
    height: u32,
    title: &str,
    style: u32,
    out_window: *mut *mut c_void,
) -> i32 {
    crate::dx7::scrobj::ee_dx7sc_create_window(
        ee_base::plat_core::sim::gPlatSimMode.get() != 0,
        x,
        y,
        width,
        height,
        title,
        style,
        out_window,
        probe_new_window,
        dx7_window_error,
    )
}

/// Deletes a Rust-allocated `GEWindow*` (from `create_game_window` / `probe_new_window`).
///
/// # Safety
/// `win` is NULL or a live `GEWindow*` allocated by `probe_new_window`.
#[cfg(not(test))]
pub unsafe fn delete_game_window(win: *mut c_void) {
    if !win.is_null() {
        drop(Box::from_raw(*Box::from_raw(win as *mut *mut crate::ge::smallobj::GameWindow)));
    }
}

/// `GERasterizer(name, tnl)`'s DX7 half over the game's Rust hosts.
///
/// # Safety
/// `owner` and `base` are live.
#[cfg(not(test))]
pub unsafe fn new_dx7_rasterizer(
    owner: *mut c_void,
    base: *mut crate::ge::rastobj::EeGeRasterizer,
    tnl: bool,
) -> *mut crate::dx7::rastobj::EeDx7Rasterizer {
    crate::dx7::surfobj::set_game_obj_host(dx7_game_obj_host);
    crate::dx7::rastobj::ee_dx7r_new(noop_dx7r_host, owner, base, tnl)
}
