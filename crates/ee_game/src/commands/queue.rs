//! The UI thread's action queue (`EEUserInterface`'s): the actions other threads and the screens post, run by the UI
//! thread under the world's write lock. The queue owns what is posted to it, and holds its lock only around one push or
//! pop.

use crate::sim_world::ReleasedWorld;
use ee_base::math::types::Ge2DPoint;
use ee_sim::world::game_hooks::SharedWorld;
use std::collections::VecDeque;
use std::sync::Mutex;

/// An immutable minimap point, transformed with the game's map when the queue runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MinimapAction {
    Camera(Ge2DPoint),
    Order { point: Ge2DPoint, modifiers: u32 },
}

/// Lobby transitions run in UI queue order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyTransition {
    Open,
    ReturnFromGame,
    StartHostedGame,
}

enum Pending<A> {
    Sim(crate::sim_driver::sed_run::Act),
    Lobby(LobbyTransition),
    Action(A),
    Minimap(MinimapAction),
}

/// The queue owns each posted command. A whole batch runs in the UI's critical section, with no queue lock held during
/// callbacks.
pub trait ActionHost {
    /// A game action: a value the poster gave away.
    type Action;
    fn lobby(&mut self, action: LobbyTransition, sim_world: &ee_sim::World);
    fn minimap(&mut self, action: MinimapAction, session: &SharedWorld, sim_world: &mut ee_sim::World);
    fn run(&mut self, action: &mut Self::Action, session: &SharedWorld, sim_world: &mut ee_sim::World);
    /// The action's end, after its run or instead of it.
    fn finish(&mut self, action: Self::Action, sim_world: &mut ee_sim::World);
    fn with_batch(&mut self, run: impl FnOnce(&mut Self));
    /// The action has a part that takes the World itself ([`Self::prepare`]).
    fn needs_preparation(&mut self, _: &Self::Action) -> bool {
        false
    }
    /// That part, right before the action runs.
    fn prepare(&mut self, _: &Self::Action, _: &mut ReleasedWorld<'_>) {}
}

/// The queue, locked only around one push or pop (never across a host call: running or finishing an action may post
/// another).
pub struct Actions<A> {
    queue: Mutex<VecDeque<Pending<A>>>,
}

impl<A> Default for Actions<A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A> Actions<A> {
    pub const fn new() -> Self {
        Actions { queue: Mutex::new(VecDeque::new()) }
    }

    fn push(&self, action: Pending<A>) {
        self.queue.lock().unwrap().push_back(action);
    }

    fn pop(&self) -> Option<Pending<A>> {
        self.queue.lock().unwrap().pop_front()
    }

    /// `PostAction`: the action goes to the queue.
    pub fn post(&self, action: A) {
        self.push(Pending::Action(action));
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

    /// `ProcessActions`: when actions wait, under the locks, each run in turn and finished. The locks are let go once
    /// more before an action that needs preparation.
    pub(crate) fn process<H: ActionHost<Action = A> + ?Sized>(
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
            h.prepare(&action, world);
            prepared = Some(action);
        }
    }

    /// The queued actions, `prepared` first, up to one that needs preparation, which is handed back.
    fn process_batch<H: ActionHost<Action = A> + ?Sized>(
        &self,
        h: &mut H,
        owner: &'static crate::sim_world::WorldCell,
        session: &SharedWorld,
        prepared: Option<A>,
        sim_world: &mut ee_sim::World,
    ) -> Option<A> {
        let mut waiting = None;
        h.with_batch(|h| {
            let mut prepared = prepared.map(Pending::Action);
            loop {
                let ready = prepared.is_some();
                let Some(pending) = prepared.take().or_else(|| self.pop()) else { break };
                let mut action = match pending {
                    Pending::Action(action) if !ready && h.needs_preparation(&action) => {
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
                h.run(&mut action, session, sim_world);
                h.finish(action, sim_world);
            }
        });
        waiting
    }

    /// `ClearQueue`: every queued action finished without a run, first to last.
    pub fn clear<H: ActionHost<Action = A> + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        while let Some(pending) = self.pop() {
            match pending {
                Pending::Action(action) => h.finish(action, sim_world),
                Pending::Minimap(_) | Pending::Lobby(_) | Pending::Sim(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod golden;
