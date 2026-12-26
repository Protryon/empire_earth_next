//! The Network Engine's classes whole in Rust (`src/Low-Level Engine/Network Engine`; PORT_LEARNINGS "LLE Network
//! Engine, round 1" and "round 2"). Each object holds its class's state and every method, and calls out through one
//! host per class.
//!
//! - `comms`: `NESynchronousCommunications`' state, the base class's fields the C++ base, the server and the
//!   client share;
//! - `msgmgr`: `NEMessageManager`, the server's ring of the last 50 sent messages with the slots that still owe an
//!   answer, the clients' response times and CPU loads, and the per-slot file transfer queues;
//! - `client`: `NESynchronousClient`, the lock-step client with its main and receive threads;
//! - `tune`: the lock-step server's network and CPU tuning and its booting of laggers (NESynchronousServer's
//!   TuneServer and the members it calls);
//! - `server`: `NESynchronousServer`, the lock-step server with its main, send and transfer threads, its message
//!   manager and tuning;
//! - `qhost`: the calls out that the client and the server share;
//! - `native`: the engine's clock, events and threads the game's server and client call directly;
//! - `protocol`: `NEProtocol`, the game's TCP/IP plug-in (`ee_net_tcp`) and the socket layer of each session;
//! - `message_io`, `client_handle`, `server_handle`: how the game reaches them: what it does for them with its
//!   messages, and the handles of its client and server.

pub mod client;
pub mod comms;
mod handles;
pub use handles::{status_code, NetError};
pub mod msgmgr;
pub mod native;
pub mod protocol;
pub mod qhost;
#[cfg(not(target_arch = "wasm32"))]
pub mod relay_host;
pub mod server;
#[cfg(not(target_arch = "wasm32"))]
pub mod tokio_host;
pub mod tune;

pub mod client_handle;
pub mod message_io;
pub mod server_handle;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_client;
#[cfg(test)]
mod tests_held;
#[cfg(test)]
mod tests_server;
#[cfg(test)]
mod tests_tune;
