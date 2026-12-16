//! The game's message I/O and the queues' host adapter for the Network Engine's Rust objects (`lagloss`, `recplay`).

use crate::net::msgmgr::Msg;
use crate::net::native;
use crate::net::qhost::{FileAccess, FileError, FileH, Msg as QMsg, QHost, Wait};

/// Shared operations for the lock-step client, server, and playback queues.
/// A received packet is decoded by the session that owns the network queue.
pub type MessageImporter = dyn Fn(&[u8]) -> Msg + Send + Sync;

/// Message and file handles are opaque. The caller owns all buffers, including
/// the returned transfer block, so callbacks never retain temporary addresses.
pub struct MessageIo {
    pub export: fn(Msg) -> Vec<u8>,
    pub import: Box<MessageImporter>,
    pub make_fixed: fn(u8, &[u32]) -> Msg,
    pub wait_id: fn(Msg, &mut u32) -> bool,
    pub player_input: fn(Msg, u32, &mut Msg) -> i32,
    pub import_transfer: fn(&[u8]) -> Msg,
    pub transfer_data: fn(Msg) -> Vec<u8>,
    pub set_transfer_data: fn(Msg, &[u8]),
    pub create_transfer_file: fn(&[u8], u32) -> FileH,
    pub file_name: fn(FileH) -> Vec<u8>,
    pub file_write: fn(FileH, &[u8]) -> (i32, u32),
    pub file_read: fn(FileH, &mut [u8]) -> (i32, u32),
    pub file_read_u32: fn(FileH, &mut u32) -> i32,
}

/// What the game serves the queues (`lagloss`, `recplay`): its messages' reference counts and sizes, and the record
/// file. Each operation takes its own arguments; a record-file status is a `Result` carrying the engine's code.
/// The clock, events, threads, verification and floating-point control are the engine's own (`native.rs`).
pub trait QueueServices: Send + Sync {
    /// `NEMessage::Reference`
    fn msg_reference(&self, m: QMsg);
    /// `NEMessage::Dereference`
    fn msg_dereference(&self, m: QMsg);
    /// `NEMessage::ExportSize`
    fn msg_export_size(&self, m: QMsg) -> u32;
    /// `FSFileSpec::Create`
    fn file_create(&self, f: FileH) -> Result<(), FileError>;
    /// `FSFileSpec::Delete`
    fn file_delete(&self, f: FileH) -> Result<(), FileError>;
    /// `FSFileSpec::Open(access)`
    fn file_open(&self, f: FileH, access: FileAccess) -> Result<(), FileError>;
    /// `FSFileSpec::Close`
    fn file_close(&self, f: FileH);
    /// `FSFileSpec::Write(unsigned long)`: four bytes
    fn file_write_u32(&self, f: FileH, value: u32) -> Result<(), FileError>;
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
    fn fpu_start(&self) {
        native::fpu_start()
    }
    fn fpu_check(&self) {
        native::fpu_check()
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
    fn thread_new(&self, kind: u32, obj: usize) -> Option<native::Thread> {
        native::thread_new(kind, obj)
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
    fn msg_export(&self, m: QMsg, buf: &mut [u8]) -> u32 {
        let bytes = (self.io.export)(m);
        let n = buf.len().min(bytes.len());
        buf[..n].copy_from_slice(&bytes[..n]);
        bytes.len() as u32
    }
    fn msg_from_bytes(&self, data: Option<&[u8]>) -> QMsg {
        data.map_or(0, &self.io.import)
    }
    /// The client (`ClientQ`) and the server (`Back`) answer their queues' callbacks themselves; nothing reaches here.
    fn deliver(&self, _kind: u32, _m: QMsg) -> i32 {
        0
    }
    fn file_create(&self, f: FileH) -> Result<(), FileError> {
        self.services.file_create(f)
    }
    fn file_delete(&self, f: FileH) -> Result<(), FileError> {
        self.services.file_delete(f)
    }
    fn file_open(&self, f: FileH, access: FileAccess) -> Result<(), FileError> {
        self.services.file_open(f, access)
    }
    fn file_close(&self, f: FileH) {
        self.services.file_close(f)
    }
    fn file_write(&self, f: FileH, data: &[u8]) -> Result<(), FileError> {
        FileError::check((self.io.file_write)(f, data).0)
    }
    fn file_write_u32(&self, f: FileH, value: u32) -> Result<(), FileError> {
        self.services.file_write_u32(f, value)
    }
    fn file_read_u32(&self, f: FileH, value: &mut u32) -> Result<(), FileError> {
        FileError::check((self.io.file_read_u32)(f, value))
    }
    fn file_read(&self, f: FileH, buf: &mut [u8]) -> Result<(), FileError> {
        FileError::check((self.io.file_read)(f, buf).0)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::net::qhost::{export_timestamped, ERROR_ALREADY_EXISTS, ERROR_OK};
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    /// One typed call the queues made on the game.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) enum Call {
        Reference(QMsg),
        Dereference(QMsg),
        ExportSize(QMsg),
        Create(FileH),
        Delete(FileH),
        Open(FileH, FileAccess),
        Close(FileH),
        WriteU32(FileH, u32),
    }

    /// Logs every call in order and answers the record-file calls from a script.
    #[derive(Default)]
    pub(crate) struct Log {
        pub(crate) calls: Mutex<Vec<Call>>,
        answers: Mutex<VecDeque<Result<(), FileError>>>,
    }

    impl Log {
        fn file(&self, call: Call) -> Result<(), FileError> {
            self.calls.lock().unwrap().push(call);
            self.answers.lock().unwrap().pop_front().unwrap_or(Ok(()))
        }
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
        fn file_create(&self, f: FileH) -> Result<(), FileError> {
            self.file(Call::Create(f))
        }
        fn file_delete(&self, f: FileH) -> Result<(), FileError> {
            self.file(Call::Delete(f))
        }
        fn file_open(&self, f: FileH, access: FileAccess) -> Result<(), FileError> {
            self.file(Call::Open(f, access))
        }
        fn file_close(&self, f: FileH) {
            self.calls.lock().unwrap().push(Call::Close(f));
        }
        fn file_write_u32(&self, f: FileH, value: u32) -> Result<(), FileError> {
            self.file(Call::WriteU32(f, value))
        }
    }

    pub(crate) fn io() -> MessageIo {
        MessageIo {
            export: |m| vec![m as u8; 3],
            import: Box::new(|bytes| bytes.len()),
            make_fixed: |_, _| 0,
            wait_id: |_, _| false,
            player_input: |_, _, _| 0,
            import_transfer: |_| 0,
            transfer_data: |_| Vec::new(),
            set_transfer_data: |_, _| {},
            create_transfer_file: |_, _| 0,
            file_name: |_| Vec::new(),
            file_write: |_, data| (ERROR_OK, data.len() as u32),
            file_read: |_, _| (ERROR_OK, 0),
            file_read_u32: |_, _| ERROR_OK,
        }
    }

    fn adapter(answers: &[Result<(), FileError>]) -> (QueueAdapter, Arc<Log>) {
        let log = Arc::new(Log::default());
        log.answers.lock().unwrap().extend(answers.iter().copied());
        (QueueAdapter { services: Box::new(log.clone()), io: io() }, log)
    }

    fn err(code: i32) -> Result<(), FileError> {
        FileError::check(code)
    }

    #[test]
    fn engine_status_codes_round_trip_through_file_errors() {
        assert_eq!(FileError::check(ERROR_OK), Ok(()));
        assert_eq!(FileError::check(ERROR_ALREADY_EXISTS), Err(FileError::ALREADY_EXISTS));
        for code in [1, ERROR_ALREADY_EXISTS, 0x11, -1, i32::MIN] {
            let e = FileError::check(code).unwrap_err();
            assert_eq!(e.code(), code);
            assert_eq!(FileError::status(Err(e)), code);
        }
        assert_eq!(FileError::status(Ok(())), ERROR_OK);
        assert_eq!((FileAccess::Read.bits(), FileAccess::Write.bits()), (1, 2));
    }

    /// `RecordMode(FSFileSpec*)`'s calls in its order: each reaches the game once, in order, and each error code
    /// comes back to the queue unchanged.
    #[test]
    fn record_file_calls_keep_their_order_and_error_codes() {
        let (q, log) = adapter(&[Err(FileError::ALREADY_EXISTS), Ok(()), err(5), Ok(()), err(-7)]);
        assert_eq!(q.file_create(9), Err(FileError::ALREADY_EXISTS));
        assert_eq!(q.file_delete(9), Ok(()));
        assert_eq!(q.file_create(9).map_err(FileError::code), Err(5));
        assert_eq!(q.file_open(9, FileAccess::Write), Ok(()));
        assert_eq!(q.file_write_u32(9, 0x1234_5678).map_err(FileError::code), Err(-7));
        q.file_close(9);
        assert_eq!(q.file_open(4, FileAccess::Read), Ok(()));
        assert_eq!(
            *log.calls.lock().unwrap(),
            [
                Call::Create(9),
                Call::Delete(9),
                Call::Create(9),
                Call::Open(9, FileAccess::Write),
                Call::WriteU32(9, 0x1234_5678),
                Call::Close(9),
                Call::Open(4, FileAccess::Read),
            ]
        );
    }

    /// The message calls interleave with the record-file calls in the order the queue made them; the export's bytes
    /// and the record's own writes stay with the message I/O.
    #[test]
    fn message_calls_interleave_in_queue_order() {
        let (q, log) = adapter(&[]);
        q.msg_reference(6);
        let record = export_timestamped(&q, 6, 0x0a0b_0c0d);
        assert_eq!(record, [0x0d, 0x0c, 0x0b, 0x0a, 3, 0, 0, 0, 6, 6, 6]);
        assert_eq!(q.file_write(2, &record), Ok(()));
        assert_eq!(q.file_write_u32(2, 1), Ok(()));
        q.msg_dereference(6);
        assert_eq!(q.msg_from_bytes(Some(&[1, 2])), 2);
        assert_eq!(q.msg_from_bytes(None), 0);
        assert_eq!(q.deliver(1, 6), 0);
        assert_eq!(
            *log.calls.lock().unwrap(),
            [Call::Reference(6), Call::ExportSize(6), Call::WriteU32(2, 1), Call::Dereference(6)]
        );
    }
}
