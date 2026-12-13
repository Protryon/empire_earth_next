//! `extern "C"` for the UI thread's action queues (`actions.rs`): `EEUserInterface`'s `PostAction`,
//! `ProcessActions`, `Undo`, `Redo` and the queues' clears call these; the host is `ee_screenscpp_action`
//! (`User Interface Thread/EEUserInterface.cpp`).

use core::ffi::c_void;

use crate::screens::actions::{Action, ActionHost, Actions, LobbyTransition, MinimapAction, Queue, RustAction};

/// The UI thread's queues (one user interface).
static ACTIONS: Actions = Actions::new();

struct Host;

impl ActionHost for Host {
    fn lobby(&mut self, action: LobbyTransition) {
        crate::won_glue::run_lobby_transition(action);
    }

    fn minimap(&mut self, action: MinimapAction) {
        crate::screens::game_actions_ffi::run_minimap(action);
    }

    fn call(&mut self, op: u32, action: Action) -> u32 {
        if let Some(r) = crate::screens::ui_calls::action(&mut crate::screens::game_cpp::Ffi, op) {
            return r;
        }
        use crate::screens::actions::{
            EE_SCREENS_ACTION_DEREFERENCE, EE_SCREENS_ACTION_REFERENCE, EE_SCREENS_ACTION_RUN, EE_SCREENS_ACTION_UNDO,
            EE_SCREENS_ACTION_UNDOABLE,
        };
        let a = action as *mut RustAction;
        // SAFETY: the queue retains a live Rust action across each call. Lobby,
        // minimap and editor driver commands are distinct, owned queue entries.
        unsafe {
            match op {
                EE_SCREENS_ACTION_REFERENCE => crate::screens::obj_direct::ref_reference(a as usize),
                EE_SCREENS_ACTION_DEREFERENCE => crate::screens::obj_direct::ref_release(a as usize),
                EE_SCREENS_ACTION_RUN => {
                    assert_eq!((*a).action.class, 0, "unexpected action class");
                    crate::screens::game_actions_ffi::ee_screens_ga_run(&mut (*a).fields);
                }
                // (+0x08, the undo: empty in every action)
                EE_SCREENS_ACTION_UNDO => {}
                EE_SCREENS_ACTION_UNDOABLE => return u32::from((*a).action.is_undoable),
                _ => {}
            }
        }
        0
    }
}

/// `EEUserInterface::PostAction`: queues the action (`EEAction*`) with a reference of its own.
pub fn ee_screens_actions_post(action: *mut c_void) {
    ACTIONS.post(&mut Host, action as Action);
}

pub(crate) fn post_owned(action: crate::gamecpp::OwnedPtr) {
    ACTIONS.post_owned(action);
}

pub(crate) fn post_sim(action: crate::sim_driver::sed_run::Act) {
    ACTIONS.post_sim(action);
}

pub(crate) fn post_lobby(action: LobbyTransition) {
    ACTIONS.post_lobby(action);
}

pub(crate) fn post_minimap(action: MinimapAction) {
    ACTIONS.post_minimap(action);
}

/// `EEUserInterface::ProcessActions`: runs the queued actions under the UI copy lock and the world's write lock.
pub fn ee_screens_actions_process() {
    ACTIONS.process(&mut Host);
}

/// `EEUserInterface::Undo`: 0, or 7 when there is nothing to undo.
pub fn ee_screens_actions_undo() -> i32 {
    ACTIONS.undo(&mut Host)
}

/// `EEUserInterface::Redo`: 0, or 7 when there is nothing to redo.
pub fn ee_screens_actions_redo() -> i32 {
    ACTIONS.redo(&mut Host)
}

/// `EEUserInterface::ClearQueue`: releases every action of a queue (0 the action queue, 1 the undo list, 2 the redo
/// list).
pub fn ee_screens_actions_clear(queue: u32) {
    let queue = match queue {
        0 => Queue::Actions,
        1 => Queue::Undo,
        _ => Queue::Redo,
    };
    ACTIONS.clear(&mut Host, queue);
}
