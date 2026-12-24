//! The 3D scene as draws for the renderer: the effects (`effect_*`, `manager_obj.rs`), the units, map objects, shadows,
//! sky and clouds (`ro_*`, `shadows.rs`, `terrain.rs`), the meshes that are built for them, and the list of draws they
//! are put into (`draw_list.rs`). What is reckoned before is in `frame` and `view`.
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

pub mod beam;
pub mod draw_list;
#[cfg(test)]
mod effect_2d_mock;
pub mod effect_additive;
pub mod effect_aged;
pub mod effect_arena;
pub mod effect_batch;
pub mod effect_beam;
pub mod effect_confirm;
pub mod effect_ctor;
pub mod effect_damage;
pub mod effect_decal;
pub mod effect_draw;
pub mod effect_farm;
#[cfg(test)]
mod effect_file_mock;
pub mod effect_follow;
pub mod effect_game;
pub mod effect_glow;
pub mod effect_host;
pub mod effect_hurricane;
pub mod effect_icon;
pub mod effect_icons;
mod effect_live;
pub mod effect_manager;
pub mod effect_multi;
pub mod effect_nuclear;
pub mod effect_obj;
pub mod effect_op;
pub mod effect_orbit;
pub mod effect_particle;
pub mod effect_particles;
pub mod effect_parts;
pub mod effect_placement;
pub mod effect_quake;
pub mod effect_reads;
pub mod effect_record;
pub mod effect_rising;
pub mod effect_shockwave;
pub mod effect_shot;
pub mod effect_smoke;
mod effect_sound;
pub mod effect_sprite;
pub mod effect_state;
pub mod effect_storm;
pub mod effect_sweep;
pub mod effect_tracer;
pub mod effect_trail;
pub mod effect_vent;
pub mod effect_views;
pub mod effect_volcano;
pub mod effect_vortex;
pub mod effect_wall;
pub mod effect_weather;
pub mod effect_world;
pub mod effects;
pub mod farm;
pub mod ffi_mesh;
pub mod ffi_scene;
#[cfg(test)]
pub(crate) mod geffect_table;
pub mod goal_markers;
mod goal_reads;
pub mod gobj_media;
#[cfg(test)]
mod golden_beam;
#[cfg(test)]
mod golden_farm;
#[cfg(test)]
mod golden_lighting;
#[cfg(test)]
mod golden_media;
#[cfg(test)]
mod golden_placement;
#[cfg(test)]
mod golden_quads;
#[cfg(test)]
mod golden_quake;
#[cfg(test)]
mod golden_rings;
#[cfg(test)]
mod golden_rounits;
#[cfg(test)]
mod golden_sky;
#[cfg(test)]
mod golden_volcano;
pub mod lighting;
pub mod manager_obj;
pub mod mesh;
pub mod models;
pub mod quake;
pub mod raster;
pub mod raster_direct;
pub mod ro_media;
pub mod ro_terrain;
pub mod ro_units;
pub mod shadows;
pub mod sim_effects;
#[cfg(test)]
mod sim_effects_tests;
pub mod tags;
pub mod terrain;
pub mod units;
pub mod volcano;
