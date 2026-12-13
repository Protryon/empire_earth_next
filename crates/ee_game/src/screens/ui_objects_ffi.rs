//! UI thread registration, posting, and dispatch. The legacy pointer is
//! compared with the live owner and never dereferenced by the queue.
use core::ffi::c_void;
use std::sync::{atomic::Ordering, Arc};

use super::world_stack;
use ee_base::ts::{EeTsEvent, PlatHost, SCHEDULER};

use crate::screens::ui_objects::{self, EeScreensUserInterfaceFields};

fn registered(rec: *const EeScreensUserInterfaceFields) -> Option<Arc<EeScreensUserInterfaceFields>> {
    ui_objects::ui().filter(|owner| std::ptr::eq(Arc::as_ptr(owner), rec))
}

pub fn ee_screens_ui_construct() -> *mut EeScreensUserInterfaceFields {
    let thread = SCHEDULER.lookup(ee_base::ts::ee_ts_thread_current());
    let mut rec = ui_objects::construct(thread, ee_base::time::ee_time_get());
    rec.mMessageQueueDone = EeTsEvent::create(&PlatHost, true).ok();
    debug_assert!(rec.mMessageQueueDone.is_some(), "EEUserInterface.cpp line 177: CreateEvent");
    ui_objects::register_ui(rec)
}

pub fn ee_screens_ui_destroy(rec: *mut EeScreensUserInterfaceFields) {
    for queue in 0..3 {
        crate::screens::actions_ffi::ee_screens_actions_clear(queue);
    }
    ui_objects::forget_ui(rec);
}

/// # Safety
/// The event must be live for the reference increment and the form valid at delivery.
pub unsafe fn ee_screens_ui_post_event(
    rec: *const EeScreensUserInterfaceFields,
    event: *mut c_void,
    form: *mut c_void,
) -> i32 {
    let Some(ui) = registered(rec) else { return 0 };
    crate::screens::obj_direct::ref_reference(event as usize);
    ui.post(0x40e, event, form, true)
}

/// # Safety
/// The loaded object must be live for the reference increment.
pub unsafe fn ee_screens_ui_show_loaded(rec: *const EeScreensUserInterfaceFields, object: *mut c_void) {
    if let Some(ui) = registered(rec) {
        crate::screens::obj_direct::ref_reference(object as usize);
        ui.post(0x40c, object, core::ptr::null_mut(), true);
    }
}

/// `EEUserInterface::ResumeGraphics`: the graphics thread told to resume, then waited for (1 ms sleeps) until it
/// is not paused.
pub fn ee_screens_ui_resume_graphics() {
    crate::screens::gfx_direct::post_resume();
    while crate::screens::uit_direct::ui_graphics_paused() {
        ee_base::plat_core::time::PlatSleep(1);
    }
}

/// # Safety
/// Message-specific pointer payloads must stay live until the UI handles them.
pub unsafe fn ee_screens_ui_post(
    rec: *const EeScreensUserInterfaceFields,
    message: u32,
    p1: *mut c_void,
    p2: *mut c_void,
) -> i32 {
    registered(rec).map_or(0, |ui| ui.post(message, p1, p2, true))
}

/// # Safety
/// The sender must target the active UI session.
pub unsafe fn ee_screens_ui_post_icon_bar_once(rec: *mut EeScreensUserInterfaceFields) {
    if let Some(ui) = registered(rec).filter(|ui| ui_objects::icon_bar_once(ui)) {
        ui.post(ui_objects::EE_SCREENS_UI_POST_ICON_BAR, core::ptr::null_mut(), core::ptr::null_mut(), true);
    }
}

/// `EEUserInterface::SetLoadProgress(fraction)` (0x27965e): the percentage to the UI thread (0x40a); in a game of
/// several humans also `EEMLoadPercent(mLocalPlayer, percent)` at every new 20 percent step.
pub fn ee_screens_ui_set_load_progress(rec: &EeScreensUserInterfaceFields, fraction: f32) {
    const MSG_LOAD_PERCENT: u8 = 0x94;
    let (percent, step) = ui_objects::load_progress(fraction);
    if step && crate::screens::ui14a_direct::ui_humans() > 1 {
        use crate::screens::hud_sends::{long, send, Msg};
        send(&Msg {
            kind: MSG_LOAD_PERCENT,
            values: vec![long(rec.mLocalPlayer.load(Ordering::Acquire) as i64), long(percent as i64)],
        });
    }
    rec.post(
        ui_objects::EE_SCREENS_UI_POST_LOAD_PERCENT,
        core::ptr::with_exposed_provenance_mut::<c_void>(percent as usize),
        core::ptr::null_mut(),
        true,
    );
}

/// `EEUIManager`'s constructor's stores (`EE_SCREENS_UM_OP_FORMS`), on the registered record.
pub(crate) fn manager_forms() {
    if let Some(m) = ui_objects::manager() {
        let main_game = world_stack::form_by_id(crate::iced_ui::FORM_MAIN_GAME);
        // SAFETY: the live manager's record; no call out while the reference lives
        ui_objects::set_forms(unsafe { &mut *m }, main_game);
    }
}

/// The UI thread loop's ops (`ee_screenscpp_ui_game`, `EE_SCREENS_UG_OP_*`) on the UI object, its thread's queue
/// and the manager's record; None for the C++'s.
pub(crate) fn ui_game(ui: *mut c_void, op: u32, a: i64, b: i64, c: i64) -> Option<i64> {
    use crate::screens::ui_game::*;
    Some(match op {
        EE_SCREENS_UG_OP_QUITTING => registered(ui.cast()).is_none_or(|r| r.mIsQuitting.load(Ordering::Acquire)) as i64,
        EE_SCREENS_UG_OP_UPDATING => {
            registered(ui.cast()).is_some_and(|r| r.mIsUpdating.load(Ordering::Acquire) != 0) as i64
        }
        EE_SCREENS_UG_OP_QUEUE_LOCK => {
            if let Some(rec) = registered(ui.cast()) {
                if let Some(thread) = &rec.mThread {
                    let lock = thread.message_lock();
                    if a != 0 {
                        lock.enter(&PlatHost)
                    } else {
                        lock.leave(&PlatHost)
                    }
                }
            }
            0
        }
        EE_SCREENS_UG_OP_HANDLE => {
            crate::screens::ui_thread_ffi::ee_screens_ui_message(ui, a as u32, b, c);
            0
        }
        EE_SCREENS_UG_OP_TIME => ee_base::time::ee_time_get() as i64,
        EE_SCREENS_UG_OP_SLEEP => {
            ee_base::plat_core::time::PlatSleep(a as u32);
            0
        }
        EE_SCREENS_UG_OP_THREAD_NAME => 0,
        EE_SCREENS_UG_OP_ACTIONS_CLEAR => {
            crate::screens::actions_ffi::ee_screens_actions_clear(a as u32);
            0
        }
        EE_SCREENS_UG_OP_B13D_OFF => {
            if let Some(m) = ui_objects::manager() {
                // SAFETY: the live manager's record
                unsafe { (*m).mB13D = false };
            }
            0
        }
        EE_SCREENS_UG_OP_NOT_MAIN => (world_stack::current_form_ptr() != ui_objects::main_game_form()) as i64,
        EE_SCREENS_UG_OP_SWAP_MAIN | EE_SCREENS_UG_OP_SWAP_EDITOR => {
            let form =
                if op == EE_SCREENS_UG_OP_SWAP_MAIN { ui_objects::main_game_form() } else { ui_objects::editor_form() };
            crate::iced_ui::swap_toolkit_form(form);
            0
        }
        _ => return None,
    })
}

/// The UI thread messages' ops (`ee_screenscpp_ui_message`, `EE_SCREENS_UI_OP_*`) on the UI object, the records
/// and the UI thread's own Rust; None for the C++'s.
pub(crate) fn ui_message(ui: *mut c_void, op: u32, a: i64, b: i64, c: i64) -> Option<i64> {
    use crate::screens::ui_game::*;
    use crate::screens::ui_game_ffi::ee_screens_ui_member;
    use crate::screens::ui_thread::*;

    Some(match op {
        EE_SCREENS_UI_OP_MAIN_FORM => ui_objects::main_game_form() as i64,
        EE_SCREENS_UI_OP_EDITOR_FORM => ui_objects::editor_form() as i64,
        EE_SCREENS_UI_OP_SET_UPDATING => {
            if let Some(rec) = registered(ui.cast()) {
                rec.mIsUpdating.store(a as u8, Ordering::Release);
            }
            0
        }
        EE_SCREENS_UI_OP_SET_QUITTING => {
            if let Some(rec) = registered(ui.cast()) {
                rec.mIsQuitting.store(true, Ordering::Release);
            }
            0
        }
        EE_SCREENS_UI_OP_SLEEP => {
            ee_base::plat_core::time::PlatSleep(1);
            0
        }
        EE_SCREENS_UI_OP_QUEUE_DONE => {
            if let Some(rec) = registered(ui.cast()) {
                if let Some(event) = &rec.mMessageQueueDone {
                    event.set(&PlatHost);
                }
            }
            0
        }
        EE_SCREENS_UI_OP_REFRESH_GROUP => {
            if let Some(r) = crate::screens::main_form_fields::record(ui_objects::main_game_form()) {
                // SAFETY: the main game form's live record
                unsafe { (*r).mRefreshGroup = true };
            }
            0
        }
        EE_SCREENS_UI_OP_LOAD_SAVED_GAME => {
            crate::screens::ui_game_ffi::ee_screens_ui_load_saved_game(ui, a as *mut c_void);
            0
        }
        EE_SCREENS_UI_OP_SAVE_AND_TEST => {
            crate::screens::ui_game_ffi::ee_screens_ui_save_and_test_scenario(ui);
            0
        }
        EE_SCREENS_UI_OP_TEST_SCENARIO => {
            crate::screens::ui_game_ffi::ee_screens_ui_test_scenario(ui);
            0
        }
        EE_SCREENS_UI_OP_CLOSE_EDITOR => {
            ee_screens_ui_member(ui, EE_SCREENS_UG_DO_CLOSE_EDITOR, 0, 0, 0);
            0
        }
        EE_SCREENS_UI_OP_ENTER_EDITOR => {
            ee_screens_ui_member(ui, EE_SCREENS_UG_DO_ENTER_EDITOR, (a != 0) as i64, 0, 0);
            0
        }
        EE_SCREENS_UI_OP_CANCEL_GAME => {
            ee_screens_ui_member(ui, EE_SCREENS_UG_DO_CANCEL_GAME, 0, 0, 0);
            0
        }
        EE_SCREENS_UI_OP_LOAD_FROM_EDITOR => {
            ee_screens_ui_member(ui, EE_SCREENS_UG_DO_LOAD_FROM_EDITOR, 0, 0, 0);
            0
        }
        EE_SCREENS_UI_OP_RESTART => {
            ee_screens_ui_member(ui, EE_SCREENS_UG_DO_RESTART, 0, 0, 0);
            0
        }
        EE_SCREENS_UI_OP_CIV_BUILDER => {
            // (STAND-IN, owner 2026-11-01: the flag is the low byte of the raw dword 0x278b46 pushes)
            let shown = c != 0;
            let (x, y) = if shown { (0, 0) } else { (a, b as u8 as i64) };
            ee_screens_ui_member(ui, EE_SCREENS_UG_DO_CIV_BUILDER, x, y, shown as i64);
            0
        }
        EE_SCREENS_UI_OP_LAG => {
            crate::screens::ui_game_ffi::ee_screens_ui_show_lag_status(a as u32, b != 0);
            0
        }
        EE_SCREENS_UI_OP_LOBBY => {
            use crate::screens::lobby_form_ffi as lobby;
            let _world = crate::gamecpp::WorldReadGuard::acquire();
            match a {
                0 => lobby::ee_screens_lobby_update_player(b as _, c as _),
                1 => lobby::ee_screens_lobby_update_game_options(),
                2 => lobby::ee_screens_lobby_show_transfer_progress(b as u8, c as u8),
                _ => lobby::ee_screens_lobby_update_form(),
            }
            0
        }
        _ => return None,
    })
}

/// The window events' ops (`ee_screenscpp_ui_event`, `EE_SCREENS_UI_EV_*`) on the UI object and the manager;
/// None for the C++'s.
pub(crate) fn ui_event(op: u32, a: i64) -> Option<i64> {
    use crate::screens::ui_thread::*;
    Some(match op {
        EE_SCREENS_UI_EV_HAS if a == EE_SCREENS_UI_GLOBAL_USER_INTERFACE => ui_objects::ui().is_some() as i64,
        EE_SCREENS_UI_EV_QUITTING => ui_objects::ui().is_some_and(|u| u.mIsQuitting.load(Ordering::Acquire)) as i64,
        EE_SCREENS_UI_EV_POST_QUIT => {
            if let Some(u) = ui_objects::ui() {
                u.post(0x12, core::ptr::null_mut(), core::ptr::null_mut(), false);
            }
            0
        }
        EE_SCREENS_UI_EV_SLEEP => {
            ee_base::plat_core::time::PlatSleep(1);
            0
        }
        _ => return None,
    })
}

/// `gUserInterface`'s post of `message` with no parameters, when there is the UI object.
pub(crate) fn post_if_ui(message: u32) {
    ui_post(message, core::ptr::null_mut(), core::ptr::null_mut());
}

use ui_objects::ui_post;

/// The screens' ops (`EEScreens.cpp`'s `ee_screenscpp_call`) that post to the UI thread or read and write the two
/// records; None for the C++'s.
pub(crate) fn screens(op: u32, a: u32, b: u32) -> Option<u32> {
    use crate::screens::ui_thread::EE_SCREENS_UI_MSG_SCREEN_REQUEST;
    use crate::screens::{chat::*, main_game::*, main_game_options::*, menus::*, save_load::*, scenario_screens::*};
    use crate::screens::{settings_form::*, splash::*};
    let null = core::ptr::null_mut();
    let by_id = world_stack::form_by_id;
    Some(match op {
        // (a model-backed screen has no form: its request waits on the screen stack's queue, iced_ui::nav)
        EE_SCREENS_OP_SWITCH => {
            if crate::iced_ui::request_screen(a, false) {
                ui_post(EE_SCREENS_UI_MSG_SCREEN_REQUEST, null, null);
            } else {
                ui_post(0x414, by_id(a), null);
            }
            0
        }
        // the lobby's form is model-backed: its own posted event opens it (its model reset, its open event run)
        EE_SCREENS_OP_OPEN_FORM if a == crate::screens::lobby_form::LE_FORM_LOBBY => {
            crate::screens::lobby_form_ffi::post_open();
            0
        }
        EE_SCREENS_OP_OPEN_FORM => {
            if crate::iced_ui::request_screen(a, true) {
                ui_post(EE_SCREENS_UI_MSG_SCREEN_REQUEST, null, null) as u32
            } else {
                ui_post(0x40d, by_id(a), null) as u32
            }
        }
        EE_SCREENS_OP_CLOSE_FORM => ui_post(0x419, null, null) as u32,
        EE_SCREENS_GAME_CH_CLOSE => ui_post(0x419, ui_objects::main_game_form(), null) as u32,
        EE_SCREENS_OP_OPEN_MAIN_GAME_FORM => {
            ui_post(0x40d, ui_objects::main_game_form(), null);
            0
        }
        EE_SCREENS_OP_DISPLAY_CHANGED => {
            ui_post(0x429, null, null);
            0
        }
        EE_SCREENS_GAME_CHANGE_RASTERIZER => {
            ui_post(0x41e, a as i32 as isize as *mut c_void, b as i32 as isize as *mut c_void);
            0
        }
        EE_SCREENS_GAME_QUIT => {
            ui_post(0x401, null, null);
            0
        }
        EE_SCREENS_GAME_GO_RESTART => {
            ui_post(0x428, null, null);
            0
        }
        EE_SCREENS_GAME_MG_CIV_BUILDER => ui_post(0x41f, null, null) as u32,
        // (the main game form's empty FnE123D)
        EE_SCREENS_GAME_MG_REFRESH_FORM => 0,
        EE_SCREENS_OP_SLEEP => {
            ee_base::plat_core::time::PlatSleep(a);
            0
        }
        EE_SCREENS_GAME_EDITOR_MODE_OFF => {
            if let Some(r) = ui_objects::manager() {
                // SAFETY: the live manager's record
                unsafe { (*r).mInScenarioEditor = false };
            }
            0
        }
        EE_SCREENS_GAME_IN_EDITOR => ui_objects::in_scenario_editor() as u32,
        EE_SCREENS_GAME_SS_LOCAL => {
            if let Some(u) = ui_objects::ui() {
                u.mLocalPlayer.store(a as i32, Ordering::Release);
            }
            0
        }
        _ => return None,
    })
}
