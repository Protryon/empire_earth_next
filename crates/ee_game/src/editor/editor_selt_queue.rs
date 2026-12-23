//! One FIFO per load worker. Only the worker holds the receiving end, and every flush has its own reply channel.
use std::sync::{mpsc, Arc, Mutex, MutexGuard};

use super::LoadJob;

/// The sending end of one load worker's queue.
#[derive(Clone, Debug)]
pub(crate) struct Loader(Arc<Mutex<Option<mpsc::Sender<Command>>>>);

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

pub(crate) struct Inbox {
    loader: Loader,
    messages: mpsc::Receiver<Command>,
}

impl Inbox {
    pub(crate) fn new() -> Self {
        let (sender, messages) = mpsc::channel();
        Self { loader: Loader(Arc::new(Mutex::new(Some(sender)))), messages }
    }

    pub(crate) fn loader(&self) -> Loader {
        self.loader.clone()
    }

    /// The next command, waited for. `None` once the inbox is closed and empty.
    pub(crate) fn wait(&self) -> Option<Command> {
        self.messages.recv().ok()
    }

    pub(crate) fn receive(&self) -> Option<Command> {
        self.messages.try_recv().ok()
    }

    /// Remove the sender before draining any references still in the queue.
    /// A concurrent post either gets drained or returns its payload to the caller.
    pub(crate) fn close(&self) {
        self.loader.sender().take();
    }
}

impl Drop for Inbox {
    fn drop(&mut self) {
        self.close();
    }
}

impl Loader {
    fn sender(&self) -> MutexGuard<'_, Option<mpsc::Sender<Command>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Post `item`, or give it back when the worker takes no more.
    pub(crate) fn send(&self, item: Command) -> Result<(), Command> {
        // Held for the post: the worker drains its queue after it has closed it.
        let sender = self.sender();
        let Some(sender) = &*sender else { return Err(item) };
        sender.send(item).map_err(|err| err.0)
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

    #[test]
    fn a_closed_queue_returns_the_message_to_its_owner() {
        let old = Inbox::new();
        let loader = old.loader();
        let event = crate::ui_runtime::game_event::UiEvent::numbered(7);
        loader.send(Command::Job(LoadJob::PostEvent(event.clone()))).unwrap();
        old.close();
        let next = Inbox::new();
        assert_ne!(loader, next.loader());
        let stale = loader.send(Command::Job(LoadJob::ShowLoaded(8)));
        assert!(matches!(stale, Err(Command::Job(LoadJob::ShowLoaded(8)))));
        assert!(matches!(old.receive(), Some(Command::Job(LoadJob::PostEvent(e))) if e == event));
        assert!(old.receive().is_none() && next.receive().is_none());
        loader.drain();
    }

    #[test]
    fn concurrent_barriers_get_independent_replies_and_shutdown_cancels_waiters() {
        let inbox = Inbox::new();
        let loader = inbox.loader();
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
