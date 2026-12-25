//! The TCP/IP network plug-in (33 `NPIM*` entry points, `src/Low-Level Engine/Network Engine/TCP Protocol`): the
//! game's datagram sockets, their cipher and the LAN game search. Its name is the original's: the only thing that went
//! over TCP was its file transfer, which is gone (docs/progress/rust-base1.md).

#![forbid(unsafe_code)]

pub mod cipher;
pub mod host;
pub mod plugin;

#[cfg(test)]
mod tests;

pub use host::{Adapter, Host, Sock};
pub use plugin::{Connection, Server, Tcp};
