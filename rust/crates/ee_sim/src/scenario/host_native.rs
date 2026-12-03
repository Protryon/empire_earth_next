//! The scenario manager's world-channel statements answered in Rust (scenario/RTS round 5, fork E): the cases of
//! EEScenarioManager.cpp's `ee_scenariocpp_world_*` hosts that only read or wrote a Rust record (a unit's, a
//! complex unit's, a player's, a computer player's, the manager's, the host context's) or only called a Rust export
//! (`ee_units_*`, `ee_cp_pl_*`, `ee_scenario_en_*`). entry.rs's `world` asks [`world`] after the world views; None
//! hands the operation on to the C++ host. Each answer is the C++ statement's, with its `int64_t` conversions.

// the records keep the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, clippy::unnecessary_cast)]

use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};

use crate::scenario::ai_store::{EE_SCENARIO_WK_AI_FIELDS, EE_SCENARIO_WK_AI_NEXT_ATTACK_NOW};
use crate::scenario::ca_compose::{EE_SCENARIO_WK_CAPTURE, EE_SCENARIO_WK_SIGHT_OFF, EE_SCENARIO_WK_SIGHT_ON};
use crate::scenario::effect::*;
use crate::scenario::effect_text::*;
use crate::scenario::entry::{
    ee_scenario_en_cap_unit_change, ee_scenario_en_effect_create_units, ee_scenario_en_object_pick_unit_type,
    ee_scenario_en_round, manager_lists, EeScenarioHostContext, EE_SCENARIO_MN_ADD_PENDING,
    EE_SCENARIO_MN_END_CINEMATIC, EE_SCENARIO_MN_SET_TIMED_HAS_RUN, EE_SCENARIO_MN_START_CINEMATIC,
};
use crate::scenario::fields::EeScenarioEffectFields;
use crate::scenario::lists::EE_SCENARIO_LIST_OBJECTS;
use crate::scenario::manager::EeScenarioManagerFields;
use crate::scenario::object_reads::{EE_SCENARIO_WZ_PREVIOUS_X, EE_SCENARIO_WZ_PREVIOUS_Y};
use crate::scenario::run_state::EeScenarioRunState;
use crate::scenario::task::*;
use crate::scenario::unit_change::*;
use crate::scenario::world_compose::*;
use crate::scenario::world_route::{ee_scenario_f32_bits as bits, EE_SCENARIO_WORLD_RUN_OBJECT};
use crate::units::ag_host as ag;
use crate::units::group_host as go;
use crate::units::player_kind::{kind_of, EeUnitsPlayerKindTag};
use crate::world::layout::layout;
use crate::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsUnitFields};
use crate::world::view::{UnitView, WorldRead, WorldView};

// the exports the statements called
mod sys {
    pub use crate::ai::next_game::trace::ee_ai_out_of_synch_checksum;
    pub use crate::cp::player_game::{ee_cp_pl_set_active, ee_cp_pl_set_next_attack_time};
    pub use crate::units::cu_body::game::ee_units_cu_body;
    pub use crate::units::player_body::game::ee_units_player_body;
    pub use crate::units::player_kind::{ee_units_player_detach_unit, ee_units_player_unit_taken};
    pub use crate::units::player_rest::game::ee_units_player_rest;
    pub use crate::units::u12a_small::game::ee_units_cu_tiny;
    pub use crate::units::uck_dispatch::game::ee_units_uck_dispatch;
    pub use crate::units::uck_kinds::game::ee_units_uck_call;
    pub use crate::units::unit_calls::game::ee_units_unit_call;
}

fn p(h: u64) -> *mut c_void {
    h as usize as *mut c_void
}

/// The answer to world operation `op` (arguments `a`, context `ctx`), or None for the C++ host's. `unit` is
/// `gWorld.GetUnit(id)`'s handle; `manager` is `gWorld.mScenarioManager`.
///
/// # Safety
/// As world_views.rs `answer`: inside a call from C++ on the simulation thread, `ctx` the live context the operation
/// names (an `EESMEffectRun*` for the effect run's), the handles in `a` live objects of the operation's kinds.
pub unsafe fn world(
    ctx: *mut c_void,
    op: u32,
    a: &[i64],
    unit: &dyn Fn(i64) -> u64,
    manager: &dyn Fn() -> *mut c_void,
) -> Option<i64> {
    use crate::units::cls_dispatch::EE_UNITS_BODY_FLIES_OVER;
    use crate::units::cu_body::{EE_UNITS_CU_DO_SET_BUILT, EE_UNITS_CU_DO_START_ACTION};
    use crate::units::cu_cargo::{EE_UNITS_CU_DO_ADD_GARRISON, EE_UNITS_CU_DO_ORDER_REPAIR};
    use crate::units::cu_life::EE_UNITS_CU_DO_CLEAR_GOALS;
    use crate::units::cu_misc::{
        EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, EE_UNITS_CU_DO_SET_DISABLED, EE_UNITS_CU_DO_TAKE_OFF_MAP,
    };
    use crate::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED;
    use crate::units::unit_calls::{EE_UNITS_VC_KILL, EE_UNITS_VC_SIGHT_OFF_HERE, EE_UNITS_VC_SIGHT_ON_HERE};
    // SAFETY: the caller's contract
    let t = unsafe { WorldRead::begin() };
    // SAFETY (each view): a live unit of the operation (the caller's contract)
    let view = |h: u64| unsafe { UnitView::of(&t, h) };
    // `->mComplexUnit` / `GetComplexUnit()`, `GetPlayer()`, `GetUnitClass()` of the unit `h`
    let complex_of = |h: u64| view(h).map_or(0, |u| u.complex_unit_handle());
    let player_of = |h: u64| view(h).and_then(|u| u.player()).map_or(0, |p| p.handle());
    let class_of = |h: u64| view(h).and_then(|u| u.class()).map_or(0, |k| k.handle());
    // SAFETY (the records): the live unit's, as the C++ statement's member access
    let unit_rec = |h: u64| unsafe {
        &mut *(view(h).map(|u| u.fields().ptr()).unwrap_or(std::ptr::null()) as *mut EeUnitsUnitFields)
    };
    let complex_rec = |h: u64| unsafe {
        &mut *(view(h).map(|u| u.complex().ptr()).unwrap_or(std::ptr::null()) as *mut EeUnitsComplexUnitFields)
    };
    let w = WorldView::global(&t);
    // `gWorld.GetPlayer((unsigned long)i)`
    let player_at = |i: i64| w.and_then(|w| w.player(i as c_ulong as usize)).map_or(0, |p| p.handle());
    // SAFETY (the three): the operation's context (a host context, an effect run's for the run's operations)
    let context = || unsafe { &mut *(ctx as *mut EeScenarioHostContext) };
    let run_state =
        || unsafe { &mut *((ctx as usize + std::mem::size_of::<EeScenarioHostContext>()) as *mut EeScenarioRunState) };
    let effect = || unsafe { &*(context().effect as *const EeScenarioEffectFields) };
    // `static_cast<EEComputerPlayer*>(player)`'s record
    let cp = |player: u64| unsafe { &mut *crate::cp::fields::fields_of(player) };
    // `gWorld.mScenarioManager->GetScenarioObject((unsigned long)i)` (NULL past the end)
    let object_at = |i: i64| {
        manager_lists(manager()).list(EE_SCENARIO_LIST_OBJECTS).get(i as c_ulong as usize).map_or(0, |&o| o as u64)
    };
    // a tile's or a tile unit node's member at the world layout's offset
    let member = |object: usize, offset: u64| (object + offset as usize) as *const usize;
    // SAFETY (the calls): the C++ statement's call on the same live objects
    unsafe {
        if op == EE_SCENARIO_WORLD_CU_SET {
            // EEChangeUnit's writes of the context's unit (field a0, value a1)
            let u = context().unit as u64;
            let c = complex_of(u);
            match a[0] {
                // `SetResourceAmount(value)` (it writes only a changed value: the same)
                EE_SCENARIO_CU_RESOURCE_AMOUNT => unit_rec(u).mResourceAmount = a[1] as c_long,
                EE_SCENARIO_CU_RESOURCE_TYPE => unit_rec(u).mResourceType = a[1] as c_ulong,
                EE_SCENARIO_CU_GARRISON => {
                    let population = complex_rec(c).mGarrisonPopulation as i64;
                    sys::ee_units_cu_body(EE_UNITS_CU_DO_ADD_GARRISON, p(c), a[1] as c_long as i64, population, 0);
                }
                EE_SCENARIO_CU_BUILT => {
                    sys::ee_units_cu_body(EE_UNITS_CU_DO_SET_BUILT, p(c), (a[1] != 0) as i64, 1, 1);
                }
                f if (EE_SCENARIO_CU_VARIABLE..EE_SCENARIO_CU_VARIABLE + 3).contains(&f) => {
                    *complex_rec(c).mUnitVariables.mData.add((f - EE_SCENARIO_CU_VARIABLE) as usize) = a[1] as c_long;
                }
                _ => return None,
            }
            return Some(0);
        }
        Some(match op {
            // a class attribute's and Set AI Variable's (ca_compose.rs, ai_store.rs; on handles)
            EE_SCENARIO_WK_CAPTURE => {
                // TEST ONLY: SMCU
                ee_scenario_en_cap_unit_change(
                    1,
                    a[0] as usize as *const c_long,
                    std::ptr::null(),
                    p(a[1] as u64),
                    p(a[2] as u64),
                    a[3] as u32,
                );
                0
            }
            EE_SCENARIO_WK_SIGHT_OFF => {
                sys::ee_units_unit_call(EE_UNITS_VC_SIGHT_OFF_HERE, p(complex_of(a[0] as u64)), 0, 0, 0, 0);
                0
            }
            EE_SCENARIO_WK_SIGHT_ON => {
                sys::ee_units_unit_call(EE_UNITS_VC_SIGHT_ON_HERE, p(a[0] as u64), 0, 0, 0, 0);
                0
            }
            EE_SCENARIO_WK_AI_FIELDS => {
                let player = player_at(a[0]);
                if player == 0 {
                    0
                } else {
                    crate::cp::fields::fields_of(player) as i64
                }
            }
            EE_SCENARIO_WK_AI_NEXT_ATTACK_NOW => {
                let time = w.map_or(0, |w| w.game_time());
                sys::ee_cp_pl_set_next_attack_time(player_at(a[0]), time as c_long as c_ulong);
                0
            }
            // the effect run's single statements (world_compose.rs; units by id, players by index)
            EE_SCENARIO_WX_DETACH => {
                let u = unit(a[0]);
                sys::ee_units_player_detach_unit(p(player_of(u)), p(complex_of(u)));
                0
            }
            EE_SCENARIO_WX_ORDER_REPAIR => {
                let c = complex_of(unit(a[0]));
                sys::ee_units_cu_body(EE_UNITS_CU_DO_ORDER_REPAIR, p(c), unit(a[1]) as i64, 0, 0);
                0
            }
            EE_SCENARIO_WX_START_ACTION => {
                let c = complex_of(unit(a[0]));
                sys::ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, p(c), a[1] as c_long as i64, 0, 0);
                0
            }
            EE_SCENARIO_WX_ACTION_CHANGED => {
                let c = complex_of(unit(a[0]));
                sys::ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, p(class_of(c)), p(c), 0, 0, 0, 0.0);
                0
            }
            EE_SCENARIO_WX_TAKE_OFF_MAP => {
                sys::ee_units_cu_body(EE_UNITS_CU_DO_TAKE_OFF_MAP, p(complex_of(unit(a[0]))), 0, 0, 0);
                0
            }
            x if (EE_SCENARIO_WX_AI_TOGGLE..EE_SCENARIO_WX_AI_TOGGLE + 8).contains(&x) => {
                let player = player_at(a[0]);
                let on = a[1] != 0;
                match x - EE_SCENARIO_WX_AI_TOGGLE {
                    0 => sys::ee_cp_pl_set_active(player, on),
                    1 => cp(player).mIsCheating = on,
                    2 => cp(player).mCanAttack = on,
                    3 => cp(player).mCanDefend = on,
                    4 => cp(player).mCanBuild = on,
                    5 => cp(player).mCanExplore = on,
                    6 => cp(player).mIgnoreOthers = on,
                    _ => cp(player).mCanGather = on,
                }
                0
            }
            EE_SCENARIO_WX_AI_FAVORITE_AIR => {
                cp(player_at(a[0])).mFavoriteAirType = a[1] as c_ulong;
                0
            }
            EE_SCENARIO_WX_AI_FAVORITE_LAND => {
                cp(player_at(a[0])).mFavoriteLandType = a[1] as c_ulong;
                0
            }
            EE_SCENARIO_WX_AI_FAVORITE_SEA => {
                cp(player_at(a[0])).mFavoriteSeaType = a[1] as c_ulong;
                0
            }
            EE_SCENARIO_WX_U0DC_X => bits(complex_rec(complex_of(unit(a[0]))).mU0DC.x),
            EE_SCENARIO_WX_U0DC_Y => bits(complex_rec(complex_of(unit(a[0]))).mU0DC.y),
            EE_SCENARIO_WX_LAST_MAP_POSITION => {
                let m = &run_state().mTransformation.m;
                complex_rec(complex_of(unit(a[0]))).mLastMapPosition =
                    ee_base::math::types::Ge3DPoint { x: m[0][3], y: m[1][3], z: m[2][3] };
                0
            }
            EE_SCENARIO_WX_CLASS_FLIES_OVER => {
                let class = crate::world::view::ClassView::by_index(&t, a[0] as usize).map_or(0, |k| k.handle());
                let r = sys::ee_units_uck_dispatch(
                    EE_UNITS_BODY_FLIES_OVER,
                    p(class),
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    std::ptr::null_mut(),
                );
                (r != 0) as i64
            }
            // the object reads' (object_reads.rs): the context's unit's previous location
            EE_SCENARIO_WZ_PREVIOUS_X => complex_rec(complex_of(context().unit as u64)).mU0DC.x as c_long as i64,
            EE_SCENARIO_WZ_PREVIOUS_Y => complex_rec(complex_of(context().unit as u64)).mU0DC.y as c_long as i64,
            // the effect run's texts' Change Unit statements (effect_text.rs) on the context's unit
            EE_SCENARIO_WY_CU_START_ACTION => {
                let c = complex_of(context().unit as u64);
                sys::ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, p(c), a[0] as c_long as i64, 0, 0);
                0
            }
            EE_SCENARIO_WY_CU_ACTION_CHANGED => {
                let c = complex_of(context().unit as u64);
                sys::ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, p(class_of(c)), p(c), 0, 0, 0, 0.0);
                0
            }
            EE_SCENARIO_WY_CU_KILL => {
                sys::ee_units_unit_call(EE_UNITS_VC_KILL, context().unit, 0, 0, 0, 0);
                0
            }
            EE_SCENARIO_WY_CU_RESOURCE_ZERO => {
                // `SetResourceAmount(0)`
                unit_rec(context().unit as u64).mResourceAmount = 0;
                0
            }
            EE_SCENARIO_WY_CU_TAKEN => {
                let u = context().unit as u64;
                sys::ee_units_player_unit_taken(p(player_of(u)), p(u), false);
                0
            }
            // the run host's (effect.rs)
            EE_SCENARIO_WORLD_PLAYER_IS_HUMAN => (kind_of(player_at(a[0])) == EeUnitsPlayerKindTag::Human) as i64,
            EE_SCENARIO_WORLD_PLAYER_IS_COMPUTER => (kind_of(player_at(a[0])) == EeUnitsPlayerKindTag::Computer) as i64,
            EE_SCENARIO_WORLD_OBJECT_PICK => ee_scenario_en_object_pick_unit_type(p(object_at(a[0]))) as i64,
            EE_SCENARIO_WORLD_CREATE_UNITS => {
                ee_scenario_en_effect_create_units(context().effect);
                0
            }
            EE_SCENARIO_WORLD_CLEAR_GOALS => {
                let c = complex_of(unit(a[0]));
                sys::ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOALS, p(c), a[1] as c_ulong as c_long as i64, 0, 0);
                0
            }
            EE_SCENARIO_WORLD_CLEAR_QUEUE => {
                let c = complex_of(unit(a[0]));
                sys::ee_units_cu_body(EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, p(c), a[1] as c_ulong as i64, 0, 0);
                0
            }
            EE_SCENARIO_WORLD_SET_DISABLED => {
                let c = complex_of(unit(a[0]));
                sys::ee_units_cu_body(EE_UNITS_CU_DO_SET_DISABLED, p(c), (a[1] != 0) as i64, 0, 0);
                0
            }
            EE_SCENARIO_WORLD_COMPUTER_SET_ACTIVE => {
                let player = w.and_then(|w| w.player(a[0] as c_ulong as usize));
                sys::ee_cp_pl_set_active(player.map_or(0, |p| p.computer_player_handle()), a[1] != 0);
                0
            }
            EE_SCENARIO_WORLD_DIALOG_IDLE => {
                // `!mIsShowingDialog && mMessages.size() == 0` (the manager's records)
                let m = manager();
                let idle = !(*(m as *const EeScenarioManagerFields)).mIsShowingDialog
                    && crate::scenario::entry::messages_of(m).mCount == 0;
                idle as i64
            }
            // the upgrade's SetRange and SetMaxVelocity (a class attribute's; on handles)
            crate::scenario::ca_compose::EE_SCENARIO_WK_SET_RANGE => {
                crate::scenario::event_native::set_range(
                    a[0] as u64,
                    crate::scenario::world_route::ee_scenario_bits_f32(a[1]),
                );
                0
            }
            crate::scenario::ca_compose::EE_SCENARIO_WK_SET_VELOCITY => {
                crate::scenario::event_native::set_max_velocity(
                    a[0] as u64,
                    crate::scenario::world_route::ee_scenario_bits_f32(a[1]),
                );
                0
            }
            // EEPlayer::NoticeTargetPlayer: empty, never overridden
            EE_SCENARIO_WORLD_NOTICE_TARGET => 0,
            EE_SCENARIO_WORLD_ADD_PENDING => {
                ee_scenario_en_round(manager(), EE_SCENARIO_MN_ADD_PENDING, context().effect, 0, 0);
                0
            }
            EE_SCENARIO_WORLD_START_CINEMATIC => {
                ee_scenario_en_round(manager(), EE_SCENARIO_MN_START_CINEMATIC, std::ptr::null(), 0, 0);
                0
            }
            EE_SCENARIO_WORLD_END_CINEMATIC => {
                ee_scenario_en_round(manager(), EE_SCENARIO_MN_END_CINEMATIC, std::ptr::null(), 0, 0);
                0
            }
            EE_SCENARIO_WORLD_TIMED_NOT_RUN => {
                ee_scenario_en_round(manager(), EE_SCENARIO_MN_SET_TIMED_HAS_RUN, context().effect, 0, 0);
                0
            }
            EE_SCENARIO_WORLD_RUN_OBJECT => {
                let o = object_at(effect().mObject as i64);
                context().object = p(o);
                o as i64
            }
            // the run's group, found units and held unit (run_state.rs: the record's)
            EE_SCENARIO_WX_GROUP_CREATE => {
                run_state().mGroup = go::ee_units_group_new(2, p(player_at(a[0])), 0);
                run_state().mGroup as i64
            }
            EE_SCENARIO_WX_UNIT_GROUP_CREATE => {
                run_state().mGroup = go::ee_units_group_new(2, p(player_of(complex_of(unit(a[0])))), 0);
                run_state().mGroup as i64
            }
            EE_SCENARIO_WX_GROUP_PEND => {
                pend(player_at(a[0]), run_state().mGroup);
                0
            }
            EE_SCENARIO_WX_UNIT_GROUP_PEND => {
                pend(player_of(complex_of(unit(a[0]))), run_state().mGroup);
                0
            }
            EE_SCENARIO_WX_GROUP_FIND | EE_SCENARIO_WX_GROUP_FIND_NAVAL => {
                let (i, kind) = if op == EE_SCENARIO_WX_GROUP_FIND {
                    (0, crate::unit_ids::EEUnitKindFlag::kUnitKindCitizen as i64)
                } else {
                    (1, crate::unit_ids::EEUnitKindFlag::kUnitKindNavalCitizen as i64)
                };
                run_state().mFound[i] = go::ee_units_group_get(run_state().mGroup, 4, kind) as usize as *mut c_void;
                run_state().mFound[i] as i64
            }
            EE_SCENARIO_WX_FOUND => (!run_state().mFound[a[0] as usize].is_null()) as i64,
            EE_SCENARIO_WX_GROUP_SPREAD_AT_UNIT => {
                let (x, y) = view(unit(a[0])).map_or((0, 0), |u| u.tile_xy());
                ag::ee_units_ag_spread_around_tile(run_state().mGroup as u64, x as i32, y as i32, 0);
                0
            }
            EE_SCENARIO_WX_GROUP_SPREAD_AROUND => {
                let u = unit(a[0]);
                let (x, y) = view(u).map_or((0, 0), |u| u.tile_xy());
                ag::ee_units_ag_spread_around_unit(run_state().mGroup as u64, u, x as i32, y as i32);
                0
            }
            EE_SCENARIO_WORLD_GROUP_SPREAD => {
                ag::ee_units_ag_spread_around_tile(
                    run_state().mGroup as u64,
                    a[0] as c_long as i32,
                    a[1] as c_long as i32,
                    0,
                );
                0
            }
            EE_SCENARIO_WX_GROUP_CLEAR_GOAL => {
                go::ee_units_group_do(run_state().mGroup, 16, std::ptr::null_mut());
                0
            }
            EE_SCENARIO_WX_GROUP_FINISH => {
                go::ee_units_group_do(run_state().mGroup, 15, std::ptr::null_mut());
                0
            }
            EE_SCENARIO_WX_GROUP_ADD_COMPLEX => {
                go::ee_units_group_do(run_state().mGroup, 13, p(complex_of(unit(a[0]))));
                0
            }
            EE_SCENARIO_WORLD_GROUP_ADD => {
                go::ee_units_group_do(run_state().mGroup, 13, p(complex_of(unit(a[0]))));
                0
            }
            EE_SCENARIO_WX_GROUP_ACTION => {
                (*run_state().mGroup).mFields.mAction = a[0] as c_long;
                (*run_state().mGroup).mFields.mAction as i64
            }
            EE_SCENARIO_WX_GROUP_PLAN => {
                ag::ee_units_ag_plan(run_state().mGroup as u64);
                0
            }
            EE_SCENARIO_WORLD_GROUP_KEEP_MOBILE => {
                ag::ee_units_ag_keep_mobile(run_state().mGroup as u64);
                0
            }
            EE_SCENARIO_WX_GROUP_UNIT_IS_NOT => {
                (go::ee_units_group_unit(run_state().mGroup, a[0] as c_ulong as c_long) as u64 != unit(a[1])) as i64
            }
            EE_SCENARIO_WX_FIRST_TILE_X | EE_SCENARIO_WX_FIRST_TILE_Y => {
                let (x, y) =
                    view(go::ee_units_group_unit(run_state().mGroup, 0) as u64).map_or((0, 0), |u| u.tile_xy());
                if op == EE_SCENARIO_WX_FIRST_TILE_X {
                    x
                } else {
                    y
                }
            }
            EE_SCENARIO_WORLD_GROUP_COUNT => go::ee_units_group_len(run_state().mGroup) as i64,
            EE_SCENARIO_WORLD_GROUP_UNIT | EE_SCENARIO_WORLD_GROUP_FIRST => {
                let i = if op == EE_SCENARIO_WORLD_GROUP_UNIT { a[0] as c_ulong as c_long } else { 0 };
                // `SMEID(unit)`: its id as 32 bits, -1 for none
                view(go::ee_units_group_unit(run_state().mGroup, i) as u64).map_or(-1, |u| u.id() as i64)
            }
            EE_SCENARIO_WX_HOLD => {
                run_state().mHeld = p(unit(a[0]));
                run_state().mHeld as i64
            }
            EE_SCENARIO_WX_HELD_KILL => {
                sys::ee_units_unit_call(EE_UNITS_VC_KILL, run_state().mHeld, (a[0] != 0) as i64, 0, 0, 0);
                0
            }
            EE_SCENARIO_WX_HELD_ON_NODE => view(run_state().mHeld as u64).is_some_and(|u| u.has_tile_node()) as i64,
            // the calamity's class
            EE_SCENARIO_WX_CAL_HAS => !run_state().mCalamity.is_null() as i64,
            EE_SCENARIO_WX_CAL_KIND | EE_SCENARIO_WY_CAL_TARGET_KIND => {
                let class = run_state().mCalamity as *const crate::tech::calamity_class::EeCalamityClassFields;
                crate::tech::calamity_class::ee_calamity_class_target_kind((*class).mClassEnum as i32) as c_long as i64
            }
            // the calamity's tile walk: `gWorld.mMap->GetTile((long)x, (long)y)` (the task placement's point for
            // PLACE_TILE), its height, its unit nodes (the members at the world layout's offsets)
            EE_SCENARIO_WX_MAP_TILE | EE_SCENARIO_WX_PLACE_TILE => {
                let (x, y) = if op == EE_SCENARIO_WX_MAP_TILE {
                    (a[0] as c_long, a[1] as c_long)
                } else {
                    (run_state().mPlace.x as c_long, run_state().mPlace.y as c_long)
                };
                let tile = w
                    .and_then(|w| w.map())
                    .and_then(|m| m.tile(x as c_ulong as i64, y as c_ulong as i64))
                    .map_or(0, |k| k.handle());
                run_state().mMapTile = tile as usize as *mut _;
                tile as i64
            }
            EE_SCENARIO_WX_PLACE_TILE_HEIGHT => {
                bits(*(member(run_state().mMapTile as usize, layout().tile_height) as *const f32))
            }
            EE_SCENARIO_WX_NODE_FIRST | EE_SCENARIO_WX_NODE_NEXT => {
                let node = if op == EE_SCENARIO_WX_NODE_FIRST {
                    *member(run_state().mMapTile as usize, layout().tile_units)
                } else {
                    *member(run_state().mNode as usize, layout().unit_node_next)
                };
                run_state().mNode = node as *mut _;
                node as i64
            }
            EE_SCENARIO_WX_NODE_NO_UNIT => (*member(run_state().mNode as usize, layout().unit_node_unit) == 0) as i64,
            // `unit->GetPlayer()->KillUnit(unit, false)` (ee_game's RTSPlayer, through the game hooks)
            EE_SCENARIO_WX_HELD_PLAYER_KILL | EE_SCENARIO_WY_CU_KILL_UNIT => {
                let u = if op == EE_SCENARIO_WY_CU_KILL_UNIT { context().unit } else { run_state().mHeld } as u64;
                crate::world::game_hooks::player_kill_unit(player_of(u), u);
                0
            }
            // the airport's controller: the complex unit's player's `mAirTraffic[class's mAirTrafficType - 1]`
            EE_SCENARIO_WX_AIRPORT_REMOVE | EE_SCENARIO_WX_AIRPORT_ADD => {
                let u = unit(a[0]);
                let c = complex_of(u);
                let kind = (*crate::units::rec::class(u)).mAirTrafficType as usize;
                let atc = (*crate::world::player_fields::objects_of(player_of(c))).mAirTraffic[kind - 1];
                if op == EE_SCENARIO_WX_AIRPORT_REMOVE {
                    crate::units::atc::ee_units_atc_remove_airport(atc, p(c));
                } else {
                    crate::units::atc::ee_units_atc_add_airport(atc, p(c));
                }
                0
            }
            // the complex unit's off-map record in its player's lists (its reason set to 2)
            EE_SCENARIO_WX_OFF_MAP_INFO | EE_SCENARIO_WX_OFF_MAP_REASON => {
                let c = complex_of(unit(a[0]));
                let lists = (*crate::world::player_fields::objects_of(player_of(c))).mLists;
                let info = crate::units::player_lists::ee_units_off_map_info(lists, c);
                if op == EE_SCENARIO_WX_OFF_MAP_INFO {
                    info as i64
                } else {
                    (*info).mReason = 2;
                    2
                }
            }
            _ => return crate::world::game_hooks::scenario_world(op, a),
        })
    }
}

/// `ee_units_player_groups_push(player->mGroupLists, EE_UNITS_PLAYER_GROUPS_PENDING, group)`.
///
/// # Safety
/// `player` a live player, `group` a live group.
unsafe fn pend(player: u64, group: *mut crate::units::group_obj::EeUnitsGroup) {
    // SAFETY: the caller's contract (the player's objects record, at its head offset)
    let t = unsafe { WorldRead::begin() };
    let lists = unsafe { crate::world::view::PlayerView::of(&t, player) }
        .map_or(std::ptr::null_mut(), |p| crate::world_field!(p.objects(), mGroupLists));
    // SAFETY: as above
    unsafe {
        crate::units::group_obj::ee_units_player_groups_push(
            lists,
            crate::units::group_obj::EE_UNITS_PLAYER_GROUPS_PENDING,
            group,
        )
    };
}

/// The host read `op` (`EE_SCENARIO_READ_*`, EEScenarioManager.cpp's `ee_scenariocpp_host_read` and its object reads)
/// answered from a record or a Rust export, or None for the C++ host's.
///
/// # Safety
/// As [`world`]: `ctx` the live host context.
#[allow(clippy::too_many_arguments)]
pub unsafe fn read(
    ctx: *mut c_void,
    op: u32,
    a: i32,
    b: i32,
    c: i32,
    d: i32,
    unit: &dyn Fn(i64) -> u64,
    manager: &dyn Fn() -> *mut c_void,
) -> Option<i64> {
    use crate::scenario::entry::{
        ee_scenario_en_area_contains_tile, ee_scenario_en_object_evaluate, ee_scenario_en_unit_attribute,
    };
    use crate::scenario::host::*;
    use crate::scenario::lists::EE_SCENARIO_LIST_AREAS;
    use crate::scenario::objeval::*;
    use crate::scenario::placement::*;
    use crate::units::cu_world::EE_UNITS_CU_DO_CAN_REACH_TILE;
    use crate::units::u12a_small::EE_UNITS_CU_T_DO_IS_IN_REACH;
    // SAFETY: the caller's contract
    let t = unsafe { WorldRead::begin() };
    // `gWorld.GetUnit((unsigned long)(uint32_t)id)`, its `mComplexUnit`
    let by_id = |id: i32| unit(id as u32 as i64);
    // SAFETY: a live unit of the operation
    let complex_of = |h: u64| unsafe { UnitView::of(&t, h) }.map_or(0, |u| u.complex_unit_handle());
    // `gWorld.mScenarioManager->Get*((unsigned long)a)` (NULL past the end)
    let entry = |list: u32| manager_lists(manager()).list(list).get(a as c_ulong as usize).map_or(0, |&e| e as u64);
    // `Player(inA)`: NULL outside the array
    let human = || {
        let player = if a >= 0 { WorldView::global(&t).and_then(|w| w.player(a as usize)) } else { None };
        player.is_some_and(|p| !crate::world_field!(p.objects(), mHumanPlayer).is_null())
    };
    // SAFETY (the calls): the C++ statement's call on the same live objects
    unsafe {
        Some(match op {
            EE_SCENARIO_READ_CONTEXT_UNIT => (*(ctx as *const EeScenarioHostContext)).unit as i64,
            EE_SCENARIO_READ_WORLD => WorldView::global(&t).map_or(0, |w| w.handle() as i64),
            EE_SCENARIO_READ_PLAYER_HUMAN => human() as i64,
            EE_SCENARIO_READ_TIME => bits((*crate::scenario::entry::manager_fields()).mTime),
            EE_SCENARIO_READ_OBJECT_PICK => {
                ee_scenario_en_object_pick_unit_type(p(entry(EE_SCENARIO_LIST_OBJECTS))) as i64
            }
            EE_SCENARIO_READ_OBJ_EVALUATE => {
                ee_scenario_en_object_evaluate(p(entry(EE_SCENARIO_LIST_OBJECTS)), b != 0) as i64
            }
            EE_SCENARIO_READ_UNIT_ATTRIBUTE => ee_scenario_en_unit_attribute(b as c_ulong, c != 0, p(by_id(a))) as i64,
            EE_SCENARIO_READ_AREA_CONTAINS_TILE => {
                ee_scenario_en_area_contains_tile(p(entry(EE_SCENARIO_LIST_AREAS)), b as c_long, c as c_long) as i64
            }
            EE_SCENARIO_READ_BLOCK_TAKES => crate::units::uu_ffi::ee_units_uu_block_takes(0, a, b, c, d, d, 0) as i64,
            EE_SCENARIO_READ_UNIT_CAN_REACH_TILE => {
                let cu = complex_of(by_id(a));
                (cu != 0 && sys::ee_units_cu_body(EE_UNITS_CU_DO_CAN_REACH_TILE, p(cu), b as i64, c as i64, 0) != 0)
                    as i64
            }
            EE_SCENARIO_READ_UNIT_IN_REACH => {
                let cu = complex_of(by_id(a));
                (cu != 0
                    && sys::ee_units_cu_tiny(EE_UNITS_CU_T_DO_IS_IN_REACH, p(cu), p(by_id(b)), 0, 0, 0.0, 0.0, 0.0)
                        != 0) as i64
            }
            _ => return None,
        })
    }
}

/// The host write `op` (`EE_SCENARIO_WRITE_*`) made in Rust, or false for the C++ host's.
///
/// # Safety
/// As [`world`]: `ctx` the live host context.
pub unsafe fn write(ctx: *mut c_void, op: u32, player: c_long, b: i64, c: i64, d: i64) -> bool {
    use crate::scenario::player::EE_SCENARIO_WRITE_SET_ATTRIBUTE;
    if op != EE_SCENARIO_WRITE_SET_ATTRIBUTE {
        return false;
    }
    // SAFETY: the host context (its effect: the plan's)
    let effect = unsafe { (*(ctx as *const EeScenarioHostContext)).effect };
    crate::scenario::entry::ee_scenario_en_effect_set_player_attribute(
        effect,
        player,
        b as c_ulong,
        c as c_long,
        d as c_long,
    );
    true
}

/// The round operation `op` (`EE_SCENARIO_ROUND_*` on the manager `m`) made in Rust, or None for the C++ host's.
///
/// # Safety
/// `m` the live manager; the players named live.
pub unsafe fn round(m: *mut c_void, op: u32, a: i64, b: i64) -> Option<i64> {
    use crate::scenario::cinematic::*;
    use crate::scenario::entry::{ee_scenario_en_cap_update, EE_SCENARIO_MN_MOVE_CAMERA};
    use crate::scenario::manager_compose::{
        EE_SCENARIO_ROUND_CAPTURE_RECORD, EE_SCENARIO_ROUND_TIMED_FORGET, EE_SCENARIO_ROUND_TIMED_FREE,
    };
    use crate::scenario::round::EE_SCENARIO_ROUND_MOVE_CAMERA;
    use crate::units::player_body::EE_UNITS_PLAYER_DO_UNSELECT_ALL;
    use crate::units::player_rest::EE_UNITS_PLAYER_REST_DELAY_WONDER_TIMERS;
    // SAFETY: the caller's contract
    let t = unsafe { WorldRead::begin() };
    // `gWorld.GetPlayer((unsigned long)a)`
    let player = || WorldView::global(&t).and_then(|w| w.player(a as c_ulong as usize));
    let handle = || player().map_or(0, |p| p.handle());
    // `mSelectedGroup`, `mActiveGroup`
    let groups = || {
        player().map(|pl| {
            let o = pl.objects();
            (crate::world_field!(o, mSelectedGroup) as *mut c_void, crate::world_field!(o, mActiveGroup) as *mut c_void)
        })
    };
    // SAFETY (the calls): the C++ statement's call on the same live objects
    unsafe {
        Some(match op {
            // the timed effects (the manager's record: its first base)
            EE_SCENARIO_ROUND_TIMED_FREE => {
                crate::scenario::ffi::ee_scenario_timed_free((*(m as *const EeScenarioManagerFields)).mTimedEffects);
                0
            }
            EE_SCENARIO_ROUND_TIMED_FORGET => {
                (*(m as *mut EeScenarioManagerFields)).mTimedEffects = std::ptr::null_mut();
                0
            }
            EE_SCENARIO_ROUND_MOVE_CAMERA => {
                ee_scenario_en_round(m, EE_SCENARIO_MN_MOVE_CAMERA, std::ptr::null(), 0, 0);
                0
            }
            EE_SCENARIO_ROUND_CAPTURE_RECORD => {
                // TEST ONLY (SMUP)
                ee_scenario_en_cap_update(m, a != 0);
                0
            }
            EE_SCENARIO_ROUND_DELAY_WONDERS => {
                sys::ee_units_player_rest(
                    p(handle()),
                    EE_UNITS_PLAYER_REST_DELAY_WONDER_TIMERS,
                    0,
                    b as c_long as i64,
                    0,
                );
                0
            }
            EE_SCENARIO_ROUND_PLAYER_HUMAN => (kind_of(handle()) == EeUnitsPlayerKindTag::Human) as i64,
            EE_SCENARIO_ROUND_UNSELECT => {
                sys::ee_units_player_body(p(handle()), EE_UNITS_PLAYER_DO_UNSELECT_ALL, 0, 0, 0, 0.0);
                0
            }
            EE_SCENARIO_ROUND_COPY_SELECTION => {
                let (selected, active) = groups()?;
                go::ee_units_group_with(selected as *mut _, 2, active as *mut _);
                0
            }
            _ => return None,
        })
    }
}

/// The capture read `op` (`EE_SCENARIO_CAP_*` on `object`) answered from a record or a Rust export, or None for the
/// C++ host's. TEST ONLY.
///
/// # Safety
/// `object` the live object the read names.
pub unsafe fn capture(op: u32, object: u64) -> Option<i64> {
    use crate::scenario::entry::{en_value, messages_of, EE_SCENARIO_EN_MANAGER_TIMED};
    use crate::scenario::sm_capture::*;
    use crate::units::group_obj::{
        ee_units_player_groups_len, EE_UNITS_PLAYER_GROUPS_PENDING, EE_UNITS_PLAYER_GROUPS_RUNNING,
    };
    use crate::units::unit_calls::EE_UNITS_VC_GET_CHECKSUM;
    // SAFETY: the caller's contract
    let t = unsafe { WorldRead::begin() };
    // SAFETY: the read's live player
    let objects = || unsafe { crate::world::view::PlayerView::of(&t, object) }.map(|pl| pl.objects());
    let computer = || objects().map_or(0, |o| crate::world_field!(o, mComputerPlayer) as i64);
    let group_lists = || objects().map_or(std::ptr::null_mut(), |o| crate::world_field!(o, mGroupLists));
    // SAFETY (the calls): the C++ statement's call on the same live objects
    unsafe {
        Some(match op {
            EE_SCENARIO_CAP_MESSAGES => messages_of(p(object)).mCount as i64,
            EE_SCENARIO_CAP_TIMED => en_value(EE_SCENARIO_EN_MANAGER_TIMED, p(object)),
            EE_SCENARIO_CAP_PLAYER_COMPUTER => computer(),
            EE_SCENARIO_CAP_PLAYER_PENDING_GROUPS | EE_SCENARIO_CAP_PLAYER_RUNNING_GROUPS => {
                let list = if op == EE_SCENARIO_CAP_PLAYER_PENDING_GROUPS {
                    EE_UNITS_PLAYER_GROUPS_PENDING
                } else {
                    EE_UNITS_PLAYER_GROUPS_RUNNING
                };
                ee_units_player_groups_len(group_lists(), list) as i64
            }
            EE_SCENARIO_CAP_UNIT_CHECKSUM => {
                sys::ee_units_unit_call(EE_UNITS_VC_GET_CHECKSUM, p(object), 3, 0, 0, 0) as c_long as i64
            }
            EE_SCENARIO_CAP_CP_SUM => sys::ee_ai_out_of_synch_checksum() as i64,
            _ => return None,
        })
    }
}
