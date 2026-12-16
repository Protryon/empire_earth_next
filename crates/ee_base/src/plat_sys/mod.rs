//! The OS part of the platform layer: files by game path ([`game_file`], std::fs with the Win32 behaviours the game
//! relies on) and the UDP socket. One implementation per function; the differences between systems are
//! `cfg(windows)` / `cfg(unix)` blocks.
//!
//! POSIX: the game's Windows-form paths go through `plat_core::path::native_path` / `game_path`.

#![allow(non_snake_case, non_camel_case_types)]

pub mod constants;

pub mod game_file;
pub mod udp;

mod text_mode;
#[cfg(any(unix, test))]
mod wildcard;
