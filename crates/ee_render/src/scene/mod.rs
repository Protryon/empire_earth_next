//! The 3D scene as draws for the renderer: the units, the map objects, their shadows and marks, the sky and the clouds.
//! What is drawn goes into a draw list ([`draw_list`]), and the list into the renderer's frame. What is reckoned before
//! is in `frame` and `view`; the effects are in `effects`.
//!
//! The tests replay golden values from the original's C++ (`golden_*.txt`).
// the C++'s shapes are kept on purpose: its constants as written, its comparisons, its nested tests
#![allow(
    clippy::approx_constant,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::excessive_precision,
    clippy::assign_op_pattern,
    clippy::double_comparisons,
    clippy::collapsible_if
)]

pub mod draw_list;
pub mod draw_names;
pub mod gobj_media;
#[cfg(test)]
mod golden_lighting;
#[cfg(test)]
mod golden_media;
#[cfg(test)]
mod golden_placement;
#[cfg(test)]
mod golden_quads;
#[cfg(test)]
mod golden_rings;
#[cfg(test)]
mod golden_sky;
#[cfg(test)]
mod golden_units;
pub mod lighting;
pub mod media;
pub mod mesh;
pub mod quad_batches;
pub mod quads;
pub mod rings;
pub mod shadows;
pub mod sky;
pub mod sky_shapes;
pub mod tables;
pub mod unit_marks;
pub mod units;
