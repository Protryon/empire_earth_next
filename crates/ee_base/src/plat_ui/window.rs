//! The native handle contract shared by winit and the renderer.

use std::num::NonZeroIsize;
use std::ptr::{self, NonNull};

use raw_window_handle::{
    AppKitDisplayHandle, AppKitWindowHandle, RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle,
    WaylandWindowHandle, Win32WindowHandle, WindowsDisplayHandle, XlibDisplayHandle, XlibWindowHandle,
};

/// Which windowing system a [`NativeWindow`]'s handles belong to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NativeKind {
    /// No native window (a headless run, or the window is gone).
    #[default]
    Absent,
    /// A Win32 HWND (and its HINSTANCE).
    Win32,
    /// An Xlib window on its Display.
    X11,
    /// A wl_surface on its wl_display.
    Wayland,
    /// An NSView.
    AppKit,
}

/// A platform window's native handles, captured on the event thread (Win32 and AppKit allow access there only)
/// and valid until the window is torn down.
///
/// The value holds the handles' addresses, so it is `Send` and can key a map; [`NativeWindow::raw_handles`] gives
/// them back as `raw-window-handle` values for the one place that hands them to the graphics API (and takes on the
/// lifetime promise there).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct NativeWindow {
    kind: NativeKind,
    /// HINSTANCE (Win32, may be 0), the Display or wl_display address; 0 for AppKit.
    display: usize,
    /// HWND, the XID, or the wl_surface or NSView address.
    window: usize,
}

impl NativeWindow {
    /// The handles of a window, or `None` for a pairing the renderer cannot present to (another windowing system,
    /// an Xlib window without its display, or no window).
    pub fn from_raw(display: RawDisplayHandle, window: RawWindowHandle) -> Option<Self> {
        let (kind, display, window) = match (display, window) {
            (RawDisplayHandle::Windows(_), RawWindowHandle::Win32(w)) => {
                (NativeKind::Win32, w.hinstance.map_or(0, |value| value.get() as usize), w.hwnd.get() as usize)
            }
            (RawDisplayHandle::Xlib(d), RawWindowHandle::Xlib(w)) if w.window != 0 => {
                (NativeKind::X11, d.display?.as_ptr().expose_provenance(), w.window as usize)
            }
            (RawDisplayHandle::Wayland(d), RawWindowHandle::Wayland(w)) => {
                (NativeKind::Wayland, d.display.as_ptr().expose_provenance(), w.surface.as_ptr().expose_provenance())
            }
            (RawDisplayHandle::AppKit(_), RawWindowHandle::AppKit(w)) => {
                (NativeKind::AppKit, 0, w.ns_view.as_ptr().expose_provenance())
            }
            _ => return None,
        };
        Some(Self { kind, display, window })
    }

    /// The windowing system ([`NativeKind::Absent`] for no window).
    pub fn kind(&self) -> NativeKind {
        self.kind
    }

    /// The window's identity while it lives (its HWND, XID or surface or view address; 0 for none).
    pub fn id(&self) -> usize {
        self.window
    }

    /// The handles as `raw-window-handle` values, `None` without a window (or, for Xlib and Wayland, its display).
    pub fn raw_handles(&self) -> Option<(RawDisplayHandle, RawWindowHandle)> {
        let window = NonNull::new(ptr::with_exposed_provenance_mut::<std::ffi::c_void>(self.window))?;
        let display = || NonNull::new(ptr::with_exposed_provenance_mut(self.display));
        Some(match self.kind {
            NativeKind::Win32 => {
                let mut handle = Win32WindowHandle::new(NonZeroIsize::new(self.window as isize)?);
                handle.hinstance = NonZeroIsize::new(self.display as isize);
                (WindowsDisplayHandle::new().into(), handle.into())
            }
            NativeKind::X11 => {
                (XlibDisplayHandle::new(Some(display()?), 0).into(), XlibWindowHandle::new(self.window as _).into())
            }
            NativeKind::Wayland => {
                (WaylandDisplayHandle::new(display()?).into(), WaylandWindowHandle::new(window).into())
            }
            NativeKind::AppKit => (AppKitDisplayHandle::new().into(), AppKitWindowHandle::new(window).into()),
            NativeKind::Absent => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_handles_keep_the_display_and_surface_distinct() {
        let (mut a, mut b) = (0u8, 0u8);
        let display = NonNull::from(&mut a).cast();
        let surface = NonNull::from(&mut b).cast();
        let wayland =
            NativeWindow::from_raw(WaylandDisplayHandle::new(display).into(), WaylandWindowHandle::new(surface).into())
                .unwrap();
        assert_eq!(wayland.kind(), NativeKind::Wayland);
        assert_eq!(wayland.id(), surface.as_ptr().addr());
        let Some((RawDisplayHandle::Wayland(d), RawWindowHandle::Wayland(w))) = wayland.raw_handles() else {
            panic!("expected Wayland")
        };
        assert_eq!((d.display, w.surface), (display, surface));

        let x11 =
            NativeWindow::from_raw(XlibDisplayHandle::new(Some(display), 0).into(), XlibWindowHandle::new(42).into())
                .unwrap();
        assert_eq!((x11.kind(), x11.id()), (NativeKind::X11, 42));
        let Some((RawDisplayHandle::Xlib(d), RawWindowHandle::Xlib(w))) = x11.raw_handles() else {
            panic!("expected Xlib")
        };
        assert_eq!((d.display, w.window), (Some(display), 42));
        assert!(
            NativeWindow::from_raw(XlibDisplayHandle::new(None, 0).into(), XlibWindowHandle::new(42).into()).is_none()
        );
        assert!(NativeWindow::from_raw(WaylandDisplayHandle::new(display).into(), XlibWindowHandle::new(42).into())
            .is_none());

        let mut handle = Win32WindowHandle::new(NonZeroIsize::new(99).unwrap());
        handle.hinstance = NonZeroIsize::new(37);
        let win32 = NativeWindow::from_raw(WindowsDisplayHandle::new().into(), handle.into()).unwrap();
        assert_eq!((win32.kind(), win32.id()), (NativeKind::Win32, 99));
        let Some((RawDisplayHandle::Windows(_), RawWindowHandle::Win32(w))) = win32.raw_handles() else {
            panic!("expected Win32")
        };
        assert_eq!((w.hwnd.get(), w.hinstance.map(NonZeroIsize::get)), (99, Some(37)));

        let apple =
            NativeWindow::from_raw(AppKitDisplayHandle::new().into(), AppKitWindowHandle::new(surface).into()).unwrap();
        assert_eq!(apple.kind(), NativeKind::AppKit);
        let Some((RawDisplayHandle::AppKit(_), RawWindowHandle::AppKit(view))) = apple.raw_handles() else {
            panic!("expected AppKit")
        };
        assert_eq!(view.ns_view, surface);
    }

    #[test]
    fn no_window_has_no_handles() {
        assert!(NativeWindow::default().raw_handles().is_none());
        for kind in [NativeKind::Win32, NativeKind::X11, NativeKind::Wayland, NativeKind::AppKit] {
            assert!(NativeWindow { kind, ..Default::default() }.raw_handles().is_none());
        }
        // Xlib and Wayland need their display.
        for kind in [NativeKind::X11, NativeKind::Wayland] {
            assert!(NativeWindow { kind, window: 8, display: 0 }.raw_handles().is_none());
        }
    }
}
