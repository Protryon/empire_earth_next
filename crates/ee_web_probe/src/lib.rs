//! Isolated browser experiments. Build and run with tools/wasm/probe.py.
#![forbid(unsafe_code)]

mod identity;
#[allow(dead_code)]
#[path = "../../ee_data/src/keys.rs"]
mod keys;

pub use identity::{key_probe, key_roundtrip};

// Reuse the browser adapter without linking the game and its page exports into the probe.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
#[path = "../../ee_web/src/download.rs"]
mod download;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod page;
