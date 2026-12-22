//! The game's message I/O and the queues' host adapter for the Network Engine's Rust objects (`lagloss`, `recplay`).

use crate::net::msgmgr::Msg;
use crate::net::native;
use ee_base::fs::{self, FileHandle};

use crate::net::handles::NetError;
use crate::net::qhost::{Delivery, FileAccess, Msg as QMsg, QHost, ThreadBody, Wait};

/// Shared operations for the lock-step client, server, and playback queues.
/// A received packet is decoded by the session that owns the network queue.
pub type MessageImporter = dyn Fn(&[u8]) -> Msg + Send + Sync;
/// Makes the received transfer's file, open for writing (None: none made).
pub type TransferFileMaker = dyn Fn(&[u8], u32) -> Option<FileHandle> + Send + Sync;

/// Message and file handles are opaque. The caller owns all buffers, including
/// the returned transfer block, so callbacks never retain temporary addresses.
pub struct MessageIo {
    pub export: fn(Msg) -> Vec<u8>,
    pub import: Box<MessageImporter>,
    pub make_fixed: fn(u8, &[u32]) -> Msg,
    /// The tick a message sent to all is waited for with (none for a type without one).
    pub wait_id: fn(Msg) -> Option<u32>,
    /// A tick's or its response's input by number.
    pub player_input: fn(Msg, u32) -> Option<Msg>,
    pub import_transfer: fn(&[u8]) -> Msg,
    pub transfer_data: fn(Msg) -> Vec<u8>,
    pub set_transfer_data: fn(Msg, &[u8]),
    /// The received transfer's file, made and open for writing (None: none made).
    pub create_transfer_file: Box<TransferFileMaker>,
    pub file_name: fn(FileHandle) -> Vec<u8>,
    /// How many bytes were written.
    pub file_write: fn(FileHandle, &[u8]) -> fs::Result<usize>,
    /// How many bytes were read.
    pub file_read: fn(FileHandle, &mut [u8]) -> fs::Result<usize>,
    pub file_read_u32: fn(FileHandle) -> fs::Result<u32>,
}

/// What the game serves the queues (`lagloss`, `recplay`): its messages' reference counts and sizes, and the record
/// file. Each operation takes its own arguments; a record-file status is the file system's `Result`.
/// The clock, events, threads, verification and floating-point control are the engine's own (`native.rs`).
pub trait QueueServices: Send + Sync {
    /// `NEMessage::Reference`
    fn msg_reference(&self, m: QMsg);
    /// `NEMessage::Dereference`
    fn msg_dereference(&self, m: QMsg);
    /// `NEMessage::ExportSize`
    fn msg_export_size(&self, m: QMsg) -> u32;
    /// `FSFileSpec::Create`
    fn file_create(&self, f: FileHandle) -> fs::Result<()>;
    /// `FSFileSpec::Delete`
    fn file_delete(&self, f: FileHandle) -> fs::Result<()>;
    /// `FSFileSpec::Open(access)`
    fn file_open(&self, f: FileHandle, access: FileAccess) -> fs::Result<()>;
    /// `FSFileSpec::Close`
    fn file_close(&self, f: FileHandle);
    /// `FSFileSpec::Write(unsigned long)`: four bytes
    fn file_write_u32(&self, f: FileHandle, value: u32) -> fs::Result<()>;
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
    type File = FileHandle;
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
    fn thread_new(&self, _kind: u32, body: ThreadBody) -> Option<native::Thread> {
        native::thread_new(body)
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
    fn deliver(&self, _from: Delivery, _m: QMsg) {}
    fn send(&self, _m: QMsg) -> Result<(), NetError> {
        Ok(())
    }
    fn file_create(&self, f: FileHandle) -> fs::Result<()> {
        self.services.file_create(f)
    }
    fn file_delete(&self, f: FileHandle) -> fs::Result<()> {
        self.services.file_delete(f)
    }
    fn file_open(&self, f: FileHandle, access: FileAccess) -> fs::Result<()> {
        self.services.file_open(f, access)
    }
    fn file_close(&self, f: FileHandle) {
        self.services.file_close(f)
    }
    fn file_write(&self, f: FileHandle, data: &[u8]) -> fs::Result<()> {
        (self.io.file_write)(f, data).map(drop)
    }
    fn file_write_u32(&self, f: FileHandle, value: u32) -> fs::Result<()> {
        self.services.file_write_u32(f, value)
    }
    fn file_read_u32(&self, f: FileHandle) -> fs::Result<u32> {
        (self.io.file_read_u32)(f)
    }
    fn file_read(&self, f: FileHandle, buf: &mut [u8]) -> fs::Result<usize> {
        (self.io.file_read)(f, buf)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::net::qhost::export_timestamped;
    use ee_base::fs::spec::TempSpec;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    /// One typed call the queues made on the game.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) enum Call {
        Reference(QMsg),
        Dereference(QMsg),
        ExportSize(QMsg),
        Create(FileHandle),
        Delete(FileHandle),
        Open(FileHandle, FileAccess),
        Close(FileHandle),
        WriteU32(FileHandle, u32),
    }

    /// Logs every call in order and answers the record-file calls from a script.
    #[derive(Default)]
    pub(crate) struct Log {
        pub(crate) calls: Mutex<Vec<Call>>,
        answers: Mutex<VecDeque<fs::Result<()>>>,
    }

    impl Log {
        fn file(&self, call: Call) -> fs::Result<()> {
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
        fn file_create(&self, f: FileHandle) -> fs::Result<()> {
            self.file(Call::Create(f))
        }
        fn file_delete(&self, f: FileHandle) -> fs::Result<()> {
            self.file(Call::Delete(f))
        }
        fn file_open(&self, f: FileHandle, access: FileAccess) -> fs::Result<()> {
            self.file(Call::Open(f, access))
        }
        fn file_close(&self, f: FileHandle) {
            self.calls.lock().unwrap().push(Call::Close(f));
        }
        fn file_write_u32(&self, f: FileHandle, value: u32) -> fs::Result<()> {
            self.file(Call::WriteU32(f, value))
        }
    }

    pub(crate) fn io() -> MessageIo {
        MessageIo {
            export: |m| vec![m as u8; 3],
            import: Box::new(|bytes| bytes.len()),
            make_fixed: |_, _| 0,
            wait_id: |_| None,
            player_input: |_, _| None,
            import_transfer: |_| 0,
            transfer_data: |_| Vec::new(),
            set_transfer_data: |_, _| {},
            create_transfer_file: Box::new(|_, _| None),
            file_name: |_| Vec::new(),
            file_write: |_, data| Ok(data.len()),
            file_read: |_, _| Ok(0),
            file_read_u32: |_| Ok(0),
        }
    }

    fn adapter(answers: &[fs::Result<()>]) -> (QueueAdapter, Arc<Log>) {
        let log = Arc::new(Log::default());
        log.answers.lock().unwrap().extend(answers.iter().copied());
        (QueueAdapter { services: Box::new(log.clone()), io: io() }, log)
    }

    fn err(code: i32) -> fs::Result<()> {
        fs::Error::check(code)
    }

    /// A file the test names (the queues and the logging services never use it).
    pub(crate) fn file() -> FileHandle {
        FileHandle::own(TempSpec::default())
    }

    #[test]
    fn file_access_values() {
        assert_eq!((FileAccess::Read.bits(), FileAccess::Write.bits()), (1, 2));
    }

    /// `RecordMode(FSFileSpec*)`'s calls in its order: each reaches the game once, in order, and each error code
    /// comes back to the queue unchanged.
    #[test]
    fn record_file_calls_keep_their_order_and_error_codes() {
        let (q, log) = adapter(&[Err(fs::Error::AlreadyExists), Ok(()), err(5), Ok(()), err(-7)]);
        let (nine, four) = (file(), file());
        assert_eq!(q.file_create(nine), Err(fs::Error::AlreadyExists));
        assert_eq!(q.file_delete(nine), Ok(()));
        assert_eq!(q.file_create(nine).map_err(fs::Error::code), Err(5));
        assert_eq!(q.file_open(nine, FileAccess::Write), Ok(()));
        assert_eq!(q.file_write_u32(nine, 0x1234_5678).map_err(fs::Error::code), Err(-7));
        q.file_close(nine);
        assert_eq!(q.file_open(four, FileAccess::Read), Ok(()));
        assert_eq!(
            *log.calls.lock().unwrap(),
            [
                Call::Create(nine),
                Call::Delete(nine),
                Call::Create(nine),
                Call::Open(nine, FileAccess::Write),
                Call::WriteU32(nine, 0x1234_5678),
                Call::Close(nine),
                Call::Open(four, FileAccess::Read),
            ]
        );
        nine.free();
        four.free();
    }

    /// The message calls interleave with the record-file calls in the order the queue made them; the export's bytes
    /// and the record's own writes stay with the message I/O.
    #[test]
    fn message_calls_interleave_in_queue_order() {
        let (q, log) = adapter(&[]);
        q.msg_reference(6);
        let record = export_timestamped(&q, 6, 0x0a0b_0c0d);
        assert_eq!(record, [0x0d, 0x0c, 0x0b, 0x0a, 3, 0, 0, 0, 6, 6, 6]);
        let two = file();
        assert_eq!(q.file_write(two, &record), Ok(()));
        assert_eq!(q.file_write_u32(two, 1), Ok(()));
        q.msg_dereference(6);
        assert_eq!(q.msg_from_bytes(Some(&[1, 2])), 2);
        assert_eq!(q.msg_from_bytes(None), 0);
        q.deliver(Delivery::Received, 6);
        assert_eq!(q.send(6), Ok(()));
        assert_eq!(
            *log.calls.lock().unwrap(),
            [Call::Reference(6), Call::ExportSize(6), Call::WriteU32(two, 1), Call::Dereference(6)]
        );
        two.free();
    }
}
