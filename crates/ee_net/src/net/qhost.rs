//! The calls out of the client-side message queues (`lagloss`, `recplay`): the engine's events, threads, clock and
//! floating-point control, the messages, the owner's callbacks and the record files, in the original's terms. One
//! host serves both objects; the C++ owner (the client, the server) answers them.

use std::sync::{Mutex, PoisonError};

/// A C++ `NEMessage*` (0: none).
pub type Msg = usize;
/// A C++ `FSFileSpec*` the caller owns (0: none).
pub type FileH = usize;

pub const ERROR_OK: i32 = 0;
pub const ERROR_ALREADY_EXISTS: i32 = 2;
pub const ERROR_TIMEOUT: i32 = 0x11;
/// `kTSWaitInfinite`
pub const WAIT_INFINITE: u32 = 0xffff_ffff;
/// `kTSWaitTimeout`: a wait on several events that timed out (`WaitAny::from_status`)
pub const WAIT_ANY_TIMEOUT: i32 = -1;

/// What a wait on one event ended with (`TSEvent::Wait`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    Set,
    TimedOut,
    /// No such event (the engine's other errors).
    Failed,
}

impl Wait {
    /// The engine's status: kErrorOK set, kErrorTimeout timed out, any other failed.
    pub fn from_status(status: i32) -> Self {
        match status {
            ERROR_OK => Wait::Set,
            ERROR_TIMEOUT => Wait::TimedOut,
            _ => Wait::Failed,
        }
    }
}

/// What a wait on several events ended with (`TSEvent::WaitAny`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitAny {
    /// The index of the set event (the lowest).
    Set(usize),
    TimedOut,
    Failed,
}

impl WaitAny {
    /// The engine's answer: an index, [`WAIT_ANY_TIMEOUT`], or another negative value (failed).
    pub fn from_status(status: i32) -> Self {
        match status {
            WAIT_ANY_TIMEOUT => WaitAny::TimedOut,
            _ => usize::try_from(status).map_or(WaitAny::Failed, WaitAny::Set),
        }
    }
}

/// An event a queue makes and frees while its other threads may signal it: empty outside that span.
pub struct EventSlot<E>(Mutex<Option<E>>);

impl<E: Clone> Default for EventSlot<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E: Clone> EventSlot<E> {
    pub const fn new() -> Self {
        EventSlot(Mutex::new(None))
    }
    pub fn get(&self) -> Option<E> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
    pub fn put(&self, event: E) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(event);
    }
    pub fn take(&self) -> Option<E> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
    pub fn is_some(&self) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).is_some()
    }
    /// `Set()` (nothing while empty).
    pub fn set<H: QHost<Event = E> + ?Sized>(&self, host: &H) {
        if let Some(e) = self.get() {
            host.event_set(&e);
        }
    }
    /// `Clear()` (nothing while empty).
    pub fn clear<H: QHost<Event = E> + ?Sized>(&self, host: &H) {
        if let Some(e) = self.get() {
            host.event_clear(&e);
        }
    }
    /// `Wait(timeout)`: failed while empty (the original's wait on no event).
    pub fn wait<H: QHost<Event = E> + ?Sized>(&self, host: &H, timeout: u32) -> Wait {
        self.get().map_or(Wait::Failed, |e| host.event_wait(&e, timeout))
    }
    /// `DestroyEvent`: emptied.
    pub fn free<H: QHost<Event = E> + ?Sized>(&self, host: &H) {
        if let Some(e) = self.take() {
            host.event_free(&e);
        }
    }
}

/// A thread a queue starts and frees: empty outside that span.
pub struct ThreadSlot<T>(Mutex<Option<T>>);

impl<T> Default for ThreadSlot<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> ThreadSlot<T> {
    pub const fn new() -> Self {
        ThreadSlot(Mutex::new(None))
    }
    pub fn put(&self, thread: Option<T>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = thread;
    }
    pub fn take(&self) -> Option<T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
    pub fn is_some(&self) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).is_some()
    }
    /// `f` with the thread (nothing while empty).
    pub fn with(&self, f: impl FnOnce(&T)) {
        if let Some(t) = self.0.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
            f(t);
        }
    }
    /// `DestroyThread`: emptied.
    pub fn free<H: QHost<Thread = T> + ?Sized>(&self, host: &H) {
        if let Some(t) = self.take() {
            host.thread_free(t);
        }
    }
}

/// How a record file is opened (`kFileAccessRead` / `kFileAccessWrite`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAccess {
    Read = 1,
    Write = 2,
}

impl FileAccess {
    /// The engine's `FSFileAccess` value.
    pub fn bits(self) -> u32 {
        self as u32
    }
}

/// A failed record-file operation: the engine's nonzero error code (`kErrorAlreadyExists`, ...), kept as it came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileError(core::num::NonZeroI32);

impl FileError {
    pub const ALREADY_EXISTS: Self = Self(core::num::NonZeroI32::new(ERROR_ALREADY_EXISTS).unwrap());

    /// The engine's code.
    pub fn code(self) -> i32 {
        self.0.get()
    }

    /// An engine status: `Ok` for kErrorOK, the code otherwise.
    pub fn check(status: i32) -> Result<(), FileError> {
        core::num::NonZeroI32::new(status).map_or(Ok(()), |code| Err(Self(code)))
    }

    /// A result as the engine's status (kErrorOK or the code).
    pub fn status(result: Result<(), FileError>) -> i32 {
        result.err().map_or(ERROR_OK, Self::code)
    }
}

/// The thread a `thread_new` starts: its body is `LagLoss::lag_thread` / `RecPlay::playback_thread` of `obj`.
pub const THREAD_LAG: u32 = 0;
pub const THREAD_PLAYBACK: u32 = 1;

/// The owner's callbacks (`deliver`'s kind).
pub const DELIVER_LAG_RECEIVE: u32 = 0;
pub const DELIVER_LAG_SEND: u32 = 1;
pub const DELIVER_RECORD_PLAYBACK: u32 = 2;

pub trait QHost {
    /// The engine's event (`TSEvent`) as this host makes it.
    type Event: Clone + Send + Sync + 'static;
    /// The engine's thread (`TSThread`) as this host starts it.
    type Thread: Send + Sync + 'static;
    /// `TMGetTime`
    fn time(&self) -> u32;
    /// `ESVERIFY_AT(false, line)` of the original unit (`unit`: 0 NELagLossSimulator.cpp, 1 NERecordPlayback.cpp,
    /// 2 NETimestampedMessage.cpp); the game's verification ends the process
    fn verify(&self, unit: u32, line: u32);
    /// A thread's start: `UMSetFloatingPointPrecision(kFPPrecision53)`
    fn fpu_start(&self);
    /// A thread loop's top: the precision set back to 53 bits and the rounding mode to nearest when they changed
    fn fpu_check(&self);
    /// `TSScheduler::CreateEvent` (manually reset)
    fn event_new(&self) -> Self::Event;
    /// `TSScheduler::DestroyEvent`
    fn event_free(&self, e: &Self::Event);
    fn event_set(&self, e: &Self::Event);
    fn event_clear(&self, e: &Self::Event);
    /// `TSEvent::Wait`
    fn event_wait(&self, e: &Self::Event, timeout: u32) -> Wait;
    /// `TSScheduler::CreateThread` over the body of `kind` on `obj`: None when it could not start
    fn thread_new(&self, kind: u32, obj: usize) -> Option<Self::Thread>;
    fn thread_name(&self, t: &Self::Thread, name: &str);
    /// `TSScheduler::DestroyThread`
    fn thread_free(&self, t: Self::Thread);
    fn msg_reference(&self, m: Msg);
    fn msg_dereference(&self, m: Msg);
    fn msg_export_size(&self, m: Msg) -> u32;
    /// `ExportMessage`: the export's first `buf.len()` bytes in `buf` (at most), its size returned
    fn msg_export(&self, m: Msg, buf: &mut [u8]) -> u32;
    /// `NEMessage::ConvertMemoryToMessage` (None: the original's NULL buffer)
    fn msg_from_bytes(&self, data: Option<&[u8]>) -> Msg;
    /// The owner's callback of `kind` (`DELIVER_*`): the send callback's result, 0 for the others
    fn deliver(&self, kind: u32, m: Msg) -> i32;
    fn file_create(&self, f: FileH) -> Result<(), FileError>;
    fn file_delete(&self, f: FileH) -> Result<(), FileError>;
    fn file_open(&self, f: FileH, access: FileAccess) -> Result<(), FileError>;
    fn file_close(&self, f: FileH);
    fn file_write(&self, f: FileH, data: &[u8]) -> Result<(), FileError>;
    fn file_write_u32(&self, f: FileH, value: u32) -> Result<(), FileError>;
    /// `Read(unsigned long&)`: `value` keeps what it held where the read wrote nothing
    fn file_read_u32(&self, f: FileH, value: &mut u32) -> Result<(), FileError>;
    fn file_read(&self, f: FileH, buf: &mut [u8]) -> Result<(), FileError>;
}

/// `NETimestampedMessage::ExportMessage`: `[timestamp 4][message size 4][message]`, little-endian, the size from
/// `ExportSize` and the bytes from `ExportMessage` (a shorter export leaves zeros; a different size fails the
/// original's verification, NETimestampedMessage.cpp line 59).
pub fn export_timestamped<H: QHost>(host: &H, m: Msg, timestamp: u32) -> Vec<u8> {
    let size = host.msg_export_size(m);
    let total = (size as usize).wrapping_add(8);
    let mut out = vec![0u8; total];
    out[..4].copy_from_slice(&timestamp.to_le_bytes());
    out[4..8].copy_from_slice(&size.to_le_bytes());
    let written = host.msg_export(m, &mut out[8..]);
    if (written as usize).wrapping_add(8) != total {
        host.verify(2, 59);
    }
    out
}
