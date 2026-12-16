//! The native handle contract shared by winit and the renderer.

#![deny(unsafe_op_in_unsafe_fn)]

/// The window field is an HWND and the optional display field is its HINSTANCE.
pub const PLAT_NATIVE_WIN32: i32 = 1;
/// The window field is an Xlib XID and the display field is the Display pointer.
pub const PLAT_NATIVE_X11: i32 = 2;
/// The window and display fields point to a wl_surface and wl_display.
pub const PLAT_NATIVE_WAYLAND: i32 = 3;
/// The window field points to an NSView. The former Metal layer tag was 4.
pub const PLAT_NATIVE_APPKIT: i32 = 5;

/// Borrowed handles valid for the lifetime of the platform window.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeWindow {
    pub kind: i32,
    pub display: *mut std::ffi::c_void,
    pub window: *mut std::ffi::c_void,
}

/// `PLAT_WAIT_INFINITE`
pub const PLAT_WAIT_INFINITE: u32 = 0xFFFF_FFFF;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_window_layout_matches_the_c_header() {
        use std::mem::{offset_of, size_of};
        let golden = include_str!("golden_window.txt");
        let get = |name: &str| -> usize {
            golden
                .lines()
                .filter_map(|l| l.strip_prefix("pl "))
                .find_map(|l| l.strip_prefix(name).map(|r| r.trim().parse().unwrap()))
                .unwrap()
        };
        assert_eq!(size_of::<NativeWindow>(), get("sizeof_PlatNativeWindow "));
        assert_eq!(offset_of!(NativeWindow, kind), get("PlatNativeWindow.mKind "));
        assert_eq!(offset_of!(NativeWindow, display), get("PlatNativeWindow.mDisplay "));
        assert_eq!(offset_of!(NativeWindow, window), get("PlatNativeWindow.mWindow "));
    }
}
