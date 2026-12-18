//! The game's constructors of the GE objects that need its hosts: the texture manager over [`GameManagerHost`]
//! (crate::ge::texobj) and the game window the DX7 screen makes.
//!
//! [`GameManagerHost`]: crate::ge::texobj::GameManagerHost

/// The game's texture manager (`GETextureManager`), boxed, owned here: the textures and the screen reach it by its
/// [`ManagerShell`](crate::ge::cppobj::ManagerShell). Given back with [`OwnedManager::destroy`]. Its owner reaches
/// it from several threads (the box's address is published once, before the owner is), but only inside its
/// serialized section (`gamecpp::texture_manager`'s `access` lock and `Held`), never re-entered.
#[cfg(not(test))]
#[derive(Debug)]
pub struct OwnedManager(std::sync::atomic::AtomicPtr<crate::ge::texobj::TextureManager>);

#[cfg(not(test))]
impl OwnedManager {
    /// `new GETextureManager(path)` over the game's host, loading through `pack`.
    pub fn new(
        path: Option<&ee_base::fs::path_obj::SharedPath>,
        pack: crate::renderer::texture_files::TexturePack,
    ) -> Self {
        use crate::ge::texobj::{GameManagerHost, TextureManager};
        let boxed = std::ptr::NonNull::from(Box::leak(TextureManager::new(&GameManagerHost, None, path, pack)));
        let shell = crate::ge::cppobj::ManagerShell::of(boxed);
        shell.get().set_owner(shell);
        Self(std::sync::atomic::AtomicPtr::new(shell.as_ptr()))
    }

    /// The `GETextureManager*` the textures and the screen hold.
    pub fn shell(&self) -> crate::ge::cppobj::ManagerShell {
        let boxed = self.0.load(std::sync::atomic::Ordering::Acquire);
        crate::ge::cppobj::ManagerShell::of(std::ptr::NonNull::new(boxed).expect("the owner's box"))
    }

    /// `f` on the manager. Its owner calls it only with the manager's calls serialized, and never from inside one.
    pub fn with<R>(&self, f: impl FnOnce(&mut crate::ge::texobj::TextureManager) -> R) -> R {
        f(self.shell().get())
    }

    /// `delete manager`: every texture it can release released (their surfaces through `gx`), then the box freed.
    pub fn destroy(self, gx: &mut dyn crate::dx7::api::Gx) {
        // SAFETY: the box `new` leaked, freed once here (the owner is consumed)
        unsafe { Box::from_raw(self.0.into_inner()) }.destroy(gx);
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
        .map(OwnedWindow)
}

/// The DX7 screen's 16 x 16 probe window (`CreateAWindow({0, 0}, 16, 16, "TestWindowClass", "", &window, 2, NULL)`),
/// owned by its caller (dropping it deletes it); none when the platform refuses.
#[cfg(not(test))]
pub fn create_probe_window() -> Option<Box<crate::ge::smallobj::GameWindow>> {
    let sim = ee_base::plat_core::sim::SIM_MODE.get() != 0;
    crate::dx7::scrobj::create_platform_window(sim, 0.0, 0.0, 16, 16, "", 2, new_window, dx7_window_error)
}

/// The game owns the window behind its app-thread publication lock. The allocation stays in place while
/// the screen and the game hold its shell. The owner drops the box after the screen releases it.
#[cfg(not(test))]
pub struct OwnedWindow(Box<crate::ge::smallobj::GameWindow>);

#[cfg(not(test))]
impl OwnedWindow {
    /// Borrow the allocation's address without forming an exclusive reference to the window.
    pub fn shell(&mut self) -> crate::ge::cppobj::WindowShell {
        let address = std::ptr::NonNull::new(Box::as_mut_ptr(&mut self.0)).expect("a boxed window");
        crate::ge::cppobj::WindowShell::of(address)
    }
}
