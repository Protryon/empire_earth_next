//! The windowing system of the game's window.

use raw_window_handle::{RawDisplayHandle, RawWindowHandle};

/// How a new window looks and behaves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowOptions {
    pub resizable: bool,
    pub fullscreen: bool,
    pub hidden: bool,
    pub borderless: bool,
    pub topmost: bool,
}

/// Which windowing system a window belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NativeKind {
    Win32,
    X11,
    Wayland,
    AppKit,
}

impl NativeKind {
    /// The kind of a window by its handles, or `None` for a pairing the renderer cannot present to (another windowing
    /// system, or an Xlib window without its display).
    pub fn of(display: RawDisplayHandle, window: RawWindowHandle) -> Option<Self> {
        match (display, window) {
            (RawDisplayHandle::Windows(_), RawWindowHandle::Win32(_)) => Some(NativeKind::Win32),
            (RawDisplayHandle::Xlib(d), RawWindowHandle::Xlib(w)) if w.window != 0 => {
                d.display.map(|_| NativeKind::X11)
            }
            (RawDisplayHandle::Wayland(_), RawWindowHandle::Wayland(_)) => Some(NativeKind::Wayland),
            (RawDisplayHandle::AppKit(_), RawWindowHandle::AppKit(_)) => Some(NativeKind::AppKit),
            _ => None,
        }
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
    fn a_window_and_its_display_name_their_system() {
        let mut byte = 0u8;
        let at = NonNull::from(&mut byte).cast();
        let wayland = WaylandDisplayHandle::new(at).into();
        assert_eq!(NativeKind::of(wayland, WaylandWindowHandle::new(at).into()), Some(NativeKind::Wayland));
        assert_eq!(NativeKind::of(wayland, XlibWindowHandle::new(42).into()), None);
        let xlib = |display| XlibDisplayHandle::new(display, 0).into();
        assert_eq!(NativeKind::of(xlib(Some(at)), XlibWindowHandle::new(42).into()), Some(NativeKind::X11));
        assert_eq!(NativeKind::of(xlib(Some(at)), XlibWindowHandle::new(0).into()), None);
        assert_eq!(NativeKind::of(xlib(None), XlibWindowHandle::new(42).into()), None);
        let win32 = Win32WindowHandle::new(NonZeroIsize::new(99).unwrap());
        assert_eq!(NativeKind::of(WindowsDisplayHandle::new().into(), win32.into()), Some(NativeKind::Win32));
        let view = AppKitWindowHandle::new(at);
        assert_eq!(NativeKind::of(AppKitDisplayHandle::new().into(), view.into()), Some(NativeKind::AppKit));
    }
}
