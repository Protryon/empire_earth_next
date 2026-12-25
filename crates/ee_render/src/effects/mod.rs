//! The effects: smoke, fire, tracers, weather, decals, the icons over units. [`effect`] is what they have in common and
//! [`live_effects`] has those of a session; each family of kinds is in its own file with its state, its steps, its save
//! and its draw. An effect is drawn into a draw list of `scene`.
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

pub mod additive;
pub mod aged;
pub mod arena;
pub mod beam;
pub mod beam_stretch;
pub mod confirm;
pub mod ctor;
pub mod damage;
pub mod decal;
pub mod draw;
pub mod effect;
pub mod farm;
pub mod farm_mesh;
pub mod follow;
pub mod game;
pub mod glow;
pub mod goal_markers;
mod goal_reads;
#[cfg(test)]
mod golden_beam;
#[cfg(test)]
mod golden_farm;
#[cfg(test)]
mod golden_quake;
#[cfg(test)]
mod golden_volcano;
#[cfg(test)]
pub(crate) mod graphic_effect_table;
pub mod host;
pub mod hurricane;
pub mod icon;
pub mod icons;
mod live;
pub mod live_effects;
pub mod manager;
#[cfg(test)]
mod mock_2d;
#[cfg(test)]
mod mock_file;
pub mod multi;
pub mod nuclear;
pub mod op;
pub mod orbit;
pub mod particle;
pub mod particles;
pub mod parts;
pub mod placement;
pub mod quake;
pub mod quake_rows;
pub mod reads;
pub mod record;
pub mod rising;
pub mod shockwave;
pub mod shot;
pub mod sim_effects;
#[cfg(test)]
mod sim_effects_tests;
pub mod smoke;
mod sound;
pub mod sprite;
pub mod state;
pub mod storm;
pub mod sweep;
pub mod tags;
pub mod tracer;
pub mod trail;
pub mod vent;
pub mod views;
pub mod volcano;
pub mod volcano_mesh;
pub mod vortex;
pub mod wall;
pub mod weather;
pub mod world;
