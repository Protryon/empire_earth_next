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
    pack: crate::renderer::texture_files::TexturePack,
) -> *mut crate::ge::texobj::TextureManager {
    use crate::ge::texobj::{GameManagerHost, TextureManager};
    Box::into_raw(TextureManager::new(&GameManagerHost, owner as usize, path, pack))
}

#[cfg(not(test))]
fn dx7_window_error(msg: &str) {
    let mut line = Vec::with_capacity(16 + msg.len() + 1);
    line.extend_from_slice(b"CreateAWindow: ");
    line.extend_from_slice(msg.as_bytes());
    line.push(b'\n');
    ee_base::error::debug_out(&line);
}

/// A new `GEWindow` over the platform window `window`, boxed: the game holds it by its address (the `GEWindow*`).
#[cfg(not(test))]
fn new_window(
    window: ee_base::plat_winit::GameWindow,
    width: u32,
    height: u32,
    _style: u32,
) -> Box<crate::ge::smallobj::GameWindow> {
    use crate::ge::smallobj::{GameWindow, Platform};
    GameWindow::boxed(&Platform, core::ptr::without_provenance_mut(window.to_raw()), width, height, true)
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
    match crate::dx7::scrobj::create_platform_window(
        sim,
        x,
        y,
        width,
        height,
        title,
        style,
        new_window,
        dx7_window_error,
    ) {
        Some(window) => {
            *out_window = Box::into_raw(window).cast();
            0
        }
        None => 1,
    }
}

/// The DX7 screen's 16 x 16 probe window (`CreateAWindow({0, 0}, 16, 16, "TestWindowClass", "", &window, 2, NULL)`),
/// owned by its caller (dropping it deletes it); none when the platform refuses.
#[cfg(not(test))]
pub fn create_probe_window() -> Option<Box<crate::ge::smallobj::GameWindow>> {
    let sim = ee_base::plat_core::sim::SIM_MODE.get() != 0;
    crate::dx7::scrobj::create_platform_window(sim, 0.0, 0.0, 16, 16, "", 2, new_window, dx7_window_error)
}

/// Deletes a Rust-allocated `GEWindow*` (from `create_game_window`).
///
/// # Safety
/// `win` is NULL or a live `GEWindow*` allocated by `create_game_window`.
#[cfg(not(test))]
pub unsafe fn delete_game_window(win: *mut c_void) {
    if !win.is_null() {
        drop(Box::from_raw(win.cast::<crate::ge::smallobj::GameWindow>()));
    }
}
