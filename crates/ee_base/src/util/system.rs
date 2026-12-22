//! The engine's shutdown list and the system's language.
//!
//! [`shutdown`] runs the registered closures last first, each removed before it runs, so one may register another.

#[cfg(not(test))]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(not(test))]
use std::sync::Mutex;

/// A registered shutdown closure. It receives whether the shutdown is forced.
type ShutdownFn = Box<dyn FnOnce(bool) + Send>;

#[cfg(not(test))]
static SHUTDOWN: Mutex<Vec<ShutdownFn>> = Mutex::new(Vec::new());
#[cfg(not(test))]
static IN_PROGRESS: AtomicBool = AtomicBool::new(false);

// This crate's tests: a list and a flag per thread. The tests of the other systems register their shutdowns (the
// Input System's, the Time Manager's, the Thread System's) from their own test threads; with one list, the test of
// the list here ran them all, among them the input shutdown while the Input System's tests were using its devices
// (PORT_LEARNINGS "The ee_base heap corruption").
#[cfg(test)]
thread_local! {
    static SHUTDOWN: std::cell::RefCell<Vec<ShutdownFn>> = const { std::cell::RefCell::new(Vec::new()) };
    static IN_PROGRESS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `body` over the list (never while a registered function runs: one may register another).
fn with_list<R>(body: impl FnOnce(&mut Vec<ShutdownFn>) -> R) -> R {
    #[cfg(not(test))]
    return body(&mut SHUTDOWN.lock().unwrap_or_else(|e| e.into_inner()));
    #[cfg(test)]
    SHUTDOWN.with_borrow_mut(body)
}

/// Adds `function` to the shutdown list. It runs once, at the next [`shutdown`].
pub fn register_shutdown(function: impl FnOnce(bool) + Send + 'static) {
    with_list(|list| list.push(Box::new(function)));
}

/// Runs the registered closures, last first, and marks the shutdown as in progress.
pub fn shutdown(forced: bool) {
    #[cfg(not(test))]
    IN_PROGRESS.store(true, Ordering::SeqCst);
    #[cfg(test)]
    IN_PROGRESS.set(true);
    while let Some(function) = with_list(Vec::pop) {
        function(forced);
    }
}

/// Whether [`shutdown`] has started.
pub fn shutdown_in_progress() -> bool {
    #[cfg(not(test))]
    return IN_PROGRESS.load(Ordering::SeqCst);
    #[cfg(test)]
    IN_PROGRESS.get()
}

/// The system's language id (a Win32 LANGID).
pub fn os_language() -> u16 {
    crate::plat_core::message::system_language_id()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static CALLS: AtomicU32 = AtomicU32::new(0);

    fn first(forced: bool) {
        assert!(forced);
        CALLS.fetch_add(1, Ordering::SeqCst);
        assert_eq!(CALLS.load(Ordering::SeqCst), 3, "the first registered runs last");
    }
    fn second(_: bool) {
        CALLS.fetch_add(1, Ordering::SeqCst);
        // registered during the shutdown: runs next
        register_shutdown(third);
    }
    fn third(_: bool) {
        CALLS.fetch_add(1, Ordering::SeqCst);
        assert_eq!(CALLS.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn shutdown_consumes_each_registered_context_once() {
        let (tx, rx) = std::sync::mpsc::channel();
        register_shutdown(move |forced| tx.send(forced).unwrap());
        shutdown(true);
        assert_eq!(rx.recv(), Ok(true));
        assert!(rx.recv().is_err());
    }

    #[test]
    fn shutdown_runs_last_first() {
        assert!(!shutdown_in_progress());
        register_shutdown(first);
        register_shutdown(second);
        shutdown(true);
        assert_eq!(CALLS.load(Ordering::SeqCst), 3);
        assert!(shutdown_in_progress());
    }

    /// A shutdown run by one test must not run what another test's thread registered: that freed the Input System's
    /// devices under its tests (the list is per thread in this crate's tests).
    #[test]
    fn another_threads_shutdown_does_not_run_this_threads_functions() {
        static RAN: AtomicU32 = AtomicU32::new(0);
        fn mine(_: bool) {
            RAN.fetch_add(1, Ordering::SeqCst);
        }
        register_shutdown(mine);
        std::thread::spawn(|| shutdown(false)).join().unwrap();
        assert_eq!(RAN.load(Ordering::SeqCst), 0);
        assert!(!shutdown_in_progress());
        shutdown(false);
        assert_eq!(RAN.load(Ordering::SeqCst), 1);
    }
}
