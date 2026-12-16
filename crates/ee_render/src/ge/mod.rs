//! The Graphics Engine (`src/Low-Level Engine/Graphics Engine`, docs/RUST_PLAN.md R4.3), moving to Rust leaf by leaf
//! behind its C++ classes. So far: the math and geometry (`GE2DPoint`, `GE3DPoint`, `GEVector`, `GE3DLine`,
//! `GE3DPlane`, `GETransformation`, `GEOrientation`, `GEQuaternion`, `GEBoundingBox`, `GERectangle`), the
//! engine's table trigonometry (`UMath.cpp`), `GEPhysicalModel`'s per-triangle tests, and `GEModel`'s geometry (`model_geom.rs`) and the model it
//! stores (`model_store.rs`, decoded from a glTF by `ee_openformats`; the `.cem` reader and writer were retired under
//! D9), the pixel formats and a frame's store into a surface (`pixel.rs`), `GETexture`'s surface planning and
//! `GETextureSet`'s grid (`texture.rs`), and the texture and model managers' decisions, names and texture pack
//! (`managers.rs`) and the texture manager and `GETexture` whole (`texobj.rs`, `texobj_tex.rs`: typed objects over
//! their hosts, `ManagerHost` and `TextureHost`; the models are the crate's `model_cache.rs` since R4.5b step 6)
//! (`GETerrainMesh`'s drawing half is the renderer's `terrain_state.rs`, its terrain `ee_sim::terrain`),
//! `GEViewport`'s matrices, planes and frustum (`viewport.rs`), `GEPhysicalModel`'s viewport test and its walks
//! over the models (`physical_walk.rs`), the game window (`smallobj.rs`) and the 2D screen line (`prim.rs`).
//! `GEBitmap`, `GERhombus`, `GEFont`, `GEText` and `GEFontBitmap` are gone (r4-ge, 2026-12-16): nothing drew them.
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
#[cfg(test)]
mod golden_visible;
pub mod light;
/// cbindgen:ignore
pub mod managers;
pub mod model_geom;
pub mod model_store;
/// cbindgen:ignore
pub use ee_sim::geom::visibility as physical;
/// cbindgen:ignore
pub mod pixel;
pub mod prim;
pub mod rastobj;
pub mod smallobj;
/// `GEInitialize` and `GEShutdown`: the engine's start-up over one-statement C++ shims.
pub mod startup;
pub mod surface_px;
pub mod texobj;
pub mod texobj_tex;
/// cbindgen:ignore
pub mod texture;
// the value types' modules (lle/GERust.h's C ABI), under their old paths
pub use crate::geval::{io, values, vertarr, viewport};
