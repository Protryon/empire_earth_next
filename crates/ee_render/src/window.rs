//! The game window: the platform's window made for the display's style, its client size, and the size the
//! other threads read.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use ee_base::plat_winit::{GameWindow as PlatformWindow, WindowOptions};

use crate::geval::vertarr::round_to_int;

/// The platform calls a window makes.
pub trait WindowPlatform: Sync {
    /// `GameWindow::set_size`.
    fn set_size(&self, window: PlatformWindow, width: i32, height: i32);
    /// `GameWindow::destroy`.
    fn destroy(&self, window: PlatformWindow);
}

/// The platform's windows (ee_base).
#[cfg(not(test))]
struct Platform;

#[cfg(not(test))]
impl WindowPlatform for Platform {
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
    width: u32,
    height: u32,
    /// `mIsFullScreen`: dropping the window destroys the platform window.
    full_screen: bool,
}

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
        Self { platform, owner, window, width, height, full_screen }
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

/// The game window, shared: the last holder closes it.
#[derive(Clone)]
pub struct SharedWindow {
    key: usize,
    window: Arc<parking_lot::Mutex<GameWindow>>,
}

impl SharedWindow {
    #[cfg(not(test))]
    fn new(window: PlatformWindow, width: u32, height: u32) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let key = NEXT.fetch_add(1, Ordering::Relaxed);
        let window = GameWindow::new(&Platform, key, window, width, height, true);
        Self { key, window: Arc::new(parking_lot::Mutex::new(window)) }
    }

    /// The window's key: what [`window_client_size`] takes. No two windows of a run have the same one.
    pub fn key(&self) -> usize {
        self.key
    }

    /// The window, for one call.
    pub fn get(&self) -> parking_lot::MutexGuard<'_, GameWindow> {
        self.window.lock()
    }
}

/// What `CreateAWindow` makes of its style, display and origin: which platform call, its size and options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowParams {
    pub create_at: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub options: WindowOptions,
}

/// `CreateAWindow`'s choice: `sim` the headless simulation; `style` as `GEScreen::CreateAWindow`.
#[allow(clippy::too_many_arguments)]
pub fn window_params(
    sim: bool,
    style: u32,
    width: i32,
    height: i32,
    display_width: i32,
    display_height: i32,
    x: f32,
    y: f32,
) -> WindowParams {
    let plain = |options| WindowParams { create_at: false, x: 0, y: 0, width, height, options };
    if sim || style == 2 {
        plain(WindowOptions { hidden: true, borderless: true, ..Default::default() })
    } else if style == 1 {
        plain(WindowOptions { resizable: true, ..Default::default() })
    } else if width >= display_width && height >= display_height {
        WindowParams {
            create_at: false,
            x: 0,
            y: 0,
            width: display_width,
            height: display_height,
            options: WindowOptions { fullscreen: true, ..Default::default() },
        }
    } else {
        WindowParams {
            create_at: true,
            x: round_to_int(x),
            y: round_to_int(y),
            width,
            height,
            options: WindowOptions { borderless: true, topmost: true, ..Default::default() },
        }
    }
}

/// The calls `DX7Screen::CreateAWindow` makes (the platform's, the error record's, the thread system's and the C++
/// window's constructor).
pub trait WindowCalls {
    /// The window the game holds over the platform window (a `GEWindow`).
    type Window;
    /// `PlatWindowGetDisplayLogicalSize(NULL)` (the sizes stay 0 when it fails).
    fn display_size(&mut self) -> (i32, i32);
    /// `PlatWindowCreateAt` (`at`) or `PlatWindowCreate`: the window, none when the platform refuses.
    fn create(&mut self, params: &WindowParams) -> Option<PlatformWindow>;
    /// The failure's debug line (`CreateAWindow: ` and the platform's error), `ESRecordNativeError(PlatGetLastError())`,
    /// `ESGetNativeError()`.
    fn failed(&mut self);
    /// `PlatCursorShow(0); TSThread::DispatchWindowEvents()`.
    fn shown(&mut self);
    /// `new GEWindow(window, width, height, style, true)`.
    fn new_window(&mut self, window: PlatformWindow, width: u32, height: u32, style: u32) -> Self::Window;
}

/// `DX7Screen::CreateAWindow`: the platform window at the origin (or centred, or full screen: [`window_params`])
/// and its `GEWindow`; none (kErrorNativeError) when the platform refuses.
#[allow(clippy::too_many_arguments)]
pub fn create_window<C: WindowCalls>(
    c: &mut C,
    sim: bool,
    x: f32,
    y: f32,
    width: u32,
    height: u32,
    style: u32,
) -> Option<C::Window> {
    let (display_width, display_height) = c.display_size();
    let params = window_params(sim, style as u32, width as i32, height as i32, display_width, display_height, x, y);
    let Some(window) = c.create(&params) else {
        c.failed();
        return None;
    };
    c.shown();
    Some(c.new_window(window, width, height, style))
}

/// The platform's calls.
#[cfg(not(test))]
struct PlatformCalls<'a> {
    title: &'a str,
    last_error: String,
}

#[cfg(not(test))]
impl WindowCalls for PlatformCalls<'_> {
    type Window = SharedWindow;
    fn display_size(&mut self) -> (i32, i32) {
        ee_base::plat_winit::primary_display_logical_size().unwrap_or_default()
    }
    fn create(&mut self, p: &WindowParams) -> Option<PlatformWindow> {
        let position = p.create_at.then_some((p.x, p.y));
        PlatformWindow::create(self.title, position, (p.width, p.height), p.options)
            .inspect_err(|error| self.last_error = error.to_string())
            .ok()
    }
    fn failed(&mut self) {
        ee_base::error::debug_out(format!("CreateAWindow: {}\n", self.last_error).as_bytes());
        // Windows: the system's last error (POSIX has none to record)
        #[cfg(windows)]
        ee_base::error::record_native_error(
            std::io::Error::last_os_error().raw_os_error().map_or(0, |code| code as u32),
        );
        ee_base::error::native_error();
    }
    fn shown(&mut self) {
        ee_base::plat_winit::show_cursor(false);
        ee_base::ts::dispatch_window_events();
    }
    fn new_window(&mut self, window: PlatformWindow, width: u32, height: u32, _style: u32) -> SharedWindow {
        SharedWindow::new(window, width, height)
    }
}

/// The game window at (`x`, `y`) as `style` asks ([`window_params`]); none (logged) when the platform refuses.
#[cfg(not(test))]
pub fn create_game_window(x: f32, y: f32, width: u32, height: u32, title: &str, style: u32) -> Option<SharedWindow> {
    let sim = ee_base::plat_core::sim::SIM_MODE.get() != 0;
    create_window(&mut PlatformCalls { title, last_error: String::new() }, sim, x, y, width, height, style)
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
    fn window_resize_and_destruction() {
        static FAKE: std::sync::LazyLock<Fake> = std::sync::LazyLock::new(Fake::default);
        let owner = 0x7000;
        let mut w = GameWindow::new(&*FAKE, owner, window(0x400), 640, 480, true);
        assert_eq!(window_client_size(0), None);
        assert_eq!(window_client_size(owner), Some((640, 480)));
        assert_eq!((w.width(), w.height(), w.size(true)), (640, 480, 480));
        assert_eq!(w.os_window(), window(0x400));
        w.resize(800, 600);
        assert_eq!(std::thread::spawn(move || window_client_size(owner)).join().unwrap(), Some((800, 600)));
        assert_eq!(w.width(), 800);
        assert_eq!(FAKE.take(), ["size 0x400 800 600"]);
        drop(w);
        assert_eq!(window_client_size(owner), None);
        assert_eq!(FAKE.take(), ["destroy 0x400"]);
        let v = GameWindow::new(&*FAKE, owner, window(0x500), 1, 1, false);
        assert_eq!(window_client_size(owner), Some((1, 1)));
        drop(v);
        assert_eq!(window_client_size(owner), None);
        assert!(FAKE.take().is_empty());
    }

    #[test]
    fn create_window_style_mapping() {
        let plain = |options| WindowParams { create_at: false, x: 0, y: 0, width: 800, height: 600, options };
        let probe = WindowOptions { hidden: true, borderless: true, ..Default::default() };
        assert_eq!(window_params(true, 0, 800, 600, 1920, 1080, 0.0, 0.0), plain(probe));
        assert_eq!(
            window_params(false, 1, 800, 600, 1920, 1080, 0.0, 0.0),
            plain(WindowOptions { resizable: true, ..Default::default() })
        );
        assert_eq!(window_params(false, 2, 800, 600, 1920, 1080, 0.0, 0.0), plain(probe));
        assert_eq!(
            window_params(false, 0, 1920, 1080, 1920, 1080, 0.0, 0.0),
            WindowParams {
                create_at: false,
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                options: WindowOptions { fullscreen: true, ..Default::default() }
            }
        );
        assert_eq!(
            window_params(false, 0, 800, 600, 1920, 1080, 3.4, 4.6),
            WindowParams {
                create_at: true,
                x: 3,
                y: 5,
                width: 800,
                height: 600,
                options: WindowOptions { borderless: true, topmost: true, ..Default::default() }
            }
        );
        // the display's size is the window's in the full screen branch (a larger one is clipped by the platform)
        assert_eq!(window_params(false, 0, 2000, 2000, 1920, 1080, 0.0, 0.0).width, 1920);
    }

    /// `CreateAWindow`'s calls, logged.
    #[derive(Default)]
    struct WindowLog {
        log: Vec<String>,
        refuse: bool,
    }

    impl WindowCalls for WindowLog {
        fn display_size(&mut self) -> (i32, i32) {
            self.log.push("display".into());
            (800, 600)
        }
        fn create(&mut self, p: &WindowParams) -> Option<PlatformWindow> {
            self.log.push(format!("create at={} {}x{} {:?}", p.create_at, p.width, p.height, p.options));
            if self.refuse {
                None
            } else {
                PlatformWindow::from_raw(7)
            }
        }
        fn failed(&mut self) {
            self.log.push("failed".into());
        }
        fn shown(&mut self) {
            self.log.push("shown".into());
        }
        type Window = u32;
        fn new_window(&mut self, window: PlatformWindow, width: u32, height: u32, style: u32) -> u32 {
            self.log.push(format!("new {} {width}x{height} {style}", window.to_raw()));
            9
        }
    }

    #[test]
    fn a_window_is_created_then_shown_and_wrapped() {
        let mut calls = WindowLog::default();
        assert_eq!(create_window(&mut calls, false, 10.0, 20.0, 640, 480, 0), Some(9));
        assert_eq!(calls.log, ["display", "create at=true 640x480 WindowOptions { resizable: false, fullscreen: false, hidden: false, borderless: true, topmost: true }", "shown", "new 7 640x480 0"]);
        // the probe window (style 2) and a refused one
        let mut calls = WindowLog { refuse: true, ..Default::default() };
        assert_eq!(create_window(&mut calls, false, 0.0, 0.0, 16, 16, 2), None);
        assert_eq!(calls.log, ["display", "create at=false 16x16 WindowOptions { resizable: false, fullscreen: false, hidden: true, borderless: true, topmost: false }", "failed"]);
    }
}
