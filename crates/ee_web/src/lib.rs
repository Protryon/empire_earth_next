//! Browser-hosted game view and controls. No gameplay runs on a server.
#![forbid(unsafe_code)]

pub use ee_play::{assets, camera, game, hud, input, scene, stream};

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
#[path = "../../ee_web_probe/src/download.rs"]
pub mod download;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod gpu;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod page;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod relay;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod textures;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod ui;
