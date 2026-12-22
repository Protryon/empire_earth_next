//! Scenario editor model, tools, commands and world interactions. Iced owns the rendered controls.

pub mod editor_actions;
#[cfg(not(test))]
pub(crate) mod editor_actions_ffi;
pub mod editor_area;
#[cfg(not(test))]
pub(crate) mod editor_area_ffi;
pub mod editor_brush;
pub(crate) mod editor_calls;
pub mod editor_conditions;
#[cfg(test)]
mod editor_cpp_consts_tests;
mod editor_direct;
pub mod editor_effects;
mod editor_effects_ids;
pub mod editor_effects_more;
pub mod editor_effects_object;
pub mod editor_effects_player;
#[cfg(test)]
mod editor_effects_tests;
pub mod editor_elevation;
#[cfg(not(test))]
mod editor_elevation_ffi;
pub mod editor_events;
pub mod editor_form;
#[cfg(not(test))]
pub(crate) mod editor_form_ffi;
#[cfg(not(test))]
mod editor_form_host;
pub mod editor_groups;
#[cfg(not(test))]
pub(crate) mod editor_groups_ffi;
#[cfg(not(test))]
pub(crate) mod editor_hosts;
pub mod editor_ids;
pub mod editor_instructions;
#[cfg(not(test))]
pub(crate) mod editor_instructions_ffi;
pub mod editor_map;
#[cfg(not(test))]
pub(crate) mod editor_map_ffi;
#[cfg(not(test))]
pub(crate) mod editor_more_direct;
pub mod editor_object;
#[cfg(not(test))]
mod editor_object_ffi;
pub(crate) mod editor_paint;
pub mod editor_place;
pub mod editor_players;
#[cfg(not(test))]
pub(crate) mod editor_players_ffi;
pub(crate) mod editor_records;
pub mod editor_seax;
#[cfg(not(test))]
mod editor_seax_ffi;
#[cfg(not(test))]
mod editor_seax_more;
#[cfg(not(test))]
mod editor_seax_native;
#[cfg(not(test))]
mod editor_sefmx_direct;
pub mod editor_selt;
#[cfg(not(test))]
pub(crate) mod editor_selt_direct;
#[cfg(not(test))]
pub(crate) mod editor_selt_ffi;
pub mod editor_sepl;
pub mod editor_seplx;
pub mod editor_setnx;
pub mod editor_seunx;
#[cfg(not(test))]
mod editor_seunx_direct;
mod editor_sorted;
pub mod editor_subscreens;
#[cfg(not(test))]
pub(crate) mod editor_subscreens_ffi;
pub mod editor_tabsx;
pub mod editor_tech;
pub mod editor_terrain;
#[cfg(not(test))]
pub(crate) mod editor_terrain_ffi;
pub mod editor_trigger;
#[cfg(not(test))]
pub(crate) mod editor_trigger_ffi;
pub mod editor_trigx;
#[cfg(not(test))]
pub(crate) mod editor_trigx_ffi;
pub mod editor_tscreen;
#[cfg(not(test))]
pub(crate) mod editor_tscreen_ffi;
pub mod editor_tsubs;
pub mod editor_unit;
#[cfg(not(test))]
pub(crate) mod editor_unit_ffi;
pub mod editor_whole;
#[cfg(not(test))]
pub(crate) mod editor_whole_ffi;
pub(crate) mod editor_world;
#[cfg(not(test))]
pub(crate) mod es_direct;
pub mod scenario_editor;
#[cfg(not(test))]
pub(crate) mod scenario_editor_ffi;
