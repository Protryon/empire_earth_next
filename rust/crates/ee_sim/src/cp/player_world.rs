//! The computer player's, the placement's and the centres' one-statement host operations answered in Rust
//! (player/tech round 10: were `ee_cp_player_host`'s, `ee_cp_place_host`'s and `ee_cp_center_host`'s cases,
//! EEComputerPlayer.cpp, deleted): each the Rust body, record or world view the C++ member reached. The few whose
//! callee is C++ still (the civilization file, the player's own load and save, the tech tree's epoch walks and
//! obsolescence, the area effect manager and its effects' radius, recount and level (ee_game's), the civ powers, the space map and the explore cheat) are EEPlayer.cpp's
//! `ee_cp_player_host`. Absent from a test binary.

#![cfg(not(test))]
// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};
use std::ptr::null_mut;

use super::place_game::*;
use super::place_world::{
    EE_CP_CENTER_EFFECT_AT, EE_CP_CENTER_EFFECT_COUNT, EE_CP_CENTER_EFFECT_DIRTY, EE_CP_CENTER_UPGRADE,
};
use super::player_game::*;
use crate::units::rec;
use crate::world::{ClassView, PlayerView, UnitView, WorldRead, WorldView};

fn p(h: u64) -> *mut c_void {
    h as usize as *mut c_void
}

fn b(v: bool) -> i64 {
    i64::from(v)
}

/// The class `class`'s record.
fn class_fields(class: u64) -> *const crate::world::unit_class_fields::EeUnitsUnitClassFields {
    (class as usize + crate::world::layout::layout().unit_class_fields as usize) as *const _
}

/// `EEClassBody(class, row)` (ee/EEUnitKind.h): the class's body of the row by its category.
///
/// # Safety
/// `class` a live unit class.
unsafe fn class_body(class: u64, row: usize) -> u8 {
    // SAFETY: the caller's contract
    let category = unsafe { (*class_fields(class)).mCategory } as c_ulong;
    if category < 256 {
        crate::units::cls_dispatch::EE_UNIT_CLASS_BODIES[row][category as usize]
    } else {
        0
    }
}

/// `gUnitClassTable[class]->mTerrainTypes[terrain]`
fn class_terrain(class: usize, terrain: usize) -> bool {
    // SAFETY: a read of the world's live class table
    let t = unsafe { WorldRead::begin() };
    ClassView::by_index(&t, class).is_some_and(|c| {
        let terrains: [bool; 17] = crate::world_field!(c.fields(), mTerrainTypes);
        terrains[terrain]
    })
}

/// `EEPlayerRefs(player)` (the player's records and host).
fn refs(player: u64) -> crate::units::player::EeUnitsPlayerRefs {
    crate::units::player::refs_of(player).expect("a player was made")
}

/// The player's `GetPopulation`-style total (`ee_units_player_econ(TOTAL_POPULATION, a, b)`).
///
/// # Safety
/// `player` a live player.
pub(crate) unsafe fn total_population(player: u64, a: bool, b: bool) -> i64 {
    let r = refs(player);
    // SAFETY: the caller's contract
    let n = unsafe {
        crate::units::player_econ::game::ee_units_player_econ(
            &r,
            crate::units::player_econ::EE_UNITS_ECON_TOTAL_POPULATION,
            null_mut(),
            i64::from(a),
            i64::from(b),
            0,
            0,
            0,
            0.0,
            null_mut(),
        )
    };
    n as c_long as i64
}

/// `EEPlayer::` virtual `op` with `base` (the qualified call).
///
/// # Safety
/// `player` a live player; `object` the member's object.
unsafe fn base_virtual(player: u64, op: i32, object: u64, a: i64, b: i64) -> i64 {
    let r = refs(player);
    // SAFETY: the caller's contract
    unsafe { crate::units::player_econ::ee_units_player_virtual(&r, op, p(object), a, b, true) }
}

/// `EEComplexUnit::QueueGoal(goal, 0)`.
fn queue_goal(unit: u64, goal: u64) {
    crate::units::goals::ee_units_unit_queue_goal(unit, goal, 0);
}

/// `gContinentManager`'s record (the continent manager's queries take it).
fn cm() -> *const crate::astar::cm::EeAStarCmRecord {
    crate::astar::world_view::cm_ptr()
}

// ee_game's bodies the operations below call (resolved in the game's library: ee_game is above ee_sim)
/// cbindgen:ignore
mod game_calls {
    use std::ffi::c_void;
    use std::os::raw::c_long;
    extern "C" {
        #[link_name = "ee_gamecpp_wonder_enough"]
        pub(super) fn g_gamecpp_wonder_enough(team: usize) -> bool;
        #[link_name = "ee_gamecpp_tech_obj_obsolete"]
        pub(super) fn g_gamecpp_tech_obj_obsolete(node: *mut c_void) -> bool;
        #[link_name = "ee_gamecpp_tech_obj_get"]
        pub(super) fn g_gamecpp_tech_obj_get(tree: *mut c_void, id: c_long) -> *mut c_void;
        #[link_name = "ee_screens_civm_has_power"]
        pub(super) fn g_screens_civm_has_power(player: usize, id: c_long) -> bool;
        #[link_name = "ee_screens_ae_radius"]
        pub(super) fn g_screens_ae_radius(effect: usize) -> f32;
        #[link_name = "ee_screens_ae_recount"]
        pub(super) fn g_screens_ae_recount(effect: usize, value: f32);
        #[link_name = "ee_screens_ae_level"]
        pub(super) fn g_screens_ae_level(effect: usize) -> i64;
        #[link_name = "ee_gamecpp_tech_tree_player"]
        pub(super) fn g_gamecpp_tech_tree_player(tree: *mut c_void) -> *mut c_void;
        #[link_name = "ee_screens_aem_has_area_effect"]
        pub(super) fn g_screens_aem_has_area_effect(kind: c_long, x: c_long, y: c_long, player: c_long) -> bool;
        #[link_name = "ee_screens_aem_template_radius"]
        pub(super) fn g_screens_aem_template_radius(index: std::os::raw::c_ulong) -> f32;
    }
}

/// Player/tech round 10 (fork C): the operations whose EEPlayer.cpp statement called ee_game's body or wrote a tech
/// node's record (were `ee_cp_player_host`'s cases); None: not one of them.
///
/// # Safety
/// As [`cpp_op`].
unsafe fn game_op(me: u64, op: i32, b_: u64, io: &mut EeCpPlaceIo) -> Option<i64> {
    use game_calls::*;
    let v = io.v;
    let tree = || {
        // SAFETY: the player's live tree
        unsafe { (*crate::units::player_objects::objects_of(me)).mTechnologies as usize as *mut c_void }
    };
    // SAFETY (every arm): the caller's contract
    unsafe {
        Some(match op {
            EE_CP_PLAYER_TEAM_WONDERS => b(g_gamecpp_wonder_enough(v[0] as usize)),
            EE_CP_PLAYER_NODE_OBSOLETE => {
                b(g_gamecpp_tech_obj_obsolete(g_gamecpp_tech_obj_get(tree(), v[0] as c_long)))
            }
            EE_CP_PLACE_HAS_PATHFINDING => b(g_screens_civm_has_power(
                me as usize,
                crate::tech_consts::EECivPowerID::kCivPowerPathfinding as c_long,
            )),
            EE_CP_PLAYER_RESET_SOL => {
                let t = tree() as *mut crate::tech::nodes::EeTechTreeFields;
                (*crate::tech::tree_objects::tree_get(t, (*t).mCurrentEpoch)).mCurrentSOL = 0;
                0
            }
            super::place_world::EE_CP_CENTER_EFFECT_RADIUS => {
                io.f[0] = g_screens_ae_radius(b_ as usize);
                0
            }
            super::place_world::EE_CP_CENTER_EFFECT_RECOUNT => {
                g_screens_ae_recount(b_ as usize, 0.0);
                0
            }
            super::place_world::EE_CP_CENTER_EFFECT_LEVEL => g_screens_ae_level(b_ as usize) as c_long as i64,
            _ => return None,
        })
    }
}

/// The operation `op` in Rust (`None`: EEPlayer.cpp's `ee_cp_player_host`).
///
/// # Safety
/// `ctx` a call's context; `a`, `b` live objects as the operation takes them.
pub(crate) unsafe fn cpp_op(ctx: *const EeCpPlaceCtx, op: i32, a: u64, b_: u64, io: &mut EeCpPlaceIo) -> Option<i64> {
    // SAFETY: the caller's contract
    let me = unsafe { (*ctx).player };
    let v = io.v;
    let (v0, v1) = (v[0] as c_long, v[1] as c_long);
    // SAFETY (every arm): the caller's contract: each statement runs the member's Rust body on live objects, as its
    // C++ did
    unsafe {
        if let Some(r) = game_op(me, op, b_, io) {
            return Some(r);
        }
        Some(match op {
            // ---- the computer player's (EE_CP_PLAYER_*)
            EE_CP_PLAYER_BEHAVIOR_FLOAT => {
                let t = std::ptr::addr_of!(ee_data::tables::gCPBehaviors) as *const super::init::EeCpBehavior;
                io.f[0] = (*t.add(v0 as usize)).fv;
                0
            }
            EE_CP_PLAYER_BEHAVIORS => std::ptr::addr_of!(ee_data::tables::gCPBehaviors) as usize as i64,
            EE_CP_PLAYER_BASE_POP_LIMIT => {
                base_virtual(me, crate::units::player::EE_UNITS_PLAYER_POPULATION_LIMIT, 0, 0, 0)
            }
            EE_CP_PLAYER_BASE_POP_LIMIT_OF => {
                base_virtual(me, crate::units::player::EE_UNITS_PLAYER_POPULATION_LIMIT, 0, v0 as i64, 0)
            }
            EE_CP_PLAYER_BASE_CAN_AFFORD => {
                b(base_virtual(me, crate::units::player::EE_UNITS_PLAYER_CAN_AFFORD, a, v0 as i64, v1 as i64) != 0)
            }
            EE_CP_PLAYER_NUM_PLAYERS => {
                let t = WorldRead::begin();
                WorldView::global(&t).map_or(0, |w| w.num_players() as c_ulong as i64)
            }
            EE_CP_PLAYER_HUMAN => {
                let player = {
                    let t = WorldRead::begin();
                    WorldView::global(&t).and_then(|w| w.player(v[0] as usize)).map_or(0, |p| p.handle())
                };
                if player == 0 {
                    -1
                } else {
                    b(crate::units::player_kind::kind_of(player)
                        == crate::units::player_kind::EeUnitsPlayerKindTag::Human)
                }
            }
            EE_CP_PLAYER_POPULATION => {
                let player = {
                    let t = WorldRead::begin();
                    WorldView::global(&t).and_then(|w| w.player(v[0] as usize)).map_or(0, |p| p.handle())
                };
                total_population(player, true, true)
            }
            EE_CP_PLAYER_TOTAL_POPULATION => total_population(me, v[0] != 0, v[1] != 0),
            EE_CP_PLAYER_HANDLE => {
                let t = WorldRead::begin();
                WorldView::global(&t).and_then(|w| w.player(v[0] as c_ulong as usize)).map_or(0, |p| p.handle() as i64)
            }
            EE_CP_PLAYER_UNIT_CONTINENT_AT => crate::astar::cm_inline::ee_astar_cm_unit_continent_at(cm(), a) as i64,
            EE_CP_PLAYER_IS_EPOCH => b(v0 >= 0 && v0 < crate::tech::tech_ids::ee_tech_epoch_count() as c_long),
            EE_CP_PLAYER_EPOCH_COUNT => crate::tech::tech_ids::ee_tech_epoch_count() as c_long as i64,
            EE_CP_PLAYER_UNIT_IS_BUILDING => {
                let class = (*rec::unit(a)).mUnitClass as usize as u64;
                b(class_body(class, crate::units::cls_dispatch::EE_UNITS_BODY_IS_BUILDING) == 1)
            }
            EE_CP_PLAYER_CLASS_IS_BUILDING => {
                b(class_body(a, crate::units::cls_dispatch::EE_UNITS_BODY_IS_BUILDING) == 1)
            }
            EE_CP_PLAYER_SEEN_BY => b(crate::combat::cg_query::ee_units_cgq_is_seen_by(a, b_, true)),
            EE_CP_PLAYER_KILL => {
                crate::units::unit_calls::game::ee_units_unit_call(
                    crate::units::unit_calls::EE_UNITS_VC_KILL,
                    p(a),
                    1,
                    0,
                    0,
                    0,
                );
                0
            }
            EE_CP_PLAYER_IS_TRANSPORT => {
                let class = (*rec::unit(a)).mUnitClass as usize as u64;
                b(crate::units::uc_is::ee_units_uc_is(class, crate::units::uc_is::EE_UNITS_UC_IS_TRANSPORT))
            }
            EE_CP_PLAYER_CLASS_IS_TRANSPORT => {
                b(crate::units::uc_is::ee_units_uc_is(a, crate::units::uc_is::EE_UNITS_UC_IS_TRANSPORT))
            }
            EE_CP_PLAYER_CLASS_IS_DROP_SITE => {
                b(crate::units::uc_is::ee_units_uc_is(a, crate::units::uc_is::EE_UNITS_UC_IS_DROP_SITE))
            }
            EE_CP_PLAYER_CLASS_IS_PRIEST => {
                b(crate::units::uc_is::ee_units_uc_is(a, crate::units::uc_is::EE_UNITS_UC_IS_PRIEST))
            }
            EE_CP_PLAYER_CLASS_FLIES_OVER => b(crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                crate::units::cls_dispatch::EE_UNITS_BODY_FLIES_OVER,
                p(a),
                null_mut(),
                0,
                0,
                0,
                null_mut(),
            ) != 0),
            EE_CP_PLAYER_IS_ALLY => {
                // IsAlly(a): itself, or a player it is not the enemy of
                let t = WorldRead::begin();
                let id = PlayerView::of(&t, a).map_or(0, |o| o.id());
                b(a == me || PlayerView::of(&t, me).is_some_and(|m| m.enemy(id as usize) == 0))
            }
            EE_CP_PLAYER_CAN_MOVE_ON => {
                let stats = if (*rec::unit(a)).mStats.is_null() { std::ptr::null() } else { rec::stats(a) as *const _ };
                b(crate::units::cls_answers::ee_units_cls_can_move_on_terrain(rec::class(a), stats, v0 as i32) != 0)
            }
            EE_CP_PLAYER_ADD_STRANDED => {
                let lists = (*crate::units::player_objects::objects_of(me)).mLists;
                crate::units::player_lists::ee_units_lists_add(
                    lists,
                    crate::units::player_lists::EE_UNITS_LISTS_STRANDED,
                    a,
                );
                0
            }
            EE_CP_PLAYER_QUEUE_LOCATION => {
                // QueueGoal(NewLocation(f0, f1, f2, false, true, false, 0, false, false), 0)
                let goal = crate::units::goal_calls::ee_units_goal_new_location(
                    false, io.f[0], io.f[1], io.f[2], true, false, 0.0, false, 0,
                );
                queue_goal(a, goal as usize as u64);
                0
            }
            EE_CP_PLAYER_QUEUE_GOAL => {
                queue_goal(a, b_);
                0
            }
            EE_CP_PLAYER_EPOCH_SPAN => {
                let o = crate::world::view::world_options(false);
                (o.mEpochEnd - o.mEpochStart + 1) as i64
            }
            EE_CP_PLAYER_RANDOM_RANGE => super::herd_world::random_long(v0, v1) as i64,
            EE_CP_PLAYER_FILE_OPEN => b(ee_base::fs::cppfile::file_is_open(p(a))),
            EE_CP_PLAYER_AI_LEVEL => {
                // ee_data_rules_ai_level(the rules, the lobby's difficulty)
                let d = crate::world::view::world_options(true).mDifficulty as c_ulong;
                match crate::tech::civ::rules().game_options.difficulties.get(d as usize) {
                    Some(x) => x.ai_level as c_long as i64,
                    None => d as c_long as i64,
                }
            }
            EE_CP_PLAYER_GOAL_COUNT => crate::units::goals::queue_len(a, 0).unwrap_or(0) as i64,
            EE_CP_PLAYER_GOAL_STATE_KIND => {
                let t = WorldRead::begin();
                UnitView::of(&t, a).and_then(|u| u.goal()).map_or(-1, |(k, _)| i64::from(k))
            }
            EE_CP_PLAYER_REPAIRABLE => {
                let t = WorldRead::begin();
                UnitView::of(&t, a).map_or(0, |u| {
                    let hp = u.hit_points();
                    b(hp > 0 && u.stats().is_some_and(|s| hp < s.max_hit_points()) && u.is_built())
                })
            }
            EE_CP_PLAYER_CLEAR_GOALS => {
                crate::units::cu_body::game::ee_units_cu_body(
                    crate::units::cu_misc::EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE,
                    p(a),
                    0,
                    0,
                    0,
                );
                0
            }
            EE_CP_PLAYER_START_ACTION => {
                crate::units::cu_body::game::ee_units_cu_body(
                    crate::units::cu_body::EE_UNITS_CU_DO_START_ACTION,
                    p(a),
                    v0 as i64,
                    0,
                    0,
                );
                0
            }
            EE_CP_PLAYER_ACTION_CHANGED => {
                crate::units::uck_kinds::game::ee_units_uck_call(
                    crate::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED,
                    (*rec::unit(a)).mUnitClass as *mut c_void,
                    p(a),
                    0,
                    0,
                    0,
                    0.0,
                );
                0
            }
            EE_CP_PLAYER_GROUP_REMOVE => {
                let group = (*rec::complex(a)).mActiveGroup as usize as *mut crate::units::group_obj::EeUnitsGroup;
                crate::units::group_host::ee_units_group_do(group, 1, p(a));
                0
            }
            EE_CP_PLAYER_LOAD_UNITS => {
                let g = b_ as usize as *const crate::units::goal_obj::EeUnitsGoalBase;
                crate::units::goal_obj::ee_units_goal_call(
                    crate::units::rust_goal::EE_UNITS_GOAL_LOAD_UNIT_COUNT,
                    g,
                    0,
                    0,
                    null_mut(),
                ) as c_ulong as i64
            }
            EE_CP_PLAYER_HAS_LOAD_UNIT => {
                let g = b_ as usize as *const crate::units::goal_obj::EeUnitsGoalBase;
                b(crate::units::goal_obj::ee_units_goal_call(
                    crate::units::rust_goal::EE_UNITS_GOAL_LOAD_HAS_UNIT,
                    g,
                    a,
                    0,
                    null_mut(),
                ) != 0)
            }
            EE_CP_PLAYER_GOAL_CONDITION => {
                let g = b_ as usize as *const crate::units::goal_obj::EeUnitsGoalBase;
                b(crate::units::goal_obj::ee_units_goal_call(
                    crate::units::rust_goal::EE_UNITS_GOAL_EVALUATE,
                    g,
                    a,
                    v[0] as c_ulong as u64,
                    null_mut(),
                ) != 0)
            }
            EE_CP_PLAYER_LOAD_TILE_X | EE_CP_PLAYER_LOAD_TILE_Y => {
                let g = b_ as usize as *const crate::units::goal_obj::EeUnitsGoalBase;
                let i = i32::from(op == EE_CP_PLAYER_LOAD_TILE_Y);
                crate::units::goal_calls::ee_units_goal_field(crate::units::rust_goal::EE_UNITS_GOAL_LOAD_FIELDS, g, i)
                    as c_long as i64
            }
            EE_CP_PLAYER_UNLOAD_AT => {
                crate::units::cu_body::game::ee_units_cu_body(
                    crate::units::cu_cargo::EE_UNITS_CU_DO_UNLOAD_CARGO_AT_TILE,
                    p(a),
                    v0 as i64,
                    v1 as i64,
                    1,
                );
                0
            }
            EE_CP_PLAYER_NEW_UNLOAD => crate::units::goal_calls::ee_units_goal_new_call(
                8,
                true,
                crate::units::rust_goal::EE_UNITS_GOAL_NEW_UNLOAD,
                a,
                0,
                v0 as i64,
                v1 as i64,
                0,
            ) as usize as i64,
            EE_CP_PLAYER_CAN_UNLOAD => {
                let g = b_ as usize as *const crate::units::goal_obj::EeUnitsGoalBase;
                b(crate::units::goal_obj::ee_units_goal_call(
                    crate::units::rust_goal::EE_UNITS_GOAL_UNLOAD_CAN_UNLOAD,
                    g,
                    0,
                    0,
                    null_mut(),
                ) != 0)
            }
            EE_CP_PLAYER_SET_EMPTY => {
                b(crate::app::unit_sets::ee_unit_set_is_empty(crate::app::unit_sets::ee_unit_sets_get(v0 as usize)))
            }
            EE_CP_PLAYER_SET_HAS => b(crate::app::unit_sets::ee_unit_sets_contains(v0 as usize, v1 as u32)),

            // ---- the placement's (EE_CP_PLACE_*)
            EE_CP_PLACE_PASSABILITY => crate::units::player_body::game::ee_units_player_body(
                p(me),
                crate::units::player_body::EE_UNITS_PLAYER_DO_CITIZEN_PASSABILITY,
                0,
                0,
                0,
                0.0,
            ) as c_long as i64,
            EE_CP_PLACE_HAS_PLAYER0 => {
                let t = WorldRead::begin();
                b(WorldView::global(&t).is_some_and(|w| w.player(0).is_some()))
            }
            EE_CP_PLACE_WORLD_UNIT => crate::world::game_hooks::world_unit(v[0] as c_ulong as u32) as i64,
            EE_CP_PLACE_CLASS_COUNT => {
                let t = WorldRead::begin();
                ClassView::count(&t) as i64
            }
            EE_CP_PLACE_CLASS_EXISTS => {
                let t = WorldRead::begin();
                b(ClassView::by_index(&t, v0 as usize).is_some())
            }
            EE_CP_PLACE_CLASS_TILE_SIZE => {
                let t = WorldRead::begin();
                ClassView::by_index(&t, v0 as usize).map_or(0, |c| c.tile_size())
            }
            EE_CP_PLACE_CLASS_TERRAIN => b(class_terrain(v0 as usize, v1 as usize)),
            EE_CP_PLACE_CLASS_TECHNOLOGY => {
                let t = WorldRead::begin();
                ClassView::by_index(&t, v0 as usize).map_or(0, |c| c.technology())
            }
            EE_CP_PLACE_HAS_MAP => {
                let t = WorldRead::begin();
                b(WorldView::global(&t).is_some_and(|w| w.map().is_some()))
            }
            EE_CP_PLACE_IS_EDGE => {
                b(crate::units::uu::UuHost::is_edge_tile(&mut crate::units::uu_host::Game, v0 as i32, v1 as i32))
            }
            EE_CP_PLACE_LARGEST_CONTINENT => crate::astar::cm_queries::ee_astar_cmq_largest_continent(cm(), v0) as i64,
            EE_CP_PLACE_CONTINENT_FROM_ID | EE_CP_PLACE_CONTINENT_BY_ID => {
                crate::astar::world_view::cm().map_or(0, |r| {
                    r.tables().tables[crate::astar::cm::EeAStarCmTable::Continents as usize]
                        .get(v[0] as u16 as usize)
                        .copied()
                        .unwrap_or(0) as i64
                })
            }
            EE_CP_PLACE_CONTINENT_AT => crate::astar::cm_inline::ee_astar_cm_continent_at(cm(), v0, v1) as i64,
            EE_CP_PLACE_CONTINENT_ID => i64::from(crate::astar::cm_io::continent(a).id),
            EE_CP_PLACE_CONTINENT_FLAG => {
                let r = &*cm();
                b(*r.tile_flags.offset((v0 * r.flags_width + v1) as isize))
            }
            EE_CP_PLACE_ARE_CONNECTED => b(crate::astar::cm_queries::ee_astar_cmq_are_connected(a, b_, v0)),
            EE_CP_PLACE_TILE_CONTINENT => i64::from(crate::astar::cm_queries::ee_astar_cmq_region_id(cm(), v0, v1, 2)),
            EE_CP_PLACE_UNIT_CONTINENT => i64::from(crate::astar::cm_inline::ee_astar_cmq_unit_region_id(cm(), a, 2)),
            EE_CP_PLACE_CONTINENT_ID_AT => {
                i64::from(crate::astar::cm_inline::ee_astar_cm_continent_id_at(cm(), v0, v1))
            }
            EE_CP_PLACE_CHOKE_AT => b(crate::astar::cm_queries::ee_astar_cmq_area_at(cm(), 0, v0, v1) != 0),
            EE_CP_PLACE_HILL_AT => b(crate::astar::cm_queries::ee_astar_cmq_area_at(cm(), 2, v0, v1) != 0),
            EE_CP_PLACE_PATH_AREA_AT => crate::astar::cm_queries::ee_astar_cmq_area_at(cm(), 3, v0, v1) as i64,
            EE_CP_PLACE_UNIT_PATH_AREA => crate::astar::cm_inline::ee_astar_cmq_unit_area_at(cm(), 3, a) as i64,
            EE_CP_PLACE_FACING_QUARTER => {
                crate::units::ucn_noted::ee_units_ucn_facing(2, v0 as i32, v1 as i32) as c_long as i64
            }
            EE_CP_PLACE_SITE_THREAT => {
                b(crate::ai::next_game::ee_ai_next_site_threat(p(me), v0, v1, false, null_mut()) != 0)
            }
            EE_CP_PLACE_RANDOM => super::herd_world::random_long(0, v0) as i64,
            EE_CP_PLACE_SPACE_DOCK_OPEN => b(crate::units::uu_cloak::game::ee_units_ck_body(
                crate::units::uu_cloak::EE_UNITS_CK_DO_SPACE_DOCK_SITE_OPEN,
                me,
                0,
                v0 as i64,
                v1 as i64,
            ) != 0),

            // ---- the centres' (EE_CP_CENTER_*)
            EE_CP_CENTER_UNIT_REFERENCE => {
                crate::units::unit_calls::shims::reference(a as usize);
                0
            }
            EE_CP_CENTER_UNIT_DEREFERENCE => {
                crate::units::unit_calls::shims::dereference(a as usize);
                0
            }
            EE_CP_CENTER_WORLD_COMPLEX => crate::world::game_hooks::world_complex(v[0] as u32) as i64,
            EE_CP_CENTER_EFFECT_COUNT => (*rec::complex(a)).mAreaEffects.mCount as i64,
            EE_CP_CENTER_EFFECT_AT => *(*rec::complex(a)).mAreaEffects.mItems.add(v[0] as usize) as usize as i64,
            EE_CP_CENTER_EFFECT_DIRTY => {
                crate::tech::area_effect::ee_area_effect_mark_dirty(
                    (b_ as usize + std::mem::offset_of!(crate::world::heads::AreaEffectHead, fields))
                        as *mut crate::tech::area_effect::EeAreaEffectFields,
                );
                0
            }
            EE_CP_CENTER_UPGRADE => crate::units::player_upgrades::at(me, v0 as usize) as usize as i64,
            // player/tech round 11: were ee_cp_player_host's (EEPlayer.cpp)
            // `GetTechTreeNode() != NULL && GetTechTreeNode()->GetIsObsolete()`: the owner's node of the class's
            // technology
            EE_CP_PLAYER_UNIT_OBSOLETE => {
                let (owner, technology) = {
                    let t = WorldRead::begin();
                    let u = UnitView::of(&t, a)?;
                    (u.player()?.handle(), u.class()?.technology())
                };
                let tree = (*crate::units::player_objects::objects_of(owner)).mTechnologies as usize as *mut c_void;
                let node = game_calls::g_gamecpp_tech_obj_get(tree, technology as c_long);
                b(!node.is_null() && game_calls::g_gamecpp_tech_obj_obsolete(node))
            }
            // the epoch's kind-7 nodes researched (only those researched with the epoch), its kind-7 media
            EE_CP_PLAYER_EPOCH_RESEARCH | EE_CP_PLAYER_EPOCH_MEDIA => {
                use crate::tech::nodes::EeTechEpochOp;
                use crate::tech::tree_objects as to;
                let tree = (*crate::units::player_objects::objects_of(me)).mTechnologies as usize;
                let node = to::tree_get(tree as *mut _, v0) as usize;
                if op == EE_CP_PLAYER_EPOCH_MEDIA {
                    let player = game_calls::g_gamecpp_tech_tree_player(tree as *mut c_void) as usize;
                    to::walk_epoch(node, EeTechEpochOp::MediaOfKind, 7, v1 != 0, player);
                } else if node != 0 && to::is_epoch(node) {
                    to::walk_epoch(node, EeTechEpochOp::ResearchKind, 7, true, 0);
                }
                0
            }
            EE_CP_CENTER_HAS_AREA_EFFECT => {
                b(game_calls::g_screens_aem_has_area_effect(v0, v1, v[2] as c_long, v[3] as c_long))
            }
            EE_CP_CENTER_TEMPLATE_RADIUS => {
                io.f[0] = game_calls::g_screens_aem_template_radius(v0 as c_ulong);
                0
            }
            #[cfg(not(test))]
            EE_CP_PLAYER_SAVE_PRIMITIVE => {
                crate::units::player_save_members::file_primitive as *const () as usize as i64
            }
            _ => return None,
        })
    }
}
