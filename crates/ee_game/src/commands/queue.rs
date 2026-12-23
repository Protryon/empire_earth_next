//! The UI thread's action queue (`EEUserInterface`'s): the actions other threads and the screens post, run by the UI
//! thread under the UI copy lock and the world's write lock. The host retains game actions by ID and dispatches
//! them without holding the queue lock. Lobby, minimap and simulation commands are owned by the queue directly.

use crate::sim_world::ReleasedWorld;
use ee_base::math::types::Ge2DPoint;
use ee_sim::world::game_hooks::SharedWorld;
use std::collections::VecDeque;
use std::sync::Mutex;

/// A game action registry ID.
pub type Action = usize;

/// An immutable minimap point, transformed with the game's map when the queue runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MinimapAction {
    Camera(Ge2DPoint),
    Order { point: Ge2DPoint, modifiers: u32 },
}

/// The single reference held while an action moves through the queue.
/// Copying the numeric identity never transfers this reference.
enum HeldAction {
    Referenced(Action),
    Owned(crate::gamecpp::game_actions_cpp_host::GameAction),
}

impl HeldAction {
    fn acquire(h: &mut (impl ActionHost + ?Sized), action: Action) -> Self {
        h.retain(action);
        Self::Referenced(action)
    }

    fn id(&self) -> Action {
        match self {
            Self::Referenced(action) => *action,
            Self::Owned(action) => action.handle(),
        }
    }

    fn release(self, h: &mut (impl ActionHost + ?Sized), sim_world: &mut ee_sim::World) {
        if let Self::Referenced(action) = self {
            h.release(action, sim_world);
        }
        // Owned actions release their original reference on drop.
    }
}

/// Lobby transitions run in UI queue order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyTransition {
    Open,
    ReturnFromGame,
    StartHostedGame,
}

enum Pending {
    Sim(crate::sim_driver::sed_run::Act),
    Lobby(LobbyTransition),
    Action(HeldAction),
    Minimap(MinimapAction),
}

/// The queue owns one reference per posted command. Execute a whole batch
/// in the UI critical section, with no queue mutex held during callbacks.
pub trait ActionHost {
    fn lobby(&mut self, action: LobbyTransition, sim_world: &ee_sim::World);
    fn minimap(&mut self, action: MinimapAction, session: &SharedWorld, sim_world: &mut ee_sim::World);
    fn run(&mut self, action: Action, session: &SharedWorld, sim_world: &mut ee_sim::World);
    fn retain(&mut self, action: Action);
    fn release(&mut self, action: Action, sim_world: &mut ee_sim::World);
    fn with_batch(&mut self, run: impl FnOnce(&mut Self));
    /// The action has a part that takes the World itself ([`Self::prepare`]).
    fn needs_preparation(&mut self, _: Action) -> bool {
        false
    }
    /// That part, right before the action runs.
    fn prepare(&mut self, _: Action, _: &mut ReleasedWorld<'_>) {}
}

/// The queue, locked only around one push or pop (never across a host call: running or releasing an action may post
/// another).
#[derive(Default)]
pub struct Actions {
    queue: Mutex<VecDeque<Pending>>,
}

impl Actions {
    pub const fn new() -> Actions {
        Actions { queue: Mutex::new(VecDeque::new()) }
    }

    fn push(&self, action: Pending) {
        self.queue.lock().unwrap().push_back(action);
    }

    fn pop(&self) -> Option<Pending> {
        self.queue.lock().unwrap().pop_front()
    }

    /// `PostAction`: the action queued with a reference of its own.
    pub fn post<H: ActionHost + ?Sized>(&self, h: &mut H, action: Action) {
        self.push(Pending::Action(HeldAction::acquire(h, action)));
    }

    /// Transfer an initial reference directly to the queue.
    pub(crate) fn post_owned(&self, action: crate::gamecpp::game_actions_cpp_host::GameAction) {
        self.push(Pending::Action(HeldAction::Owned(action)));
    }

    pub(crate) fn post_lobby(&self, action: LobbyTransition) {
        self.push(Pending::Lobby(action));
    }

    pub(crate) fn post_sim(&self, action: crate::sim_driver::sed_run::Act) {
        self.push(Pending::Sim(action));
    }

    /// Keep the event's point and modifiers by value. A later drag cannot overwrite a pending order.
    pub fn post_minimap(&self, action: MinimapAction) {
        self.push(Pending::Minimap(action));
    }

    /// `ProcessActions`: when actions wait, under the locks, each run in turn and released. The locks are let go once
    /// more before an action that needs preparation.
    pub(crate) fn process<H: ActionHost + ?Sized>(
        &self,
        h: &mut H,
        owner: &'static crate::sim_world::WorldCell,
        session: &SharedWorld,
        world: &mut ReleasedWorld<'_>,
    ) {
        if self.queue.lock().unwrap().is_empty() {
            return;
        }
        let mut prepared = None;
        loop {
            let waiting = world.command(|sim_world| self.process_batch(h, owner, session, prepared.take(), sim_world));
            let Some(action) = waiting else { return };
            h.prepare(action.id(), world);
            prepared = Some(action);
        }
    }

    /// The queued actions, `prepared` first, up to one that needs preparation, which is handed back.
    fn process_batch<H: ActionHost + ?Sized>(
        &self,
        h: &mut H,
        owner: &'static crate::sim_world::WorldCell,
        session: &SharedWorld,
        prepared: Option<HeldAction>,
        sim_world: &mut ee_sim::World,
    ) -> Option<HeldAction> {
        let mut waiting = None;
        h.with_batch(|h| {
            let mut prepared = prepared.map(Pending::Action);
            loop {
                let ready = prepared.is_some();
                let Some(pending) = prepared.take().or_else(|| self.pop()) else { break };
                let action = match pending {
                    Pending::Action(action) if !ready && h.needs_preparation(action.id()) => {
                        waiting = Some(action);
                        break;
                    }
                    Pending::Action(action) => action,
                    Pending::Sim(action) => {
                        action.run(owner, session, sim_world);
                        continue;
                    }
                    Pending::Lobby(action) => {
                        h.lobby(action, sim_world);
                        continue;
                    }
                    Pending::Minimap(action) => {
                        h.minimap(action, session, sim_world);
                        continue;
                    }
                };
                h.run(action.id(), session, sim_world);
                action.release(h, sim_world);
            }
        });
        waiting
    }

    /// `ClearQueue`: every queued action released, first to last.
    pub fn clear<H: ActionHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        while let Some(pending) = self.pop() {
            match pending {
                Pending::Action(action) => action.release(h, sim_world),
                Pending::Minimap(_) | Pending::Lobby(_) | Pending::Sim(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod golden;
