//! The units' side of the game that is Rust so far: the unit registry behind `EEUnitHandle<T>`
//! (`include/ee/EEUnitHandle.h`, RUST_PLAN R5a.4).
//!
//! A unit handle is the unit's id; the registry maps the id to the object from `RTSPlayer::InsertUnit` to
//! `RTSUnit::FreeNode`. It is read by every thread that resolves a handle (the physics thread under the world's
//! write lock, the UI and graphics threads under its read lock) and written by whichever thread inserts a unit or
//! runs its last `Dereference`, so it is lock-free: see `registry`.
//!
//! The unit store (`store`, RUST_PLAN R5b.4 leaf 5): the units in the players' lists, by id. The world calls a decision
//! makes (a group's units as ids, goals as handles) are `host`'s; the box selection's pick over the store is `select`,
//! the active groups' Fill test and the group commands `group` and `commands`. The units stepped every tick, in their
//! order, are `order`; the smallest leaves of a unit's step (the countdowns, the power's regeneration, the camouflage)
//! are `step`, its AI step and the AI script's decision `ai`, the physics models' push and roll arithmetic `motion` and
//! their per-action step arithmetic (the turn, the speed, the pitch) `physics`; the physics tick's unit loop over the
//! stepped units' list `tick`; the classes' `Update`s as sequences of those leaves and host calls `update`, their
//! `ActionChanged`s as decisions over the unit and host operations `actions`. The players' diplomacy tables (by player
//! object) are `players`, the player's saved state and its Load/Save `player_save`, its tick and reset over that record
//! `player_tick`, its economy, improvements and other members `player`, its statistics `player_stats` and events
//! `player_events`; the turrets' turn `turret`. The goal classes moved whole are `rust_goal` (the dispatch and the
//! host) with `patrol`, `calamity`, `explore` and `unload`. The unit utilities (EEFOFindNewTargetNearOldTarget.cpp: the
//! tile rings and directions, the units on tiles, the wall lines, the placement tests) are `uu_tiles` (the pure
//! geometry) and `uu` over its host.

#[path = "unit/actions/mod.rs"]
pub mod actions;
#[path = "groups/ag/mod.rs"]
pub mod ag;
#[path = "groups/ag_destinations.rs"]
mod ag_destinations;
#[path = "groups/ag_fields.rs"]
pub mod ag_fields;
#[path = "groups/ag_host.rs"]
pub mod ag_host;
#[path = "captures/ag_sweep.rs"]
pub mod ag_sweep;
#[path = "orders/ai.rs"]
pub mod ai;
#[path = "classes/animate.rs"]
pub mod animate;
#[path = "movement/atc.rs"]
pub mod atc;
#[path = "saving/atc_save.rs"]
pub mod atc_save;
#[path = "movement/atc_views.rs"]
pub mod atc_views;
#[path = "unit/audio.rs"]
pub mod audio;
#[path = "orders/boarding.rs"]
pub mod boarding;
#[path = "goals/build.rs"]
pub mod build;
#[path = "goals/calamity.rs"]
pub mod calamity;
#[path = "goals/citizen.rs"]
pub mod citizen;
#[path = "goals/citizen_host.rs"]
pub mod citizen_host;
#[path = "classes/cls_air.rs"]
pub mod cls_air;
#[path = "classes/cls_answers.rs"]
pub mod cls_answers;
#[path = "classes/cls_building.rs"]
pub mod cls_building;
#[path = "classes/cls_carrier.rs"]
pub mod cls_carrier;
#[path = "classes/cls_carrier_host.rs"]
pub mod cls_carrier_host;
#[path = "classes/cls_condition.rs"]
pub mod cls_condition;
#[path = "classes/cls_dispatch.rs"]
pub mod cls_dispatch;
#[path = "classes/cls_host.rs"]
pub mod cls_host;
#[path = "classes/cls_level.rs"]
pub mod cls_level;
#[path = "classes/cls_level_host.rs"]
pub mod cls_level_host;
#[path = "classes/cls_move.rs"]
pub mod cls_move;
#[path = "classes/cls_move_host.rs"]
pub mod cls_move_host;
#[path = "classes/cls_status.rs"]
pub mod cls_status;
#[path = "classes/cls_status_host.rs"]
pub mod cls_status_host;
#[path = "classes/cls_transport.rs"]
pub mod cls_transport;
#[path = "orders/commands.rs"]
pub mod commands;
#[path = "unit/cu_body/mod.rs"]
pub mod cu_body;
#[path = "unit/cu_cargo/mod.rs"]
pub mod cu_cargo;
#[path = "unit/cu_dump.rs"]
pub mod cu_dump;
#[path = "unit/cu_fwd_view.rs"]
pub mod cu_fwd_view;
#[path = "unit/cu_inline.rs"]
pub mod cu_inline;
#[path = "unit/cu_life/mod.rs"]
pub mod cu_life;
#[path = "unit/cu_misc.rs"]
pub mod cu_misc;
#[path = "unit/cu_more.rs"]
pub mod cu_more;
#[path = "unit/cu_records/mod.rs"]
mod cu_records;
pub(crate) use cu_records::FinalRelease;
#[path = "unit/cu_small.rs"]
pub mod cu_small;
#[path = "unit/cu_transition.rs"]
mod cu_transition;
#[cfg(not(test))]
#[path = "unit/cu_view.rs"]
pub(crate) mod cu_view;
#[path = "unit/cu_wheel.rs"]
pub mod cu_wheel;
#[path = "unit/cu_world/mod.rs"]
pub mod cu_world;
#[path = "images/dm_body.rs"]
pub mod dm_body;
#[path = "images/dm_dop.rs"]
pub mod dm_dop;
#[path = "images/dm_group_view.rs"]
mod dm_group_view;
#[path = "images/dop_calls.rs"]
pub mod dop_calls;
#[path = "images/dop_contacts.rs"]
mod dop_contacts;
#[path = "images/dop_file.rs"]
pub mod dop_file;
#[path = "images/dop_load.rs"]
pub mod dop_load;
#[path = "images/dop_more.rs"]
pub mod dop_more;
#[path = "images/dop_records.rs"]
mod dop_records;
#[path = "images/dop_repair/mod.rs"]
pub mod dop_repair;
#[path = "images/dop_save.rs"]
pub mod dop_save;
#[path = "captures/dry.rs"]
pub mod dry;
#[path = "unit/eu_body.rs"]
pub mod eu_body;
#[path = "unit/eu_describe.rs"]
pub mod eu_describe;
#[path = "unit/eu_hit.rs"]
pub mod eu_hit;
#[path = "unit/eu_more.rs"]
pub mod eu_more;
#[path = "goals/explore/mod.rs"]
pub mod explore;
#[path = "orders/ffi.rs"]
pub mod ffi;
#[path = "players/game_over.rs"]
pub mod game_over;
#[path = "goals/gather/mod.rs"]
pub mod gather;
#[path = "goals/gather_spot.rs"]
pub mod gather_spot;
#[path = "goals/gather_world.rs"]
pub mod gather_world;
#[path = "images/ghost_body.rs"]
pub mod ghost_body;
#[path = "images/ghost_make.rs"]
pub mod ghost_make;
#[path = "images/ghost_more.rs"]
pub mod ghost_more;
#[path = "images/ghost_view.rs"]
mod ghost_view;
#[path = "goals/goal_calls.rs"]
pub mod goal_calls;
#[path = "goals/goal_obj/mod.rs"]
pub mod goal_obj;
#[path = "goals/goal_spec.rs"]
pub mod goal_spec;
#[path = "goals/goal_split.rs"]
pub mod goal_split;
#[path = "goals/goal_view.rs"]
pub(crate) mod goal_view;
#[path = "goals/goals/mod.rs"]
pub mod goals;
#[path = "unit/graphics_needed.rs"]
pub mod graphics_needed;
#[path = "groups/group.rs"]
pub mod group;
#[path = "groups/group_host.rs"]
pub mod group_host;
#[path = "groups/group_obj/mod.rs"]
pub mod group_obj;
#[cfg(test)]
#[path = "groups/group_obj_tests.rs"]
mod group_obj_tests;
#[path = "captures/group_sweep.rs"]
pub mod group_sweep;
#[path = "groups/grp_fwd_view.rs"]
mod grp_fwd_view;
#[path = "orders/hack.rs"]
pub mod hack;
#[path = "captures/header_consts.rs"]
mod header_consts;
#[path = "unit/hidden.rs"]
pub mod hidden;
#[path = "goals/host/mod.rs"]
pub mod host;
#[cfg(not(test))]
#[path = "goals/host_fwd.rs"]
pub mod host_fwd;
#[path = "players/improve.rs"]
pub mod improve;
#[path = "players/improvement.rs"]
pub mod improvement;
#[path = "classes/kinds.rs"]
pub mod kinds;
#[path = "movement/landing.rs"]
pub mod landing;
#[path = "goals/load/mod.rs"]
pub mod load;
#[path = "goals/location.rs"]
pub mod location;
#[path = "saving/map_save.rs"]
pub mod map_save;
#[path = "movement/motion.rs"]
pub mod motion;
#[path = "searches/msvc_sort.rs"]
pub mod msvc_sort;
#[path = "captures/notes/mod.rs"]
pub mod notes;
#[path = "unit/obj_fields.rs"]
pub mod obj_fields;
#[path = "saving/offline_units/mod.rs"]
pub(crate) mod offline_units;
#[path = "movement/order.rs"]
pub mod order;
#[path = "orders/order_log.rs"]
pub mod order_log;
#[path = "goals/patrol.rs"]
pub mod patrol;
#[path = "groups/patrol_group.rs"]
pub mod patrol_group;
#[path = "movement/physics.rs"]
pub mod physics;
#[path = "saving/physics_save.rs"]
pub mod physics_save;
#[path = "movement/physics_tick.rs"]
pub mod physics_tick;
#[path = "captures/pick_sweep.rs"]
pub mod pick_sweep;
#[path = "searches/placement.rs"]
pub mod placement;
#[path = "players/player/mod.rs"]
pub mod player;
#[path = "players/player_areas.rs"]
pub mod player_areas;
#[path = "players/player_body/mod.rs"]
pub mod player_body;
#[path = "players/player_civ.rs"]
pub mod player_civ;
#[path = "players/player_diplomacy.rs"]
pub mod player_diplomacy;
#[path = "players/player_econ.rs"]
pub mod player_econ;
#[path = "players/player_events.rs"]
pub mod player_events;
#[path = "players/player_kind.rs"]
pub mod player_kind;
#[path = "players/player_lists.rs"]
pub mod player_lists;
#[cfg(not(test))]
#[path = "players/player_native.rs"]
pub mod player_native;
#[path = "players/player_objects.rs"]
pub mod player_objects;
#[path = "players/player_rest.rs"]
pub mod player_rest;
#[path = "players/player_roster.rs"]
pub mod player_roster;
#[path = "players/player_save.rs"]
pub mod player_save;
#[cfg(not(test))]
#[path = "players/player_save_members.rs"]
pub mod player_save_members;
#[path = "players/player_stats.rs"]
pub mod player_stats;
#[path = "players/player_tick.rs"]
pub mod player_tick;
#[path = "players/player_units/mod.rs"]
pub mod player_units;
#[path = "players/player_upgrades.rs"]
pub mod player_upgrades;
#[path = "players/player_views.rs"]
pub mod player_views;
#[path = "players/players.rs"]
pub mod players;
#[path = "movement/pm/mod.rs"]
pub mod pm;
#[path = "movement/pm_air.rs"]
pub mod pm_air;
#[path = "movement/pm_flight.rs"]
pub mod pm_flight;
#[path = "movement/pm_ground.rs"]
pub mod pm_ground;
#[path = "movement/pm_host.rs"]
pub mod pm_host;
#[path = "captures/pm_note.rs"]
pub mod pm_note;
#[cfg(test)]
#[path = "movement/pm_tests.rs"]
mod pm_tests;
#[path = "orders/rally.rs"]
pub mod rally;
#[path = "unit/rec.rs"]
pub mod rec;
#[path = "orders/research.rs"]
pub mod research;
#[path = "players/rts_player_save.rs"]
pub mod rts_player_save;
#[path = "goals/rust_goal/mod.rs"]
pub mod rust_goal;
#[path = "saving/save_prim.rs"]
pub mod save_prim;
#[path = "classes/script.rs"]
pub mod script;
#[path = "orders/select.rs"]
pub mod select;
#[path = "orders/selection.rs"]
pub mod selection;
#[path = "sight/sight.rs"]
pub mod sight;
#[path = "sight/sight_host.rs"]
pub mod sight_host;
#[path = "players/stats.rs"]
pub mod stats;
#[path = "unit/step.rs"]
pub mod step;
#[path = "unit/store.rs"]
pub mod store;
#[path = "captures/sweep_game.rs"]
pub mod sweep_game;
#[path = "saving/sync_checksum.rs"]
pub mod sync_checksum;
#[path = "players/tech_cases.rs"]
pub mod tech_cases;
#[path = "movement/tick.rs"]
pub mod tick;
#[cfg(not(test))]
#[path = "driver/tick_driver.rs"]
pub mod tick_driver;
#[path = "sight/tile_sight.rs"]
pub mod tile_sight;
#[path = "sight/tile_sight_host.rs"]
pub mod tile_sight_host;
#[path = "saving/town_save.rs"]
pub mod town_save;
#[path = "players/town_split.rs"]
pub mod town_split;
#[path = "unit/turret.rs"]
pub mod turret;
#[path = "unit/u12a_small.rs"]
pub mod u12a_small;
#[path = "orders/uai_cond.rs"]
pub mod uai_cond;
#[path = "orders/uai_fwd_view.rs"]
mod uai_fwd_view;
#[path = "classes/uc_anim.rs"]
pub mod uc_anim;
#[path = "classes/uc_body/mod.rs"]
pub mod uc_body;
#[path = "classes/uc_class.rs"]
pub mod uc_class;
#[path = "classes/uc_create/mod.rs"]
pub mod uc_create;
#[cfg(not(test))]
#[path = "classes/uc_host_fwd.rs"]
pub(crate) mod uc_host_fwd;
#[path = "classes/uc_is.rs"]
pub mod uc_is;
#[cfg(test)]
#[path = "classes/uc_mock.rs"]
mod uc_mock;
#[path = "classes/uc_produce.rs"]
pub mod uc_produce;
#[path = "classes/uc_rest.rs"]
pub mod uc_rest;
#[path = "classes/uc_view.rs"]
pub(crate) mod uc_view;
#[path = "classes/uca_air.rs"]
pub mod uca_air;
#[path = "classes/ucb_gate.rs"]
pub mod ucb_gate;
#[path = "classes/ucb_release.rs"]
pub mod ucb_release;
#[path = "captures/ucbd_note.rs"]
pub mod ucbd_note;
#[path = "classes/ucg_ground.rs"]
pub mod ucg_ground;
#[path = "classes/ucg_sea.rs"]
pub mod ucg_sea;
#[path = "classes/uck_dispatch.rs"]
pub mod uck_dispatch;
#[path = "classes/uck_kinds.rs"]
pub mod uck_kinds;
#[cfg(not(test))]
#[path = "classes/ucn_noted.rs"]
pub mod ucn_noted;
#[path = "classes/ucp_people.rs"]
pub mod ucp_people;
#[path = "classes/ucs_impact.rs"]
pub mod ucs_impact;
#[path = "classes/ucs_shots.rs"]
pub mod ucs_shots;
#[path = "classes/ucx_transports.rs"]
pub mod ucx_transports;
#[path = "goals/uh_body.rs"]
pub mod uh_body;
#[path = "unit/unit_bulk.rs"]
pub mod unit_bulk;
#[path = "unit/unit_calls.rs"]
pub mod unit_calls;
#[path = "classes/unit_class_fields.rs"]
pub mod unit_class_fields;
#[path = "unit/unit_fields.rs"]
pub mod unit_fields;
/// (its export is declared in ee/RTSUnit.h; its imports are ee_render's)
#[path = "saving/unit_file.rs"]
pub mod unit_file;
#[path = "unit/unit_geom.rs"]
pub mod unit_geom;
#[path = "saving/unit_load.rs"]
pub mod unit_load;
#[path = "unit/unit_queries.rs"]
pub(crate) mod unit_queries;
pub use unit_queries::UnitMembership;
#[path = "groups/shared_formations.rs"]
pub mod shared_formations;
#[path = "saving/unit_save.rs"]
pub mod unit_save;
#[path = "saving/unit_save_views.rs"]
pub mod unit_save_views;
#[path = "captures/unit_sweep.rs"]
pub mod unit_sweep;
#[path = "goals/unload.rs"]
pub mod unload;
#[path = "classes/upd_entry.rs"]
pub mod upd_entry;
#[path = "classes/update.rs"]
pub mod update;
#[path = "classes/update_steps.rs"]
mod update_steps;
#[path = "classes/update_views.rs"]
pub mod update_views;
#[path = "players/upgrade_media.rs"]
pub mod upgrade_media;
#[path = "saving/us_check.rs"]
pub mod us_check;
#[path = "saving/us_fill.rs"]
pub mod us_fill;
#[path = "searches/uu/mod.rs"]
pub mod uu;
#[path = "searches/uu_adapt.rs"]
pub mod uu_adapt;
#[path = "searches/uu_body/mod.rs"]
pub mod uu_body;
#[path = "searches/uu_cases.rs"]
pub mod uu_cases;
#[path = "searches/uu_cloak.rs"]
pub mod uu_cloak;
#[path = "searches/uu_direct.rs"]
pub mod uu_direct;
#[path = "searches/uu_ffi/mod.rs"]
pub mod uu_ffi;
#[path = "searches/uu_fill.rs"]
pub mod uu_fill;
#[path = "searches/uu_gather_tree.rs"]
pub mod uu_gather_tree;
#[path = "searches/uu_host.rs"]
pub mod uu_host;
#[path = "searches/uu_line.rs"]
pub mod uu_line;
#[path = "captures/uu_note.rs"]
pub mod uu_note;
#[path = "searches/uu_place.rs"]
pub mod uu_place;
#[path = "searches/uu_reads.rs"]
pub mod uu_reads;
#[path = "searches/uu_search.rs"]
pub mod uu_search;
#[path = "searches/uu_spots.rs"]
pub mod uu_spots;
#[cfg(test)]
#[path = "searches/uu_tests.rs"]
mod uu_tests;
#[path = "searches/uu_tiles.rs"]
pub mod uu_tiles;
#[path = "searches/uu_world/mod.rs"]
pub mod uu_world;
#[path = "searches/uu_world_ops.rs"]
pub mod uu_world_ops;
#[cfg(test)]
#[path = "searches/uu_world_tests.rs"]
mod uu_world_tests;
#[path = "goals/waypoints.rs"]
pub mod waypoints;
#[path = "goals/world.rs"]
pub mod world;
#[path = "saving/world_save/mod.rs"]
pub mod world_save;
