//! The game's constructors of the GE objects that need its hosts: the texture manager over [`GameManagerHost`]
//! (crate::ge::texobj) and the game window the DX7 screen makes.
//!
//! [`GameManagerHost`]: crate::ge::texobj::GameManagerHost

#[cfg(not(test))]
use std::ffi::c_void;

/// `GETextureManager(path)` over the game's host.
#[cfg(not(test))]
pub fn new_texture_manager(
    owner: *mut c_void,
    path: Option<&ee_base::fs::path_obj::SharedPath>,
) -> *mut crate::ge::texobj::TextureManager {
    use crate::ge::texobj::{GameManagerHost, TextureManager};
    Box::into_raw(TextureManager::new(&GameManagerHost, owner as usize, path))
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

/// A new `GEWindow*` over the platform window `window`: a boxed slot holding the window, whose owner is the slot.
#[cfg(not(test))]
fn probe_new_window(window: *mut c_void, width: u32, height: u32, _style: u32) -> *mut c_void {
    use crate::ge::smallobj::{GameWindow, Platform};
    let slot = Box::into_raw(Box::new(core::ptr::null_mut::<GameWindow>()));
    let game_window = GameWindow::new(&Platform, slot.expose_provenance(), window, width, height, true);
    // SAFETY: the slot was just made and is not shared yet
    unsafe { slot.write(Box::into_raw(Box::new(game_window))) };
    slot.cast()
}

/// `DX7Screen::CreateAWindow` for the game window (uses `SIM_MODE`, `ESDebugOut` error logging, and Rust
/// `GEWindow` allocation).
#[cfg(not(test))]
pub fn create_game_window(
    x: f32,
    y: f32,
    width: u32,
    height: u32,
    title: &str,
    style: u32,
    out_window: &mut *mut c_void,
) -> i32 {
    let sim = ee_base::plat_core::sim::SIM_MODE.get() != 0;
    // SAFETY: `out_window` is a live slot; the two callbacks are the game's window maker and error log
    unsafe {
        crate::dx7::scrobj::ee_dx7sc_create_window(
            sim,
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
