//! The game window: the platform's window made for the display's style, its client size, and the size the
//! other threads read.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::OnceLock;

use ee_base::plat_winit::{GameWindow as PlatformWindow, WindowOptions};

use crate::renderer::vertex_color::round_to_int;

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

/// The game's window, for every thread. It is opened once, by the start-up, and closed when the game ends. The size is
/// published beside it: nobody who reads it waits for a call on the platform's window.
#[derive(Default)]
pub struct GameWindow {
    opened: OnceLock<Opened>,
    /// The client size in game pixels, width and height published together.
    size: AtomicU64,
    closed: AtomicBool,
}

struct Opened {
    platform: &'static dyn WindowPlatform,
    window: PlatformWindow,
}

impl GameWindow {
    /// Log a refused window and leave the game unopened.
    #[cfg(not(test))]
    pub fn open(&self, title: &str, size: (u32, u32), style: WindowStyle) -> bool {
        let sim = ee_base::plat_core::sim::SIM_MODE.get();
        let calls = &mut PlatformCalls { title, last_error: String::new(), game: self };
        create_window(calls, sim, size, style).is_some()
    }

    fn opened(&self, platform: &'static dyn WindowPlatform, window: PlatformWindow, width: u32, height: u32) {
        self.publish_size(width, height);
        assert!(self.opened.set(Opened { platform, window }).is_ok(), "the game window is opened once");
    }

    fn live(&self) -> Option<&Opened> {
        self.opened.get().filter(|_| !self.closed.load(Ordering::Acquire))
    }

    fn publish_size(&self, width: u32, height: u32) {
        self.size.store(u64::from(width) << 32 | u64::from(height), Ordering::Release);
    }

    /// The platform's window (None before the window is opened and after it is closed).
    pub fn platform_window(&self) -> Option<PlatformWindow> {
        self.live().map(|opened| opened.window)
    }

    /// The client size in game pixels.
    pub fn client_size(&self) -> Option<(u32, u32)> {
        self.live()?;
        let size = self.size.load(Ordering::Acquire);
        Some(((size >> 32) as u32, size as u32))
    }

    /// The platform window's client area, then the published size.
    pub fn resize(&self, width: u32, height: u32) {
        let opened = self.live().expect("the game window");
        opened.platform.set_size(opened.window, width as i32, height as i32);
        self.publish_size(width, height);
    }

    pub fn close(&self) {
        if let Some(opened) = self.opened.get().filter(|_| !self.closed.swap(true, Ordering::AcqRel)) {
            opened.platform.destroy(opened.window);
        }
    }
}

/// Only a borderless window can have a specified origin. A request
/// covering both display dimensions takes the whole screen instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowStyle {
    Borderless { origin: (f32, f32) },
    Windowed,
    Hidden,
}

/// The platform receives the chosen size. The game keeps the requested client size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowParams {
    pub position: Option<(i32, i32)>,
    pub size: (i32, i32),
    pub options: WindowOptions,
}

/// A simulation always gets a hidden window, regardless of the player's settings.
pub fn window_params(sim: bool, style: WindowStyle, size: (u32, u32), display: (i32, i32)) -> WindowParams {
    let size = (size.0 as i32, size.1 as i32);
    let style = if sim { WindowStyle::Hidden } else { style };
    match style {
        WindowStyle::Hidden => WindowParams {
            position: None,
            size,
            options: WindowOptions { hidden: true, borderless: true, ..Default::default() },
        },
        WindowStyle::Windowed => {
            WindowParams { position: None, size, options: WindowOptions { resizable: true, ..Default::default() } }
        }
        WindowStyle::Borderless { .. } if size.0 >= display.0 && size.1 >= display.1 => WindowParams {
            position: None,
            size: display,
            options: WindowOptions { fullscreen: true, ..Default::default() },
        },
        WindowStyle::Borderless { origin: (x, y) } => WindowParams {
            position: Some((round_to_int(x), round_to_int(y))),
            size,
            options: WindowOptions { borderless: true, topmost: true, ..Default::default() },
        },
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
    /// Publish the original client size when the platform window is ready.
    fn new_window(&mut self, window: PlatformWindow, size: (u32, u32)) -> Self::Window;
}

/// Create, show and record the window in that order. Report the native error on failure.
pub fn create_window<C: WindowCalls>(c: &mut C, sim: bool, size: (u32, u32), style: WindowStyle) -> Option<C::Window> {
    let params = window_params(sim, style, size, c.display_size());
    let Some(window) = c.create(&params) else {
        c.failed();
        return None;
    };
    c.shown();
    Some(c.new_window(window, size))
}

/// The platform's calls.
#[cfg(not(test))]
struct PlatformCalls<'a> {
    title: &'a str,
    last_error: String,
    game: &'a GameWindow,
}

#[cfg(not(test))]
impl WindowCalls for PlatformCalls<'_> {
    type Window = ();
    fn display_size(&mut self) -> (i32, i32) {
        ee_base::plat_winit::primary_display_logical_size().unwrap_or_default()
    }
    fn create(&mut self, p: &WindowParams) -> Option<PlatformWindow> {
        PlatformWindow::create(self.title, p.position, p.size, p.options)
            .inspect_err(|error| self.last_error = error.to_string())
            .ok()
    }
    fn failed(&mut self) {
        ee_base::error::debug_out(format!("CreateAWindow: {}\n", self.last_error).as_bytes());
    }
    fn shown(&mut self) {
        ee_base::plat_winit::show_cursor(false);
        ee_base::ts::dispatch_window_events();
    }
    fn new_window(&mut self, window: PlatformWindow, (width, height): (u32, u32)) {
        self.game.opened(&Platform, window, width, height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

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
        let w = GameWindow::default();
        assert_eq!((w.platform_window(), w.client_size()), (None, None));
        w.close();
        assert!(FAKE.take().is_empty());
        let w = GameWindow::default();
        w.opened(&*FAKE, window(0x400), 640, 480);
        assert_eq!((w.platform_window(), w.client_size()), (Some(window(0x400)), Some((640, 480))));
        w.resize(800, 600);
        assert_eq!(FAKE.take(), ["size 0x400 800 600"]);
        assert_eq!(w.client_size(), Some((800, 600)));
        w.close();
        w.close();
        assert_eq!(FAKE.take(), ["destroy 0x400"]);
        assert_eq!((w.platform_window(), w.client_size()), (None, None));
    }

    /// The size is read while another thread's call on the platform's window runs.
    #[test]
    fn a_reader_does_not_wait_for_a_call_on_the_window() {
        struct Slow(Mutex<Option<std::sync::mpsc::Receiver<()>>>, std::sync::Barrier);
        impl WindowPlatform for Slow {
            fn set_size(&self, _: PlatformWindow, _: i32, _: i32) {
                self.1.wait();
                self.0.lock().unwrap().take().unwrap().recv().unwrap();
            }
            fn destroy(&self, _: PlatformWindow) {}
        }
        let (go_on, wait) = std::sync::mpsc::channel();
        let slow: &'static Slow = Box::leak(Box::new(Slow(Mutex::new(Some(wait)), std::sync::Barrier::new(2))));
        let w = GameWindow::default();
        w.opened(slow, window(0x400), 640, 480);
        std::thread::scope(|threads| {
            let resizing = threads.spawn(|| w.resize(800, 600));
            slow.1.wait();
            assert_eq!(w.client_size(), Some((640, 480)));
            go_on.send(()).unwrap();
            resizing.join().unwrap();
        });
        assert_eq!(w.client_size(), Some((800, 600)));
    }

    #[test]
    fn create_window_style_mapping() {
        let size = (800, 600);
        let screen = (1920, 1080);
        let style = WindowStyle::Borderless { origin: (3.4, 4.6) };
        let plain = |options| WindowParams { position: None, size: (800, 600), options };
        let probe = plain(WindowOptions { hidden: true, borderless: true, ..Default::default() });
        for style in [style, WindowStyle::Windowed, WindowStyle::Hidden] {
            assert_eq!(window_params(true, style, size, screen), probe);
        }
        assert_eq!(window_params(false, WindowStyle::Hidden, size, screen), probe);
        assert_eq!(
            window_params(false, WindowStyle::Windowed, size, screen),
            plain(WindowOptions { resizable: true, ..Default::default() })
        );
        assert_eq!(
            window_params(false, style, (1920, 1080), screen),
            WindowParams {
                position: None,
                size: screen,
                options: WindowOptions { fullscreen: true, ..Default::default() }
            }
        );
        assert_eq!(
            window_params(false, style, size, screen),
            WindowParams {
                position: Some((3, 5)),
                size: (800, 600),
                options: WindowOptions { borderless: true, topmost: true, ..Default::default() }
            }
        );
        for requested in [(1920, 1079), (1919, 1080), (2000, 600)] {
            assert_eq!(window_params(false, style, requested, screen).position, Some((3, 5)));
        }
        assert_eq!(window_params(false, style, (2000, 2000), screen).size, screen);
    }

    #[test]
    fn fullscreen_publishes_the_requested_size_even_when_the_display_is_smaller() {
        let mut calls = WindowLog::default();
        let style = WindowStyle::Borderless { origin: (0.0, 0.0) };
        assert_eq!(create_window(&mut calls, false, (1920, 1080), style), Some(9));
        assert_eq!(calls.log, ["display", "create at=false 800x600 WindowOptions { resizable: false, fullscreen: true, hidden: false, borderless: false, topmost: false }", "shown", "new 7 1920x1080"]);
    }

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
            self.log.push(format!("create at={} {}x{} {:?}", p.position.is_some(), p.size.0, p.size.1, p.options));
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
        fn new_window(&mut self, window: PlatformWindow, (width, height): (u32, u32)) -> u32 {
            self.log.push(format!("new {} {width}x{height}", window.to_raw()));
            9
        }
    }

    #[test]
    fn a_window_is_created_then_shown_and_wrapped() {
        let mut calls = WindowLog::default();
        assert_eq!(
            create_window(&mut calls, false, (640, 480), WindowStyle::Borderless { origin: (10.0, 20.0) }),
            Some(9)
        );
        assert_eq!(calls.log, ["display", "create at=true 640x480 WindowOptions { resizable: false, fullscreen: false, hidden: false, borderless: true, topmost: true }", "shown", "new 7 640x480"]);
        // a refused hidden window
        let mut calls = WindowLog { refuse: true, ..Default::default() };
        assert_eq!(create_window(&mut calls, false, (16, 16), WindowStyle::Hidden), None);
        assert_eq!(calls.log, ["display", "create at=false 16x16 WindowOptions { resizable: false, fullscreen: false, hidden: true, borderless: true, topmost: false }", "failed"]);
    }
}
