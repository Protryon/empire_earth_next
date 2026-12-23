//! The TCP/IP network plug-in (33 `NPIM*` entry points, `src/Low-Level Engine/Network Engine/TCP Protocol`): the
//! game's datagram sockets, their cipher and the LAN game search. Its name is the original's: the only thing that went
//! over TCP was its file transfer, which is gone (docs/progress/rust-base1.md).

// `c_long`/`c_ulong` are `i32`/`u32` on Windows and `i64`/`u64` on Linux and macOS: a cast or `from` that one data
// model needs is to the same type on the other. The Windows gate keeps both lints; off Windows they would flag
// only those.
#![forbid(unsafe_code)]
#![cfg_attr(not(windows), allow(clippy::unnecessary_cast, clippy::useless_conversion))]

/// cbindgen:ignore
pub mod cipher;
/// cbindgen:ignore
pub mod host;
/// cbindgen:ignore
pub mod plugin;

#[cfg(test)]
mod tests;

pub use host::{Adapter, Host, Sock};
pub use plugin::{Connection, Server, Tcp};
