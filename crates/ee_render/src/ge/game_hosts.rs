//! The game window and the DX7 screen's probe window.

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
    GameWindow::boxed(&Platform, window, width, height, true)
}

/// `DX7Screen::CreateAWindow` for the game window (uses `SIM_MODE`, `ESDebugOut` error logging, and Rust
/// `GEWindow` allocation).
#[cfg(not(test))]
pub fn create_game_window(x: f32, y: f32, width: u32, height: u32, title: &str, style: u32) -> Option<OwnedWindow> {
    let sim = ee_base::plat_core::sim::SIM_MODE.get() != 0;
    crate::dx7::scrobj::create_platform_window(sim, x, y, width, height, title, style, new_window, dx7_window_error)
        .map(|window| OwnedWindow(crate::ge::cppobj::WindowShell::new(*window)))
}

/// The DX7 screen's 16 x 16 probe window (`CreateAWindow({0, 0}, 16, 16, "TestWindowClass", "", &window, 2, NULL)`),
/// owned by its caller (dropping it deletes it); none when the platform refuses.
#[cfg(not(test))]
pub fn create_probe_window() -> Option<Box<crate::ge::smallobj::GameWindow>> {
    let sim = ee_base::plat_core::sim::SIM_MODE.get() != 0;
    crate::dx7::scrobj::create_platform_window(sim, 0.0, 0.0, 16, 16, "", 2, new_window, dx7_window_error)
}

/// Retire the window key when the game releases its owner.
#[cfg(not(test))]
pub struct OwnedWindow(crate::ge::cppobj::WindowShell);

#[cfg(not(test))]
impl OwnedWindow {
    pub fn shell(&self) -> crate::ge::cppobj::WindowShell {
        self.0
    }
}
#[cfg(not(test))]
impl Drop for OwnedWindow {
    fn drop(&mut self) {
        drop(self.0.take());
    }
}
