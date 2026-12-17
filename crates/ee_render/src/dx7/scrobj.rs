//! `DX7Screen` whole (`Common/DX7Screen.cpp`, deleted): the display modes, the desktop rectangle, the name, the
//! DirectDraw device, the current mode and the flags, the statics `sScreens`, `sScreensCaptured` and
//! `sFirstCaptureWasAttachedToDesktop`, and every method of the class over [`crate::screen`]'s algorithms. The C++
//! class keeps its vtable (the game calls it through `GEScreen`), `CreateAWindow` (the platform window calls) and one
//! member, the object; every call on another object (the surfaces, the probe window) is a typed call on its
//! [`DxObjects`].
#![allow(clippy::missing_safety_doc, clippy::not_unsafe_ptr_arg_deref, clippy::unnecessary_cast)] // c_ulong differs per target

#[cfg(test)]
use std::sync::Mutex;

use crate::dx7::api::*;
#[cfg(not(test))]
use crate::dx7::screen::WindowParams;
use crate::dx7::screen::{self, CaptureState, ScreenHost, SurfaceHost, VideoMode};
use crate::dx7::surfobj::{DxObjects, GameObjects};

/// The screen.
pub struct EeDx7Screen<D: DxObjects = GameObjects> {
    objects: &'static D,
    /// The screen's `GEScreen` (`this`): the parent its surfaces record.
    owner: D::Screen,
    /// `mModes`.
    pub modes: Vec<VideoMode>,
    /// `mDesktopRectangle` (a `GERectangle`: bottom, left, right, top).
    pub desktop: [f32; 4],
    /// `mName`.
    pub name: String,
    /// `mDirectDraw`.
    display: GxDisplay,
    /// `mCurrentModeIndex`.
    pub current_mode: u32,
    pub attached_to_desktop: bool,
    pub full_screen: bool,
    pub shares_primary: bool,
    pub can_mag_filter: bool,
    pub can_min_filter: bool,
    pub device32: bool,
    pub texture32: bool,
}

/// `sScreens`: the screens (their owners) in creation order. Nothing in the game reads the list: only the tests and
/// the replays keep it ([`DxObjects::list_screen`]).
#[cfg(test)]
static SCREENS: Mutex<Vec<usize>> = Mutex::new(Vec::new());

/// A screen joins (`listed`) or leaves `sScreens` (the tests' and the replays' [`DxObjects::list_screen`]).
#[cfg(test)]
pub(crate) fn list_screen(owner: usize, listed: bool) {
    let mut screens = SCREENS.lock().unwrap();
    if listed {
        screens.push(owner);
    } else if let Some(i) = screens.iter().position(|s| *s == owner) {
        screens.remove(i);
    }
}
/// The fakes' display's capture count (the game's is the display's: [`Gx::capture_state`]).
#[cfg(test)]
static TEST_CAPTURE: Mutex<CaptureState> = Mutex::new(CaptureState { captured: 0, first_attached: false });

/// `sScreens[index]`'s owner number (0 past the list).
#[cfg(test)]
pub fn screen_at(index: usize) -> usize {
    SCREENS.lock().unwrap().get(index).copied().unwrap_or(0)
}

/// `sScreens.size()`.
#[cfg(test)]
pub fn screen_count() -> usize {
    SCREENS.lock().unwrap().len()
}

/// The fakes' capture count.
#[cfg(test)]
pub fn capture_state() -> CaptureState {
    *TEST_CAPTURE.lock().unwrap()
}

#[cfg(test)]
pub(crate) fn set_test_capture_state(state: CaptureState) {
    *TEST_CAPTURE.lock().unwrap() = state;
}

/// A fresh process's capture count (the tests).
#[cfg(test)]
pub(crate) fn reset_capture_state() {
    set_test_capture_state(CaptureState::default());
}

/// The surface calls of a screen's `CreateSurface`: they reach the objects only, never the screen's state.
struct Surfaces<D: DxObjects> {
    objects: &'static D,
    owner: D::Screen,
}

impl<D: DxObjects> SurfaceHost for Surfaces<D> {
    type Surface = D::Surface;
    fn new_surface(&mut self, gx_surface: Option<GxSurface>, desc: &SurfaceDescription) -> D::Surface {
        self.objects.surface_new(gx_surface, desc, self.owner)
    }
    fn push_attached(&mut self, parent: D::Surface, child: D::Surface) {
        // both are surfaces this screen just made and holds; neither is borrowed here
        self.objects.push_attached(parent, child);
    }
}

/// The constructor's probe over the screen being made.
struct Probe<'a, D: DxObjects> {
    screen: &'a mut EeDx7Screen<D>,
}

impl<D: DxObjects> SurfaceHost for Probe<'_, D> {
    type Surface = D::Surface;
    fn new_surface(&mut self, gx_surface: Option<GxSurface>, desc: &SurfaceDescription) -> D::Surface {
        self.screen.surfaces().new_surface(gx_surface, desc)
    }
    fn push_attached(&mut self, parent: D::Surface, child: D::Surface) {
        self.screen.surfaces().push_attached(parent, child);
    }
}

impl<D: DxObjects> ScreenHost for Probe<'_, D> {
    fn surface_gx(&mut self, surface: D::Surface) -> Option<GxSurface> {
        self.screen.objects.surface_gx(surface)
    }
    fn surface_dereference(&mut self, gx: &mut dyn Gx, surface: D::Surface) {
        self.screen.objects.surface_dereference(gx, surface);
    }
    fn set_filter_caps(&mut self, min_filter: bool, mag_filter: bool) {
        self.screen.can_min_filter = min_filter;
        self.screen.can_mag_filter = mag_filter;
    }
    fn push_mode(&mut self, mode: VideoMode) {
        self.screen.modes.push(mode);
    }
    fn set_current_mode(&mut self, index: u32) {
        self.screen.current_mode = index as u32;
    }
    type Probe = D::Probe;
    fn create_probe_window(&mut self) -> Option<D::Probe> {
        self.screen.objects.probe_window()
    }
    fn capture_window<G: Gx, O: Host>(&mut self, gx: &mut G, host: &mut O, window: &D::Probe) -> i32 {
        let os = self.screen.objects.probe_os(window);
        self.screen.capture_os(gx, host, os, false)
    }
    fn release_window<G: Gx, O: Host>(&mut self, gx: &mut G, host: &mut O, window: &D::Probe) -> i32 {
        let os = self.screen.objects.probe_os(window);
        self.screen.release_os(gx, host, os)
    }
    fn delete_window(&mut self, window: D::Probe) {
        self.screen.objects.probe_delete(window);
    }
    fn dispatch_window_events(&mut self) {
        self.screen.objects.dispatch_events();
    }
    fn mode_count(&mut self) -> u32 {
        self.screen.modes.len() as u32
    }
    fn mode(&mut self, index: u32) -> VideoMode {
        // the probe reads mode `count` when no 800 x 600 x 16 mode exists: past the vector in the original, zeros here
        self.screen.modes.get(index as usize).copied().unwrap_or_default()
    }
    fn set_32bit_support(&mut self, device: bool, texture: bool) {
        self.screen.device32 = device;
        self.screen.texture32 = texture;
    }
}

impl<D: DxObjects> EeDx7Screen<D> {
    /// The screen's display (`mDirectDraw`).
    pub fn display(&self) -> GxDisplay {
        self.display
    }

    fn surfaces(&self) -> Surfaces<D> {
        Surfaces { objects: self.objects, owner: self.owner }
    }

    /// `DX7Screen(NULL, inDirectDraw, inName, inAttachedToDesktop, inSharesPrimary)`'s fields and name; the device
    /// queries follow in [`Self::start`] (once the screen is in place). `owner` is the screen's handle among
    /// `objects`' (its surfaces' parent).
    pub fn create(
        objects: &'static D,
        owner: D::Screen,
        display: GxDisplay,
        name: &str,
        attached_to_desktop: bool,
        shares_primary: bool,
    ) -> Self {
        EeDx7Screen {
            objects,
            owner,
            modes: Vec::new(),
            desktop: [0.0; 4],
            name: name.to_owned(),
            display,
            current_mode: 0,
            attached_to_desktop,
            full_screen: false,
            shares_primary,
            can_mag_filter: false,
            can_min_filter: false,
            device32: false,
            texture32: false,
        }
    }

    /// The rest of the constructor: lists the display modes, finds the current one, probes 32-bit support (not on
    /// macOS: GX renders and samples 32-bit everywhere, and a probe window took the key window from the full screen
    /// game window), registers the screen.
    pub fn start<G: Gx, O: Host>(&mut self, gx: &mut G, host: &mut O) {
        let (dd, owner) = (self.display(), self.owner);
        let mut probe = Probe { screen: self };
        screen::initialize(gx, &mut probe, dd);
        if cfg!(target_os = "macos") {
            probe.set_32bit_support(true, true);
        } else {
            screen::test_32bit_support(gx, host, &mut probe, dd);
        }
        probe.screen.objects.list_screen(owner, true);
    }

    /// `~DX7Screen`: leaves the screen list and releases the device.
    pub fn destroy<G: Gx>(self, gx: &mut G) {
        self.objects.list_screen(self.owner, false);
        gx.release_display(self.display());
    }

    /// `Capture`: takes the screen for `window`, full-screen exclusive or windowed.
    pub fn capture<G: Gx, O: Host>(&mut self, gx: &mut G, host: &mut O, window: D::Window, exclusive: bool) -> i32 {
        let os = self.objects.window_os(window);
        self.capture_os(gx, host, os, exclusive)
    }

    /// `Capture` of a platform window.
    fn capture_os<G: Gx, O: Host>(&mut self, gx: &mut G, host: &mut O, os: Option<GameWindow>, exclusive: bool) -> i32 {
        let mut state = gx.capture_state();
        let (dd, attached) = (self.display(), self.attached_to_desktop);
        let result = screen::capture(gx, host, dd, os, exclusive, attached, &mut state, &mut self.full_screen);
        gx.set_capture_state(state);
        result
    }

    /// `Release`: back to the normal cooperative level; uncounts the capture.
    pub fn release<G: Gx, O: Host>(&mut self, gx: &mut G, host: &mut O, window: D::Window) -> i32 {
        let os = self.objects.window_os(window);
        self.release_os(gx, host, os)
    }

    /// `Release` of a platform window.
    fn release_os<G: Gx, O: Host>(&mut self, gx: &mut G, host: &mut O, os: Option<GameWindow>) -> i32 {
        let mut state = gx.capture_state();
        let result = screen::release(gx, host, self.display(), os, &mut state, &mut self.full_screen);
        let first_attached = gx.capture_state().first_attached; // release counts down only
        gx.set_capture_state(CaptureState { captured: state.captured, first_attached });
        result
    }

    /// Allocate a surface and its attachment chain without mutating the display.
    pub fn create_surface<G: Gx, O: Host>(
        &self,
        gx: &mut G,
        host: &mut O,
        description: &mut SurfaceDescription,
        out: &mut Option<D::Surface>,
    ) -> i32 {
        let mut surfaces = self.surfaces();
        screen::create_surface(gx, host, &mut surfaces, self.display(), description, out)
    }

    /// The display mode at `index`; a stale index after display reconfiguration yields an empty mode.
    pub fn video_mode(&self, index: u32) -> VideoMode {
        self.modes.get(index as usize).copied().unwrap_or_default()
    }

    pub fn mode_count(&self) -> u32 {
        self.modes.len() as u32
    }

    pub fn current_video_mode(&self) -> VideoMode {
        self.video_mode(self.current_mode)
    }

    /// `GetDesktopRectangle`: 0, 0 to the current mode's size.
    pub fn desktop_rectangle(&mut self) -> &[f32; 4] {
        let mode = self.current_video_mode();
        self.desktop = [mode.mHeight as f32, 0.0, mode.mWidth as f32, 0.0];
        &self.desktop
    }

    /// `SetMode`: a full-screen screen's display mode; records the index (even on failure).
    pub fn set_mode<G: Gx, O: Host>(&mut self, gx: &mut G, host: &mut O, index: u32) -> i32 {
        let Some(mode) = self.modes.get(index as usize) else {
            return K_FAILED;
        };
        let (result, update) = screen::set_mode(gx, host, self.display(), self.full_screen, mode);
        if update {
            self.current_mode = index;
        }
        result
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
    fn create(&mut self, params: &screen::WindowParams) -> Option<GameWindow>;
    /// The failure's debug line (`CreateAWindow: ` and the platform's error), `ESRecordNativeError(PlatGetLastError())`,
    /// `ESGetNativeError()`.
    fn failed(&mut self);
    /// `PlatCursorShow(0); TSThread::DispatchWindowEvents()`.
    fn shown(&mut self);
    /// `new GEWindow(window, width, height, style, true)`.
    fn new_window(&mut self, window: GameWindow, width: u32, height: u32, style: u32) -> Self::Window;
}

/// `DX7Screen::CreateAWindow`: the platform window at the origin (or centred, or full screen: [`screen::window_params`])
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
    let params =
        screen::window_params(sim, style as u32, width as i32, height as i32, display_width, display_height, x, y);
    let Some(window) = c.create(&params) else {
        c.failed();
        return None;
    };
    c.shown();
    Some(c.new_window(window, width, height, style))
}

#[cfg(not(test))]
pub use platform::*;

#[cfg(not(test))]
mod platform {
    use super::*;
    /// The failure's debug line of `CreateAWindow` (the platform's error).
    pub type WindowErrorFn = fn(error: &str);

    use ee_base::plat_winit::{self as plat, GameWindow};

    struct PlatWindowCalls<'a, W> {
        title: &'a str,
        new_window: &'a mut dyn FnMut(GameWindow, u32, u32, u32) -> W,
        error: WindowErrorFn,
        last_error: String,
    }

    impl<W> WindowCalls for PlatWindowCalls<'_, W> {
        type Window = W;
        fn display_size(&mut self) -> (i32, i32) {
            plat::primary_display_logical_size().unwrap_or_default()
        }
        fn create(&mut self, p: &WindowParams) -> Option<GameWindow> {
            let position = p.create_at.then_some((p.x, p.y));
            GameWindow::create(self.title, position, (p.width, p.height), p.options)
                .inspect_err(|error| self.last_error = error.to_string())
                .ok()
        }
        fn failed(&mut self) {
            (self.error)(&std::mem::take(&mut self.last_error));
            // Windows: the system's last error (POSIX has none to record)
            #[cfg(windows)]
            ee_base::error::record_native_error(
                std::io::Error::last_os_error().raw_os_error().map_or(0, |code| code as u32),
            );
            ee_base::error::native_error();
        }
        fn shown(&mut self) {
            plat::show_cursor(false);
            ee_base::ts::dispatch_window_events();
        }
        fn new_window(&mut self, window: GameWindow, width: u32, height: u32, style: u32) -> W {
            (self.new_window)(window, width, height, style)
        }
    }

    /// `DX7Screen::CreateAWindow(inOrigin, inWidth, inHeight, inClassName, inTitle, outWindow, inStyle, inParent)` (the
    /// class name and the parent are unused, as they were): the window `new_window` makes over the platform window
    /// (a `GEWindow`), none when the platform refuses.
    #[allow(clippy::too_many_arguments)]
    pub fn create_platform_window<W>(
        sim: bool,
        x: f32,
        y: f32,
        width: u32,
        height: u32,
        title: &str,
        style: u32,
        mut new_window: impl FnMut(GameWindow, u32, u32, u32) -> W,
        error: WindowErrorFn,
    ) -> Option<W> {
        let mut calls = PlatWindowCalls { title, new_window: &mut new_window, error, last_error: String::new() };
        create_window(&mut calls, sim, x, y, width, height, style)
    }
}

#[cfg(test)]
#[path = "scrobj_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "scrobj_replay.rs"]
mod replay;
