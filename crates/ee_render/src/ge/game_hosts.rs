//! The game's constructors of the GE objects that need its hosts: the texture manager over [`GameManagerHost`]
//! (crate::ge::texobj) and the game window the DX7 screen makes.
//!
//! [`GameManagerHost`]: crate::ge::texobj::GameManagerHost

/// The manager's unique owner. Textures hold checked keys into its table.
#[cfg(not(test))]
#[derive(Debug)]
pub struct OwnedManager(Option<crate::ge::cppobj::ManagerShell>);

#[cfg(not(test))]
impl OwnedManager {
    /// `new GETextureManager(path)` over the game's host, loading through `pack`.
    pub fn new(
        path: Option<&ee_base::fs::path_obj::SharedPath>,
        pack: crate::renderer::texture_files::TexturePack,
    ) -> Self {
        use crate::ge::texobj::{GameManagerHost, TextureManager};
        let shell = crate::ge::cppobj::ManagerShell::new(*TextureManager::new(&GameManagerHost, None, path, pack));
        shell.get().set_owner(shell);
        Self(Some(shell))
    }

    /// The `GETextureManager*` the textures and the screen hold.
    pub fn shell(&self) -> crate::ge::cppobj::ManagerShell {
        self.0.expect("live manager")
    }

    /// `f` on the manager. Its owner calls it only with the manager's calls serialized, and never from inside one.
    pub fn with<R>(&self, f: impl FnOnce(&mut crate::ge::texobj::TextureManager) -> R) -> R {
        f(&mut self.shell().get())
    }

    /// `delete manager`: every texture it can release released (their surfaces through `gx`), then the box freed.
    pub fn destroy(mut self, gx: &mut dyn crate::dx7::api::Gx) {
        self.0.take().unwrap().take().destroy(gx);
    }
}

#[cfg(not(test))]
impl Drop for OwnedManager {
    fn drop(&mut self) {
        if let Some(shell) = self.0.take() {
            drop(shell.take());
        }
    }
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
