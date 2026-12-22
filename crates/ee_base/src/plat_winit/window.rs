//! One game window. The event loop owns the OS window. The render thread reads
//! its client extent without waiting on the UI pump, and borrows the window
//! and its native handles ([`SurfaceWindow`]) for its swap chain.

use std::fmt;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalSize};
use winit::window::Fullscreen;
use winit::window::{Icon, Window, WindowAttributes, WindowLevel};

use super::{on_main, services};
use crate::plat_ui::window::{NativeKind, NativeWindow};

/// Why a window operation failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowError(String);

impl WindowError {
    pub(super) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    pub(super) fn no_event_loop() -> Self {
        Self::new("the window event loop is unavailable")
    }
}

impl fmt::Display for WindowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WindowError {}

/// How a new window looks and behaves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowOptions {
    pub resizable: bool,
    pub fullscreen: bool,
    pub hidden: bool,
    pub borderless: bool,
    pub topmost: bool,
}

/// The identity of the one game window. The handle owns no OS resources: the
/// event loop drops the window, and a handle from an earlier window is stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GameWindow(NonZeroUsize);

struct Snapshot {
    id: NonZeroUsize,
    size: PhysicalSize<u32>,
    /// The client area's logical position on the desktop, as the event thread last read it.
    position: (i32, i32),
    /// The window's handles, read on the event thread (none in the simulation).
    native: Option<NativeWindow>,
    /// The OS window (none in the simulation); weak, so the snapshot never keeps it open.
    window: Weak<Window>,
    fullscreen: bool,
    fixed: bool,
    restore_x11_topmost: bool,
    deferred_visible: bool,
}

static WINDOW: Mutex<Option<Snapshot>> = Mutex::new(None);
static NEXT_ID: AtomicUsize = AtomicUsize::new(1);
static HAS_DEFERRED_VISIBLE: AtomicBool = AtomicBool::new(false);

fn snapshot() -> std::sync::MutexGuard<'static, Option<Snapshot>> {
    WINDOW.lock().unwrap_or_else(|e| e.into_inner())
}

fn next_id() -> NonZeroUsize {
    NonZeroUsize::new(NEXT_ID.fetch_add(1, Ordering::Relaxed)).unwrap_or(NonZeroUsize::MIN)
}

pub(super) fn reset() {
    HAS_DEFERRED_VISIBLE.store(false, Ordering::Release);
    *snapshot() = None;
}

fn take_deferred_visible(id: NonZeroUsize) -> bool {
    if !HAS_DEFERRED_VISIBLE.load(Ordering::Acquire) {
        return false;
    }
    let mut current = snapshot();
    let reveal =
        current.as_mut().filter(|info| info.id == id).is_some_and(|info| std::mem::take(&mut info.deferred_visible));
    if reveal {
        HAS_DEFERRED_VISIBLE.store(false, Ordering::Release);
    }
    reveal
}

/// Publishes where the client area is. The event thread calls it when the window moves, resizes or changes its scale,
/// so that a frame reads the position without waiting for that thread ([`GameWindow::position`]).
pub(super) fn moved(window: &Window) {
    let position = read_position(window);
    if let Some(info) = snapshot().as_mut() {
        info.position = position;
    }
}

/// The client area's logical position on the desktop, or the origin when the platform does not tell.
fn read_position(window: &Window) -> (i32, i32) {
    let position = window.inner_position().map(|p| p.to_logical::<i32>(window.scale_factor())).unwrap_or_default();
    (position.x, position.y)
}

pub(super) fn resized(size: PhysicalSize<u32>) {
    if let Some(info) = snapshot().as_mut() {
        info.size = size;
    }
}

fn simulated() -> bool {
    crate::plat_core::sim::sim_display_size().is_some()
}

#[cfg(not(windows))]
include!(concat!(env!("OUT_DIR"), "/game_icon.rs"));

#[cfg(not(windows))]
fn game_icon() -> Option<Icon> {
    let size = u32::try_from(GAME_ICON_SIZE).ok()?;
    let mut pixels = GAME_ICON_BGRA.to_vec();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Icon::from_rgba(pixels, size, size).ok()
}

/// The Dock icon of a game started without its app bundle (a bare `ee-aoc` shows the generic executable icon; winit
/// has no window icon on macOS): the game icon enlarged nearest-neighbour, as the bundle's AppIcon.icns
/// (tools/xbuild.py). Main thread only.
#[cfg(target_os = "macos")]
fn set_dock_icon() {
    use objc2::AllocAnyThread;
    use objc2_app_kit::{NSApplication, NSImage};
    let Some(mtm) = objc2::MainThreadMarker::new() else { return };
    let Some(png) = game_icon_png(512) else { return };
    let data = objc2_foundation::NSData::with_bytes(&png);
    let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) else { return };
    // SAFETY: on the main thread (the marker), with a live image.
    unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
}

/// The game icon as an `n` x `n` RGBA PNG, enlarged nearest-neighbour.
#[cfg(target_os = "macos")]
fn game_icon_png(n: u32) -> Option<Vec<u8>> {
    let size = u32::try_from(GAME_ICON_SIZE).ok()?;
    let mut rgba = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let at = (((y * size / n) * size + x * size / n) * 4) as usize;
            let [b, g, r, a] = *GAME_ICON_BGRA.get(at..at + 4)?.as_array::<4>()?;
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, n, n);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&rgba).ok()?;
    Some(out)
}

#[cfg(windows)]
fn game_icon() -> Option<Icon> {
    use winit::platform::windows::IconExtWindows;
    let id = u16::try_from(services::icon_resource()).ok()?;
    Icon::from_resource(id, None).ok()
}

fn attributes(
    title: String,
    position: Option<LogicalPosition<i32>>,
    size: LogicalSize<i32>,
    options: WindowOptions,
) -> WindowAttributes {
    let icon = game_icon();
    #[cfg(windows)]
    let taskbar = icon.clone();
    let mut attrs = Window::default_attributes()
        .with_title(if title.is_empty() { services::app_name() } else { title })
        .with_inner_size(size)
        .with_decorations(!options.borderless)
        .with_resizable(options.resizable)
        .with_visible(!options.hidden)
        .with_window_icon(icon);
    #[cfg(windows)]
    {
        use winit::platform::windows::WindowAttributesExtWindows;
        attrs = attrs.with_taskbar_icon(taskbar).with_class_name(services::app_name());
    }
    if let Some(position) = position {
        attrs = attrs.with_position(position);
    }
    if options.topmost {
        attrs = attrs.with_window_level(WindowLevel::AlwaysOnTop);
    }
    if options.fullscreen {
        attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
    }
    attrs
}

fn with_window<R: Send + 'static>(f: impl FnOnce(&Window) -> R + Send + 'static) -> Option<R> {
    if simulated() {
        return None;
    }
    on_main(move |_, state| state.window.as_deref().map(f)).flatten()
}

fn display_size(primary: bool, logical: bool) -> Option<(i32, i32)> {
    if let Some(size) = crate::plat_core::sim::sim_display_size() {
        return Some(size);
    }
    on_main(move |el, state| {
        let monitor = if primary { None } else { state.window.as_ref().and_then(|window| window.current_monitor()) }
            .or_else(|| el.primary_monitor())
            .or_else(|| el.available_monitors().next())?;
        let size = monitor.size();
        if logical {
            let size = size.to_logical::<i32>(monitor.scale_factor());
            Some((size.width, size.height))
        } else {
            Some((size.width as i32, size.height as i32))
        }
    })
    .flatten()
}

/// The primary display's size in pixels.
pub fn primary_display_size() -> Option<(i32, i32)> {
    display_size(true, false)
}

/// The primary display's size in logical units.
pub fn primary_display_logical_size() -> Option<(i32, i32)> {
    display_size(true, true)
}

impl GameWindow {
    /// Opens the game window with a logical client size, at `position` or where the desktop places it.
    pub fn create(
        title: &str,
        position: Option<(i32, i32)>,
        (width, height): (i32, i32),
        options: WindowOptions,
    ) -> Result<Self, WindowError> {
        if width <= 0 || height <= 0 {
            return Err(WindowError::new("window dimensions must be positive"));
        }
        let title = title.to_owned();
        let position = position.map(|(x, y)| LogicalPosition::new(x, y));
        let size = LogicalSize::new(width, height);
        let id = next_id();
        if simulated() {
            // EE-SIM opens a hidden client for layout. It has no desktop, event loop
            // or graphics surface, and its display scale is always one.
            *snapshot() = Some(Snapshot {
                id,
                size: size.to_physical(1.0),
                position: (0, 0),
                native: None,
                window: Weak::new(),
                fullscreen: options.fullscreen,
                fixed: false,
                restore_x11_topmost: false,
                deferred_visible: false,
            });
            return Ok(Self(id));
        }
        on_main(move |el, state| {
            if state.window.is_some() {
                return Err(WindowError::new("the game window already exists"));
            }
            #[cfg_attr(not(windows), allow(unused_mut))]
            let mut attrs = attributes(title, position, size, options);
            #[cfg(windows)]
            let deferred_visible = !options.hidden;
            #[cfg(not(windows))]
            let deferred_visible = false;
            #[cfg(windows)]
            {
                // winit 0.30 calls ShowWindow(SW_SHOW) inside WM_CREATE while the window still has
                // CW_USEDEFAULT bounds, before request_inner_size and set_fullscreen run. Keep it
                // hidden until the first black frame is presented (reveal_if_deferred / raise) so
                // no white rectangle flashes and the startup splash logo remains visible.
                attrs.visible = false;
            }
            let window = el.create_window(attrs).map_err(|error| WindowError::new(error.to_string()))?;
            let window = Arc::new(window);
            #[cfg(target_os = "macos")]
            if !options.hidden {
                set_dock_icon();
            }
            #[cfg(windows)]
            super::native::attach(&window);
            let native = read_native(&window);
            HAS_DEFERRED_VISIBLE.store(deferred_visible, Ordering::Release);
            *snapshot() = Some(Snapshot {
                id,
                size: window.inner_size(),
                position: read_position(&window),
                native,
                window: Arc::downgrade(&window),
                fullscreen: options.fullscreen,
                fixed: false,
                restore_x11_topmost: options.topmost && native.is_some_and(|handle| handle.kind() == NativeKind::X11),
                deferred_visible,
            });
            state.window = Some(window);
            Ok(Self(id))
        })
        .unwrap_or_else(|| Err(WindowError::no_event_loop()))
    }

    /// The open game window, if any.
    pub fn current() -> Option<Self> {
        snapshot().as_ref().map(|info| Self(info.id))
    }

    /// The handle as an opaque nonzero integer, for records that store it.
    pub fn to_raw(self) -> usize {
        self.0.get()
    }

    /// The handle [`to_raw`](Self::to_raw) gave, or `None` for zero.
    pub fn from_raw(raw: usize) -> Option<Self> {
        NonZeroUsize::new(raw).map(Self)
    }

    fn is_current(self) -> bool {
        snapshot().as_ref().is_some_and(|info| info.id == self.0)
    }

    /// Closes the window. Release any graphics surface first. A stale handle is ignored.
    pub fn destroy(self) {
        if !self.is_current() {
            return;
        }
        if simulated() {
            reset();
            return;
        }
        on_main(|_, state| {
            reset();
            state.window = None;
        });
    }

    pub fn show(self, visible: bool) {
        let _ = take_deferred_visible(self.0);
        with_window(move |window| {
            window.set_visible(visible);
            // X11 window managers may forget the above hint on unmap. An initially
            // hidden window also needs the hint after its first map.
            if visible && snapshot().as_ref().is_some_and(|info| info.restore_x11_topmost) {
                window.set_window_level(WindowLevel::AlwaysOnTop);
            }
        });
    }

    /// Shows the window once its first frame has been presented, if initial visibility was deferred.
    pub fn reveal_if_deferred(self) {
        if take_deferred_visible(self.0) {
            with_window(|window| window.set_visible(true));
        }
    }

    /// Enters or leaves borderless fullscreen. False when the window refused.
    pub fn set_fullscreen(self, enabled: bool) -> bool {
        if simulated() {
            if let Some(info) = snapshot().as_mut() {
                info.fullscreen = enabled;
                return true;
            }
            return false;
        }
        with_window(move |window| {
            // A desktop-sized window without changing the display mode. On macOS this is the
            // native full screen in a Space of its own (swipeable); the transition is animated
            // and its size arrives later as resize events.
            window.set_fullscreen(enabled.then_some(Fullscreen::Borderless(None)));
            if let Some(info) = snapshot().as_mut() {
                info.fullscreen = enabled;
            }
            true
        })
        .unwrap_or(false)
    }

    /// While fixed, mode changes resize only the render resolution, never the window.
    pub fn set_fixed_size(self, fixed: bool) {
        if let Some(info) = snapshot().as_mut() {
            info.fixed = fixed;
        }
    }

    /// Requests a logical client size.
    pub fn set_size(self, width: i32, height: i32) {
        if width <= 0 || height <= 0 {
            return;
        }
        // Mode changes affect only the render resolution while the user owns
        // the window size or a fullscreen transition is still in flight.
        let size = LogicalSize::new(width, height);
        {
            let mut current = snapshot();
            let Some(info) = current.as_mut() else { return };
            if info.fixed || info.fullscreen {
                return;
            }
            if simulated() {
                info.size = size.to_physical(1.0);
                return;
            }
        }
        with_window(move |window| {
            if window.fullscreen().is_some() {
                return;
            }
            if let Some(size) = window.request_inner_size(size) {
                resized(size);
            }
        });
    }

    /// The client area's logical position on the desktop as last published, or the origin when unknown. It never waits
    /// for the event thread: every frame reads it while the renderer is held.
    pub fn position(self) -> (i32, i32) {
        snapshot().as_ref().filter(|info| info.id == self.0).map(|info| info.position).unwrap_or_default()
    }

    pub fn minimize(self) {
        with_window(|window| window.set_minimized(true));
    }

    /// Restores and focuses the window, revealing it first if initial visibility was deferred.
    pub fn raise(self) {
        let reveal = take_deferred_visible(self.0);
        with_window(move |window| {
            if reveal {
                window.set_visible(true);
            }
            window.set_minimized(false);
            window.focus_window();
        });
    }

    /// The client area in physical pixels (0 x 0 for a stale handle).
    pub fn client_size(self) -> (i32, i32) {
        let size = snapshot().as_ref().filter(|info| info.id == self.0).map(|info| info.size).unwrap_or_default();
        (size.width as i32, size.height as i32)
    }

    /// The size in pixels of the display that shows the window.
    pub fn display_size(self) -> Option<(i32, i32)> {
        display_size(false, false)
    }

    /// The size in logical units of the display that shows the window.
    pub fn display_logical_size(self) -> Option<(i32, i32)> {
        display_size(false, true)
    }

    /// The window for a graphics surface (None for a stale handle or the simulation's window). The surface keeps
    /// the OS window open while it holds it: drop it before [`destroy`](Self::destroy) for the window to close then.
    pub fn surface_window(self) -> Option<SurfaceWindow> {
        let snapshot = snapshot();
        let info = snapshot.as_ref().filter(|info| info.id == self.0)?;
        Some(SurfaceWindow { native: info.native?, window: info.window.upgrade()? })
    }
}

/// The game window as a graphics surface's target: its native handles (read on the event thread: Win32 and AppKit
/// give them out there only), valid while this value lives, for it holds the window open.
#[derive(Clone)]
pub struct SurfaceWindow {
    native: NativeWindow,
    window: Arc<Window>,
}

impl SurfaceWindow {
    /// Transfer the strong window reference to a graphics API that owns its surface target.
    pub fn into_window(self) -> Arc<Window> {
        self.window
    }

    /// The window's handles; they stay valid while this value lives.
    pub fn native(&self) -> NativeWindow {
        self.native
    }
}

/// The handles of a live window, read on the event thread (Win32 and AppKit allow access there only).
fn read_native(window: &Window) -> Option<NativeWindow> {
    let display = window.display_handle().ok()?.as_raw();
    let handle = window.window_handle().ok()?.as_raw();
    NativeWindow::from_raw(display, handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_modes_preserve_logical_bounds_visibility_and_window_level() {
        let size = LogicalSize::new(1024, 768);
        let origin = LogicalPosition::new(-1024, 40);
        let popup = attributes(
            "Game".into(),
            Some(origin),
            size,
            WindowOptions { borderless: true, topmost: true, hidden: true, ..Default::default() },
        );
        assert_eq!(popup.title, "Game");
        assert_eq!(popup.position, Some(origin.into()));
        assert_eq!(popup.inner_size, Some(size.into()));
        assert_eq!(popup.window_level, WindowLevel::AlwaysOnTop);
        assert!(!popup.decorations && !popup.visible && !popup.resizable);
        assert!(popup.fullscreen.is_none());

        let desktop = attributes("Game".into(), None, size, WindowOptions { resizable: true, ..Default::default() });
        assert!(desktop.position.is_none());
        assert!(desktop.visible && desktop.decorations && desktop.resizable);
        assert_eq!(desktop.window_level, WindowLevel::Normal);
        #[cfg(not(target_os = "macos"))]
        assert!(matches!(
            attributes("Game".into(), None, size, WindowOptions { fullscreen: true, ..Default::default() }).fullscreen,
            Some(Fullscreen::Borderless(None))
        ));
    }

    #[test]
    fn headless_client_tracks_size_without_a_display_or_event_loop() {
        use crate::plat_core::sim::{SIM_DISPLAY_SIZE, SIM_MODE};

        let _guard = crate::plat_core::test_globals();
        SIM_MODE.set(1);
        let window =
            GameWindow::create("", None, (800, 600), WindowOptions { hidden: true, ..Default::default() }).unwrap();
        assert_eq!(GameWindow::current(), Some(window));
        assert_eq!(GameWindow::from_raw(window.to_raw()), Some(window));
        assert_eq!(primary_display_size(), Some(SIM_DISPLAY_SIZE));
        assert_eq!(window.display_logical_size(), Some(SIM_DISPLAY_SIZE));
        window.set_fixed_size(true);
        window.set_size(320, 200);
        assert_eq!(window.client_size(), (800, 600));
        window.set_fixed_size(false);
        assert!(window.set_fullscreen(true));
        window.set_size(640, 480);
        assert_eq!(window.client_size(), (800, 600));
        window.set_fullscreen(false);
        window.set_size(1024, 768);
        assert_eq!(window.client_size(), (1024, 768));
        // A frame reads the published position: no event loop runs here to answer for it.
        assert_eq!(window.position(), (0, 0));
        snapshot().as_mut().unwrap().position = (12, -4);
        assert_eq!(window.position(), (12, -4));
        assert!(GameWindow::create("", None, (0, 600), WindowOptions::default()).is_err());
        window.destroy();
        assert!(GameWindow::current().is_none());

        // A stale handle cannot close a later window.
        let next = GameWindow::create("", None, (640, 480), WindowOptions::default()).unwrap();
        assert_ne!(next, window);
        snapshot().as_mut().unwrap().position = (7, 9);
        assert_eq!((window.position(), next.position()), ((0, 0), (7, 9)));
        window.destroy();
        assert_eq!(GameWindow::current(), Some(next));
        // ... nor answer for it.
        assert_eq!((window.client_size(), next.client_size()), ((0, 0), (640, 480)));
        assert!(window.surface_window().is_none());
        next.destroy();
        assert!(GameWindow::current().is_none());
        SIM_MODE.set(0);
    }

    #[test]
    fn deferred_visibility_reveals_once_and_ignores_stale_handles() {
        use crate::plat_core::sim::SIM_MODE;

        let _guard = crate::plat_core::test_globals();
        SIM_MODE.set(1);
        let first = GameWindow::create("", None, (640, 480), WindowOptions::default()).unwrap();
        let stale = first;
        if let Some(info) = snapshot().as_mut() {
            info.deferred_visible = true;
            HAS_DEFERRED_VISIBLE.store(true, Ordering::Release);
        }
        assert!(take_deferred_visible(first.0));
        assert!(!take_deferred_visible(first.0));

        // Reset clears deferred visibility for a later handle.
        if let Some(info) = snapshot().as_mut() {
            info.deferred_visible = true;
            HAS_DEFERRED_VISIBLE.store(true, Ordering::Release);
        }
        first.destroy();
        assert!(!HAS_DEFERRED_VISIBLE.load(Ordering::Acquire));

        let second = GameWindow::create("", None, (640, 480), WindowOptions::default()).unwrap();
        if let Some(info) = snapshot().as_mut() {
            info.deferred_visible = true;
            HAS_DEFERRED_VISIBLE.store(true, Ordering::Release);
        }
        assert!(!take_deferred_visible(stale.0));
        assert!(take_deferred_visible(second.0));
        second.destroy();
        SIM_MODE.set(0);
    }
}
