//! One FIFO per load worker. Editor handles are never recycled. Only the
//! worker holds the receiving end, and every flush has its own reply channel.
use std::collections::BTreeMap;
use std::sync::{mpsc, Mutex};

use super::LoadJob;

/// One load worker's queue, never used again after the worker ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct LoaderId(usize);

#[derive(Debug)]
pub(crate) enum Command {
    Job(LoadJob),
    Barrier(mpsc::Sender<()>),
}

struct Registry {
    last: usize,
    senders: BTreeMap<LoaderId, mpsc::Sender<Command>>,
}

static REGISTRY: Mutex<Registry> = Mutex::new(Registry { last: 0, senders: BTreeMap::new() });

pub(crate) struct Inbox {
    id: LoaderId,
    messages: mpsc::Receiver<Command>,
}

impl Inbox {
    pub(crate) fn new() -> Self {
        let (sender, messages) = mpsc::channel();
        let mut registry = REGISTRY.lock().unwrap();
        registry.last = registry.last.checked_add(1).expect("editor loader id exhausted");
        let id = LoaderId(registry.last);
        registry.senders.insert(id, sender);
        Self { id, messages }
    }

    pub(crate) fn id(&self) -> LoaderId {
        self.id
    }

    /// The next command, waited for. `None` once the inbox is closed and empty.
    pub(crate) fn wait(&self) -> Option<Command> {
        self.messages.recv().ok()
    }

    #[cfg(test)]
    pub(crate) fn receive(&self) -> Option<Command> {
        self.messages.try_recv().ok()
    }

    /// Take no more commands. What is still queued goes with the inbox, and a later post returns its command.
    pub(crate) fn close(&self) {
        REGISTRY.lock().unwrap().senders.remove(&self.id);
    }
}

impl Drop for Inbox {
    fn drop(&mut self) {
        self.close();
    }
}

pub(crate) fn send(id: LoaderId, item: Command) -> Result<(), Command> {
    let registry = REGISTRY.lock().unwrap();
    let Some(sender) = registry.senders.get(&id) else { return Err(item) };
    sender.send(item).map_err(|err| err.0)
}

pub(crate) fn drain(id: LoaderId) {
    let (reply, wait) = mpsc::channel();
    if send(id, Command::Barrier(reply)).is_ok() {
        // Dropping the inbox cancels any outstanding waits, including one
        // queued just after the worker received a request to exit.
        let _ = wait.recv();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::game_actions::ActionKind;
    use crate::gamecpp::game_actions_cpp_host::GameAction;

    #[test]
    fn closed_and_stale_handles_return_the_message_to_its_owner() {
        let old = Inbox::new();
        let id = old.id();
        let event = crate::ui_runtime::game_event::UiEvent::numbered(7);
        send(id, Command::Job(LoadJob::PostEvent(event.clone()))).unwrap();
        old.close();
        let next = Inbox::new();
        assert_ne!(id, next.id());
        let load = GameAction::new(ActionKind::ResetPlayers);
        let held = load.handle();
        let stale = send(id, Command::Job(LoadJob::ShowLoaded(load)));
        assert!(matches!(stale, Err(Command::Job(LoadJob::ShowLoaded(load))) if load.handle() == held));
        assert!(matches!(old.receive(), Some(Command::Job(LoadJob::PostEvent(e))) if e == event));
        assert!(old.receive().is_none() && next.receive().is_none());
        drain(id);
    }

    #[test]
    fn concurrent_barriers_get_independent_replies_and_shutdown_cancels_waiters() {
        let inbox = Inbox::new();
        let id = inbox.id();
        let (a, ack_a) = mpsc::channel();
        let (b, ack_b) = mpsc::channel();
        send(id, Command::Barrier(a)).unwrap();
        send(id, Command::Barrier(b)).unwrap();
        let Some(Command::Barrier(reply)) = inbox.receive() else { panic!() };
        reply.send(()).unwrap();
        assert_eq!(ack_a.try_recv(), Ok(()));
        assert_eq!(ack_b.try_recv(), Err(mpsc::TryRecvError::Empty));
        drop(inbox);
        assert_eq!(ack_b.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    }
}
