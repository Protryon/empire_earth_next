//! UI-thread dispatch of the queued game actions and the lobby, minimap and simulation commands.

use crate::gamecpp::game_actions_cpp_host::GameAction;
use crate::sim_world::ReleasedWorld;
use ee_sim::world::game_hooks::SharedWorld;

use crate::commands::game_actions_ffi::Preparation;
use crate::commands::queue::{ActionHost, Actions, LobbyTransition, MinimapAction};
use crate::ui_runtime::ui_objects::{self, EeScreensUserInterfaceFields};

/// The running interface's queue. Without an interface nobody would run what is posted, so it is dropped.
fn queue() -> Option<&'static Actions<GameAction>> {
    ui_objects::ui().map(|ui| &ui.actions)
}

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
    if let Some(queue) = queue() {
        queue.post(action);
    }
}

pub(crate) fn post_sim(action: crate::sim_driver::sed_run::Act) {
    if let Some(queue) = queue() {
        queue.post_sim(action);
    }
}

pub(crate) fn post_lobby(action: LobbyTransition) {
    if let Some(queue) = queue() {
        queue.post_lobby(action);
    }
}

pub(crate) fn post_minimap(action: MinimapAction) {
    if let Some(queue) = queue() {
        queue.post_minimap(action);
    }
}

/// `EEUserInterface::ProcessActions`: runs the queued actions under the world's write lock.
pub(crate) fn process(
    owner: &'static crate::sim_world::WorldCell,
    session: &SharedWorld,
    world: &mut ReleasedWorld<'_>,
) {
    if let Some(queue) = queue() {
        queue.process(&mut Host(Some(owner)), owner, session, world);
    }
}

/// `EEUserInterface::ClearQueue`: every action queued for the running interface goes without a run.
pub fn clear(sim_world: &mut ee_sim::World) {
    if let Some(ui) = ui_objects::ui() {
        clear_queue(ui, sim_world);
    }
}

/// Every action queued for `ui` goes without a run.
pub(crate) fn clear_queue(ui: &EeScreensUserInterfaceFields, sim_world: &mut ee_sim::World) {
    ui.actions.clear(&mut Host(None), sim_world);
}
