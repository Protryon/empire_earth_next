//! EEUGRust.cpp's hosts' statements that were one call of a unit, class or continent manager member whose inline
//! body is one call of a Rust entry point (the units' lane, round 17, fork B): the goals' host (`GoalOp`, asked
//! through [`goal_view`](super::goal_view::goal_view)) and the tree gathering's (`ee_units_gt_host`) answered here
//! with the entry point the member called, before the C++ host is asked; their cases left the switches. As the
//! members: a `long` truncated, a bool 0 or 1; the class kind casts (`EEUnitClassOfKind`) are the class itself.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};
use std::ptr::null_mut;

use crate::tech::calamity_class::EeCalamityClassFields;
use crate::units::{cu_fwd_view, goal_split, kinds, rec, rust_goal};
use crate::world::game_hooks;

use crate::units::goal_split::{
    EE_UNITS_GOAL_HOST_X_AIRPLANE_UNLOAD_TILES, EE_UNITS_GOAL_HOST_X_FIND_ACTION, EE_UNITS_GOAL_HOST_X_PATH_AREA_AT,
    EE_UNITS_GOAL_HOST_X_TRANSPORT_UNLOAD_TILES,
};
use crate::units::rust_goal::{
    EeUnitsGoalIo, EE_UNITS_GOAL_HOST_FACES_POINT, EE_UNITS_GOAL_HOST_FACES_TARGET, EE_UNITS_GOAL_HOST_FIND_STORAGE,
};
use crate::units::uai_fwd_view::class_of;
use crate::world::layout::layout;
use crate::world::unit_class_fields::EeUnitsUnitClassLinks;

/// `class->FindAction(key)`
///
/// # Safety
/// A live class.
pub(crate) unsafe fn find_action(class: u64, key: i64) -> u64 {
    // SAFETY: the caller's contract
    let script =
        unsafe { (*((class as usize + layout().class_links as usize) as *const EeUnitsUnitClassLinks)).mAIScript };
    crate::units::script::ee_units_script_find(script as u64, key as c_long as i32)
}

fn p(h: u64) -> *mut c_void {
    h as usize as *mut c_void
}

/// The unit's waypoint list (its member's first word, never null).
///
/// # Safety
/// A live complex unit.
unsafe fn waypoint_list(unit: u64) -> *const crate::units::waypoints::EeUnitsWaypoints {
    // SAFETY: the caller's contract
    (unsafe { crate::units::uc_view::word(unit, layout().complex_waypoints) }) as usize as *const _
}

/// `unit->mWaypoints.size()`
///
/// # Safety
/// A live complex unit.
unsafe fn waypoint_count(unit: u64) -> usize {
    // SAFETY: the caller's contract
    unsafe { crate::units::waypoints::ee_units_waypoints_len(waypoint_list(unit)) }
}

/// The answer of the goals' host's statement `op` when its member's body is Rust (None: the C++ host's).
///
/// # Safety
/// As the host's: `a` the goal's live complex unit, `b` its target, `io` the operation's values (`text` the four
/// tiles of the unload tiles' statements).
pub(crate) unsafe fn goal_fwd(op: i32, a: u64, b: u64, io: &mut EeUnitsGoalIo) -> Option<i64> {
    // SAFETY: the host's contract: each statement calls the member's Rust body on live objects, as its C++ did
    unsafe {
        Some(match op {
            // units round 20 (fork C): the unit's Dereference (its count, cu_fwd_view.rs) and the owner's patrol group
            // (player_body.rs)
            crate::units::rust_goal::EE_UNITS_GOAL_HOST_REFERENCE => {
                crate::units::cu_fwd_view::unit_reference(a);
                0
            }
            crate::units::rust_goal::EE_UNITS_GOAL_HOST_CALAMITY_PLACE => {
                crate::units::host_fwd::sys::gamecpp_calamity_class_place(
                    p(a),
                    p(b),
                    io.i[0] as c_ulong,
                    io.i[1] as c_ulong,
                );
                0
            }
            crate::units::goal_split::EE_UNITS_GOAL_HOST_X_CREATE_UNIT_CALAMITY => {
                i64::from(crate::units::host_fwd::sys::g_calamity_create(
                    2,
                    io.i[0] as c_ulong,
                    io.i[1] as c_ulong,
                    io.i[2] as c_ulong,
                    0,
                    0,
                    io.i[3] as c_ulong,
                ))
            }
            crate::units::goal_split::EE_UNITS_GOAL_HOST_X_CREATE_LOCATION_CALAMITY => {
                i64::from(crate::units::host_fwd::sys::g_calamity_create(
                    1,
                    io.i[0] as c_ulong,
                    io.i[1] as c_ulong,
                    0,
                    io.i[2] as c_long,
                    io.i[3] as c_long,
                    io.i[4] as c_ulong,
                ))
            }
            crate::units::goal_split::EE_UNITS_GOAL_HOST_X_CREATE_GLOBAL_CALAMITY => {
                i64::from(crate::units::host_fwd::sys::g_calamity_create(
                    0,
                    io.i[0] as c_ulong,
                    io.i[1] as c_ulong,
                    0,
                    0,
                    0,
                    io.i[3] as c_ulong,
                ))
            }
            crate::units::rust_goal::EE_UNITS_GOAL_HOST_RESET_SAVED_GROUP => {
                crate::units::player_stats::player_record((*rec::rts(a)).mPlayer as u64, 1, 6, 1);
                0
            }
            crate::units::rust_goal::EE_UNITS_GOAL_HOST_CAN_CAST_AT => i64::from(
                crate::units::host_fwd::sys::gamecpp_calamity_class_can_cast(
                    p(a),
                    p(b),
                    io.i[7] as usize as *const [f32; 3],
                    io.i[0] as c_ulong,
                    io.i[1] as c_ulong,
                    true,
                    null_mut(),
                ) == 0,
            ),
            crate::units::goal_more::EE_UNITS_GOAL_HOST_X_MINING_BEAM_EFFECT => {
                crate::units::host_fwd::create_unit_to_point_effect(
                    a,
                    [io.f[0], io.f[1], io.f[2]],
                    crate::units::host_fwd::graphic_effect(
                        crate::game_ids::EEGraphicEffectID::kGraphicEffectSpaceCitizenMiningBeam as u32,
                    ),
                    io.i[7] as u64,
                    0,
                );
                0
            }
            crate::units::goal_split::EE_UNITS_GOAL_HOST_X_SPACE_WALL => {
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
            crate::units::goal_split::EE_UNITS_GOAL_HOST_X_SCALED_COST => {
                let player = (*rec::rts(a)).mPlayer as u64;
                let cost =
                    crate::units::host_fwd::sys::gamecpp_tech_obj_cost(p(b), io.i[0] as c_ulong as c_long, 0x20, 1.0);
                if !(*crate::units::player_objects::objects_of(player)).mComputerPlayer.is_null() {
                    crate::cp::ffi::ee_cp_scale_cost(crate::cp::fields::fields_of(player) as *const _, cost) as i64
                } else {
                    cost as i64
                }
            }
            crate::units::goal_split::EE_UNITS_GOAL_HOST_X_CP_ACTIVE_GROUP => {
                (*crate::units::player_objects::objects_of(a)).mActiveGroup as usize as i64
            }
            crate::units::goal_split::EE_UNITS_GOAL_HOST_X_WORK_TIME_FACTOR => {
                io.f[0] = crate::units::host_fwd::game_variant_fields().mWorkTimeFactor;
                0
            }
            crate::units::rust_goal::EE_UNITS_GOAL_HOST_HIGH_TECH_TOOLS => {
                let epoch = crate::units::host_fwd::player_epoch((*rec::rts(a)).mPlayer as u64);
                crate::units::host_fwd::epoch_high_tech_tools(epoch)
            }
            crate::units::goal_split::EE_UNITS_GOAL_HOST_X_POST_UNLOAD_CLASS => {
                crate::units::host_fwd::preload_post(
                    0x409,
                    (*rec::rts(a)).mPlayer as u64,
                    (*rec::class(a)).mUnitType as c_long,
                );
                0
            }
            crate::units::goal_split::EE_UNITS_GOAL_HOST_X_SOUND_GET => {
                crate::units::host_fwd::sys::snd_get(io.i[0] as c_long as c_ulong) as usize as i64
            }
            crate::units::goal_split::EE_UNITS_GOAL_HOST_X_SOUND_PLAY => {
                crate::units::host_fwd::sys::snd_play(p(a), io.f[0], io.f[1], io.f[2]);
                0
            }
            crate::units::goal_split::EE_UNITS_GOAL_HOST_X_SOUND_PLAY_PLAIN => {
                crate::units::host_fwd::sys::snd_play(p(a), 1.0, 0.0, 1.0);
                0
            }
            crate::units::goal_split::EE_UNITS_GOAL_HOST_X_PLAY_SAMPLE => {
                crate::units::host_fwd::sys::snd_play_sample(p(a), 0.0, 0.0, 1.0, true, false);
                0
            }
            crate::units::goal_split::EE_UNITS_GOAL_HOST_X_TELL_GROUP => {
                let unit = (a as usize + crate::world::heads::COMPLEX_UNIT_FIELDS)
                    as *const crate::world::unit_fields::EeUnitsComplexUnitFields;
                let at = [io.f[0], io.f[1], io.f[2]];
                crate::units::group_host::ee_units_group_tell((*unit).mActiveGroup.cast(), a as usize as *mut _, &at);
                0
            }
            crate::units::rust_goal::EE_UNITS_GOAL_HOST_DEREFERENCE => {
                crate::units::cu_fwd_view::unit_dereference(a);
                0
            }
            crate::units::rust_goal::EE_UNITS_GOAL_HOST_PLAYER_GROUP => {
                crate::units::player_body::game::ee_units_player_body(
                    crate::units::cu_fwd_view::owner(a) as usize as *mut std::ffi::c_void,
                    crate::units::player_body::EE_UNITS_PLAYER_DO_PATROL_GROUP,
                    b as std::os::raw::c_ulong as u64,
                    0,
                    0,
                    0.0,
                )
            }
            EE_UNITS_GOAL_HOST_FACES_TARGET => {
                i64::from(crate::units::ucn_noted::ee_units_ucn_faces_target(class_of(a), a, b, false))
            }
            EE_UNITS_GOAL_HOST_FACES_POINT => {
                i64::from(crate::units::ucn_noted::ee_units_ucn_faces_point(class_of(a), a, io.f[0], io.f[1], false))
            }
            // `gContinentManager.GetPathAreaAt(unit)`
            EE_UNITS_GOAL_HOST_X_PATH_AREA_AT => {
                let r = crate::astar::world_view::cm_ptr();
                if r.is_null() {
                    return None;
                }
                crate::astar::cm_inline::ee_astar_cmq_unit_area_at(r, 3, a) as i64
            }
            // `FindUnloadTiles(unit, &tiles[0], &tiles[1], &tiles[2], &tiles[3])` (the tiles at `text`)
            EE_UNITS_GOAL_HOST_X_TRANSPORT_UNLOAD_TILES | EE_UNITS_GOAL_HOST_X_AIRPLANE_UNLOAD_TILES => {
                let t = io.text as *mut [c_long; 2];
                crate::units::ucn_noted::ee_units_ucn_unload_tiles(class_of(a), a, t, t.add(1), t.add(2), t.add(3));
                0
            }
            EE_UNITS_GOAL_HOST_FIND_STORAGE => {
                crate::units::ucn_noted::ee_units_ucn_find_storage(class_of(a), a, io.i[0] != 0) as i64
            }
            EE_UNITS_GOAL_HOST_X_FIND_ACTION => find_action(class_of(a), io.i[0]) as i64,
            // units round 21 (fork B): GoalOp's one-call statements and record reads
            goal_split::EE_UNITS_GOAL_HOST_X_FIND_COMPLEX => {
                game_hooks::world_unit_of_kind(a as c_ulong as u32, kinds::EE_OBJECT_KIND_COMPLEX_UNIT) as i64
            }
            goal_split::EE_UNITS_GOAL_HOST_X_FIND_PLAIN => game_hooks::world_unit(a as c_ulong as u32) as i64,
            goal_split::EE_UNITS_GOAL_HOST_X_CALAMITY_TARGET_KIND => {
                let class_enum = (*(a as usize as *const EeCalamityClassFields)).mClassEnum as i32;
                crate::tech::calamity_class::ee_calamity_class_target_kind(class_enum) as c_long as i64
            }
            goal_split::EE_UNITS_GOAL_HOST_X_CALAMITY_COST => {
                (*(a as usize as *const EeCalamityClassFields)).mCost as i64
            }
            goal_split::EE_UNITS_GOAL_HOST_X_CALAMITY_RANGE => {
                (*(a as usize as *const EeCalamityClassFields)).mRange as i64
            }
            goal_split::EE_UNITS_GOAL_HOST_X_IN_CONTACT_RANGE => {
                i64::from(crate::combat::cg_query::ee_units_cgq_in_contact_range(a, b, io.f[0]))
            }
            goal_split::EE_UNITS_GOAL_HOST_X_CAN_MOVE_ON_TERRAIN => {
                let stats = if a != 0 { (*rec::unit(a)).mStats as usize as *const _ } else { std::ptr::null() };
                let class = (*rec::unit(a)).mUnitClass as usize as *const _;
                let ok =
                    crate::units::cls_answers::ee_units_cls_can_move_on_terrain(class, stats, io.i[0] as c_long as i32);
                i64::from(ok != 0)
            }
            goal_split::EE_UNITS_GOAL_HOST_X_FIND_NEARBY_TARGET => {
                let w = crate::units::uu_body::EE_UNITS_UB_DO_FIND_NEARBY_TARGET;
                crate::units::uu_body::game::ee_units_ub_body(w, a, 0, 0, 0, 0)
            }
            goal_split::EE_UNITS_GOAL_HOST_X_IS_TRANSPORT => i64::from(crate::units::uc_is::ee_units_uc_is(
                class_of(a),
                crate::units::uc_is::EE_UNITS_UC_IS_TRANSPORT,
            )),
            goal_split::EE_UNITS_GOAL_HOST_X_TRANSPORT_CAN_UNLOAD_AT => {
                let (x, y) = (io.i[0] as c_long as i32, io.i[1] as c_long as i32);
                i64::from(crate::units::ucn_noted::ee_units_ucn_can_unload_at(class_of(a), a, x, y))
            }
            goal_split::EE_UNITS_GOAL_HOST_X_TILE_FREE => {
                let w = crate::units::uc_rest::EE_UNITS_UC_DO_R_TILE_FREE;
                let (x, y) = (io.i[0] as c_long as c_ulong as i64, io.i[1] as c_long as c_ulong as i64);
                let r = crate::units::uc_rest::game::ee_units_uc_rest(w, null_mut(), p(a), 0, x, y, null_mut());
                i64::from(r != 0)
            }
            // `FindUnloadNear(unit, unit->GetCargo(0), &tiles[0], &tiles[1], &tiles[2])` (the tiles at `text`)
            goal_split::EE_UNITS_GOAL_HOST_X_CAN_UNLOAD_NEAR => {
                let t = io.text as *const [c_long; 2];
                let cargo = *(*rec::complex(a)).mCargo.mData as usize as u64;
                let ok =
                    crate::units::ucn_noted::ee_units_ucn_can_unload_near(class_of(a), a, cargo, t, t.add(1), t.add(2));
                i64::from(ok)
            }
            rust_goal::EE_UNITS_GOAL_HOST_UNLOAD_AT => {
                let row = crate::units::cls_dispatch::EE_UNITS_BODY_UNLOAD_AT;
                let (x, y) = (io.i[0] as c_long as i64, io.i[1] as c_long as i64);
                crate::units::uck_dispatch::game::ee_units_uck_dispatch(row, p(class_of(a)), p(a), 0, x, y, null_mut());
                0
            }
            goal_split::EE_UNITS_GOAL_HOST_X_NO_WAYPOINTS => i64::from(waypoint_count(a) == 0),
            goal_split::EE_UNITS_GOAL_HOST_X_TRANSPORT_CAN_LOAD => {
                i64::from(crate::units::ucn_noted::ee_units_ucn_can_load(class_of(a), a, b))
            }
            goal_split::EE_UNITS_GOAL_HOST_X_GROUP_NUM_UNITS => {
                crate::units::group_host::ee_units_group_len(a as usize as *mut _) as i64
            }
            goal_split::EE_UNITS_GOAL_HOST_X_GROUP_CLEAR => {
                crate::units::group_host::ee_units_group_do(a as usize as *mut _, 2, null_mut());
                0
            }
            goal_split::EE_UNITS_GOAL_HOST_X_CITIZEN_FIND_STORAGE => {
                crate::units::ucn_noted::ee_units_ucn_find_storage(class_of(a), a, io.i[0] != 0) as i64
            }
            rust_goal::EE_UNITS_GOAL_HOST_NEXT_TREE => {
                crate::units::uu_gather_tree::game::ee_units_gather_next_tree(a, b) as i64
            }
            goal_split::EE_UNITS_GOAL_HOST_X_SET_ATTACK_GOAL => {
                let goal = crate::units::uai_fwd_view::new_attack(a, b, io.i[0] != 0);
                crate::units::goals::ee_units_unit_set_goal(a, goal as u64, true, 0);
                0
            }
            // `mWaypoints.back().mLocation` into `f[0..3]`
            rust_goal::EE_UNITS_GOAL_HOST_LAST_WAYPOINT => {
                let list = waypoint_list(a);
                let n = crate::units::waypoints::ee_units_waypoints_len(list);
                let w = &*crate::units::waypoints::ee_units_waypoints_at(list, n - 1);
                io.f[..3].copy_from_slice(&w.location);
                0
            }
            goal_split::EE_UNITS_GOAL_HOST_X_CHECK_BUTTONS => {
                let w = crate::units::player_rest::EE_UNITS_PLAYER_REST_MEDIA_CHECK;
                crate::units::player_rest::game::ee_units_player_rest(p(a), w, io.i[0] as c_long as u64, 1, 0);
                0
            }
            goal_split::EE_UNITS_GOAL_HOST_X_LOAD_CLASS_MEDIA => {
                let w = crate::units::player_rest::EE_UNITS_PLAYER_REST_MEDIA_CHECK;
                let kind = (*rec::class(b)).mUnitType as u64;
                crate::units::player_rest::game::ee_units_player_rest(p(cu_fwd_view::owner(a)), w, kind, 0, 0);
                0
            }
            goal_split::EE_UNITS_GOAL_HOST_X_LOAD_MEDIA => {
                let w = crate::units::unit_calls::EE_UNITS_VC_LOAD_MEDIA;
                crate::units::unit_calls::game::ee_units_unit_call(w, p(a), 0, 0, 0, 0);
                0
            }
            rust_goal::EE_UNITS_GOAL_HOST_NEAREST_SITE => {
                let w = crate::units::player_body::EE_UNITS_PLAYER_DO_NEAREST_SITE;
                crate::units::player_body::game::ee_units_player_body(p(cu_fwd_view::owner(a)), w, a, 0, 0, 0.0)
            }
            rust_goal::EE_UNITS_GOAL_HOST_CAN_PRODUCE => {
                let tech = (*rec::class(b)).mTechnology;
                let owner = p(cu_fwd_view::owner(a));
                let ok =
                    crate::units::player_kind::ee_units_player_can_produce(owner, tech, 0x20, 1, true, 3, null_mut());
                i64::from(ok)
            }
            // units round 21 (fork G): `EEPlayerRefs(a->mPlayer)`'s CAN_AFFORD_REPAIR of target b for unit a
            rust_goal::EE_UNITS_GOAL_HOST_CAN_AFFORD_REPAIR => {
                let Some(refs) = crate::units::player::refs_of(cu_fwd_view::owner(a)) else { return Some(0) };
                let k = crate::units::player_econ::EE_UNITS_ECON_CAN_AFFORD_REPAIR;
                let i = io.i[0] as c_ulong as i64;
                let r = crate::units::player_econ::game::ee_units_player_econ(
                    &refs,
                    k,
                    p(b),
                    a as i64,
                    i,
                    0,
                    0,
                    0,
                    0.0,
                    null_mut(),
                );
                i64::from(r != 0)
            }
            rust_goal::EE_UNITS_GOAL_HOST_PAY => {
                crate::units::player_kind::ee_units_player_pay(p(a), p(b), 0x20, io.f[0]);
                0
            }
            goal_split::EE_UNITS_GOAL_HOST_X_ADD_RESOURCE => {
                let (i, n) = (io.i[0] as c_ulong as c_long, io.i[1] as c_long);
                crate::units::player_kind::ee_units_player_add_resource(p(cu_fwd_view::owner(a)), i, n);
                0
            }
            // `ee_units_eu_take_hit(a, b, UMFloatToLong(b->mStats->mAttack), 0, 1)`
            rust_goal::EE_UNITS_GOAL_HOST_TAKE_HIT => {
                let damage = ee_base::math::um::lrintf((*rec::stats(b)).mAttack) as c_long as i64;
                crate::units::eu_hit::game::ee_units_eu_take_hit(p(a), p(b), damage, 0, 1);
                0
            }
            rust_goal::EE_UNITS_GOAL_HOST_IN_WORK_REACH => {
                i64::from(crate::combat::cg_query::ee_units_cgq_in_work_reach(a, b))
            }
            crate::combat::goal_objects::EE_COMBAT_G_CAN_REACH_TILE => {
                let w = crate::units::cu_world::EE_UNITS_CU_DO_CAN_REACH_TILE;
                let (x, y) = (io.i[0] as c_long as i64, io.i[1] as c_long as i64);
                i64::from(crate::units::cu_body::game::ee_units_cu_body(w, p(a), x, y, 0) != 0)
            }
            crate::combat::goal_dispatch::EE_COMBAT_G_STEP => {
                crate::combat::cg_goal::game::ee_units_cg_step(io.i[0] as i32, a, io.i[2] as u64, io.i[1] as u64);
                0
            }
            goal_split::EE_UNITS_GOAL_HOST_X_NOTICE_FOREIGN_UNIT => {
                crate::units::uai_fwd_view::notice_foreign(cu_fwd_view::owner(a), b);
                0
            }
            // `EEReplaceUnit(a, a->mPlayer->mPlayerID, class b)`
            goal_split::EE_UNITS_GOAL_HOST_X_REPLACE_UNIT => {
                let id = (*crate::world::player_fields::rts_of(cu_fwd_view::owner(a))).mPlayerID as i64;
                crate::units::uu_body::game::ee_units_ub_body(
                    crate::units::uu_body::EE_UNITS_UB_DO_REPLACE_UNIT,
                    a,
                    b,
                    id,
                    0,
                    0,
                );
                0
            }
            goal_split::EE_UNITS_GOAL_HOST_X_IS_HUMAN => cu_fwd_view::human(cu_fwd_view::owner(a)),
            goal_split::EE_UNITS_GOAL_HOST_X_AREA_RANDOM_POINT => {
                let at = crate::cp::town_game::ee_cp_area_random_point(p(a));
                io.i[0] = at.mX as c_long as i64;
                io.i[1] = at.mY as c_long as i64;
                0
            }
            // `gSpaceUnloadSoundID` (0x4c8fa8, the teleporter's unload sound: never written)
            goal_split::EE_UNITS_GOAL_HOST_X_SPACE_UNLOAD_SOUND => 498,
            goal_split::EE_UNITS_GOAL_HOST_X_SOUND_PARAMETERS => {
                let f = io.f.as_mut_ptr();
                crate::units::uck_dispatch::game::ee_units_uck_sound(p(class_of(a)), p(a), p(b), f, f.add(1), f.add(2));
                0
            }
            // container `b`'s transport class's `FindBoardingLocation(a, b, f[0..3], &f[3..6])`
            crate::units::goal_more::EE_UNITS_GOAL_HOST_X_BOARDING_FIND => {
                let at = [io.f[0], io.f[1], io.f[2]];
                crate::units::ucn_noted::ee_units_ucn_boarding_location(
                    class_of(b),
                    a,
                    b,
                    at.as_ptr(),
                    io.f.as_mut_ptr().add(3),
                );
                0
            }
            crate::combat::goal_heal::EE_COMBAT_G_CAN_HEAL => {
                i64::from(crate::units::uu_fill::game::ee_units_lf_can_heal(a, io.i[0] as u64) != 0)
            }
            // units round 21 (fork E): the shared lists (EEUnitAI.cpp's sGoalUnits, sGoalComplexes, sGoalTiles until
            // then) and the members handed them
            gm::EE_UNITS_GOAL_HOST_X_UNITS_CLEAR => {
                GOAL_UNITS.with_borrow_mut(Vec::clear);
                0
            }
            gm::EE_UNITS_GOAL_HOST_X_UNITS_PUSH => {
                GOAL_UNITS.with_borrow_mut(|u| u.push(b));
                0
            }
            gm::EE_UNITS_GOAL_HOST_X_COMPLEXES_CLEAR => {
                GOAL_COMPLEXES.with_borrow_mut(Vec::clear);
                0
            }
            gm::EE_UNITS_GOAL_HOST_X_COMPLEXES_PUSH => {
                GOAL_COMPLEXES.with_borrow_mut(|u| u.push(b));
                0
            }
            gm::EE_UNITS_GOAL_HOST_X_NEXT_RESOURCE => {
                let w = crate::units::uc_rest::EE_UNITS_UC_DO_R_FIND_NEXT_RESOURCE;
                let units = GOAL_UNITS.with_borrow(Vec::clone);
                let (class, i0) = (p(class_of(a)), io.i[0] as c_long as i64);
                with_units_vector(&units, |v| {
                    crate::units::uc_rest::game::ee_units_uc_rest(w, class, p(a), b, i0, v as i64, null_mut())
                })
            }
            gm::EE_UNITS_GOAL_HOST_X_RESOURCE_OF_KIND => {
                let units = GOAL_UNITS.with_borrow(Vec::clone);
                let category = (*rec::class(a)).mCategory as u32;
                let (wanted, range, kind, farms) =
                    (io.i[3] as u64, io.i[0] as c_long as i32, io.i[1] as u32, io.i[2] != 0);
                with_units_vector(&units, |v| {
                    crate::units::ucn_noted::ee_units_ucn_resource_of_kind(
                        class_of(a),
                        category,
                        a,
                        b,
                        wanted,
                        range,
                        kind,
                        v,
                        farms,
                    )
                }) as i64
            }
            gm::EE_UNITS_GOAL_HOST_X_TILES_CLEAR => {
                GOAL_TILES.with_borrow_mut(Vec::clear);
                0
            }
            gm::EE_UNITS_GOAL_HOST_X_SURROUNDING_FILL => {
                GOAL_TILES.set(crate::units::uu_host::surrounding_tiles_of(class_of(a), a, 1));
                0
            }
            gm::EE_UNITS_GOAL_HOST_X_TILES_COUNT => GOAL_TILES.with_borrow(Vec::len) as i64,
            gm::EE_UNITS_GOAL_HOST_X_TILE_X => GOAL_TILES.with_borrow(|t| t[io.i[0] as usize][0]) as i64,
            gm::EE_UNITS_GOAL_HOST_X_TILE_Y => GOAL_TILES.with_borrow(|t| t[io.i[0] as usize][1]) as i64,
            goal_split::EE_UNITS_GOAL_HOST_X_FIND_RENDEZVOUS => {
                let units = GOAL_COMPLEXES.with_borrow(Vec::clone);
                let tiles = io.text as *mut [c_long; 2];
                let class = class_of(a);
                let class =
                    if kinds::class_kinds_of((*rec::class(a)).mCategory as u32) & kinds::EE_CLASS_KIND_TRANSPORT != 0 {
                        class
                    } else {
                        0
                    };
                with_units_vector(&units, |v| {
                    crate::units::ucn_noted::ee_units_ucn_rendezvous_tiles(class, v, a, tiles, tiles.add(1))
                });
                0
            }
            // `gWorld.mMap`'s `GetTile(i[0], i[1])`, `IsEdgeTile(i[0], i[1])`, `mL195614`, `mL195610`
            goal_split::EE_UNITS_GOAL_HOST_X_MAP_TILE => {
                let (x, y) = (io.i[0] as c_long as i64, io.i[1] as c_long as i64);
                world_map(|m| m.tile(x, y).map_or(0, |t| t.handle()) as i64)
            }
            goal_split::EE_UNITS_GOAL_HOST_X_EDGE_TILE => {
                let (x, y) = (io.i[0] as c_long, io.i[1] as c_long);
                map_rts().map_or(0, |m| {
                    let h = m.mL195610;
                    i64::from(x + y == m.mL195608 || y - x == h || x + y == m.mL19560C || x - y == h)
                })
            }
            goal_split::EE_UNITS_GOAL_HOST_X_MAP_L195614 => map_rts().map_or(0, |m| m.mL195614 as i64),
            goal_split::EE_UNITS_GOAL_HOST_X_MAP_L195610 => map_rts().map_or(0, |m| m.mL195610 as i64),
            rust_goal::EE_UNITS_GOAL_HOST_GATE_SIDE_PART => i64::from(crate::combat::cg_context::side_part(a)?),
            rust_goal::EE_UNITS_GOAL_HOST_GENERATE => {
                io.f[0] = crate::units::uc_view::physics_generate();
                0
            }
            // area `a`'s `GetHullBounds()`' sides (its record is its first base); `GetContinentAt(a)` as an area
            goal_split::EE_UNITS_GOAL_HOST_X_AREA_TOP => area_bounds(a).top as i64,
            goal_split::EE_UNITS_GOAL_HOST_X_AREA_BOTTOM => area_bounds(a).bottom as i64,
            goal_split::EE_UNITS_GOAL_HOST_X_AREA_LEFT => area_bounds(a).left as i64,
            goal_split::EE_UNITS_GOAL_HOST_X_AREA_RIGHT => area_bounds(a).right as i64,
            goal_split::EE_UNITS_GOAL_HOST_X_CONTINENT_AT => {
                crate::astar::cm_inline::ee_astar_cm_unit_continent_at(crate::units::host_fwd::cm(), a) as i64
            }
            goal_split::EE_UNITS_GOAL_HOST_X_TILE_VISIBLE => {
                i64::from(tile_visible_to(b, (*crate::units::rec::rts(a)).mPlayer as usize as u64))
            }
            goal_split::EE_UNITS_GOAL_HOST_X_SPACE_MAP => crate::units::host_fwd::is_space_map(),
            // player a's event at unit b's tile, text i[0]
            goal_split::EE_UNITS_GOAL_HOST_X_ADD_EVENT => {
                let r = &*crate::units::rec::rts(b);
                crate::units::host_fwd::add_event(
                    a,
                    r.mTileX,
                    r.mTileY,
                    crate::units::host_fwd::NO_SOURCE,
                    2,
                    io.i[0] as std::os::raw::c_long,
                )
            }
            // the calamity manager's class of the enum i[0]
            goal_split::EE_UNITS_GOAL_HOST_X_CALAMITY_CLASS_OF => {
                crate::units::host_fwd::sys::g_calamity_class(io.i[0] as std::os::raw::c_ulong) as usize as i64
            }
            goal_split::EE_UNITS_GOAL_HOST_X_MAP_WIDTH => crate::units::host_fwd::map_size(0),
            goal_split::EE_UNITS_GOAL_HOST_X_MAP_HEIGHT => crate::units::host_fwd::map_size(1),
            goal_split::EE_UNITS_GOAL_HOST_X_FIND_LOADED_GHOST => {
                crate::units::host_fwd::find_loaded_ghost(a as c_ulong) as i64
            }
            goal_split::EE_UNITS_GOAL_HOST_X_FIND_LOADED_GHOST_UNIT => {
                crate::units::host_fwd::sys::gamecpp_find_loaded_ghost_unit(a as c_ulong) as usize as i64
            }
            _ => return None,
        })
    }
}

use crate::units::goal_more as gm;

/// An area's hull bounds (`EEAIArea::GetHullBounds`: its record `EeAStarAreaRecord` is the area's first base)
///
/// # Safety
/// `area` a live `EEAIArea`.
unsafe fn area_bounds(area: u64) -> crate::astar::area_geom::EeHullRect {
    // SAFETY: the caller's contract
    unsafe { (*(area as usize as *const crate::astar::area::EeAStarAreaRecord)).hull_bounds }
}

/// `tile->IsVisibleTo(player)` (EEARust.cpp's body): the player's visibility count of the tile above 0, or the player
/// sees everything.
pub(crate) fn tile_visible_to(tile: u64, player: u64) -> bool {
    // SAFETY: the simulation thread's read of a live tile and player
    let t = unsafe { crate::world::WorldRead::begin() };
    // SAFETY: as above
    let (tile, player) = unsafe { (crate::world::TileView::of(&t, tile), crate::world::PlayerView::of(&t, player)) };
    let (Some(tile), Some(player)) = (tile, player) else { return false };
    let id = player.id();
    let word = tile.visibility_word((id >> 1) as usize).unwrap_or(0);
    (word >> ((id & 1) << 4)) & 0xff > 0 || player.sees_all()
}

/// `gWorld.mMap`'s engine record, copied (None: no map)
fn map_rts() -> Option<crate::world::map_fields::EeUnitsRtsMapFields> {
    // SAFETY: the simulation thread's read of the live world
    let t = unsafe { crate::world::WorldRead::begin() };
    // SAFETY: the live map's record (plain members)
    crate::world::WorldView::global(&t).and_then(|w| w.map()).map(|m| unsafe { *m.rts().ptr() })
}

/// `f` on `gWorld.mMap` (the world's live map: a goal body runs with the world held)
pub(crate) fn world_map(f: impl FnOnce(crate::world::MapView<'_>) -> i64) -> i64 {
    // SAFETY: the simulation thread's read of the live world
    let t = unsafe { crate::world::WorldRead::begin() };
    crate::world::WorldView::global(&t).and_then(|w| w.map()).map_or(0, f)
}
use crate::units::uu_host::with_units_vector;

thread_local! {
    /// The goals' shared lists (EEUnitAI.cpp's statics until units round 21): the units, the complex units, the tiles.
    static GOAL_UNITS: std::cell::RefCell<Vec<u64>> = const { std::cell::RefCell::new(Vec::new()) };
    static GOAL_COMPLEXES: std::cell::RefCell<Vec<u64>> = const { std::cell::RefCell::new(Vec::new()) };
    static GOAL_TILES: std::cell::RefCell<Vec<crate::units::uu_tiles::Tile>> = const { std::cell::RefCell::new(Vec::new()) };
}

thread_local! {
    /// The tree gathering's locals (EEUnitAI.cpp's statics until units round 21): the free spot asked, the units in
    /// the radius, the tile line and its target.
    static GT_SPOT: std::cell::Cell<[f32; 3]> = const { std::cell::Cell::new([0.0; 3]) };
    static GT_UNITS: std::cell::RefCell<Vec<u64>> = const { std::cell::RefCell::new(Vec::new()) };
    static GT_TILES: std::cell::RefCell<Vec<[c_long; 2]>> = const { std::cell::RefCell::new(Vec::new()) };
    static GT_TARGET: std::cell::Cell<[c_long; 2]> = const { std::cell::Cell::new([0; 2]) };
}

/// The answer of the tree gathering's host's statement `op` when its member's body is Rust (None: the C++ host's).
///
/// # Safety
/// As the host's: `a` a live unit, `b` a resource.
pub(crate) unsafe fn gt_fwd(op: i32, a: u64, b: u64, c: i64, d: i64, f: &[f32; 4]) -> Option<i64> {
    use crate::units::uu_gather_tree::*;
    // SAFETY: the host's contract
    unsafe {
        Some(match op {
            // units round 21 (fork B): the free spot, the units in the radius and the tile line (EEUnitAI.cpp's
            // sGtSpot, sGtUnits, sGtTiles and sGtTarget)
            EE_UNITS_GT_FREE_SPOT => {
                let mut spot = GT_SPOT.get();
                let r = crate::units::uu_ffi::ee_units_uu_spot(1, a, b, &mut spot);
                GT_SPOT.set(spot);
                i64::from(r)
            }
            EE_UNITS_GT_UNITS_IN_RADIUS => {
                let units = crate::units::uu_ffi::units_in_radius(f[0], f[1], f[2]);
                let n = units.len() as i32 as i64;
                GT_UNITS.set(units);
                n
            }
            EE_UNITS_GT_LIST_UNIT => GT_UNITS.with_borrow(|u| u[c as usize]) as i64,
            EE_UNITS_GT_LINE_CLEAR => {
                GT_TILES.with_borrow_mut(Vec::clear);
                0
            }
            EE_UNITS_GT_LINE_TARGET => {
                GT_TARGET.set([c as c_long, d as c_long]);
                0
            }
            EE_UNITS_GT_LINE_TILES => {
                let tiles = ee_base::math::u2d::line_tiles([c as c_long, d as c_long], GT_TARGET.get(), 1.0);
                let n = tiles.len() as i64;
                GT_TILES.set(tiles);
                n
            }
            EE_UNITS_GT_LINE_TILE => {
                let [x, y] = GT_TILES.with_borrow(|t| t[c as usize]);
                ((u64::from(y as u32) << 32) | u64::from(x as u32)) as i64
            }
            EE_UNITS_GT_CAN_GATHER => {
                let w = crate::units::eu_body::game::ee_units_eu_can_gather;
                i64::from(w(p(a), p(b), c as c_long as i64, d as c_long as i64, 0, 0) != 0)
            }
            EE_UNITS_GT_IS_DROP_SITE => {
                let w = crate::units::uc_is::EE_UNITS_UC_IS_DROP_SITE;
                i64::from(crate::units::uc_is::ee_units_uc_is(class_of(a), w))
            }
            EE_UNITS_GT_HAS_GATHER_POINT => {
                i64::from(crate::units::ucn_noted::ee_units_ucn_has_gather_point(class_of(a), a, b))
            }
            _ => return None,
        })
    }
}
