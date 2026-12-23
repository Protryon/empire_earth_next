//! The game's message I/O and the host adapter of the Network Engine's client and server.

use crate::net::msgmgr::Msg;
use crate::net::native;
use crate::net::qhost::{Msg as QMsg, QHost, ThreadBody, Wait};

/// A received packet is decoded by the session that owns the network queue.
pub type MessageImporter = dyn Fn(&[u8]) -> Msg + Send + Sync;

/// The lock-step client's and server's operations on the game's messages, whose handles are opaque.
pub struct MessageIo {
    pub export: fn(Msg) -> Vec<u8>,
    pub import: Box<MessageImporter>,
    pub make_fixed: fn(u8, &[u32]) -> Msg,
    /// The tick a message sent to all is waited for with (none for a type without one).
    pub wait_id: fn(Msg) -> Option<u32>,
    /// A tick's or its response's input by number.
    pub player_input: fn(Msg, u32) -> Option<Msg>,
}

/// What the game serves the client and the server: its messages' reference counts and sizes.
/// The clock, events, threads, verification and floating-point control are the engine's own (`native.rs`).
pub trait QueueServices: Send + Sync {
    /// `NEMessage::Reference`
    fn msg_reference(&self, m: QMsg);
    /// `NEMessage::Dereference`
    fn msg_dereference(&self, m: QMsg);
    /// `NEMessage::ExportSize`
    fn msg_export_size(&self, m: QMsg) -> u32;
}

/// The queues' host (`qhost::QHost`): the game's [`QueueServices`] and [`MessageIo`], the engine's clock, events and
/// threads.
pub struct QueueAdapter {
    pub services: Box<dyn QueueServices>,
    pub io: MessageIo,
}

impl QHost for QueueAdapter {
    type Event = native::Event;
    type Thread = native::Thread;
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
    fn event_wait(&self, e: &native::Event, timeout: u32) -> Wait {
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
    fn msg_reference(&self, m: QMsg) {
        self.services.msg_reference(m)
    }
    fn msg_dereference(&self, m: QMsg) {
        self.services.msg_dereference(m)
    }
    fn msg_export_size(&self, m: QMsg) -> u32 {
        self.services.msg_export_size(m)
    }
    fn msg_from_bytes(&self, data: Option<&[u8]>) -> QMsg {
        data.map_or(0, &self.io.import)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// One typed call the queues made on the game.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) enum Call {
        Reference(QMsg),
        Dereference(QMsg),
        ExportSize(QMsg),
    }

    /// Logs every call in order.
    #[derive(Default)]
    pub(crate) struct Log {
        pub(crate) calls: Mutex<Vec<Call>>,
    }

    impl QueueServices for Arc<Log> {
        fn msg_reference(&self, m: QMsg) {
            self.calls.lock().unwrap().push(Call::Reference(m));
        }
        fn msg_dereference(&self, m: QMsg) {
            self.calls.lock().unwrap().push(Call::Dereference(m));
        }
        fn msg_export_size(&self, m: QMsg) -> u32 {
            self.calls.lock().unwrap().push(Call::ExportSize(m));
            3
        }
    }

    pub(crate) fn io() -> MessageIo {
        MessageIo {
            export: |m| vec![m as u8; 3],
            import: Box::new(|bytes| bytes.len()),
            make_fixed: |_, _| 0,
            wait_id: |_| None,
            player_input: |_, _| None,
        }
    }

    fn adapter() -> (QueueAdapter, Arc<Log>) {
        let log = Arc::new(Log::default());
        (QueueAdapter { services: Box::new(log.clone()), io: io() }, log)
    }

    /// The message calls reach the game in the order they were made; the export's bytes stay with the message I/O.
    #[test]
    fn message_calls_keep_their_order() {
        let (q, log) = adapter();
        q.msg_reference(6);
        assert_eq!(q.msg_export_size(6), 3);
        assert_eq!((q.io.export)(6), [6, 6, 6]);
        q.msg_dereference(6);
        assert_eq!(q.msg_from_bytes(Some(&[1, 2])), 2);
        assert_eq!(q.msg_from_bytes(None), 0);
        assert_eq!(*log.calls.lock().unwrap(), [Call::Reference(6), Call::ExportSize(6), Call::Dereference(6)]);
    }
}
