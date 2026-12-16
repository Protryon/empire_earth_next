//! The game's threads and their synchronization, on `std::thread` and `std::sync` (the Low-Level Engine's Thread
//! System before): a reentrant mutex, events, a read/write lock, message threads with their queues, and the
//! scheduler's thread registry with the window-event pump of the UI thread.

pub mod handles;
pub mod held;
mod sync;
mod thread;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;

pub use handles::HandleTable;
pub use sync::{Event, ReadWriteLock, ReentrantArcGuard, ReentrantGuard, ReentrantMutex, INFINITE};
pub use thread::{priority, MessageThread, Posted, MESSAGE_QUIT, MESSAGE_USER};

/// Why a thread operation failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// No such thread, or no message.
    NotFound,
    /// The system could not start a thread.
    Spawn(std::io::ErrorKind),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotFound => f.write_str("not found"),
            Error::Spawn(kind) => write!(f, "the thread could not be started: {kind}"),
        }
    }
}

impl std::error::Error for Error {}

/// A window-event pump: true when it dispatched an event.
pub type Pump = fn() -> bool;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The registry of the game's message threads (in registration order) and the window-event pump with its thread.
pub struct Scheduler {
    threads: Mutex<Vec<Arc<MessageThread>>>,
    pump: Mutex<Option<(Pump, ThreadId)>>,
}

impl Default for Scheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl Scheduler {
    pub const fn new() -> Self {
        Scheduler { threads: Mutex::new(Vec::new()), pump: Mutex::new(None) }
    }
    fn threads(&self) -> MutexGuard<'_, Vec<Arc<MessageThread>>> {
        lock(&self.threads)
    }

    /// The registered threads, in order.
    pub fn list(&self) -> Vec<Arc<MessageThread>> {
        self.threads().clone()
    }

    /// The registered thread at `thread` (compared by address only, never read through).
    pub fn lookup(&self, thread: *const MessageThread) -> Option<Arc<MessageThread>> {
        self.threads().iter().find(|t| std::ptr::eq(Arc::as_ptr(t), thread)).cloned()
    }

    /// Registers a thread object and starts `body` on a new thread (`stack` bytes, 0 for the default).
    pub fn spawn(&self, stack: u32, body: impl FnOnce() + Send + 'static) -> Result<Arc<MessageThread>, Error> {
        self.spawn_with(stack, |_| {}, body)
    }

    /// As [`Scheduler::spawn`], with `publish` given the registered object before the thread starts (a worker may
    /// read where its creator keeps it at once). A thread that could not be started is unregistered again.
    pub fn spawn_with(
        &self,
        stack: u32,
        publish: impl FnOnce(&Arc<MessageThread>),
        body: impl FnOnce() + Send + 'static,
    ) -> Result<Arc<MessageThread>, Error> {
        let thread = Arc::new(MessageThread::new(None));
        self.threads().push(Arc::clone(&thread));
        publish(&thread);
        if let Err(e) = thread.spawn(stack, Box::new(body)) {
            let _ = self.unregister(Arc::as_ptr(&thread));
            return Err(e);
        }
        Ok(thread)
    }

    /// Registers the calling thread (one not started by the scheduler, such as the main thread).
    pub fn register_current(&self) -> Arc<MessageThread> {
        let thread = Arc::new(MessageThread::new(Some(std::thread::current().id())));
        self.threads().push(Arc::clone(&thread));
        thread
    }

    /// Unregisters a thread (compared by address only); the thread itself runs on. A null one is ignored.
    pub fn unregister(&self, thread: *const MessageThread) -> Result<(), Error> {
        if thread.is_null() {
            return Ok(());
        }
        let mut threads = self.threads();
        let index = threads.iter().position(|t| std::ptr::eq(Arc::as_ptr(t), thread)).ok_or(Error::NotFound)?;
        threads.remove(index);
        Ok(())
    }

    /// The calling thread's registry index.
    pub fn current_index(&self) -> Option<usize> {
        let id = std::thread::current().id();
        self.threads().iter().position(|t| t.id() == Some(id))
    }
    /// The calling thread's object.
    pub fn current(&self) -> Option<Arc<MessageThread>> {
        let id = std::thread::current().id();
        self.threads().iter().find(|t| t.id() == Some(id)).cloned()
    }

    /// Sets (or clears) the window-event pump; the calling thread becomes its thread.
    pub fn set_pump(&self, pump: Option<Pump>) {
        *lock(&self.pump) = pump.map(|p| (p, std::thread::current().id()));
    }
    /// Whether the calling thread is the pump's (the window events' thread; false before a pump is set).
    pub fn is_pump_thread(&self) -> bool {
        lock(&self.pump).is_some_and(|(_, id)| id == std::thread::current().id())
    }
    /// One pump call on the pump's thread -> it dispatched an event (false elsewhere or without a pump).
    pub(crate) fn pump_here(&self) -> bool {
        let Some((pump, id)) = *lock(&self.pump) else { return false };
        id == std::thread::current().id() && pump()
    }
    /// The window events waiting now, dispatched on the pump's thread.
    pub fn dispatch(&self) {
        while self.pump_here() {}
    }

    /// Registers the calling (main) thread.
    pub fn initialize(&self) {
        self.register_current();
    }
    /// Unregisters the calling thread.
    pub fn shutdown(&self) {
        if let Some(thread) = self.current() {
            let _ = self.unregister(Arc::as_ptr(&thread));
        }
    }
}

/// The game's scheduler.
pub static SCHEDULER: Scheduler = Scheduler::new();

/// Whether the calling thread is the game's window pump thread (the UI thread).
pub fn on_pump_thread() -> bool {
    SCHEDULER.is_pump_thread()
}

/// Installs the window-event pump on the calling thread.
pub fn set_event_pump(pump: Option<Pump>) {
    SCHEDULER.set_pump(pump)
}

/// Dispatches the window events waiting now (on the pump's thread; nothing elsewhere).
pub fn dispatch_window_events() {
    SCHEDULER.dispatch()
}

/// The thread system's start: its shutdown registered with the engine's shutdown list, then the calling (main)
/// thread registered.
pub fn initialize() {
    crate::util::system::register_shutdown_fn(shutdown);
    SCHEDULER.initialize();
}

/// The thread system's shutdown: unregisters the calling thread.
pub fn shutdown(_forced: bool) {
    SCHEDULER.shutdown()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering::SeqCst};

    #[test]
    fn spawned_threads_find_themselves_and_run_once() {
        static SCHED: Scheduler = Scheduler::new();
        let ran = Arc::new(AtomicU32::new(0));
        let done = Arc::new(Event::new(true));
        let (r, d) = (Arc::clone(&ran), Arc::clone(&done));
        let mut published = None;
        let thread = SCHED
            .spawn_with(
                0,
                |t| published = Some(Arc::as_ptr(t)),
                move || {
                    let me = SCHED.current().expect("registered before it runs");
                    assert!(me.is_current());
                    assert_eq!(SCHED.current_index(), Some(0));
                    r.fetch_add(1, SeqCst);
                    d.set();
                },
            )
            .unwrap();
        assert_eq!(published, Some(Arc::as_ptr(&thread)));
        done.wait();
        assert_eq!(ran.load(SeqCst), 1);
        assert!(SCHED.lookup(Arc::as_ptr(&thread)).is_some());
        assert!(SCHED.current().is_none(), "the test thread is not registered");
        assert_eq!(SCHED.unregister(Arc::as_ptr(&thread)), Ok(()));
        assert_eq!(SCHED.unregister(Arc::as_ptr(&thread)), Err(Error::NotFound));
        assert_eq!(SCHED.unregister(std::ptr::null()), Ok(()));
        assert!(SCHED.list().is_empty());
    }

    #[test]
    fn a_worker_receives_what_is_posted_to_it() {
        static SCHED: Scheduler = Scheduler::new();
        let got = Arc::new(Mutex::new(Vec::new()));
        let g = Arc::clone(&got);
        let worker = SCHED
            .spawn(64 * 1024, move || {
                let me = SCHED.current().unwrap();
                loop {
                    match me.receive(&SCHED) {
                        Ok(Posted { message: MESSAGE_QUIT, .. }) => break,
                        Ok(posted) => g.lock().unwrap().push(posted),
                        Err(_) => std::thread::yield_now(),
                    }
                }
            })
            .unwrap();
        worker.post(MESSAGE_USER + 2, 7, 8, true);
        worker.post(MESSAGE_QUIT, 0, 0, true);
        while SCHED.lookup(Arc::as_ptr(&worker)).is_some() && got.lock().unwrap().is_empty() {
            std::thread::yield_now();
        }
        assert_eq!(got.lock().unwrap()[0], Posted { message: 0x402, first: 7, second: 8 });
        SCHED.unregister(Arc::as_ptr(&worker)).unwrap();
    }

    #[test]
    fn the_registry_finds_the_registered_main_thread() {
        let sch = Scheduler::new();
        sch.initialize();
        let me = sch.current().unwrap();
        assert!(me.is_current());
        me.post(MESSAGE_USER, 1, 2, true);
        assert_eq!(me.receive(&sch), Ok(Posted { message: MESSAGE_USER, first: 1, second: 2 }));
        sch.shutdown();
        assert!(sch.current().is_none());
    }

    #[test]
    fn the_pump_thread_is_the_one_that_set_a_pump() {
        fn pump() -> bool {
            false
        }
        let s = Arc::new(Scheduler::new());
        assert!(!s.is_pump_thread(), "no pump set");
        s.set_pump(None);
        assert!(!s.is_pump_thread(), "a thread without a pump");
        s.set_pump(Some(pump));
        assert!(s.is_pump_thread());
        let other = Arc::clone(&s);
        assert!(!std::thread::spawn(move || other.is_pump_thread()).join().unwrap(), "another thread");
    }

    #[test]
    fn the_pump_runs_on_its_thread_when_nothing_is_posted() {
        static PUMPED: AtomicU32 = AtomicU32::new(0);
        fn pump() -> bool {
            PUMPED.fetch_add(1, SeqCst) < 2
        }
        let s = Scheduler::new();
        s.set_pump(Some(pump));
        let me = s.register_current();
        // a dispatched event with no queued id: nothing to report
        assert_eq!(me.receive(&s), Err(Error::NotFound));
        s.dispatch();
        assert_eq!(PUMPED.load(SeqCst), 3, "one in the receive, two in the dispatch");
    }
}
