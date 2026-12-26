//! The platform layer, the leaves (utilities, errors, time, threads, strings, codecs, files, input), the GE math and
//! the PNG reader and the JPEG decoder: what every other crate of the game builds on.

/// The crate ee_codec before the restructure.
pub mod codec;
#[cfg(not(target_os = "unknown"))]
pub mod engine_message;

/// Maximum number of simultaneous samples supported by the game mixer.
pub const MAX_SOUND_CHANNELS: u32 = 32;
/// The crate ee_error before the restructure.
#[cfg(not(target_os = "unknown"))]
pub mod error;
/// The crate ee_fs before the restructure.
#[cfg(not(target_os = "unknown"))]
pub mod fs;
/// The crate ee_input before the restructure.
#[cfg(not(target_os = "unknown"))]
pub mod input;
/// The JPEG decoder (libjpeg 6b's, in Rust; moved from ee_won_gui).
pub mod jpeg;
/// The low-level engine's named constants (input codes, error codes, file origins, music transitions).
pub mod lle_enums;
pub mod math;
/// Host name, IPv4 parsing/formatting, DNS resolution, reverse lookup, and local adapter enumeration.
#[cfg(not(target_arch = "wasm32"))]
pub mod net_info;
#[cfg(not(target_os = "unknown"))]
pub mod net_slot;
/// The crate ee_panic before the restructure.
#[cfg(not(target_os = "unknown"))]
pub mod panic;
/// The crate ee_plat_core before the restructure.
#[cfg(not(target_os = "unknown"))]
pub mod plat_core;
/// The crate ee_plat_sys before the restructure.
#[cfg(not(target_os = "unknown"))]
pub mod plat_sys;
/// The crate ee_plat_ui before the restructure.
pub mod plat_ui;
/// Main-thread window management and input delivery.
#[cfg(not(target_arch = "wasm32"))]
pub mod plat_winit;
#[cfg(target_os = "emscripten")]
#[path = "plat_winit/headless.rs"]
pub mod plat_winit;
pub mod png;
/// The crate ee_random before the restructure.
#[cfg(not(target_os = "unknown"))]
pub mod random;
/// Typed generational ids into the renderer's own tables.
#[cfg(not(target_os = "unknown"))]
pub mod render_ids;
/// Test seams for moved bodies: a trait of their calls, its live implementation and a recording fake (`seam!`).
#[cfg(not(target_os = "unknown"))]
pub mod seam;
/// The sparse point set (`U2DSparseArrayPointContainer`; was ee_sim::astar's sparse.rs).
#[cfg(not(target_os = "unknown"))]
pub mod sparse;
/// The language's string ids by name.
pub mod string_ids;
pub mod texture;
/// The crate ee_time before the restructure.
#[cfg(not(target_os = "unknown"))]
pub mod time;
/// The crate ee_ts before the restructure.
#[cfg(not(target_os = "unknown"))]
pub mod ts;
/// The crate ee_ustring before the restructure.
#[cfg(not(target_os = "unknown"))]
pub mod ustring;
/// The crate ee_util before the restructure.
#[cfg(not(target_os = "unknown"))]
pub mod util;
#[cfg(target_os = "unknown")]
pub mod util {
    pub mod strings;
}
/// YAML on serde-saphyr, with the game's options (docs/MODERNIZATION_PLAN.md A5).
pub mod yaml;

// The browser page shares the text engine and database codecs. Only the
// Emscripten simulation worker owns a filesystem and a platform runtime.
#[cfg(target_os = "unknown")]
pub mod plat_core {
    pub mod utf8;
}

#[cfg(target_os = "unknown")]
pub mod fs {
    pub mod error;
    pub mod field_io;
    mod file;
    pub use error::{Error, Result};
    pub use file::{FileIo, FsFile, FsWrite};
}
