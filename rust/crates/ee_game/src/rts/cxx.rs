//! The C++ classes the RTS Engine's records point to (`EeRtsPhysicsFields`, `EeRtsGraphicsFields`,
//! `EeRtsMouseFields`): opaque to Rust, written `class X` in the generated header (rust/cbindgen.toml's renames; they
//! are excluded, so no `struct X;` is emitted: MSVC's mangling follows the tag of a class's last declaration).
//! `#[repr(C)]` with no field: FFI-safe behind a pointer (the records' `fields` shims return them).

/// `TSThread` (the Thread System's thread; the object is ee_base ts').
#[repr(C)]
pub struct EeCxxTsThread {
    _opaque: [u8; 0],
}
/// `TSEvent`.
#[repr(C)]
pub struct EeCxxTsEvent {
    _opaque: [u8; 0],
}
/// `TSCriticalSection`.
#[repr(C)]
pub struct EeCxxTsCriticalSection {
    _opaque: [u8; 0],
}
/// `RTSGraphics`.
#[repr(C)]
pub struct EeCxxRtsGraphics {
    _opaque: [u8; 0],
}
/// `RTSMouse`.
#[repr(C)]
pub struct EeCxxRtsMouse {
    _opaque: [u8; 0],
}
/// `GERasterizer`.
#[repr(C)]
pub struct EeCxxGeRasterizer {
    _opaque: [u8; 0],
}
/// `GESurface`.
#[repr(C)]
pub struct EeCxxGeSurface {
    _opaque: [u8; 0],
}
/// `UIManager`.
#[repr(C)]
pub struct EeCxxUiManager {
    _opaque: [u8; 0],
}
/// ee_render gfx mouse_frame.rs' `EeGfxMouseFrame` (not `#[repr(C)]`: its own crate's object), as the mouse's record
/// holds it (renamed `struct EeGfxMouseFrame`).
#[repr(C)]
pub struct EeCxxGfxMouseFrame {
    _opaque: [u8; 0],
}
/// ee_base time's `EeTimeTimer` (not `#[repr(C)]`), as the physics' record holds it (renamed `struct EeTimeTimer`).
#[repr(C)]
pub struct EeCxxTimeTimer {
    _opaque: [u8; 0],
}
