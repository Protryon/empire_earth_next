//! The native handle contract shared by winit and the renderer.

/// Which windowing system a [`NativeWindow`]'s handles belong to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NativeKind {
    /// No native window (a headless run, or the window is gone).
    #[default]
    Absent,
    /// The window field is an HWND and the optional display field is its HINSTANCE.
    Win32,
    /// The window field is an Xlib XID and the display field is the Display pointer.
    X11,
    /// The window and display fields point to a wl_surface and wl_display.
    Wayland,
    /// The window field points to an NSView.
    AppKit,
}

/// Borrowed handles valid for the lifetime of the platform window.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeWindow {
    pub kind: NativeKind,
    pub display: *mut std::ffi::c_void,
    pub window: *mut std::ffi::c_void,
}
