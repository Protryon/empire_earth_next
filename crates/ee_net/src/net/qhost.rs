//! The calls out of the client-side message queues (`lagloss`, `recplay`): the engine's events, threads, clock and
//! floating-point control, the messages, the owner's callbacks and the record files, in the original's terms. One
//! host serves both objects; the C++ owner (the client, the server) answers them.

use std::sync::{Mutex, PoisonError};

use ee_base::fs;

use crate::net::handles::NetError;

/// A C++ `NEMessage*` (0: none).
pub type Msg = usize;

/// `kTSWaitInfinite`
pub const WAIT_INFINITE: u32 = 0xffff_ffff;

/// What a wait on one event ended with (`TSEvent::Wait`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    Set,
    TimedOut,
    /// No such event (the engine's other errors).
    Failed,
}

/// What a wait on several events ended with (`TSEvent::WaitAny`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitAny {
    /// The index of the set event (the lowest).
    Set(usize),
    TimedOut,
    Failed,
}

/// The engine's numbers for the waits, as the goldens recorded them.
#[cfg(test)]
pub(crate) mod recorded {
    use super::{Wait, WaitAny};

    /// 0 set, 0x11 (`kErrorTimeout`) timed out, any other failed.
    pub fn wait(status: i64) -> Wait {
        match status {
            0 => Wait::Set,
            0x11 => Wait::TimedOut,
            _ => Wait::Failed,
        }
    }

    /// An index, -1 (`kTSWaitTimeout`) timed out, any other negative number failed.
    pub fn wait_any(status: i64) -> WaitAny {
        match status {
            -1 => WaitAny::TimedOut,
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

/// What a started thread runs; it holds the object it works on.
pub type ThreadBody = Box<dyn FnOnce() + Send>;

/// `run` as a thread's body, with `lost` for when it does not come to its end: it panicked, or the thread could not be
/// started. Whoever starts or stops the thread waits, without a limit, for an event that `run` would have set.
pub fn thread_body(run: impl FnOnce() + Send + 'static, lost: impl FnOnce() + Send + 'static) -> ThreadBody {
    struct Lost<F: FnOnce()>(Option<F>);
    impl<F: FnOnce()> Lost<F> {
        fn ended(mut self) {
            self.0 = None;
        }
    }
    impl<F: FnOnce()> Drop for Lost<F> {
        fn drop(&mut self) {
            if let Some(lost) = self.0.take() {
                // (a second panic here would end the program)
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(lost));
            }
        }
    }
    let lost = Lost(Some(lost));
    Box::new(move || {
        run();
        lost.ended();
    })
}

/// Which thread a `thread_new` starts (the recorded runs tell them apart by it): `LagLoss::lag_thread` and
/// `RecPlay::playback_thread`.
pub const THREAD_LAG: u32 = 0;
pub const THREAD_PLAYBACK: u32 = 1;

/// Which queue hands its owner a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// The lag simulator, a received message
    Received,
    /// The recorder, a message to process
    Played,
}

pub trait QHost {
    /// The engine's event (`TSEvent`) as this host makes it.
    type Event: Clone + Send + Sync + 'static;
    /// The engine's thread (`TSThread`) as this host starts it.
    type Thread: Send + Sync + 'static;
    /// A record file (`FSFileSpec*`) the caller owns: the game's [`ee_base::fs::FileHandle`].
    type File: Copy + Send + Sync + 'static;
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
    /// `TSScheduler::CreateThread` of `kind` over `body`: None when it could not start
    fn thread_new(&self, kind: u32, body: ThreadBody) -> Option<Self::Thread>;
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
    /// A message on to the queue's owner
    fn deliver(&self, from: Delivery, m: Msg);
    /// The lag simulator's message sent by its owner
    fn send(&self, m: Msg) -> Result<(), NetError>;
    fn file_create(&self, f: Self::File) -> fs::Result<()>;
    fn file_delete(&self, f: Self::File) -> fs::Result<()>;
    fn file_open(&self, f: Self::File, access: FileAccess) -> fs::Result<()>;
    fn file_close(&self, f: Self::File);
    fn file_write(&self, f: Self::File, data: &[u8]) -> fs::Result<()>;
    fn file_write_u32(&self, f: Self::File, value: u32) -> fs::Result<()>;
    /// `Read(unsigned long&)`
    fn file_read_u32(&self, f: Self::File) -> fs::Result<u32>;
    /// The playback's file ended inside its start time or a message (the original's verifications at `line` ended the
    /// process). The playback goes on to the read that ends it.
    fn record_cut_short(&self, _line: u32) {}
    /// How many bytes the file had for `buf`.
    fn file_read(&self, f: Self::File, buf: &mut [u8]) -> fs::Result<usize>;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
    use std::sync::Arc;

    #[test]
    fn a_thread_body_reports_only_an_end_it_did_not_reach() {
        let lost = Arc::new(AtomicU32::new(0));
        let body = |run: fn()| {
            let lost = lost.clone();
            thread_body(run, move || {
                lost.fetch_add(1, SeqCst);
            })
        };
        body(|| {})();
        assert_eq!(lost.load(SeqCst), 0, "it ended");
        assert!(std::thread::spawn(body(|| panic!("the thread dies"))).join().is_err());
        assert_eq!(lost.load(SeqCst), 1, "it panicked");
        drop(body(|| {}));
        assert_eq!(lost.load(SeqCst), 2, "it never started");
    }
}
