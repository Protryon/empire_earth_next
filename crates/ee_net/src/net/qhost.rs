//! The calls out that the client and the server share: the engine's events, threads, clock and floating-point control
//! and the messages, in the original's terms.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// A message as the client, the server and their queues hold it. Whoever has one may read it; a clone holds the same
/// message, and the last holder's end frees it.
pub trait Message: Clone + Send + Sync + 'static {}

impl<T: Clone + Send + Sync + 'static> Message for T {}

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
    use std::time::Duration;

    /// A timeout in milliseconds, 0xffffffff for none.
    pub fn timeout(timeout: Option<Duration>) -> u32 {
        timeout.map_or(u32::MAX, |timeout| timeout.as_millis().try_into().unwrap())
    }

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

/// A thread the client or the server starts and frees: empty outside that span.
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

/// The threads that the client and the server run on. The recorded sessions tell them apart by these numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommThread {
    ClientMain = 4,
    ClientReceive = 5,
    ServerMain = 7,
    ServerSend = 8,
}

impl CommThread {
    /// The thread's name for the system.
    pub fn name(self) -> &'static str {
        match self {
            Self::ClientMain | Self::ServerMain => "CommMain",
            Self::ClientReceive => "CommRecv",
            Self::ServerSend => "CommSend",
        }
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

pub trait QHost {
    /// The engine's event (`TSEvent`) as this host makes it.
    type Event: Clone + Send + Sync + 'static;
    /// The engine's thread (`TSThread`) as this host starts it.
    type Thread: Send + Sync + 'static;
    /// The game's and the engine's messages.
    type Msg: Message;
    /// `TMGetTime`
    fn time(&self) -> u32;
    /// `ESVERIFY_AT(false, line)` of the original unit (`unit`: 3 NESynchronousClient.cpp, 4 NESynchronousServer.cpp); the game's verification ends the process
    fn verify(&self, unit: u32, line: u32);
    /// A thread loop's top: the rounding mode set back to nearest when a library changed it
    fn round_to_nearest(&self);
    /// `TSScheduler::CreateEvent` (manually reset)
    fn event_new(&self) -> Self::Event;
    fn event_set(&self, e: &Self::Event);
    fn event_clear(&self, e: &Self::Event);
    /// `TSEvent::Wait`
    fn event_wait(&self, e: &Self::Event, timeout: Option<Duration>) -> Wait;
    /// `TSScheduler::CreateThread` over `body`: None when it could not start
    fn thread_new(&self, thread: CommThread, body: ThreadBody) -> Option<Self::Thread>;
    /// `TSScheduler::DestroyThread`
    fn thread_free(&self, t: Self::Thread);
    fn msg_export_size(&self, m: &Self::Msg) -> u32;
    /// `NEMessage::ConvertMemoryToMessage` (None: the bytes are no message)
    fn msg_from_bytes(&self, data: &[u8]) -> Option<Self::Msg>;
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
