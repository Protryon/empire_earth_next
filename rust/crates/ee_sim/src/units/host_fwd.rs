//! The unit hosts' statements whose callee has a Rust body now (the units' lane, round 21): `ee_units_cu_host`'s,
//! `ee_units_eu_host`'s, the sight host's, the doppelganger hosts' and the ghost host's cases (EEComplexUnit.cpp)
//! that only called a Rust export (the area-effect lists, the world's activation queue, the physics' draws, the
//! world table, the civilization powers, the effects, the combat world bodies) are answered here before the C++
//! host is asked; their cases left the hosts' switches. Each answer is the original statement on the same objects.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]
#![deny(unreachable_patterns, non_snake_case)]

use std::os::raw::{c_long, c_ulong, c_void};
use std::ptr::null_mut;

use crate::units::cu_body::*;
use crate::units::cu_cargo::*;
use crate::units::cu_dump::*;
use crate::units::cu_life::*;
use crate::units::cu_misc::*;
use crate::units::cu_small::*;
use crate::units::cu_world::*;
use crate::units::eu_body::*;
use crate::units::eu_more::*;
use crate::world::heads::{COMPLEX_UNIT_FIELDS, RTS_UNIT_FIELDS, UNIT_FIELDS};
use crate::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};

/// The game's exports these statements call (ee_game, declared in its header; absent from a test binary, as this
/// module is)
/// cbindgen:ignore
pub(crate) mod sys {
    use std::os::raw::{c_long, c_ulong, c_void};
    extern "C" {
        /// The maps' and terrain meshes' questions (ee_game gamecpp unit_map.rs; `map` 0: the world's)
        #[link_name = "ee_units_map_mesh_q"]
        pub(crate) fn map_mesh_q(map: u64, what: u32, x: std::os::raw::c_ulong, y: std::os::raw::c_ulong) -> i64;
        #[link_name = "ee_units_map_mesh_z"]
        pub(crate) fn map_mesh_z(map: u64, x: f32, y: f32) -> f32;
        #[link_name = "ee_units_map_ground_point"]
        pub(crate) fn map_ground_point(map: u64, point: *const f32, out: *mut f32);
        #[link_name = "ee_units_map_closest_tile"]
        pub(crate) fn map_closest_tile(map: u64, point: *const f32, x: *mut c_long, y: *mut c_long) -> u64;
        /// The calamity manager's and the weather's answers (ee_game gamecpp unit_map.rs)
        #[link_name = "ee_units_g_calamity_active"]
        pub(crate) fn g_calamity_active(class_enum: c_long) -> bool;
        #[link_name = "ee_units_g_calamity_class"]
        pub(crate) fn g_calamity_class(class_enum: std::os::raw::c_ulong) -> *mut c_void;
        #[link_name = "ee_units_g_calamity_media"]
        pub(crate) fn g_calamity_media(player: *mut c_void, class_enum: std::os::raw::c_ulong, load: bool);
        #[link_name = "ee_units_g_calamity_create"]
        pub(crate) fn g_calamity_create(
            kind: i32,
            class_enum: std::os::raw::c_ulong,
            caster_id: std::os::raw::c_ulong,
            target_id: std::os::raw::c_ulong,
            x: c_long,
            y: c_long,
            player: std::os::raw::c_ulong,
        ) -> bool;
        #[link_name = "ee_gamecpp_calamity_class_place"]
        pub(crate) fn gamecpp_calamity_class_place(
            class: *mut c_void,
            unit: *mut c_void,
            x: std::os::raw::c_ulong,
            y: std::os::raw::c_ulong,
        );
        #[link_name = "ee_gamecpp_play_for_local"]
        pub(crate) fn gamecpp_play_for_local(player: *mut c_void, sound: *mut c_void) -> std::os::raw::c_ulong;
        #[link_name = "ee_gamecpp_civ_add_upgrades"]
        pub(crate) fn gamecpp_civ_add_upgrades(
            civ: *mut c_void,
            items: *const u32,
            count: usize,
            player: c_long,
            flag: bool,
        );
        #[link_name = "ee_gamecpp_tech_obj_cost"]
        pub(crate) fn gamecpp_tech_obj_cost(
            node: *mut c_void,
            resource: c_long,
            unit_class: c_long,
            scale: f32,
        ) -> c_long;
        #[link_name = "ee_rts_player_unit"]
        pub(crate) fn rts_player_unit(player: *mut c_void, id: std::os::raw::c_ulong) -> *mut c_void;
        #[link_name = "ee_units_g_in_storm"]
        pub(crate) fn g_in_storm(x: c_long, y: c_long) -> bool;
        /// The decals (gamecpp effect_host.rs), the map's sight (map_more.rs)
        #[link_name = "ee_gamecpp_fx_place_impact_decal"]
        pub(crate) fn gamecpp_fx_place_impact_decal(unit: *mut c_void, at: *const f32);
        #[link_name = "ee_gamecpp_fx_place_track_decal"]
        pub(crate) fn gamecpp_fx_place_track_decal(unit: *mut c_void);
        #[link_name = "ee_gamecpp_mx_sight"]
        pub(crate) fn gamecpp_mx_sight(
            map: *mut c_void,
            player: *mut c_void,
            x: f32,
            y: f32,
            radius: f32,
            shared: bool,
            add: bool,
        );
        #[link_name = "ee_units_map_mesh_handle"]
        pub(crate) fn map_mesh_handle(map: u64) -> u64;
        #[link_name = "ee_units_mesh_handle_z"]
        pub(crate) fn mesh_handle_z(
            mesh: u64,
            x: std::os::raw::c_ulong,
            y: std::os::raw::c_ulong,
            set: bool,
            z: f32,
        ) -> f32;
        /// `EECalamityClass::CanCastAt` (gamecpp calamity_objects.rs)
        #[link_name = "ee_gamecpp_calamity_class_can_cast"]
        pub(crate) fn gamecpp_calamity_class_can_cast(
            class: *mut c_void,
            unit: *mut c_void,
            at: *const [f32; 3],
            x: std::os::raw::c_ulong,
            y: std::os::raw::c_ulong,
            check: bool,
            target: *mut c_void,
        ) -> c_long;
        #[link_name = "ee_gamecpp_map_raised_corners"]
        pub(crate) fn gamecpp_map_raised_corners(
            map: *mut c_void,
            x: std::os::raw::c_ulong,
            y: std::os::raw::c_ulong,
        ) -> c_long;
        #[link_name = "ee_gamecpp_map_tile_flat"]
        pub(crate) fn gamecpp_map_tile_flat(
            map: *mut c_void,
            x: std::os::raw::c_ulong,
            y: std::os::raw::c_ulong,
        ) -> bool;
        #[link_name = "ee_gamecpp_map_terrain_pitch"]
        pub(crate) fn gamecpp_map_terrain_pitch(map: *mut c_void, t: *const [[f32; 4]; 4]) -> f32;
        #[link_name = "ee_gamecpp_map_terrain_roll"]
        pub(crate) fn gamecpp_map_terrain_roll(map: *mut c_void, t: *const [[f32; 4]; 4]) -> f32;
        #[link_name = "ee_gamecpp_map_tile_location"]
        pub(crate) fn gamecpp_map_tile_location(map: *mut c_void, x: c_long, y: c_long, out: *mut f32) -> bool;
        #[link_name = "ee_gamecpp_map_clear_runs"]
        pub(crate) fn gamecpp_map_clear_runs(map: *mut c_void);
        #[link_name = "ee_gamecpp_map_area_outlines"]
        pub(crate) fn gamecpp_map_area_outlines(
            map: *mut c_void,
            areas: *const c_void,
            continents: *const u16,
            count: usize,
        );
        #[link_name = "ee_screens_ae_dereference"]
        pub(super) fn screens_ae_dereference(effect: *mut c_void);
        #[link_name = "ee_screens_ael_add"]
        pub(super) fn screens_ael_add(list: *mut c_void, effect: *mut c_void);
        #[link_name = "ee_screens_ael_clear"]
        pub(super) fn screens_ael_clear(list: *mut c_void);
        #[link_name = "ee_screens_ael_assign"]
        pub(super) fn screens_ael_assign(list: *mut c_void, other: *const c_void);
        #[link_name = "ee_screens_ae_checksum"]
        pub(super) fn screens_ae_checksum(effect: *mut c_void) -> c_long;
        #[link_name = "ee_screens_ae_dump"]
        pub(super) fn screens_ae_dump(effect: *mut c_void, file: *mut c_void);
        #[link_name = "ee_screens_ae_removed_from"]
        pub(super) fn screens_ae_removed_from(effect: usize, unit: usize);
        #[link_name = "ee_screens_ae_radius"]
        pub(super) fn screens_ae_radius(effect: usize) -> f32;
        #[link_name = "ee_screens_ael_keep_strongest"]
        pub(super) fn screens_ael_keep_strongest(list: usize);
        /// `EECivPowersManager::HasPower(player, id)` (screens civ_manager_ffi.rs)
        #[link_name = "ee_screens_civm_has_power"]
        pub(super) fn screens_civm_has_power(player: usize, id: c_long) -> bool;
        /// `EEWorld::ActivateUnit`, `DeactivateUnit`, `ResortUnit` (gamecpp)
        #[link_name = "ee_gamecpp_world_activate"]
        pub(super) fn gamecpp_world_activate(cx: *mut c_void);
        #[link_name = "ee_gamecpp_world_deactivate"]
        pub(super) fn gamecpp_world_deactivate(cx: *mut c_void);
        #[link_name = "ee_gamecpp_world_resort"]
        pub(super) fn gamecpp_world_resort(u: *mut c_void);
        #[link_name = "ee_gamecpp_world_clear_ghosts"]
        pub(super) fn gamecpp_world_clear_ghosts(w: *mut c_void);
        #[link_name = "ee_gamecpp_state_doppelganger_push"]
        pub(super) fn gamecpp_state_doppelganger_push(doppelganger: *mut c_void);
        #[link_name = "ee_gamecpp_tile_add_doppelganger"]
        pub(super) fn gamecpp_tile_add_doppelganger(tile: *mut c_void, dop: *mut c_void);
        #[link_name = "ee_gamecpp_tile_remove_image"]
        pub(super) fn gamecpp_tile_remove_image(tile: *mut c_void, image: *mut c_void);
        #[link_name = "ee_gamecpp_find_loaded_ghost_unit"]
        pub(crate) fn gamecpp_find_loaded_ghost_unit(id: std::os::raw::c_ulong) -> *mut c_void;
        /// `EEPhysics`' unit kind swap (physics.rs)
        #[link_name = "ee_physics_unit_swap_kind"]
        pub(super) fn physics_unit_swap_kind(p: *mut c_void, unit: *mut c_void) -> c_long;
        /// `RTSUnit::Invalidate`, `RTSPlayer::KillUnit` (rts)
        #[link_name = "ee_app_camera_unit"]
        pub(super) fn app_camera_unit(slot: u32) -> u32;
        #[link_name = "ee_rts_unit_invalidate"]
        pub(super) fn rts_unit_invalidate(unit: *mut c_void);
        #[link_name = "ee_rts_player_kill_unit"]
        pub(crate) fn rts_player_kill_unit(player: *mut c_void, unit: *mut c_void, force: bool);
        /// `EEWorld::ReleaseResourceUser` (delta -1), `AddResourceUser` (+1) (gamecpp world.rs)
        #[link_name = "ee_gamecpp_world_resource_users"]
        pub(super) fn gamecpp_world_resource_users(w: *mut c_void, u: *mut c_void, delta: i32)
            -> std::os::raw::c_ulong;
        /// the minimap's unit move and sight cell count (gamecpp minimap.rs)
        #[link_name = "ee_gamecpp_minimap_move_unit"]
        pub(crate) fn gamecpp_minimap_move_unit(
            mm: *mut c_void,
            unit: *mut c_void,
            ox: c_long,
            oy: c_long,
            x: c_long,
            y: c_long,
        );
        #[link_name = "ee_gamecpp_minimap_count_cell"]
        pub(super) fn gamecpp_minimap_count_cell(mm: *mut c_void, x: c_long, y: c_long, on: bool);
        /// the area-effect list's modifiers, a new area effect of the manager (screens)
        #[link_name = "ee_screens_ael_apply_modifiers"]
        pub(crate) fn screens_ael_apply_modifiers(
            list: *mut c_void,
            kind: c_long,
            value: *const c_long,
            out: *mut c_long,
            unit: *mut c_void,
        );
        #[link_name = "ee_screens_aem_create"]
        pub(super) fn screens_aem_create(manager: usize, index: u64, unit: usize) -> usize;
        /// the camera's units cleared (gamecpp camera_io.rs), a doppelganger's minimap dot (gamecpp minimap.rs)
        #[link_name = "ee_screenscpp_camera_clear_unit_a"]
        pub(super) fn screenscpp_camera_clear_unit_a();
        #[link_name = "ee_screenscpp_camera_clear_unit_b"]
        pub(super) fn screenscpp_camera_clear_unit_b();
        #[link_name = "ee_gamecpp_minimap_doppelganger"]
        pub(super) fn gamecpp_minimap_doppelganger(
            mm: *mut c_void,
            d: *mut c_void,
            x: c_long,
            y: c_long,
            wall: bool,
            add: bool,
        );
        /// the game's globals (ee_game gamecpp globals.rs, global_objects.rs: the C++ symbols)
        #[cfg_attr(windows, link_name = "?gFreeCamera@@3_NA")]
        #[cfg_attr(not(windows), link_name = "gFreeCamera")]
        pub(super) static mut FREE_CAMERA: bool;
        #[cfg_attr(windows, link_name = "?gSightUpdatesEnabled@@3_NA")]
        #[cfg_attr(not(windows), link_name = "gSightUpdatesEnabled")]
        pub(super) static mut SIGHT_UPDATES: bool;
        #[cfg_attr(windows, link_name = "?gGhostUnitsChanged@@3_NA")]
        #[cfg_attr(not(windows), link_name = "gGhostUnitsChanged")]
        pub(super) static mut GHOST_UNITS_CHANGED: bool;
        #[cfg_attr(windows, link_name = "?gMiniMap@@3PEAVEEMiniMap@@EA")]
        #[cfg_attr(not(windows), link_name = "gMiniMap")]
        pub(super) static mut MINIMAP: *mut c_void;
        #[cfg_attr(windows, link_name = "?gAEManager@@3VEEAEManager@@A")]
        #[cfg_attr(not(windows), link_name = "gAEManager")]
        pub(crate) static mut AE_MANAGER: u8;
        #[cfg_attr(windows, link_name = "?gDataPreLoading@@3PEAVEEDataPreLoading@@EA")]
        #[cfg_attr(not(windows), link_name = "gDataPreLoading")]
        pub(super) static mut DATA_PRELOADING: *mut c_void;
        #[cfg_attr(windows, link_name = "?gUserInterface@@3PEAVEEUserInterface@@EA")]
        #[cfg_attr(not(windows), link_name = "gUserInterface")]
        pub(super) static mut USER_INTERFACE: *mut c_void;
        /// `gUserInterface`'s once-only icon bar post (screens ui_objects_ffi.rs; its record is the class's only base)
        #[link_name = "ee_screens_ui_post_icon_bar_once"]
        pub(crate) fn screens_ui_post_icon_bar_once(rec: *mut c_void);
        /// the area-effect list's dirty mark (screens), a player's pending unit (rts units.rs), the physics' unit
        /// swap queue (physics.rs)
        #[link_name = "ee_screens_ael_mark_dirty"]
        pub(super) fn screens_ael_mark_dirty(list: *mut c_void);
        #[link_name = "ee_rts_player_pending_unit"]
        pub(super) fn rts_player_pending_unit(player: *mut c_void, index: std::os::raw::c_ulong) -> *mut c_void;
        #[link_name = "ee_physics_queue_unit_swap"]
        pub(super) fn physics_queue_unit_swap(p: *mut c_void, old: *mut c_void, new: *mut c_void);
        /// `gEEAIRegionSize` (a `long&`: the path manager's member, ee_game global_objects.rs)
        /// `RTSWorld::FlushQueuedPlacements` (rts world)
        #[link_name = "ee_rts_world_flush_queued_placements"]
        pub(super) fn rts_world_flush_queued_placements(world: *mut c_void);
        #[link_name = "ee_rts_tile_remove_unit"]
        pub(crate) fn rts_tile_remove_unit(tile: *mut c_void, unit: *mut c_void);
        #[link_name = "ee_rts_world_unit"]
        pub(crate) fn rts_world_unit(world: *mut c_void, id: std::os::raw::c_ulong) -> *mut c_void;
        #[link_name = "ee_rts_eeplayer_add_pending_units"]
        pub(crate) fn rts_eeplayer_add_pending_units(
            player: *mut c_void,
            group_lists: *mut c_void,
            keep_id: bool,
            release_pending: bool,
        );
        #[link_name = "ee_gamecpp_tech_obj_unit_class"]
        pub(crate) fn gamecpp_tech_obj_unit_class(tech: *mut c_void, index: std::os::raw::c_ulong) -> c_long;
        #[link_name = "ee_ge_pm_set_model"]
        pub(crate) fn ge_pm_set_model(slot: *mut *mut c_void, model: *mut c_void);
        #[link_name = "ee_rts_minimap_ping"]
        pub(crate) fn rts_minimap_ping(map: *mut c_void, point: *const [f32; 2]);
        #[link_name = "ee_screens_aem_find"]
        pub(crate) fn screens_aem_find(
            manager: *mut c_void,
            kind: c_long,
            x: f32,
            y: f32,
            player: std::os::raw::c_ulong,
            enemy: bool,
            ignore: *mut c_void,
        ) -> *mut c_void;
        #[link_name = "ee_gamecpp_calamity_class_random_location"]
        pub(crate) fn gamecpp_calamity_class_random_location(
            kl: *mut c_void,
            center: *const [f32; 3],
            out: *mut [f32; 3],
        );
        #[cfg_attr(windows, link_name = "?gCameraFollowing@@3_NA")]
        #[cfg_attr(not(windows), link_name = "gCameraFollowing")]
        pub(crate) static mut CAMERA_FOLLOWING: bool;
        #[link_name = "ee_units_snd_get"]
        pub(crate) fn snd_get(index: std::os::raw::c_ulong) -> *mut c_void;
        #[link_name = "ee_units_snd_media"]
        pub(crate) fn snd_media(sound: *mut c_void, load: bool) -> c_long;
        #[link_name = "ee_units_snd_play"]
        pub(crate) fn snd_play(sound: *mut c_void, vol: f32, pan: f32, pitch: f32) -> c_long;
        #[link_name = "ee_units_snd_volume"]
        pub(crate) fn snd_volume(sound: *const c_void) -> f32;
        #[link_name = "ee_units_snd_play_sample"]
        pub(crate) fn snd_play_sample(
            sound: *const c_void,
            vol: f32,
            pan: f32,
            pitch: f32,
            use_sound_vol: bool,
            use_sound_looping: bool,
        );
        #[link_name = "ee_units_snd_play_node"]
        pub(crate) fn snd_play_node(sound: *const c_void, vol: f32, pan: f32, pitch: f32) -> *mut c_void;
        #[link_name = "ee_units_snd_node_op"]
        pub(crate) fn snd_node_op(node: *mut c_void, op: i32, f0: f32, f1: f32, f2: f32) -> i64;
        #[link_name = "ee_units_fx_media"]
        pub(crate) fn fx_media(effect: *mut c_void, load: bool);
        #[link_name = "ee_units_media_get"]
        pub(crate) fn media_get(index: std::os::raw::c_ulong) -> *mut c_void;
        #[link_name = "ee_units_media_load"]
        pub(crate) fn media_load(media: *mut c_void, load: bool) -> c_long;
        #[link_name = "ee_units_btn_get"]
        pub(crate) fn btn_get(index: c_long) -> *mut c_void;
        #[link_name = "ee_units_btn_acquire"]
        pub(crate) fn btn_acquire(index: c_long, acquire: bool);
        #[link_name = "ee_units_upgrade_call"]
        pub(crate) fn upgrade_call(op: i32, upgrade: *mut c_void, arg: c_long, value: *mut c_void) -> u64;
        #[link_name = "ee_gfx_orbital_update"]
        pub(crate) fn gfx_orbital_update(angle: *mut f32, speed: f32, dt: f32);
        #[link_name = "ee_units_uu_host_sound_view"]
        pub(crate) fn uu_host_sound_view(which: i32, location: *const [f32; 3], out: *mut [f32; 4]) -> f32;
        #[link_name = "ee_units_gobj_model"]
        pub(crate) fn gobj_model(gobj: *const c_void, anim: usize) -> *mut c_void;
        #[link_name = "ee_units_gobj_main_model"]
        pub(crate) fn gobj_main_model(gobj: *const c_void) -> *mut c_void;
        #[link_name = "ee_units_gobj_sound"]
        pub(crate) fn gobj_sound(gobj: *const c_void, which: i32, anim: usize) -> *mut c_void;
        #[link_name = "ee_units_gobj_tag_points"]
        pub(crate) fn gobj_tag_points(gobj: *const c_void, anim: usize) -> *mut c_void;
        #[link_name = "ee_units_gobj_find_tags"]
        pub(crate) fn gobj_find_tags(gobj: *const c_void, part: usize, kind: c_long) -> *mut c_void;
        #[link_name = "ee_units_gobj_point"]
        pub(crate) fn gobj_point(gobj: *const c_void, top: bool, out: *mut [f32; 3]);
        #[link_name = "ee_units_gobj_vec_len"]
        pub(crate) fn gobj_vec_len(gobj: *const c_void, which: i32) -> usize;
        #[link_name = "ee_units_gobj_turret_part"]
        pub(crate) fn gobj_turret_part(gobj: *const c_void, idx: usize, pos: *mut [f32; 3], xform: *mut [[f32; 4]; 4]);
        #[link_name = "ee_units_gemod_box_top"]
        pub(crate) fn gemod_box_top(model: *const c_void, frame: c_ulong, out: *mut [f32; 3]);
        #[link_name = "ee_units_gemod_box_transform_top_z"]
        pub(crate) fn gemod_box_transform_top_z(model: *const c_void, frame: c_ulong, t: *const [[f32; 4]; 4]) -> f32;
        #[link_name = "ee_units_gemod_internal_transform"]
        pub(crate) fn gemod_internal_transform(model: *const c_void, frame: c_ulong, out: *mut [[f32; 4]; 4]);
        #[link_name = "ee_units_gemod_parent"]
        pub(crate) fn gemod_parent(model: *const c_void) -> *mut c_void;
        #[link_name = "ee_units_gemod_frame_count"]
        pub(crate) fn gemod_frame_count(model: *const c_void) -> c_ulong;
        #[link_name = "ee_units_gemod_tag_point"]
        pub(crate) fn gemod_tag_point(model: *const c_void, idx: c_ulong, frame: c_ulong, out: *mut [f32; 3]);
        #[link_name = "ee_gfx_tag_point"]
        pub(crate) fn gfx_tag_point(
            tag: *const c_void,
            frame: c_ulong,
            t: *const [[f32; 4]; 4],
            scale: *const f32,
            out: *mut [f32; 3],
        );
        #[link_name = "ee_gfx_tag_offset"]
        pub(crate) fn gfx_tag_offset(tag: *const c_void, frame: c_ulong, scale: *const f32, out: *mut [f32; 3]);
        #[link_name = "ee_gfx_tags_scale"]
        pub(crate) fn gfx_tags_scale(t: *mut [[f32; 4]; 4], scale: f32);
        #[link_name = "ee_preload_find_turret_part"]
        pub(crate) fn preload_find_turret_part(gobj: *const c_void, model: *const c_void, out: *mut c_ulong) -> bool;
        #[cfg_attr(windows, link_name = "?gEEAIRegionSize@@3AEAJEA")]
        #[cfg_attr(not(windows), link_name = "gEEAIRegionSize")]
        pub(super) static mut REGION_SIZE: *const c_long;
    }
}

/// The mesh questions' codes (ee_game gamecpp unit_map.rs `EE_UNITS_MAP_Q_*`)
pub(crate) const MAP_Q_SPACE_MAP: u32 = 0;
pub(crate) const MAP_Q_VALID_TILE: u32 = 1;
pub(crate) const MAP_Q_SPACE_TILE: u32 = 2;
pub(crate) const MAP_Q_REFERENCE_TILE: u32 = 3;
pub(crate) const MAP_Q_DEREFERENCE_TILE: u32 = 4;
pub(crate) const MAP_Q_Z_BITS: u32 = 5;

/// `EETagPoint` layout (ee/EEGraphicObject.h).
#[repr(C)]
pub(crate) struct TagPoint {
    pub model: *mut c_void,
    pub index: c_ulong,
}

/// `EETagPointList` layout (ee/EEGraphicObject.h).
#[repr(C)]
pub(crate) struct TagList {
    pub data: *mut *mut TagPoint,
    pub size: usize,
    pub _cap: usize,
}

thread_local! {
    /// `cu_more.rs`'s shared locals (EEComplexUnit.cpp's `sCuMoreTransformation`, `sCuMorePoint`, `sCuMoreVector`).
    static CUM_XFORM: std::cell::Cell<ee_base::math::types::GeTransformation> =
        const { std::cell::Cell::new(ee_base::math::types::GeTransformation::IDENTITY) };
    static CUM_POINT: std::cell::Cell<[f32; 3]> = const { std::cell::Cell::new([0.0; 3]) };
    static CUM_VECTOR: std::cell::Cell<[f32; 3]> = const { std::cell::Cell::new([0.0; 3]) };
}

/// `unit->mStats->mModel` (`EEModel*`).
///
/// # Safety
/// `unit` is a live `EEUnit*` with non-null `mStats`.
pub(crate) unsafe fn unit_stats_model(unit: u64) -> *mut c_void {
    // SAFETY: live unit and its stats links
    unsafe {
        (*at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks>(
            (*uf(unit)).mStats as u64,
            crate::world::layout::layout().stats_links as usize,
        ))
        .mModel
        .cast()
    }
}

/// `gPhysics->GetTickSeconds()`.
pub(crate) fn tick_seconds() -> f32 {
    // SAFETY: simulation thread read of live world
    let t = unsafe { crate::world::WorldRead::begin() };
    crate::world::WorldView::global(&t).and_then(|w| w.physics()).map_or(0.0, |p| crate::world_field!(p, mTickSeconds))
}

/// `player->mTechnologies->mCurrentEpoch`.
///
/// # Safety
/// `player` is a live `EEPlayer*`.
pub(crate) unsafe fn player_epoch(player: u64) -> c_long {
    // SAFETY: live player and its tech tree
    let t = unsafe { crate::world::WorldRead::begin() };
    unsafe { crate::world::view::PlayerView::of(&t, player) }
        .and_then(|p| p.tech_tree())
        .map_or(0, |tt| tt.current_epoch() as c_long)
}

/// `EEGetRules().Epoch(epoch).mHighTechTools`
pub(crate) fn epoch_high_tech_tools(epoch: c_long) -> i64 {
    // SAFETY: game rules singleton live
    let rules = unsafe { (*ee_data::ffi::ee_data_rules_game()).rules() };
    if rules.epochs.is_empty() {
        return 0;
    }
    let idx = (epoch.max(0) as usize).min(rules.epochs.len() - 1);
    i64::from(rules.epochs[idx].high_tech_tools)
}

/// `EESoundObject::Get(EEGetRules().Epoch(epoch).mRemovalSound)` (`thunder == false`)
/// or `mRemovalThunder` (`thunder == true`).
pub(crate) fn epoch_sound(epoch: c_long, thunder: bool) -> u64 {
    // SAFETY: game rules singleton live
    let rules = unsafe { (*ee_data::ffi::ee_data_rules_game()).rules() };
    let id = if rules.epochs.is_empty() {
        let none = ee_data::rules::epoch_none();
        if thunder {
            none.mRemovalThunder
        } else {
            none.mRemovalSound
        }
    } else {
        let idx = (epoch.max(0) as usize).min(rules.epochs.len() - 1);
        let e = &rules.epochs[idx];
        (if thunder { e.removal_thunder } else { e.removal_sound }) as c_long
    };
    // SAFETY: snd_get bounds-checks id
    unsafe { sys::snd_get(id as c_ulong) as u64 }
}

/// `EEPlayer::SetUnitClassMedia` / `UnloadUnitClassMedia` / `LoadUnitClassButtons` / `UnloadUnitClassButtons`:
/// looks up `player->mUnitClassUpgrades[unit_type]` (if in bounds) and calls `EEUnitClassUpgrade::Media`.
///
/// # Safety
/// `player` is a live `EEPlayer*`.
pub unsafe fn player_class_media(player: u64, unit_type: c_long, media_op: i32) {
    let idx = unit_type as c_ulong as usize;
    // SAFETY: player live, mUnitClassUpgrades is a std::vector<EEUnitClassUpgrade*>
    unsafe {
        let upg = crate::units::player_upgrades::at(player, idx);
        if upg != 0 {
            sys::upgrade_call(8, p(upg), media_op as c_long, p(player));
        }
    }
}

/// `EEUnitClassUpgrade::Media(EE_UNITS_UPGRADE_MEDIA_SET, slot, NULL, value)`.
///
/// # Safety
/// `upgrade` is a live `EEUnitClassUpgrade*`.
pub(crate) unsafe fn upgrade_set_media(upgrade: u64, slot: usize, value: u64) {
    // SAFETY: the caller's contract
    unsafe {
        sys::upgrade_call(0, p(upgrade), slot as c_long, p(value));
    }
}

/// `gWorld.mMap->mTerrainMesh->GetIsSpaceMap()`
pub(crate) fn is_space_map() -> i64 {
    // SAFETY: the world's live map
    unsafe { sys::map_mesh_q(0, MAP_Q_SPACE_MAP, 0, 0) }
}

/// A question of the world's mesh at tile (x, y), each a C `long` the C++ statement widened to `unsigned long`
pub(crate) fn world_mesh_q(what: u32, x: i64, y: i64) -> i64 {
    // SAFETY: the world's live map
    unsafe { sys::map_mesh_q(0, what, x as c_long as c_ulong, y as c_long as c_ulong) }
}

/// `ee_gamecpp_player_add_event(&player->mEvents, player, x, y, from, kind, text, false)`
///
/// # Safety
/// A live player.
pub(crate) unsafe fn add_event(
    player: u64,
    x: c_long,
    y: c_long,
    from: (c_long, c_long),
    kind: c_long,
    text: c_long,
) -> i64 {
    // SAFETY: the caller's contract (no list before the events' host is registered: nothing to add to)
    unsafe { crate::units::player_events::player_add_from(player, (x, y), from, kind, text) };
    0
}

/// No source location (`AddEvent`'s -10000, -10000)
pub(crate) const NO_SOURCE: (c_long, c_long) = (-10000, -10000);

/// `gWorld.mMap` (0: none)
pub(crate) fn world_map() -> u64 {
    // SAFETY: the simulation thread's read of the live world
    let t = unsafe { crate::world::WorldRead::begin() };
    crate::world::WorldView::global(&t).and_then(|w| w.map()).map_or(0, |m| m.handle())
}

pub(crate) fn p(h: u64) -> *mut c_void {
    h as usize as *mut c_void
}

/// `gFreeCamera`, `gSightUpdatesEnabled`, `gMiniMap` (the game's globals)
pub(crate) fn free_camera() -> i64 {
    // SAFETY: a plain global the game thread writes only between ticks
    i64::from(unsafe { std::ptr::addr_of!(sys::FREE_CAMERA).read() })
}
fn sight_updates() -> i64 {
    // SAFETY: as above
    i64::from(unsafe { std::ptr::addr_of!(sys::SIGHT_UPDATES).read() })
}
pub(crate) fn minimap() -> *mut c_void {
    // SAFETY: as above
    unsafe { std::ptr::addr_of!(sys::MINIMAP).read() }
}
pub(crate) fn user_interface() -> *mut c_void {
    // SAFETY: a plain global the game thread writes only at startup/shutdown
    unsafe { std::ptr::addr_of!(sys::USER_INTERFACE).read() }
}

/// A goal's `Call(op, a, b)` (goal_obj.rs)
///
/// # Safety
/// `goal` a live goal, the handles live or 0.
unsafe fn goal_call(op: i32, goal: u64, a: u64, b: u64) -> i64 {
    // SAFETY: the caller's contract
    unsafe { crate::units::goal_obj::ee_units_goal_call(op, goal as usize as *const _, a, b, null_mut()) }
}

/// `EERustGoalCast(goal, kind)`: the goal when it is of the kind, else 0
///
/// # Safety
/// `goal` a live goal or 0.
unsafe fn goal_cast(goal: u64, kind: crate::unit_ids::EEUnitGoalKind) -> u64 {
    // SAFETY: the caller's contract
    if goal != 0 && unsafe { crate::units::goal_obj::goal_kind_at(goal as usize) } == kind as u8 {
        goal
    } else {
        0
    }
}

pub(crate) fn at<T>(object: u64, offset: usize) -> *mut T {
    (object as usize + offset) as *mut T
}

pub(crate) fn rts(unit: u64) -> *mut EeUnitsRtsUnitFields {
    at(unit, RTS_UNIT_FIELDS)
}

pub(crate) fn uf(unit: u64) -> *mut EeUnitsUnitFields {
    at(unit, UNIT_FIELDS)
}

pub(crate) fn cx(unit: u64) -> *mut EeUnitsComplexUnitFields {
    at(unit, COMPLEX_UNIT_FIELDS)
}

/// `EEUnitClassOfKind<kind>(class)`: returns `class` if its category has bit `kind`, else 0.
///
/// # Safety
/// `class` is 0 or a live `EEUnitClass*`.
pub(crate) unsafe fn class_of_kind(class: u64, kind: u64) -> u64 {
    if class == 0 {
        return 0;
    }
    // SAFETY: the caller's contract
    let cat = unsafe {
        (*at::<crate::world::unit_class_fields::EeUnitsUnitClassFields>(
            class,
            crate::world::layout::layout().unit_class_fields as usize,
        ))
        .mCategory
    } as usize;
    if cat < crate::units::kinds::EE_UNIT_CLASS_KINDS.len() && crate::units::kinds::EE_UNIT_CLASS_KINDS[cat] & kind != 0
    {
        class
    } else {
        0
    }
}

/// `gUnitClassTable[index]` (0 for none).
pub(crate) fn class_at(index: usize) -> u64 {
    // SAFETY: the simulation thread's read of the class table
    let t = unsafe { crate::world::WorldRead::begin() };
    crate::world::view::ClassView::by_index(&t, index).map_or(0, |k| k.handle())
}

/// `EEComplexUnit::mPhysicalModel.GetLocation()` as a 4x4 matrix.
///
/// # Safety
/// `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn unit_transform(unit: u64) -> [[f32; 4]; 4] {
    // SAFETY: the caller's contract
    unsafe { *at::<[[f32; 4]; 4]>(unit, crate::world::layout::layout().complex_location as usize) }
}

/// `EEUnitStoreMoved(&unit->mPhysicalModel)`.
///
/// # Safety
/// `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn unit_store_moved(unit: u64) {
    // SAFETY: the caller's contract
    unsafe {
        if (*rts(unit)).mInUnitStore {
            let loc = unit_location(unit);
            crate::units::ffi::ee_units_store_set_location(
                (*rts(unit)).mUnitID as u32,
                unit,
                loc[0].to_bits(),
                loc[1].to_bits(),
                loc[2].to_bits(),
            );
        }
    }
}

/// `unit->mPhysicalModel.SetLocation(m)`.
///
/// # Safety
/// `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn set_unit_transform(unit: u64, m: [[f32; 4]; 4]) {
    // SAFETY: the caller's contract
    unsafe {
        *at::<[[f32; 4]; 4]>(unit, crate::world::layout::layout().complex_location as usize) = m;
        unit_store_moved(unit);
    }
}

/// `unit->mPhysicalModel.SetLocationXY(x, y)`.
///
/// # Safety
/// `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn set_unit_location_xy(unit: u64, x: f32, y: f32) {
    // SAFETY: the caller's contract
    unsafe {
        let m = &mut *at::<[[f32; 4]; 4]>(unit, crate::world::layout::layout().complex_location as usize);
        m[0][3] = x;
        m[1][3] = y;
        unit_store_moved(unit);
    }
}

/// `unit->mPhysicalModel.SetLocationXYZ(x, y, z)`.
///
/// # Safety
/// `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn set_unit_location_xyz(unit: u64, x: f32, y: f32, z: f32) {
    // SAFETY: the caller's contract
    unsafe {
        let m = &mut *at::<[[f32; 4]; 4]>(unit, crate::world::layout::layout().complex_location as usize);
        m[0][3] = x;
        m[1][3] = y;
        m[2][3] = z;
        unit_store_moved(unit);
    }
}

/// `unit->mPhysicalModel.SetModel(model)`.
///
/// # Safety
/// `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn set_unit_pm_model(unit: u64, model: *mut c_void) {
    // SAFETY: the caller's contract (mModel immediately follows the 64-byte mLocation in GEPhysicalModel)
    unsafe {
        sys::ge_pm_set_model(at(unit, crate::world::layout::layout().complex_location as usize + 64), model);
    }
}

/// `unit->mPhysicalModel.GetModel()`.
///
/// # Safety
/// `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn unit_pm_model(unit: u64) -> *mut c_void {
    // SAFETY: the caller's contract
    unsafe { *at::<*mut c_void>(unit, crate::world::layout::layout().complex_location as usize + 64) }
}

/// `unit->mPhysicalModel.GetScale()` / `SetScale(s)`.
///
/// # Safety
/// `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn unit_scale(unit: u64) -> f32 {
    // SAFETY: the caller's contract
    unsafe { *at::<f32>(unit, crate::world::layout::layout().complex_scale as usize) }
}
/// # Safety
/// `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn set_unit_scale(unit: u64, s: f32) {
    // SAFETY: the caller's contract
    unsafe { *at::<f32>(unit, crate::world::layout::layout().complex_scale as usize) = s };
}

/// `unit->mPhysicalModel.GetFrame()` / `SetFrame(frame)`.
///
/// # Safety
/// `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn unit_frame(unit: u64) -> c_ulong {
    // SAFETY: the caller's contract
    unsafe { *at::<c_ulong>(unit, crate::world::layout::layout().complex_frame as usize) }
}
/// # Safety
/// `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn set_unit_frame(unit: u64, frame: c_ulong) {
    // SAFETY: the caller's contract
    unsafe { *at::<c_ulong>(unit, crate::world::layout::layout().complex_frame as usize) = frame };
}

/// `EEUnit::GetModel()`: foundation uses `EEGetPlayerClassGraphic(player, class)`, else `mStats->mModel`.
///
/// # Safety
/// `unit` is a live `EEUnit*`.
pub(crate) unsafe fn unit_model(unit: u64) -> u64 {
    // SAFETY: the caller's contract
    unsafe {
        let complex = (*uf(unit)).mComplexUnit as u64;
        if complex != 0 && (*cx(complex)).mIsFoundation {
            crate::units::uu_body::game::ee_units_ub_body(
                crate::units::uu_body::EE_UNITS_UB_DO_PLAYER_CLASS_GRAPHIC,
                (*rts(unit)).mPlayer as u64,
                (*uf(unit)).mUnitClass as u64,
                0,
                0,
                0,
            ) as u64
        } else {
            let stats = (*uf(unit)).mStats as u64;
            (*at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks>(
                stats,
                crate::world::layout::layout().stats_links as usize,
            ))
            .mModel as u64
        }
    }
}

/// `EEComplexUnit::mPhysicalModel.GetLocation()` position `[x, y, z]`.
///
/// # Safety
/// `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn unit_location(unit: u64) -> [f32; 3] {
    // SAFETY: the caller's contract
    let m = unsafe { unit_transform(unit) };
    [m[0][3], m[1][3], m[2][3]]
}

/// `EEUnit::GetPosition`: a complex unit's physical location, else tile center at tile height.
///
/// # Safety
/// `unit` is a live `EEUnit*`.
pub(crate) unsafe fn unit_position(unit: u64) -> [f32; 3] {
    // SAFETY: the caller's contract
    unsafe {
        let complex = (*uf(unit)).mComplexUnit as u64;
        if complex != 0 {
            unit_location(complex)
        } else {
            let r = &*rts(unit);
            let t = crate::world::WorldRead::begin();
            let h = crate::world::view::TileView::of(&t, r.mTile as u64).map_or(0.0, |tile| tile.height());
            [r.mTileX as f32 + 0.5, r.mTileY as f32 + 0.5, h]
        }
    }
}

/// `RTSDummyHead(link) != NULL`: whether `link` is `&gWorld.mUnits`.
pub(crate) fn is_dummy_head(link: u64) -> bool {
    let l = crate::world::layout::layout();
    link != 0 && link == l.world_address + l.world_units_first
}

/// `EEComplexUnit::IsProtected()`.
///
/// # Safety
/// `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn is_protected(unit: u64) -> bool {
    // SAFETY: the caller's contract
    let c = unsafe { &*cx(unit) };
    c.mIsDisabled && (c.mDisabledReason == 0x1a || c.mDisabledReason == 0x1c)
}

/// `EEComplexUnit::IsRepairable()`.
///
/// # Safety
/// `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn is_repairable(unit: u64) -> bool {
    // SAFETY: the caller's contract
    unsafe {
        let hp = (*uf(unit)).mHitPoints;
        hp > 0 && hp < (*crate::units::rec::stats(unit)).mMaxHitPoints && (*cx(unit)).mIsBuilt
    }
}

/// `EEComplexUnit::CanAttackClass(class)`.
///
/// # Safety
/// `unit` is a live `EEComplexUnit*` and `class` is a live `EEUnitClass*`.
pub(crate) unsafe fn can_attack_class(unit: u64, class: u64) -> bool {
    // SAFETY: the caller's contract
    unsafe {
        let k = &*at::<crate::world::unit_class_fields::EeUnitsUnitClassFields>(
            class,
            crate::world::layout::layout().unit_class_fields as usize,
        );
        (*crate::units::rec::stats(unit)).mAttack > 0.0
            && !k.mIsFlare
            && crate::combat::damage_table::ee_combat_damage_factor(
                k.mFamily as i32,
                (*crate::units::rec::class(unit)).mAmmoType as i32,
            ) > 0.0
    }
}

/// `EEGameVariant::GetGameVariant(gWorld.mGameOptions.mVariant)`.
pub(crate) fn game_variant_fields() -> ee_data::tables::EeDataGameVariantFields {
    let variant = crate::world::view::world_options(false).mVariant as usize;
    let ptr = ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::GameVariants, variant)
        as *const ee_data::tables::EeDataGameVariantFields;
    // SAFETY: the loaded game variants list
    unsafe { *ptr }
}

/// `player->GetPlayerID()`.
///
/// # Safety
/// `player` is a live `EEPlayer*`.
pub(crate) unsafe fn player_id_of(player: u64) -> c_ulong {
    // SAFETY: the caller's contract
    let t = unsafe { crate::world::WorldRead::begin() };
    // SAFETY: the caller's contract
    unsafe { crate::world::view::PlayerView::of(&t, player) }.map_or(0, |pl| pl.id() as c_ulong)
}

/// `player->GetTechTree()->Get(id)` (0 for none).
///
/// # Safety
/// `player` is a live `EEPlayer*`.
pub(crate) unsafe fn tech_node_ptr(player: u64, id: i64) -> u64 {
    // SAFETY: the caller's contract
    let t = unsafe { crate::world::WorldRead::begin() };
    // SAFETY: the caller's contract
    unsafe { crate::world::view::PlayerView::of(&t, player) }
        .and_then(|pl| pl.tech_tree())
        .and_then(|tt| tt.node(id))
        .map_or(0, |n| n.handle())
}

/// `tile->GetVisibility(player->GetPlayerID())`.
///
/// # Safety
/// `tile` is a live `EETile*` and `player` is a live `EEPlayer*`.
pub(crate) unsafe fn tile_visibility(tile: u64, player: u64) -> u32 {
    // SAFETY: the caller's contract
    let t = unsafe { crate::world::WorldRead::begin() };
    // SAFETY: the caller's contract
    let pid = unsafe { player_id_of(player) } as usize;
    // SAFETY: the caller's contract
    unsafe { crate::world::view::TileView::of(&t, tile) }.map_or(0, |tl| tl.visibility(pid))
}

/// `gWorld.mEffectManager->CreateUnitEffect(unit, effect, out, keeps_unit, 0, 0)`.
pub(crate) fn create_unit_effect(unit: u64, effect: u64, out: u64, keeps_unit: bool) -> i64 {
    use crate::world::effects::{effects, EffectPlace, EffectRequest};
    let c = effects().create(&EffectRequest {
        graphic_effect: effect,
        place: EffectPlace::Unit { unit, keeps_unit, tag_point: 0, goal_index: 0 },
    });
    if out != 0 && !c.handle.is_none() {
        // SAFETY: the caller's handle cell
        unsafe { *(out as usize as *mut u32) = c.handle.0 };
    }
    i64::from(c.result)
}

/// `gWorld.mEffectManager->CreateEffect(unit, point, effect, out, goal_index)`.
pub(crate) fn create_unit_to_point_effect(unit: u64, at: [f32; 3], effect: u64, out: u64, goal_index: u32) -> i64 {
    use crate::world::effects::{effects, EffectPlace, EffectRequest};
    let c = effects().create(&EffectRequest {
        graphic_effect: effect,
        place: EffectPlace::UnitToPoint {
            unit,
            at: ee_base::math::types::Ge3DPoint { x: at[0], y: at[1], z: at[2] },
            goal_index,
        },
    });
    if out != 0 && !c.handle.is_none() {
        // SAFETY: the caller's handle cell
        unsafe { *(out as usize as *mut u32) = c.handle.0 };
    }
    i64::from(c.result)
}

/// `EEGraphicEffect::Get(index)`.
pub(crate) fn graphic_effect(index: u32) -> u64 {
    crate::world::effects::effects().graphic_effect(index)
}

/// `gate_class->GetLastLinked(unit)` (uc_rest.rs).
///
/// # Safety
/// `class` is a live gate `EEUnitClass*` and `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn last_linked(class: u64, unit: u64) -> u64 {
    // SAFETY: the caller's contract
    unsafe {
        crate::units::uc_rest::game::ee_units_uc_rest(
            crate::units::uc_rest::EE_UNITS_UC_DO_R_LAST_LINKED,
            p(class),
            null_mut(),
            unit,
            0,
            0,
            null_mut(),
        ) as u64
    }
}

/// `gate_class->GetLastLinkedCarrier(unit)` (`GetLastLinked(unit)->mPreviousPart`).
///
/// # Safety
/// `class` is a live gate `EEUnitClass*` and `unit` is a live `EEComplexUnit*`.
pub(crate) unsafe fn last_linked_carrier(class: u64, unit: u64) -> u64 {
    // SAFETY: the caller's contract
    unsafe { (*cx(last_linked(class, unit))).mPreviousPart as u64 }
}

thread_local! {
    /// `ee_units_ub_host`'s `sUbDirection` (EEGetHelicopterPriestDestination).
    static UB_DIRECTION: std::cell::Cell<ee_base::math::types::GeVector> =
        const { std::cell::Cell::new(ee_base::math::types::GeVector::new(0.0, 0.0, 0.0)) };
    /// `ee_units_ub_host`'s `sUbPoint` (EEUpdateUnitTile).
    static UB_POINT: std::cell::Cell<[f32; 3]> = const { std::cell::Cell::new([0.0; 3]) };
    /// `ee_units_uh_host`'s `sUhGround` and `sUhTransformation`.
    static UH_GROUND: std::cell::Cell<[f32; 3]> = const { std::cell::Cell::new([0.0; 3]) };
    static UH_TRANSFORMATION: std::cell::Cell<ee_base::math::types::GeTransformation> = const {
        std::cell::Cell::new(ee_base::math::types::GeTransformation {
            m: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
        })
    };
}

/// `kCivPowerInsurance`, `kCivPowerCamouflage`, `kCivPowerParatroopers` (rust/sim/tech_consts.h)
const POWER_INSURANCE: c_long = 45;
const POWER_CAMOUFLAGE: c_long = 49;
const POWER_PARATROOPERS: c_long = 52;

/// `gCivPowersManager.HasPower(unit's player, id)`
///
/// # Safety
/// A live unit.
pub(crate) unsafe fn has_power(unit: u64, id: c_long) -> i64 {
    // SAFETY: the caller's contract
    i64::from(unsafe { sys::screens_civm_has_power((*rts(unit)).mPlayer as usize, id) })
}

/// `gUnitSetManager.GetSet(GetPowerRecord(kCivPowerCamouflage)->mUnitSet)`
fn camouflage_set() -> i64 {
    let record = crate::tech::civ::ee_tech_civ_power_record(POWER_CAMOUFLAGE as i32);
    // SAFETY: the camouflage power's record (a live table row)
    let set = unsafe { (*record).mUnitSet } as c_ulong as usize;
    crate::app::unit_sets::ee_unit_sets_get(set) as usize as i64
}

/// the world table's row: `GetLongValue`, `GetLongValue2` (`unsigned long`s), `GetFloatValue`, `GetFloatValue2`
pub(crate) fn world_long(row: u32) -> i64 {
    ee_data::tables::ee_data_world_entry(row).mLongValue as c_ulong as i64
}
fn world_long2(row: u32) -> i64 {
    ee_data::tables::ee_data_world_entry(row).mLongValue2 as c_ulong as i64
}
pub(crate) fn world_float(row: u32, second: bool) -> i64 {
    let e = ee_data::tables::ee_data_world_entry(row);
    i64::from(if second { e.mFloatValue2 } else { e.mFloatValue }.to_bits())
}
use ee_data::world_constants::EEWorldConstant as W;

/// `gPhysics` (the pointer variable's registered address)
fn physics() -> u64 {
    // SAFETY: the registered address of the pointer variable
    unsafe { crate::units::uc_view::word(crate::world::layout::layout().physics_pointer, 0) }
}

/// `gWorld.mEffectManager->DestroyEffect(handle)` (world effects.rs: the game's registered effects)
pub(crate) fn destroy_effect(handle: u32) -> i64 {
    use crate::world::effects::{effects, EffectHandle};
    effects().destroy(EffectHandle(handle));
    0
}

/// `&gContinentManager.mRecord` (astar world_view.rs: its registered record)
pub(crate) fn cm() -> *const crate::astar::cm::EeAStarCmRecord {
    crate::astar::world_view::cm_ptr()
}

use crate::astar::cm_unit::PATH_NON_SPACE;

/// `gDataPreLoading->Post*(player->mPlayerID, value)`: 0x404 `PostLoadUnitClass`, 0x409 `PostUnloadUnitClass`, 0x40a
/// `PostLoadTechnology`, 0x40b `PostUnloadTechnology` (ee/EEDataPreLoading.h; its thread is its first member)
///
/// # Safety
/// `player` a live player, the preloading object live.
pub(crate) unsafe fn preload_post(message: c_ulong, player: u64, value: c_long) {
    // SAFETY: the caller's contract
    unsafe {
        let id = (*crate::world::player_fields::rts_of(player)).mPlayerID as c_long;
        let thread = *(std::ptr::addr_of!(sys::DATA_PRELOADING).read() as *const *const ee_base::ts::EeTsThread);
        ee_base::ts::ee_ts_thread_post(
            thread,
            message,
            id as isize as *mut c_void,
            value as isize as *mut c_void,
            true,
        );
    }
}

/// `player->mSavedGroups.Reset(series, 1)` (`op` 1) or `.Lower(series, 1)` (2) (player_stats.rs)
///
/// # Safety
/// `player` a live player.
unsafe fn stats(player: u64, op: u32, series: i64) -> i64 {
    // SAFETY: the caller's contract
    unsafe { crate::units::player_stats::player_record(player, op, series as c_long as i64, 1) };
    0
}

/// `gUserInterface->PostIconBarOnce()` (the 0x424 post)
fn post_424() -> i64 {
    // SAFETY: the one user interface (its record at its address), on the simulation thread as the C++ was
    unsafe { sys::screens_ui_post_icon_bar_once(std::ptr::addr_of!(sys::USER_INTERFACE).read()) };
    0
}

/// `continent->GetCategory()`, `gContinentManager.GetContinentByID(id)` (the continents' records, astar cm_io.rs)
///
/// # Safety
/// `continent` a live continent.
unsafe fn continent_category(continent: u64) -> i64 {
    // SAFETY: the caller's contract
    i64::from(unsafe { crate::astar::cm_io::continent(continent).category })
}
fn continent_by_id(id: u16) -> i64 {
    // SAFETY: the registered manager's record, read on the simulation thread
    unsafe { cm().as_ref() }.map_or(0, |r| {
        r.tables().tables[crate::astar::cm::EeAStarCmTable::Continents as usize].get(id as usize).copied().unwrap_or(0)
            as i64
    })
}

/// `gWorld.GetResourceUsers(unit)` (`EEWorld`'s resource users, delta 0: gamecpp world.rs)
pub(crate) fn resource_users(unit: u64) -> i32 {
    // SAFETY: the one world, a live unit
    unsafe { sys::gamecpp_world_resource_users(p(crate::world::layout::layout().world_address), p(unit), 0) as i32 }
}

/// Unit `unit`'s `GetTechTreeNode()`'s `mData->mKind`, -1 without a node (its owner's tree's node of its class's
/// technology: tech tree_objects.rs, as cp town_world.rs reads it)
fn node_kind(unit: u64) -> i64 {
    let (player, technology) = {
        // SAFETY: the hosts' live unit, read on the simulation thread
        let t = unsafe { crate::world::WorldRead::begin() };
        // SAFETY: as above
        let Some(u) = (unsafe { crate::world::UnitView::of(&t, unit) }) else { return -1 };
        (u.player().map_or(0, |p| p.handle()), u.class().map_or(0, |c| c.technology()))
    };
    use crate::tech::tree_objects as to;
    // SAFETY: the unit's live player and its tree; a live node's data
    unsafe {
        let node = to::tree_get(to::player_tree(player as usize) as *mut _, technology as c_long);
        if node.is_null() {
            -1
        } else {
            (*(*node).mData).mKind as i64
        }
    }
}

/// `EEUnitBehavior::sTable[i]` (ee_data's unit behaviours list)
fn behavior(i: i64) -> usize {
    ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::UnitBehaviors, i as usize) as usize
}

/// `gWorld.mGhostUnitsLock->Enter()` / `Leave()` (an ee_base section)
fn ghost_lock(enter: bool) -> i64 {
    // SAFETY: the one world's record, read on the thread that holds it
    let t = unsafe { crate::world::WorldRead::begin() };
    if let Some(w) = crate::world::WorldView::global(&t) {
        let lock: *mut crate::world::cxx::EeCxxCriticalSection = crate::world_field!(w.fields(), mGhostUnitsLock);
        let lock = lock as *const ee_base::ts::EeTsSection;
        // SAFETY: the world's live lock
        unsafe {
            if enter {
                ee_base::ts::ee_ts_section_enter(lock)
            } else {
                ee_base::ts::ee_ts_section_leave(lock)
            }
        }
    }
    0
}

/// `gWorld.mInfluenceTable->AddUnit(unit, x, y)` / `RemoveUnit` (cp ffi.rs)
///
/// # Safety
/// `unit` a live unit.
unsafe fn influence(add: bool, unit: u64, x: c_long, y: c_long) -> i64 {
    let mut region = 0;
    // SAFETY: the world's table, the caller's unit
    unsafe {
        let table = crate::astar::modifier_obj::ee_astar_mod_host_influence(&mut region);
        if !table.is_null() {
            crate::cp::ffi::ee_cp_influence_unit(table as *mut _, add, unit, x as i32, y as i32);
        }
    }
    0
}

/// `mGoalQueues[i]`'s Rust queue (an `EEUnitVectorItem` is its queue's pointer: world view.rs `goal_queues`)
///
/// # Safety
/// A live complex unit with more than `i` queues.
pub(crate) unsafe fn queue(unit: u64, i: i64) -> *mut crate::units::goals::EeUnitsGoalQueue {
    let l = crate::world::layout::layout();
    // SAFETY: the caller's contract: the vector's begin, then its element
    unsafe {
        let begin = *((unit + l.complex_goal_queues) as usize as *const usize);
        *((begin + i as usize * std::mem::size_of::<usize>()) as *const *mut crate::units::goals::EeUnitsGoalQueue)
    }
}

/// `GetGoal()`: the unit's `mGoalState`
///
/// # Safety
/// A live complex unit.
unsafe fn state(unit: u64) -> u64 {
    // SAFETY: the caller's contract
    unsafe { (*cx(unit)).mGoalState as usize as u64 }
}

/// `mGoalQueues[i].mGoals[j]`
///
/// # Safety
/// A live complex unit with that queue and goal.
unsafe fn queued(unit: u64, i: i64, j: i64) -> u64 {
    // SAFETY: the caller's contract
    unsafe { crate::units::goals::ee_units_gq_get(queue(unit, i), j as usize) }
}

use crate::unit_ids::EEUnitGoalKind as K;
use crate::units::goal_calls;
use crate::units::rust_goal as rg;

/// `mWaypoints`' Rust list (an `EEWaypointList` is its list's pointer: the layout's `complex_waypoints`)
///
/// # Safety
/// A live complex unit.
unsafe fn waypoints(unit: u64) -> *mut crate::units::waypoints::EeUnitsWaypoints {
    // SAFETY: the caller's contract
    unsafe { *((unit + crate::world::layout::layout().complex_waypoints) as usize as *const *mut _) }
}

/// `gMapWidth` (`inB` 0) or `gMapHeight`: the continent manager's record's
pub(crate) fn map_size(b: i64) -> i64 {
    crate::astar::world_view::cm().map_or(0, |r| {
        if b == 0 {
            r.width as c_ulong as i64
        } else {
            r.height as c_ulong as i64
        }
    })
}

/// item `i` of an area-effect list (`mItems[i]`)
///
/// # Safety
/// A live list with more than `i` items.
unsafe fn item(list: *const crate::tech::area_effect::EeAreaEffectList, i: i64) -> *mut c_void {
    // SAFETY: the caller's contract
    unsafe { *(*list).mItems.add(i as usize) as *mut c_void }
}

/// The answer of `ee_units_cu_host`'s statement `op` (None: the C++ host answers it).
///
/// # Safety
/// As the host's: `unit` a live `EEComplexUnit`, `a` the statement's object.
pub(crate) unsafe fn cu(op: i32, unit: u64, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::combat::cg_query::{
        ee_units_cgq_capture_ignored, ee_units_cgq_world, EE_COMBAT_XR_IGNORE, EE_COMBAT_XR_IS_IGNORED,
    };
    use crate::combat::world as cw;
    use crate::units::cu_more::*;
    // SAFETY: the host's contract: each statement on live objects, as its C++ did
    unsafe {
        let affecting = std::ptr::addr_of_mut!((*cx(unit)).mAffectingAreaEffects);
        let area = std::ptr::addr_of_mut!((*cx(unit)).mAreaEffects);
        let world = |f: i32| ee_units_cgq_world(f, unit, a, 0, null_mut(), null_mut());
        Some(match op {
            // the area-effect lists (ee_game screens area_effect_ffi.rs)
            EE_UNITS_CU_AFFECTING_KEEP_STRONGEST => {
                sys::screens_ael_keep_strongest(affecting as usize);
                0
            }
            crate::units::u12a_small::EE_UNITS_CU_T_PM_SET_XY => {
                set_unit_location_xy(unit, f[0], f[1]);
                0
            }
            crate::units::u12a_small::EE_UNITS_CU_T_PM_SET_XYZ => {
                set_unit_location_xyz(unit, f[0], f[1], f[2]);
                0
            }
            crate::units::u12a_small::EE_UNITS_CU_T_PM_SET_LOCATION => {
                set_unit_transform(unit, *(a as usize as *const [[f32; 4]; 4]));
                0
            }
            crate::units::u12a_small::EE_UNITS_CU_T_PM_SET_MODEL => {
                set_unit_pm_model(unit, p(a));
                0
            }
            crate::units::u12a_small::EE_UNITS_CU_T_PM_SET_TILE_SCALE => {
                set_unit_scale(unit, (*crate::units::rec::class(unit)).mTileSize as f32);
                0
            }
            crate::units::u12a_small::EE_UNITS_CU_T_INIT => {
                let args = a as usize as *const u64;
                crate::units::cu_life::game::ee_units_cu_init(
                    p(unit),
                    p(*args),
                    p(*args.add(1)),
                    p(*args.add(2)),
                    *args.add(3) as c_ulong as u32,
                );
                0
            }
            EE_UNITS_CU_S_SET_MODEL_FRAME => {
                set_unit_frame(unit, b as c_ulong);
                0
            }
            EE_UNITS_CU_S_SOUND_DEREFERENCE | EE_UNITS_CU_SOUND_DEREFERENCE => {
                sys::snd_node_op((*cx(unit)).mSound.cast(), 1, 0.0, 0.0, 0.0)
            }
            EE_UNITS_CU_S_SOUND_REFERENCE => sys::snd_node_op((*cx(unit)).mSound.cast(), 0, 0.0, 0.0, 0.0),
            EE_UNITS_CU_SOUND_STOP => sys::snd_node_op((*cx(unit)).mSound.cast(), 2, 0.0, 0.0, 0.0),
            EE_UNITS_CU_SOUND_STOP_UNLESS_LOOPING => sys::snd_node_op((*cx(unit)).mSound.cast(), 3, 0.0, 0.0, 0.0),
            EE_UNITS_CU_PLAY_FRAME_SOUND => {
                let node = sys::snd_play_node(p(a), f[0], f[1], f[2]);
                crate::units::cu_small::game::ee_units_cu_small(
                    crate::units::cu_small::EE_UNITS_CU_S_DO_SET_SOUND,
                    p(unit),
                    node,
                    0,
                );
                0
            }
            EE_UNITS_CU_INSURANCE_SOUND => {
                sys::snd_get(crate::game_ids::EESoundID::kSoundInsuranceCollected as c_ulong) as usize as i64
            }
            EE_UNITS_CU_PLAY_AT_VOLUME => {
                let vol = sys::snd_volume(p(a));
                sys::snd_play(p(a), vol, 0.0, 1.0);
                0
            }
            EE_UNITS_CU_MODEL => unit_model(unit) as i64,
            EE_UNITS_CU_PM_SET_FRAME => {
                set_unit_frame(unit, b as c_long as c_ulong);
                0
            }
            EE_UNITS_CU_DUMP_LOCATION_ELEMENT => {
                f[0] = unit_transform(unit)[b as usize][c as usize];
                0
            }
            EE_UNITS_CU_SET_HEIGHT_AT_POINT => {
                let h = crate::units::ucn_noted::ee_units_ucn_height_at(
                    (*uf(unit)).mUnitClass as u64,
                    unit,
                    f[0],
                    f[1],
                    f[2],
                );
                let slot = &mut (*cx(unit)).mHeight;
                if *slot != h {
                    *slot = h;
                }
                0
            }
            EE_UNITS_CU_CONTACT_DEREFERENCE => {
                let data = *at::<u64>(a, crate::world::layout::layout().contact_node_data as usize);
                crate::units::cu_fwd_view::unit_dereference(data);
                0
            }
            EE_UNITS_CU_COPY_LOCATION => {
                set_unit_transform(unit, unit_transform(a));
                0
            }
            EE_UNITS_CU_PM_CLEAR_MODEL => {
                set_unit_pm_model(unit, null_mut());
                0
            }
            EE_UNITS_CU_PM_SET_SCALE => {
                set_unit_scale(unit, f32::from_bits(b as u32));
                0
            }
            EE_UNITS_CU_PM_RESET_LOCATION => {
                set_unit_transform(unit, ee_base::math::types::GeTransformation::default().m);
                0
            }
            EE_UNITS_CU_PM_RESET_FRAME => {
                set_unit_frame(unit, 0);
                0
            }
            EE_UNITS_CU_FANATICISM_FIELDS => {
                graphic_effect(crate::game_ids::EEGraphicEffectID::kGraphicEffectFanaticismEffect as u32) as i64
            }
            EE_UNITS_CU_SET_COLOR => {
                let slot = &mut (*cx(unit)).mColor;
                let col = ee_base::math::types::GeColor { red: f[0], green: f[1], blue: f[2] };
                if *slot != col {
                    *slot = col;
                }
                0
            }
            EE_UNITS_CU_AFFECTING_CLEAR => {
                sys::screens_ael_clear(affecting.cast());
                0
            }
            EE_UNITS_CU_AREA_EFFECTS_CLEAR => {
                sys::screens_ael_clear(area.cast());
                0
            }
            EE_UNITS_CU_DUMP_AFFECTING => {
                sys::screens_ae_dump(item(affecting, b), p(a));
                0
            }
            EE_UNITS_CU_DUMP_AREA_EFFECT => {
                sys::screens_ae_dump(item(area, b), p(a));
                0
            }
            EE_UNITS_CU_AREA_EFFECT_RADIUS => i64::from(sys::screens_ae_radius(item(area, b) as usize).to_bits()),
            EE_UNITS_CU_AFFECTING_REMOVED_FROM => {
                sys::screens_ae_removed_from(item(affecting, b) as usize, unit as usize);
                0
            }
            EE_UNITS_CU_AFFECTING_CHECKSUM => sys::screens_ae_checksum(item(affecting, b)) as i64,
            EE_UNITS_CU_AREA_EFFECT_CHECKSUM => sys::screens_ae_checksum(item(area, b)) as i64,
            EE_UNITS_CU_AREA_EFFECTS_ADD => {
                sys::screens_ael_add(area.cast(), p(a));
                0
            }
            EE_UNITS_CU_EFFECT_DEREFERENCE => {
                sys::screens_ae_dereference(p(a));
                0
            }
            // the other unit's lists assigned to themselves
            EE_UNITS_CU_SELF_ASSIGN_AREA_EFFECTS => {
                let l = std::ptr::addr_of_mut!((*cx(a)).mAreaEffects);
                sys::screens_ael_assign(l.cast(), l.cast());
                0
            }
            EE_UNITS_CU_SELF_ASSIGN_AFFECTING => {
                let l = std::ptr::addr_of_mut!((*cx(a)).mAffectingAreaEffects);
                sys::screens_ael_assign(l.cast(), l.cast());
                0
            }
            // the effects
            EE_UNITS_CU_S_DESTROY_HEAL_EFFECT => destroy_effect((*cx(unit)).mHealEffect.mValue),
            EE_UNITS_CU_DESTROY_FIRE_EFFECT => destroy_effect((*cx(unit)).mFireEffect.mValue),
            EE_UNITS_CU_DESTROY_CONVERSION_EFFECT => destroy_effect((*cx(unit)).mConversionEffect.mValue),
            // the world's activation queue (gamecpp)
            EE_UNITS_CU_ACTIVATE => {
                sys::gamecpp_world_activate(p(unit));
                0
            }
            EE_UNITS_CU_ACTIVATE_UNIT => {
                sys::gamecpp_world_activate(p(a));
                0
            }
            EE_UNITS_CU_DEACTIVATE_UNIT => {
                sys::gamecpp_world_deactivate(p(a));
                0
            }
            EE_UNITS_CU_DEACTIVATE_THIS => {
                sys::gamecpp_world_deactivate(p(unit));
                0
            }
            EE_UNITS_CU_SWAP_KIND => sys::physics_unit_swap_kind(p(physics()), p(unit)) as i64,
            // the civilization powers and the camouflage set
            EE_UNITS_CU_HAS_INSURANCE => has_power(unit, POWER_INSURANCE),
            EE_UNITS_CU_HAS_CAMOUFLAGE | EE_UNITS_CU_HAS_CAMOUFLAGE_POWER => has_power(unit, POWER_CAMOUFLAGE),
            EE_UNITS_CU_HAS_PARATROOPERS => has_power(unit, POWER_PARATROOPERS),
            EE_UNITS_CU_CAMOUFLAGE_SET | EE_UNITS_CU_CAMOUFLAGE_POWER_SET => camouflage_set(),
            // the world table
            EE_UNITS_CU_CAMOUFLAGE_TIMING2 => world_long2(W::kWorldCamouflageTiming as u32),
            EE_UNITS_CU_CAMOUFLAGE_TIMING => world_long(W::kWorldCamouflageTiming as u32),
            // the statistics (mPlayer's, or unit a's mPlayer's), the icon bar post, the preloading posts, the continents
            EE_UNITS_CU_STATS_RESET => stats((*rts(unit)).mPlayer as u64, 1, b),
            EE_UNITS_CU_STATS_LOWER => stats((*rts(unit)).mPlayer as u64, 2, b),
            EE_UNITS_CU_UNIT_STATS_RESET => stats((*rts(a)).mPlayer as u64, 1, b),
            EE_UNITS_CU_UNIT_STATS_LOWER => stats((*rts(a)).mPlayer as u64, 2, b),
            EE_UNITS_CU_POST_424 => post_424(),
            EE_UNITS_CU_POST_UNLOAD_TECHNOLOGY => {
                preload_post(0x40b, (*rts(unit)).mPlayer as u64, (*cx(unit)).mCurrentResearch);
                0
            }
            EE_UNITS_CU_POST_LOAD_TECHNOLOGY => {
                preload_post(0x40a, (*rts(unit)).mPlayer as u64, b as c_long);
                0
            }
            EE_UNITS_CU_CONTINENT_CATEGORY => continent_category(a),
            // EEMovePassengers(this, a, a's player != this's), EETakeOverLoad(this, a) (uu_body.rs)
            EE_UNITS_CU_MOVE_PASSENGERS | EE_UNITS_CU_TAKE_OVER_LOAD => {
                use crate::units::uu_body::{EE_UNITS_UB_DO_MOVE_PASSENGERS, EE_UNITS_UB_DO_TAKE_OVER_LOAD};
                let (what, c) = if op == EE_UNITS_CU_MOVE_PASSENGERS {
                    (EE_UNITS_UB_DO_MOVE_PASSENGERS, i64::from((*rts(a)).mPlayer != (*rts(unit)).mPlayer))
                } else {
                    (EE_UNITS_UB_DO_TAKE_OVER_LOAD, 0)
                };
                crate::units::uu_body::game::ee_units_ub_body(what, unit, a, c, 0, 0);
                0
            }
            // mBehavior == EEUnitBehavior::sTable[b]; the table's entry b (ee_data's list)
            EE_UNITS_CU_BEHAVIOR_IS => i64::from((*cx(unit)).mBehavior as usize == behavior(b)),
            EE_UNITS_CU_BEHAVIOR_TABLE => behavior(b) as i64,
            // gEEAIRegionSize
            crate::units::waypoints::EE_UNITS_WP_REGION_SIZE => *std::ptr::addr_of!(sys::REGION_SIZE).read() as i64,
            EE_UNITS_CU_CONTINENT_BY_ID => continent_by_id(b as u16),
            EE_UNITS_CU_FANATICISM_COST => world_float(W::kWorldFanaticism as u32, false),
            EE_UNITS_CU_RELOAD_RANGE => world_float(W::kWorldReloadTimeRandomRange as u32, b != 0),
            // mCloaked = gPhysics->mGameTime + the fanaticism's time
            EE_UNITS_CU_START_FANATICISM => {
                let time = crate::units::cu_view::game_time() as c_long as c_ulong;
                (*cx(unit)).mCloaked = time.wrapping_add(world_long(W::kWorldFanaticism as u32) as c_ulong);
                0
            }
            // gPhysics->GetRandom(b, c) (floats: Generate() * (max - min) + min)
            EE_UNITS_CU_RANDOM_BETWEEN => {
                let (min, max) = (f32::from_bits(b as u32), f32::from_bits(c as u32));
                i64::from((crate::units::uc_view::physics_generate() * (max - min) + min).to_bits())
            }
            // the class's members (uck_dispatch.rs, uc_create.rs)
            EE_UNITS_CU_UNLOAD_FAILED_TEXT => crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                crate::units::cls_dispatch::EE_UNITS_BODY_GET_UNLOAD_FAILED_TEXT_ID,
                p(crate::units::cu_fwd_view::transport_class(unit)),
                null_mut(),
                0,
                0,
                0,
                null_mut(),
            ) as c_long as i64,
            EE_UNITS_CU_CREATE_REMAINS_UNIT => {
                crate::units::uc_create::game::ee_units_uc_call(
                    crate::units::uc_create::EE_UNITS_UC_DO_CREATE_REMAINS_UNIT,
                    p((*uf(unit)).mUnitClass as u64),
                    p(unit),
                    0,
                    0,
                    0,
                    std::ptr::null(),
                    std::ptr::null(),
                );
                0
            }
            // EEUnitUtilities' LineBlockedAt from the unit's tile (a: the wall out, then the tile's two longs)
            EE_UNITS_CU_LINE_BLOCKED => {
                let xy = (a as usize + std::mem::size_of::<usize>()) as *mut c_long;
                i64::from(crate::units::uu_adapt::ee_units_uu_line_blocked_at(
                    (*rts(unit)).mTileX,
                    (*rts(unit)).mTileY,
                    b as c_long,
                    c as c_long,
                    a as usize as *mut u64,
                    xy,
                    xy.add(1),
                ))
            }
            // the combat world's bodies (combat world.rs) and their CBXR records
            EE_UNITS_CU_S_WORLD_IGNORE => {
                world(cw::EE_COMBAT_WORLD_IGNORE);
                0
            }
            EE_UNITS_CU_S_CAPTURE_IGNORE => {
                ee_units_cgq_capture_ignored(EE_COMBAT_XR_IGNORE, unit, a, 0, 0);
                0
            }
            EE_UNITS_CU_S_WORLD_IS_IGNORED => i64::from(
                world(if b != 0 { cw::EE_COMBAT_WORLD_IS_IGNORED } else { cw::EE_COMBAT_WORLD_IS_IGNORED_ANYWHERE })
                    != 0,
            ),
            EE_UNITS_CU_S_CAPTURE_IS_IGNORED => {
                ee_units_cgq_capture_ignored(EE_COMBAT_XR_IS_IGNORED, unit, a, b as i32, u32::from(c != 0));
                0
            }
            EE_UNITS_CU_S_WORLD_CAN_REACH => i64::from(world(cw::EE_COMBAT_WORLD_CAN_REACH_UNIT) != 0),
            EE_UNITS_CU_S_WORLD_BORDERING => i64::from(world(cw::EE_COMBAT_WORLD_BORDERING) != 0),
            // gContinentManager (astar cm_inline.rs, cm_queries.rs, cm_unit.rs)
            EE_UNITS_CU_CAN_GET_TO => {
                i64::from(crate::astar::cm_unit::ee_astar_cm_can_get_to(unit, b as c_long, c as c_long))
            }
            EE_UNITS_CU_CONTINENT_NON_SPACE => {
                i64::from(crate::astar::cm_inline::ee_astar_cmq_unit_region_id(cm(), unit, PATH_NON_SPACE))
            }
            EE_UNITS_CU_TILE_CONTINENT_NON_SPACE => i64::from(crate::astar::cm_queries::ee_astar_cmq_region_id(
                cm(),
                b as c_long,
                c as c_long,
                PATH_NON_SPACE,
            )),
            EE_UNITS_CU_CONTINENT_AT => crate::astar::cm_inline::ee_astar_cm_unit_continent_at(cm(), a) as i64,
            EE_UNITS_CU_CONTINENT_ID => {
                i64::from(crate::astar::cm_inline::ee_astar_cm_continent_id_at(cm(), b as c_long, c as c_long))
            }
            EE_UNITS_CU_MAP_SIZE => map_size(b),
            EE_UNITS_CU_IS_SPACE_MAP => is_space_map(),
            // the cargo's event: the unit's player's, at the unit's tile, text b
            EE_UNITS_CU_ADD_EVENT => {
                let r = &*rts(unit);
                add_event(r.mPlayer as u64, r.mTileX, r.mTileY, NO_SOURCE, 2, b as c_long)
            }
            // `EEGetWaitingGatherer(mGatheredResource)` (uu_body.rs)
            EE_UNITS_CU_WAITING_GATHERER => crate::units::uu_body::game::ee_units_ub_body(
                crate::units::uu_body::EE_UNITS_UB_DO_WAITING_GATHERER,
                (*cx(unit)).mGatheredResource as u64,
                0,
                0,
                0,
                0,
            ),
            // `EEGetBallisticPitch(the unit, its stats, the two points at c, &f[0])` (uu_fill.rs)
            EE_UNITS_CU_BALLISTIC_PITCH => {
                let points = c as usize as *const [f32; 3];
                i64::from(
                    crate::units::uu_fill::game::ee_units_lf_ballistic_pitch(
                        unit,
                        (*uf(unit)).mStats as u64,
                        points,
                        points.add(1),
                        f.as_mut_ptr(),
                    ) != 0,
                )
            }
            // the goal queues (goals.rs)
            EE_UNITS_CU_GOAL_QUEUE_CLEAR => {
                crate::units::goals::ee_units_gq_clear(queue(unit, b));
                0
            }
            EE_UNITS_CU_QUEUE_PUSH_GOAL => {
                crate::units::goals::ee_units_gq_edit(queue(unit, b), 0, 0, 0, a);
                0
            }
            // GoalOp(4, 0, NULL): the front goal popped
            EE_UNITS_CU_QUEUE_POP_FRONT_GOAL => {
                crate::units::goals::ee_units_gq_goal_op(queue(unit, b), 4, 0, 0);
                0
            }
            // mGoalQueues[0].Insert(1, goal a)
            crate::units::waypoints::EE_UNITS_WP_INSERT_GOAL => {
                crate::units::goals::ee_units_gq_goal_op(queue(unit, 0), 2, 1, a);
                0
            }
            EE_UNITS_CU_DUMP_QUEUE => crate::units::cu_fwd_view::put(
                a,
                &format!(
                    "OUT OF SYNCH DUMP:  ************** GOAL Queue({:6}) Number Of Goals({:6}) *************
",
                    b as c_long,
                    crate::units::goals::ee_units_gq_len(queue(unit, b))
                ),
            ),
            // the waypoints (waypoints.rs)
            EE_UNITS_CU_WAYPOINT_COUNT => crate::units::waypoints::ee_units_waypoints_len(waypoints(unit)) as i64,
            EE_UNITS_CU_NEXT_WAYPOINT_POINT => {
                f[..3].fill(0.0);
                crate::units::waypoints::ee_units_waypoints_start(waypoints(unit), f.as_mut_ptr(), null_mut());
                0
            }
            EE_UNITS_CU_DUMP_WAYPOINT_SIZE => crate::units::cu_fwd_view::put(
                a,
                &format!(
                    "OUT OF SYNCH DUMP:  Waypoint Size:{}
",
                    crate::units::waypoints::ee_units_waypoints_len(waypoints(unit))
                ),
            ),
            EE_UNITS_CU_RESET_WAYPOINTS => {
                crate::units::waypoints::ee_units_waypoints_clear(waypoints(unit));
                0
            }
            EE_UNITS_CU_COPY_WAYPOINTS => {
                crate::units::waypoints::ee_units_waypoints_assign(waypoints(unit), waypoints(a));
                0
            }
            // the goals (units round 21, fork F: their bodies are Rust, goal_obj.rs, goal_calls.rs)
            EE_UNITS_CU_SET_GOAL => {
                crate::units::goals::ee_units_unit_set_goal(unit, a, b != 0, c as c_long as i32);
                0
            }
            // a location goal ahead: NewLocation(GE2DPoint(f[0], f[1]), true, true, false, 0, false, false)
            EE_UNITS_CU_FLEE_GOAL => {
                let goal = goal_calls::ee_units_goal_new_location(true, f[0], f[1], 0.0, true, false, 0.0, false, 0);
                crate::units::goals::ee_units_unit_set_goal(unit, goal as usize as u64, false, 0);
                0
            }
            EE_UNITS_CU_NEW_LOCATION_GOAL => {
                goal_calls::ee_units_goal_new_location(false, f[0], f[1], 0.0, true, false, 0.0, false, 0) as usize
                    as i64
            }
            EE_UNITS_CU_ATTACK_GOAL_OF => goal_cast(state(a), K::kGoalAttackUnit) as i64,
            EE_UNITS_CU_ATTACK_TARGET_IS_THIS => {
                i64::from(crate::combat::goal_attack::ee_combat_attack_of(a).target == unit)
            }
            EE_UNITS_CU_GROUND_GOAL_OF => goal_cast(state(a), K::kGoalAttackGround) as i64,
            EE_UNITS_CU_GROUND_TARGET => {
                let t = crate::combat::goal_objects::ee_combat_ground_target_point(a);
                i64::from(if b == 0 { t.x } else { t.y }.to_bits())
            }
            EE_UNITS_CU_BUILD_GOAL_TARGET => {
                goal_call(rg::EE_UNITS_GOAL_BUILD_FIELDS, goal_cast(state(unit), K::kGoalBuildRepair), 0, 0)
            }
            EE_UNITS_CU_CAST_CALAMITY_TYPE => goal_calls::ee_units_goal_calamity_type(
                rg::EE_UNITS_GOAL_CALAMITY_FIELDS,
                goal_cast(state(unit), K::kGoalCastCalamity) as usize as *const _,
                null_mut(),
                null_mut(),
                null_mut(),
            ) as i64,
            EE_UNITS_CU_GATHER_GOAL => goal_cast(state(unit), K::kGoalGather) as i64,
            EE_UNITS_CU_FIND_GATHER_SPOT => i64::from(goal_call(rg::EE_UNITS_GOAL_GATHER_FIND_SPOT, a, unit, 0) != 0),
            EE_UNITS_CU_SET_UNLOAD_TRANSPORT => {
                goal_call(rg::EE_UNITS_GOAL_UNLOAD_SET_TRANSPORT, goal_cast(a, K::kGoalUnloadTransport), unit, 0);
                0
            }
            EE_UNITS_CU_GOAL_CLONE => {
                let b1c = (*(a as usize as *const crate::units::goal_obj::EeUnitsGoalBase)).b1c;
                goal_call(rg::EE_UNITS_GOAL_CLONE, a, 0, u64::from(b1c))
            }
            EE_UNITS_CU_GOAL_SET_QUEUE_OWNER => {
                goal_call(rg::EE_UNITS_GOAL_SET_OWNER, a, crate::units::goals::ee_units_gq_unit(queue(unit, b)), 0);
                0
            }
            EE_UNITS_CU_GOAL_SUITS => i64::from(goal_call(rg::EE_UNITS_GOAL_SUITS, a, unit, 0) != 0),
            EE_UNITS_CU_GOAL_START => {
                goal_call(rg::EE_UNITS_GOAL_START, a, unit, 0);
                0
            }
            // mGoalQueues[0].GetGoalAt(b)->Abandon(this)
            EE_UNITS_CU_ABANDON_GOAL => {
                goal_call(rg::EE_UNITS_GOAL_ABANDON, queued(unit, 0, b), unit, 0);
                0
            }
            // mGoalQueues[b].GetFront()->Abandon(this)
            EE_UNITS_CU_QUEUE_ABANDON_FRONT => {
                goal_call(rg::EE_UNITS_GOAL_ABANDON, queued(unit, b, 0), unit, 0);
                0
            }
            EE_UNITS_CU_GOAL_REPLACE => {
                let goal = a as usize as *const _;
                goal_calls::ee_units_goal_call3(
                    rg::EE_UNITS_GOAL_REPLACE_UNIT,
                    goal,
                    b as u64,
                    c as u64,
                    unit as i64,
                    0,
                    0,
                );
                0
            }
            EE_UNITS_CU_DUMP_GOAL_KIND => crate::units::cu_fwd_view::put(
                a,
                &format!(
                    "OUT OF SYNCH DUMP:  Goal Number({:6}) Has a type of:\t{:6}\n",
                    c as c_long,
                    i32::from(crate::units::goal_obj::goal_kind_at(queued(unit, b, c) as usize))
                ),
            ),
            EE_UNITS_CU_DUMP_GOAL_LOCATION => {
                let goal = queued(unit, b, c) as usize as *const _;
                goal_calls::ee_units_goal_point(rg::EE_UNITS_GOAL_LOCATION, goal, 0, f.as_mut_ptr().cast(), true);
                0
            }
            EE_UNITS_CU_DUMP_STATE_LOCATION => {
                let goal = state(unit) as usize as *const _;
                goal_calls::ee_units_goal_point(rg::EE_UNITS_GOAL_LOCATION, goal, 0, f.as_mut_ptr().cast(), true);
                0
            }
            EE_UNITS_CU_GOAL_AUTO_WAYPOINT => {
                i64::from(goal_calls::ee_units_location_goal_of(queued(unit, b, c)).auto_waypoint)
            }
            EE_UNITS_CU_GOAL_CHECKSUM => {
                goal_call(rg::EE_UNITS_GOAL_CHECKSUM, queued(unit, b, c), 0, 0) as c_long as i64
            }
            // the sight can move: mPlayer != NULL && mPlayer->mSaveVisMap && GetLineOfSight() > 0 && gSightUpdatesEnabled
            EE_UNITS_CU_SIGHT_READY => {
                use crate::units::unit_geom::{line_of_sight, with_unit};
                let ready = with_unit(unit, |u| u.player().is_some_and(|p| p.save_vis_map()) && line_of_sight(u) > 0.0);
                i64::from(ready == Some(true) && sight_updates() != 0)
            }
            // EEMoveSightCircle(f[0], f[1] -> f[2], f[3], GetLineOfSight(), mPlayer) (kSightCircleMove, 4)
            EE_UNITS_CU_MOVE_SIGHT_CIRCLE => {
                use crate::units::unit_geom::{line_of_sight, with_unit};
                let radius = with_unit(unit, line_of_sight).unwrap_or(0.0);
                let (world, player) =
                    (crate::world::layout::layout().world_address, (*rts(unit)).mPlayer as usize as u64);
                crate::units::tile_sight_host::ee_units_tile_sight_circle(
                    world, 14, 4, f[0], f[1], f[2], f[3], radius, player,
                );
                0
            }
            // the gate class's IsSidePart(this): the last part with one before it, or the one before the last
            EE_UNITS_CU_GATE_IS_SIDE_PART => {
                let (next, previous) = ((*cx(unit)).mNextPart as u64, (*cx(unit)).mPreviousPart as u64);
                let middle = next != 0 && (*cx(next)).mNextPart.is_null() && previous != 0;
                i64::from((next == 0 && previous != 0) || middle)
            }
            // Init's flags from the class (a, else the unit's): collidable unless an aircraft that does not fly
            // over, a projectile or a waypoint; hideable when a mobile ground unit or an anti-air building
            EE_UNITS_CU_INIT_COLLIDABLE | EE_UNITS_CU_INIT_CAN_BE_HIDDEN => {
                use crate::unit_ids::{EEUnitFamily, EEUnitMovementFlag, EEUnitTypeID};
                let class = if a != 0 { a } else { (*uf(unit)).mUnitClass as u64 };
                let layout = crate::world::layout::layout();
                let k = &*at::<crate::world::unit_class_fields::EeUnitsUnitClassFields>(
                    class,
                    layout.unit_class_fields as usize,
                );
                let air = k.mDomains & EEUnitMovementFlag::kMovementAir as u8 != 0;
                if op == EE_UNITS_CU_INIT_COLLIDABLE {
                    let flies_over = || {
                        let row = crate::units::cls_dispatch::EE_UNITS_BODY_FLIES_OVER;
                        crate::units::cu_fwd_view::class_test(row, class) != 0
                    };
                    let v = k.mIsCollidable
                        && (!air || flies_over())
                        && !k.mIsProjectile
                        && k.mUnitType != EEUnitTypeID::kUnitTypeWaypoint as c_ulong;
                    (*cx(unit)).mIsCollidable = c_long::from(v);
                } else {
                    (*cx(unit)).mCanBeHidden = (!air && !k.mIsObstacle && !k.mIsProjectile && k.mMaxVelocity > 0.0)
                        || k.mFamily == EEUnitFamily::kUnitFamilyAABuilding as c_ulong;
                }
                0
            }
            EE_UNITS_CU_QUEUE_GOAL => {
                crate::units::goals::ee_units_unit_queue_goal(unit, a, b as c_ulong as u32);
                0
            }
            EE_UNITS_CU_DUMP_GROUP => {
                let group = (*cx(unit)).mActiveGroup as usize as *const crate::units::group_obj::EeUnitsGroup;
                let action = (*group).mFields.mAction;
                let text = format!("OUT OF SYNCH DUMP:  This unit has an active group with an action of {action}\n");
                crate::units::cu_fwd_view::put(a, &text)
            }
            // the path bodies' (waypoints.rs): SetGoal(goal a, true, 0); the goal's location (any kind) into f
            crate::units::waypoints::EE_UNITS_WP_SET_GOAL => {
                crate::units::goals::ee_units_unit_set_goal(unit, a, true, 0);
                0
            }
            crate::units::waypoints::EE_UNITS_WP_GOAL_POINT => {
                let point = goal_calls::ee_units_goal_location_point_any(a as usize as *const _);
                f[..3].copy_from_slice(&[point.x, point.y, point.z]);
                0
            }
            // the game's globals and the game's exports on them
            EE_UNITS_CU_FREE_CAMERA => free_camera(),
            EE_UNITS_CU_S_MINIMAP_SHOW | EE_UNITS_CU_MINIMAP_REMOVE => {
                let (x, y) = ((*rts(unit)).mTileX, (*rts(unit)).mTileY);
                sys::gamecpp_minimap_move_unit(minimap(), p(unit), -10000, -10000, x, y);
                0
            }
            EE_UNITS_CU_RELEASE_RESOURCE_USER | EE_UNITS_CU_ADD_RESOURCE_USER => {
                let delta = if op == EE_UNITS_CU_ADD_RESOURCE_USER { 1 } else { -1 };
                let world = p(crate::world::layout::layout().world_address);
                sys::gamecpp_world_resource_users(world, (*cx(unit)).mGatheredResource.cast(), delta);
                0
            }
            EE_UNITS_CU_CREATE_AREA_EFFECT => sys::screens_aem_create(
                std::ptr::addr_of_mut!(sys::AE_MANAGER) as usize,
                b as c_long as c_ulong as u64,
                unit as usize,
            ) as i64,
            EE_UNITS_CU_UNLOAD_BUTTONS => {
                player_class_media(
                    (*rts(unit)).mPlayer as u64,
                    (*crate::units::rec::class(unit)).mUnitType as c_long,
                    crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD_BUTTONS,
                );
                0
            }
            EE_UNITS_CU_LOAD_BUTTONS => {
                player_class_media(
                    (*rts(unit)).mPlayer as u64,
                    (*crate::units::rec::class(unit)).mUnitType as c_long,
                    crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS,
                );
                0
            }
            EE_UNITS_CU_PART_LOAD_BUTTONS => {
                player_class_media(
                    (*rts(a)).mPlayer as u64,
                    (*crate::units::rec::class(a)).mUnitType as c_long,
                    crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS,
                );
                0
            }
            EE_UNITS_CU_TOWN_CONTAINS => {
                let pt = crate::astar::hull::EeHullPoint { x: b as c_long, y: c as c_long };
                i64::from(crate::astar::area_ops::ee_astar_area_hull_contains(crate::astar::cm_io::area(a), pt))
            }
            EE_UNITS_CU_TOWN_DISTANCE => {
                let pt = crate::astar::hull::EeHullPoint { x: b as c_long, y: c as c_long };
                let closest =
                    crate::astar::area_ops::ee_astar_area_hull_closest_outline_point(crate::astar::cm_io::area(a), pt);
                let dx = pt.x.wrapping_sub(closest.x);
                let dy = pt.y.wrapping_sub(closest.y);
                i64::from(dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)))
            }
            EE_UNITS_CU_S_ANIMATION_MODEL => {
                let m = sys::gobj_model(p(unit_model(unit)), (*cx(unit)).mAnimation as usize);
                set_unit_pm_model(unit, m);
                0
            }
            EE_UNITS_CU_PM_SET_MODEL => {
                set_unit_pm_model(unit, sys::gobj_model(p(a), b as usize));
                0
            }
            EE_UNITS_CU_MODEL_SOUND1 => sys::gobj_sound(p(a), 0, b as usize) as u64 as i64,
            EE_UNITS_CU_MODEL_SOUND2 => sys::gobj_sound(p(a), 1, b as usize) as u64 as i64,
            EE_UNITS_CU_PM_SET_FOUNDATION_MODEL => {
                let g = crate::units::uu_body::game::ee_units_ub_body(
                    crate::units::uu_body::EE_UNITS_UB_DO_PLAYER_CLASS_GRAPHIC,
                    (*rts(unit)).mPlayer as u64,
                    (*uf(unit)).mUnitClass as u64,
                    0,
                    0,
                    0,
                ) as u64;
                set_unit_pm_model(unit, sys::gobj_main_model(p(g)));
                0
            }
            EE_UNITS_CU_PM_SET_ANIMATION_MODEL => {
                set_unit_pm_model(unit, sys::gobj_model(p(a), (*cx(unit)).mAnimation as usize));
                0
            }
            EE_UNITS_CU_RESIZE_TURRET_ANGLES => {
                let n = sys::gobj_vec_len(p(a), 0) as i64;
                crate::units::cu_more::game::ee_units_cu_more(
                    crate::units::cu_more::EE_UNITS_CUM_DO_RESIZE_TURRETS,
                    p(unit),
                    n,
                    0,
                    0,
                    0.0,
                    0.0,
                    0.0,
                    null_mut(),
                    null_mut(),
                );
                0
            }
            EE_UNITS_CU_MODEL_ORBITAL_COUNT | EE_UNITS_CU_GRAPHIC_ORBITAL_COUNT => sys::gobj_vec_len(p(a), 1) as i64,
            EE_UNITS_CU_UNIT_MODEL_PARTS => sys::gobj_vec_len(p(unit_model(a)), 0) as i64,
            EE_UNITS_CU_GRAPHIC_NUM_PARTS => sys::gobj_vec_len(p(a), 0) as i64,
            EE_UNITS_CUM_EFFECT_TOP => {
                let frame = if b != 0 { unit_frame(unit) } else { 0 };
                let gm = sys::gobj_model(p(unit_model(unit)), (*cx(unit)).mAnimation as usize);
                let mut top = [0.0f32; 3];
                sys::gemod_box_top(gm, frame, &mut top);
                let loc = ee_base::math::types::GeTransformation { m: unit_transform(unit) };
                let pt = loc.apply_point(ee_base::math::types::Ge3DPoint::new(top[0], top[1], top[2]));
                CUM_POINT.with(|cell| cell.set([pt.x, pt.y, pt.z]));
                0
            }
            EE_UNITS_CUM_POINT_OUT => {
                let pt = CUM_POINT.with(|cell| cell.get());
                f[0] = pt[0];
                f[1] = pt[1];
                f[2] = pt[2];
                0
            }
            EE_UNITS_CUM_LOAD_LOCATION => {
                CUM_XFORM.with(|cell| cell.set(ee_base::math::types::GeTransformation { m: unit_transform(unit) }));
                0
            }
            EE_UNITS_CUM_LOCATION_OUT => {
                let t = CUM_XFORM.with(|cell| cell.get());
                f[0] = t.m[0][3];
                f[1] = t.m[1][3];
                f[2] = t.m[2][3];
                0
            }
            EE_UNITS_CUM_SET_YPR => {
                CUM_XFORM.with(|cell| {
                    let mut t = cell.get();
                    t.set_orientation(ee_base::math::transform::RotationOrder::Ypr, f[0], f[1], f[2]);
                    cell.set(t);
                });
                0
            }
            EE_UNITS_CUM_APPLY_TRANSFORMATION => {
                let t = CUM_XFORM.with(|cell| cell.get());
                crate::units::u12a_small::game::ee_units_cu_set_transformation(p(unit), (&raw const t.m).cast(), true);
                0
            }
            EE_UNITS_CUM_GROUND_POINT => {
                let mut pt = [0.0f32; 3];
                sys::map_ground_point(0, f.as_ptr(), pt.as_mut_ptr());
                CUM_POINT.with(|cell| cell.set(pt));
                0
            }
            EE_UNITS_CUM_CLASS_GROUND => {
                let mut pt = CUM_POINT.with(|cell| cell.get());
                crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                    crate::units::cls_dispatch::EE_UNITS_BODY_GROUND_LOCATION,
                    (*uf(unit)).mUnitClass.cast(),
                    null_mut(),
                    0,
                    0,
                    0,
                    pt.as_mut_ptr(),
                );
                CUM_POINT.with(|cell| cell.set(pt));
                0
            }
            EE_UNITS_CUM_POSITION_AT_POINT => {
                let pt = CUM_POINT.with(|cell| cell.get());
                CUM_XFORM.with(|cell| {
                    let mut t = cell.get();
                    t.m[0][3] = pt[0];
                    t.m[1][3] = pt[1];
                    t.m[2][3] = pt[2];
                    cell.set(t);
                });
                0
            }
            EE_UNITS_CUM_APPLY_UP => {
                let t = CUM_XFORM.with(|cell| cell.get());
                let v = t.apply_vector(ee_base::math::types::GeVector::new(0.0, 1.0, 0.0));
                CUM_VECTOR.with(|cell| cell.set([v.x, v.y, v.z]));
                0
            }
            EE_UNITS_CUM_VECTOR_OUT => {
                let v = CUM_VECTOR.with(|cell| cell.get());
                f[0] = v[0];
                f[1] = v[1];
                f[2] = v[2];
                0
            }
            EE_UNITS_CUM_TERRAIN_PITCH => {
                let t = CUM_XFORM.with(|cell| cell.get());
                let m = {
                    let r = crate::world::WorldRead::begin();
                    crate::world::WorldView::global(&r).and_then(|w| w.map()).map_or(0, |m| m.handle())
                };
                f[0] = sys::gamecpp_map_terrain_pitch(p(m), &t.m);
                0
            }
            EE_UNITS_CUM_TERRAIN_ROLL => {
                let t = CUM_XFORM.with(|cell| cell.get());
                let m = {
                    let r = crate::world::WorldRead::begin();
                    crate::world::WorldView::global(&r).and_then(|w| w.map()).map_or(0, |m| m.handle())
                };
                f[0] = sys::gamecpp_map_terrain_roll(p(m), &t.m);
                0
            }
            EE_UNITS_CUM_SET_LOCATION => {
                let t = CUM_XFORM.with(|cell| cell.get());
                set_unit_transform(unit, t.m);
                0
            }
            EE_UNITS_CUM_HAS_MODEL => {
                i64::from(!(*uf(a)).mComplexUnit.is_null() && !sys::gobj_main_model(p(unit_model(a))).is_null())
            }
            EE_UNITS_CUM_TOP_POINT_OF => {
                let mut pt = [0.0f32; 3];
                sys::gobj_point(p(unit_model(a)), true, &mut pt);
                f[0] = pt[0];
                f[1] = pt[1];
                f[2] = pt[2];
                0
            }
            EE_UNITS_CUM_APPLY_OF => {
                let loc = ee_base::math::types::GeTransformation { m: unit_transform((*uf(a)).mComplexUnit as u64) };
                let pt = loc.apply_point(ee_base::math::types::Ge3DPoint::new(f[0], f[1], f[2]));
                CUM_POINT.with(|cell| cell.set([pt.x, pt.y, pt.z]));
                0
            }
            EE_UNITS_CUM_POSITION_OF => {
                CUM_POINT.with(|cell| cell.set(unit_position(a)));
                0
            }
            _ => return None,
        })
    }
}

/// The answer of `ee_units_eu_host`'s statement `op` (None: the C++ host answers it).
///
/// # Safety
/// As the host's: `unit` a live `EEUnit`, `a` the statement's object.
pub(crate) unsafe fn eu(op: i32, unit: u64, a: u64, b: i64, c: i64) -> Option<i64> {
    // SAFETY: the host's contract: each statement on live objects, as its C++ did
    unsafe {
        let complex = (*uf(unit)).mComplexUnit as u64;
        Some(match op {
            // the attacked unit's player's event at its tile, from (b, c)
            crate::units::eu_hit::EE_UNITS_EU_ADD_ATTACK_EVENT => {
                let r = &*rts(unit);
                add_event(r.mPlayer as u64, r.mTileX, r.mTileY, (b as c_long, c as c_long), 1, -1)
            }
            crate::units::eu_hit::EE_UNITS_EU_GATE_EFFECT_LINKED => {
                let cls = (*uf(unit)).mUnitClass as u64;
                let fx = (*at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    cls,
                    crate::world::layout::layout().class_links as usize,
                ))
                .mDamageEffect as u64;
                let target = last_linked(class_of_kind(cls, crate::units::kinds::EE_CLASS_KIND_GATE), complex);
                create_unit_effect(target, fx, 0, false);
                0
            }
            crate::units::eu_hit::EE_UNITS_EU_GATE_EFFECT_CARRIER => {
                let cls = (*uf(unit)).mUnitClass as u64;
                let fx = (*at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    cls,
                    crate::world::layout::layout().class_links as usize,
                ))
                .mDamageEffect as u64;
                let target = last_linked_carrier(class_of_kind(cls, crate::units::kinds::EE_CLASS_KIND_GATE), complex);
                create_unit_effect(target, fx, 0, false);
                0
            }
            crate::units::eu_hit::EE_UNITS_EU_MINIMAP_PING => {
                let r = &*rts(unit);
                let pt = [r.mTileX as f32, r.mTileY as f32];
                sys::rts_minimap_ping(minimap(), &pt);
                0
            }
            EE_UNITS_EU_DEATH_SOUND_PLAY => {
                let stats = (*uf(unit)).mStats as u64;
                let snd = (*at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks>(
                    stats,
                    crate::world::layout::layout().stats_links as usize,
                ))
                .mDeathSound;
                let fp = a as usize as *const f32;
                sys::snd_play_sample(snd.cast(), *fp, *fp.add(1), *fp.add(2), false, true);
                0
            }
            EE_UNITS_EU_DOPPELGANGER_TILE_SHOWN => {
                crate::units::dm_body::game::ee_units_dm_body(
                    crate::units::dm_body::EE_UNITS_DM_DO_TILE_SHOWN,
                    p(a),
                    (*rts(unit)).mTileX as i64,
                    (*rts(unit)).mTileY as i64,
                    (*rts(unit)).mPlayer as usize as i64,
                );
                0
            }
            EE_UNITS_EU_ACTIVATE_COMPLEX => {
                sys::gamecpp_world_activate(p(complex));
                0
            }
            EE_UNITS_EU_RESORT => {
                sys::gamecpp_world_resort(p(unit));
                0
            }
            EE_UNITS_EUM_DEACTIVATE => {
                sys::gamecpp_world_deactivate(p(complex));
                0
            }
            EE_UNITS_EUM_RTS_INVALIDATE => {
                sys::rts_unit_invalidate(p(unit));
                0
            }
            EE_UNITS_EU_KILL_UNIT => {
                sys::rts_player_kill_unit((*rts(unit)).mPlayer.cast(), p(unit), false);
                0
            }
            EE_UNITS_EUM_RANDOM => crate::units::uc_view::physics_random_range(b as c_long, c as c_long) as i64,
            crate::units::eu_hit::EE_UNITS_EU_APPLY_MODIFIERS => {
                let list = std::ptr::addr_of_mut!((*cx(complex)).mAffectingAreaEffects);
                let v = a as usize as *mut c_long;
                sys::screens_ael_apply_modifiers(list.cast(), 1, v, v.add(1), p(complex));
                0
            }
            // gDoppelgangerManager.GetDoppelganger(tile a, this, mPlayer->mPlayerID) != NULL (dm_body.rs)
            EE_UNITS_EU_HAS_DOPPELGANGER => {
                use crate::units::unit_geom::with_unit;
                let id = with_unit(unit, |u| u.player().map_or(0, |p| p.id() as c_long)).unwrap_or(0);
                let d = crate::units::dm_body::game::ee_units_dm_body(
                    crate::units::dm_body::EE_UNITS_DM_DO_GET,
                    p(a),
                    unit as i64,
                    id as i64,
                    0,
                );
                i64::from(d != 0)
            }
            EE_UNITS_EU_CLEAR_CAMERA_UNIT => {
                sys::screenscpp_camera_clear_unit_a();
                0
            }
            EE_UNITS_EU_CLEAR_CAMERA_UNIT_B => {
                sys::screenscpp_camera_clear_unit_b();
                0
            }
            EE_UNITS_EU_MINIMAP_MOVE => {
                let (x, y) = ((*rts(unit)).mTileX, (*rts(unit)).mTileY);
                sys::gamecpp_minimap_move_unit(minimap(), p(unit), x, y, b as c_long, c as c_long);
                0
            }
            // gContinentManager (astar cm_inline.rs)
            EE_UNITS_EU_CONTINENT_AT => crate::astar::cm_inline::ee_astar_cm_unit_continent_at(cm(), unit) as i64,
            EE_UNITS_EU_MAP_SIZE => map_size(b),
            // gWorld.mPlayers[b]->mSavedGroups.Reset(c, 1)
            crate::units::eu_hit::EE_UNITS_EU_STATS_RESET => {
                let t = crate::world::WorldRead::begin();
                let player = crate::world::WorldView::global(&t).and_then(|w| w.player(b as usize));
                player.map_or(0, |pl| stats(pl.handle(), 1, c))
            }
            crate::units::eu_hit::EE_UNITS_EU_POST_424 => post_424(),
            EE_UNITS_EU_INFLUENCE_REMOVE => influence(false, unit, (*rts(unit)).mTileX, (*rts(unit)).mTileY),
            EE_UNITS_EU_INFLUENCE_ADD => influence(true, unit, b as c_long, c as c_long),
            EE_UNITS_EU_CONTINENT_CATEGORY => continent_category(a),
            // gWorld.mPlayers[b] != NULL && its mComputerPlayer != NULL && that one's mUnitsState != NULL
            crate::units::eu_hit::EE_UNITS_EU_HAS_UNITS_STATE => {
                let t = crate::world::WorldRead::begin();
                let player = crate::world::WorldView::global(&t).and_then(|w| w.player(b as usize));
                i64::from(player.is_some_and(|pl| {
                    let cp = (*crate::units::player_objects::objects_of(pl.handle())).mComputerPlayer as u64;
                    cp != 0 && !(*crate::cp::objects::objects_of(cp)).mUnitsState.is_null()
                }))
            }
            // EECombatDamageEffect{mHitPoints, b, mStats->mMaxHitPoints, effect a's GetParam2()} (combat captured.rs)
            crate::units::eu_hit::EE_UNITS_EU_DAMAGE_EFFECT_FORMULA => {
                let effect = &*at::<ee_data::tables::EeDataGraphicEffectFields>(
                    a,
                    crate::world::layout::layout().graphic_effect_fields as usize,
                );
                let input = crate::combat::EeCombatDamageEffectIn {
                    old_hit_points: (*uf(unit)).mHitPoints as i32,
                    hit_points: b as i32,
                    max_hit_points: (*crate::units::rec::stats(unit)).mMaxHitPoints as i32,
                    threshold: effect.mParam2,
                };
                crate::combat::captured::ee_combat_damage_effect_captured(&input) as i64
            }
            // the forests (astar records; cm_world.rs): GetForestAt(this), a's GetNextRenewal() <= the game time
            // (unsigned), RegrowTrees(this's tile, b, c), SetNextRenewal(b)
            EE_UNITS_EUM_FOREST => crate::astar::cm_inline::ee_astar_cmq_unit_area_at(cm(), 1, unit) as i64,
            EE_UNITS_EUM_FOREST_DUE => i64::from(
                crate::astar::cm_io::forest(a).next_renewal <= crate::units::cu_view::game_time() as c_long as c_ulong,
            ),
            EE_UNITS_EUM_REGROW => {
                crate::astar::cm_world::ee_astar_forest_regrow(
                    a,
                    (*rts(unit)).mTileX,
                    (*rts(unit)).mTileY,
                    b as c_long,
                    c as c_long,
                );
                0
            }
            EE_UNITS_EUM_SET_NEXT_RENEWAL => {
                crate::astar::cm_io::forest(a).next_renewal = b as c_long as c_ulong;
                0
            }
            // (a or this)->mUnitClass->mShotEffect != NULL && its mKind == kEffect3DTracers
            crate::units::eu_hit::EE_UNITS_EU_SHOOTS_TRACERS => {
                let other = if a != 0 { a } else { unit };
                let layout = crate::world::layout::layout();
                let links = &*at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    (*uf(other)).mUnitClass as u64,
                    layout.class_links as usize,
                );
                let effect = links.mShotEffect as u64;
                i64::from(
                    effect != 0
                        && (*at::<ee_data::tables::EeDataGraphicEffectFields>(
                            effect,
                            layout.graphic_effect_fields as usize,
                        ))
                        .mKind as i64
                            == crate::game_ids::EEEffectKind::kEffect3DTracers as i64,
                )
            }
            // mPlayer->AddOffMapUnit(this): its lists' off-map entry at the unit's tile and the game time
            EE_UNITS_EU_ADD_OFF_MAP => {
                let player = (*rts(unit)).mPlayer as u64;
                let time = if physics() != 0 { crate::units::cu_view::game_time() } else { 0 };
                crate::units::player_lists::ee_units_off_map(
                    (*crate::units::player_objects::objects_of(player)).mLists,
                    0,
                    unit,
                    (*rts(unit)).mTileX,
                    (*rts(unit)).mTileY,
                    time as c_ulong,
                );
                0
            }
            EE_UNITS_EU_CONTINENT_BY_ID => continent_by_id(b as u16),
            // gDataPreLoading->PostUnloadUnitClass / PostLoadUnitClass(mPlayer->mPlayerID, mUnitClass->mUnitType)
            EE_UNITS_EUM_POST_UNLOAD => {
                preload_post(0x409, (*rts(unit)).mPlayer as u64, (*crate::units::rec::class(unit)).mUnitType as c_long);
                0
            }
            EE_UNITS_EUM_POST_LOAD => {
                preload_post(0x404, (*rts(unit)).mPlayer as u64, (*crate::units::rec::class(unit)).mUnitType as c_long);
                0
            }
            EE_UNITS_EU_CONTINENT_ID => {
                i64::from(crate::astar::cm_inline::ee_astar_cm_continent_id_at(cm(), b as c_long, c as c_long))
            }
            // the camera's unit b (ee_game app camera_ffi.rs) resolved is this unit
            EE_UNITS_EU_CAMERA_UNIT_IS_THIS => {
                let id = sys::app_camera_unit(b as u32);
                i64::from(crate::units::ffi::ee_units_resolve(id) as u64 == unit)
            }
            EE_UNITS_EUM_UNLOAD_MEDIA => {
                player_class_media(
                    (*rts(unit)).mPlayer as u64,
                    (*crate::units::rec::class(unit)).mUnitType as c_long,
                    crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                );
                0
            }
            EE_UNITS_EUM_SET_CLASS_MEDIA => {
                player_class_media(
                    (*rts(unit)).mPlayer as u64,
                    (*crate::units::rec::class(unit)).mUnitType as c_long,
                    crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                );
                0
            }
            EE_UNITS_EUM_FOREST_TILES => i64::from(crate::astar::cm_io::area_tile_count(a)),
            _ => return None,
        })
    }
}

/// The answer of the sight host's statement `op` (the tile sight's and the cloaking utilities'; None: the C++ host
/// answers it). `a`, `b` objects, `c`, `d` values.
///
/// # Safety
/// As the host's: live objects.
pub(crate) unsafe fn sight(op: i32, a: u64, b: u64, c: i64, d: i64, f: &mut [f32; 3]) -> Option<i64> {
    use crate::units::dm_body::{game::ee_units_dm_body, EE_UNITS_DM_DO_TILE_HIDDEN, EE_UNITS_DM_DO_TILE_SHOWN};
    // SAFETY: the host's contract
    unsafe {
        Some(match op {
            crate::units::tile_sight_host::EE_UNITS_TILE_SIGHT_SHOWN => {
                ee_units_dm_body(EE_UNITS_DM_DO_TILE_SHOWN, p(a), c as c_long as i64, d as c_long as i64, b as i64);
                0
            }
            crate::units::tile_sight_host::EE_UNITS_TILE_SIGHT_HIDDEN => {
                ee_units_dm_body(EE_UNITS_DM_DO_TILE_HIDDEN, p(a), b as i64, 0, 0);
                0
            }
            crate::units::sight_host::EE_UNITS_SIGHT_ENABLED => sight_updates(),
            // the unit's tech tree node's kind (-1: none)
            crate::units::sight_host::EE_UNITS_SIGHT_U_NODE_KIND => node_kind(a) as i32 as i64,
            // the player a's first sighting: mSavedGroups.Reset(0x18, 1)
            crate::units::tile_sight_host::EE_UNITS_TILE_SIGHT_FIRST => stats(a, 1, 0x18),
            crate::units::sight_host::EE_UNITS_SIGHT_SHOW | crate::units::sight_host::EE_UNITS_SIGHT_SHOW_OFF => {
                let on = op == crate::units::sight_host::EE_UNITS_SIGHT_SHOW;
                sys::gamecpp_minimap_count_cell(minimap(), c as c_long, d as c_long, on);
                0
            }
            crate::units::uu_cloak::EE_UNITS_CK_FREE_CAMERA => free_camera(),
            crate::units::uu_cloak::EE_UNITS_CK_SPACE_MAP => is_space_map(),
            // `gWorld.mMap`'s AddSight / RemoveSight of player a at (f[0], f[1]) with the wonder sight radius
            crate::units::sight_host::EE_UNITS_SIGHT_WONDER | crate::units::sight_host::EE_UNITS_SIGHT_WONDER_OFF => {
                let radius = f32::from_bits(world_float(W::kWorldWonderSightRadius as u32, false) as u32);
                let add = op == crate::units::sight_host::EE_UNITS_SIGHT_WONDER;
                sys::gamecpp_mx_sight(p(world_map()), p(a), f[0], f[1], radius, false, add);
                0
            }
            // the mesh's ReferenceTile / DereferenceTile of the tile (c, d)
            crate::units::sight_host::EE_UNITS_SIGHT_SHOW_TILE => world_mesh_q(MAP_Q_REFERENCE_TILE, c, d),
            crate::units::sight_host::EE_UNITS_SIGHT_SHOW_TILE_OFF => world_mesh_q(MAP_Q_DEREFERENCE_TILE, c, d),
            // `DestroyEffect` of the handle in c's low 32 bits
            crate::units::uu_cloak::EE_UNITS_CK_DESTROY_EFFECT => destroy_effect(c as u32),
            crate::units::uu_cloak::EE_UNITS_CK_CONTINENT => i64::from(
                crate::astar::cm_queries::ee_astar_cmq_region_id(cm(), c as c_long, d as c_long, PATH_NON_SPACE),
            ),
            // unit a's AddCenterOffset of f[0], f[1] (cu_more.rs)
            crate::units::sight_host::EE_UNITS_SIGHT_CENTER => {
                let (x, y) = (f[0], f[1]);
                let out = f.as_mut_ptr();
                crate::units::cu_more::game::ee_units_cu_more(
                    crate::units::cu_more::EE_UNITS_CUM_DO_CENTER_OFFSET,
                    p(a),
                    0,
                    0,
                    0,
                    x,
                    y,
                    0.0,
                    out,
                    out.add(1),
                );
                0
            }
            _ => return None,
        })
    }
}

/// The answer of the doppelganger hosts' statement `op` (`ee_units_dop_host`'s with `dop`, else
/// `ee_units_dm_host`'s; None: the C++ host answers it).
///
/// # Safety
/// As the hosts': live objects.
pub(crate) unsafe fn dop(op: i32, unit: u64, a: u64, b: i64, c: i64) -> Option<i64> {
    // SAFETY: the host's contract
    unsafe {
        Some(match op {
            crate::units::dop_file::EE_UNITS_DOP_MESH_Z => mesh_z_bits(b, c),
            crate::units::dop_repair::EE_UNITS_DOP_OWN_TECH_NODE => {
                tech_node_ptr((*rts(unit)).mPlayer as u64, (*crate::units::rec::class(unit)).mTechnology as i64) as i64
            }
            crate::units::dop_file::EE_UNITS_DOP_MODEL_FOUNDATION => {
                let model = crate::units::uu_body::game::ee_units_ub_body(
                    crate::units::uu_body::EE_UNITS_UB_DO_PLAYER_CLASS_GRAPHIC,
                    (*rts(a)).mPlayer as u64,
                    (*uf(b as u64)).mUnitClass as u64,
                    0,
                    0,
                    0,
                ) as usize as *mut crate::units::obj_fields::EeCxxGraphicObject;
                (*crate::units::obj_fields::EeUnitsComplexDopFields::of(unit)).mModel = model;
                0
            }
            crate::units::dop_file::EE_UNITS_DOP_MODEL_OF => {
                let model = unit_model(a) as usize as *mut crate::units::obj_fields::EeCxxGraphicObject;
                (*crate::units::obj_fields::EeUnitsComplexDopFields::of(unit)).mModel = model;
                0
            }
            crate::units::dop_more::EE_UNITS_DOPX_OLD_FOUNDATION => {
                let cls = (*uf(unit)).mUnitClass as u64;
                let is_land = crate::units::cu_fwd_view::class_test(
                    crate::units::cls_dispatch::EE_UNITS_BODY_IS_LAND_BUILDING,
                    cls,
                ) != 0;
                let val = is_land
                    && (*crate::units::rec::class(unit)).mUnitType
                        != crate::unit_ids::EEUnitTypeID::kUnitTypeFarm as c_ulong
                    && !(*cx(unit)).mIsBuilt
                    && (*uf(unit)).mHitPoints == 1;
                (*cx(unit)).mIsFoundation = val;
                i64::from(val)
            }
            // goal a's RepairPointers(b, c), its location goal's auto-waypoint flag (cast: 0 when not a location goal)
            crate::units::dop_repair::EE_UNITS_DOP_GOAL_REPAIR => {
                goal_call(rg::EE_UNITS_GOAL_REPAIR, a, b as c_ulong as u64, c as c_ulong as u64) as c_long as i64
            }
            crate::units::dop_repair::EE_UNITS_DOP_LOCATION_AUTO => {
                i64::from(goal_calls::ee_units_location_goal_of(a).auto_waypoint)
            }
            crate::units::dop_repair::EE_UNITS_DOP_IS_AUTO_WAYPOINT_GOAL => {
                let goal = goal_cast(a, K::kGoalLocation);
                i64::from(goal != 0 && goal_calls::ee_units_location_goal_of(goal).auto_waypoint)
            }
            crate::units::dop_repair::EE_UNITS_DOP_AREA_EFFECTS_CLEAR => {
                sys::screens_ael_clear(std::ptr::addr_of_mut!((*cx(unit)).mAreaEffects).cast());
                0
            }
            // EEFindLoadedGhost(b): the unit made for the ghost, when it is a complex unit
            crate::units::dop_repair::EE_UNITS_DOP_FIND_LOADED_GHOST => find_loaded_ghost(b as c_ulong) as i64,
            // gDataPreLoading->PostLoadTechnology(GetPlayer()->mPlayerID, b), PostLoadUnitClass(.., its class's type)
            crate::units::dop_repair::EE_UNITS_DOP_POST_LOAD_TECHNOLOGY => {
                preload_post(0x40a, (*rts(unit)).mPlayer as u64, b as c_long);
                0
            }
            crate::units::dop_more::EE_UNITS_DOPX_POST_LOAD_CLASS => {
                preload_post(0x404, (*rts(unit)).mPlayer as u64, (*crate::units::rec::class(unit)).mUnitType as c_long);
                0
            }
            crate::units::dop_repair::EE_UNITS_DOP_PAST_LAST_FRAME => {
                let model = unit_stats_model(unit) as u64;
                let anim = (*cx(unit)).mAnimation as usize;
                let last = (*crate::units::rec::graphic(model)).mLastFrames[anim];
                i64::from(last <= unit_frame(unit))
            }
            crate::units::dop_repair::EE_UNITS_DOP_RESTART_ANIMATION => {
                let model = unit_stats_model(unit) as u64;
                let anim = (*cx(unit)).mAnimation as usize;
                let start = (*crate::units::rec::graphic(model)).mStartFrames[anim];
                crate::units::cu_small::game::ee_units_cu_small(
                    crate::units::cu_small::EE_UNITS_CU_S_DO_SET_ANIMATION_FRAME,
                    p(unit),
                    null_mut(),
                    start as i64,
                );
                0
            }
            crate::units::dop_file::EE_UNITS_DOP_WRITE_MODEL_ID => {
                let dop = &*crate::units::obj_fields::EeUnitsComplexDopFields::of(unit);
                let media_id = (*crate::units::rec::graphic(dop.mModel as u64)).mMediaIndex as c_long;
                let mut io =
                    crate::units::player_save::EeUnitsPlayerSaveIo { i: i64::from(media_id), ..Default::default() };
                i64::from(crate::units::save_prim::game::ee_units_save_primitive(
                    p(a),
                    crate::units::player_save::EE_UNITS_PLAYER_SAVE_WRITE_LONG,
                    &mut io,
                ))
            }
            crate::units::dop_file::EE_UNITS_DOP_LOAD_MEDIA => {
                let dop = &*crate::units::obj_fields::EeUnitsComplexDopFields::of(unit);
                sys::media_load(dop.mModel.cast(), true);
                0
            }
            crate::units::dop_more::EE_UNITS_DOPX_UNLOAD_MODEL => {
                let dop = &*crate::units::obj_fields::EeUnitsComplexDopFields::of(unit);
                sys::media_load(dop.mModel.cast(), false);
                0
            }
            crate::units::dop_more::EE_UNITS_DOPX_MEDIA => sys::media_get(b as c_ulong) as u64 as i64,
            crate::units::dop_more::EE_UNITS_DOPX_LOAD_MEDIA => i64::from(sys::media_load(p(a), true)),
            crate::units::dop_more::EE_UNITS_DOPX_UNLOAD_CLASS_MEDIA => {
                player_class_media(
                    (*rts(unit)).mPlayer as u64,
                    (*crate::units::rec::class(unit)).mUnitType as c_long,
                    crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                );
                0
            }
            crate::units::dop_repair::EE_UNITS_DOP_MODEL_PARTS => sys::gobj_vec_len(p(unit_model(unit)), 0) as i64,
            crate::units::dop_repair::EE_UNITS_DOP_TAGS_EXCEEDED => {
                let model = unit_stats_model(unit);
                let tags = sys::gobj_tag_points(model, (*cx(unit)).mAnimation as usize) as *const TagList;
                i64::from(!tags.is_null() && (*tags).size as c_ulong <= (*cx(unit)).mWeaponTagPoint)
            }
            crate::units::dop_load::EE_UNITS_DOP_MODEL_PARTS_OR_ZERO => {
                let m = unit_model(unit);
                if m != 0 {
                    sys::gobj_vec_len(p(m), 0) as i64
                } else {
                    0
                }
            }
            crate::units::dop_more::EE_UNITS_DOPX_CLAMP_FRAME => {
                let dop = &mut *crate::units::obj_fields::EeUnitsComplexDopFields::of(unit);
                let gm = sys::gobj_main_model(p(a));
                let last = sys::gemod_frame_count(gm).wrapping_sub(1);
                if dop.mFrame > last {
                    dop.mFrame = last;
                }
                0
            }
            _ => return None,
        })
    }
}

/// `EEFindLoadedGhost(id)`: the unit made for the ghost, when it is a complex unit (0: none).
///
/// # Safety
/// On the simulation thread, the world live.
pub(crate) unsafe fn find_loaded_ghost(id: c_ulong) -> u64 {
    // SAFETY: the caller's contract; a found unit is live
    unsafe {
        let u = sys::gamecpp_find_loaded_ghost_unit(id) as u64;
        let kinds = &crate::units::kinds::EE_UNIT_OBJECT_KINDS;
        if u != 0
            && kinds[(*rts(u)).mObjectKind.mValue as u8 as usize] & crate::units::kinds::EE_OBJECT_KIND_COMPLEX_UNIT
                != 0
        {
            u
        } else {
            0
        }
    }
}

/// The answer of `ee_units_dm_host`'s statement `op` (None: the C++ host answers it).
///
/// # Safety
/// As the host's: live objects.
pub(crate) unsafe fn dm(op: i32, a: u64, b: i64, c: i64) -> Option<i64> {
    use crate::units::dm_body::*;
    // SAFETY: the host's contract
    unsafe {
        Some(match op {
            EE_UNITS_DM_RESTORABLE => {
                sys::gamecpp_state_doppelganger_push(p(a));
                0
            }
            EE_UNITS_DM_TILE_ADD => {
                sys::gamecpp_tile_add_doppelganger(p(a), p(b as u64));
                0
            }
            EE_UNITS_DM_TILE_REMOVE => {
                sys::gamecpp_tile_remove_image(p(a), p(b as u64));
                0
            }
            // the doppelganger's minimap dot: added at unit b's tile (a wall's when c), removed at (b, c)
            EE_UNITS_DM_MINIMAP_ADD => {
                let u = b as u64;
                let (x, y) = ((*rts(u)).mTileX, (*rts(u)).mTileY);
                sys::gamecpp_minimap_doppelganger(minimap(), p(a), x, y, c != 0, true);
                0
            }
            EE_UNITS_DM_MINIMAP_REMOVE | EE_UNITS_DM_MINIMAP_REMOVE_WALL => {
                let wall = op == EE_UNITS_DM_MINIMAP_REMOVE_WALL;
                sys::gamecpp_minimap_doppelganger(minimap(), p(a), b as c_long, c as c_long, wall, false);
                0
            }
            // GetTechTreeNode() != NULL && its mData->mKind == 4 (a wonder)
            EE_UNITS_DM_IS_WONDER => i64::from(node_kind(a) == 4),
            EE_UNITS_DM_IS_SEEN_BY => i64::from(crate::combat::cg_query::ee_units_cgq_is_seen_by(a, b as u64, true)),
            crate::units::dm_dop::EE_UNITS_DM_DG_LOAD_MEDIA | crate::units::dm_dop::EE_UNITS_DM_DG_UNLOAD_MEDIA => {
                let dop = &*crate::units::obj_fields::EeUnitsDopFields::of(a);
                let model = unit_stats_model(dop.mUnit as u64);
                sys::media_load(model, op == crate::units::dm_dop::EE_UNITS_DM_DG_LOAD_MEDIA);
                0
            }
            _ => return None,
        })
    }
}

/// `gWorld.mMap->mTerrainMesh->GetMeshZ(x, y)` of the floats in the low 32 bits of `x` and `y`, as bits
pub(crate) fn mesh_z_bits(x: i64, y: i64) -> i64 {
    // SAFETY: the world's live map
    i64::from(unsafe { sys::map_mesh_z(0, f32::from_bits(x as u32), f32::from_bits(y as u32)) }.to_bits())
}

/// `EEMap::IsEdgeTile(x, y)` of the world's map (the record's edge sums)
pub(crate) fn is_edge_tile(x: c_long, y: c_long) -> bool {
    // SAFETY: the simulation thread's read of the live world; the live map's record (plain members)
    let t = unsafe { crate::world::WorldRead::begin() };
    let Some(m) = crate::world::WorldView::global(&t).and_then(|w| w.map()).map(|m| unsafe { *m.rts().ptr() }) else {
        return false;
    };
    x.wrapping_add(y) == m.mL195608
        || y.wrapping_sub(x) == m.mL195610
        || x.wrapping_add(y) == m.mL19560C
        || x.wrapping_sub(y) == m.mL195610
}

thread_local! {
    /// The unit bodies' shared point and tile (EEUnitAI.cpp's sUhPoint and sUhXY until sim round 1): each set or
    /// cleared where the bodies' locals were declared.
    static UH_POINT: std::cell::Cell<[f32; 3]> = const { std::cell::Cell::new([0.0; 3]) };
    static UH_XY: std::cell::Cell<[c_long; 2]> = const { std::cell::Cell::new([0; 2]) };
}

/// The answer of `ee_units_uh_host`'s map statements and of the ones that share their point and tile (None: the C++
/// host answers `op`).
///
/// # Safety
/// As the host's: the ids name units of the world, the objects are live, on the simulation thread.
pub(crate) unsafe fn uh_map(op: i32, a: u64, b: u64, c: i64, d: i64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::goal_spec::resolve;
    use crate::units::uh_body::*;
    // SAFETY: the host's contract
    unsafe {
        Some(match op {
            // `gWorld.GetMap()->GetHeight(GE3DPoint(f[0], f[1], 0))`
            EE_UNITS_UH_MAP_HEIGHT => {
                f[0] = sys::map_mesh_z(0, f[0], f[1]);
                0
            }
            EE_UNITS_UH_CLOSEST_TILE => {
                let point = [f[0], f[1], 0.0];
                UH_POINT.set(point);
                let mut xy = [c as c_long, d as c_long];
                let [x, y] = &mut xy;
                let tile = sys::map_closest_tile(0, point.as_ptr(), x, y);
                UH_XY.set(xy);
                tile as i64
            }
            EE_UNITS_UH_X => UH_XY.get()[0] as i64,
            EE_UNITS_UH_Y => UH_XY.get()[1] as i64,
            // `ComplexOf(a)->GetNearestFootprintTile(` node b's unit `, &x, &y)`
            EE_UNITS_UH_NEAREST_FOOTPRINT => {
                let mut xy = [c as c_long, d as c_long];
                let [x, y] = &mut xy;
                let other = *((b + crate::world::layout::layout().unit_node_unit) as usize as *const u64);
                crate::units::eu_body::game::ee_units_eu_nearest_footprint_tile(p(resolve(a as u32)), p(other), x, y);
                UH_XY.set(xy);
                0
            }
            EE_UNITS_UH_NODE_CALAMITY_CLASS => {
                sys::g_calamity_class((*crate::units::rec::node_data(b)).mCalamity as c_ulong) as usize as i64
            }
            EE_UNITS_UH_CLEAR_AIR_TRAFFIC => {
                let u = resolve(a as u32);
                let player = (*rts(u)).mPlayer as u64;
                let idx = (*crate::units::rec::class(u)).mAirTrafficType as usize - 1;
                let atc = (*crate::units::player_objects::objects_of(player)).mAirTraffic[idx];
                crate::units::atc::ee_units_atc_clear_airport_queue(atc, p(u), 0);
                0
            }
            EE_UNITS_UH_GROUND_POINT => {
                let input = [f[0], f[1], 0.0];
                let mut pt = [0.0f32; 3];
                sys::map_ground_point(0, input.as_ptr(), pt.as_mut_ptr());
                UH_GROUND.set(pt);
                0
            }
            EE_UNITS_UH_RESET_TRANSFORMATION => {
                UH_TRANSFORMATION.set(ee_base::math::types::GeTransformation::default());
                0
            }
            EE_UNITS_UH_FACE_PI => {
                UH_TRANSFORMATION.with(|t| {
                    let mut m = t.get();
                    m.set_orientation(ee_base::math::transform::RotationOrder::Ypr, std::f32::consts::PI, 0.0, 0.0);
                    t.set(m);
                });
                0
            }
            EE_UNITS_UH_POSITION_AT_GROUND => {
                let pt = UH_GROUND.get();
                UH_TRANSFORMATION.with(|t| {
                    let mut m = t.get();
                    m.m[0][3] = pt[0];
                    m.m[1][3] = pt[1];
                    m.m[2][3] = pt[2];
                    t.set(m);
                });
                0
            }
            EE_UNITS_UH_CREATE_AT => {
                let m = UH_TRANSFORMATION.get();
                crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                    crate::units::cls_dispatch::EE_UNITS_BODY_CREATE_UNIT_AT,
                    p(class_at(c as usize)),
                    null_mut(),
                    0,
                    std::ptr::addr_of!(m) as usize as i64,
                    (d as c_long as i64) * 2,
                    null_mut(),
                )
            }
            EE_UNITS_UH_UPGRADE_CREATION_SOUND => {
                let t = crate::world::WorldRead::begin();
                let w = crate::world::WorldView::global(&t).expect("live world");
                let pl = w.player(d as usize).expect("live player");
                let unit_type = (*at::<crate::world::unit_class_fields::EeUnitsUnitClassFields>(
                    class_at(c as usize),
                    crate::world::layout::layout().unit_class_fields as usize,
                ))
                .mUnitType as usize;
                let upg = crate::units::player_upgrades::at(pl.handle(), unit_type);
                (*at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks>(
                    upg,
                    crate::world::layout::layout().stats_links as usize,
                ))
                .mCreationSound as usize as i64
            }
            EE_UNITS_UH_PLAY_SOUND => {
                sys::snd_play_sample(p(b), 0.0, 0.0, 1.0, true, false);
                0
            }
            EE_UNITS_UH_RESET_POINT => {
                UH_POINT.set([0.0; 3]);
                0
            }
            // player b's event at (c, d), text a
            EE_UNITS_UH_PLAYER_EVENT => add_event(b, c as c_long, d as c_long, NO_SOURCE, 2, a as i32 as c_long),
            // calamity class b's `CanCastAt(ComplexOf(a), the point, c's low and high words, true, unit d or NULL)`
            EE_UNITS_UH_CAN_CAST_AT => {
                let at = UH_POINT.get();
                let target = if d as u32 != 0xffff_ffff { resolve(d as u32) } else { 0 };
                i64::from(sys::gamecpp_calamity_class_can_cast(
                    p(b),
                    p(resolve(a as u32)),
                    &at,
                    c as i32 as c_ulong,
                    (c >> 32) as i32 as c_ulong,
                    true,
                    p(target),
                ))
            }
            _ => return None,
        })
    }
}

/// The answer of `ee_units_ghost_host`'s statement `op` (None: the C++ host answers it).
pub(crate) fn ghost(op: i32, ghost: u64, a: u64, b: i64, c: i64) -> Option<i64> {
    match op {
        // gDataPreLoading->PostLoadUnitClass(player a's id, b), PostUnloadUnitClass(the ghost's player's, its class's)
        crate::units::ghost_body::EE_UNITS_GHOST_LOCK_ENTER => Some(ghost_lock(true)),
        crate::units::ghost_body::EE_UNITS_GHOST_AIRPORT_TILE_SIZE => Some(unsafe {
            let cls = class_at(crate::unit_ids::EEUnitTypeID::kUnitTypeAirport as usize);
            (*at::<crate::world::unit_class_fields::EeUnitsUnitClassFields>(
                cls,
                crate::world::layout::layout().unit_class_fields as usize,
            ))
            .mTileSize as i64
        }),
        crate::units::ghost_body::EE_UNITS_GHOST_LOCATION_TO_TILE => {
            // SAFETY: a live ghost (its record at offset 0)
            unsafe {
                let g = &mut *(ghost as usize as *mut crate::units::obj_fields::EeUnitsGhostFields);
                crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                    crate::units::cls_dispatch::EE_UNITS_BODY_LOCATION_TO_TILE,
                    g.mUnitClass.cast(),
                    null_mut(),
                    a,
                    std::ptr::addr_of_mut!(g.mTileX) as usize as i64,
                    std::ptr::addr_of_mut!(g.mTileY) as usize as i64,
                    null_mut(),
                );
            }
            Some(0)
        }
        crate::units::ghost_make::EE_UNITS_GHOST_GATE_CLASS => {
            Some(unsafe { class_of_kind(a, crate::units::kinds::EE_CLASS_KIND_GATE) } as i64)
        }
        crate::units::ghost_more::EE_UNITS_GHOST_M_READ_ULONG => {
            let mut io = crate::units::player_save::EeUnitsPlayerSaveIo::default();
            // SAFETY: live FSFile and output ulong
            let r = unsafe {
                crate::units::save_prim::game::ee_units_save_primitive(
                    p(a),
                    crate::units::player_save::EE_UNITS_PLAYER_SAVE_READ_ULONG,
                    &mut io,
                )
            };
            unsafe { *(b as usize as *mut c_ulong) = io.i as c_ulong };
            Some(i64::from(r))
        }
        crate::units::ghost_more::EE_UNITS_GHOST_M_WRITE_ULONG => {
            let mut io =
                crate::units::player_save::EeUnitsPlayerSaveIo { i: b as c_ulong as i64, ..Default::default() };
            // SAFETY: live FSFile
            let r = unsafe {
                crate::units::save_prim::game::ee_units_save_primitive(
                    p(a),
                    crate::units::player_save::EE_UNITS_PLAYER_SAVE_WRITE_ULONG,
                    &mut io,
                )
            };
            Some(i64::from(r))
        }
        crate::units::ghost_more::EE_UNITS_GHOST_M_SET_CLASS_MEDIA => {
            // SAFETY: live ghost (record at offset 0)
            unsafe {
                let g = &*(ghost as usize as *const crate::units::obj_fields::EeUnitsGhostFields);
                player_class_media(
                    g.mPlayer as u64,
                    b as c_long,
                    crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                );
            }
            Some(0)
        }
        crate::units::ghost_more::EE_UNITS_GHOST_M_UNLOAD_CLASS_MEDIA => {
            // SAFETY: live ghost (record at offset 0)
            unsafe {
                let g = &*(ghost as usize as *const crate::units::obj_fields::EeUnitsGhostFields);
                let unit_type = (*at::<crate::world::unit_class_fields::EeUnitsUnitClassFields>(
                    g.mUnitClass as u64,
                    crate::world::layout::layout().unit_class_fields as usize,
                ))
                .mUnitType as c_long;
                player_class_media(
                    g.mPlayer as u64,
                    unit_type,
                    crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                );
            }
            Some(0)
        }
        crate::units::ghost_more::EE_UNITS_GHOST_M_WRITE_PLAYER_ID => {
            // SAFETY: live ghost and FSFile
            let pid = unsafe {
                let g = &*(ghost as usize as *const crate::units::obj_fields::EeUnitsGhostFields);
                player_id_of(g.mPlayer as u64)
            };
            let mut io = crate::units::player_save::EeUnitsPlayerSaveIo { i: pid as i64, ..Default::default() };
            let r = unsafe {
                crate::units::save_prim::game::ee_units_save_primitive(
                    p(a),
                    crate::units::player_save::EE_UNITS_PLAYER_SAVE_WRITE_ULONG,
                    &mut io,
                )
            };
            Some(i64::from(r))
        }
        crate::units::ghost_body::EE_UNITS_GHOST_LOCK_LEAVE => Some(ghost_lock(false)),
        // gWorld.GetMap()->GetTile(b, c)->mTerrainType
        crate::units::ghost_body::EE_UNITS_GHOST_TILE_TERRAIN => {
            // SAFETY: the one world's map, read on the thread that holds it
            let t = unsafe { crate::world::WorldRead::begin() };
            let w = crate::world::WorldView::global(&t);
            Some(w.and_then(|w| w.map()).and_then(|m| m.tile(b, c)).map_or(0, |tile| tile.terrain_type()))
        }
        // the unit a's Dereference()
        crate::units::ghost_body::EE_UNITS_GHOST_UNIT_DEREFERENCE => {
            // SAFETY: a live unit
            unsafe { crate::units::cu_fwd_view::unit_dereference(a) };
            Some(0)
        }
        // the tile node a's mUnit != NULL && gUnitSetManager.Contains(its class's type, the ghost's mUnitSet)
        crate::units::ghost_body::EE_UNITS_GHOST_NODE_IN_SET => {
            // SAFETY: a live tile node (its unit first), the ghost's record, the unit's class
            unsafe {
                let u = *(a as usize as *const u64);
                let set = (*(ghost as usize as *const crate::units::obj_fields::EeUnitsGhostFields)).mUnitSet;
                Some(i64::from(
                    u != 0
                        && crate::app::unit_sets::ee_unit_sets_contains(
                            set as c_ulong as usize,
                            (*crate::units::rec::class(u)).mUnitType as c_long as u32,
                        ),
                ))
            }
        }
        crate::units::ghost_more::EE_UNITS_GHOST_M_POST_LOAD => {
            // SAFETY: a live player
            unsafe { preload_post(0x404, a, b as c_long) };
            Some(0)
        }
        crate::units::ghost_more::EE_UNITS_GHOST_M_POST_UNLOAD => {
            // SAFETY: a live ghost (its record at its address), its player and class
            unsafe {
                let g = &*(ghost as usize as *const crate::units::obj_fields::EeUnitsGhostFields);
                let t = crate::world::WorldRead::begin();
                let class = crate::world::ClassView::of(&t, g.mUnitClass as u64).map_or(0, |k| k.unit_type());
                preload_post(0x409, g.mPlayer as u64, class as c_long);
            }
            Some(0)
        }
        crate::units::ghost_make::EE_UNITS_GHOST_CLEAR_GHOSTS => {
            // SAFETY: the one world's address
            unsafe { sys::gamecpp_world_clear_ghosts(p(crate::world::layout::layout().world_address)) };
            Some(0)
        }
        crate::units::ghost_more::EE_UNITS_GHOST_M_FREE_CAMERA => Some(free_camera()),
        // the world's mesh: GetZ(b, c), GetMeshZ(b, c as floats) as bits; the map's raised corners and edge test
        // `EECanPlace(the ghost's player, its class's type, the point a, b, c, 0, 0)` (uu_adapt.rs)
        crate::units::ghost_body::EE_UNITS_GHOST_CAN_PLACE_AT => {
            // SAFETY: a live ghost (its record at its address), its class; the caller's point
            unsafe {
                let g = &*(ghost as usize as *const crate::units::obj_fields::EeUnitsGhostFields);
                let t = crate::world::WorldRead::begin();
                let class = crate::world::ClassView::of(&t, g.mUnitClass as u64).map_or(0, |k| k.unit_type());
                Some(i64::from(crate::units::uu_adapt::ee_units_uu_can_place_at(
                    free_camera() != 0,
                    g.mPlayer as u64,
                    class as c_long,
                    a as usize as *const [f32; 3],
                    b as c_long,
                    c as c_long,
                    false,
                    0,
                )))
            }
        }
        crate::units::ghost_body::EE_UNITS_GHOST_TERRAIN_Z => Some(world_mesh_q(MAP_Q_Z_BITS, b, c)),
        crate::units::ghost_body::EE_UNITS_GHOST_MESH_Z => Some(mesh_z_bits(b, c)),
        crate::units::ghost_make::EE_UNITS_GHOST_RAISED_CORNERS => {
            // SAFETY: the world's live map
            Some(i64::from(unsafe {
                sys::gamecpp_map_raised_corners(p(world_map()), b as c_long as c_ulong, c as c_long as c_ulong)
            }))
        }
        crate::units::ghost_body::EE_UNITS_GHOST_IS_EDGE_TILE => {
            Some(i64::from(is_edge_tile(b as c_long, c as c_long)))
        }
        // gGhostUnitsChanged = b != 0 (its storage: ee_game gamecpp globals.rs)
        crate::units::ghost_body::EE_UNITS_GHOST_SET_CHANGED => {
            // SAFETY: a plain global of the game thread
            unsafe { std::ptr::addr_of_mut!(sys::GHOST_UNITS_CHANGED).write(b != 0) };
            Some(0)
        }
        _ => None,
    }
}

/// The answer of `ee_units_ub_host`'s statement `op` (None: the C++ host answers it; EEFOFindNewTargetNearOldTarget.cpp):
/// the unit utilities' statements whose callee is Rust (units round 21), each the original statement.
///
/// # Safety
/// As the host's: the handles live objects of the statement's kinds.
pub(crate) unsafe fn ub(op: i32, a: u64, b: u64, c: i64, d: i64, _e: i64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::uu_body::*;
    // SAFETY: the host's contract: each statement on live objects, as its C++ did
    unsafe {
        let player_of = |u: u64| (*rts(u)).mPlayer as u64;
        let complex_of = |u: u64| (*uf(u)).mComplexUnit as u64;
        let group = |player: u64, i: i64| {
            (*crate::units::player_objects::objects_of(player)).mGroups[i as usize] as *mut c_void as *mut _
        };
        let unit_call =
            |what: i32, u: u64, x: i64| crate::units::unit_calls::game::ee_units_unit_call(what, p(u), x, 0, 0, 0);
        let body =
            |what: i32, u: u64, x: i64, y: i64| crate::units::cu_body::game::ee_units_cu_body(what, p(u), x, y, 0);
        Some(match op {
            EE_UNITS_UB_DESELECT => {
                crate::units::group_host::ee_units_selection(
                    p(player_of(a)),
                    7,
                    p(complex_of(a)),
                    0,
                    null_mut(),
                    0,
                    false,
                    false,
                );
                0
            }
            EE_UNITS_UB_START_COMMAND_OF => {
                let cmd = (*cx(complex_of(b))).mCommand as u64;
                let kind = if cmd != 0 {
                    *at::<u32>(cmd, crate::world::layout::layout().action_type as usize) as c_long as i64
                } else {
                    0
                };
                body(crate::units::cu_body::EE_UNITS_CU_DO_START_ACTION, a, kind, 0);
                0
            }
            EE_UNITS_UB_DAMAGE_PARAM2 => {
                let fx = (*at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    a,
                    crate::world::layout::layout().class_links as usize,
                ))
                .mDamageEffect as *const ee_data::tables::EeDataGraphicEffectFields;
                i64::from((*fx).mParam2.to_bits())
            }
            EE_UNITS_UB_CREATE_DAMAGE_EFFECT => {
                let fx = (*at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    (*uf(a)).mUnitClass as u64,
                    crate::world::layout::layout().class_links as usize,
                ))
                .mDamageEffect as u64;
                create_unit_effect(a, fx, 0, false);
                0
            }
            EE_UNITS_UB_ENERGY_WALL => {
                let id = if c != 0 {
                    crate::game_ids::EEGraphicEffectID::kGraphicEffectSpaceGateEnergyWall
                } else {
                    crate::game_ids::EEGraphicEffectID::kGraphicEffectSpaceWallEnergyWall
                } as u32;
                let out = std::ptr::addr_of_mut!((*cx(a)).mFireEffect) as u64;
                create_unit_effect(a, graphic_effect(id), out, false);
                0
            }
            EE_UNITS_UB_TILE_VISIBILITY => i64::from(tile_visibility((*rts(a)).mTile as u64, b)),
            EE_UNITS_UB_PAY_CLASS => {
                let tech_id = (*at::<crate::world::unit_class_fields::EeUnitsUnitClassFields>(
                    b,
                    crate::world::layout::layout().unit_class_fields as usize,
                ))
                .mTechnology as i64;
                let node = tech_node_ptr(a, tech_id);
                crate::units::player_kind::ee_units_player_pay(p(a), p(node), 0x20, 1.0);
                0
            }
            EE_UNITS_UB_ADD_PENDING_UNITS => {
                let lists = (*crate::units::player_objects::objects_of(a)).mGroupLists;
                sys::rts_eeplayer_add_pending_units(p(a), lists.cast(), false, true);
                0
            }
            EE_UNITS_UB_TECH_CLASS => sys::gamecpp_tech_obj_unit_class(p(a), c as c_ulong) as i64,
            EE_UNITS_UB_SET_GATHER_GOAL => {
                let goal = goal_calls::ee_units_goal_new_io(
                    K::kGoalGather as u8,
                    false,
                    rg::EE_UNITS_GOAL_NEW_GATHER,
                    b,
                    0,
                    null_mut(),
                );
                crate::units::goals::ee_units_unit_set_goal(a, goal as usize as u64, false, 0);
                0
            }
            EE_UNITS_UB_SET_REPAIR_GOAL => {
                let goal = goal_calls::ee_units_goal_new_io(
                    4,
                    false,
                    rg::EE_UNITS_GOAL_NEW_BUILD,
                    player_of(b),
                    b,
                    null_mut(),
                );
                crate::units::goals::ee_units_unit_set_goal(a, goal as usize as u64, false, 0);
                0
            }
            EE_UNITS_UB_GOAL_REPLACE_UNIT => {
                goal_calls::ee_units_goal_call3(
                    rg::EE_UNITS_GOAL_REPLACE_UNIT,
                    a as usize as *const _,
                    b,
                    c as u64,
                    0,
                    0,
                    0,
                );
                0
            }
            EE_UNITS_UB_LAST_LINKED_CARRIER => {
                let cls = class_of_kind(a, crate::units::kinds::EE_CLASS_KIND_GATE);
                last_linked_carrier(cls, b) as i64
            }
            EE_UNITS_UB_DISTANCE_SQUARED_TO => {
                let ma = unit_transform(a);
                let mb = unit_transform(b);
                i64::from(crate::units::u12a_small::game::ee_units_cu_distance_squared(&ma, &mb).to_bits())
            }
            EE_UNITS_UB_GOAL_LOCATION => {
                let mut pt = [f[0], f[1], f[2]];
                goal_calls::ee_units_goal_point(rg::EE_UNITS_GOAL_LOCATION, a as usize as *const _, 0, &mut pt, true);
                f[..3].copy_from_slice(&pt);
                0
            }
            EE_UNITS_UB_CALAMITY_RANGE => {
                let cal = sys::g_calamity_class((*crate::units::rec::node_data(a)).mCalamity as c_ulong);
                (*cal.cast::<crate::tech::calamity_class::EeCalamityClassFields>()).mRange as i64
            }
            EE_UNITS_UB_POSITION => {
                let pos = unit_position(a);
                f[..3].copy_from_slice(&pos);
                0
            }
            EE_UNITS_UB_DIRECTION_SET => {
                UB_DIRECTION.with(|d| d.set(ee_base::math::types::GeVector::new(f[0], f[1], f[2])));
                0
            }
            EE_UNITS_UB_DIRECTION_NORMALIZE => {
                UB_DIRECTION.with(|d| {
                    let mut v = d.get();
                    v.normalize();
                    d.set(v);
                });
                0
            }
            EE_UNITS_UB_DIRECTION_SCALE => {
                let s = f[0];
                let v = UB_DIRECTION.with(|d| d.get());
                f[0] = v.x * s;
                f[1] = v.y * s;
                f[2] = v.z * s;
                0
            }
            EE_UNITS_UB_TRANSFORMATION_POSITION => {
                let m = *(a as usize as *const [[f32; 4]; 4]);
                f[0] = m[0][3];
                f[1] = m[1][3];
                f[2] = m[2][3];
                0
            }
            EE_UNITS_UB_TRANSFORMATION_MATRIX => {
                *(c as usize as *mut [[f32; 4]; 4]) = *(a as usize as *const [[f32; 4]; 4]);
                0
            }
            EE_UNITS_UB_LOCATION_MATRIX => {
                *(c as usize as *mut [[f32; 4]; 4]) = unit_transform(a);
                0
            }
            EE_UNITS_UB_SET_LOCATION => {
                set_unit_transform(a, *(b as usize as *const [[f32; 4]; 4]));
                0
            }
            EE_UNITS_UB_NEXT_WAYPOINT_POINT => {
                let mut pt = UB_POINT.with(|p| p.get());
                crate::units::waypoints::ee_units_waypoints_start(waypoints(a), pt.as_mut_ptr(), null_mut());
                UB_POINT.with(|p| p.set(pt));
                0
            }
            EE_UNITS_UB_HEIGHT_AT => {
                let pt = UB_POINT.with(|p| p.get());
                i64::from(
                    crate::units::ucn_noted::ee_units_ucn_height_at((*uf(a)).mUnitClass as u64, a, pt[0], pt[1], pt[2])
                        .to_bits(),
                )
            }
            EE_UNITS_UB_UPGRADE_BASE_HIT_POINTS => {
                let cls = (*at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks>(
                    a,
                    crate::world::layout::layout().stats_links as usize,
                ))
                .mUnitClass as u64;
                (*at::<crate::world::unit_class_fields::EeUnitsUnitClassFields>(
                    cls,
                    crate::world::layout::layout().unit_class_fields as usize,
                ))
                .mHitPoints as i64
            }
            EE_UNITS_UB_UNLOAD_CARGO_AT => {
                const OFF_MAP: [[f32; 4]; 4] =
                    [[1.0, 0.0, 0.0, -10000.0], [0.0, 1.0, 0.0, -10000.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
                body(
                    crate::units::cu_cargo::EE_UNITS_CU_DO_UNLOAD_CARGO_AT,
                    a,
                    c as c_ulong as i64,
                    &OFF_MAP as *const _ as usize as i64,
                )
            }
            EE_UNITS_UB_TAKE_GARRISON => {
                let delta = (*cx(b)).mGarrisonCount - (*crate::units::rec::class(a)).mInitialGarrisonCount;
                body(
                    crate::units::cu_cargo::EE_UNITS_CU_DO_ADD_GARRISON,
                    a,
                    delta as i64,
                    (*cx(b)).mGarrisonPopulation as i64,
                );
                0
            }
            EE_UNITS_UB_TABLE_MODEL => {
                (*at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    class_at(c as usize),
                    crate::world::layout::layout().class_links as usize,
                ))
                .mModel as usize as i64
            }
            EE_UNITS_UB_FIND_DROP_LOCATION => {
                crate::combat::cg_query::ee_units_cgq_find_drop_location(a, b, c as usize as *mut [f32; 3]) as i64
            }
            // gCivPowersManager.HasPower(player a or unit a's player, c)
            EE_UNITS_UB_HAS_POWER => i64::from(sys::screens_civm_has_power(a as usize, c as c_ulong as c_long)),
            EE_UNITS_UB_UNIT_HAS_POWER => has_power(a, c as c_ulong as c_long),
            EE_UNITS_UB_MAKE_POWER_UPGRADE => i64::from(crate::tech::civ::ee_tech_civ_power_upgrade(
                crate::tech::civ::ee_tech_civ_power_level(c as c_ulong as u32),
            )),
            EE_UNITS_UB_KILL => {
                unit_call(crate::units::unit_calls::EE_UNITS_VC_KILL, a, c & 7);
                0
            }
            EE_UNITS_UB_COPY_FROM => {
                unit_call(crate::units::unit_calls::EE_UNITS_VC_COPY_FROM, a, b as i64);
                0
            }
            // the players' statistics (mSavedGroups' Reset and Lower, amount 1)
            EE_UNITS_UB_STATS_RESET => stats(a, 1, c),
            EE_UNITS_UB_UNIT_STATS_RESET => stats(player_of(a), 1, c),
            EE_UNITS_UB_UNIT_STATS_LOWER => stats(player_of(a), 2, c),
            EE_UNITS_UB_ADD_DEAD_STATISTIC => crate::units::player_rest::game::ee_units_dead_unit_statistic(a) as i64,
            // the hot-key groups (group_host.rs; an EEGroup is its record)
            EE_UNITS_UB_GROUP_AT => group(a, c) as usize as i64,
            EE_UNITS_UB_GROUP_NUM_UNITS => crate::units::group_host::ee_units_group_len(a as usize as *mut _) as i64,
            EE_UNITS_UB_GROUP_UNIT => {
                crate::units::group_host::ee_units_group_unit(a as usize as *mut _, c as c_ulong as c_long) as usize
                    as i64
            }
            EE_UNITS_UB_GROUP_ADD => {
                crate::units::group_host::ee_units_group_do(a as usize as *mut _, 0, p(b));
                0
            }
            EE_UNITS_UB_GROUP_CONTAINS => {
                i64::from(crate::units::group_host::ee_units_group_contains(group(player_of(a), c), p(complex_of(a))))
            }
            EE_UNITS_UB_GROUP_REMOVE => {
                crate::units::group_host::ee_units_group_do(group(player_of(a), c), 1, p(complex_of(a)));
                0
            }
            EE_UNITS_UB_DROP_UNSUITED_GOALS => {
                crate::units::goals::ee_units_unit_drop_unsuited_goals(a, 0);
                0
            }
            EE_UNITS_UB_NEXT_PART => (*cx(a)).mNextPart as usize as i64,
            EE_UNITS_UB_TECH_NUM_CLASSES => {
                crate::tech::nodes::ee_tech_node_classes_count(crate::units::rec::node_data(a)) as i64
            }
            EE_UNITS_UB_PART_LEFT_OUT => i64::from(
                crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                    crate::units::cls_dispatch::EE_UNITS_BODY_IS_PART_LEFT_OUT,
                    p(a),
                    p(b),
                    0,
                    0,
                    0,
                    null_mut(),
                ) != 0,
            ),
            EE_UNITS_UB_IS_LAND_BUILDING => {
                crate::units::cu_fwd_view::class_test(crate::units::cls_dispatch::EE_UNITS_BODY_IS_LAND_BUILDING, a)
            }
            EE_UNITS_UB_IS_FOUNDATION => crate::units::cu_fwd_view::is_foundation(a),
            EE_UNITS_UB_TARGET_IGNORED => i64::from(
                crate::units::cu_small::game::ee_units_cu_small(
                    crate::units::cu_small::EE_UNITS_CU_S_DO_IS_TARGET_IGNORED,
                    p(a),
                    p(b),
                    i64::from(c != 0),
                ) != 0,
            ),
            EE_UNITS_UB_OTHER_CONTINENT => {
                i64::from(body(crate::units::cu_world::EE_UNITS_CU_DO_IS_ON_OTHER_CONTINENT_THAN, a, b as i64, 0) != 0)
            }
            EE_UNITS_UB_LOAD_CARGO => {
                crate::units::cu_body::game::ee_units_cu_body(
                    crate::units::cu_cargo::EE_UNITS_CU_DO_LOAD_CARGO,
                    p(a),
                    b as i64,
                    0,
                    i64::from(c != 0),
                );
                0
            }
            EE_UNITS_UB_SET_ANIMATION_OF => {
                let animation = (*cx(complex_of(b))).mAnimation as c_long as i64;
                body(crate::units::cu_body::EE_UNITS_CU_DO_SET_ANIMATION, a, animation, -1);
                0
            }
            EE_UNITS_UB_SHUTDOWN => i64::from(ee_base::util::system::ee_util_shutdown_in_progress()),
            EE_UNITS_UB_MARK_AREA_EFFECTS => {
                sys::screens_ael_mark_dirty(std::ptr::addr_of_mut!((*cx(a)).mAreaEffects).cast());
                0
            }
            EE_UNITS_UB_NUM_PENDING => crate::units::player_lists::ee_units_lists_len(
                (*crate::units::player_objects::objects_of(a)).mLists,
                crate::units::player_lists::EE_UNITS_LISTS_PENDING,
            ) as c_ulong as i64,
            EE_UNITS_UB_PENDING_UNIT => sys::rts_player_pending_unit(p(a), c as c_ulong) as usize as i64,
            EE_UNITS_UB_QUEUE_SWAP => {
                sys::physics_queue_unit_swap(p(physics()), p(a), p(b));
                0
            }
            EE_UNITS_UB_WAYPOINT_COUNT => {
                crate::units::waypoints::ee_units_waypoints_len(waypoints(a)) as c_long as i64
            }
            // the goals' casts and reads (goal_obj.rs, goal_calls.rs)
            EE_UNITS_UB_CALAMITY_GOAL => goal_cast(state(a), K::kGoalCastCalamity) as i64,
            EE_UNITS_UB_GATHER_GOAL => goal_cast(a, K::kGoalGather) as i64,
            EE_UNITS_UB_LOAD_ATTACK_GOAL => goal_cast((*cx(a)).mActiveGoal as u64, K::kGoalAttackUnit) as i64,
            EE_UNITS_UB_GATHER_RESOURCE => goal_call(rg::EE_UNITS_GOAL_GATHER_FIELDS, a, 0, 0),
            EE_UNITS_UB_ATTACK_TARGET => complex_of(crate::combat::goal_attack::ee_combat_attack_of(a).target) as i64,
            EE_UNITS_UB_CALAMITY_TYPE => goal_calls::ee_units_goal_calamity_type(
                rg::EE_UNITS_GOAL_CALAMITY_FIELDS,
                a as usize as *const _,
                null_mut(),
                null_mut(),
                null_mut(),
            ) as i64,
            // the stats' and the unit's floats (as bits), the containers' counts
            EE_UNITS_UB_RANGE => i64::from((*crate::units::rec::stats(a)).mRange.to_bits()),
            EE_UNITS_UB_ATTACK => i64::from((*crate::units::rec::stats(a)).mAttack.to_bits()),
            // GetLineOfSight(): mStats->mLineOfSight + mSight
            EE_UNITS_UB_LINE_OF_SIGHT => {
                i64::from(((*crate::units::rec::stats(a)).mLineOfSight + (*cx(a)).mSight).to_bits())
            }
            EE_UNITS_UB_UPGRADE_MAX_HIT_POINTS => {
                (*at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeFields>(
                    a,
                    crate::world::layout::layout().stats_fields as usize,
                ))
                .mMaxHitPoints as i64
            }
            EE_UNITS_UB_BUILD_QUEUE_SIZE => (*cx(a)).mBuildQueue.mCount as c_ulong as i64,
            EE_UNITS_UB_NUM_CARGO => (*cx(a)).mCargo.mCount as c_ulong as i64,
            // an EECivilization is its record: the bought upgrades
            EE_UNITS_UB_PURCHASED_COUNT => {
                (*(a as usize as *const crate::units::player_civ::EeGameCivFields)).mPurchasedUpgrades.mCount as i64
            }
            EE_UNITS_UB_PURCHASED_AT => {
                let list = &(*(a as usize as *const crate::units::player_civ::EeGameCivFields)).mPurchasedUpgrades;
                i64::from(*list.mItems.add(c as usize))
            }
            // gWorld.mMap->GetTile(c, d) != NULL
            EE_UNITS_UB_TILE_EXISTS => {
                let t = crate::world::WorldRead::begin();
                let w = crate::world::WorldView::global(&t);
                i64::from(w.and_then(|w| w.map()).and_then(|m| m.tile(c, d)).is_some())
            }
            EE_UNITS_UB_FLUSH_PLACEMENTS => {
                sys::rts_world_flush_queued_placements(p(crate::world::layout::layout().world_address));
                0
            }
            // gPhysics->mRandom.Generate() as bits
            EE_UNITS_UB_RANDOM_GENERATE => i64::from(crate::units::uc_view::physics_generate().to_bits()),
            EE_UNITS_UB_HAS_DAMAGE_EFFECT => i64::from(
                !(*at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    a,
                    crate::world::layout::layout().class_links as usize,
                ))
                .mDamageEffect
                .is_null(),
            ),
            EE_UNITS_UB_SET_CLASS_MEDIA => {
                player_class_media(
                    a,
                    (*crate::units::rec::class(b)).mUnitType as c_long,
                    crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                );
                0
            }
            EE_UNITS_UB_UNLOAD_CLASS_MEDIA => {
                player_class_media(
                    a,
                    (*crate::units::rec::class(b)).mUnitType as c_long,
                    crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                );
                0
            }
            _ => return None,
        })
    }
}

/// The answer of `ee_units_sr_host`'s statement `op` (None: the C++ host answers it; the target searches'
/// EEFOFindNewTargetNearOldTarget.cpp): the statements whose callee is Rust (units round 21), each the original's.
///
/// # Safety
/// As the host's: `unit` the searching complex unit, `a` the statement's object, `f` its floats.
pub(crate) unsafe fn sr(op: i32, unit: u64, a: u64, c: i64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::uu_search::*;
    // SAFETY: the host's contract: each statement on live objects, as its C++ did
    unsafe {
        let complex_of = |u: u64| (*uf(u)).mComplexUnit as u64;
        let stats = |u: u64| &*crate::units::rec::stats(u);
        Some(match op {
            // `gWorld.mMap->mUnitRegions`
            EE_UNITS_SR_UNIT_REGIONS => {
                let t = crate::world::WorldRead::begin();
                crate::world::WorldView::global(&t)
                    .and_then(|w| w.map())
                    .map_or(0, |m| m.unit_regions() as usize as i64)
            }
            EE_UNITS_SR_ATTACKED_BY => i64::from(
                crate::combat::cg_query::ee_units_cgq_world(
                    crate::combat::world::EE_COMBAT_WORLD_ATTACKED_BY,
                    unit,
                    a,
                    0,
                    null_mut(),
                    null_mut(),
                ) != 0,
            ),
            EE_UNITS_SR_IS_FOUNDATION => crate::units::cu_fwd_view::is_foundation(a),
            EE_UNITS_SR_SEEN => {
                i64::from(crate::combat::cg_query::ee_units_cgq_is_seen_by(a, (*rts(unit)).mPlayer as u64, true))
            }
            EE_UNITS_SR_OTHER_CONTINENT => i64::from(
                crate::units::cu_body::game::ee_units_cu_body(
                    crate::units::cu_world::EE_UNITS_CU_DO_IS_ON_OTHER_CONTINENT_THAN,
                    p(unit),
                    a as i64,
                    0,
                    0,
                ) != 0,
            ),
            EE_UNITS_SR_PART_LEFT_OUT => i64::from(
                crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                    crate::units::cls_dispatch::EE_UNITS_BODY_IS_PART_LEFT_OUT,
                    p((*uf(a)).mUnitClass as u64),
                    p(c as u64),
                    0,
                    0,
                    0,
                    null_mut(),
                ) != 0,
            ),
            EE_UNITS_SR_IS_IGNORED => i64::from(
                crate::units::cu_small::game::ee_units_cu_small(
                    crate::units::cu_small::EE_UNITS_CU_S_DO_IS_TARGET_IGNORED,
                    p(unit),
                    p(a),
                    i64::from(c != 0),
                ) != 0,
            ),
            // the goals: GetGoal(), the attack and gather casts, their target and resource
            EE_UNITS_SR_GOAL => state(a) as i64,
            EE_UNITS_SR_ATTACK_CAST => goal_cast(a, K::kGoalAttackUnit) as i64,
            EE_UNITS_SR_ATTACK_TARGET_COMPLEX => {
                complex_of(crate::combat::goal_attack::ee_combat_attack_of(a).target) as i64
            }
            EE_UNITS_SR_GATHER_CAST => goal_cast(a, K::kGoalGather) as i64,
            EE_UNITS_SR_GATHER_RESOURCE => goal_call(rg::EE_UNITS_GOAL_GATHER_FIELDS, a, 0, 0),
            // a tech tree node's (a technology's) mData->mKind
            EE_UNITS_SR_NODE_KIND | EE_UNITS_SR_TECHNOLOGY_KIND => (*crate::units::rec::node_data(a)).mKind as i64,
            // EERetargetAttack(this, goal a, unit c) (uu_body.rs)
            EE_UNITS_SR_RETARGET => {
                crate::units::uu_body::game::ee_units_ub_body(
                    crate::units::uu_body::EE_UNITS_UB_DO_RETARGET_ATTACK,
                    unit,
                    a,
                    c,
                    0,
                    0,
                );
                0
            }
            // the floats: EECombatHitDistanceSquared(this, a, f0, f1), mStats' attack, top speed, range
            EE_UNITS_SR_HIT_DISTANCE => {
                f[0] = crate::combat::cg_query::ee_units_cgq_hit_distance_squared(unit, a, f[0], f[1]);
                0
            }
            EE_UNITS_SR_ATTACK => {
                f[0] = stats(unit).mAttack;
                0
            }
            EE_UNITS_SR_MAX_VELOCITY => {
                f[0] = stats(unit).mMaxVelocity;
                0
            }
            EE_UNITS_SR_RANGE => {
                f[0] = stats(unit).mRange;
                0
            }
            EE_UNITS_SR_PROTECTED => i64::from(is_protected(a)),
            EE_UNITS_SR_CAN_ATTACK_CLASS => i64::from(can_attack_class(unit, a)),
            EE_UNITS_SR_LIST_NEXT => (*((*rts(a)).mTileNode as *const [*mut c_void; 2]))[0] as usize as i64,
            EE_UNITS_SR_LIST_PREV => (*((*rts(a)).mTileNode as *const [*mut c_void; 2]))[1] as usize as i64,
            EE_UNITS_SR_DUMMY_HEAD => i64::from(is_dummy_head(a)),
            EE_UNITS_SR_ATTACK_FACTOR => {
                f[0] = crate::combat::captured::ee_combat_attack_factor_of(
                    (*crate::units::rec::class(unit)).mAmmoType,
                    (*uf(a)).mUnitClass as u64,
                    player_id_of((*rts(unit)).mPlayer as u64),
                    player_id_of((*rts(a)).mPlayer as u64),
                );
                0
            }
            EE_UNITS_SR_LINE_OF_SIGHT => {
                f[0] = stats(unit).mLineOfSight + (*cx(unit)).mSight;
                0
            }
            EE_UNITS_SR_POSITION_X => {
                f[0] = unit_location(unit)[0];
                0
            }
            EE_UNITS_SR_POSITION_Y => {
                f[0] = unit_location(unit)[1];
                0
            }
            _ => return None,
        })
    }
}

/// The answer of `ee_units_uu_host_world`'s question `which` (None: the C++ switch answers it;
/// EEFOFindNewTargetNearOldTarget.cpp): the ones whose callee is Rust (units round 21), each the original statement.
///
/// # Safety
/// As the host's: the handles live objects of the question's kinds.
pub(crate) unsafe fn uu_world(which: i32, a: u64, b: u64, c: u64, x: i32, y: i32, f: f32) -> Option<u64> {
    // SAFETY: the host's contract: each statement on live objects, as its C++ did
    unsafe {
        let body = |what: i32, u: u64, p1: i64, p2: i64, p3: i64| {
            crate::units::cu_body::game::ee_units_cu_body(what, p(u), p1, p2, p3);
            0
        };
        Some(match which {
            8 => {
                let t = crate::world::WorldRead::begin();
                if let Some(regions) =
                    crate::world::WorldView::global(&t).and_then(|w| w.map()).map(|m| m.unit_regions())
                {
                    crate::combat::regions::ee_combat_regions_footprint(regions.cast_mut(), x, y, c as i32, a, b != 0);
                }
                0
            }
            // CanTake is pure and its return value is discarded
            11 => 0,
            13 => {
                let mut handle = 0u32;
                create_unit_effect(
                    a,
                    graphic_effect(crate::game_ids::EEGraphicEffectID::kGraphicEffectDisbandUnitEmitter as u32),
                    std::ptr::addr_of_mut!(handle) as u64,
                    true,
                );
                0
            }
            18 => u64::from(crate::units::ucn_noted::ee_units_ucn_has_gather_point(
                class_of_kind((*uf(a)).mUnitClass as u64, crate::units::kinds::EE_CLASS_KIND_BASIC_CITIZEN),
                a,
                b,
            )),
            26 => {
                sys::rts_tile_remove_unit(p(a), p(b));
                0
            }
            27 => u64::from(class_of_kind((*uf(a)).mUnitClass as u64, crate::units::kinds::EE_CLASS_KIND_AMBIENT) != 0),
            34 => {
                crate::units::cu_life::game::ee_units_cu_step_aside(
                    p(a),
                    p(b),
                    p(c),
                    x as c_long as i64,
                    y as c_long as i64,
                    u8::from(f != 0.0),
                );
                0
            }
            36 => sys::rts_world_unit(p(crate::world::layout::layout().world_address), x as c_ulong) as usize as u64,
            42 => u64::from(
                crate::units::cls_answers::ee_units_cls_can_enter(
                    at::<crate::world::unit_class_fields::EeUnitsUnitClassFields>(
                        class_at(x as usize),
                        crate::world::layout::layout().unit_class_fields as usize,
                    ),
                    crate::units::rec::class(a),
                ) != 0,
            ),
            43 => {
                let pid = player_id_of(b) as c_long as i64;
                crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                    crate::units::cls_dispatch::EE_UNITS_BODY_CREATE_UNIT,
                    p(a),
                    null_mut(),
                    0,
                    (x as u32 as i64) | ((y as u32 as u64 as i64) << 32),
                    pid * 2 + i64::from(f != 0.0),
                    null_mut(),
                ) as u64
            }
            46 => u64::from(tile_visibility((*rts(a)).mTile as u64, b)),
            48 => {
                let tech_id = (*at::<crate::world::unit_class_fields::EeUnitsUnitClassFields>(
                    a,
                    crate::world::layout::layout().unit_class_fields as usize,
                ))
                .mTechnology as i64;
                let node = tech_node_ptr(b, tech_id);
                crate::units::player_kind::ee_units_player_pay(p(b), p(node), 0x20, 1.0);
                0
            }
            // gWorld.GetMap()'s raised corners of the tile (x, y)
            44 => sys::gamecpp_map_raised_corners(p(world_map()), x as c_ulong, y as c_ulong) as i64 as u64,
            // player a's CanProduce(class b's technology, 0x20, 1, true, 3, NULL)
            4 => u64::from(crate::units::player_kind::ee_units_player_can_produce(
                p(a),
                (*at::<crate::world::unit_class_fields::EeUnitsUnitClassFields>(
                    b,
                    crate::world::layout::layout().unit_class_fields as usize,
                ))
                .mTechnology,
                0x20,
                1,
                true,
                3,
                null_mut(),
            )),
            // a's player's mSavedGroups.Reset(x, y)
            15 => {
                crate::units::player_stats::player_record((*rts(a)).mPlayer as u64, 1, x as i64, y as i64);
                0
            }
            // StartAction(kActionIdle), the class's ActionChanged(a)
            23 => body(
                crate::units::cu_body::EE_UNITS_CU_DO_START_ACTION,
                a,
                crate::unit_ids::EEUnitActionID::kActionIdle as c_long as i64,
                0,
                0,
            ),
            24 => {
                crate::units::uck_kinds::game::ee_units_uck_call(
                    crate::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED,
                    (*uf(a)).mUnitClass as *mut c_void,
                    p(a),
                    0,
                    0,
                    0,
                    0.0,
                );
                0
            }
            // Kill(), the player's KillUnit(a, false)
            32 => {
                crate::units::unit_calls::game::ee_units_unit_call(
                    crate::units::unit_calls::EE_UNITS_VC_KILL,
                    p(a),
                    0,
                    0,
                    0,
                    0,
                );
                0
            }
            33 => {
                sys::rts_player_kill_unit((*rts(a)).mPlayer.cast(), p(a), false);
                0
            }
            // SetHitPoints(x), SetBuilt(1, 0, 1)
            45 => {
                crate::units::eu_body::game::ee_units_eu_body(
                    crate::units::eu_body::EE_UNITS_EU_DO_SET_HIT_POINTS,
                    p(a),
                    x as c_long as i64,
                    0,
                    0,
                );
                0
            }
            52 => body(crate::units::cu_body::EE_UNITS_CU_DO_SET_BUILT, a, 1, 0, 1),
            // the player's construction sites: a added once
            50 => {
                use crate::units::player_lists::{ee_units_lists_add, ee_units_lists_has, EE_UNITS_LISTS_SITES};
                let lists = (*crate::units::player_objects::objects_of((*rts(a)).mPlayer as u64)).mLists;
                if !ee_units_lists_has(lists, EE_UNITS_LISTS_SITES, a) {
                    ee_units_lists_add(lists, EE_UNITS_LISTS_SITES, a);
                }
                0
            }
            // EECreateSpaceWallEnergyWall(a) (uu_body.rs)
            54 => {
                crate::units::uu_body::game::ee_units_ub_body(
                    crate::units::uu_body::EE_UNITS_UB_DO_SPACE_ENERGY_WALL,
                    a,
                    0,
                    0,
                    0,
                    0,
                );
                0
            }
            // case 14: deposit (a container, b carrier, c near, x amount, y carried, f bonus)
            14 => {
                crate::units::uu_note::ee_units_uu_note_event(x, c as c_long as i32, 3);
                let player = (*rts(a)).mPlayer;
                crate::units::player_kind::ee_units_player_add_resource(
                    player.cast(),
                    (*uf(b)).mResourceType as c_long,
                    x as c_long,
                );
                if crate::ai::personality::ee_ai_trace_on() {
                    let is_comp = !player.is_null()
                        && *(player as *const crate::units::player_kind::EeUnitsPlayerKindTag)
                            == crate::units::player_kind::EeUnitsPlayerKindTag::Computer;
                    if is_comp {
                        let pid = player_id_of(player as u64);
                        if crate::ai::personality::ee_ai_experiment(u64::from(pid), c"deposits".as_ptr()) {
                            let msg = format!(
                                "unit={} cls={} res={} carried={} amount={} bonus={:.3} store={} t={}\0",
                                (*rts(b)).mUnitID,
                                (*crate::units::rec::class(b)).mUnitType,
                                (*uf(b)).mResourceType,
                                y,
                                x,
                                f64::from(f),
                                (*rts(a)).mUnitID,
                                crate::units::cu_view::game_time(),
                            );
                            crate::ai::trace_line::ee_ai_trace_out(
                                player.cast(),
                                c"deposit".as_ptr(),
                                msg.as_ptr().cast(),
                            );
                        }
                    }
                }
                0
            }
            // case 59: gContinentManager.GetPathAreaAt(x, y)
            59 => crate::astar::cm_queries::ee_astar_cmq_area_at(cm(), 3, x as c_long, y as c_long),
            _ => return None,
        })
    }
}

/// The answer of `ee_units_uu_host_spot`'s question `which` (None: the C++ switch answers it).
///
/// # Safety
/// `unit` is a live `EEUnit*` and `out` has 6 floats.
pub(crate) unsafe fn uu_spot(which: i32, unit: u64, out: &mut [f32; 6]) -> Option<i32> {
    // SAFETY: the host's contract
    unsafe {
        Some(match which {
            1 => i32::from(
                crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                    crate::units::cls_dispatch::EE_UNITS_BODY_IS_PART_LEFT_OUT,
                    (*uf(unit)).mUnitClass.cast(),
                    p(unit),
                    0,
                    0,
                    0,
                    null_mut(),
                ) != 0,
            ),
            8 => {
                out[0] = unit_scale((*uf(unit)).mComplexUnit as u64);
                0
            }
            9 => {
                let m = unit_transform((*uf(unit)).mComplexUnit as u64);
                let res = ee_base::math::types::GeTransformation { m }.apply_point(ee_base::math::types::Ge3DPoint {
                    x: out[0],
                    y: out[1],
                    z: out[2],
                });
                out[3] = res.x;
                out[4] = res.y;
                out[5] = res.z;
                0
            }
            10 => {
                let pos = unit_position(unit);
                out[..3].copy_from_slice(&pos);
                0
            }
            13 => {
                let carrier =
                    crate::units::cu_inline::ee_units_cu_outermost_carrier(unit as usize as *mut _) as usize as u64;
                let cls = class_of_kind((*uf(unit)).mUnitClass as u64, crate::units::kinds::EE_CLASS_KIND_GATE);
                let pos = unit_position(last_linked_carrier(cls, carrier));
                out[..3].copy_from_slice(&pos);
                0
            }
            14 => {
                let carrier =
                    crate::units::cu_inline::ee_units_cu_outermost_carrier(unit as usize as *mut _) as usize as u64;
                let cls = class_of_kind((*uf(unit)).mUnitClass as u64, crate::units::kinds::EE_CLASS_KIND_GATE);
                let pos = unit_position(last_linked(cls, carrier));
                out[..3].copy_from_slice(&pos);
                0
            }
            // spot 6: GetModel()->mModel != NULL
            6 => i32::from(!sys::gobj_main_model(p(unit_model(unit))).is_null()),
            // spot 7: GetModel()->mTopPoint
            7 => {
                let mut pt = [0.0f32; 3];
                sys::gobj_point(p(unit_model(unit)), true, &mut pt);
                out[0] = pt[0];
                out[1] = pt[1];
                out[2] = pt[2];
                0
            }
            // spot 12: ((EEAIPathArea*)unit)->GetID()
            12 => i32::from(crate::astar::cm_io::path_area(unit).id),
            // spot 13030: wall model box top at its frame
            13030 => {
                let cxu = (*uf(unit)).mComplexUnit as u64;
                let gm = sys::gobj_model(p(unit_model(unit)), (*cx(cxu)).mAnimation as usize);
                let mut pt = [0.0f32; 3];
                sys::gemod_box_top(gm, unit_frame(cxu), &mut pt);
                out[0] = pt[0];
                out[1] = pt[1];
                out[2] = pt[2];
                0
            }
            _ => return None,
        })
    }
}

/// The answer of `ee_units_lf_host`'s statement `op` (None: the C++ host answers it).
///
/// # Safety
/// As the host's: the handles live objects of the statement's kinds.
pub(crate) unsafe fn lf(op: i32, a: u64, b: u64, c: i64, d: i64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::uu_fill::*;
    use crate::units::uu_line::*;
    // SAFETY: the host's contract
    unsafe {
        Some(match op {
            EE_UNITS_LF_TAG_LIST => sys::gobj_tag_points(p(a), (*cx(b)).mAnimation as usize) as u64 as i64,
            EE_UNITS_LF_NUM_PARTS => sys::gobj_vec_len(p(a), 0) as i64,
            EE_UNITS_LF_FIND_TURRET => {
                let list = &*(b as usize as *const TagList);
                let tag = &**list.data.add(c as c_ulong as usize);
                i64::from(sys::preload_find_turret_part(p(a), tag.model, d as usize as *mut c_ulong))
            }
            EE_UNITS_LF_LIST_POINT_AT => {
                let list = &*(a as usize as *const TagList);
                *list.data.offset(c as isize) as u64 as i64
            }
            EE_UNITS_LF_LIST_SIZE | EE_UNITS_LF_TAG_POINT_COUNT => (*(a as usize as *const TagList)).size as i64,
            EE_UNITS_LF_LIST_TAG_POINT => {
                let list = &*(a as usize as *const TagList);
                *list.data.add(c as c_ulong as usize) as u64 as i64
            }
            EE_UNITS_LF_BOX_TOP => {
                let gm = sys::gobj_model(p(a), (*cx(b)).mAnimation as usize);
                sys::gemod_box_top(gm, c as c_ulong, d as usize as *mut [f32; 3]);
                0
            }
            EE_UNITS_LF_POINT_LOCAL => {
                let tag = &*(a as usize as *const TagPoint);
                sys::gemod_tag_point(tag.model, tag.index, c as c_ulong, d as usize as *mut [f32; 3]);
                0
            }
            EE_UNITS_LF_POINT_MODEL => (*(a as usize as *const TagPoint)).model as u64 as i64,
            EE_UNITS_LF_INTERNAL_TRANSFORM => {
                sys::gemod_internal_transform(p(a), c as c_ulong, d as usize as *mut [[f32; 4]; 4]);
                0
            }
            EE_UNITS_LF_PARENT => sys::gemod_parent(p(a)) as u64 as i64,
            EE_UNITS_LF_LOCATION => {
                *(c as usize as *mut [[f32; 4]; 4]) = unit_transform(a);
                0
            }
            EE_UNITS_LF_MODEL => unit_model(a) as i64,
            EE_UNITS_LF_FRAME => unit_frame(a) as i64,
            EE_UNITS_LF_SCALE => {
                f[0] = unit_scale(a);
                0
            }
            EE_UNITS_LF_TURRET_ANGLE => {
                f[0] = *(*cx(a)).mTurretAngles.add(c as usize);
                0
            }
            EE_UNITS_LF_STATS_SCALE => {
                f[0] = (*crate::units::rec::stats(a)).mScale;
                0
            }
            EE_UNITS_LF_Z => {
                f[0] = unit_location(a)[2];
                0
            }
            EE_UNITS_LF_PROJECTILE_ACCELERATION => {
                let cls = (*at::<crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks>(
                    a,
                    crate::world::layout::layout().stats_links as usize,
                ))
                .mUnitClass as u64;
                let proj = (*at::<crate::world::unit_class_fields::EeUnitsUnitClassLinks>(
                    cls,
                    crate::world::layout::layout().class_links as usize,
                ))
                .mProjectileClass as u64;
                f[0] = (*at::<crate::world::unit_class_fields::EeUnitsUnitClassFields>(
                    proj,
                    crate::world::layout::layout().unit_class_fields as usize,
                ))
                .mAcceleration;
                0
            }
            EE_UNITS_LF_REPAIRABLE => i64::from(is_repairable(a)),
            EE_UNITS_LF_HEAL_THRESHOLD => {
                f[0] = (*crate::units::rec::class(a)).mHealThreshold;
                0
            }
            EE_UNITS_LF_SET_COUNT => crate::app::unit_sets::ee_unit_sets_count() as i64,
            EE_UNITS_LF_SET_CONTAINS => i64::from(crate::app::unit_sets::ee_unit_sets_contains(
                c as c_ulong as usize,
                (*crate::units::rec::class(a)).mUnitType as u32,
            )),
            EE_UNITS_LF_SOUND_FRAME0 => {
                let model = unit_model(a);
                (*crate::units::rec::graphic(model)).mSound1Frames[0] as i64
            }
            _ => return None,
        })
    }
}
