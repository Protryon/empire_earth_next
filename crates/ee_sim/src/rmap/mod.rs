//! The random map generator (`Random Map Generators/Default`): rust port of the C++ plug-in behind the `rmap` PIM. The
//! generator takes flat arrays and returns flat arrays. The `.rmv` script reader is `rmv.rs` (it was `Unit10.cpp`); the
//! game's passes around the generator's steps (`EERandomMap.cpp`) are `game.rs`, over a host for the map.
//!
//! The generator is part of the deterministic game: every float operation is `f32`, in the C++'s order, with no
//! `libm`, no HashMap iteration and wrapping integers (RUST_PLAN 2.1). The tests in `rmap::golden` compare the
//! generated maps with digests recorded from the original C++ generator.
#![allow(clippy::approx_constant, clippy::excessive_precision, clippy::neg_cmp_op_on_partial_ord)]

pub mod clumps;
pub mod fractal;
pub mod game;
pub mod generator;
#[cfg(test)]
mod golden;
pub mod grid;
pub mod kinds;
pub mod map;
pub mod math;
pub mod object;
pub mod points;
pub mod resources;
pub mod rmv;
pub mod views;
