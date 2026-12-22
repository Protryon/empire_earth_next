//! The UI thread's action queues (`EEUserInterface`'s action, undo and redo queues): the actions other threads and
//! the screens post, run by the UI thread under the UI copy lock and the world's write lock; the undoable ones kept
//! (at most 100) for the scenario editor's Undo and Redo. The host retains game actions by ID and dispatches
//! them without holding the queue lock. Lobby, minimap and simulation commands are owned by the queue directly.

use crate::sim_world::ReleasedWorld;
use ee_base::math::types::Ge2DPoint;
use ee_sim::world::game_hooks::SharedWorld;
use std::collections::VecDeque;
use std::sync::Mutex;

/// Undo and Redo's answer when there is nothing to undo or redo.
pub const EE_SCREENS_ACTION_NONE: i32 = 7;

/// The undo list's length.
const ACTIONS_UNDO_LIMIT: usize = 100;

/// A game action registry ID.
pub type Action = usize;

/// An immutable minimap point, transformed with the game's map when the queue runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MinimapAction {
    Camera(Ge2DPoint),
    Order { point: Ge2DPoint, modifiers: u32 },
}

/// The single reference held while an action moves through the queues.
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

/// Lobby transitions run in UI queue order and never enter the editor undo history.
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
    fn undoable(&mut self, action: Action) -> bool;
    fn undo(&mut self, action: Action, sim_world: &mut ee_sim::World);
    fn with_batch(&mut self, run: impl FnOnce(&mut Self));
    /// The action has a part that takes the World itself ([`Self::prepare`]).
    fn needs_preparation(&mut self, _: Action) -> bool {
        false
    }
    /// That part, right before the action runs.
    fn prepare(&mut self, _: Action, _: &mut ReleasedWorld<'_>) {}
}

/// The three queues, each locked only around its own push or pop (never across a host call: running or releasing an
/// action may post another).
#[derive(Default)]
pub struct Actions {
    queue: Mutex<VecDeque<Pending>>,
    undo: Mutex<VecDeque<HeldAction>>,
    redo: Mutex<VecDeque<HeldAction>>,
}

fn pop_front<T>(q: &Mutex<VecDeque<T>>) -> Option<T> {
    q.lock().unwrap().pop_front()
}

fn pop_back(q: &Mutex<VecDeque<HeldAction>>) -> Option<HeldAction> {
    q.lock().unwrap().pop_back()
}

fn push_back<T>(q: &Mutex<VecDeque<T>>, action: T) {
    q.lock().unwrap().push_back(action);
}

fn len<T>(q: &Mutex<VecDeque<T>>) -> usize {
    q.lock().unwrap().len()
}

/// Which queue `clear` empties.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Queue {
    Actions,
    Undo,
    Redo,
}

impl Actions {
    pub const fn new() -> Actions {
        Actions {
            queue: Mutex::new(VecDeque::new()),
            undo: Mutex::new(VecDeque::new()),
            redo: Mutex::new(VecDeque::new()),
        }
    }

    /// `PostAction`: the action queued with a reference of its own.
    pub fn post<H: ActionHost + ?Sized>(&self, h: &mut H, action: Action) {
        push_back(&self.queue, Pending::Action(HeldAction::acquire(h, action)));
    }

    /// Transfer an initial reference directly to the queue.
    pub(crate) fn post_owned(&self, action: crate::gamecpp::game_actions_cpp_host::GameAction) {
        push_back(&self.queue, Pending::Action(HeldAction::Owned(action)));
    }

    pub(crate) fn post_lobby(&self, action: LobbyTransition) {
        push_back(&self.queue, Pending::Lobby(action));
    }

    pub(crate) fn post_sim(&self, action: crate::sim_driver::sed_run::Act) {
        push_back(&self.queue, Pending::Sim(action));
    }

    /// Keep the event's point and modifiers by value. A later drag cannot overwrite a pending order.
    pub fn post_minimap(&self, action: MinimapAction) {
        push_back(&self.queue, Pending::Minimap(action));
    }

    /// `ProcessActions`: when actions wait, under the locks, each run in turn; one not undoable released; an undoable
    /// one clears the redo list and goes on the undo list (released instead when it is the undo list's last action
    /// already), the oldest released past 100. The locks are let go once more before an action that needs preparation.
    pub(crate) fn process<H: ActionHost + ?Sized>(
        &self,
        h: &mut H,
        owner: &'static crate::sim_world::WorldCell,
        session: &SharedWorld,
        world: &mut ReleasedWorld<'_>,
    ) {
        if len(&self.queue) == 0 {
            return;
        }
        let last = self.undo.lock().unwrap().back().map(HeldAction::id);
        let mut prepared = None;
        loop {
            let waiting =
                world.command(|sim_world| self.process_batch(h, owner, session, last, prepared.take(), sim_world));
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
        last: Option<Action>,
        prepared: Option<HeldAction>,
        sim_world: &mut ee_sim::World,
    ) -> Option<HeldAction> {
        let mut waiting = None;
        h.with_batch(|h| {
            let mut prepared = prepared.map(Pending::Action);
            loop {
                let ready = prepared.is_some();
                let Some(pending) = prepared.take().or_else(|| pop_front(&self.queue)) else { break };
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
                if !h.undoable(action.id()) {
                    action.release(h, sim_world);
                    continue;
                }
                while let Some(redo) = pop_front(&self.redo) {
                    redo.release(h, sim_world);
                }
                if Some(action.id()) == last {
                    action.release(h, sim_world);
                } else {
                    push_back(&self.undo, action);
                    if len(&self.undo) > ACTIONS_UNDO_LIMIT {
                        if let Some(oldest) = pop_front(&self.undo) {
                            oldest.release(h, sim_world);
                        }
                    }
                }
            }
        });
        waiting
    }

    /// `Undo`: the last undoable action undone onto the redo list; `EE_SCREENS_ACTION_NONE` when there is none.
    pub fn undo<H: ActionHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) -> i32 {
        let Some(action) = pop_back(&self.undo) else { return EE_SCREENS_ACTION_NONE };
        h.undo(action.id(), sim_world);
        push_back(&self.redo, action);
        0
    }

    /// `Redo`: the last undone action run again onto the undo list; `EE_SCREENS_ACTION_NONE` when there is none.
    pub fn redo<H: ActionHost + ?Sized>(&self, h: &mut H, session: &SharedWorld, sim_world: &mut ee_sim::World) -> i32 {
        let Some(action) = pop_back(&self.redo) else { return EE_SCREENS_ACTION_NONE };
        h.run(action.id(), session, sim_world);
        push_back(&self.undo, action);
        0
    }

    /// `ClearQueue`: every action of the queue released, first to last.
    pub fn clear<H: ActionHost + ?Sized>(&self, h: &mut H, queue: Queue, sim_world: &mut ee_sim::World) {
        loop {
            let action = match queue {
                Queue::Actions => pop_front(&self.queue),
                Queue::Undo => pop_front(&self.undo).map(Pending::Action),
                Queue::Redo => pop_front(&self.redo).map(Pending::Action),
            };
            match action {
                None => break,
                Some(Pending::Action(action)) => {
                    action.release(h, sim_world);
                }
                Some(Pending::Minimap(_) | Pending::Lobby(_) | Pending::Sim(_)) => {}
            }
        }
    }

    /// The queue's length.
    pub fn len(&self, queue: Queue) -> usize {
        match queue {
            Queue::Actions => len(&self.queue),
            Queue::Undo => len(&self.undo),
            Queue::Redo => len(&self.redo),
        }
    }
}

#[cfg(test)]
mod golden;
