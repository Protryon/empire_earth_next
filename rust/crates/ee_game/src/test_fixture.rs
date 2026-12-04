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
        pub fn ee_units_eu_can_gather(
            unit: *mut c_void,
            other: *mut c_void,
            x: i64,
            y: i64,
            visible: u8,
            ignore: u8,
        ) -> u8;
        pub fn ee_units_cgq_is_seen_by(unit: u64, player: u64, explored: bool) -> bool;
        #[cfg(not(test))]
        pub fn ee_screenscpp_ga_new(kind: u32) -> *mut c_void;
        pub fn ee_screens_ga_set_location(action: *mut c_void, x: i32, y: i32);
        #[cfg(not(test))]
        pub fn ee_screens_ga_select_in_rectangle(r: *mut c_void, rect: *const c_void);
        pub fn ee_screens_actions_post(action: *mut c_void);
        #[cfg(not(test))]
        pub fn ee_screens_shell_name(s: *const c_void) -> *const c_char;
        #[cfg(not(test))]
        pub fn ee_screens_shell_op_at(ctl: *const c_void, op: u32, a: i64, b: i64, f: *mut f32) -> i64;
        #[cfg(not(test))]
        pub fn ee_screens_shell_of_control(ctl: *mut c_void) -> *mut c_void;
        #[cfg_attr(windows, link_name = "?gUnitPicker@@3VEEUnitPicker@@A")]
        #[cfg_attr(not(windows), link_name = "gUnitPicker")]
        pub static mut gUnitPicker: u8;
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
        Op::FxGoalAttackTarget => {
            // SAFETY: c.h is a live EEUnitGoal*
            unsafe { gc::unit_ai_host::ee_gamecpp_goal_attack_target(c.h as *const EeUnitsGoalBase) as usize as i64 }
        }
        Op::Chat => {
            gc::wstr::add_chat_text(b"TEST chat line: the chat display (EEUICChatLine)");
            1
        }
        Op::SelectControl => {
            const K_MAIN_GAME_SELECT_UNITS: c_ulong = 28;
            let form = c.h as *mut c_void;
            let count = ee_ui::direct::form_call(form, ee_ui::formobj::EeUiFormCall::ControlCount, 0, 0) as c_ulong;
            if K_MAIN_GAME_SELECT_UNITS < count {
                let ctl = ee_ui::direct::control(form, K_MAIN_GAME_SELECT_UNITS);
                if ee_ui::direct::control_is(ctl, ee_ui::controlobj::EeUiControlKind::SelectUnits) {
                    ctl as usize as i64
                } else {
                    0
                }
            } else {
                0
            }
        }
        #[cfg(not(test))]
        Op::PlayerUnit => {
            crate::rts::units::player_unit(&mut ee_base::shim::ShimFfi, c.h as usize, i[0] as c_ulong) as i64
        }
        #[cfg(test)]
        Op::PlayerUnit => 0,
        Op::CanGather => {
            // SAFETY: c.h and c.h2 are live EEUnit*
            i64::from(
                unsafe {
                    sys::ee_units_eu_can_gather(
                        c.h as *mut c_void,
                        c.h2 as *mut c_void,
                        i[0],
                        i[1],
                        u8::from(i[2] != 0),
                        u8::from(i[3] != 0),
                    )
                } != 0,
            )
        }
        Op::SeenBy => {
            // SAFETY: c.h is a live EEUnit*, c.h2 is a live EEPlayer*
            i64::from(unsafe { sys::ee_units_cgq_is_seen_by(c.h, c.h2, true) })
        }
        Op::LastQueued => {
            let queues = ee_sim::units::goals::unit_queues(c.h);
            if queues.is_empty() {
                0
            } else {
                // SAFETY: live goal queue of c.h
                unsafe {
                    let n = ee_sim::units::goals::ee_units_gq_len(queues[0]);
                    if n == 0 {
                        0
                    } else {
                        ee_sim::units::goals::ee_units_gq_get(queues[0], n - 1) as i64
                    }
                }
            }
        }
        Op::FxScreenCount => gc::rast::rast().screen_count() as i64,
        Op::FxWindowAt => {
            let rast = gc::globals::get!(gRasterizer) as usize;
            // SAFETY: live rasterizer and valid screen index
            unsafe {
                let r = ee_render::ge::cppobj::plain(rast);
                (*ee_render::ge::rastobj::ee_ge_rast_screen(r, i[0] as c_ulong)).window as usize as i64
            }
        }
        Op::FxWindowWidth | Op::FxWindowHeight => {
            // SAFETY: c.h is a live GEWindow*
            unsafe {
                let w = ee_render::ge::cppobj::plain::<ee_render::ge::smallobj::EeGeWin>(c.h as usize);
                ee_render::ge::smallobj::ee_ge_win_size(w, c.op == Op::FxWindowHeight) as i64
            }
        }
        Op::FxScreenEventOf => {
            let ev = ee_ui::direct::control_call(
                c.h as *mut c_void,
                ee_ui::controlobj::EeUiControlCall::TriggerEvent,
                0x3f0,
                0,
            ) as *mut c_void;
            if !ev.is_null() {
                // SAFETY: live UIEvent*
                let f = unsafe { &*ee_ui::eventobj::fields_of(ev) };
                if f.mEventKind == ee_ui::eventobj::EeUiEventKind::Screen {
                    f.mEventArgs[0] as i64
                } else {
                    -1
                }
            } else {
                -1
            }
        }
        Op::FxSelectCaptured => {
            let form = ee_ui::direct::with_fields(c.h as *mut c_void, |r| r.mForm).unwrap_or(null_mut());
            ee_ui::direct::form_call(form, ee_ui::formobj::EeUiFormCall::MouseCaptured, 0, 0) as i64
        }
        #[cfg(not(test))]
        Op::FxSelectDragging => {
            // SAFETY: c.h is a live EEUICSelectUnits*
            i64::from(unsafe { (*crate::screens::ui_objects::select_units_fields(c.h as usize)).mDragging })
        }
        #[cfg(not(test))]
        Op::FxSelectDragX => {
            // SAFETY: c.h is a live EEUICSelectUnits*
            c.f[0] = unsafe { (*crate::screens::ui_objects::select_units_fields(c.h as usize)).mDragEnd.x };
            0
        }
        #[cfg(not(test))]
        Op::FxSelectDragY => {
            // SAFETY: c.h is a live EEUICSelectUnits*
            c.f[0] = unsafe { (*crate::screens::ui_objects::select_units_fields(c.h as usize)).mDragEnd.y };
            0
        }
        #[cfg(test)]
        Op::FxSelectDragging | Op::FxSelectDragX | Op::FxSelectDragY => 0,
        Op::FxViewSide => {
            let r = crate::screens::obj_direct::view_rect();
            c.f[0] = match i[0] {
                0 => r.left,
                1 => r.top,
                2 => r.right,
                _ => r.bottom,
            };
            0
        }
        #[cfg(not(test))]
        Op::FxNewCenterCamera => {
            // SAFETY: allocates an EEACenterCamera via C++ new
            unsafe {
                sys::ee_screenscpp_ga_new(crate::screens::game_actions::EE_SCREENS_GA_CENTER_CAMERA) as usize as i64
            }
        }
        #[cfg(test)]
        Op::FxNewCenterCamera => 0,
        Op::FxCenterCameraAt => {
            // SAFETY: c.h is a live EEACenterCamera*
            unsafe { sys::ee_screens_ga_set_location(c.h as *mut c_void, i[0] as i32, i[1] as i32) };
            0
        }
        Op::FxStatusButtonShows => {
            let shown = ee_ui::direct::with_fields(c.h as *mut c_void, |r| r.mDisplayMode == 1).unwrap_or(false);
            // SAFETY: c.h is a live EEUIFMGStatusButton*
            let sb = unsafe {
                &*crate::screens::uit_direct::rec::<crate::screens::main_form_fields::EeScreensStatusButtonFields>(
                    c.h as usize,
                    crate::screens::uit_direct::Rec::StatusButton,
                )
            };
            i64::from(sb.mIsCommand && sb.mButton == i[0] as c_ulong && shown)
        }
        Op::FxStatusButtonCenter => {
            let r = ee_ui::direct::with_fields(c.h as *mut c_void, |r| r.mRectangle).unwrap_or_default();
            c.f[0] = if i[0] == 0 { (r.left + r.right) * 0.5 } else { (r.top + r.bottom) * 0.5 };
            0
        }
        Op::FxPickUnit => {
            let pt = [c.f[0], c.f[1]];
            // SAFETY: gUnitPicker is process-wide static storage
            unsafe {
                gc::picker::ee_gamecpp_picker_pick(
                    core::ptr::addr_of_mut!(sys::gUnitPicker).cast(),
                    pt.as_ptr(),
                    i[0] as c_long,
                    false,
                ) as usize as i64
            }
        }
        Op::FxPointUnitOrTile => {
            let screen = Ge2DPoint { x: c.f[0], y: c.f[1] };
            let mut tile: *mut c_void = null_mut();
            let mut out = Ge3DPoint { x: c.f[2], y: c.f[3], z: c.f[4] };
            let ok = gc::utilities::ee_gamecpp_point_unit_or_tile(
                &screen as *const Ge2DPoint as *const c_void,
                &mut tile,
                &mut out as *mut Ge3DPoint as *mut c_void,
                true,
            );
            c.h2 = tile as usize as u64;
            c.f[2] = out.x;
            c.f[3] = out.y;
            c.f[4] = out.z;
            i64::from(ok)
        }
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
        O::PlayerAddPendingUnits => {
            gc::h(gc::O::PlAddPendingUnits, p, &[0, 1]);
            0
        }
        O::SetScenarioDialogs => {
            gc::globals::set!(gScenarioSimDialogs, a[0] != 0);
            0
        }
        O::ComplexSetLocation => {
            // SAFETY: p is a live EEComplexUnit*, a[0] is a live GETransformation*
            unsafe {
                gc::gameops_direct::pw_cx_set_placement(p, &*(a[0] as *const ee_base::math::types::GeTransformation));
            }
            0
        }
        O::DialogShowing => {
            let sm = rec::g_fields().mScenarioManager as usize;
            i64::from(
                gc::globals::get!(gScenarioSimDialogs)
                    && sm != 0
                    && unsafe { (*(sm as *const ee_sim::scenario::manager::EeScenarioManagerFields)).mIsShowingDialog },
            )
        }
        O::DmCxWpCount => {
            let l = ee_sim::world::layout::layout();
            // SAFETY: p is a live EEComplexUnit*
            unsafe {
                let wp =
                    *((p + l.complex_waypoints as usize) as *const *const ee_sim::units::waypoints::EeUnitsWaypoints);
                ee_sim::units::waypoints::ee_units_waypoints_len(wp) as i64
            }
        }
        O::DmCxFrame => {
            let l = ee_sim::world::layout::layout();
            // SAFETY: p is a live EEComplexUnit*
            unsafe { *((p + l.complex_frame as usize) as *const c_ulong) as i64 }
        }
        O::DmCxQueues => ee_sim::units::goals::unit_queues(p as u64).len() as c_long as i64,
        O::DmCxQueueSize => {
            let q = ee_sim::units::goals::unit_queues(p as u64)[a[0] as usize];
            // SAFETY: live goal queue
            unsafe { ee_sim::units::goals::ee_units_gq_len(q) as i64 }
        }
        O::DmCxGoal => {
            let q = ee_sim::units::goals::unit_queues(p as u64)[a[0] as usize];
            // SAFETY: live goal queue and valid index
            unsafe { ee_sim::units::goals::ee_units_gq_get(q, a[1] as usize) as i64 }
        }
        O::DmGoalDump => {
            // SAFETY: p is a live EEUnitGoal*, a[0] is a live FILE*
            unsafe { gc::unit_ai_host::ee_gamecpp_goal_dump(p as *const EeUnitsGoalBase, a[0] as *mut c_void) };
            0
        }
        O::DmCxContactHead => {
            let l = ee_sim::world::layout::layout();
            // SAFETY: p is a live EEComplexUnit*
            unsafe { *((p + l.complex_contacts_head as usize) as *const usize) as i64 }
        }
        O::DmNodeNext => {
            let l = ee_sim::world::layout::layout();
            // SAFETY: p is a live UListNode<EEComplexUnit*>*
            unsafe { *((p + l.contact_node_next as usize) as *const usize) as i64 }
        }
        O::DmNodeUnitId => {
            let l = ee_sim::world::layout::layout();
            // SAFETY: p is a live UListNode<EEComplexUnit*>*
            let u = unsafe { *((p + l.contact_node_data as usize) as *const usize) };
            if u != 0 {
                rec::rts(u).mUnitID as c_ulong as i64
            } else {
                0
            }
        }
        O::FormShellOf => form_shell_of(p),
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
        O::DmCxWpX | O::DmCxWpY | O::DmCxWpZ | O::DmCxWpDistance | O::DmCxWpStart => {
            let l = ee_sim::world::layout::layout();
            // SAFETY: p is a live EEComplexUnit* and a[0] is a valid waypoint index
            let wp = unsafe {
                let list =
                    *((p + l.complex_waypoints as usize) as *const *const ee_sim::units::waypoints::EeUnitsWaypoints);
                &*ee_sim::units::waypoints::ee_units_waypoints_at(list, a[0] as usize)
            };
            f64::from(match op {
                O::DmCxWpX => wp.location[0],
                O::DmCxWpY => wp.location[1],
                O::DmCxWpZ => wp.location[2],
                O::DmCxWpDistance => wp.distance,
                _ => wp.start_distance,
            })
        }
        _ => return None,
    })
}

/// `EEUIShell::Of(UIForm*)`: `EEUIShell` base subobject of `EEUIShellForm` (`UIForm` is 1 pointer).
fn form_shell_of(p: usize) -> i64 {
    if p == 0 {
        return 0;
    }
    let f = ee_ui::direct::find(ee_ui::direct::Kind::Form, p as *mut c_void) as *const ee_ui::formobj::EeUiForm;
    // SAFETY: p is a live UIForm*
    if unsafe { ee_ui::formobj::ee_ui_form_kind(f) } == ee_ui::formobj::EeUiFormKind::Shell {
        (p + core::mem::size_of::<usize>()) as i64
    } else {
        0
    }
}

/// `EEFixtureFormTypeName`: MSVC `typeid(...).name()` for a `UIForm*`.
fn form_type_name(p: usize) -> &'static str {
    use ee_ui::formobj::{ee_ui_form_kind, EeUiForm, EeUiFormKind};
    let f = ee_ui::direct::find(ee_ui::direct::Kind::Form, p as *mut c_void) as *const EeUiForm;
    // SAFETY: p is a live UIForm*
    match unsafe { ee_ui_form_kind(f) } {
        EeUiFormKind::MainGame => "class EEUIFMainGame",
        EeUiFormKind::ScenarioEditor => "class EEUIFScenarioEditor",
        EeUiFormKind::Shell => "class EEUIShellForm",
        _ => "class UIForm",
    }
}

/// Direct Rust answers for [`EeSimDriverSim`] text cases moved out of `EETestFixture.cpp`'s `ee_simcpp_sim_text`.
pub fn sim_direct_text(op: EeSimDriverSim, p: usize) -> Option<String> {
    match op {
        EeSimDriverSim::FormTypeName => Some(form_type_name(p).to_string()),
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
pub fn sed_direct(op: EeSimDriverSed, p: usize, a: &[i64; 6], f: &[f32; 4], s: Option<&[u8]>) -> Option<i64> {
    use ee_sim::units::ghost_more::EE_UNITS_GHOST_M_DO_SET_FARM_SLOT_TILE;
    use gc::records as rec;
    use EeSimDriverSed as O;

    let r = match op {
        O::TriggerStoring => i64::from(gc::globals::get!(gB4C3220)),
        // SAFETY: p is a live UIControl*
        O::ControlType => unsafe {
            ee_ui::controlobj::ee_ui_control_type(ee_ui::direct::fields(p as *mut c_void)) as i64
        },
        O::ControlBgColor => {
            let rh = ee_ui::direct::with_fields(p as *mut c_void, |r| r.mBgRhombus).unwrap_or(null_mut());
            // SAFETY: rh is a live GERhombus* (mRust: *mut EeGePrim at offset 0), a[0] is a writable GEColor*
            if !rh.is_null() {
                unsafe {
                    let prim = *(rh as *const *mut ee_render::ge::prim::EeGePrim);
                    let out = a[0] as *const c_void;
                    ee_render::ge::prim::ee_ge_prim_vertices4(
                        prim,
                        ee_render::ge::bmpobj::EeGeBmpOp::VertexGetColor,
                        out,
                        out,
                        out,
                        out,
                    );
                }
            }
            0
        }
        O::RadioCheck => {
            // SAFETY: p is a live UIRadioButton*
            if !unsafe {
                ee_ui::controlobj::ee_ui_control_kind_virt(
                    ee_ui::direct::fields(p as *mut c_void),
                    p as *mut c_void,
                    ee_ui::controlobj::EeUiControlSlot::Check,
                    0,
                )
            } {
                ee_ui::direct::button_call(p as *mut c_void, ee_ui::buttonobj::EeUiButtonCall::RadioCheck, 0, 0);
            }
            0
        }
        O::ButtonUp => {
            // SAFETY: p is a live UIButton*
            unsafe {
                ee_ui::ctlslots::ee_ui_control_slot(
                    ee_ui::direct::fields(p as *mut c_void),
                    ee_ui::controlobj::EeUiControlSlot::ButtonUp,
                    0,
                    0,
                    null_mut(),
                );
            }
            0
        }
        O::ComboChange => {
            // SAFETY: p is a live UIComboBox*
            if !unsafe {
                ee_ui::controlobj::ee_ui_control_kind_virt(
                    ee_ui::direct::fields(p as *mut c_void),
                    p as *mut c_void,
                    ee_ui::controlobj::EeUiControlSlot::ChangeSelection,
                    0,
                )
            } {
                ee_ui::direct::combo_call(p as *mut c_void, ee_ui::comboobj::EeUiComboCall::ChangeSelection, 0, 0);
            }
            0
        }
        #[cfg(not(test))]
        O::FileComboSelect => {
            let mut w = ee_base::ustring::EeUWideStringObj::from_bytes(s.unwrap_or(&[]));
            // SAFETY: p is a live UIControl*
            let res = unsafe {
                sys::ee_screens_shell_op_at(
                    p as *const c_void,
                    crate::screens::shells_files::EE_SCREENS_SKOP_FILE_SELECT,
                    &w as *const _ as i64,
                    0,
                    null_mut(),
                )
            };
            // SAFETY: freeing our temporary UWideString
            unsafe { w.free() };
            res
        }
        O::ListCopyData => {
            ee_ui::direct::list_call(p as *mut c_void, ee_ui::listobj::EeUiListCall::CopyData, 0, 0);
            0
        }
        O::EditSetText => {
            let mut buf = s.unwrap_or(&[]).to_vec();
            buf.push(0);
            ee_ui::direct::edit_call(p as *mut c_void, ee_ui::editobj::EeUiEditCall::SetText, buf.as_ptr() as isize, 0);
            0
        }
        O::EditSetNumber => {
            let e = ee_ui::direct::find(ee_ui::direct::Kind::Edit, p as *mut c_void) as *const ee_ui::editobj::EeUiEdit;
            // SAFETY: p is a live UIEditBox*
            unsafe { ee_ui::editobj::ee_ui_edit_set_number(e, a[0] as c_ulong) };
            0
        }
        O::EdgeScrollEdges => {
            (p + core::mem::size_of::<crate::screens::actions::RustAction>() + core::mem::size_of::<Ge2DPoint>()) as i64
        }
        O::ClickSetMessage => {
            // SAFETY: p is a live EEARust*
            unsafe { (*crate::screens::actions::ga_fields(p)).mMessage = a[0] as *mut c_void };
            0
        }
        #[cfg(not(test))]
        O::LassoSelectInRectangle => {
            let r = ee_base::math::types::GeRectangle { bottom: f[3], left: f[0], right: f[2], top: f[1] };
            // SAFETY: p is a live EESEALasso*
            unsafe {
                sys::ee_screens_ga_select_in_rectangle(
                    crate::screens::actions::ga_fields(p).cast(),
                    &r as *const _ as *const c_void,
                );
            }
            0
        }
        O::SpecFOpen => {
            let mut mode = s.unwrap_or(&[]).to_vec();
            mode.push(0);
            // SAFETY: p is a live FSFileSpec*, mode is NUL-terminated
            unsafe {
                ee_base::fs::cppfile::ee_fs_file_fopen(p as *mut ee_base::fs::spec::EeFsSpec, mode.as_ptr().cast())
                    as i64
            }
        }
        O::SpecGets => {
            extern "C" {
                fn fgets(s: *mut std::ffi::c_char, n: core::ffi::c_int, stream: *mut c_void) -> *mut std::ffi::c_char;
            }
            // SAFETY: p is a live open FSFileSpec*, a[0] is buffer of size a[1]
            unsafe {
                let fp = (*(p as *const ee_base::fs::spec::EeFsSpec)).stream;
                fgets(a[0] as *mut std::ffi::c_char, a[1] as core::ffi::c_int, fp) as usize as i64
            }
        }
        O::SpecPuts => {
            extern "C" {
                fn fputs(s: *const std::ffi::c_char, stream: *mut c_void) -> core::ffi::c_int;
            }
            let mut buf = s.unwrap_or(&[]).to_vec();
            buf.push(0);
            // SAFETY: p is a live open FSFileSpec*, buf is NUL-terminated
            unsafe {
                let fp = (*(p as *const ee_base::fs::spec::EeFsSpec)).stream;
                fputs(buf.as_ptr().cast(), fp);
            }
            0
        }
        O::UiFormShellOf => form_shell_of(p),
        O::CivListReset => {
            ee_ui::direct::list_call(p as *mut c_void, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, 0, 0);
            0
        }
        O::ListAutoSelect => i64::from(
            ee_ui::direct::list_call(p as *mut c_void, ee_ui::listobj::EeUiListCall::AutoSelect, 0, 0).unwrap_or(0)
                != 0,
        ),
        O::ListSelectionIndex => {
            ee_ui::direct::list_call(p as *mut c_void, ee_ui::listobj::EeUiListCall::SelectionIndex, 0, 0).unwrap_or(0)
                as c_ulong as i64
        }
        O::ListCopiedHasSelection => i64::from(
            ee_ui::direct::list_call(p as *mut c_void, ee_ui::listobj::EeUiListCall::CopiedHasSelection, 0, 0)
                .unwrap_or(0)
                != 0,
        ),
        O::ListDrawCount => ee_ui::direct::list_call(p as *mut c_void, ee_ui::listobj::EeUiListCall::DrawCount, 0, 0)
            .unwrap_or(0) as c_ulong as i64,
        O::TextFgColor => {
            // SAFETY: p is a live GEText*
            unsafe {
                ee_render::ge::smallobj::ee_ge_text_color(
                    ee_render::ge::cppobj::plain::<ee_render::ge::smallobj::EeGeText>(p),
                    true,
                ) as usize as i64
            }
        }
        O::TextIsTransparent => {
            // SAFETY: p is a live GEText*
            i64::from(unsafe {
                ee_render::ge::smallobj::ee_ge_text_transparent(ee_render::ge::cppobj::plain::<
                    ee_render::ge::smallobj::EeGeText,
                >(p))
            })
        }
        O::TextFont => {
            // SAFETY: p is a live GEText*
            unsafe {
                ee_render::ge::smallobj::ee_ge_text_font(ee_render::ge::cppobj::plain::<
                    ee_render::ge::smallobj::EeGeText,
                >(p)) as usize as i64
            }
        }
        O::FontHeight => {
            // SAFETY: p is a live GEFont* (UReferenceCounter subclass)
            unsafe {
                ee_render::ge::smallobj::ee_ge_font_value(
                    ee_render::ge::cppobj::counted::<ee_render::ge::smallobj::EeGeFont>(p),
                    ee_render::ge::smallobj::EeGeFontValue::Height,
                ) as i64
            }
        }
        O::GeBitmapCorners => {
            // SAFETY: p is a live GEBitmap*, a[0] is four GEColor ([f32; 3]) values
            unsafe {
                let bmp = ee_render::ge::cppobj::counted::<ee_render::ge::bmpobj::EeGeBitmap>(p);
                let out = a[0] as *mut [f32; 3];
                ee_render::ge::bmpobj::ee_ge_bmp_quad(
                    bmp,
                    ee_render::ge::bmpobj::EeGeBmpQuadCall::Colors,
                    out.cast(),
                    out.add(1).cast(),
                    out.add(2).cast(),
                    out.add(3).cast(),
                );
            }
            0
        }
        O::GeBitmapTexture => {
            // SAFETY: p is a live GEBitmap*
            unsafe {
                let bmp = ee_render::ge::cppobj::counted::<ee_render::ge::bmpobj::EeGeBitmap>(p);
                ee_render::ge::bmpobj::ee_ge_bmp_texture(bmp, 0) as usize as i64
            }
        }
        O::PostAction => {
            // SAFETY: p is a live EEAction*
            unsafe { sys::ee_screens_actions_post(p as *mut c_void) };
            0
        }
        O::ViewportRect => {
            // SAFETY: gViewport is process-wide static storage
            unsafe {
                let v =
                    core::ptr::addr_of!(gc::global_objects::gViewport) as *const ee_render::geval::viewport::GeViewport;
                core::ptr::addr_of!((*v).view_rectangle) as usize as i64
            }
        }
        O::GhostSetPosition => {
            let off = core::mem::size_of_val(rec::ghost(p));
            // SAFETY: p is a live EEGhostUnit*; mTransformation immediately follows EeUnitsGhostFields
            unsafe {
                let t = (p + off) as *mut ee_base::math::types::GeTransformation;
                (*t).m[0][3] = f[0];
                (*t).m[1][3] = f[1];
                (*t).m[2][3] = f[2];
            }
            0
        }
        O::GhostSetTransformation => {
            let off = core::mem::size_of_val(rec::ghost(p));
            // SAFETY: p is a live EEGhostUnit*, a[0] is a live GETransformation*
            unsafe {
                let t = (p + off) as *mut ee_base::math::types::GeTransformation;
                *t = *(a[0] as *const ee_base::math::types::GeTransformation);
            }
            0
        }
        O::SpecNew => ee_base::fs::path_obj::spec_object_new() as usize as i64,
        O::SpecSetDirectoryStartup => {
            use ee_base::ustring::{ee_ustring_append_text, ee_ustring_assign, ee_ustring_startup_path};
            let mut sub = s.unwrap_or(&[]).to_vec();
            sub.push(0);
            // SAFETY: p is a live FSFileSpec*
            unsafe {
                let dir = (*(p as *mut ee_base::fs::spec::EeFsSpec)).directory.us();
                ee_ustring_assign(dir, (*ee_ustring_startup_path(true)).usc());
                ee_ustring_append_text(dir, sub.as_ptr().cast());
            }
            0
        }
        O::SpecSetFile => {
            gc::server_direct::file_set_file(p, s.unwrap_or(&[]));
            0
        }
        // SAFETY: p is a live FSFileSpec*
        O::SpecOpenWrite => unsafe { ee_base::fs::cppfile::file_open(p as *mut c_void, 2) as i64 },
        O::SpecWrite => {
            // SAFETY: p is a live FSFileSpec*, a[0..3] are buffer, length, out-written
            unsafe {
                ee_base::fs::cppfile::ee_fs_file_write(
                    p as *mut ee_base::fs::spec::EeFsSpec,
                    a[0] as *const u8,
                    a[1] as c_ulong,
                    a[2] as *mut c_ulong,
                ) as i64
            }
        }
        #[cfg(not(test))]
        O::CivTimer => crate::screens::civ_whole_ffi::ee_screens_cb_timer_expired() as i64,
        #[cfg(not(test))]
        O::CivSave => {
            let bytes = s.unwrap_or(&[]);
            // SAFETY: valid UTF-8 slice
            unsafe {
                crate::screens::civ_whole_ffi::ee_screens_cb_save_civilization(bytes.as_ptr(), bytes.len(), a[0] != 0)
                    as i64
            }
        }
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
            #[cfg(not(test))]
            {
                crate::screens::ui14a_direct::sh_paint_area(
                    p,
                    a[0] as c_long,
                    a[1] as c_long,
                    a[2] as c_long,
                    a[3] as c_long,
                )
            }
            #[cfg(test)]
            0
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
        O::TextText => {
            // SAFETY: p is a live GEText*
            unsafe {
                let s = ee_render::ge::smallobj::ee_ge_text_string(ee_render::ge::cppobj::plain::<
                    ee_render::ge::smallobj::EeGeText,
                >(p)) as *const ee_base::ustring::EeUWideStringObj;
                (*s).bytes().to_vec()
            }
        }
        O::StartupPath => {
            // SAFETY: static startup volume and directory strings
            unsafe {
                let vol = (*ee_base::ustring::ee_ustring_startup_path(false)).bytes();
                let dir = (*ee_base::ustring::ee_ustring_startup_path(true)).bytes();
                [vol, dir].concat()
            }
        }
        O::EditText => {
            let ptr = ee_ui::direct::edit_call(
                p as *mut c_void,
                ee_ui::editobj::EeUiEditCall::Line,
                a as c_ulong as isize,
                0,
            )
            .unwrap_or(0) as *const std::ffi::c_char;
            if ptr.is_null() {
                Vec::new()
            } else {
                // SAFETY: live C string returned by UIEditBox::GetText
                unsafe { std::ffi::CStr::from_ptr(ptr) }.to_bytes().to_vec()
            }
        }
        O::LabelText => {
            let mut f = [0f32; 4];
            let ptr = ee_ui::direct::label_call_f(
                p as *mut c_void,
                ee_ui::labelobj::EeUiLabelCall::Line,
                a as c_ulong as isize,
                0,
                &mut f,
            )
            .unwrap_or(0) as *const ee_base::ustring::EeUWideStringObj;
            if ptr.is_null() {
                Vec::new()
            } else {
                // SAFETY: live UWideString* returned by UITextLabel::GetText
                unsafe { (*ptr).bytes().to_vec() }
            }
        }
        O::UiFormTypeName => form_type_name(p).as_bytes().to_vec(),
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
