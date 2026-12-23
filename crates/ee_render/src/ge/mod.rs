//! What is left of the original's Graphics Engine: the built models' geometry (`model_geom.rs`), the pixel formats
//! (`pixel.rs`) and the scene's light (`light.rs`).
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

#[cfg(test)]
mod golden;
#[cfg(test)]
mod golden_model_geom;
pub mod light;
pub mod model_geom;
/// cbindgen:ignore
pub mod pixel;
// the value types' modules (lle/GERust.h's C ABI), under their old paths
pub use crate::geval::viewport;
