//! What the player's view reckons without drawing: the camera's moves and matrices, whether something is in sight, what
//! is under the pointer or in the selection box, the pointer itself and the mini map's transforms.
//!
//! The camera's update also runs in the simulation tick, so its math is the same on every machine.
// the C++'s shapes are kept on purpose: its constants as written, its comparisons, its nested tests
#![allow(
    clippy::approx_constant,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::excessive_precision,
    clippy::assign_op_pattern,
    clippy::double_comparisons,
    clippy::collapsible_if
)]

pub mod camera_math;
pub mod cursor;
#[cfg(test)]
mod golden_camera;
#[cfg(test)]
mod golden_center;
#[cfg(test)]
mod golden_minimap;
#[cfg(test)]
pub(crate) mod golden_mouse;
#[cfg(test)]
mod golden_picker;
#[cfg(test)]
mod golden_press;
#[cfg(test)]
mod golden_select;
#[cfg(test)]
mod golden_view;
pub mod minimap;
pub mod mouse;
pub mod pick;
pub mod pick_walk;
pub mod select;
pub mod visible;
