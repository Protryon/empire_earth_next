//! The Graphics Engine's rendering half (`src/Low-Level Engine/Graphics Engine`, docs/RUST_PLAN.md R4.3):
//! - `GEModel`'s geometry (`model_geom.rs`); the model it stores, the physical model's tests and the viewport's
//!   visibility are ee_sim's `geom`;
//! - the pixel formats and a frame's store into a surface (`pixel.rs`, `surface_px.rs`);
//! - the rasterizer's base (`rastobj.rs`), the light (`light.rs`), the game window (`smallobj.rs`) and the
//!   start-up (`startup.rs`);
//! - the game's shells over these objects (`cppobj.rs`) and the plug-in's hosts (`game_hosts.rs`).
//!
//! `GETerrainMesh`'s drawing half is the renderer's `terrain_state.rs`, its terrain `ee_sim::terrain`.
//!
//! The simulation calls this math everywhere (unit positions, distances, orientations, bounding boxes), so it is
//! deterministic code under RUST_PLAN 2.1: `f32` operations in the C++'s order, no fused multiply-add, `lrintf`
//! (`um::lrintf`) for `UMFloatToLong`, std's `sqrt` (exact, like the C++'s) and no `libm` crate. The tests compare
//! every function with golden values from the real C++ (`golden.rs`).
// the C++'s shapes are kept on purpose: its comparisons, its operand order, its index loops
#![allow(
    clippy::approx_constant,
    clippy::excessive_precision,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::manual_range_contains,
    clippy::assign_op_pattern,
    clippy::needless_range_loop
)]

pub mod cppobj;
pub mod game_hosts;
#[cfg(test)]
mod golden;
#[cfg(test)]
mod golden_model_geom;
pub mod light;
pub mod model_geom;
/// cbindgen:ignore
pub mod pixel;
pub mod rastobj;
pub mod smallobj;
/// `GEInitialize` and `GEShutdown`: the engine's start-up.
pub mod startup;
pub mod surface_px;
// the value types' modules (lle/GERust.h's C ABI), under their old paths
pub use crate::geval::{vertarr, viewport};
