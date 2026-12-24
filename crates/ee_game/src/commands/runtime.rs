//! UI-thread dispatch of the queued game actions and the lobby, minimap and simulation commands.

use crate::gamecpp::game_actions_cpp_host::GameAction;
use crate::sim_world::ReleasedWorld;
use ee_sim::world::game_hooks::SharedWorld;

use crate::commands::game_actions_ffi::Preparation;
use crate::commands::queue::{ActionHost, Actions, LobbyTransition, MinimapAction};

/// The UI thread's queue (one user interface). Its lock stays: every thread posts here, and it is held for one push or
/// pop, never while an action runs.
static ACTIONS: Actions<GameAction> = Actions::new();

struct Host(Option<&'static crate::sim_world::WorldCell>);

impl ActionHost for Host {
    type Action = GameAction;

    fn lobby(&mut self, action: LobbyTransition, sim_world: &ee_sim::World) {
        crate::lobby::shell::run_transition(action, sim_world);
    }

    fn minimap(&mut self, action: MinimapAction, session: &SharedWorld, sim_world: &mut ee_sim::World) {
        crate::commands::game_actions_ffi::run_minimap(self.0.expect("minimap session"), action, session, sim_world);
    }

    fn run(&mut self, action: &mut GameAction, session: &SharedWorld, sim_world: &mut ee_sim::World) {
        let told = crate::mods::editor::action_begins(action, sim_world);
        crate::commands::game_actions_ffi::run(self.0.expect("action session"), action, session, sim_world);
        if let Some(kind) = told {
            crate::mods::editor::action_ends(kind, sim_world);
        }
    }

    fn finish(&mut self, action: GameAction, sim_world: &mut ee_sim::World) {
        action.finish(sim_world);
    }

    fn with_batch(&mut self, run: impl FnOnce(&mut Self)) {
        crate::ui_host::ui_calls::with_action_batch(&mut crate::ui_host::game_cpp::Ffi, || run(self));
    }

    fn needs_preparation(&mut self, action: &GameAction) -> bool {
        Preparation::of(action).is_some()
    }

    fn prepare(&mut self, action: &GameAction, world: &mut ReleasedWorld<'_>) {
        if let Some(preparation) = Preparation::of(action) {
            preparation.run(self.0.expect("action session"), world);
        }
    }
}

/// Give an action to the queue, from any thread.
pub(crate) fn post(action: GameAction) {
    ACTIONS.post(action);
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

/// `EEUserInterface::ProcessActions`: runs the queued actions under the world's write lock.
pub(crate) fn process(
    owner: &'static crate::sim_world::WorldCell,
    session: &SharedWorld,
    world: &mut ReleasedWorld<'_>,
) {
    ACTIONS.process(&mut Host(Some(owner)), owner, session, world);
}

/// `EEUserInterface::ClearQueue`: every queued action goes without a run.
pub fn clear(sim_world: &mut ee_sim::World) {
    ACTIONS.clear(&mut Host(None), sim_world);
}
