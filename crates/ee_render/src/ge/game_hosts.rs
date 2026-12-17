//! The game's constructors of the GE objects that need its hosts: the texture manager over [`GameManagerHost`]
//! (crate::ge::texobj) and the game window the DX7 screen makes.
//!
//! [`GameManagerHost`]: crate::ge::texobj::GameManagerHost

#[cfg(not(test))]
use std::ffi::c_void;

/// The game's texture manager (`GETextureManager`), boxed, owned here: the textures and the screen reach it by its
/// [`ManagerShell`](crate::ge::cppobj::ManagerShell). Given back with [`OwnedManager::destroy`].
#[cfg(not(test))]
#[derive(Debug)]
pub struct OwnedManager(crate::ge::cppobj::ManagerShell);

// SAFETY: the owner reaches the manager from several threads through `&self`, but only inside its serialized
// section (`gamecpp::texture_manager`'s `access` lock and `Held`), never re-entered: one borrow at a time.
#[cfg(not(test))]
unsafe impl Send for OwnedManager {}
// SAFETY: as for `Send`.
#[cfg(not(test))]
unsafe impl Sync for OwnedManager {}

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
        Self(shell)
    }

    /// The `GETextureManager*` the textures and the screen hold.
    pub fn shell(&self) -> crate::ge::cppobj::ManagerShell {
        self.0
    }

    /// `f` on the manager. Its owner calls it only with the manager's calls serialized, and never from inside one.
    pub fn with<R>(&self, f: impl FnOnce(&mut crate::ge::texobj::TextureManager) -> R) -> R {
        f(self.0.get())
    }

    /// `delete manager`: every texture it can release released (their surfaces through `gx`), then the box freed.
    pub fn destroy(self, gx: &mut dyn crate::dx7::api::Gx) {
        // SAFETY: the box `new` leaked, freed once here (the owner is consumed)
        unsafe { Box::from_raw(self.0.as_ptr()) }.destroy(gx);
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
