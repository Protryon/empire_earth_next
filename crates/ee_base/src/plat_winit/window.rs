//! One game window. Only the event loop owns the OS window. The render thread
//! reads its client extent and native handles without waiting on the UI pump.

use std::fmt;
use std::num::NonZeroUsize;
use std::ptr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalSize};
#[cfg(target_os = "macos")]
use winit::platform::macos::WindowExtMacOS;
#[cfg(not(target_os = "macos"))]
use winit::window::Fullscreen;
use winit::window::{Icon, Window, WindowAttributes, WindowLevel};

use super::{on_main, services};
use crate::plat_ui::window::*;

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

impl WindowOptions {
    /// The options from the game's `PLAT_WINDOW_*` style bits. Unknown bits are ignored.
    pub fn from_flags(flags: u32) -> Self {
        Self {
            resizable: flags & PLAT_WINDOW_RESIZABLE != 0,
            fullscreen: flags & PLAT_WINDOW_FULLSCREEN != 0,
            hidden: flags & PLAT_WINDOW_HIDDEN != 0,
            borderless: flags & PLAT_WINDOW_BORDERLESS != 0,
            topmost: flags & PLAT_WINDOW_TOPMOST != 0,
        }
    }
}

/// The identity of the one game window. The handle owns no OS resources: the
/// event loop drops the window, and a handle from an earlier window is stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GameWindow(NonZeroUsize);

struct Snapshot {
    id: NonZeroUsize,
    size: PhysicalSize<u32>,
    native: Option<Native>,
    fullscreen: bool,
    fixed: bool,
    restore_x11_topmost: bool,
}

static WINDOW: Mutex<Option<Snapshot>> = Mutex::new(None);
static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

fn snapshot() -> std::sync::MutexGuard<'static, Option<Snapshot>> {
    WINDOW.lock().unwrap_or_else(|e| e.into_inner())
}

fn next_id() -> NonZeroUsize {
    NonZeroUsize::new(NEXT_ID.fetch_add(1, Ordering::Relaxed)).unwrap_or(NonZeroUsize::MIN)
}

pub(super) fn reset() {
    *snapshot() = None;
}

pub(super) fn resized(size: PhysicalSize<u32>) {
    if let Some(info) = snapshot().as_mut() {
        info.size = size;
    }
}

fn simulated() -> bool {
    crate::plat_core::sim::sim_display_size().is_some()
}

// Capture on the event thread, including Win32 and AppKit, which restrict access
// to the window's owning thread. These addresses are borrowed until window teardown.
#[derive(Clone, Copy)]
struct Native {
    kind: i32,
    display: usize,
    window: usize,
}

impl Native {
    fn read(window: &Window) -> Option<Self> {
        let display = window.display_handle().ok()?.as_raw();
        let handle = window.window_handle().ok()?.as_raw();
        Self::from_handles(display, handle)
    }

    fn from_handles(display: RawDisplayHandle, handle: RawWindowHandle) -> Option<Self> {
        let (kind, display, window) = match (display, handle) {
            (RawDisplayHandle::Windows(_), RawWindowHandle::Win32(w)) => {
                (PLAT_NATIVE_WIN32, w.hinstance.map_or(0, |value| value.get() as usize), w.hwnd.get() as usize)
            }
            (RawDisplayHandle::Xlib(d), RawWindowHandle::Xlib(w)) if w.window != 0 => {
                (PLAT_NATIVE_X11, d.display?.as_ptr().expose_provenance(), w.window as usize)
            }
            (RawDisplayHandle::Wayland(d), RawWindowHandle::Wayland(w)) => {
                (PLAT_NATIVE_WAYLAND, d.display.as_ptr().expose_provenance(), w.surface.as_ptr().expose_provenance())
            }
            (RawDisplayHandle::AppKit(_), RawWindowHandle::AppKit(w)) => {
                (PLAT_NATIVE_APPKIT, 0, w.ns_view.as_ptr().expose_provenance())
            }
            _ => return None,
        };
        Some(Self { kind, display, window })
    }

    fn export(self) -> PlatNativeWindow {
        PlatNativeWindow {
            kind: self.kind,
            display: ptr::with_exposed_provenance_mut(self.display),
            window: ptr::with_exposed_provenance_mut(self.window),
        }
    }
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
    #[cfg(not(target_os = "macos"))]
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
                native: None,
                fullscreen: options.fullscreen,
                fixed: false,
                restore_x11_topmost: false,
            });
            return Ok(Self(id));
        }
        on_main(move |el, state| {
            if state.window.is_some() {
                return Err(WindowError::new("the game window already exists"));
            }
            let window = el
                .create_window(attributes(title, position, size, options))
                .map_err(|error| WindowError::new(error.to_string()))?;
            let window = Arc::new(window);
            #[cfg(target_os = "macos")]
            if options.fullscreen {
                window.set_simple_fullscreen(true);
            }
            #[cfg(windows)]
            super::native::attach(&window);
            let native = Native::read(&window);
            *snapshot() = Some(Snapshot {
                id,
                size: window.inner_size(),
                native,
                fullscreen: options.fullscreen,
                fixed: false,
                restore_x11_topmost: options.topmost && native.is_some_and(|handle| handle.kind == PLAT_NATIVE_X11),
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
        with_window(move |window| {
            window.set_visible(visible);
            // X11 window managers may forget the above hint on unmap. An initially
            // hidden window also needs the hint after its first map.
            if visible && snapshot().as_ref().is_some_and(|info| info.restore_x11_topmost) {
                window.set_window_level(WindowLevel::AlwaysOnTop);
            }
        });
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
            // Use a desktop-sized window without changing the display mode. On macOS
            // simple fullscreen avoids switching Spaces while initializing the renderer.
            #[cfg(target_os = "macos")]
            if window.simple_fullscreen() != enabled && !window.set_simple_fullscreen(enabled) {
                return false;
            }
            #[cfg(not(target_os = "macos"))]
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

    /// The client area's logical position on the desktop, or the origin when unknown.
    pub fn position(self) -> (i32, i32) {
        let pos = with_window(|w| w.inner_position().ok().map(|p| p.to_logical::<i32>(w.scale_factor())))
            .flatten()
            .unwrap_or_default();
        (pos.x, pos.y)
    }

    pub fn minimize(self) {
        with_window(|window| window.set_minimized(true));
    }

    /// Restores and focuses the window.
    pub fn raise(self) {
        with_window(|window| {
            window.set_minimized(false);
            window.focus_window();
        });
    }

    /// The client area in physical pixels.
    pub fn client_size(self) -> (i32, i32) {
        let size = snapshot().as_ref().map(|info| info.size).unwrap_or_default();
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

    /// The renderer borrows these handles for the lifetime of the window.
    pub fn native(self) -> Option<PlatNativeWindow> {
        snapshot().as_ref().and_then(|info| info.native).map(Native::export)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use raw_window_handle::{
        AppKitDisplayHandle, AppKitWindowHandle, WaylandDisplayHandle, WaylandWindowHandle, Win32WindowHandle,
        WindowsDisplayHandle, XlibDisplayHandle, XlibWindowHandle,
    };
    use std::num::NonZeroIsize;
    use std::ptr::NonNull;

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
    fn style_bits_map_to_options() {
        let options = WindowOptions::from_flags(
            PLAT_WINDOW_RESIZABLE | PLAT_WINDOW_HIDDEN | PLAT_WINDOW_HIGH_DPI | PLAT_WINDOW_TOPMOST,
        );
        assert_eq!(
            options,
            WindowOptions { resizable: true, hidden: true, topmost: true, fullscreen: false, borderless: false }
        );
        assert_eq!(WindowOptions::from_flags(0), WindowOptions::default());
    }

    #[test]
    fn native_handles_keep_the_display_and_surface_distinct() {
        let (mut a, mut b) = (0u8, 0u8);
        let display = NonNull::from(&mut a).cast();
        let surface = NonNull::from(&mut b).cast();
        let export = |d, w| Native::from_handles(d, w).unwrap().export();
        let wayland = export(WaylandDisplayHandle::new(display).into(), WaylandWindowHandle::new(surface).into());
        assert_eq!(wayland.kind, PLAT_NATIVE_WAYLAND);
        assert_eq!(wayland.display, display.as_ptr());
        assert_eq!(wayland.window, surface.as_ptr());

        let x11 = export(XlibDisplayHandle::new(Some(display), 0).into(), XlibWindowHandle::new(42).into());
        assert_eq!(x11.kind, PLAT_NATIVE_X11);
        assert_eq!(x11.display, display.as_ptr());
        assert_eq!(x11.window.addr(), 42);
        assert!(
            Native::from_handles(XlibDisplayHandle::new(None, 0).into(), XlibWindowHandle::new(42).into()).is_none()
        );
        assert!(
            Native::from_handles(WaylandDisplayHandle::new(display).into(), XlibWindowHandle::new(42).into()).is_none()
        );

        let mut handle = Win32WindowHandle::new(NonZeroIsize::new(99).unwrap());
        handle.hinstance = NonZeroIsize::new(37);
        let win32 = export(WindowsDisplayHandle::new().into(), handle.into());
        assert_eq!((win32.kind, win32.display.addr(), win32.window.addr()), (PLAT_NATIVE_WIN32, 37, 99));

        let apple = export(AppKitDisplayHandle::new().into(), AppKitWindowHandle::new(surface).into());
        assert_eq!(apple.kind, PLAT_NATIVE_APPKIT);
        assert!(apple.display.is_null());
        assert_eq!(apple.window, surface.as_ptr());
    }

    #[test]
    fn headless_client_tracks_size_without_a_display_or_event_loop() {
        use crate::plat_core::sim::{gPlatSimMode, SIM_DISPLAY_SIZE};

        let _guard = crate::plat_core::test_globals();
        gPlatSimMode.set(1);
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
        assert!(GameWindow::create("", None, (0, 600), WindowOptions::default()).is_err());
        window.destroy();
        assert!(GameWindow::current().is_none());

        // A stale handle cannot close a later window.
        let next = GameWindow::create("", None, (640, 480), WindowOptions::default()).unwrap();
        assert_ne!(next, window);
        window.destroy();
        assert_eq!(GameWindow::current(), Some(next));
        next.destroy();
        assert!(GameWindow::current().is_none());
        gPlatSimMode.set(0);
    }
}
