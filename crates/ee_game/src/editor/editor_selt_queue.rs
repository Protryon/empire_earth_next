//! One FIFO per load worker. Only the worker holds the receiving end, and every flush has its own reply channel.
use std::sync::{mpsc, Arc};

use super::LoadJob;

/// The sending end of one load worker's queue.
#[derive(Clone, Debug)]
pub(crate) struct Loader(Arc<mpsc::Sender<Command>>);

impl PartialEq for Loader {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Debug)]
pub(crate) enum Command {
    Job(LoadJob),
    Barrier(mpsc::Sender<()>),
}

/// The worker's end. What is still queued goes with it, and a later post returns its command.
pub(crate) struct Inbox(mpsc::Receiver<Command>);

/// The two ends of a new queue.
pub(crate) fn open() -> (Loader, Inbox) {
    let (sender, messages) = mpsc::channel();
    (Loader(Arc::new(sender)), Inbox(messages))
}

impl Inbox {
    /// The next command, waited for. `None` once nobody can send one any more.
    pub(crate) fn wait(&self) -> Option<Command> {
        self.0.recv().ok()
    }

    #[cfg(test)]
    pub(crate) fn receive(&self) -> Option<Command> {
        self.0.try_recv().ok()
    }
}

impl Loader {
    /// Post `item`, or give it back when the worker takes no more.
    pub(crate) fn send(&self, item: Command) -> Result<(), Command> {
        self.0.send(item).map_err(|err| err.0)
    }

    /// Wait until the worker has done everything posted so far, or has ended.
    pub(crate) fn drain(&self) {
        let (reply, wait) = mpsc::channel();
        if self.send(Command::Barrier(reply)).is_ok() {
            // Dropping the inbox cancels any outstanding waits, including one
            // queued just after the worker received a request to exit.
            let _ = wait.recv();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::game_actions::ActionKind;
    use crate::gamecpp::game_actions_cpp_host::GameAction;

    #[test]
    fn a_closed_queue_returns_the_message_to_its_owner() {
        let (loader, old) = open();
        let event = crate::ui_runtime::game_event::UiEvent::numbered(7);
        for _ in 0..2 {
            loader.send(Command::Job(LoadJob::PostEvent(event.clone()))).unwrap();
        }
        assert!(matches!(old.receive(), Some(Command::Job(LoadJob::PostEvent(e))) if e == event));
        drop(old);
        assert_eq!(event.holders(), 1);
        let (other, next) = open();
        assert_ne!(loader, other);
        let load = GameAction::new(ActionKind::ResetPlayers);
        let held = load.handle();
        let stale = loader.send(Command::Job(LoadJob::ShowLoaded(load)));
        assert!(matches!(stale, Err(Command::Job(LoadJob::ShowLoaded(load))) if load.handle() == held));
        assert!(next.receive().is_none());
        loader.drain();
    }

    #[test]
    fn a_worker_without_senders_ends() {
        let (loader, inbox) = open();
        drop(loader);
        assert!(inbox.wait().is_none());
    }

    #[test]
    fn concurrent_barriers_get_independent_replies_and_shutdown_cancels_waiters() {
        let (loader, inbox) = open();
        let (a, ack_a) = mpsc::channel();
        let (b, ack_b) = mpsc::channel();
        loader.send(Command::Barrier(a)).unwrap();
        loader.send(Command::Barrier(b)).unwrap();
        let Some(Command::Barrier(reply)) = inbox.receive() else { panic!() };
        reply.send(()).unwrap();
        assert_eq!(ack_a.try_recv(), Ok(()));
        assert_eq!(ack_b.try_recv(), Err(mpsc::TryRecvError::Empty));
        drop(inbox);
        assert_eq!(ack_b.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    }
}
