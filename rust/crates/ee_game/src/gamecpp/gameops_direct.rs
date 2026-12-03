//! EEGameOps.cpp's cases answered in Rust (game core round 25): the units', unit classes', players', world's, map's,
//! effects' and sounds' calls and members the gamecpp bodies ask for. Each function is the C++ statement it replaced,
//! with its casts (`long` is `c_long`): a record read or write, or the Rust export the C++ member forwarded to. Game
//! core round 26: one function per operation, called by its callers directly (were arms behind `h`/`hd`, the
//! EeGameCpp variants gone); the arguments keep the old entry's form (`p`, the integers, the floats). The tests run
//! no C++ (and none of these exports), so there every function panics.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64
#![allow(clippy::too_many_lines)]

#[cfg(not(test))]
pub(crate) use imp::*;
#[cfg(test)]
pub(crate) use stubs::*;

/// cbindgen:ignore
#[cfg(test)]
mod stubs {
    use super::super::P;

    pub(crate) fn counted(_: super::super::O, _: P) -> Option<i64> {
        None
    }

    pub(crate) fn un_get_complex(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UnGetComplex: no C++ in the tests")
    }

    pub(crate) fn un_player(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UnPlayer: no C++ in the tests")
    }

    pub(crate) fn un_tile_node(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UnTileNode: no C++ in the tests")
    }

    pub(crate) fn un_position(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UnPosition: no C++ in the tests")
    }

    pub(crate) fn un_get_model(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UnGetModel: no C++ in the tests")
    }

    pub(crate) fn un_kill(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UnKill: no C++ in the tests")
    }

    pub(crate) fn un_take_hit(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UnTakeHit: no C++ in the tests")
    }

    pub(crate) fn un_tech_node(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UnTechNode: no C++ in the tests")
    }

    pub(crate) fn un_cast_complex(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UnCastComplex: no C++ in the tests")
    }

    pub(crate) fn cx_location(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxLocation: no C++ in the tests")
    }

    pub(crate) fn pw_complex_create() -> P {
        unreachable!("the loaded ghost's complex unit: no C++ in the tests")
    }

    pub(crate) fn pw_cx_init_unit(_: P, _: P, _: P) {
        unreachable!("EEUnit::Init: no C++ in the tests")
    }

    pub(crate) fn pw_cx_set_placement(_: P, _: &ee_base::math::types::GeTransformation) {
        unreachable!("SetLocation: no C++ in the tests")
    }

    pub(crate) fn pw_unit_create(_: P, _: i64, _: i64, _: P) -> P {
        unreachable!("EEUnit::Create: no C++ in the tests")
    }

    pub(crate) fn pw_gather_goal(_: P) -> P {
        unreachable!("EEGatherGoalCast: no C++ in the tests")
    }

    pub(crate) fn pw_gather_units(_: P) -> (P, P) {
        unreachable!("the gather goal's units: no C++ in the tests")
    }

    pub(crate) fn cx_set_transformation(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetTransformation: no C++ in the tests")
    }

    pub(crate) fn cx_clear_build_targets(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxClearBuildTargets: no C++ in the tests")
    }

    pub(crate) fn cx_num_goal_queues(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxNumGoalQueues: no C++ in the tests")
    }

    pub(crate) fn cx_clear_goal_queue(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxClearGoalQueue: no C++ in the tests")
    }

    pub(crate) fn cx_clear_goals(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxClearGoals: no C++ in the tests")
    }

    pub(crate) fn cx_set_disabled(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetDisabled: no C++ in the tests")
    }

    pub(crate) fn cx_start_action(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxStartAction: no C++ in the tests")
    }

    pub(crate) fn cx_halt(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxHalt: no C++ in the tests")
    }

    pub(crate) fn cx_set_built(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetBuilt: no C++ in the tests")
    }

    pub(crate) fn cx_set_is_tinted(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetIsTinted: no C++ in the tests")
    }

    pub(crate) fn cx_take_off_map(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxTakeOffMap: no C++ in the tests")
    }

    pub(crate) fn cx_set_hit_points(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetHitPoints: no C++ in the tests")
    }

    pub(crate) fn cx_set_open_fraction(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetOpenFraction: no C++ in the tests")
    }

    pub(crate) fn cx_get_effect(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxGetEffect: no C++ in the tests")
    }

    pub(crate) fn cx_is_carried(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxIsCarried: no C++ in the tests")
    }

    pub(crate) fn cx_outermost_carrier(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxOutermostCarrier: no C++ in the tests")
    }

    pub(crate) fn cx_waypoint_count(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxWaypointCount: no C++ in the tests")
    }

    pub(crate) fn cx_next_waypoint(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxNextWaypoint: no C++ in the tests")
    }

    pub(crate) fn cx_get_path_start(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxGetPathStart: no C++ in the tests")
    }

    pub(crate) fn cx_drop_path(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxDropPath: no C++ in the tests")
    }

    pub(crate) fn cx_set2_d_position(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSet2DPosition: no C++ in the tests")
    }

    pub(crate) fn cx_u0_dc(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxU0DC: no C++ in the tests")
    }

    pub(crate) fn group_tell(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("GroupTell: no C++ in the tests")
    }

    pub(crate) fn cx_set_launcher_class(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetLauncherClass: no C++ in the tests")
    }

    pub(crate) fn cx_set_owner(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetOwner: no C++ in the tests")
    }

    pub(crate) fn cx_set_goal(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetGoal: no C++ in the tests")
    }

    pub(crate) fn cx_set_velocity(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetVelocity: no C++ in the tests")
    }

    pub(crate) fn cx_set_projectile_start(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetProjectileStart: no C++ in the tests")
    }

    pub(crate) fn cx_set_location(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetLocation: no C++ in the tests")
    }

    pub(crate) fn cx_set_height(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetHeight: no C++ in the tests")
    }

    pub(crate) fn cx_set_flight_time(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetFlightTime: no C++ in the tests")
    }

    pub(crate) fn cx_set_orientation(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetOrientation: no C++ in the tests")
    }

    pub(crate) fn cx_play_effect(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxPlayEffect: no C++ in the tests")
    }

    pub(crate) fn play_unit_effect(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("PlayUnitEffect: no C++ in the tests")
    }

    pub(crate) fn cx_sight_off_here(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSightOffHere: no C++ in the tests")
    }

    pub(crate) fn cx_sight_on_here(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSightOnHere: no C++ in the tests")
    }

    pub(crate) fn cx_set_sight(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetSight: no C++ in the tests")
    }

    pub(crate) fn cx_is_protected(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxIsProtected: no C++ in the tests")
    }

    pub(crate) fn cx_set_is_deletable(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetIsDeletable: no C++ in the tests")
    }

    pub(crate) fn cx_area_effects_add(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxAreaEffectsAdd: no C++ in the tests")
    }

    pub(crate) fn cx_area_effects_remove(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxAreaEffectsRemove: no C++ in the tests")
    }

    pub(crate) fn update_unit_tile(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UpdateUnitTile: no C++ in the tests")
    }

    pub(crate) fn combat_find_drop(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CombatFindDrop: no C++ in the tests")
    }

    pub(crate) fn new_attack_ground(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("NewAttackGround: no C++ in the tests")
    }

    pub(crate) fn new_attack_unit(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("NewAttackUnit: no C++ in the tests")
    }

    pub(crate) fn new_cast_calamity(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("NewCastCalamity: no C++ in the tests")
    }

    pub(crate) fn new_location(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("NewLocation: no C++ in the tests")
    }

    pub(crate) fn uc_action_changed(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UcActionChanged: no C++ in the tests")
    }

    pub(crate) fn uc_is_land_building(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UcIsLandBuilding: no C++ in the tests")
    }

    pub(crate) fn uc_ground_location(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UcGroundLocation: no C++ in the tests")
    }

    pub(crate) fn uc_create_unit(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UcCreateUnit: no C++ in the tests")
    }

    pub(crate) fn uc_create_unit_at(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UcCreateUnitAt: no C++ in the tests")
    }

    pub(crate) fn uc_play_creation_effect(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UcPlayCreationEffect: no C++ in the tests")
    }

    pub(crate) fn uc_last_linked_carrier(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UcLastLinkedCarrier: no C++ in the tests")
    }

    pub(crate) fn uc_last_linked(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UcLastLinked: no C++ in the tests")
    }

    pub(crate) fn pl_can_afford(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("PlCanAfford: no C++ in the tests")
    }

    pub(crate) fn pl_pay(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("PlPay: no C++ in the tests")
    }

    pub(crate) fn pl_add_wonder(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("PlAddWonder: no C++ in the tests")
    }

    pub(crate) fn pl_deselect(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("PlDeselect: no C++ in the tests")
    }

    pub(crate) fn pl_off_map_info(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("PlOffMapInfo: no C++ in the tests")
    }

    pub(crate) fn off_map_set_reason(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("OffMapSetReason: no C++ in the tests")
    }

    pub(crate) fn pl_load_class_media(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("PlLoadClassMedia: no C++ in the tests")
    }

    pub(crate) fn world_addr(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("WorldAddr: no C++ in the tests")
    }

    pub(crate) fn world_current_player(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("WorldCurrentPlayer: no C++ in the tests")
    }

    pub(crate) fn world_unit(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("WorldUnit: no C++ in the tests")
    }

    pub(crate) fn world_tile_blocked(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("WorldTileBlocked: no C++ in the tests")
    }

    pub(crate) fn map_tile(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("MapTile: no C++ in the tests")
    }

    pub(crate) fn tile_units(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("TileUnits: no C++ in the tests")
    }

    pub(crate) fn mesh_valid_tile(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("MeshValidTile: no C++ in the tests")
    }

    pub(crate) fn mesh_is_space_map(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("MeshIsSpaceMap: no C++ in the tests")
    }

    pub(crate) fn map_area_on_map(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("MapAreaOnMap: no C++ in the tests")
    }

    pub(crate) fn map_is_edge_tile(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("MapIsEdgeTile: no C++ in the tests")
    }

    pub(crate) fn tile_free(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("TileFree: no C++ in the tests")
    }

    pub(crate) fn ae_has(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("AeHas: no C++ in the tests")
    }

    pub(crate) fn ae_has2(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("AeHas2: no C++ in the tests")
    }

    pub(crate) fn ae_create(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("AeCreate: no C++ in the tests")
    }

    pub(crate) fn ref_dereference(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("RefDereference: no C++ in the tests")
    }

    pub(crate) fn unit_set_contains(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("UnitSetContains: no C++ in the tests")
    }

    pub(crate) fn continent_of_unit(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("ContinentOfUnit: no C++ in the tests")
    }

    pub(crate) fn continent_of_tile(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("ContinentOfTile: no C++ in the tests")
    }

    pub(crate) fn viewport_inverse_apply(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("ViewportInverseApply: no C++ in the tests")
    }

    pub(crate) fn verify(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("Verify: no C++ in the tests")
    }

    pub(crate) fn eff_unit(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("EffUnit: no C++ in the tests")
    }

    pub(crate) fn eff_between_units(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("EffBetweenUnits: no C++ in the tests")
    }

    pub(crate) fn eff_at(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("EffAt: no C++ in the tests")
    }

    pub(crate) fn eff_placed(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("EffPlaced: no C++ in the tests")
    }

    pub(crate) fn eff_between(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("EffBetween: no C++ in the tests")
    }

    pub(crate) fn eff_destroy(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("EffDestroy: no C++ in the tests")
    }

    pub(crate) fn eff_get(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("EffGet: no C++ in the tests")
    }

    pub(crate) fn eff_kind_of(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("EffKindOf: no C++ in the tests")
    }

    pub(crate) fn eff_finish_damaged(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("EffFinishDamaged: no C++ in the tests")
    }

    pub(crate) fn gfx_effect_get(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("GfxEffectGet: no C++ in the tests")
    }

    pub(crate) fn sound_object_get(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("SoundObjectGet: no C++ in the tests")
    }

    pub(crate) fn so_play_node(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("SoPlayNode: no C++ in the tests")
    }

    pub(crate) fn so_play(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("SoPlay: no C++ in the tests")
    }

    pub(crate) fn so_play_once(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("SoPlayOnce: no C++ in the tests")
    }

    pub(crate) fn sound_unload_sample(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("SoundUnloadSample: no C++ in the tests")
    }

    pub(crate) fn sound_stop(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("SoundStop: no C++ in the tests")
    }

    pub(crate) fn so_set_params(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("SoSetParams: no C++ in the tests")
    }

    pub(crate) fn node_reference(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("NodeReference: no C++ in the tests")
    }

    pub(crate) fn node_dereference(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("NodeDereference: no C++ in the tests")
    }

    pub(crate) fn so_calamity_params(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("SoCalamityParams: no C++ in the tests")
    }

    pub(crate) fn model_part0(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("ModelPart0: no C++ in the tests")
    }

    pub(crate) fn cx_is_color(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxIsColor: no C++ in the tests")
    }

    pub(crate) fn cx_set_color(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("CxSetColor: no C++ in the tests")
    }

    pub(crate) fn file_open_read(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("FileOpenRead: no C++ in the tests")
    }

    pub(crate) fn file_close(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("FileClose: no C++ in the tests")
    }

    pub(crate) fn file_read_u_long(_: P, _: &[i64], _: &[f32]) -> i64 {
        unreachable!("FileReadULong: no C++ in the tests")
    }

    pub(crate) fn cx_effect_height_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("CxEffectHeight: no C++ in the tests")
    }

    pub(crate) fn cx_max_velocity_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("CxMaxVelocity: no C++ in the tests")
    }

    pub(crate) fn uc_height_at_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("UcHeightAt: no C++ in the tests")
    }

    pub(crate) fn tile_height_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("TileHeight: no C++ in the tests")
    }

    pub(crate) fn mesh_z_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("MeshZ: no C++ in the tests")
    }

    pub(crate) fn mesh_get_z_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("MeshGetZ: no C++ in the tests")
    }

    pub(crate) fn phys_get_random_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("PhysGetRandom: no C++ in the tests")
    }

    pub(crate) fn phys_random_range_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("PhysRandomRange: no C++ in the tests")
    }

    pub(crate) fn ae_radius_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("AeRadius: no C++ in the tests")
    }

    pub(crate) fn so_volume_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("SoVolume: no C++ in the tests")
    }

    pub(crate) fn ge_model_radius_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("GeModelRadius: no C++ in the tests")
    }

    pub(crate) fn gfx_effect_size_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("GfxEffectSize: no C++ in the tests")
    }

    pub(crate) fn uc_inner_sphere_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("UcInnerSphere: no C++ in the tests")
    }

    pub(crate) fn un_stats_attack_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("UnStatsAttack: no C++ in the tests")
    }

    pub(crate) fn variant_quake_factor_f(_: P, _: &[i64], _: &[f32]) -> f64 {
        unreachable!("VariantQuakeFactor: no C++ in the tests")
    }
}

/// cbindgen:ignore
#[cfg(not(test))]
mod imp {
    use std::ffi::{c_long, c_ulong, c_void};

    use ee_base::math::types::{Ge3DPoint, GeColor, GeOrientation, GeTransformation, U2DPointFloat};
    use ee_render::gfx::effect_reads::{model_radius, Gobj, GraphicEffect};
    use ee_render::gfx::effect_state::EeGfxEffectRecord;
    use ee_render::gfx::ffi_manager::{ee_gfx_manager_destroy, ee_gfx_manager_find, EeGfxEffectManager};
    use ee_sim::world::layout::layout;
    use ee_sim::world::view::{UnitView, WorldRead};

    use crate::screens::area_effect_ffi::{
        ee_screens_ae_dereference, ee_screens_ae_radius, ee_screens_ael_add, ee_screens_aem_create,
    };
    use crate::screens::civ_whole_ffi::{ee_screens_ael_remove, ee_screens_aem_find};

    use super::super::records as rec;
    use super::super::{map, rast, O, P};

    extern "C" {
        fn ee_units_unit_call(what: i32, unit: *mut c_void, a: i64, b: i64, c: i64, d: i64) -> i64;
        fn ee_units_eu_take_hit(unit: *mut c_void, attacker: *mut c_void, damage: i64, player: u32, mode: i64);
        fn ee_units_eu_body(what: i32, unit: *mut c_void, a: i64, b: i64, c: i64) -> i64;
        fn ee_units_cu_body(what: i32, unit: *mut c_void, a: i64, b: i64, c: i64) -> i64;
        fn ee_units_eu_more(what: i32, unit: *mut c_void, a: *mut c_void, b: i64, c: i64);
        fn ee_units_uc_host(
            op: i32,
            class: *mut c_void,
            unit: *mut c_void,
            a: u64,
            b: i64,
            c: i64,
            f: *mut [f32; 4],
        ) -> i64;
        fn ee_units_cu_tiny(
            what: i32,
            unit: *mut c_void,
            a: *const c_void,
            b: i64,
            c: i64,
            x: f32,
            y: f32,
            z: f32,
        ) -> i64;
        fn ee_units_cu_more(
            what: i32,
            unit: *mut c_void,
            a: i64,
            b: i64,
            c: i64,
            x: f32,
            y: f32,
            z: f32,
            out_x: *mut f32,
            out_y: *mut f32,
        ) -> f32;
        fn ee_units_cu_outermost_carrier(unit: *mut c_void) -> *mut c_void;
        fn ee_units_cu_set_velocity(unit: *const c_void, cx: *mut c_void, value: f32);
        fn ee_units_waypoints_len(list: *const c_void) -> usize;
        fn ee_units_waypoints_next(unit: u64) -> i32;
        fn ee_units_waypoints_start(list: *const c_void, out: *mut f32, length: *mut f32) -> i32;
        fn ee_units_waypoints_drop(unit: u64);
        fn ee_units_group_tell(g: *mut c_void, unit: *mut c_void, location: *const [f32; 3]);
        fn ee_units_unit_set_goal(unit: u64, goal: u64, keep: bool, index: i32);
        fn ee_units_ucp_call(what: i32, class: *mut c_void, unit: *mut c_void, a: u64, b: i64) -> i64;
        fn ee_units_ub_body(what: i32, a: u64, b: u64, c: i64, d: i64, e: i64) -> i64;
        fn ee_units_cgq_find_drop_location(unit: u64, target: u64, point: *mut [f32; 3]) -> u64;
        fn ee_units_goal_new_point(kind: u8, arg: bool, op: i32, x: f32, y: f32, z: f32) -> *mut c_void;
        fn ee_units_goal_new_call(
            kind: u8,
            arg: bool,
            op: i32,
            a: u64,
            b: u64,
            i0: i64,
            i1: i64,
            i2: i64,
        ) -> *mut c_void;
        fn ee_units_goal_new_location(
            arg: bool,
            x: f32,
            y: f32,
            z: f32,
            forced_move: bool,
            should_face: bool,
            yaw: f32,
            auto_waypoint: bool,
            group_path_state: u8,
        ) -> *mut c_void;
        fn ee_units_uck_call(what: i32, class: *mut c_void, unit: *mut c_void, a: u64, b: i64, c: i64, f: f32) -> i64;
        fn ee_units_uck_dispatch(
            row: usize,
            class: *mut c_void,
            unit: *mut c_void,
            a: u64,
            b: i64,
            c: i64,
            f: *mut f32,
        ) -> i64;
        fn ee_units_uc_rest(
            what: i32,
            class: *mut c_void,
            unit: *mut c_void,
            a: u64,
            b: i64,
            c: i64,
            f: *mut [f32; 4],
        ) -> i64;
        fn ee_units_ucn_height_at(class: u64, unit: u64, x: f32, y: f32, z: f32) -> f32;
        fn ee_units_player_virtual(
            refs: *const c_void,
            op: i32,
            object: *mut c_void,
            a: i64,
            b: i64,
            base: bool,
        ) -> i64;
        fn ee_units_player_units(refs: *const c_void, what: u32, unit: *mut c_void, a: bool, b: bool) -> c_long;
        fn ee_units_player_pay(player: *mut c_void, tech: *mut c_void, unit_type: c_long, fraction: f32);
        fn ee_units_player_rest(player: *mut c_void, what: u32, a: u64, b: i64, c: i64) -> i64;
        fn ee_units_selection(
            player: *mut c_void,
            op: i32,
            unit: *mut c_void,
            id: i64,
            ids: *const c_long,
            n: usize,
            flag: bool,
            flag2: bool,
        ) -> bool;
        fn ee_units_off_map_info(lists: *mut c_void, unit: u64) -> *mut ee_sim::units::player_lists::EeUnitsOffMapInfo;
        fn ee_units_uu_compute_sound(
            volume: f32,
            location: *const [f32; 3],
            volume_out: *mut f32,
            pan: *mut f32,
            pitch: *mut f32,
        );
        fn ee_unit_sets_contains(index: usize, unit_type: u32) -> bool;
        fn ee_astar_cmq_unit_region_id(r: *const c_void, unit: u64, kind: c_long) -> u16;
        fn ee_astar_cmq_region_id(r: *const c_void, x: c_long, y: c_long, kind: c_long) -> u16;
        fn ee_gfx_geffect_get(index: c_ulong) -> *mut c_void;
        fn ee_sound_manager_play_node(
            m: *const c_void,
            sample: u32,
            volume: f32,
            pan: f32,
            pitch: f32,
            looping: bool,
        ) -> *mut c_void;
        fn ee_sound_manager_play(
            m: *const c_void,
            sample: u32,
            volume: f32,
            pan: f32,
            pitch: f32,
            looping: bool,
        ) -> u32;
        fn ee_sound_manager_unload(m: *const c_void, id: u32) -> i32;
        fn ee_sound_manager_stop_node(m: *const c_void, node: *mut c_void, flag: bool) -> i32;
        fn ee_sound_manager_node_set_parameters(
            m: *const c_void,
            node: *mut c_void,
            volume: f32,
            pan: f32,
            pitch: f32,
        ) -> i32;
        fn ee_sound_node_reference(node: *mut c_void);
        fn ee_sound_node_dereference(node: *mut c_void);
        fn ee_ge_tm_is_valid(mesh: *const c_void, x: c_ulong, y: c_ulong, tile: bool) -> bool;
        fn ee_fs_file_open(file: *mut c_void, access: c_ulong) -> c_long;
        fn ee_fs_file_close(file: *mut c_void) -> c_long;
        fn ee_fs_read_ulong(file: *mut c_void, value: *mut c_ulong) -> c_long;
        fn ee_rtsphyscpp_random(physics: usize) -> f32;
        fn ee_error_verify(file: *const std::ffi::c_char, line: c_ulong, expression: *const std::ffi::c_char);
    }

    // the bodies' constants (ee_sim's, as the C++ passed them)
    use ee_sim::combat::goal_dispatch::{EE_COMBAT_GOAL_NEW_ATTACK, EE_COMBAT_GOAL_NEW_GROUND};
    use ee_sim::units::cls_dispatch::{
        EE_UNITS_BODY_CREATE_UNIT, EE_UNITS_BODY_CREATE_UNIT_AT, EE_UNITS_BODY_GROUND_LOCATION,
        EE_UNITS_BODY_IS_LAND_BUILDING,
    };
    use ee_sim::units::cu_body::{EE_UNITS_CU_DO_SET_BUILT, EE_UNITS_CU_DO_START_ACTION};
    use ee_sim::units::cu_life::EE_UNITS_CU_DO_CLEAR_GOALS;
    use ee_sim::units::cu_misc::{
        EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, EE_UNITS_CU_DO_HALT, EE_UNITS_CU_DO_PLAY_EFFECT, EE_UNITS_CU_DO_SET_DISABLED,
        EE_UNITS_CU_DO_TAKE_OFF_MAP,
    };
    use ee_sim::units::cu_more::EE_UNITS_CUM_DO_EFFECT_HEIGHT;
    use ee_sim::units::cu_world::{EE_UNITS_CU_DO_CLEAR_BUILD_TARGETS, EE_UNITS_CU_DO_GET_EFFECT};
    use ee_sim::units::eu_body::EE_UNITS_EU_DO_SET_HIT_POINTS;
    use ee_sim::units::player::EE_UNITS_PLAYER_CAN_AFFORD;
    use ee_sim::units::player_rest::EE_UNITS_PLAYER_REST_MEDIA_CHECK;
    use ee_sim::units::rust_goal::EE_UNITS_GOAL_NEW_CALAMITY;
    use ee_sim::units::u12a_small::{
        EE_UNITS_CU_T_DO_SET_LOCATION, EE_UNITS_CU_T_DO_SET_OWNER, EE_UNITS_CU_T_DO_SET_TRANSFORMATION,
    };
    use ee_sim::units::uc_rest::{EE_UNITS_UC_DO_R_LAST_LINKED, EE_UNITS_UC_DO_R_TILE_FREE};
    use ee_sim::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED;
    use ee_sim::units::ucp_people::EE_UNITS_UCP_DO_PLAY_UNIT_EFFECT;
    use ee_sim::units::unit_calls::{EE_UNITS_VC_KILL, EE_UNITS_VC_SIGHT_OFF_HERE, EE_UNITS_VC_SIGHT_ON_HERE};
    use ee_sim::units::uu_body::{EE_UNITS_UB_DO_PLAYER_CLASS_GRAPHIC, EE_UNITS_UB_DO_UPDATE_UNIT_TILE};

    /// `kGoalAttackGround` (rust/sim/unit_ids.h)
    const GOAL_ATTACK_GROUND: u8 = 3;
    /// `kAIPathNonSpace` (rust/sim/game_ids.h)
    const AI_PATH_NON_SPACE: c_long = 4;
    /// `kFileAccessRead` (rust/base/lle_enums.h)
    const FILE_ACCESS_READ: c_ulong = 1;

    fn v(p: P) -> *mut c_void {
        p as *mut c_void
    }

    /// A pointer argument as the C++ cast it.
    fn at<'a, T>(x: i64) -> &'a mut T {
        // SAFETY: the caller's live object of that type (the C++ case dereferenced the same pointer)
        unsafe { &mut *(x as usize as *mut T) }
    }

    fn b(x: i64) -> bool {
        x != 0
    }

    fn l(x: i64) -> c_long {
        x as c_long
    }

    /// `EEUnitCast<EEComplexUnit>(unit)`.
    fn complex_cast(u: P) -> P {
        if u == 0 {
            return 0;
        }
        let kind = rec::rts(u).mObjectKind.mValue as usize;
        if ee_sim::units::kinds::EE_UNIT_OBJECT_KINDS[kind] & ee_sim::units::kinds::EE_OBJECT_KIND_COMPLEX_UNIT != 0 {
            u
        } else {
            0
        }
    }

    /// `cx->mPhysicalModel.GetLocation()`.
    fn location<'a>(cx: P) -> &'a mut GeTransformation {
        at((cx + layout().complex_location as usize) as i64)
    }

    /// `EEUnit::GetPosition`: a complex unit's model's location, else the centre of its tile at ground height.
    fn unit_position(u: P) -> Ge3DPoint {
        if complex_cast(u) != 0 {
            let t = location(u);
            return Ge3DPoint { x: t.x(), y: t.y(), z: t.z() };
        }
        let r = rec::rts(u);
        Ge3DPoint { x: r.mTileX as f32 + 0.5, y: r.mTileY as f32 + 0.5, z: map::tile_height(r.mTile as P) }
    }

    /// `EEUnit::GetModel`: a complex foundation's is its player's foundation graphic, else its upgrade's model.
    fn unit_model(u: P) -> P {
        let cx = complex_cast(u);
        if cx != 0 && rec::cx(cx).mIsFoundation {
            let un = rec::un(u);
            // SAFETY: EEGetPlayerClassGraphic's body (uu_body.rs)
            return unsafe {
                ee_units_ub_body(
                    EE_UNITS_UB_DO_PLAYER_CLASS_GRAPHIC,
                    rec::rts(u).mPlayer as u64,
                    un.mUnitClass as u64,
                    0,
                    0,
                    0,
                )
            } as P;
        }
        rec::stats_links(rec::un(u).mStats as P).mModel as P
    }

    /// `gWorld.mEffectManager->mRust`.
    fn effects() -> *mut EeGfxEffectManager {
        // SAFETY: the world's live effect manager (`EEEffectManager`'s only member, `mRust`)
        unsafe { *(rec::g_fields().mEffectManager as *const *mut EeGfxEffectManager) }
    }

    fn sound_manager() -> *const c_void {
        super::super::globals::get!(gSoundManager) as *const c_void
    }

    /// An `EESoundObject`'s `GetSampleID()`.
    fn sample_id(sound: P) -> u32 {
        // SAFETY: a live sound object's member at the world layout's offset
        unsafe { *((sound + layout().sound_sample_id as usize) as *const c_ulong) as u32 }
    }

    fn sound<'a>(s: P) -> &'a ee_data::tables::EeDataSoundFields {
        // SAFETY: a live sound object's record
        unsafe { &*crate::preload_media::sound_fields(s) }
    }

    /// `EeSoundWide`: a none (-1) or paused (-2) id keeps all bits set on LP64.
    fn wide(x: u32) -> c_ulong {
        if x >= 0xffff_fffe {
            x as i32 as c_long as c_ulong
        } else {
            x as c_ulong
        }
    }

    /// `gContinentManager.mRecord` (its only member).
    fn continents() -> *const c_void {
        std::ptr::addr_of!(super::super::global_objects::gContinentManager) as *const c_void
    }

    fn physics() -> usize {
        super::super::globals::get!(gPhysics) as usize
    }

    /// `EEPlayerRefs(player)` (the player's records and the registered host).
    fn refs(pl: P) -> ee_sim::units::player::EeUnitsPlayerRefs {
        ee_sim::units::player::refs_of(pl as u64).expect("a player host")
    }

    fn effect_record<'a>(e: P) -> &'a mut EeGfxEffectRecord {
        // SAFETY: a live effect's record (`EEEffect::mRecord`, its first member)
        unsafe { &mut **(e as *const *mut EeGfxEffectRecord) }
    }

    /// `ESVERIFY_AT(ok, line)`.
    fn verify_at(ok: bool, line: i64) {
        if !ok {
            // SAFETY: NUL-terminated strings
            unsafe {
                ee_error_verify(
                    c"C:\\EEX\\Empire Earth\\Empire Earth\\EEGameOps.cpp".as_ptr(),
                    line as c_ulong,
                    c"a[0] != 0".as_ptr(),
                )
            };
        }
    }

    /// `gDataPath` (`civ`: `gCivilizationDataPath`).
    fn data_path(civ: bool) -> usize {
        if civ {
            crate::gamecpp::globals::get!(gCivilizationDataPath) as usize
        } else {
            crate::gamecpp::globals::get!(gDataPath) as usize
        }
    }

    /// The counted objects' Dereference ops (UReferenceCounter's: Rust's, LLE/UI round 12), answered before the C++
    /// host (`hf`); `None` for any other op.
    pub(crate) fn counted(op: O, p: P) -> Option<i64> {
        // SAFETY (every unsafe block): the C++ case's call, over the live objects the caller passed
        unsafe {
            match op {
                O::EntryDereferenceEvent
                | O::EntryDereferenceAction
                | O::FontDereference
                | O::RoBitmapDereference
                | O::FxSurfaceDereference
                | O::FwGeffDeref => ee_render::ge::cppobj::release(p as usize),
                // a texture's and a model's own Dereference (their managers' counts)
                O::DtTexDereference => {
                    ee_render::ge::texobj_tex::ee_ge_tex_dereference(ee_render::ge::cppobj::counted(p as usize))
                }
                O::FwModelDeref => {
                    ee_render::ge::modobj::ee_ge_mod_dereference(ee_render::ge::cppobj::counted(p as usize))
                }
                O::DataPathDereference | O::CivPathDereference => {
                    ee_render::ge::cppobj::release(data_path(op == O::CivPathDereference))
                }
                _ => return None,
            }
        }
        Some(0)
    }

    /// The arguments padded to the C++ entry's eight (an operation reads only its own).
    fn pad(a: &[i64], f: &[f32]) -> ([i64; 8], [f32; 8]) {
        let mut ai = [0i64; 8];
        ai[..a.len()].copy_from_slice(a);
        let mut fi = [0f32; 8];
        fi[..f.len()].copy_from_slice(f);
        (ai, fi)
    }

    /// `UnGetComplex`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn un_get_complex(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { rec::un(p).mComplexUnit as i64 }
    }

    /// `UnPlayer`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn un_player(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { rec::rts(p).mPlayer as i64 }
    }

    /// `UnTileNode`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn un_tile_node(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { rec::rts(p).mTileNode as i64 }
    }

    /// `UnPosition`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn un_position(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                *at::<Ge3DPoint>(a[0]) = unit_position(p);
                0
            }
        }
    }

    /// `UnGetModel`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn un_get_model(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { unit_model(p) as i64 }
    }

    /// `UnKill`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn un_kill(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            ee_units_unit_call(
                EE_UNITS_VC_KILL,
                v(p),
                (b(a[0]) as i64) | (b(a[1]) as i64) << 1 | (b(a[2]) as i64) << 2,
                0,
                0,
                0,
            )
        }
    }

    /// `UnTakeHit`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn un_take_hit(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_eu_take_hit(
                    v(p),
                    a[0] as usize as *mut c_void,
                    l(a[1]) as i64,
                    a[2] as c_ulong as u32,
                    l(a[3]) as i64,
                );
                0
            }
        }
    }

    /// `UnTechNode`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn un_tech_node(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let tree = crate::tech_tree::objects::player_tree(rec::rts(p).mPlayer as P);
                let class = rec::un(p).mUnitClass as P;
                crate::tech_tree::objects::get(tree, rec::uc(class).mTechnology as c_long) as i64
            }
        }
    }

    /// `UnCastComplex`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn un_cast_complex(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { complex_cast(p) as i64 }
    }

    /// `CxLocation`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_location(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                *at::<GeTransformation>(a[0]) = *location(p);
                0
            }
        }
    }

    // ---- the loaded ghosts' units and the gather goals' units (player/tech round 13: were EESaveLoad.cpp's Pw cases)

    /// `ee_units_cu_tiny(EE_UNITS_CU_T_DO_CREATE, ...)`: a new complex unit (one reference).
    pub(crate) fn pw_complex_create() -> P {
        // SAFETY: the units' own constructor (no unit, no arguments)
        unsafe {
            ee_units_cu_tiny(
                ee_sim::units::u12a_small::EE_UNITS_CU_T_DO_CREATE,
                std::ptr::null_mut(),
                std::ptr::null(),
                0,
                0,
                0.0,
                0.0,
                0.0,
            ) as P
        }
    }

    /// `cx->EEUnit::Init(class, player)`.
    pub(crate) fn pw_cx_init_unit(cx: P, class: P, player: P) {
        // SAFETY: the new complex unit, a live class and player
        unsafe {
            ee_units_eu_more(ee_sim::units::eu_more::EE_UNITS_EUM_DO_INIT_COMPLEX, v(cx), v(class), 0, player as i64)
        }
    }

    /// `cx->mPhysicalModel.SetLocation(t)`.
    pub(crate) fn pw_cx_set_placement(cx: P, t: &GeTransformation) {
        *location(cx) = *t;
    }

    /// `EEUnit::Create(class, x, y, player)`: a new simple unit (`new EEUnit`, then its Init; the class host's case).
    pub(crate) fn pw_unit_create(class: P, x: i64, y: i64, player: P) -> P {
        let mut f = [0.0f32; 4];
        // SAFETY: a live class and player; the host's float slot
        unsafe {
            ee_units_uc_host(
                ee_sim::units::uc_create::EE_UNITS_UC_SIMPLE_CREATE,
                v(class),
                std::ptr::null_mut(),
                player as u64,
                x,
                y,
                &mut f,
            ) as P
        }
    }

    /// `EEGatherGoalCast(goal)`: the goal when it is a gather goal (`kGoalGather`), else 0.
    pub(crate) fn pw_gather_goal(goal: P) -> P {
        // SAFETY: a live goal's base record (EEUnitGoal's first base)
        if goal != 0 && unsafe { (*(goal as *const ee_sim::units::goal_obj::EeUnitsGoalBase)).kind } == 6 {
            goal
        } else {
            0
        }
    }

    /// A gather goal's resource and storage (`GetGatherResource()`, `GetGatherStorage()`).
    pub(crate) fn pw_gather_units(goal: P) -> (P, P) {
        let base = goal as *const ee_sim::units::goal_obj::EeUnitsGoalBase;
        let op = ee_sim::units::rust_goal::EE_UNITS_GOAL_GATHER_FIELDS;
        // SAFETY: a live gather goal's base
        unsafe {
            (
                ee_sim::units::goal_obj::ee_units_goal_call(op, base, 0, 0, std::ptr::null_mut()) as P,
                ee_sim::units::goal_calls::ee_units_goal_field(op, base, 0) as P,
            )
        }
    }

    /// `CxSetTransformation`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_transformation(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let t = *at::<GeTransformation>(a[0]);
                ee_units_cu_tiny(
                    EE_UNITS_CU_T_DO_SET_TRANSFORMATION,
                    v(p),
                    a[0] as usize as *const c_void,
                    b(a[1]) as i64,
                    0,
                    t.x(),
                    t.y(),
                    0.0,
                );
                0
            }
        }
    }

    /// `CxClearBuildTargets`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_clear_build_targets(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_BUILD_TARGETS, v(p), 0, 0, 0);
                0
            }
        }
    }

    /// `CxNumGoalQueues`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_num_goal_queues(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let t = WorldRead::begin();
                UnitView::of(&t, p as u64).map_or(0, |u| u.goal_queues().len()) as c_ulong as i64
            }
        }
    }

    /// `CxClearGoalQueue`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_clear_goal_queue(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, v(p), a[0] as c_ulong as i64, 0, 0);
                0
            }
        }
    }

    /// `CxClearGoals`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_clear_goals(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOALS, v(p), l(a[0]) as i64, 0, 0);
                0
            }
        }
    }

    /// `CxSetDisabled`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_disabled(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_cu_body(EE_UNITS_CU_DO_SET_DISABLED, v(p), b(a[0]) as i64, l(a[1]) as i64, 0);
                0
            }
        }
    }

    /// `CxStartAction`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_start_action(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, v(p), l(a[0]) as i64, 0, 0);
                0
            }
        }
    }

    /// `CxHalt`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_halt(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_cu_body(EE_UNITS_CU_DO_HALT, v(p), 0, 0, 0);
                0
            }
        }
    }

    /// `CxSetBuilt`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_built(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_cu_body(EE_UNITS_CU_DO_SET_BUILT, v(p), l(a[0]) as i64, l(a[1]) as i64, l(a[2]) as i64);
                0
            }
        }
    }

    /// `CxSetIsTinted`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_is_tinted(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                cx().mIsTinted = b(a[0]);
                0
            }
        }
    }

    /// `CxTakeOffMap`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_take_off_map(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_cu_body(EE_UNITS_CU_DO_TAKE_OFF_MAP, v(p), 0, 0, 0);
                0
            }
        }
    }

    /// `CxSetHitPoints`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_hit_points(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_eu_body(EE_UNITS_EU_DO_SET_HIT_POINTS, v(p), l(a[0]) as i64, 0, 0);
                0
            }
        }
    }

    /// `CxSetOpenFraction`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_open_fraction(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                cx().mOpenFraction = f[0];
                0
            }
        }
    }

    /// `CxGetEffect`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_get_effect(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                (ee_units_cu_body(EE_UNITS_CU_DO_GET_EFFECT, v(p), l(a[0]) as i64, a[1], 0) != 0) as i64
            }
        }
    }

    /// `CxIsCarried`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_is_carried(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { (!cx().mPreviousPart.is_null() || !cx().mNextPart.is_null()) as i64 }
    }

    /// `CxOutermostCarrier`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_outermost_carrier(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { ee_units_cu_outermost_carrier(v(p)) as i64 }
    }

    /// `CxWaypointCount`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_waypoint_count(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let list = *((p + layout().complex_waypoints as usize) as *const *const c_void);
                ee_units_waypoints_len(list) as i64
            }
        }
    }

    /// `CxNextWaypoint`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_next_waypoint(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { ee_units_waypoints_next(p as u64) as i64 }
    }

    /// `CxGetPathStart`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_get_path_start(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let list = *((p + layout().complex_waypoints as usize) as *const *const c_void);
                ee_units_waypoints_start(list, &mut at::<Ge3DPoint>(a[0]).x, a[1] as usize as *mut f32) as c_long as i64
            }
        }
    }

    /// `CxDropPath`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_drop_path(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_waypoints_drop(p as u64);
                0
            }
        }
    }

    /// `CxSet2DPosition`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set2_d_position(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                cx().mU0DC = *at::<U2DPointFloat>(a[0]);
                0
            }
        }
    }

    /// `CxU0DC`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_u0_dc(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { std::ptr::addr_of_mut!(cx().mU0DC) as i64 }
    }

    /// `GroupTell`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn group_tell(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_group_tell(v(p), a[0] as usize as *mut c_void, at::<[f32; 3]>(a[1]));
                0
            }
        }
    }

    /// `CxSetLauncherClass`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_launcher_class(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                cx().mLauncherClass = a[0] as usize as *mut _;
                0
            }
        }
    }

    /// `CxSetOwner`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_owner(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_cu_tiny(EE_UNITS_CU_T_DO_SET_OWNER, v(p), a[0] as usize as *const c_void, 0, 0, 0.0, 0.0, 0.0);
                0
            }
        }
    }

    /// `CxSetGoal`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_goal(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_unit_set_goal(p as u64, a[0] as u64, b(a[1]), l(a[2]) as i32);
                0
            }
        }
    }

    /// `CxSetVelocity`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_velocity(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_cu_set_velocity(rec::un_fields(p) as *const c_void, rec::cx_fields(p) as *mut c_void, f[0]);
                0
            }
        }
    }

    /// `CxSetProjectileStart`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_projectile_start(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                cx().mProjectileStart = *at::<Ge3DPoint>(a[0]);
                0
            }
        }
    }

    /// `CxSetLocation`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_location(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let at = *at::<Ge3DPoint>(a[0]);
                ee_units_cu_tiny(
                    EE_UNITS_CU_T_DO_SET_LOCATION,
                    v(p),
                    std::ptr::null(),
                    b(a[1]) as i64,
                    0,
                    at.x,
                    at.y,
                    at.z,
                );
                0
            }
        }
    }

    /// `CxSetHeight`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_height(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                cx().mHeight = f[0];
                0
            }
        }
    }

    /// `CxSetFlightTime`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_flight_time(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                cx().mFlightTime = l(a[0]);
                0
            }
        }
    }

    /// `CxSetOrientation`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_orientation(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                cx().mOrientation = GeOrientation { yaw: f[0], pitch: f[1], roll: f[2] };
                0
            }
        }
    }

    /// `CxPlayEffect`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_play_effect(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_cu_body(EE_UNITS_CU_DO_PLAY_EFFECT, v(p), l(a[0]) as i64, 0, 0);
                0
            }
        }
    }

    /// `PlayUnitEffect`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn play_unit_effect(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_ucp_call(EE_UNITS_UCP_DO_PLAY_UNIT_EFFECT, std::ptr::null_mut(), v(p), 0, l(a[0]) as i64);
                0
            }
        }
    }

    /// `CxSightOffHere`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_sight_off_here(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_unit_call(EE_UNITS_VC_SIGHT_OFF_HERE, v(p), 0, 0, 0, 0);
                0
            }
        }
    }

    /// `CxSightOnHere`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_sight_on_here(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_unit_call(EE_UNITS_VC_SIGHT_ON_HERE, v(p), 0, 0, 0, 0);
                0
            }
        }
    }

    /// `CxSetSight`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_sight(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                cx().mSight = f[0];
                0
            }
        }
    }

    /// `CxIsProtected`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_is_protected(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let c = cx();
                (c.mIsDisabled && (c.mDisabledReason == 0x1a || c.mDisabledReason == 0x1c)) as i64
            }
        }
    }

    /// `CxSetIsDeletable`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_is_deletable(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                cx().mIsDeletable = b(a[0]);
                0
            }
        }
    }

    /// `CxAreaEffectsAdd`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_area_effects_add(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_screens_ael_add(std::ptr::addr_of_mut!(cx().mAreaEffects).cast(), a[0] as usize as *mut _);
                0
            }
        }
    }

    /// `CxAreaEffectsRemove`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_area_effects_remove(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_screens_ael_remove(std::ptr::addr_of_mut!(cx().mAreaEffects).cast(), l(a[0]));
                0
            }
        }
    }

    /// `UpdateUnitTile`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn update_unit_tile(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_ub_body(EE_UNITS_UB_DO_UPDATE_UNIT_TILE, a[0] as u64, p as u64, a[1], a[2], 0);
                0
            }
        }
    }

    /// `CombatFindDrop`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn combat_find_drop(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_cgq_find_drop_location(p as u64, a[0] as u64, at::<[f32; 3]>(a[1])) as i64
            }
        }
    }

    /// `NewAttackGround`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn new_attack_ground(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let t = *at::<Ge3DPoint>(a[0]);
                ee_units_goal_new_point(GOAL_ATTACK_GROUND, b(a[1]), EE_COMBAT_GOAL_NEW_GROUND, t.x, t.y, t.z) as i64
            }
        }
    }

    /// `NewAttackUnit`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn new_attack_unit(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            ee_units_goal_new_call(2, b(a[1]), EE_COMBAT_GOAL_NEW_ATTACK, p as u64, a[0] as u64, b(a[2]) as i64, 0, 0)
                as i64
        }
    }

    /// `NewCastCalamity`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn new_cast_calamity(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            ee_units_goal_new_call(
                11,
                b(a[4]),
                EE_UNITS_GOAL_NEW_CALAMITY,
                p as u64,
                a[0] as u64,
                l(a[1]) as i64,
                l(a[2]) as i64,
                l(a[3]) as i64,
            ) as i64
        }
    }

    /// `NewLocation`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn new_location(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let t = *at::<Ge3DPoint>(a[0]);
                ee_units_goal_new_location(b(a[1]), t.x, t.y, t.z, b(a[2]), b(a[3]), f[0], b(a[4]), a[5] as u8) as i64
            }
        }
    }

    /// `UcActionChanged`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn uc_action_changed(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, v(p), a[0] as usize as *mut c_void, 0, 0, 0, 0.0);
                0
            }
        }
    }

    /// `UcIsLandBuilding`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn uc_is_land_building(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                (ee_units_uck_dispatch(
                    EE_UNITS_BODY_IS_LAND_BUILDING,
                    v(p),
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    std::ptr::null_mut(),
                ) != 0) as i64
            }
        }
    }

    /// `UcGroundLocation`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn uc_ground_location(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_uck_dispatch(
                    EE_UNITS_BODY_GROUND_LOCATION,
                    v(p),
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    &mut at::<Ge3DPoint>(a[0]).x,
                );
                0
            }
        }
    }

    /// `UcCreateUnit`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn uc_create_unit(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            ee_units_uck_dispatch(
                EE_UNITS_BODY_CREATE_UNIT,
                v(p),
                std::ptr::null_mut(),
                a[4] as u64,
                (l(a[0]) as u32 as i64) | ((l(a[1]) as u32 as u64) << 32) as i64,
                (l(a[2]) as i64) * 2 + b(a[3]) as i64,
                std::ptr::null_mut(),
            )
        }
    }

    /// `UcCreateUnitAt`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn uc_create_unit_at(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            ee_units_uck_dispatch(
                EE_UNITS_BODY_CREATE_UNIT_AT,
                v(p),
                std::ptr::null_mut(),
                0,
                a[0],
                (l(a[1]) as i64) * 2,
                std::ptr::null_mut(),
            )
        }
    }

    /// `UcPlayCreationEffect`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn uc_play_creation_effect(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let effect = rec::uc_links(p).mCreationEffect as P;
                if effect != 0 {
                    super::super::fx_world::ee_gamecpp_fw_unit_effect(
                        effects(),
                        a[0] as usize as *mut c_void,
                        v(effect),
                        std::ptr::null_mut(),
                        false,
                        0,
                        0,
                    );
                }
                0
            }
        }
    }

    /// `UcLastLinkedCarrier`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn uc_last_linked_carrier(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let last = ee_units_uc_rest(
                    EE_UNITS_UC_DO_R_LAST_LINKED,
                    v(p),
                    std::ptr::null_mut(),
                    a[0] as u64,
                    0,
                    0,
                    std::ptr::null_mut(),
                );
                rec::cx(last as P).mPreviousPart as i64
            }
        }
    }

    /// `UcLastLinked`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn uc_last_linked(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            ee_units_uc_rest(
                EE_UNITS_UC_DO_R_LAST_LINKED,
                v(p),
                std::ptr::null_mut(),
                a[0] as u64,
                0,
                0,
                std::ptr::null_mut(),
            )
        }
    }

    /// `PlCanAfford`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn pl_can_afford(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let r = refs(p);
                (ee_units_player_virtual(
                    std::ptr::from_ref(&r).cast(),
                    EE_UNITS_PLAYER_CAN_AFFORD,
                    a[0] as usize as *mut c_void,
                    l(a[1]) as i64,
                    l(a[2]) as i64,
                    false,
                ) != 0) as i64
            }
        }
    }

    /// `PlPay`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn pl_pay(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_player_pay(v(p), a[0] as usize as *mut c_void, l(a[1]), f[0]);
                0
            }
        }
    }

    /// `PlAddWonder`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn pl_add_wonder(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let r = refs(p);
                ee_units_player_units(std::ptr::from_ref(&r).cast(), 7, a[0] as usize as *mut c_void, b(a[1]), false);
                0
            }
        }
    }

    /// `PlDeselect`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn pl_deselect(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_selection(v(p), 7, a[0] as usize as *mut c_void, 0, std::ptr::null(), 0, false, false);
                0
            }
        }
    }

    /// `PlOffMapInfo`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn pl_off_map_info(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { ee_units_off_map_info(super::super::pobj(p).mLists.cast(), a[0] as u64) as i64 }
    }

    /// `OffMapSetReason`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn off_map_set_reason(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                at::<ee_sim::units::player_lists::EeUnitsOffMapInfo>(p as i64).mReason = l(a[0]);
                0
            }
        }
    }

    /// `PlLoadClassMedia`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn pl_load_class_media(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_player_rest(v(p), EE_UNITS_PLAYER_REST_MEDIA_CHECK, l(a[0]) as u64, 0, 0);
                0
            }
        }
    }

    /// `WorldAddr`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn world_addr(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { rec::g_world() as i64 }
    }

    /// `WorldCurrentPlayer`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn world_current_player(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { map::local_player() as i64 }
    }

    /// `WorldUnit`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn world_unit(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { map::world_unit(a[0] as c_ulong as i64) as i64 }
    }

    /// `WorldTileBlocked`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn world_tile_blocked(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { (map::tile_height(map::map_tile(map::world_map(), a[0], a[1])) < 0.0) as i64 }
    }

    /// `MapTile`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn map_tile(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { map::map_tile(map::world_map(), l(a[0]) as i64, l(a[1]) as i64) as i64 }
    }

    /// `TileUnits`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn tile_units(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { *((p + layout().tile_units as usize) as *const P) as i64 }
    }

    /// `MeshValidTile`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn mesh_valid_tile(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_ge_tm_is_valid(rast::world_mesh().cast(), l(a[0]) as c_ulong, l(a[1]) as c_ulong, true) as i64
            }
        }
    }

    /// `MeshIsSpaceMap`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn mesh_is_space_map(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                (ee_render::ge::tmobj::ee_ge_tm_get(
                    rast::world_mesh(),
                    ee_render::ge::tmobj::EeGeTmVal::SpaceTileCount,
                ) > 0) as i64
            }
        }
    }

    /// `MapAreaOnMap`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn map_area_on_map(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let (x, y, radius) = (a[0] as c_ulong, a[1] as c_ulong, a[2] as c_ulong);
                let diagonal = ((radius.wrapping_mul(radius)) as f64 * 2.0).sqrt() as f32;
                let r = ee_base::math::um::floor_unsigned(diagonal + 0.5) as c_ulong;
                let m = map::world_map();
                let has = |x: c_ulong, y: c_ulong| map::map_tile(m, x as i64, y as i64) != 0;
                (has(x.wrapping_sub(r), y)
                    && has(x.wrapping_add(r), y)
                    && has(x, y.wrapping_sub(r))
                    && has(x, y.wrapping_add(r))) as i64
            }
        }
    }

    /// `MapIsEdgeTile`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn map_is_edge_tile(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let r = &*map::map_rts(map::world_map());
                let (x, y) = (l(a[0]), l(a[1]));
                (x + y == r.mL195608 || y - x == r.mL195610 || x + y == r.mL19560C || x - y == r.mL195610) as i64
            }
        }
    }

    /// `TileFree`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn tile_free(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                (ee_units_uc_rest(
                    EE_UNITS_UC_DO_R_TILE_FREE,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    0,
                    a[0] as c_ulong as i64,
                    a[1] as c_ulong as i64,
                    std::ptr::null_mut(),
                ) != 0) as i64
            }
        }
    }

    /// `AeHas`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn ae_has(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                (!ee_screens_aem_find(
                    crate::screens::ae_direct::aem_manager() as *mut c_void,
                    l(a[0]),
                    l(a[1]) as f32,
                    l(a[2]) as f32,
                    l(a[3]) as c_ulong,
                    false,
                    std::ptr::null_mut(),
                )
                .is_null()) as i64
            }
        }
    }

    /// `AeHas2`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn ae_has2(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                (!ee_screens_aem_find(
                    crate::screens::ae_direct::aem_manager() as *mut c_void,
                    l(a[0]),
                    l(a[1]) as f32,
                    l(a[2]) as f32,
                    l(a[3]) as c_ulong,
                    true,
                    std::ptr::null_mut(),
                )
                .is_null()) as i64
            }
        }
    }

    /// `AeCreate`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn ae_create(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            ee_screens_aem_create(crate::screens::ae_direct::aem_manager(), a[0] as c_ulong as u64, a[1] as usize)
                as i64
        }
    }

    /// `RefDereference`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn ref_dereference(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_screens_ae_dereference(p as *mut _);
                0
            }
        }
    }

    /// `UnitSetContains`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn unit_set_contains(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { ee_unit_sets_contains(a[1] as c_ulong as usize, l(a[0]) as u32) as i64 }
    }

    /// `ContinentOfUnit`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn continent_of_unit(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { ee_astar_cmq_unit_region_id(continents(), p as u64, AI_PATH_NON_SPACE) as i64 }
    }

    /// `ContinentOfTile`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn continent_of_tile(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { ee_astar_cmq_region_id(continents(), l(a[0]), l(a[1]), AI_PATH_NON_SPACE) as i64 }
    }

    /// `ViewportInverseApply`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn viewport_inverse_apply(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let inverse = (*rast::game_viewport()).camera_inverse;
                *at::<Ge3DPoint>(a[1]) = inverse.apply_point(*at::<Ge3DPoint>(a[0]));
                0
            }
        }
    }

    /// `Verify`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn verify(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                verify_at(a[0] != 0, a[1]);
                0
            }
        }
    }

    /// `EffUnit`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn eff_unit(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            super::super::fx_world::ee_gamecpp_fw_unit_effect(
                effects(),
                v(p),
                a[0] as usize as *mut c_void,
                a[1] as usize as *mut u32,
                b(a[2]),
                a[3] as c_long,
                a[4] as c_long,
            ) as i64
        }
    }

    /// `EffBetweenUnits`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn eff_between_units(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            super::super::fx_world::ee_gamecpp_fw_between_units(
                effects(),
                v(p),
                a[0] as usize as *mut c_void,
                a[1] as usize as *mut c_void,
                a[2] as usize as *mut u32,
            ) as i64
        }
    }

    /// `EffAt`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn eff_at(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            super::super::fx_world::ee_gamecpp_fw_unit_to_point(
                effects(),
                v(p),
                a[0] as usize as *const Ge3DPoint,
                a[1] as usize as *mut c_void,
                a[2] as usize as *mut u32,
                a[3] as c_long,
            ) as i64
        }
    }

    /// `EffPlaced`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn eff_placed(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            super::super::fx_world::ee_gamecpp_fw_placed(
                effects(),
                a[0] as usize as *const Ge3DPoint,
                a[1] as usize as *mut c_void,
                a[2] as usize as *mut u32,
            ) as i64
        }
    }

    /// `EffBetween`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn eff_between(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            super::super::fx_world::ee_gamecpp_fw_between(
                effects(),
                a[0] as usize as *const Ge3DPoint,
                a[1] as usize as *const Ge3DPoint,
                a[2] as usize as *mut c_void,
                a[3] as usize as *mut u32,
            ) as i64
        }
    }

    /// `EffDestroy`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn eff_destroy(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_gfx_manager_destroy(effects(), a[0] as u32);
                0
            }
        }
    }

    /// `EffGet`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn eff_get(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { ee_gfx_manager_find(effects(), a[0] as u32) as i64 }
    }

    /// `EffKindOf`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn eff_kind_of(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { effect_record(p).kind as c_long as i64 }
    }

    /// `EffFinishDamaged`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn eff_finish_damaged(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                effect_record(p).damaged.finished = true;
                0
            }
        }
    }

    /// `GfxEffectGet`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn gfx_effect_get(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { ee_gfx_geffect_get(l(a[0]) as c_ulong) as i64 }
    }

    /// `SoundObjectGet`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn sound_object_get(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { crate::preload_media::sound_get(l(a[0]) as c_ulong) as i64 }
    }

    /// `SoPlayNode`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn so_play_node(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_sound_manager_play_node(sound_manager(), sample_id(p), f[0], f[1], f[2], sound(p).mLooping) as i64
            }
        }
    }

    /// `SoPlay`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn so_play(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                wide(ee_sound_manager_play(sound_manager(), sample_id(p), f[0], f[1], f[2], sound(p).mLooping)) as i64
            }
        }
    }

    /// `SoPlayOnce`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn so_play_once(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                wide(ee_sound_manager_play(sound_manager(), sample_id(p), f[0], f[1], f[2], false)) as i64
            }
        }
    }

    /// `SoundUnloadSample`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn sound_unload_sample(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_sound_manager_unload(sound_manager(), sample_id(p));
                0
            }
        }
    }

    /// `SoundStop`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn sound_stop(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_sound_manager_stop_node(sound_manager(), v(p), b(a[0]));
                0
            }
        }
    }

    /// `SoSetParams`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn so_set_params(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_sound_manager_node_set_parameters(sound_manager(), v(p), f[0], f[1], f[2]);
                0
            }
        }
    }

    /// `NodeReference`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn node_reference(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_sound_node_reference(v(p));
                0
            }
        }
    }

    /// `NodeDereference`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn node_dereference(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_sound_node_dereference(v(p));
                0
            }
        }
    }

    /// `SoCalamityParams`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn so_calamity_params(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_units_uu_compute_sound(
                    f[0],
                    at::<[f32; 3]>(a[0]),
                    a[1] as usize as *mut f32,
                    a[2] as usize as *mut f32,
                    a[3] as usize as *mut f32,
                );
                0
            }
        }
    }

    /// `ModelPart0`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn model_part0(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { Gobj(p).model(0) as i64 }
    }

    /// `CxIsColor`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_is_color(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { (cx().mColor == GeColor { red: f[0], green: f[1], blue: f[2] }) as i64 }
    }

    /// `CxSetColor`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_set_color(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        let cx = || rec::cx(p);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                cx().mColor = GeColor { red: f[0], green: f[1], blue: f[2] };
                0
            }
        }
    }

    /// `FileOpenRead`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn file_open_read(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_fs_file_open(v(p), FILE_ACCESS_READ);
                0
            }
        }
    }

    /// `FileClose`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn file_close(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                ee_fs_file_close(v(p));
                0
            }
        }
    }

    /// `FileReadULong`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn file_read_u_long(p: P, a: &[i64], f: &[f32]) -> i64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { ee_fs_read_ulong(v(p), a[0] as usize as *mut c_ulong) as i64 }
    }

    /// `CxEffectHeight`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_effect_height_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            f64::from(ee_units_cu_more(
                EE_UNITS_CUM_DO_EFFECT_HEIGHT,
                v(p),
                b(a[0]) as i64,
                0,
                0,
                0.0,
                0.0,
                0.0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            ))
        }
    }

    /// `CxMaxVelocity`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn cx_max_velocity_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let group = rec::cx(p).mActiveGroup as *const ee_sim::units::group_obj::EeUnitsGroup;
                f64::from(if !group.is_null() && (*group).mFields.mMovesTogether {
                    (*group).mFields.mSpeed
                } else {
                    rec::stats(rec::un(p).mStats as P).mMaxVelocity
                })
            }
        }
    }

    /// `UcHeightAt`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn uc_height_at_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let t = *at::<Ge3DPoint>(a[1]);
                f64::from(ee_units_ucn_height_at(p as u64, a[0] as u64, t.x, t.y, t.z))
            }
        }
    }

    /// `TileHeight`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn tile_height_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { f64::from(map::tile_height(p)) }
    }

    /// `MeshZ`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn mesh_z_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { f64::from(rast::mesh_z(rast::world_mesh(), f[0], f[1])) }
    }

    /// `MeshGetZ`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn mesh_get_z_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            f64::from(
                (*ee_render::ge::tmobj::ee_ge_tm_point(rast::world_mesh(), l(a[0]) as c_ulong, l(a[1]) as c_ulong)).z,
            )
        }
    }

    /// `PhysGetRandom`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn phys_get_random_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { f64::from(ee_rtsphyscpp_random(physics())) }
    }

    /// `PhysRandomRange`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn phys_random_range_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { f64::from(ee_rtsphyscpp_random(physics()) * (f[1] - f[0]) + f[0]) }
    }

    /// `AeRadius`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn ae_radius_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { f64::from(ee_screens_ae_radius(p)) }
    }

    /// `SoVolume`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn so_volume_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { f64::from(sound(p).mVolume) }
    }

    /// `GeModelRadius`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn ge_model_radius_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { f64::from(model_radius(p, a[0] as c_ulong as usize)) }
    }

    /// `GfxEffectSize`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn gfx_effect_size_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { f64::from(GraphicEffect(p).fields().mSize) }
    }

    /// `UcInnerSphere`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn uc_inner_sphere_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { f64::from(rec::uc(p).mInnerCollisionSphere) }
    }

    /// `UnStatsAttack`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn un_stats_attack_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe { f64::from(rec::stats(rec::un(p).mStats as P).mAttack) }
    }

    /// `VariantQuakeFactor`.
    #[allow(unused_variables, unused_unsafe)]
    pub(crate) fn variant_quake_factor_f(p: P, a: &[i64], f: &[f32]) -> f64 {
        let (a, f) = pad(a, f);
        // SAFETY: the C++ case's call, over the live objects the caller passed
        unsafe {
            {
                let variant =
                    ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::GameVariants, l(a[0]) as usize)
                        as *const ee_data::tables::EeDataGameVariantFields;
                f64::from((*variant).mEarthquakeDamageFactor)
            }
        }
    }
}
