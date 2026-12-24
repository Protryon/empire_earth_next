//! The game's message I/O and the host adapter of the Network Engine's client and server.

use crate::net::native;
use crate::net::qhost::{Message, QHost, ThreadBody, Wait};
use std::time::Duration;

/// A received packet is decoded by the session that owns the network queue. None: it is no message.
pub type MessageImporter<M> = dyn Fn(&[u8]) -> Option<M> + Send + Sync;

/// The lock-step client's and server's operations on the game's messages `M`, which they only hold and hand on.
pub struct MessageIo<M> {
    pub export: fn(&M) -> Vec<u8>,
    /// `NEMessage::ExportSize`
    pub export_size: fn(&M) -> u32,
    pub import: Box<MessageImporter<M>>,
    pub make_fixed: fn(u8, &[u32]) -> M,
    /// The tick a message sent to all is waited for with (none for a type without one).
    pub wait_id: fn(&M) -> Option<u32>,
    /// A tick's or its response's input by number.
    pub player_input: fn(&M, u32) -> Option<M>,
}

/// The queues' host (`qhost::QHost`): the game's [`MessageIo`], the engine's clock, events and threads.
pub struct QueueAdapter<M> {
    pub io: MessageIo<M>,
}

impl<M: Message> QHost for QueueAdapter<M> {
    type Event = native::Event;
    type Thread = native::Thread;
    type Msg = M;
    fn time(&self) -> u32 {
        native::time()
    }
    fn verify(&self, unit: u32, line: u32) {
        native::verify(unit, line)
    }
    fn round_to_nearest(&self) {
        native::round_to_nearest()
    }
    fn event_new(&self) -> native::Event {
        native::event_new()
    }
    /// The event goes with its last holder.
    fn event_free(&self, _e: &native::Event) {}
    fn event_set(&self, e: &native::Event) {
        native::event_set(e)
    }
    fn event_clear(&self, e: &native::Event) {
        native::event_clear(e)
    }
    fn event_wait(&self, e: &native::Event, timeout: Option<Duration>) -> Wait {
        native::event_wait(e, timeout)
    }
    fn thread_new(&self, _kind: u32, name: &str, body: ThreadBody) -> Option<native::Thread> {
        native::thread_new(name, body)
    }
    fn thread_name(&self, t: &native::Thread, name: &str) {
        native::thread_name(t, name)
    }
    fn thread_free(&self, t: native::Thread) {
        native::thread_free(t)
    }
    fn msg_export_size(&self, m: &M) -> u32 {
        (self.io.export_size)(m)
    }
    fn msg_from_bytes(&self, data: &[u8]) -> Option<M> {
        (self.io.import)(data)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn io() -> MessageIo<usize> {
        MessageIo {
            export: |m| vec![*m as u8; 3],
            export_size: |m| *m as u32 + 1,
            import: Box::new(|bytes| (!bytes.is_empty()).then_some(bytes.len())),
            make_fixed: |_, _| 0,
            wait_id: |_| None,
            player_input: |_, _| None,
        }
    }

    /// The queues' message calls are the message I/O's.
    #[test]
    fn message_calls_reach_the_message_io() {
        let q = QueueAdapter { io: io() };
        assert_eq!(q.msg_export_size(&6), 7);
        assert_eq!((q.io.export)(&6), [6, 6, 6]);
        assert_eq!((q.msg_from_bytes(&[1, 2]), q.msg_from_bytes(&[])), (Some(2), None));
    }
}
