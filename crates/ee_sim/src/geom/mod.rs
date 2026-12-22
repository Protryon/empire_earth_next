//! Model-triangle hit tests and physical model walks (`GEPhysicalModel.cpp`), moved out of `ee_render::ge` so
//! simulation combat/collision math does not depend on the renderer.
//!
//! Deterministic simulation math (RUST_PLAN 2.1): every `f32` operation, comparison, and loop order matches the
//! original C++ bit-for-bit.

#![allow(clippy::manual_range_contains, clippy::assign_op_pattern)]

pub mod bounds;
pub mod catalog;
pub mod collision;
#[cfg(test)]
mod collision_tests;
pub mod farm;
#[cfg(test)]
mod golden_physical;
pub mod graphic;
pub mod graphic_store;
pub mod model_handle;
pub mod model_info;
pub mod model_library;
pub use ee_models::model_store;
pub mod physical;
pub mod physical_walk;
pub mod tags;
pub mod viewport;
pub mod visibility;
