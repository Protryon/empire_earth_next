//! Direct Rust host implementations for the in-process UI fixture and EE-SIM drivers (TEST ONLY).
//!
//! Answers operations that read Rust-owned records or call Rust FFI directly, reducing the C++ host
//! switches in `src/Empire Earth/Empire Earth/EETestFixture.cpp` to only the minimal C++ glue that
//! still touches C++-only objects or layouts.

use std::ffi::{c_long, c_ulong, c_void};
use std::ptr::null_mut;

use ee_base::math::types::{Ge2DPoint, Ge3DPoint};
use ee_sim::units::goal_obj::EeUnitsGoalBase;
use ee_won_gui::btnobj::{ee_won_btn_call, EeWonBtnCall};
use ee_won_gui::compmade::{
    ee_won_btn_made, ee_won_comp_made_is, ee_won_label_made_text, ee_won_list_made_list, EeWonMadeClass,
};
use ee_won_gui::compmem::{EeWonCompMembers, EE_WON_COMP_MEMBERS_AT};
use ee_won_gui::compobj::{ee_won_comp_call, ee_won_comp_game_host, EeWonCompCall};
use ee_won_gui::ctobj::{ee_won_ct_call, EeWonContainer, EeWonCtCall, EeWonCtField};
use ee_won_gui::gamewin::{ee_won_win_queue_input, ee_won_wm_default, parts as win_parts};
use ee_won_gui::guihost::EeWonWbText;
use ee_won_gui::guistrobj::{data_units, gstring_units};
use ee_won_gui::listobj::{ee_won_list_call, EeWonListCall};
use ee_won_gui::winobj::{EeWonWinCall, EeWonWinEvent};
use ee_won_gui::wmobj::{ee_won_wm_call, ee_won_wm_user_event, EeWonWm, EeWonWmCall, EeWonWmField};
use ee_won_gui::wrapobj::ee_won_wrapt_call;
use ee_won_lobby::gameprv::{
    ee_won_lobby_game_screen_type, ee_won_lobby_on_lan_screen, ee_won_lobby_on_login_screen, ee_won_lobby_root_window,
};
use ee_won_lobby::modelobj::{ee_won_model_call, ee_won_model_get, EeWonModel, EeWonModelCall, EeWonModelField};

use crate::fixture::ffi::ee_fixture_lobby_work;
use crate::fixture::host::{EeFixtureCall, EeFixtureOp};
use crate::gamecpp as gc;
use crate::sim_driver::sed_host::EeSimDriverSed;
use crate::sim_driver::sim_ops::EeSimDriverSim;

/// `kActionGetNextPatrolPoint` (unit_ids.h).
const K_ACTION_GET_NEXT_PATROL_POINT: i32 = 8020;
/// `kModifierShift` (lle_enums.h).
const K_MODIFIER_SHIFT: i64 = 1;
/// `WONAPI::WindowEventType` constants (WONEventTypes.h).
const INPUT_EVENT_MOUSE_MOVE: i32 = 2;
const INPUT_EVENT_MOUSE_DOWN: i32 = 3;
const INPUT_EVENT_MOUSE_UP: i32 = 6;
const INPUT_EVENT_KEY_CHAR: i32 = 10;
/// `offsetof(WONAPI::WindowManager, mWmObj)` = RefCount(16) + mRust(8) + mEventForward(8).
const WM_OBJ_AT: usize = 4 * core::mem::size_of::<usize>();
/// `offsetof(WONAPI::LobbyModelObject, mModel)` = 2 * sizeof(void*) (WONLobbyModelObj.h static_assert).
const MODEL_OBJ_AT: usize = 2 * core::mem::size_of::<usize>();

/// cbindgen:ignore
mod sys {
    use ee_base::math::types::Ge3DPoint;
    #[cfg(not(test))]
    use std::ffi::c_char;
    use std::ffi::{c_long, c_ulong, c_void};

    extern "C" {
        pub fn ee_units_cu_body(what: i32, unit: *mut c_void, a: i64, b: i64, c: i64) -> i64;
        pub fn ee_units_uc_rest_f(
            what: i32,
            class: *mut c_void,
            unit: *mut c_void,
            a: i64,
            f0: f32,
            f1: f32,
            f2: f32,
        ) -> f32;
        pub fn ee_units_script_find(script: usize, action: i32) -> usize;
        pub fn ee_units_group_len(group: *const c_void) -> c_ulong;
        pub fn ee_units_group_unit(group: *const c_void, index: c_ulong) -> *mut c_void;
        pub fn ee_units_location_goal_point(goal: u64) -> Ge3DPoint;
        pub fn ee_combat_ground_target_point(goal: u64) -> Ge3DPoint;
        pub fn ee_units_pm_step0(kind: i32, unit: *mut c_void);
        pub fn ee_units_group_command_sweep();
        pub fn ee_units_ghost_more(what: i32, ghost: *mut c_void, arg: *mut c_void, a: c_long, b: c_long) -> i64;
        pub fn ee_units_ghost_create(kind: i64, player: *mut c_void, rotation: f32, is_move: u8);
        pub fn ee_units_uck_dispatch(
            what: usize,
            class: *mut c_void,
            unit: *mut c_void,
            a: u64,
            b: i64,
            c: i64,
            f: *mut f32,
        ) -> i64;
        pub fn ee_screens_ga_paint_set_area(paint: *mut c_void, l: i32, t: i32, r: i32, b: i32) -> i32;
        #[cfg(not(test))]
        pub fn ee_screens_shell_name(s: *const c_void) -> *const c_char;
        #[cfg(not(test))]
        pub fn ee_screens_shell_op_at(ctl: *const c_void, op: u32, a: i64, b: i64, f: *mut f32) -> i64;
        #[cfg(not(test))]
        pub fn ee_screens_shell_of_control(ctl: *mut c_void) -> *mut c_void;
    }
}

/// Reads a `WONAPI::Component`'s `EeWonCompMembers` block in place.
///
/// # Safety
/// `h` must be a live `WONAPI::Component*`.
unsafe fn comp_members(h: u64) -> &'static EeWonCompMembers {
    unsafe { &*((h as usize + EE_WON_COMP_MEMBERS_AT) as *const EeWonCompMembers) }
}

/// Reads `mModel` from a `WONAPI::LobbyModelObject*`.
///
/// # Safety
/// `h` must be a live `WONAPI::LobbyModelObject*`.
unsafe fn model_ptr(h: u64) -> *const EeWonModel {
    unsafe { *((h as usize + MODEL_OBJ_AT) as *const *const EeWonModel) }
}

/// Reads `mWmObj.p` from a `WONAPI::WindowManager*`.
///
/// # Safety
/// `h` must be a live `WONAPI::WindowManager*`.
unsafe fn wm_ptr(h: u64) -> *const EeWonWm {
    unsafe { *((h as usize + WM_OBJ_AT) as *const *const EeWonWm) }
}

/// Calls `ee_won_model_get` on a `LobbyModelObject*`.
///
/// # Safety
/// `h` must be a live `WONAPI::LobbyModelObject*`.
unsafe fn model_get(h: u64, field: EeWonModelField) -> isize {
    unsafe { ee_won_model_get(model_ptr(h), field) }
}

/// Calls `ee_won_model_call` with zero args on a `LobbyModelObject*`.
///
/// # Safety
/// `h` must be a live `WONAPI::LobbyModelObject*`.
unsafe fn model_call(h: u64, call: EeWonModelCall) -> isize {
    let empty = ee_won_gui::guistrobj::ee_won_gstr_empty() as isize;
    unsafe { ee_won_model_call(model_ptr(h), call, 0, 0, 0, empty) }
}

/// Direct Rust answers for [`EeFixtureOp`] cases that previously bounced through `EETestFixture.cpp`'s
/// `EEFixtureHost`. Returns `None` for operations still handled by C++.
pub fn fixture_direct(c: &mut EeFixtureCall) -> Option<i64> {
    use ee_sim::units::cu_world::{EE_UNITS_CU_DO_CAN_DELETE, EE_UNITS_CU_DO_FIND_NEAREST_TOWN};
    use ee_sim::units::goal_obj::ee_units_goal_call;
    use ee_sim::units::rust_goal::{
        EE_UNITS_GOAL_GATHER_FIELDS, EE_UNITS_GOAL_PATROL_GROUP, EE_UNITS_GOAL_PATROL_TARGET,
    };
    use ee_sim::units::uc_rest::EE_UNITS_UC_DO_R_DISTANCE_3D;
    use gc::records as rec;
    use EeFixtureOp as Op;

    let i = c.i;
    let r = match c.op {
        Op::CanGetTo => {
            // SAFETY: c.h is a live EEComplexUnit*
            i64::from(unsafe { ee_sim::astar::cm_unit::ee_astar_cm_can_get_to(c.h, i[0] as c_long, i[1] as c_long) })
        }
        Op::CalamityCount => {
            let m = gc::calamity_objects::calamity_manager();
            if m != 0 {
                gc::calamity_objects::mgr(m).mCalamityClasses.mCount as c_ulong as i64
            } else {
                0
            }
        }
        Op::FxMessageType => {
            // SAFETY: c.h is a live NEMessage*
            i64::from(unsafe { (*(c.h as *const crate::lle::netrecord::EeNeRecordObj)).message_type })
        }
        Op::FxMessageLocal => {
            let cur = rec::world_current_player(rec::g_world());
            if cur != 0 {
                // SAFETY: c.h is a live NEMessage*
                let slot = unsafe { (*(c.h as *const crate::lle::netrecord::EeNeRecordObj)).originating_slot };
                let by_slot = gc::world::ee_gamecpp_world_player_by_slot(rec::g_world() as *mut c_void, slot) as usize;
                i64::from(by_slot == cur)
            } else {
                0
            }
        }
        Op::FxMouseLock => {
            // SAFETY: gMouse is live
            unsafe { ee_base::ts::ee_ts_section_enter(rec::g_mouse_rts().mInputLock.cast()) };
            0
        }
        Op::FxMouseUnlock => {
            // SAFETY: gMouse is live
            unsafe { ee_base::ts::ee_ts_section_leave(rec::g_mouse_rts().mInputLock.cast()) };
            0
        }
        Op::FxMouseX => {
            c.f[0] = rec::g_mouse_rts().mPosition.x;
            0
        }
        Op::FxMouseY => {
            c.f[0] = rec::g_mouse_rts().mPosition.y;
            0
        }
        Op::FxModifierState => i64::from(
            ee_base::input::ffi::ee_input_keyboard_modifiers(ee_base::input::system::system_keyboard()) & (1 | 2),
        ),
        Op::FxTileSeenByLocal => {
            i64::from(gc::map::tile_seen_by(c.h as usize, rec::world_current_player(rec::g_world())))
        }
        Op::FxCalamityClassAt => {
            let m = gc::calamity_objects::calamity_manager() as *mut c_void;
            gc::calamity_objects::ee_gamecpp_calamity_class_of(m, i[0] as c_ulong) as usize as i64
        }
        Op::FxCastAtUnit => {
            let m = gc::calamity_objects::calamity_manager() as *mut c_void;
            i64::from(gc::calamity_objects::ee_gamecpp_calamity_create(
                m,
                2,
                i[0] as c_ulong,
                i[1] as c_ulong,
                i[3] as c_ulong,
                0,
                0,
                i[2] as c_ulong,
            ))
        }
        Op::FxCastAtLocation => {
            let m = gc::calamity_objects::calamity_manager() as *mut c_void;
            i64::from(gc::calamity_objects::ee_gamecpp_calamity_create(
                m,
                1,
                i[0] as c_ulong,
                i[1] as c_ulong,
                0,
                i[3] as c_long,
                i[4] as c_long,
                i[2] as c_ulong,
            ))
        }
        Op::FxCastGlobal => {
            let m = gc::calamity_objects::calamity_manager() as *mut c_void;
            i64::from(gc::calamity_objects::ee_gamecpp_calamity_create(
                m,
                0,
                i[0] as c_ulong,
                i[1] as c_ulong,
                0,
                0,
                0,
                i[2] as c_ulong,
            ))
        }
        Op::FxCalamityCount => {
            gc::calamity_objects::mgr(gc::calamity_objects::calamity_manager()).mCalamities.mCount as i64
        }
        Op::FxCalamityEnumAt => {
            let m = gc::calamity_objects::calamity_manager();
            // SAFETY: caller checked index against FxCalamityCount
            let cal = unsafe { *gc::calamity_objects::mgr(m).mCalamities.mData.add(i[0] as usize) } as usize;
            let kl = rec::cal_links(cal).mClass as usize;
            // SAFETY: kl is a live EECalamityClass*
            unsafe { (*rec::kl_fields(kl)).mClassEnum as c_ulong as i64 }
        }
        Op::FxCalamityTimeAlive => {
            let m = gc::calamity_objects::calamity_manager();
            // SAFETY: caller checked index against FxCalamityCount
            let cal = unsafe { *gc::calamity_objects::mgr(m).mCalamities.mData.add(i[0] as usize) } as usize;
            // SAFETY: cal is a live EECalamity*
            unsafe { (*rec::cal_fields(cal)).mTimeAlive as c_long as i64 }
        }
        Op::CanDelete => {
            // SAFETY: c.h is a live EEComplexUnit*
            i64::from(unsafe { sys::ee_units_cu_body(EE_UNITS_CU_DO_CAN_DELETE, c.h as *mut c_void, 0, 0, 0) } != 0)
        }
        Op::Distance => {
            // SAFETY: c.h is a live EEComplexUnit*
            c.f[0] = unsafe {
                sys::ee_units_uc_rest_f(
                    EE_UNITS_UC_DO_R_DISTANCE_3D,
                    null_mut(),
                    c.h as *mut c_void,
                    0,
                    c.f[0],
                    c.f[1],
                    c.f[2],
                )
            };
            0
        }
        Op::PatrolAction => {
            let uc = rec::un(c.h as usize).mUnitClass as usize;
            let script = rec::uc_links(uc).mAIScript as usize;
            // SAFETY: script is the unit class's AI script pointer (or NULL)
            i64::from(unsafe { sys::ee_units_script_find(script, K_ACTION_GET_NEXT_PATROL_POINT) } != 0)
        }
        Op::FxShiftModifier => K_MODIFIER_SHIFT,
        Op::FxMapSize => rec::world_map_rts().mSize as c_long as i64,
        Op::FxActiveGroup => {
            let cur = rec::g_rts().mPlayers[rec::g_fields().mCurrentPlayer as usize] as usize;
            if cur != 0 {
                // SAFETY: cur is the live current EEPlayer*
                unsafe { (*ee_sim::world::player_fields::objects_of(cur as u64)).mActiveGroup as usize as i64 }
            } else {
                0
            }
        }
        // SAFETY: c.h is a live EEGroup*
        Op::FxGroupUnitCount => unsafe { sys::ee_units_group_len(c.h as *const c_void) as i64 },
        // SAFETY: c.h is a live EEGroup*
        Op::FxGroupUnit => unsafe { sys::ee_units_group_unit(c.h as *const c_void, i[0] as c_ulong) as usize as i64 },
        // SAFETY: c.h is a live EEComplexUnit*
        Op::FxNearestTown => unsafe {
            sys::ee_units_cu_body(EE_UNITS_CU_DO_FIND_NEAREST_TOWN, c.h as *mut c_void, 0, 0, 0)
        },
        // SAFETY: c.h is a live EEUnitGoal*
        Op::FxGoalKind => unsafe { (*(c.h as *const EeUnitsGoalBase)).kind as i64 },
        // SAFETY: c.h is a live EEUnitGoal*
        Op::FxGoalGatherResource => unsafe {
            ee_units_goal_call(EE_UNITS_GOAL_GATHER_FIELDS, c.h as *const EeUnitsGoalBase, 0, 0, null_mut())
        },
        // SAFETY: c.h is a live EEUnitGoal*
        Op::FxGoalPatrolTarget => unsafe {
            ee_units_goal_call(EE_UNITS_GOAL_PATROL_TARGET, c.h as *const EeUnitsGoalBase, 0, 0, null_mut())
        },
        // SAFETY: c.h is a live EEUnitGoal*
        Op::FxGoalPatrolGroup => unsafe {
            ee_units_goal_call(EE_UNITS_GOAL_PATROL_GROUP, c.h as *const EeUnitsGoalBase, 0, 0, null_mut())
        },
        Op::FxGoalLocationAt => {
            // SAFETY: c.h is a live location goal handle
            let pt: Ge3DPoint = unsafe { sys::ee_units_location_goal_point(c.h) };
            c.f[0] = if i[0] == 0 { pt.x } else { pt.y };
            0
        }
        Op::FxGoalGroundAt => {
            // SAFETY: c.h is a live ground-target goal handle
            let pt: Ge3DPoint = unsafe { sys::ee_combat_ground_target_point(c.h) };
            c.f[0] = if i[0] == 0 { pt.x } else { pt.y };
            0
        }
        Op::FxBuildQueueSize => rec::cx(c.h as usize).mCitizenBuildQueue.mCount as i64,
        Op::FxBuildQueueAt => {
            let data = rec::cx(c.h as usize).mCitizenBuildQueue.mData;
            // SAFETY: caller checked index against FxBuildQueueSize
            unsafe { *data.add(i[0] as usize) as usize as i64 }
        }
        Op::FxCalamityClassEnum => {
            // SAFETY: c.h is a live EECalamityClass*
            unsafe { (*rec::kl_fields(c.h as usize)).mClassEnum as c_ulong as i64 }
        }
        Op::FxCalamityClassTarget => {
            // SAFETY: c.h is a live EECalamityClass*
            let kind = unsafe { (*rec::kl_fields(c.h as usize)).mClassEnum };
            ee_sim::tech::calamity_class::ee_calamity_class_target_kind(kind) as c_long as i64
        }
        // ---- WON lobby & GUI walk
        Op::FxLobbyOpen => i64::from(crate::won_glue::ee_app_won_lobby_state(0)),
        Op::FxLobbyShown => i64::from(crate::won_glue::ee_app_won_lobby_state(1)),
        Op::FxLobbyManager => ee_won_wm_default() as usize as i64,
        Op::FxLobbyRootWindow => ee_won_lobby_root_window() as usize as i64,
        Op::FxLobbyPostWork => {
            // SAFETY: c.h is a live WONAPI::WindowManager*
            unsafe {
                let ev = ee_won_wm_user_event(Some(ee_fixture_lobby_work), 0);
                ee_won_wm_call(wm_ptr(c.h), EeWonWmCall::PostEvent, ev as isize, 1, 0, 0);
            }
            0
        }
        Op::FxWindowRoot => win_parts(c.h as isize).map_or(0, |p| p.root as usize as i64),
        Op::FxManagerModal => {
            // SAFETY: c.h is a live WONAPI::WindowManager*
            unsafe {
                ee_won_wm_call(wm_ptr(c.h), EeWonWmCall::GetField, EeWonWmField::ModalComponent as isize, 0, 0, 0)
                    as usize as i64
            }
        }
        Op::FxWindowMouse => {
            let kind = if i[0] == 0 {
                INPUT_EVENT_MOUSE_MOVE
            } else if i[0] == 1 {
                INPUT_EVENT_MOUSE_DOWN
            } else {
                INPUT_EVENT_MOUSE_UP
            };
            let ev = EeWonWinEvent { kind, x: i[1] as i32, y: i[2] as i32, ..Default::default() };
            // SAFETY: c.h is a live WONAPI::Window*
            unsafe { ee_won_win_queue_input(c.h as *mut c_void, EeWonWinCall::HandleMouseEvent, &ev) };
            0
        }
        Op::FxWindowKeyChar => {
            let ev = EeWonWinEvent { kind: INPUT_EVENT_KEY_CHAR, key: i[0] as i32, ..Default::default() };
            // SAFETY: c.h is a live WONAPI::Window*
            unsafe { ee_won_win_queue_input(c.h as *mut c_void, EeWonWinCall::HandleKeyEvent, &ev) };
            0
        }
        // SAFETY: c.h is a live WONAPI::Component*
        Op::FxCompVisible => i64::from((unsafe { comp_members(c.h) }.bits & 1) == 0),
        // SAFETY: c.h is a live WONAPI::Component*
        Op::FxCompControlId => i64::from(unsafe { comp_members(c.h) }.control_id),
        // SAFETY: c.h is a live WONAPI::Component*
        Op::FxCompDisabled => i64::from((unsafe { comp_members(c.h) }.bits & 0x80) != 0),
        // SAFETY: c.h is a live WONAPI::Component*
        Op::FxCompWidth => i64::from(unsafe { comp_members(c.h) }.bounds.width),
        // SAFETY: c.h is a live WONAPI::Component*
        Op::FxCompHeight => i64::from(unsafe { comp_members(c.h) }.bounds.height),
        Op::FxCompLocalToRoot => {
            let mut x = c.i[0] as i32;
            let mut y = c.i[1] as i32;
            // SAFETY: c.h is a live WONAPI::Component*
            unsafe {
                ee_won_comp_call(
                    c.h as *mut c_void,
                    Some(ee_won_comp_game_host),
                    EeWonCompCall::LocalToRoot,
                    &mut x as *mut i32 as isize,
                    &mut y as *mut i32 as isize,
                    0,
                );
            }
            c.i[0] = (c.i[0] & !0xffff_ffff) | i64::from(x as u32);
            c.i[1] = (c.i[1] & !0xffff_ffff) | i64::from(y as u32);
            0
        }
        Op::FxCompRootWindow => {
            // SAFETY: c.h is a live WONAPI::Component*
            unsafe {
                ee_won_comp_call(c.h as *mut c_void, Some(ee_won_comp_game_host), EeWonCompCall::RootWindow, 0, 0, 0)
                    as usize as i64
            }
        }
        Op::FxCompNextSibling => {
            // SAFETY: c.h is a live WONAPI::Component*
            unsafe {
                ee_won_comp_call(c.h as *mut c_void, Some(ee_won_comp_game_host), EeWonCompCall::NextSibling, 1, 0, 0)
                    as usize as i64
            }
        }
        Op::FxAsLabel => {
            if ee_won_comp_made_is(c.h as *const c_void, EeWonMadeClass::Label) {
                c.h as i64
            } else {
                0
            }
        }
        Op::FxAsButton => {
            if ee_won_comp_made_is(c.h as *const c_void, EeWonMadeClass::Button) {
                c.h as i64
            } else {
                0
            }
        }
        Op::FxAsListArea => {
            if ee_won_comp_made_is(c.h as *const c_void, EeWonMadeClass::ListArea) {
                c.h as i64
            } else {
                0
            }
        }
        Op::FxAsContainer => {
            if c.h != 0 && ee_won_comp_made_is(c.h as *const c_void, EeWonMadeClass::Container) {
                c.h as i64
            } else {
                0
            }
        }
        Op::FxContainerFront => {
            // SAFETY: c.h is a live WONAPI::Container*
            unsafe {
                let ct = comp_members(c.h).ct as *const EeWonContainer;
                ee_won_ct_call(ct, EeWonCtCall::GetField, EeWonCtField::FrontChild as isize, 0, 0) as usize as i64
            }
        }
        // SAFETY: c.h is a live Label Component*
        Op::FxLabelHasText => i64::from(!ee_won_label_made_text(c.h as *mut c_void).is_null()),
        Op::FxLabelTextLen => {
            // SAFETY: c.h is a live Label Component* with a WrappedText
            unsafe {
                let wt = ee_won_label_made_text(c.h as *mut c_void);
                let gs = ee_won_wrapt_call(wt, EeWonWbText::Text, 0) as *const c_void;
                gstring_units(gs).len() as i64
            }
        }
        Op::FxLabelTextAt => {
            // SAFETY: c.h is a live Label Component* with a WrappedText
            unsafe {
                let wt = ee_won_label_made_text(c.h as *mut c_void);
                let gs = ee_won_wrapt_call(wt, EeWonWbText::Text, 0) as *const c_void;
                i64::from(gstring_units(gs)[i[0] as usize] as u16)
            }
        }
        Op::FxButtonTextLen => {
            // SAFETY: c.h is a live Button Component*
            unsafe {
                let gs = ee_won_comp_call(
                    c.h as *mut c_void,
                    Some(ee_won_comp_game_host),
                    EeWonCompCall::ButtonText,
                    0,
                    0,
                    0,
                ) as *const c_void;
                if gs.is_null() {
                    0
                } else {
                    gstring_units(gs).len() as i64
                }
            }
        }
        Op::FxButtonTextAt => {
            // SAFETY: c.h is a live Button Component*
            unsafe {
                let gs = ee_won_comp_call(
                    c.h as *mut c_void,
                    Some(ee_won_comp_game_host),
                    EeWonCompCall::ButtonText,
                    0,
                    0,
                    0,
                ) as *const c_void;
                i64::from(gstring_units(gs)[i[0] as usize] as u16)
            }
        }
        Op::FxButtonActivate => {
            // SAFETY: c.h is a live Button Component*
            unsafe { ee_won_btn_call(ee_won_btn_made(c.h as *const c_void), EeWonBtnCall::Click, 0, 0, 0) };
            0
        }
        Op::FxListSelItem => {
            // SAFETY: c.h is a live ListArea Component*
            unsafe {
                ee_won_list_call(ee_won_list_made_list(c.h as *const c_void), EeWonListCall::SelItem, 0, 0, 0) as usize
                    as i64
            }
        }
        Op::FxListItemCount => {
            // SAFETY: c.h is a live ListArea Component*
            unsafe {
                ee_won_list_call(ee_won_list_made_list(c.h as *const c_void), EeWonListCall::NumItems, 0, 0, 0) as i64
            }
        }
        Op::FxListItemPos => {
            // SAFETY: c.h is a live ListArea Component*
            unsafe {
                ee_won_list_call(
                    ee_won_list_made_list(c.h as *const c_void),
                    EeWonListCall::GetItemPos,
                    c.h2 as usize as isize,
                    0,
                    0,
                ) as i64
            }
        }
        Op::FxListSetSel => {
            // SAFETY: c.h is a live ListArea Component*
            unsafe {
                ee_won_list_call(
                    ee_won_list_made_list(c.h as *const c_void),
                    EeWonListCall::SetSelItemAt,
                    i[0] as i32 as isize,
                    1,
                    0,
                );
            }
            0
        }
        Op::FxLobbyScreenType => i64::from(ee_won_lobby_game_screen_type()),
        Op::FxLobbyOnLan => i64::from(ee_won_lobby_on_lan_screen()),
        Op::FxLobbyOnLogin => i64::from(ee_won_lobby_on_login_screen()),
        // SAFETY: c.h is a live WONAPI::LobbyGame*
        Op::FxGameIsHost => i64::from(unsafe { model_get(c.h, EeWonModelField::GameIsHost) } != 0),
        Op::FxGameClientCount => {
            // SAFETY: c.h is a live WONAPI::LobbyGame*
            unsafe {
                let cl = model_get(c.h, EeWonModelField::GameClients);
                if cl != 0 {
                    model_call(cl as usize as u64, EeWonModelCall::ListCount) as usize as i64
                } else {
                    0
                }
            }
        }
        Op::FxGameAllReady => {
            // SAFETY: c.h is a live WONAPI::LobbyGame*
            unsafe {
                let cl = model_get(c.h, EeWonModelField::GameClients);
                i64::from(cl != 0 && model_call(c.h, EeWonModelCall::GameAllReady) != 0)
            }
        }
        // SAFETY: c.h is a live WONAPI::LobbyClient*
        Op::FxClientReady => i64::from(unsafe { model_call(c.h, EeWonModelCall::ClientIsReady) } != 0),
        Op::FxGameNameLen => {
            // SAFETY: c.h is a live WONAPI::LobbyGame*
            unsafe {
                let data = model_get(c.h, EeWonModelField::GameName) as *const c_void;
                data_units(data).len() as i64
            }
        }
        Op::FxGameNameAt => {
            // SAFETY: c.h is a live WONAPI::LobbyGame*
            unsafe {
                let data = model_get(c.h, EeWonModelField::GameName) as *const c_void;
                i64::from(data_units(data)[i[0] as usize] as u16)
            }
        }
        _ => return None,
    };
    Some(r)
}

/// Direct Rust answers for [`EeSimDriverSim`] cases moved out of `EETestFixture.cpp`'s `ee_simcpp_sim`.
pub fn sim_direct(op: EeSimDriverSim, p: usize, a: &[i64; 6], _f: &[f32; 4]) -> Option<i64> {
    use gc::records as rec;
    use EeSimDriverSim as O;

    let r = match op {
        O::EditorForm => rec::ui_manager().mScenarioEditorForm as usize as i64,
        O::ScreenEventOf => {
            if p != 0
                // SAFETY: p is a live UIEvent*
                && unsafe { (*ee_ui::eventobj::fields_of(p as *mut c_void)).mEventKind == ee_ui::eventobj::EeUiEventKind::Screen }
            {
                p as i64
            } else {
                0
            }
        }
        O::ScreenEventCode => {
            // SAFETY: p is a live UIEvent*
            unsafe { (*ee_ui::eventobj::fields_of(p as *mut c_void)).mEventArgs[0] as i64 }
        }
        O::PhysicsRandom => {
            let phys = gc::globals::get!(gPhysics) as *mut crate::physics::EePhysicsObject;
            if !phys.is_null() {
                // SAFETY: phys is live
                unsafe { core::ptr::addr_of_mut!((*phys).random) as usize as i64 }
            } else {
                0
            }
        }
        O::MiniMapSnapshot => {
            let mm = gc::globals::get!(gMiniMap) as *const crate::rts::minimap::EeRtsMiniMapFields;
            // SAFETY: gMiniMap is live
            unsafe {
                crate::app::world_capture::ee_app_capture_minimap_snapshot(
                    (*mm).mRust.cast(),
                    (*mm).mPixels,
                    (*mm).mPixelsPerRow,
                );
            }
            0
        }
        O::DmPhysLastOos => {
            let phys = gc::globals::get!(gPhysics) as *const crate::physics::EePhysicsObject;
            // SAFETY: gPhysics is live
            unsafe { (*phys).members.mLastOutOfSynchChecksum as i64 }
        }
        O::DmPhysSetLastOos => {
            let phys = gc::globals::get!(gPhysics) as *mut crate::physics::EePhysicsObject;
            // SAFETY: gPhysics is live
            unsafe { (*phys).members.mLastOutOfSynchChecksum = a[0] as c_ulong };
            0
        }
        O::DmPhysInputs => {
            let phys = gc::globals::get!(gPhysics) as *const crate::physics::EePhysicsObject;
            // SAFETY: gPhysics is live
            unsafe { (*phys).members.mInputMessagesProcessed as i64 }
        }
        O::DmTownHullCount => {
            let mut len = 0usize;
            // SAFETY: p is a live EEAIArea* (headed by EeAStarAreaRecord)
            unsafe {
                ee_sim::astar::area::ee_astar_area_hull_points(
                    p as *const ee_sim::astar::area::EeAStarAreaRecord,
                    &mut len,
                );
            }
            len as c_ulong as i64
        }
        O::DmTownHullX => {
            let mut len = 0usize;
            // SAFETY: p is a live EEAIArea*; caller bounds a[0] by DmTownHullCount
            unsafe {
                let ptr = ee_sim::astar::area::ee_astar_area_hull_points(
                    p as *const ee_sim::astar::area::EeAStarAreaRecord,
                    &mut len,
                );
                (*ptr.add(a[0] as c_ulong as usize)).x as i64
            }
        }
        O::DmTownHullY => {
            let mut len = 0usize;
            // SAFETY: p is a live EEAIArea*; caller bounds a[0] by DmTownHullCount
            unsafe {
                let ptr = ee_sim::astar::area::ee_astar_area_hull_points(
                    p as *const ee_sim::astar::area::EeAStarAreaRecord,
                    &mut len,
                );
                (*ptr.add(a[0] as c_ulong as usize)).y as i64
            }
        }
        O::DmCxCommand => {
            let cmd = rec::cx(p).mCommand as *const u32;
            if !cmd.is_null() {
                // SAFETY: cmd is a live EEUnitAction* (first field mType: u32)
                unsafe { *cmd as c_long as i64 }
            } else {
                -1
            }
        }
        O::DmCxAffectingUnitId => {
            // SAFETY: caller checked index against DmCxAffectingCount
            let ae = unsafe { *rec::cx(p).mAffectingAreaEffects.mItems.add(a[0] as usize) }
                as *const ee_sim::world::heads::AreaEffectHead;
            // SAFETY: ae is a live Rust-owned EEAreaEffect
            let u = unsafe { (*ae).fields.mUnit } as usize;
            if u != 0 {
                rec::rts(u).mUnitID as c_ulong as i64
            } else {
                0
            }
        }
        O::PlayerSetStance => {
            let has_map = !rec::g_rts().mMap.is_null();
            let refs = ee_sim::units::player::ee_units_player_refs(p as *const c_void);
            // SAFETY: p and a[0] are live EEPlayer*
            unsafe {
                ee_sim::units::player_diplomacy::ee_units_player_diplomacy(&refs, 0, a[0] as *mut c_void, 0, has_map);
            }
            0
        }
        O::ClassStep => {
            let pm = rec::uc_links(p).mPhysicsModel as *const c_long;
            // SAFETY: pm is a live EEPhysicsModel* (mKind is its first field) and a[0] is a live EEComplexUnit*
            unsafe { sys::ee_units_pm_step0(*pm, a[0] as *mut c_void) };
            0
        }
        O::GroupCommandSweep => {
            // SAFETY: unit group sweep over live world
            unsafe { sys::ee_units_group_command_sweep() };
            0
        }
        O::DmCxAeCount => rec::cx(p).mAreaEffects.mCount as i64,
        O::DmCxAffectingCount => rec::cx(p).mAffectingAreaEffects.mCount as i64,
        O::DmCalClass => {
            let cl = rec::cal_links(p).mClass as usize;
            if cl != 0 {
                // SAFETY: cl is a live EECalamityClass*
                unsafe { (*rec::kl_fields(cl)).mClassEnum as c_long as i64 }
            } else {
                -1
            }
        }
        O::DmCalTileX => rec::cal_tile(p)[0] as i64,
        O::DmCalTileY => rec::cal_tile(p)[1] as i64,
        O::DmMapRegions => {
            let m = rec::g_rts().mMap as usize;
            if m != 0 {
                // SAFETY: m is the live EEMap*
                unsafe { (*crate::rts::map::objects_of(m)).mUnitRegions as usize as i64 }
            } else {
                0
            }
        }
        _ => return None,
    };
    Some(r)
}

/// Direct Rust answers for [`EeSimDriverSim`] float cases moved out of `EETestFixture.cpp`'s `ee_simcpp_sim_float`.
pub fn sim_direct_float(op: EeSimDriverSim, p: usize, a: &[i64; 6]) -> Option<f64> {
    use gc::records as rec;
    use EeSimDriverSim as O;

    Some(match op {
        O::DmCxAeX => {
            // SAFETY: caller checked index against DmCxAeCount
            let ae = unsafe { *rec::cx(p).mAreaEffects.mItems.add(a[0] as usize) }
                as *const ee_sim::world::heads::AreaEffectHead;
            // SAFETY: ae is a live Rust-owned EEAreaEffect
            f64::from(unsafe { (*ae).fields.mLocation.x })
        }
        O::DmCxAeY => {
            // SAFETY: caller checked index against DmCxAeCount
            let ae = unsafe { *rec::cx(p).mAreaEffects.mItems.add(a[0] as usize) }
                as *const ee_sim::world::heads::AreaEffectHead;
            // SAFETY: ae is a live Rust-owned EEAreaEffect
            f64::from(unsafe { (*ae).fields.mLocation.y })
        }
        _ => return None,
    })
}

/// Direct Rust answers for [`EeSimDriverSim`] text cases moved out of `EETestFixture.cpp`'s `ee_simcpp_sim_text`.
pub fn sim_direct_text(op: EeSimDriverSim, p: usize) -> Option<String> {
    match op {
        #[cfg(not(test))]
        EeSimDriverSim::ShellKindName => {
            // SAFETY: p is a live EEUIShell* (first field mState)
            let state = unsafe { *(p as *const *const c_void) };
            // SAFETY: state is the shell's Rust state
            let s = unsafe { sys::ee_screens_shell_name(state) };
            Some(if s.is_null() {
                String::new()
            } else {
                // SAFETY: static C string returned by ee_screens_shell_name
                unsafe { std::ffi::CStr::from_ptr(s) }.to_string_lossy().into_owned()
            })
        }
        _ => {
            let _ = p;
            None
        }
    }
}

/// Direct Rust answers for [`EeSimDriverSed`] cases moved out of `EETestFixture.cpp`'s `ee_simcpp_sed`.
pub fn sed_direct(op: EeSimDriverSed, p: usize, a: &[i64; 6], f: &[f32; 4]) -> Option<i64> {
    use ee_sim::units::ghost_more::EE_UNITS_GHOST_M_DO_SET_FARM_SLOT_TILE;
    use gc::records as rec;
    use EeSimDriverSed as O;

    let r = match op {
        #[cfg(not(test))]
        O::ShellOp => {
            // SAFETY: p is a live UIControl*
            unsafe { sys::ee_screens_shell_op_at(p as *const c_void, a[0] as u32, a[1], a[2], null_mut()) }
        }
        #[cfg(not(test))]
        O::ShellOf => {
            // SAFETY: p is a live UIControl*
            unsafe { sys::ee_screens_shell_of_control(p as *mut c_void) as usize as i64 }
        }
        O::ProcessEvent => {
            // SAFETY: p is a live UIEvent*, a[0] is a UIControl* or NULL
            unsafe {
                ee_ui::eventobj::ee_ui_event_process(
                    ee_ui::eventobj::fields_of(p as *mut c_void),
                    rec::ui_manager().mScenarioEditorForm,
                    a[0] as *mut c_void,
                ) as i64
            }
        }
        O::ProcessEventOn => {
            // SAFETY: p is a live UIEvent*, a[0] is UIForm*, a[1] is UIControl*
            unsafe {
                ee_ui::eventobj::ee_ui_event_process(
                    ee_ui::eventobj::fields_of(p as *mut c_void),
                    a[0] as *mut c_void,
                    a[1] as *mut c_void,
                ) as i64
            }
        }
        O::C12DoneNew => {
            ee_ui::eventobj::event_new(ee_ui::eventobj::EeUiEventKind::SimEditorDone, p, 0, 0) as usize as i64
        }
        O::MouseSetPosition => {
            rec::g_mouse_rts().mPosition = Ge2DPoint { x: f[0], y: f[1] };
            0
        }
        O::MapTile | O::MapGetTile => {
            gc::map::map_tile(gc::map::world_map(), a[0] as c_long as i64, a[1] as c_long as i64) as i64
        }
        O::OptionsPlayerColor => {
            let slot = gc::global_objects::opt_slot(rec::world_options_ptr(rec::g_world()), a[0] as u32)
                as *const crate::app::game_options::EeAppOptionsPlayerFields;
            // SAFETY: slot is a valid player slot in gWorld.mGameOptions
            unsafe { (*slot).mColor as i64 }
        }
        O::OptionsPlayerB36 => {
            let slot = gc::global_objects::opt_slot(rec::world_options_ptr(rec::g_world()), a[0] as u32)
                as *const crate::app::game_options::EeAppOptionsPlayerFields;
            // SAFETY: slot is a valid player slot in gWorld.mGameOptions
            i64::from(unsafe { (*slot).mB36 })
        }
        O::GhostsChanged => {
            gc::globals::set!(gGhostUnitsChanged, true);
            0
        }
        O::GhostCreate => {
            let pl = rec::g_player(a[1] as usize) as *mut c_void;
            // SAFETY: pl is gWorld.mPlayers[a[1]]
            unsafe { sys::ee_units_ghost_create(a[0] as c_long as i64, pl, f[2], 0) };
            0
        }
        O::GhostLocationToTile => {
            // SAFETY: p is a live EEGhostUnit*
            let g = unsafe { &mut *rec::ghost_fields(p) };
            let at = Ge3DPoint { x: f[0], y: f[1], z: f[2] };
            // SAFETY: g is live and at/mTileX/mTileY are valid pointers
            unsafe {
                sys::ee_units_uck_dispatch(
                    ee_sim::units::cls_dispatch::EE_UNITS_BODY_LOCATION_TO_TILE,
                    g.mUnitClass.cast(),
                    null_mut(),
                    &at as *const Ge3DPoint as u64,
                    &mut g.mTileX as *mut c_long as i64,
                    &mut g.mTileY as *mut c_long as i64,
                    null_mut(),
                );
            }
            0
        }
        O::PaintSetArea => {
            // SAFETY: p is a live EESEAPaint*
            i64::from(unsafe {
                sys::ee_screens_ga_paint_set_area(
                    p as *mut c_void,
                    a[0] as c_long,
                    a[1] as c_long,
                    a[2] as c_long,
                    a[3] as c_long,
                )
            })
        }
        // SAFETY: p is a live EEPlayer*
        O::PlayerResourceCap => unsafe { (*rec::pl_saved(p)).mResourceCaps[a[0] as usize] as i64 },
        // SAFETY: p is a live EEPlayer*
        O::PlayerEnemy => unsafe { (*rec::pl_saved(p)).mEnemies[a[0] as usize] as c_long as i64 },
        O::GhostUnitType => rec::uc(rec::ghost(p).mUnitClass as usize).mUnitType as c_long as i64,
        O::GhostTileSize => rec::uc(rec::ghost(p).mUnitClass as usize).mTileSize as c_long as i64,
        O::GhostSetFarmSlot => {
            // SAFETY: p is a live EEGhostUnit*
            unsafe {
                sys::ee_units_ghost_more(
                    EE_UNITS_GHOST_M_DO_SET_FARM_SLOT_TILE,
                    p as *mut c_void,
                    null_mut(),
                    a[0] as c_long,
                    0,
                );
            }
            0
        }
        _ => return None,
    };
    Some(r)
}

/// Direct Rust answers for [`EeSimDriverSed`] text cases moved out of `EETestFixture.cpp`'s `ee_simcpp_sed_text`.
pub fn sed_direct_text(op: EeSimDriverSed, p: usize, a: i64) -> Option<Vec<u8>> {
    use EeSimDriverSed as O;

    Some(match op {
        // SAFETY: p is a live EEPlayer*
        O::PlayerName => unsafe { (*ee_sim::units::player_objects::names_of(p as u64)).mName.bytes().to_vec() },
        // SAFETY: p is a live EEPlayer*
        O::PlayerCivilizationFile => unsafe {
            (*ee_sim::units::player_objects::names_of(p as u64)).mCivilizationFile.bytes().to_vec()
        },
        O::SmMediaSection => {
            let media = ee_sim::scenario::entry::manager_media(p as *mut c_void);
            // SAFETY: media is &SM->mMediaStrings
            let ws = unsafe { ee_sim::scenario::elements::ee_scenario_media_section(media.cast(), a as c_ulong) }
                as *const ee_base::ustring::EeUWideStringObj;
            // SAFETY: ws points to a live UWideString
            unsafe { (*ws).bytes().to_vec() }
        }
        // SAFETY: p is a live UWideString*
        O::WideText => unsafe { (*(p as *const ee_base::ustring::EeUWideStringObj)).bytes().to_vec() },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null;

    #[test]
    fn constants_match_cpp_headers() {
        assert_eq!(K_ACTION_GET_NEXT_PATROL_POINT, 8020);
        assert_eq!(K_MODIFIER_SHIFT, 1);
        assert_eq!(WM_OBJ_AT, 4 * core::mem::size_of::<usize>());
        assert_eq!(MODEL_OBJ_AT, 2 * core::mem::size_of::<usize>());
        assert_eq!(
            (INPUT_EVENT_MOUSE_MOVE, INPUT_EVENT_MOUSE_DOWN, INPUT_EVENT_MOUSE_UP, INPUT_EVENT_KEY_CHAR),
            (2, 3, 6, 10)
        );
    }

    #[test]
    fn shift_modifier_direct() {
        let mut call = EeFixtureCall {
            op: EeFixtureOp::FxShiftModifier,
            h: 0,
            h2: 0,
            i: [0; 6],
            f: [0.0; 6],
            s: null(),
            ids: null(),
            n: 0,
            sink: null_mut(),
        };
        assert_eq!(fixture_direct(&mut call), Some(1));
    }
}
