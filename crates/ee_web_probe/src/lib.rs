//! Isolated browser experiments. Build and run with tools/wasm/probe.py.
#![forbid(unsafe_code)]

// Exercise individual production modules without pulling the desktop-only
// ee_base dependencies or the simulation's Lua ABI into the page.
mod identity;
#[allow(dead_code)]
#[path = "../../ee_data/src/keys.rs"]
mod keys;
pub mod stream;

pub use identity::{key_probe, key_roundtrip};

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod download;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod page;
