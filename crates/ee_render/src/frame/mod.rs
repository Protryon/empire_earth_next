//! What a frame shows, before anything is drawn: the scene's clocks, lights and environment, the walk over the visible
//! tiles, and the units and map objects as values (`render_lists.rs`) that `fill.rs` makes of the World.
// the C++'s shapes are kept on purpose: its constants as written, its comparisons, its nested tests
#![allow(
    clippy::approx_constant,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::excessive_precision,
    clippy::assign_op_pattern,
    clippy::double_comparisons,
    clippy::collapsible_if
)]

pub mod capture;
pub mod fill;
pub mod game_scene;
#[cfg(test)]
mod golden_fill;
#[cfg(test)]
mod golden_fill_replay;
#[cfg(test)]
mod golden_scene;
#[cfg(test)]
mod golden_walk;
pub mod render_lists;
pub mod scene;
pub mod walk;
