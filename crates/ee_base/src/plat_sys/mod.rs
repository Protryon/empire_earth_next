//! The OS part of the platform layer: PlatFile and the last error, implementing the contracts formerly
//! declared in `include/platform/Plat*.h`. One implementation per function replaces `src/Platform/{Win32,Posix}`; the
//! differences between systems are `cfg(windows)` / `cfg(unix)` modules.
//!
//! Windows: Win32 file imports where std has no equivalent. Threads, locks and events are std's (`crate::ts`).
//! POSIX: the game's Windows-form paths go through `plat_core::path::native_path` / `game_path`.

#![allow(non_snake_case, non_camel_case_types)]

pub mod constants;

#[allow(clippy::missing_safety_doc)]
pub mod file;
pub mod game_file;
pub mod thread;
pub mod udp;

#[cfg(unix)]
pub(crate) mod last_error;
#[cfg(unix)]
mod native_path;
mod text_mode;
mod wildcard;

#[cfg(test)]
mod test_util;
