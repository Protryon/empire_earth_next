//! The platform layer, the leaves (utilities, errors, time, threads, strings, codecs, files, input), the GE math and
//! the PNG reader and the JPEG decoder: what every other crate of the game builds on.

// `c_long`/`c_ulong` are `i32`/`u32` on Windows and `i64`/`u64` on Linux and macOS: a cast or `from` that one data
// model needs is to the same type on the other. The Windows gate keeps both lints; off Windows they would flag
// only those.
#![cfg_attr(not(windows), allow(clippy::unnecessary_cast, clippy::useless_conversion))]

/// The crate ee_codec before the restructure.
pub mod codec;
pub mod engine_message;
/// The crate ee_error before the restructure.
pub mod error;
/// The crate ee_fs before the restructure.
pub mod fs;
/// The crate ee_input before the restructure.
#[cfg(not(target_os = "emscripten"))]
pub mod input;
/// The JPEG decoder (libjpeg 6b's, in Rust; moved from ee_won_gui).
pub mod jpeg;
/// The low-level engine's named constants (input codes, error codes, file origins, music transitions).
pub mod lle_enums;
pub mod math;
/// Host name, IPv4 parsing/formatting, DNS resolution, reverse lookup, and local adapter enumeration.
#[cfg(not(target_os = "emscripten"))]
pub mod net_info;
pub mod net_slot;
/// The crate ee_panic before the restructure.
pub mod panic;
/// The crate ee_plat_core before the restructure.
pub mod plat_core;
/// The crate ee_plat_sys before the restructure.
pub mod plat_sys;
/// The crate ee_plat_ui before the restructure.
#[cfg(not(target_os = "emscripten"))]
pub mod plat_ui;
/// Main-thread window management and input delivery.
#[cfg(not(target_os = "emscripten"))]
pub mod plat_winit;
pub mod png;
/// The crate ee_random before the restructure.
pub mod random;
/// Typed generational ids into the renderer's own tables.
pub mod render_ids;
/// Test seams for moved bodies: a trait of their calls, its live implementation and a recording fake (`seam!`).
pub mod seam;
/// The sparse point set (`U2DSparseArrayPointContainer`; was ee_sim::astar's sparse.rs).
pub mod sparse;
/// The language's string ids by name.
pub mod string_ids;
/// The crate ee_time before the restructure.
pub mod time;
/// The crate ee_ts before the restructure.
pub mod ts;
/// The crate ee_ustring before the restructure.
pub mod ustring;
/// The crate ee_util before the restructure.
pub mod util;
/// YAML on serde-saphyr, with the game's options (docs/MODERNIZATION_PLAN.md A5).
pub mod yaml;
