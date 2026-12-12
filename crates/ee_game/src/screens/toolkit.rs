//! Operations on forms, groups and events shared by the screens.
//! Individual controls and their triggers are owned by the screen models.

// `c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the ops' `u32` stay
#![allow(clippy::unnecessary_cast)]

use core::ffi::c_void;
use std::sync::Mutex;

use ee_ui::direct::{self, Cpp};
use ee_ui::formobj::EeUiFormCall;
use ee_ui::groupobj::EeUiEntityGroupCall;
use ee_ui::managerobj::EeUiManagerCall;

use crate::screens::camera::{
    EE_SCREENS_CAM_GRAB_EDITOR, EE_SCREENS_CAM_GRAB_MAIN, EE_SCREENS_OP_CAM_GRAB_BEGIN, EE_SCREENS_OP_CAM_GRAB_END,
};
use crate::screens::chat::*;
use crate::screens::main_game_options::{EE_SCREENS_OP_GO_HOT_KEY, EE_SCREENS_OP_GO_REMOVE_HOT_KEYS};
use crate::screens::menus::*;
use crate::screens::save_load::{EE_SCREENS_OP_CURRENT_FORM_IS, EE_SCREENS_OP_SWAP_FORM};
use crate::screens::scenario_screens::{EE_SCREENS_OP_ADD_TRIGGER, EE_SCREENS_OP_TAB_STOP};
use crate::screens::settings_form::*;

/// `kKeyNone` (rust/base/lle_enums.h): no key, no modifier.
const KEY_NONE: u64 = 0x7fff;
/// `kUIEventFormOpen`, `kUIEventFormClose`, `kUIEventMouseMove`, the keyboard-captured event: `UIForm::SetEvent`'s
/// indices.
const FORM_EVENT_OPEN: isize = 0;
const FORM_EVENT_CLOSE: isize = 1;
const FORM_EVENT_MOUSE_MOVE: isize = 11;
const FORM_EVENT_KEYBOARD: isize = 16;

// ---- the screens' events (`EEScreenEvent`s: C++ objects, made and released by the host's one helper)

#[cfg(not(test))]
fn event_op(op: u32, event: Cpp, code: u32) -> Cpp {
    match op {
        0 => {
            return crate::screens::cpp_events::screen_event(code, 0, 0);
        }
        1 => crate::screens::obj_direct::ref_reference(event as usize),
        _ => crate::screens::obj_direct::ref_release(event as usize),
    }
    core::ptr::null_mut()
}
#[cfg(test)]
fn event_op(op: u32, event: Cpp, code: u32) -> Cpp {
    tests::event_op(op, event, code)
}

/// `EECreateScreenEvent(code)`: a new event, NULL for code 0.
fn new_event(code: u32) -> Cpp {
    event_op(0, core::ptr::null_mut(), code)
}
fn reference(event: Cpp) {
    event_op(1, event, 0);
}
fn dereference(event: Cpp) {
    event_op(2, event, 0);
}

/// `UIForm::AddHotKey(key, m1, m2, m3, just pressed, pressed, just unpressed, double pressed, 0, false)` (`UIForm.cpp`'s
/// three calls; the keys packed 16 bits each, a code past 0xffff as 0xffff). The form keeps the events' references.
fn add_hot_key(form: Cpp, keys: [u64; 4], events: [Cpp; 4]) {
    let [key, first, second, third] = keys.map(|code| u32::try_from(code).unwrap_or(u32::MAX));
    let packed = ee_ui::lle_form::ee_ui_form_pack_keys(key, first, second, third);
    direct::form_call(form, EeUiFormCall::AddHotKeyEvents, events[0] as isize, events[1] as isize);
    direct::form_call(form, EeUiFormCall::AddHotKeyEvents2, events[2] as isize, events[3] as isize);
    direct::form_call(form, EeUiFormCall::AddHotKeyBuild, packed, 0);
}

/// A new event set as one of the form's events (`SetEvent(index, event)`), then released: the form holds it.
fn set_form_event(form: Cpp, index: isize, code: u32) {
    let event = new_event(code);
    direct::form_call(form, EeUiFormCall::SetEvent, index, event as isize);
    if !event.is_null() {
        dereference(event);
    }
}

/// The camera grabs' saved mouse move events (`sGrabSaved`: the main game form's, the editor's).
static GRAB_SAVED: Mutex<[usize; 2]> = Mutex::new([0; 2]);

/// `EEReleaseGrabScroll`'s first step: the mouse move event the form's grab saved, released.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn release_grab(form: u32) {
    let saved = GRAB_SAVED.lock().unwrap_or_else(|e| e.into_inner()).get_mut(form as usize).map(core::mem::take);
    if let Some(saved) = saved.filter(|&s| s != 0) {
        dereference(saved as Cpp);
    }
}

/// The event group: the ops that make an event and hand it to a form, a control, a hot key or the manager.
fn event_group(form: Cpp, op: u32, a: u32, b: u32, c: u32, d: u32) -> Option<u32> {
    match op {
        // The settings form's open event belongs to its model.
        #[cfg(not(test))]
        EE_SCREENS_OP_OPEN_EVENT if a == crate::iced_ui::FORM_SETTINGS => {
            crate::screens::settings_form_ffi::set_open_event(b);
        }
        // and the load screen's (form 4, model-backed: the lobby's load screens set its open event; the screen stack
        // runs it at the push)
        EE_SCREENS_OP_OPEN_EVENT if a == crate::iced_ui::FORM_IN_GAME_LOAD => {
            crate::iced_ui::set_nav_open_event(a, b);
        }
        // Other model-backed screens have fixed lifecycle handlers in navigation (e.g. Single Player and
        // Campaign). There is no toolkit form to hold an event or release it at close.
        EE_SCREENS_OP_OPEN_EVENT | EE_SCREENS_OP_CLOSE_EVENT if !crate::iced_ui::creates_toolkit_form(a) => {}
        EE_SCREENS_OP_OPEN_EVENT | EE_SCREENS_OP_CLOSE_EVENT => {
            let index = if op == EE_SCREENS_OP_OPEN_EVENT { FORM_EVENT_OPEN } else { FORM_EVENT_CLOSE };
            set_form_event(form_by_id(form, a), index, b);
        }
        EE_SCREENS_OP_HOT_KEY => {
            // the settings' hot keys: the event fires on the key's release
            let event = new_event(d);
            let none = core::ptr::null_mut();
            add_hot_key(form, [a as u64, b as u64, c as u64, KEY_NONE], [none, none, event, none]);
        }
        EE_SCREENS_OP_CH_HOT_KEY => {
            let event = new_event(c);
            let none = core::ptr::null_mut();
            add_hot_key(form, [a as u64, b as u64, KEY_NONE, KEY_NONE], [event, none, none, none]);
        }
        EE_SCREENS_OP_GO_HOT_KEY => {
            let event = new_event(b);
            let none = core::ptr::null_mut();
            add_hot_key(form, [a as u64, KEY_NONE, KEY_NONE, KEY_NONE], [event, none, none, none]);
        }
        EE_SCREENS_OP_CH_KEYBOARD_EVENT => set_form_event(form, FORM_EVENT_KEYBOARD, a),
        EE_SCREENS_OP_CAM_GRAB_BEGIN => {
            // the form's mouse move event saved; the grab its mouse move event while the button is down
            let saved = direct::form_call(form, EeUiFormCall::Event, FORM_EVENT_MOUSE_MOVE, 0) as Cpp;
            if let Some(slot) = GRAB_SAVED.lock().unwrap_or_else(|e| e.into_inner()).get_mut(a as usize) {
                *slot = saved as usize;
            }
            if !saved.is_null() {
                reference(saved);
            }
            set_form_event(
                form,
                FORM_EVENT_MOUSE_MOVE,
                if a != 0 { EE_SCREENS_CAM_GRAB_EDITOR } else { EE_SCREENS_CAM_GRAB_MAIN },
            );
        }
        EE_SCREENS_OP_CAM_GRAB_END => {
            let saved =
                GRAB_SAVED.lock().unwrap_or_else(|e| e.into_inner()).get(a as usize).copied().unwrap_or(0) as Cpp;
            direct::form_call(form, EeUiFormCall::SetEvent, FORM_EVENT_MOUSE_MOVE, saved as isize);
            if !saved.is_null() {
                dereference(saved);
                if let Some(slot) = GRAB_SAVED.lock().unwrap_or_else(|e| e.into_inner()).get_mut(a as usize) {
                    *slot = 0;
                }
            }
        }
        EE_SCREENS_OP_ADD_TRIGGER => {
            let event = new_event(a);
            direct::manager_call(mgr(form), EeUiManagerCall::AddEventToTrigger, event as isize, form as isize, 0);
            if !event.is_null() {
                dereference(event);
            }
        }
        _ => return None,
    }
    Some(0)
}

fn mgr(form: Cpp) -> Cpp {
    direct::manager_of(form)
}

fn form_by_id(form: Cpp, id: u32) -> Cpp {
    direct::form_by_id(mgr(form), id as u32)
}

/// Returns `None` for operations handled outside the form toolkit.
pub(crate) fn op(form: *mut c_void, _entity: *mut c_void, op: u32, a: u32, b: u32, c: u32, d: u32) -> Option<u32> {
    direct::check_op("op", op);
    if let Some(r) = crate::screens::hud_direct::main_game(form, op, a) {
        return Some(r);
    }
    if let Some(r) = event_group(form, op, a, b, c, d) {
        return Some(r);
    }
    let r = match op {
        // ---- the manager's
        // ---- (a model-backed screen has no form: it is pushed on, popped from and found on the screen stack,
        // iced_ui::nav)
        EE_SCREENS_OP_PUSH => {
            if !crate::iced_ui::nav_push(a) {
                let m = mgr(form);
                if let Some(m) = direct::manager(m) {
                    m.push(m.form_by_id(a));
                }
            }
            0
        }
        EE_SCREENS_OP_POP => {
            if !crate::iced_ui::nav_pop() {
                if let Some(m) = direct::manager(mgr(form)) {
                    m.pop();
                }
            }
            0
        }
        EE_SCREENS_OP_SWAP_FORM => {
            let m = mgr(form);
            if crate::iced_ui::nav_pop_swapped() {
                // the top screen of all was a model-backed one: it goes, and `a` comes over the toolkit's top
                if !crate::iced_ui::nav_push(a) {
                    if let Some(m) = direct::manager(m) {
                        m.push(m.form_by_id(a));
                    }
                }
            } else if crate::iced_ui::creates_toolkit_form(a) {
                if let Some(m) = direct::manager(m) {
                    m.swap(m.form_by_id(a));
                }
            } else {
                if let Some(m) = direct::manager(m) {
                    m.pop();
                }
                crate::iced_ui::nav_push(a);
            }
            0
        }
        EE_SCREENS_OP_CURRENT_FORM_IS => match crate::iced_ui::nav_top_form() {
            Some(top) => (top == a) as u32,
            // An empty manager and a model-backed form both have null toolkit handles. Only navigation
            // can establish that the model is current.
            None if !crate::iced_ui::creates_toolkit_form(a) => 0,
            None => {
                let m = mgr(form);
                let current = direct::manager_current_form(m);
                (current == direct::form_by_id(m, a)) as u32
            }
        },
        // ---- the form's
        EE_SCREENS_OP_GROUP => {
            let target = if c != 0 { form_by_id(form, c - 1) } else { form };
            let group = direct::form_call(target, EeUiFormCall::EntityGroup, a as isize, 0) as Cpp;
            let call = if b != 0 { EeUiEntityGroupCall::Enable } else { EeUiEntityGroupCall::Disable };
            direct::group_call(group, call, 0);
            0
        }
        EE_SCREENS_OP_TAB_STOP | EE_SCREENS_OP_CH_TAB_STOP => {
            direct::form_call(form, EeUiFormCall::SetTabStop, a as isize, 0);
            0
        }
        EE_SCREENS_OP_CH_KEYBOARD_CAPTURED => {
            (direct::form_call(form, EeUiFormCall::KeyboardCaptured, 0, 0) != 0) as u32
        }
        EE_SCREENS_OP_GO_REMOVE_HOT_KEYS => {
            direct::form_call(form, EeUiFormCall::RemoveAllHotKeys, 0, 0);
            0
        }
        _ => return None,
    };
    Some(r)
}

#[cfg(test)]
#[path = "toolkit_tests.rs"]
mod tests;
