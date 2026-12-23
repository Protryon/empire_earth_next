//! UI-thread dispatch for game action IDs and owned lobby, minimap and simulation commands.

use crate::gamecpp::game_actions_cpp_host as game;
use crate::sim_world::ReleasedWorld;
use ee_sim::world::game_hooks::SharedWorld;

use crate::commands::game_actions_ffi::Preparation;
use crate::commands::queue::{Action, ActionHost, Actions, LobbyTransition, MinimapAction};

/// The UI thread's queue (one user interface).
static ACTIONS: Actions = Actions::new();

struct Host(Option<&'static crate::sim_world::WorldCell>);

impl ActionHost for Host {
    fn lobby(&mut self, action: LobbyTransition, sim_world: &ee_sim::World) {
        crate::lobby::shell::run_transition(action, sim_world);
    }

    fn minimap(&mut self, action: MinimapAction, session: &SharedWorld, sim_world: &mut ee_sim::World) {
        crate::commands::game_actions_ffi::run_minimap(self.0.expect("minimap session"), action, session, sim_world);
    }

    fn run(&mut self, action: Action, session: &SharedWorld, sim_world: &mut ee_sim::World) {
        game::with_fields(action, |r| {
            let told = crate::mods::editor::action_begins(r, sim_world);
            crate::commands::game_actions_ffi::run(self.0.expect("action session"), r, session, sim_world);
            if let Some(kind) = told {
                crate::mods::editor::action_ends(kind, sim_world);
            }
        })
        .expect("running an unavailable game action");
    }

    fn retain(&mut self, action: Action) {
        game::retain(action);
    }

    fn release(&mut self, action: Action, sim_world: &mut ee_sim::World) {
        game::release(action, sim_world);
    }

    fn with_batch(&mut self, run: impl FnOnce(&mut Self)) {
        crate::ui_host::ui_calls::with_action_batch(&mut crate::ui_host::game_cpp::Ffi, || run(self));
    }

    fn needs_preparation(&mut self, action: Action) -> bool {
        preparation(action).is_some()
    }

    fn prepare(&mut self, action: Action, world: &mut ReleasedWorld<'_>) {
        // the action's fields are free again before anything waits
        if let Some(preparation) = preparation(action) {
            preparation.run(self.0.expect("action session"), world);
        }
    }
}

fn preparation(action: Action) -> Option<Preparation> {
    game::with_fields(action, |r| Preparation::of(r)).flatten()
}

/// Queue an action with a reference independent of the posting thread.
pub fn post(action: Action) {
    ACTIONS.post(&mut Host(None), action);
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
pub(crate) fn process(
    owner: &'static crate::sim_world::WorldCell,
    session: &SharedWorld,
    world: &mut ReleasedWorld<'_>,
) {
    ACTIONS.process(&mut Host(Some(owner)), owner, session, world);
}

/// `EEUserInterface::ClearQueue`: releases every queued action.
pub fn clear(sim_world: &mut ee_sim::World) {
    ACTIONS.clear(&mut Host(None), sim_world);
}
