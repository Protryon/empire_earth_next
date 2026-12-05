//! The game's functions the simulation calls: a table ee_game fills and registers at startup (`register`), in
//! place of the link-time imports of ee_game's symbols this crate had (an `extern "C" {}` block per caller). A
//! simulation call before the registration panics: a missing function is a compile error in the table's literal
//! (crates/ee_game/src/sim_host.rs), never an unresolved symbol.
//!
//! The fields keep the C ABI of the functions they name (ee_game's former exports); their safety is the
//! function's own: `unsafe` where the function is.

#![allow(clippy::type_complexity)]

use std::ffi::{c_char, c_void};
use std::os::raw::{c_long, c_ulong};
use std::sync::OnceLock;

#[cfg(not(test))]
use crate::cp::place_game::{EeCpPlaceCtx, EeCpPlaceIo};
use crate::records::EeAreaEffectList;
use crate::scenario::entry::{EeScenarioStreamContext, EeScenarioTextContext};
use crate::scenario::host::EeScenarioTiles;
use crate::tech::area_effect::EeCxxAreaEffect;
#[cfg(not(test))]
use crate::units::group_host::EeUnitsGroupIo;
use ee_base::math::types::{Ge3DPoint, GeOrientation, GeTransformation};

/// The game's functions (each field names the symbol it replaced).
pub struct GameHost {
    pub ee_ai_next_host: unsafe extern "C" fn(i32, *mut c_void, i64, i64, i64, *mut c_void) -> i64,
    /// The operations on the game's objects (EECPNextUnits.cpp).
    pub ee_ai_units_host_cpp: unsafe extern "C" fn(i32, *mut c_void, i64, i64, i64, *mut c_void) -> i64,
    /// 0: the terrain mesh's `GetIsSpaceMap()`; 1: complex unit `unit`'s `mPlanetID`, given its land continent
    /// (`EEGetLandContinentOf`, with the original's trace) when 0 (EEAIContinentManager.cpp)
    pub ee_astar_cm_unit_host: unsafe extern "C" fn(i32, u64) -> u32,
    /// `EEAfterLoad(fixup)` (ee_game path_host.rs).
    pub ee_path_after_load: extern "C" fn(extern "C" fn()),
    /// `EEAfterLoadLast(f)` (ee_game path_host.rs)
    pub ee_path_after_load_last: extern "C" fn(extern "C" fn()),
    /// The animal table's reads (EEPlayer.cpp; `EEAnimal::sTable` is C++): `EE_CP_ANIMAL_*` of `v`.
    pub ee_cp_animal_host: extern "C" fn(i32, u64) -> u64,
    /// `EEMedia::LoadMedia()` / `UnloadMedia()` (ee_game preload_media.rs: its header declares it)
    pub ee_media_load: unsafe extern "C" fn(*mut std::ffi::c_void, bool) -> std::os::raw::c_long,
    /// The operations whose callee is still C++ (EEPlayer.cpp; the player's, the placement's and the centres' left)
    #[cfg(not(test))]
    pub ee_cp_player_host: unsafe extern "C" fn(*const EeCpPlaceCtx, i32, u64, u64, *mut EeCpPlaceIo) -> i64,
    pub ee_cp_engine_sees_all: extern "C" fn(*mut c_void) -> bool,
    pub ee_cp_engine_fills_garrison: extern "C" fn(*mut c_void) -> bool,
    pub ee_gamecpp_wonder_enough: extern "C" fn(usize) -> bool,
    pub ee_gamecpp_tech_obj_obsolete: extern "C" fn(*mut c_void) -> bool,
    pub ee_gamecpp_tech_obj_get: extern "C" fn(*mut c_void, c_long) -> *mut c_void,
    pub ee_screens_civm_has_power: extern "C" fn(usize, c_long) -> bool,
    pub ee_screens_ae_radius: extern "C" fn(usize) -> f32,
    pub ee_screens_ae_recount: extern "C" fn(usize, f32),
    pub ee_screens_ae_level: extern "C" fn(usize) -> i64,
    pub ee_gamecpp_tech_tree_player: extern "C" fn(*mut c_void) -> *mut c_void,
    pub ee_screens_aem_has_area_effect: extern "C" fn(c_long, c_long, c_long, c_long) -> bool,
    pub ee_screens_aem_template_radius: extern "C" fn(std::os::raw::c_ulong) -> f32,
    pub ee_scenariocpp_entry: unsafe extern "C" fn(u32, *mut c_void, i64, i64) -> i64,
    pub ee_scenariocpp_host_read: unsafe extern "C" fn(*mut c_void, u32, i32, i32, i32, i32) -> i64,
    pub ee_scenariocpp_host_players: unsafe extern "C" fn(*mut c_void, i32, bool, i32, bool, *const i32, usize, u32),
    pub ee_scenariocpp_host_write: unsafe extern "C" fn(*mut c_void, u32, c_long, i64, i64, i64),
    pub ee_scenariocpp_host_tiles: unsafe extern "C" fn(*mut c_void, u32, i32, i32, i32, *mut EeScenarioTiles),
    pub ee_scenariocpp_host_world: unsafe extern "C" fn(*mut c_void, u32, *const i64) -> i64,
    pub ee_scenariocpp_world_cu: unsafe extern "C" fn(*mut c_void, u32, *const i64) -> i64,
    pub ee_scenariocpp_world_class: unsafe extern "C" fn(*mut c_void, u32, *const i64) -> i64,
    pub ee_scenariocpp_world_read: unsafe extern "C" fn(*mut c_void, u32, *const i64) -> i64,
    pub ee_scenariocpp_world_y: unsafe extern "C" fn(*mut c_void, u32, *const i64) -> i64,
    pub ee_scenariocpp_world_object: unsafe extern "C" fn(*mut c_void, u32, *const i64) -> i64,
    pub ee_scenariocpp_world_create: unsafe extern "C" fn(*mut c_void, u32, *const i64) -> i64,
    pub ee_scenariocpp_world_atom: unsafe extern "C" fn(*mut c_void, u32, *const i64) -> i64,
    pub ee_scenariocpp_host_object:
        unsafe extern "C" fn(*mut c_void, i32) -> *const crate::scenario::fields::EeScenarioObjectFields,
    pub ee_scenariocpp_stream_io:
        unsafe extern "C" fn(*mut EeScenarioStreamContext, u32, u32, c_ulong, *mut c_void) -> i32,
    pub ee_scenariocpp_list_op:
        unsafe extern "C" fn(*mut c_void, u32, u32, usize, *mut c_void, *const c_char) -> *mut c_void,
    pub ee_scenariocpp_round_op: unsafe extern "C" fn(*mut c_void, u32, i64, i64, f32) -> i64,
    pub ee_scenariocpp_text_op: unsafe extern "C" fn(
        *mut EeScenarioTextContext,
        u32,
        u32,
        c_long,
        *mut c_void,
        *const c_char,
        *const c_char,
    ) -> *mut c_void,
    pub ee_screenscpp_aec_media_at: extern "C" fn(u64) -> usize,
    pub ee_screenscpp_civh_variant_factor: extern "C" fn(i64) -> f32,
    pub ee_screenscpp_civl_open: extern "C" fn(usize) -> i32,
    pub ee_screenscpp_civl_length: extern "C" fn(usize, *mut c_ulong) -> i32,
    pub ee_gamecpp_tech_node_set_button: extern "C" fn(*mut c_void, c_ulong),
    pub ee_screens_ui_post: unsafe extern "C" fn(*const c_void, u32, *mut c_void, *mut c_void) -> c_long,
    pub ee_units_upgrade_call: unsafe extern "C" fn(i32, *mut c_void, c_long, *mut c_void) -> u64,
    /// One read (`EE_SCENARIO_CAP_*`; EEScenarioCapture.cpp).
    pub ee_scenariocpp_capture: unsafe extern "C" fn(u32, *const c_void, i64, i64) -> i64,
    /// One float read.
    pub ee_scenariocpp_capture_f: unsafe extern "C" fn(u32, *const c_void) -> f64,
    pub ee_contagion_world: unsafe extern "C" fn(u32, u64, u64, u64, f32, *mut c_void) -> i64,
    pub ee_units_cls_cond_host: unsafe extern "C" fn(i32, u64, u64, i64, i64, *mut c_void) -> i64,
    pub ee_units_dm_host: unsafe extern "C" fn(i32, u64, i64, i64) -> i64,
    pub ee_units_dop_host: unsafe extern "C" fn(i32, *mut c_void, u64, i64, i64) -> i64,
    /// (eu_more.rs's statements too: units round 14 merged `ee_units_eum_host` into it)
    pub ee_units_eu_host: unsafe extern "C" fn(i32, *mut c_void, u64, i64, i64) -> i64,
    pub ee_units_game_over_host: unsafe extern "C" fn(i32, i64, i64) -> i64,
    pub ee_units_ghost_host: unsafe extern "C" fn(i32, *mut c_void, u64, i64, i64) -> i64,
    #[cfg(not(test))]
    pub ee_units_group_host: unsafe extern "C" fn(i32, u64, u64, i64, i64, *mut EeUnitsGroupIo) -> i64,
    /// The maps' and terrain meshes' questions (ee_game gamecpp unit_map.rs; `map` 0: the world's)
    pub ee_units_map_mesh_q: extern "C" fn(u64, u32, std::os::raw::c_ulong, std::os::raw::c_ulong) -> i64,
    pub ee_units_map_mesh_z: extern "C" fn(u64, f32, f32) -> f32,
    pub ee_units_map_ground_point: unsafe extern "C" fn(u64, *const f32, *mut f32),
    pub ee_units_map_closest_tile: unsafe extern "C" fn(u64, *const f32, *mut c_long, *mut c_long) -> u64,
    /// The calamity manager's and the weather's answers (ee_game gamecpp unit_map.rs)
    pub ee_units_g_calamity_active: extern "C" fn(c_long) -> bool,
    pub ee_units_g_calamity_class: extern "C" fn(std::os::raw::c_ulong) -> *mut c_void,
    pub ee_units_g_calamity_media: extern "C" fn(*mut c_void, std::os::raw::c_ulong, bool),
    pub ee_units_g_calamity_create: extern "C" fn(
        i32,
        std::os::raw::c_ulong,
        std::os::raw::c_ulong,
        std::os::raw::c_ulong,
        c_long,
        c_long,
        std::os::raw::c_ulong,
    ) -> bool,
    pub ee_gamecpp_calamity_class_place:
        extern "C" fn(*mut c_void, *mut c_void, std::os::raw::c_ulong, std::os::raw::c_ulong),
    pub ee_gamecpp_play_for_local: extern "C" fn(*mut c_void, *mut c_void) -> std::os::raw::c_ulong,
    pub ee_gamecpp_civ_add_upgrades: extern "C" fn(*mut c_void, *const u32, usize, c_long, bool),
    pub ee_gamecpp_tech_obj_cost: extern "C" fn(*mut c_void, c_long, c_long, f32) -> c_long,
    pub ee_rts_player_unit: extern "C" fn(*mut c_void, std::os::raw::c_ulong) -> *mut c_void,
    pub ee_units_g_in_storm: extern "C" fn(c_long, c_long) -> bool,
    /// The decals (gamecpp effect_host.rs), the map's sight (map_more.rs)
    pub ee_gamecpp_fx_place_impact_decal: extern "C" fn(*mut c_void, *const Ge3DPoint),
    pub ee_gamecpp_fx_place_track_decal: extern "C" fn(*mut c_void),
    pub ee_gamecpp_mx_sight: extern "C" fn(*mut c_void, *mut c_void, f32, f32, f32, bool, bool),
    pub ee_units_map_mesh_handle: extern "C" fn(u64) -> u64,
    pub ee_units_mesh_handle_z: extern "C" fn(u64, std::os::raw::c_ulong, std::os::raw::c_ulong, bool, f32) -> f32,
    pub ee_gamecpp_map_raised_corners:
        extern "C" fn(*mut c_void, std::os::raw::c_ulong, std::os::raw::c_ulong) -> c_long,
    pub ee_gamecpp_map_tile_flat: extern "C" fn(*mut c_void, std::os::raw::c_ulong, std::os::raw::c_ulong) -> bool,
    pub ee_gamecpp_map_terrain_pitch: extern "C" fn(*mut c_void, *const GeTransformation) -> f32,
    pub ee_gamecpp_map_terrain_roll: extern "C" fn(*mut c_void, *const GeTransformation) -> f32,
    pub ee_gamecpp_map_tile_location: extern "C" fn(*mut c_void, c_long, c_long, *mut Ge3DPoint) -> bool,
    pub ee_gamecpp_map_clear_runs: extern "C" fn(*mut c_void),
    pub ee_gamecpp_map_area_outlines: unsafe extern "C" fn(*mut c_void, *const c_void, *const u16, usize),
    pub ee_screens_ae_dereference: extern "C" fn(*mut EeCxxAreaEffect),
    pub ee_screens_ael_add: extern "C" fn(*mut EeAreaEffectList, *mut EeCxxAreaEffect),
    pub ee_screens_ael_clear: extern "C" fn(*mut EeAreaEffectList),
    pub ee_screens_ael_assign: extern "C" fn(*mut EeAreaEffectList, *const EeAreaEffectList),
    pub ee_screens_ae_checksum: extern "C" fn(*mut EeCxxAreaEffect) -> c_long,
    pub ee_screens_ae_dump: unsafe extern "C" fn(*mut EeCxxAreaEffect, *mut c_void),
    pub ee_screens_ae_removed_from: extern "C" fn(usize, usize),
    pub ee_screens_ael_keep_strongest: extern "C" fn(usize),
    /// `EEWorld::ActivateUnit`, `DeactivateUnit`, `ResortUnit` (gamecpp)
    pub ee_gamecpp_world_activate: extern "C" fn(*mut c_void),
    pub ee_gamecpp_world_deactivate: extern "C" fn(*mut c_void),
    pub ee_gamecpp_world_resort: extern "C" fn(*mut c_void),
    pub ee_gamecpp_world_clear_ghosts: extern "C" fn(*mut c_void),
    pub ee_gamecpp_state_doppelganger_push: extern "C" fn(*mut c_void),
    pub ee_gamecpp_tile_add_doppelganger: unsafe extern "C" fn(*mut c_void, *mut c_void),
    pub ee_gamecpp_tile_remove_image: extern "C" fn(*mut c_void, *mut c_void),
    pub ee_gamecpp_find_loaded_ghost_unit: extern "C" fn(std::os::raw::c_ulong) -> *mut c_void,
    /// `EEPhysics`' unit kind swap (physics.rs)
    pub ee_physics_unit_swap_kind: extern "C" fn(*mut c_void, *mut c_void) -> c_long,
    /// `RTSUnit::Invalidate`, `RTSPlayer::KillUnit` (rts)
    pub ee_app_camera_unit: extern "C" fn(u32) -> u32,
    pub ee_rts_unit_invalidate: extern "C" fn(*mut c_void),
    pub ee_rts_player_kill_unit: extern "C" fn(*mut c_void, *mut c_void, bool),
    /// `EEWorld::ReleaseResourceUser` (delta -1), `AddResourceUser` (+1) (gamecpp world.rs)
    pub ee_gamecpp_world_resource_users: extern "C" fn(*mut c_void, *mut c_void, i32) -> std::os::raw::c_ulong,
    /// the minimap's unit move and sight cell count (gamecpp minimap.rs)
    pub ee_gamecpp_minimap_move_unit: extern "C" fn(*mut c_void, *mut c_void, c_long, c_long, c_long, c_long),
    pub ee_gamecpp_minimap_count_cell: extern "C" fn(*mut c_void, c_long, c_long, bool),
    /// the area-effect list's modifiers, a new area effect of the manager (screens)
    pub ee_screens_ael_apply_modifiers: extern "C" fn(*mut c_void, c_long, *const c_long, *mut c_long, *mut c_void),
    pub ee_screens_aem_create: extern "C" fn(usize, u64, usize) -> usize,
    /// the camera's units cleared (gamecpp camera_io.rs), a doppelganger's minimap dot (gamecpp minimap.rs)
    pub ee_screenscpp_camera_clear_unit_a: extern "C" fn(),
    pub ee_screenscpp_camera_clear_unit_b: extern "C" fn(),
    pub ee_gamecpp_minimap_doppelganger: extern "C" fn(*mut c_void, *mut c_void, c_long, c_long, bool, bool),
    /// `gUserInterface`'s once-only icon bar post (screens ui_objects_ffi.rs; its record is the class's only base)
    pub ee_screens_ui_post_icon_bar_once: unsafe extern "C" fn(*mut c_void),
    /// the area-effect list's dirty mark (screens), a player's pending unit (rts units.rs), the physics' unit
    /// swap queue (physics.rs)
    pub ee_screens_ael_mark_dirty: extern "C" fn(*mut c_void),
    pub ee_rts_player_pending_unit: extern "C" fn(*mut c_void, std::os::raw::c_ulong) -> *mut c_void,
    pub ee_physics_queue_unit_swap: extern "C" fn(*mut c_void, *mut c_void, *mut c_void),
    /// `gEEAIRegionSize` (a `long&`: the path manager's member, ee_game global_objects.rs)
    /// `RTSWorld::FlushQueuedPlacements` (rts world)
    pub ee_rts_world_flush_queued_placements: unsafe extern "C" fn(*mut c_void),
    pub ee_rts_tile_remove_unit: unsafe extern "C" fn(*mut c_void, *mut c_void),
    pub ee_rts_world_unit: unsafe extern "C" fn(*mut c_void, std::os::raw::c_ulong) -> *mut c_void,
    pub ee_rts_eeplayer_add_pending_units: unsafe extern "C" fn(*mut c_void, *mut c_void, bool, bool),
    pub ee_gamecpp_tech_obj_unit_class: extern "C" fn(*mut c_void, std::os::raw::c_ulong) -> c_long,
    pub ee_ge_pm_set_model: unsafe extern "C" fn(*mut *mut c_void, *mut c_void),
    pub ee_rts_minimap_ping: unsafe extern "C" fn(*mut c_void, *const [f32; 2]),
    pub ee_screens_aem_find:
        extern "C" fn(*mut c_void, c_long, f32, f32, std::os::raw::c_ulong, bool, *mut c_void) -> *mut c_void,
    pub ee_units_snd_get: extern "C" fn(std::os::raw::c_ulong) -> *mut c_void,
    pub ee_units_snd_media: unsafe extern "C" fn(*mut c_void, bool) -> c_long,
    pub ee_units_snd_play: unsafe extern "C" fn(*mut c_void, f32, f32, f32) -> c_long,
    pub ee_units_snd_volume: unsafe extern "C" fn(*const c_void) -> f32,
    pub ee_units_snd_play_sample: unsafe extern "C" fn(*const c_void, f32, f32, f32, bool, bool),
    pub ee_units_snd_play_node: unsafe extern "C" fn(*const c_void, f32, f32, f32) -> *mut c_void,
    pub ee_units_snd_node_op: unsafe extern "C" fn(*mut c_void, i32, f32, f32, f32) -> i64,
    pub ee_units_fx_media: unsafe extern "C" fn(*mut c_void, bool),
    pub ee_units_media_get: extern "C" fn(std::os::raw::c_ulong) -> *mut c_void,
    pub ee_units_media_load: unsafe extern "C" fn(*mut c_void, bool) -> c_long,
    pub ee_units_btn_get: extern "C" fn(c_long) -> *mut c_void,
    pub ee_units_btn_acquire: extern "C" fn(c_long, bool),
    pub ee_gfx_orbital_update: unsafe extern "C" fn(*mut f32, f32, f32),
    pub ee_units_gobj_model: unsafe extern "C" fn(*const c_void, usize) -> *mut c_void,
    pub ee_units_gobj_main_model: unsafe extern "C" fn(*const c_void) -> *mut c_void,
    pub ee_units_gobj_sound: unsafe extern "C" fn(*const c_void, i32, usize) -> *mut c_void,
    pub ee_units_gobj_tag_points: unsafe extern "C" fn(*const c_void, usize) -> *mut c_void,
    pub ee_units_gobj_find_tags: unsafe extern "C" fn(*const c_void, usize, c_long) -> *mut c_void,
    pub ee_units_gobj_vec_len: unsafe extern "C" fn(*const c_void, i32) -> usize,
    pub ee_units_gemod_parent: unsafe extern "C" fn(*const c_void) -> *mut c_void,
    pub ee_units_gemod_frame_count: unsafe extern "C" fn(*const c_void) -> c_ulong,
    pub ee_gfx_tag_point: unsafe extern "C" fn(*const c_void, c_ulong, *const [[f32; 4]; 4], *const f32, *mut [f32; 3]),
    pub ee_gfx_tag_offset: unsafe extern "C" fn(*const c_void, c_ulong, *const f32, *mut [f32; 3]),
    pub ee_gfx_tags_scale: unsafe extern "C" fn(*mut GeTransformation, f32),
    pub ee_preload_find_turret_part: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_ulong) -> i32,
    /// `EECPNextClassName(key)` (`op` 0) or `EECPNextTechName(key)` (1) into `text` -> its length; `EEGameLogLine`
    /// of the NUL-ended `text` (2) (ee_game game_log.rs)
    pub ee_units_order_log_host: unsafe extern "C" fn(u8, i64, *mut u8, usize) -> usize,
    pub ee_units_player_body_host: unsafe extern "C" fn(i32, *mut c_void, u64, i64, i64, *mut c_void) -> i64,
    pub ee_game_log_income: extern "C" fn(u64, c_long, c_long),
    pub ee_gamecpp_civ_reapply: extern "C" fn(*mut c_void, *mut c_void) -> c_long,
    pub ee_rts_player_repair_pointers: extern "C" fn(*mut c_void, c_ulong, c_ulong) -> c_long,
    pub ee_screens_cb_set_blinking: extern "C" fn(bool) -> c_long,
    pub ee_gamecpp_db_button_release: extern "C" fn(*mut c_void) -> c_long,
    pub ee_gamecpp_db_button_acquire: extern "C" fn(*mut c_void) -> c_long,
    pub ee_rts_player_checksum: extern "C" fn(*mut c_void, *mut c_void),
    pub ee_rts_player_add_unit: extern "C" fn(*mut c_void, *mut c_void, bool),
    pub ee_game_log_unit_lost: extern "C" fn(u64, u64),
    pub ee_rts_physics_random_range: unsafe extern "C" fn(*mut c_void, c_long, c_long) -> c_long,
    pub ee_gamecpp_civ_load: extern "C" fn(*mut c_void, c_ulong, c_ulong, *mut c_void) -> c_long,
    pub ee_gamecpp_civ_save: extern "C" fn(*mut c_void, *mut c_void) -> c_long,
    #[allow(non_snake_case)]
    pub EEPlayerUnitOperation:
        unsafe extern "C" fn(*mut c_void, i32, u32, *mut crate::units::player_save::EeUnitsPlayerSaveIo) -> i32,
    pub ee_rts_player_save_units: extern "C" fn(*mut c_void, c_ulong, c_ulong, *mut c_void) -> c_long,
    pub ee_screens_ui_in_scenario_editor: extern "C" fn() -> bool,
    pub ee_units_pm_host_collision: extern "C" fn(u8) -> u32,
    pub ee_units_pm_host_is_edge_tile: extern "C" fn(i32, i32) -> u8,
    pub ee_units_pm_host_ground_point: extern "C" fn(f32, f32, f32, *mut f32),
    pub ee_units_pm_host_terrain_tilt: extern "C" fn(*const f32, u8) -> f32,
    pub ee_units_pm_host_carrier: extern "C" fn(i32, u64, i32, *mut f32, *mut f32) -> u64,
    pub ee_units_pm_host_edge_plane: extern "C" fn(i32) -> *const f32,
    pub ee_units_pm_host_mesh: extern "C" fn(i32, f32, f32) -> f32,
    pub ee_units_pm_host_effect: extern "C" fn(i32, u64, *mut f32),
    pub ee_gamecpp_map_place_on_ground: extern "C" fn(*mut c_void),
    /// the virtual `LoadMedia` / `UnloadMedia` of a node or an epoch (ee_game tech_tree objects.rs)
    pub ee_gamecpp_tech_obj_media: extern "C" fn(*mut c_void, *mut c_void, bool),
    /// the virtual `GetBuildTime` of a node or an epoch (as above)
    pub ee_gamecpp_tech_obj_build_time: extern "C" fn(*mut c_void) -> c_long,
    pub ee_app_sight_open_tile: extern "C" fn(u32, *const c_void, *const c_void, c_long, c_long, c_ulong),
    pub ee_app_sight_open_circle: extern "C" fn(u32, *const c_void, f32, f32, f32, f32, f32, c_ulong),
    pub ee_app_sight_close: extern "C" fn(),
    pub ee_rts_player_remove_killed_units: extern "C" fn(*mut c_void),
    pub ee_rts_world_add_unit_entry: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void),
    pub ee_units_uh_host: unsafe extern "C" fn(i32, u64, u64, i64, i64, *mut f32) -> i64,
    pub ee_ge_t_save: unsafe extern "C" fn(*const GeTransformation, *mut c_void) -> c_long,
    pub ee_ge_t_load: unsafe extern "C" fn(*mut GeTransformation, *mut c_void) -> c_long,
    pub ee_ge_3d_point_save: unsafe extern "C" fn(*const Ge3DPoint, *mut c_void) -> c_long,
    pub ee_ge_3d_point_load: unsafe extern "C" fn(*mut Ge3DPoint, *mut c_void) -> c_long,
    pub ee_ge_orientation_save: unsafe extern "C" fn(*const GeOrientation, *mut c_void) -> c_long,
    pub ee_ge_orientation_load: unsafe extern "C" fn(*mut GeOrientation, *mut c_void) -> c_long,
    pub ee_units_upgrade_host: unsafe extern "C" fn(i32, *mut c_void, *mut c_void, *mut c_void) -> c_long,
    pub ee_screens_aem_template_media: extern "C" fn(usize, u64, bool),
    /// a fresh `std::vector<U2DPoint<long> >` (a body's local list), and its end
    pub ee_units_uu_host_tiles_new: unsafe extern "C" fn() -> *mut c_void,
    pub ee_units_uu_host_tiles_delete: unsafe extern "C" fn(*mut c_void),
    /// a fresh `std::vector<EEUnit*>`, and its end
    pub ee_units_uu_host_units_new: unsafe extern "C" fn() -> *mut c_void,
    pub ee_units_uu_host_units_delete: unsafe extern "C" fn(*mut c_void),
    pub ee_units_uu_host_set_transformation: unsafe extern "C" fn(u64, *const f32),
    pub ee_units_uu_host_units_len: unsafe extern "C" fn(*const c_void) -> u32,
    pub ee_units_uu_host_units_get: unsafe extern "C" fn(*const c_void, *mut u64),
    pub ee_units_uu_host_units_set: unsafe extern "C" fn(*mut c_void, *const u64, u32),
    pub ee_units_uu_host_world: unsafe extern "C" fn(i32, u64, u64, u64, i32, i32, f32) -> u64,
    /// EEComplexUnit.cpp: the context's unit's physical model intersecting the candidate's
    pub ee_units_cgq_intersects: unsafe extern "C" fn(*mut c_void, u64, *const [f32; 6], i32, u32, f32) -> i32,
    pub ee_units_cu_host: unsafe extern "C" fn(i32, *mut c_void, u64, i64, i64, *mut [f32; 4]) -> i64,
    /// `EECalamityClass::CanCastAt` (gamecpp calamity_objects.rs)
    pub ee_gamecpp_calamity_class_can_cast: unsafe extern "C" fn(
        *mut c_void,
        *mut c_void,
        *const [f32; 3],
        std::os::raw::c_ulong,
        std::os::raw::c_ulong,
        bool,
        *mut c_void,
    ) -> c_long,
    pub ee_gamecpp_calamity_class_random_location: unsafe extern "C" fn(*mut c_void, *const [f32; 3], *mut [f32; 3]),
    pub ee_units_uu_host_sound_view: unsafe extern "C" fn(i32, *const [f32; 3], *mut [f32; 4]) -> f32,
    pub ee_units_gobj_point: unsafe extern "C" fn(*const c_void, bool, *mut [f32; 3]),
    pub ee_units_gobj_turret_part: unsafe extern "C" fn(*const c_void, usize, *mut [f32; 3], *mut [[f32; 4]; 4]),
    pub ee_units_gemod_box_top: unsafe extern "C" fn(*const c_void, c_ulong, *mut [f32; 3]),
    pub ee_units_gemod_box_transform_top_z: unsafe extern "C" fn(*const c_void, c_ulong, *const [[f32; 4]; 4]) -> f32,
    pub ee_units_gemod_internal_transform: unsafe extern "C" fn(*const c_void, c_ulong, *mut [[f32; 4]; 4]),
    pub ee_units_gemod_tag_point: unsafe extern "C" fn(*const c_void, c_ulong, c_ulong, *mut [f32; 3]),
    pub ee_ge_color_load: unsafe extern "C" fn(*mut [f32; 3], *mut c_void) -> c_long,
    pub ee_ge_color_save: unsafe extern "C" fn(*const [f32; 3], *mut c_void) -> c_long,
    /// the class host (EEUnitClass.cpp)
    pub ee_units_uc_host: unsafe extern "C" fn(i32, *mut c_void, *mut c_void, u64, i64, i64, *mut [f32; 4]) -> i64,
    pub ee_units_ub_host: unsafe extern "C" fn(i32, u64, u64, i64, i64, i64, *mut [f32; 4]) -> i64,
    pub ee_units_uu_host_tiles_set: unsafe extern "C" fn(*mut c_void, *const [c_long; 2], u32),
    // the game's globals (ee_game gamecpp globals.rs, global_objects.rs): their addresses
    /// `gFreeCamera`
    pub g_free_camera: fn() -> *mut bool,
    /// `gSightUpdatesEnabled`
    pub g_sight_updates_enabled: fn() -> *mut bool,
    /// `gGhostUnitsChanged`
    pub g_ghost_units_changed: fn() -> *mut bool,
    /// `gCameraFollowing`
    pub g_camera_following: fn() -> *mut bool,
    /// `gMiniMap`
    pub g_mini_map: fn() -> *mut *mut c_void,
    /// `gDataPreLoading`
    pub g_data_preloading: fn() -> *mut *mut c_void,
    /// `gUserInterface`
    pub g_user_interface: fn() -> *mut *mut c_void,
    /// `gAEManager` (the object)
    pub g_ae_manager: fn() -> *mut u8,
    /// `gEEAIRegionSize` (a `long&`: the path manager's member)
    pub g_ai_region_size: fn() -> *const c_long,
}

static HOST: OnceLock<&'static GameHost> = OnceLock::new();

/// Registers the game's table (once, at startup; a second call with another table panics).
pub fn register(host: &'static GameHost) {
    let now = HOST.get_or_init(|| host);
    assert!(std::ptr::eq(*now, host), "ee_sim::host::register: a second game table");
}

/// The registered table.
#[inline]
pub fn game() -> &'static GameHost {
    HOST.get().expect("ee_sim: the game's table is not registered (ee_sim::host::register)")
}
