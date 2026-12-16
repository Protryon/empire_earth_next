//! Host op enums and safe host adapters for the Network Engine's Rust objects (`msgmgr`, `lagloss`, `recplay`).

use crate::net::msgmgr::{File, Host, Msg};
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

/// A message manager's calls out (`msgmgr::Host`); a, b, c, d as each op says, the answer as isize.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeNetMmOp {
    /// a message: Reference()
    MsgReference = 0,
    /// a message: Dereference()
    MsgDereference = 1,
    /// a message -> GetType()
    MsgType = 2,
    /// a sent message, a response -> sent->IsResponse(response)
    MsgIsResponse = 3,
    /// a message -> GetOriginatingSlot()
    MsgSlot = 4,
    /// a slot, a message: exported and sent by the protocol's SendTo -> its result
    MsgSendTo = 5,
    /// a communications tick -> GetCurrentCommunicationsTick()
    MsgTick = 6,
    /// a kind (tick, pause, unpause), the server's message -> its response from the server's slot (one reference)
    NewResponse = 7,
    /// -> the server's mLastTickReceived
    LastTick = 8,
    /// a tick: the server's mLastTickReceived = tick
    SetLastTick = 9,
    /// -> the server's mNumberOfCTsProcessedInPhysics
    CtsProcessed = 10,
    /// -> GetAveragePhysicsUpdateTime()
    AvgPhysics = 11,
    /// a message: ProcessSystemMessage(message)
    ProcessSystemMessage = 12,
    /// mSendThreadForceCTEvent->Set()
    ForceCt = 13,
    /// -> mLastCTMessageID
    LastCtMessageId = 14,
    /// number, type, timeout, retries: the server's send-to-all-and-wait fields, then mWaitForResponseEvent->Set()
    StartSendToAllAndWait = 15,
    /// -> TMGetTime()
    Time = 16,
    /// a slot: ResetClientConnection(slot)
    ResetClientConnection = 17,
    /// slot, percent, transfer id, status: HandleXferStatus
    XferStatus = 18,
    /// slot, status, data, size: an NEMXferMessage sent by XferSendTo -> 1 when it went
    XferSend = 19,
    /// an FSFileSpec& -> a new FSFileSpec, its copy
    FileClone = 20,
    /// a copy: deleted
    FileFree = 21,
    /// a copy -> GetIsOpen()
    FileIsOpen = 22,
    /// a copy -> 1 when Open(kFileAccessRead) is kErrorOK
    FileOpen = 23,
    /// a copy: Close()
    FileClose = 24,
    /// a copy -> GetLength()
    FileLength = 25,
    /// a copy, a 1 KB buffer -> the size Read gave, or -1 when it failed
    FileRead = 26,
    /// a copy, a buffer ptr, its len -> bytes written into buffer
    FileName = 27,
}

pub type EeNetMmHostFn = fn(ctx: usize, op: EeNetMmOp, a: usize, b: usize, c: usize, d: usize) -> isize;

/// The message manager's calls out as one function.
pub trait MmCall {
    fn mm_call(&self, op: EeNetMmOp, a: usize, b: usize, c: usize, d: usize) -> isize;
    fn mm_xfer_send(&self, slot: u8, status: u8, data: &[u8]) -> bool;
    fn mm_file_read(&self, f: File, buf: &mut [u8; 0x400]) -> Option<u32>;
    fn mm_file_name(&self, f: File) -> Vec<u8>;
}

/// The manager's host (`msgmgr::Host`) over a call.
pub struct MmVia<C: MmCall>(pub C);

impl<C: MmCall> MmVia<C> {
    fn call(&self, op: EeNetMmOp, a: usize, b: usize, c: usize, d: usize) -> isize {
        self.0.mm_call(op, a, b, c, d)
    }
}

impl<C: MmCall> Host for MmVia<C> {
    fn msg_reference(&self, m: Msg) {
        self.call(EeNetMmOp::MsgReference, m, 0, 0, 0);
    }
    fn msg_dereference(&self, m: Msg) {
        self.call(EeNetMmOp::MsgDereference, m, 0, 0, 0);
    }
    fn msg_type(&self, m: Msg) -> u8 {
        self.call(EeNetMmOp::MsgType, m, 0, 0, 0) as u8
    }
    fn msg_is_response(&self, sent: Msg, resp: Msg) -> bool {
        self.call(EeNetMmOp::MsgIsResponse, sent, resp, 0, 0) != 0
    }
    fn msg_slot(&self, m: Msg) -> u8 {
        self.call(EeNetMmOp::MsgSlot, m, 0, 0, 0) as u8
    }
    fn msg_send_to(&self, slot: u8, m: Msg) -> u32 {
        self.call(EeNetMmOp::MsgSendTo, slot as usize, m, 0, 0) as u32
    }
    fn msg_tick(&self, m: Msg) -> u32 {
        self.call(EeNetMmOp::MsgTick, m, 0, 0, 0) as u32
    }
    fn new_response(&self, kind: u8, m: Msg) -> Msg {
        self.call(EeNetMmOp::NewResponse, kind as usize, m, 0, 0) as Msg
    }
    fn last_tick(&self) -> i32 {
        self.call(EeNetMmOp::LastTick, 0, 0, 0, 0) as i32
    }
    fn set_last_tick(&self, tick: u32) {
        self.call(EeNetMmOp::SetLastTick, tick as usize, 0, 0, 0);
    }
    fn cts_processed(&self) -> u32 {
        self.call(EeNetMmOp::CtsProcessed, 0, 0, 0, 0) as u32
    }
    fn avg_physics(&self) -> u32 {
        self.call(EeNetMmOp::AvgPhysics, 0, 0, 0, 0) as u32
    }
    fn process_system_message(&self, m: Msg) {
        self.call(EeNetMmOp::ProcessSystemMessage, m, 0, 0, 0);
    }
    fn force_ct(&self) {
        self.call(EeNetMmOp::ForceCt, 0, 0, 0, 0);
    }
    fn last_ct_message_id(&self) -> u32 {
        self.call(EeNetMmOp::LastCtMessageId, 0, 0, 0, 0) as u32
    }
    fn start_send_to_all_and_wait(&self, number: u32, kind: u8, timeout: u32, retries: u32) {
        self.call(EeNetMmOp::StartSendToAllAndWait, number as usize, kind as usize, timeout as usize, retries as usize);
    }
    fn time(&self) -> u32 {
        self.call(EeNetMmOp::Time, 0, 0, 0, 0) as u32
    }
    fn reset_client_connection(&self, slot: u8) {
        self.call(EeNetMmOp::ResetClientConnection, slot as usize, 0, 0, 0);
    }
    fn xfer_status(&self, slot: u8, percent: u8, id: u32, status: u8) {
        self.call(EeNetMmOp::XferStatus, slot as usize, percent as usize, id as usize, status as usize);
    }
    fn xfer_send(&self, slot: u8, status: u8, data: &[u8]) -> bool {
        self.0.mm_xfer_send(slot, status, data)
    }
    fn file_clone(&self, spec: usize) -> File {
        self.call(EeNetMmOp::FileClone, spec, 0, 0, 0) as File
    }
    fn file_free(&self, f: File) {
        self.call(EeNetMmOp::FileFree, f, 0, 0, 0);
    }
    fn file_is_open(&self, f: File) -> bool {
        self.call(EeNetMmOp::FileIsOpen, f, 0, 0, 0) != 0
    }
    fn file_open(&self, f: File) -> bool {
        self.call(EeNetMmOp::FileOpen, f, 0, 0, 0) != 0
    }
    fn file_close(&self, f: File) {
        self.call(EeNetMmOp::FileClose, f, 0, 0, 0);
    }
    fn file_length(&self, f: File) -> u32 {
        self.call(EeNetMmOp::FileLength, f, 0, 0, 0) as u32
    }
    fn file_read(&self, f: File, buf: &mut [u8; 0x400]) -> Option<u32> {
        self.0.mm_file_read(f, buf)
    }
    fn file_name(&self, f: File) -> Vec<u8> {
        self.0.mm_file_name(f)
    }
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
mod tests {
    use super::*;
    use crate::net::qhost::{export_timestamped, ERROR_ALREADY_EXISTS, ERROR_OK};
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    /// One typed call the queues made on the game.
    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Call {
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
    struct Log {
        calls: Mutex<Vec<Call>>,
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

    fn io() -> MessageIo {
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
