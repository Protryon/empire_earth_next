//! `GEWindow`: the game window's platform window, its client size and origin. (`GEFont` and `GEText` went: nothing
//! made one since the old UI's text moved to the platform's fonts; `GEMaterial` went with the models' materials.)
//!
//! The game holds a window as a `GEWindow*`, the address of its boxed [`GameWindow`] (`game_hosts::create_game_window`),
//! which the DX7 plug-in and the game's glue read through a `cppobj::WindowShell`. Its platform calls are
//! [`WindowPlatform`]'s.

use std::collections::BTreeMap;
use std::sync::Mutex;

use ee_base::math::types::Ge2DPoint;
use ee_base::plat_winit::GameWindow as PlatformWindow;

/// The platform calls a window makes.
pub trait WindowPlatform: Sync {
    /// `GameWindow::position`: the client area's top-left corner on the screen.
    fn position(&self, window: PlatformWindow) -> (i32, i32);
    /// `GameWindow::set_size`.
    fn set_size(&self, window: PlatformWindow, width: i32, height: i32);
    /// `GameWindow::destroy`.
    fn destroy(&self, window: PlatformWindow);
}

/// The platform's windows (ee_base).
#[cfg(not(test))]
pub struct Platform;

#[cfg(not(test))]
impl WindowPlatform for Platform {
    fn position(&self, window: PlatformWindow) -> (i32, i32) {
        window.position()
    }
    fn set_size(&self, window: PlatformWindow, width: i32, height: i32) {
        window.set_size(width, height);
    }
    fn destroy(&self, window: PlatformWindow) {
        window.destroy();
    }
}

// Diagnostic readers run on other threads. They only have the GEWindow owner token, which can outlive its window
// across display reactivation. Publish each size pair together and never hold this lock across a platform call.
static CLIENT_SIZES: Mutex<BTreeMap<usize, (u32, u32)>> = Mutex::new(BTreeMap::new());

/// Client dimensions in game pixels for the live GEWindow identified by `owner`.
pub fn window_client_size(owner: usize) -> Option<(u32, u32)> {
    CLIENT_SIZES.lock().unwrap_or_else(|e| e.into_inner()).get(&owner).copied()
}

fn publish_size(owner: usize, width: u32, height: u32) {
    if owner != 0 {
        CLIENT_SIZES.lock().unwrap_or_else(|e| e.into_inner()).insert(owner, (width, height));
    }
}

/// The window.
pub struct GameWindow {
    platform: &'static dyn WindowPlatform,
    /// The `GEWindow*` the game holds (the key of its published size).
    owner: usize,
    /// `mWindow`: the platform window.
    window: PlatformWindow,
    /// `mClientOrigin`, written by [`GameWindow::origin`].
    origin: Ge2DPoint,
    width: u32,
    height: u32,
    /// `mIsFullScreen`: dropping the window destroys the platform window.
    full_screen: bool,
}

/// The name the DX7 plug-in and the game's glue read a window by.
pub type EeGeWin = GameWindow;

impl GameWindow {
    /// `GEWindow(window, width, height, depth, full screen)` held by the game as `owner`; its size published.
    pub fn new(
        platform: &'static dyn WindowPlatform,
        owner: usize,
        window: PlatformWindow,
        width: u32,
        height: u32,
        full_screen: bool,
    ) -> Self {
        publish_size(owner, width, height);
        Self { platform, owner, window, origin: Ge2DPoint::default(), width, height, full_screen }
    }

    /// [`Self::new`] in a box, held by the game as its own address (the `GEWindow*`).
    pub fn boxed(
        platform: &'static dyn WindowPlatform,
        window: PlatformWindow,
        width: u32,
        height: u32,
        full_screen: bool,
    ) -> Box<Self> {
        let mut boxed = Box::new(Self::new(platform, 0, window, width, height, full_screen));
        boxed.owner = core::ptr::from_ref(&*boxed).expose_provenance();
        publish_size(boxed.owner, width, height);
        boxed
    }

    /// `GetClientOrigin()`: the platform window's position, kept in the window.
    pub fn origin(&mut self) -> &Ge2DPoint {
        let (x, y) = self.platform.position(self.window);
        self.origin = Ge2DPoint { x: x as f32, y: y as f32 };
        &self.origin
    }

    /// `GetWidth()`.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// `GetHeight()`.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// `GetWidth()` (`height` false) or `GetHeight()`.
    pub fn size(&self, height: bool) -> u32 {
        if height {
            self.height
        } else {
            self.width
        }
    }

    /// `GetOSRepresentation()`: the platform window.
    pub fn os_window(&self) -> PlatformWindow {
        self.window
    }

    /// `Resize(width, height)`: the platform window's client area, then the stored size.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.platform.set_size(self.window, width as i32, height as i32);
        self.width = width;
        self.height = height;
        publish_size(self.owner, width, height);
    }
}

impl Drop for GameWindow {
    /// `~GEWindow`: the size unpublished; the platform window destroyed only in full-screen mode.
    fn drop(&mut self) {
        CLIENT_SIZES.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.owner);
        if self.full_screen {
            self.platform.destroy(self.window);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake(Mutex<Vec<String>>);

    impl Fake {
        fn take(&self) -> Vec<String> {
            std::mem::take(&mut self.0.lock().unwrap())
        }
    }

    impl WindowPlatform for Fake {
        fn position(&self, window: PlatformWindow) -> (i32, i32) {
            self.0.lock().unwrap().push(format!("position {:#x}", window.to_raw()));
            (12, -4)
        }
        fn set_size(&self, window: PlatformWindow, width: i32, height: i32) {
            self.0.lock().unwrap().push(format!("size {:#x} {width} {height}", window.to_raw()));
        }
        fn destroy(&self, window: PlatformWindow) {
            self.0.lock().unwrap().push(format!("destroy {:#x}", window.to_raw()));
        }
    }

    fn window(raw: usize) -> PlatformWindow {
        PlatformWindow::from_raw(raw).expect("a nonzero id")
    }

    #[test]
    fn window_origin_resize_and_destruction() {
        static FAKE: std::sync::LazyLock<Fake> = std::sync::LazyLock::new(Fake::default);
        let owner = 0x7000;
        let mut w = GameWindow::new(&*FAKE, owner, window(0x400), 640, 480, true);
        assert_eq!(window_client_size(0), None);
        assert_eq!(window_client_size(owner), Some((640, 480)));
        assert_eq!((w.width(), w.height(), w.size(true)), (640, 480, 480));
        assert_eq!(w.os_window(), window(0x400));
        assert_eq!(*w.origin(), Ge2DPoint { x: 12.0, y: -4.0 });
        w.resize(800, 600);
        assert_eq!(std::thread::spawn(move || window_client_size(owner)).join().unwrap(), Some((800, 600)));
        assert_eq!(w.width(), 800);
        assert_eq!(FAKE.take(), ["position 0x400", "size 0x400 800 600"]);
        drop(w);
        assert_eq!(window_client_size(owner), None);
        assert_eq!(FAKE.take(), ["destroy 0x400"]);
        let v = GameWindow::new(&*FAKE, owner, window(0x500), 1, 1, false);
        assert_eq!(window_client_size(owner), Some((1, 1)));
        drop(v);
        assert_eq!(window_client_size(owner), None);
        assert!(FAKE.take().is_empty());
    }
}
