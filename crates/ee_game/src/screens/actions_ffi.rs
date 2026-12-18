//! UI-thread dispatch for game action IDs and owned lobby, minimap and simulation commands.

use crate::gamecpp::game_actions_cpp_host as game;
use ee_sim::world::game_hooks::SharedWorld;

use crate::screens::actions::{Action, ActionHost, Actions, LobbyTransition, MinimapAction, Queue};

/// The UI thread's queues (one user interface).
static ACTIONS: Actions = Actions::new();

struct Host(Option<&'static crate::sim_world::WorldCell>);

impl ActionHost for Host {
    fn lobby(&mut self, action: LobbyTransition, sim_world: &ee_sim::World) {
        crate::lobby::shell::run_transition(action, sim_world);
    }

    fn minimap(&mut self, action: MinimapAction, session: &SharedWorld, sim_world: &mut ee_sim::World) {
        crate::screens::game_actions_ffi::run_minimap(self.0.expect("minimap session"), action, session, sim_world);
    }

    fn run(&mut self, action: Action, session: &SharedWorld, sim_world: &mut ee_sim::World) {
        game::with_fields(action, |r| {
            crate::screens::game_actions_ffi::ee_screens_ga_run(self.0.expect("action session"), r, session, sim_world)
        })
        .expect("running an unavailable game action");
    }

    fn call(&mut self, op: u32, action: Action, sim_world: &mut ee_sim::World) -> u32 {
        if let Some(r) = crate::screens::ui_calls::action(&mut crate::screens::game_cpp::Ffi, op) {
            return r;
        }
        use crate::screens::actions::{
            EE_SCREENS_ACTION_DEREFERENCE, EE_SCREENS_ACTION_REFERENCE, EE_SCREENS_ACTION_UNDO,
            EE_SCREENS_ACTION_UNDOABLE,
        };
        match op {
            EE_SCREENS_ACTION_REFERENCE => game::retain(action),
            EE_SCREENS_ACTION_DEREFERENCE => game::release(action, sim_world),
            // Game actions are constructed non-undoable. Editor undo and redo
            // commands are separate queued actions, never history entries.
            EE_SCREENS_ACTION_UNDO | EE_SCREENS_ACTION_UNDOABLE => {}
            _ => {}
        }
        0
    }
}

/// Queue an action with a reference independent of the posting thread.
pub fn ee_screens_actions_post(action: usize, sim_world: &mut ee_sim::World) {
    ACTIONS.post(&mut Host(None), action, sim_world);
}

pub(crate) fn post_owned(action: crate::gamecpp::game_actions_cpp_host::GameAction) {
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
pub fn ee_screens_actions_process(
    owner: &'static crate::sim_world::WorldCell,
    session: &SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    ACTIONS.process(&mut Host(Some(owner)), owner, session, sim_world);
}

/// `EEUserInterface::Undo`: 0, or 7 when there is nothing to undo.
pub fn ee_screens_actions_undo(sim_world: &mut ee_sim::World) -> i32 {
    ACTIONS.undo(&mut Host(None), sim_world)
}

/// `EEUserInterface::Redo`: 0, or 7 when there is nothing to redo.
pub fn ee_screens_actions_redo(
    owner: &'static crate::sim_world::WorldCell,
    session: &SharedWorld,
    sim_world: &mut ee_sim::World,
) -> i32 {
    ACTIONS.redo(&mut Host(Some(owner)), session, sim_world)
}

/// `EEUserInterface::ClearQueue`: releases every action of a queue (0 the action queue, 1 the undo list, 2 the redo
/// list).
pub fn ee_screens_actions_clear(queue: u32, sim_world: &mut ee_sim::World) {
    let queue = match queue {
        0 => Queue::Actions,
        1 => Queue::Undo,
        _ => Queue::Redo,
    };
    ACTIONS.clear(&mut Host(None), queue, sim_world);
}
