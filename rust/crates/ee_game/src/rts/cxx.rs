//! The C++ classes the RTS Engine's records point to (`EeRtsPhysicsFields`, `EeRtsGraphicsFields`,
//! `EeRtsMouseFields`): opaque to Rust, written `class X` in the generated header (rust/cbindgen.toml's renames; they
//! are excluded, so no `struct X;` is emitted: MSVC's mangling follows the tag of a class's last declaration).

/// `TSThread` (the Thread System's thread; the object is ee_base ts').
pub struct EeCxxTsThread {
    _opaque: [u8; 0],
}
/// `TSEvent`.
pub struct EeCxxTsEvent {
    _opaque: [u8; 0],
}
/// `TSCriticalSection`.
pub struct EeCxxTsCriticalSection {
    _opaque: [u8; 0],
}
/// `RTSGraphics`.
pub struct EeCxxRtsGraphics {
    _opaque: [u8; 0],
}
/// `RTSMouse`.
pub struct EeCxxRtsMouse {
    _opaque: [u8; 0],
}
/// `GERasterizer`.
pub struct EeCxxGeRasterizer {
    _opaque: [u8; 0],
}
/// `GESurface`.
pub struct EeCxxGeSurface {
    _opaque: [u8; 0],
}
/// `UIManager`.
pub struct EeCxxUiManager {
    _opaque: [u8; 0],
}
