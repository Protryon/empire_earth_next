//! The RTS Engine's bodies in Rust (LLE round 8: `src/RTS Engine`): the C++ classes stay the types the game holds
//! and subclasses (`ee/EEPhysics.h`, `ee/RTSGraphics.h`, ...), their members forward here, and the C++ calls the
//! bodies make are one-statement shims in the classes' own units (`ee_base::cpp_shims!`).

// `c_long`/`c_ulong` are the build's `long`: 32 bits on Windows, 64 on LP64, so their casts are needed on one of
// them; the platform objects' trait implementations hand raw pointers to the C ABI
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref)]

pub mod graphics;
pub mod map;
pub mod minimap;
pub mod mouse;
pub mod mouse_pointer;
pub mod physics;
pub mod tile;
pub mod units;
pub mod world;

// The C++ classes the RTS Engine's records point to (opaque; `class TSThread`, `class GESurface`, ... in the
// generated header: rust/cbindgen.toml's renames).
/// `TSThread` (a Rust thread object, ee_base ts).
pub struct EeCxxTsThread {
    _opaque: [u8; 0],
}
/// `TSEvent` (a Rust event, ee_base ts).
pub struct EeCxxTsEvent {
    _opaque: [u8; 0],
}
/// `TSCriticalSection` (a Rust section, ee_base ts).
pub struct EeCxxTsSection {
    _opaque: [u8; 0],
}
/// `GESurface` (a reference-counted C++ object over its Rust surface).
pub struct EeCxxGeSurface {
    _opaque: [u8; 0],
}
/// `GETexture` (a reference-counted C++ object over its Rust texture).
pub struct EeCxxGeTexture {
    _opaque: [u8; 0],
}
/// `GEWindow` (a C++ object that is its Rust window alone).
pub struct EeCxxGeWindow {
    _opaque: [u8; 0],
}
/// `RTSMouse`.
pub struct EeCxxRtsMouse {
    _opaque: [u8; 0],
}
