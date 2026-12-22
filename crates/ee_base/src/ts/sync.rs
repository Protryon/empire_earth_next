//! The game's synchronization objects on `std::sync`: a reentrant mutex (the old critical section), an event (manual
//! or automatic reset, with a wait on any of several) and a read/write lock taken and released by separate calls.
//!
//! Finite timeouts are game milliseconds: under the harness clock (`plat_core::sim_clock`, the time factor) they last
//! the factor's share of real time, as every wait of the platform layer did.

use std::marker::PhantomData;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

/// A timeout that never ends.
pub const INFINITE: u32 = u32::MAX;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The real deadline of a finite timeout in game milliseconds (none for 0 and [`INFINITE`]).
fn deadline(timeout_ms: u32) -> Option<Instant> {
    if timeout_ms == 0 || timeout_ms == INFINITE {
        return None;
    }
    let ns =
        crate::plat_core::sim_clock::real_timeout_nanoseconds(timeout_ms).unwrap_or(u64::from(timeout_ms) * 1_000_000);
    Some(Instant::now() + Duration::from_nanos(ns))
}

// ------------------------------------------------------------------------------------------------- ReentrantMutex

#[derive(Debug, Default)]
struct Ownership {
    owner: Option<ThreadId>,
    count: u32,
}

/// A mutex the owning thread may enter again (each `enter` paired with a `leave`), with no data of its own: the old
/// `TSCriticalSection`. Prefer [`ReentrantMutex::lock`]'s guard; `enter` / `leave` remain for callers that hold it
/// across functions. A `leave` by a thread that does not own it does nothing.
#[derive(Debug, Default)]
pub struct ReentrantMutex {
    state: Mutex<Ownership>,
    free: Condvar,
}

impl ReentrantMutex {
    pub const fn new() -> Self {
        ReentrantMutex { state: Mutex::new(Ownership { owner: None, count: 0 }), free: Condvar::new() }
    }

    pub fn enter(&self) {
        let me = std::thread::current().id();
        let mut s = lock(&self.state);
        while s.owner.is_some_and(|owner| owner != me) {
            s = self.free.wait(s).unwrap_or_else(PoisonError::into_inner);
        }
        s.owner = Some(me);
        s.count += 1;
    }

    /// Enters only if no other thread owns it.
    pub fn try_enter(&self) -> bool {
        let me = std::thread::current().id();
        let mut s = lock(&self.state);
        if s.owner.is_some_and(|owner| owner != me) {
            return false;
        }
        s.owner = Some(me);
        s.count += 1;
        true
    }

    pub fn leave(&self) {
        let me = std::thread::current().id();
        let mut s = lock(&self.state);
        if s.owner == Some(me) && s.count > 0 {
            s.count -= 1;
            if s.count == 0 {
                s.owner = None;
                self.free.notify_one();
            }
        }
    }

    /// Enters for the guard's lifetime.
    pub fn lock(&self) -> ReentrantGuard<'_> {
        self.enter();
        ReentrantGuard { mutex: self, _not_send: PhantomData }
    }

    /// Enters for the guard's lifetime; the guard keeps the mutex alive.
    pub fn lock_arc(self: &Arc<Self>) -> ReentrantArcGuard {
        self.enter();
        ReentrantArcGuard { mutex: Arc::clone(self), _not_send: PhantomData }
    }

    /// How many times the calling thread has entered it (0 when another thread or none owns it).
    pub fn held_by_current(&self) -> u32 {
        let s = lock(&self.state);
        if s.owner == Some(std::thread::current().id()) {
            s.count
        } else {
            0
        }
    }

    /// Leaves every entry of the calling thread -> how many there were (to [`ReentrantMutex::reenter`] later).
    pub fn leave_all(&self) -> u32 {
        let me = std::thread::current().id();
        let mut s = lock(&self.state);
        if s.owner != Some(me) {
            return 0;
        }
        let count = std::mem::take(&mut s.count);
        s.owner = None;
        self.free.notify_one();
        count
    }

    /// Enters `count` times (undoes [`ReentrantMutex::leave_all`]).
    pub fn reenter(&self, count: u32) {
        if count == 0 {
            return;
        }
        self.enter();
        lock(&self.state).count += count - 1;
    }
}

/// A [`ReentrantMutex`] entered for a scope. Left on the thread that entered it (not `Send`).
#[must_use = "the mutex is left when its guard is dropped"]
pub struct ReentrantGuard<'a> {
    mutex: &'a ReentrantMutex,
    _not_send: PhantomData<*const ()>,
}

impl Drop for ReentrantGuard<'_> {
    fn drop(&mut self) {
        self.mutex.leave();
    }
}

/// A shared [`ReentrantMutex`] entered for a scope; the guard keeps it alive (callbacks may drop its other owners).
#[must_use = "the mutex is left when its guard is dropped"]
pub struct ReentrantArcGuard {
    mutex: Arc<ReentrantMutex>,
    _not_send: PhantomData<*const ()>,
}

impl Drop for ReentrantArcGuard {
    fn drop(&mut self) {
        self.mutex.leave();
    }
}

// ---------------------------------------------------------------------------------------------------------- Event

/// A waiter of [`Event::wait_any`], registered with every event it waits on.
#[derive(Default)]
struct Waiter {
    woken: Mutex<bool>,
    wake: Condvar,
}

impl Waiter {
    fn notify(&self) {
        *lock(&self.woken) = true;
        self.wake.notify_one();
    }
}

#[derive(Default)]
struct EventState {
    signaled: bool,
    waiters: Vec<Arc<Waiter>>,
}

/// An event: set, it releases waiters; a manual-reset event stays set until [`Event::reset`], an automatic-reset one
/// is cleared by the one wait it releases.
#[derive(Default)]
pub struct Event {
    state: Mutex<EventState>,
    manual: bool,
}

impl std::fmt::Debug for Event {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Event").field("manual", &self.manual).field("set", &self.is_set()).finish()
    }
}

impl Event {
    /// An event, not set.
    pub fn new(manual: bool) -> Self {
        Event { state: Mutex::default(), manual }
    }
    pub fn is_manual(&self) -> bool {
        self.manual
    }
    pub fn is_set(&self) -> bool {
        lock(&self.state).signaled
    }
    pub fn set(&self) {
        let mut s = lock(&self.state);
        s.signaled = true;
        for waiter in &s.waiters {
            waiter.notify();
        }
    }
    pub fn reset(&self) {
        lock(&self.state).signaled = false;
    }
    /// Waits until it is set.
    pub fn wait(&self) {
        Self::wait_any(&[self], INFINITE);
    }
    /// Waits up to `timeout_ms` game milliseconds ([`INFINITE`]: forever; 0 polls) -> it was set.
    pub fn wait_timeout(&self, timeout_ms: u32) -> bool {
        Self::wait_any(&[self], timeout_ms).is_some()
    }

    /// Takes the signal if set (clearing an automatic-reset event), else registers `waiter`.
    fn take_or_register(&self, waiter: &Arc<Waiter>) -> bool {
        let mut s = lock(&self.state);
        if s.signaled {
            if !self.manual {
                s.signaled = false;
            }
            return true;
        }
        s.waiters.push(Arc::clone(waiter));
        false
    }

    fn unregister(&self, waiter: &Arc<Waiter>) {
        lock(&self.state).waiters.retain(|w| !Arc::ptr_eq(w, waiter));
    }

    /// Waits up to `timeout_ms` game milliseconds for any of `events` -> the index of the one that released it (the
    /// lowest set one), none on time-out.
    pub fn wait_any(events: &[&Event], timeout_ms: u32) -> Option<usize> {
        let deadline = deadline(timeout_ms);
        let waiter = Arc::new(Waiter::default());
        loop {
            *lock(&waiter.woken) = false;
            let mut taken = None;
            let mut registered = 0;
            for (i, event) in events.iter().enumerate() {
                if event.take_or_register(&waiter) {
                    taken = Some(i);
                    break;
                }
                registered += 1;
            }
            let woken = if taken.is_some() || timeout_ms == 0 {
                false
            } else {
                let mut woken = lock(&waiter.woken);
                loop {
                    if *woken {
                        break true;
                    }
                    match deadline {
                        None => woken = waiter.wake.wait(woken).unwrap_or_else(PoisonError::into_inner),
                        Some(deadline) => {
                            let Some(left) = deadline.checked_duration_since(Instant::now()) else { break false };
                            woken = waiter.wake.wait_timeout(woken, left).unwrap_or_else(PoisonError::into_inner).0;
                        }
                    }
                }
            };
            for event in &events[..registered] {
                event.unregister(&waiter);
            }
            if taken.is_some() {
                return taken;
            }
            if !woken {
                // the time is up: one last look, so a set that raced the deadline still counts
                return events.iter().position(|e| e.try_take());
            }
        }
    }

    /// Takes the signal if set, without waiting.
    fn try_take(&self) -> bool {
        let mut s = lock(&self.state);
        if s.signaled && !self.manual {
            s.signaled = false;
            return true;
        }
        s.signaled
    }
}

// -------------------------------------------------------------------------------------------------- ReadWriteLock

#[derive(Debug, Default)]
struct RwState {
    readers: u32,
    writer: bool,
}

/// A read/write lock taken and released by separate calls (the old `TSReadWriteLock`): readers share it, a writer
/// waits until the readers are gone. Not reentrant for writers. An unmatched unlock does nothing.
#[derive(Debug, Default)]
pub struct ReadWriteLock {
    state: Mutex<RwState>,
    changed: Condvar,
}

impl ReadWriteLock {
    pub const fn new() -> Self {
        ReadWriteLock { state: Mutex::new(RwState { readers: 0, writer: false }), changed: Condvar::new() }
    }
    fn id(&self) -> usize {
        std::ptr::from_ref(self) as usize
    }
    pub fn read_count(&self) -> u32 {
        lock(&self.state).readers
    }
    pub fn read_lock(&self) {
        let mut s = lock(&self.state);
        while s.writer {
            s = self.changed.wait(s).unwrap_or_else(PoisonError::into_inner);
        }
        s.readers += 1;
        drop(s);
        super::held::note(self.id(), 1, 0);
    }
    pub fn read_unlock(&self) {
        super::held::note(self.id(), -1, 0);
        let mut s = lock(&self.state);
        if s.readers > 0 {
            s.readers -= 1;
            if s.readers == 0 {
                self.changed.notify_all();
            }
        }
    }
    pub fn write_lock(&self) {
        let mut s = lock(&self.state);
        while s.writer || s.readers > 0 {
            s = self.changed.wait(s).unwrap_or_else(PoisonError::into_inner);
        }
        s.writer = true;
        drop(s);
        super::held::note(self.id(), 0, 1);
    }
    pub fn write_unlock(&self) {
        super::held::note(self.id(), 0, -1);
        let mut s = lock(&self.state);
        if s.writer {
            s.writer = false;
            self.changed.notify_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering::SeqCst};

    #[test]
    fn a_reentrant_mutex_counts_its_owner_and_excludes_other_threads() {
        let m = Arc::new(ReentrantMutex::new());
        m.enter();
        m.enter();
        assert_eq!(m.held_by_current(), 2);
        let other = Arc::clone(&m);
        assert!(!std::thread::spawn(move || other.try_enter()).join().unwrap());
        m.leave();
        assert_eq!(m.held_by_current(), 1);
        m.leave();
        assert_eq!(m.held_by_current(), 0);
        m.leave(); // unmatched: nothing
        let other = Arc::clone(&m);
        assert!(std::thread::spawn(move || {
            let entered = other.try_enter();
            other.leave();
            entered
        })
        .join()
        .unwrap());
    }

    #[test]
    fn a_reentrant_mutex_blocks_another_thread_until_the_last_leave() {
        let m = Arc::new(ReentrantMutex::new());
        let done = Arc::new(AtomicU32::new(0));
        m.enter();
        m.enter();
        let (m2, d2) = (Arc::clone(&m), Arc::clone(&done));
        let t = std::thread::spawn(move || {
            let _g = m2.lock();
            d2.store(1, SeqCst);
        });
        std::thread::sleep(Duration::from_millis(20));
        m.leave();
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(done.load(SeqCst), 0);
        m.leave();
        t.join().unwrap();
        assert_eq!(done.load(SeqCst), 1);
    }

    #[test]
    fn leave_all_and_reenter_restore_the_depth() {
        let m = ReentrantMutex::new();
        let _a = m.lock();
        let _b = m.lock();
        let depth = m.leave_all();
        assert_eq!((depth, m.held_by_current()), (2, 0));
        m.reenter(depth);
        assert_eq!(m.held_by_current(), 2);
    }

    #[test]
    fn an_arc_guard_keeps_the_mutex_alive() {
        let m = Arc::new(ReentrantMutex::new());
        let weak = Arc::downgrade(&m);
        let guard = m.lock_arc();
        drop(m);
        assert!(weak.upgrade().is_some());
        drop(guard);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn an_automatic_reset_event_releases_one_wait() {
        let e = Event::new(false);
        assert!(!e.wait_timeout(0));
        e.set();
        assert!(e.wait_timeout(0));
        assert!(!e.wait_timeout(0));
        assert!(!e.wait_timeout(10));
    }

    #[test]
    fn a_manual_reset_event_stays_set_until_reset() {
        let e = Event::new(true);
        e.set();
        assert!(e.wait_timeout(0) && e.wait_timeout(0));
        e.reset();
        assert!(!e.wait_timeout(0));
    }

    #[test]
    fn wait_any_returns_the_lowest_set_event() {
        let (a, b, c) = (Event::new(false), Event::new(true), Event::new(false));
        assert_eq!(Event::wait_any(&[&a, &b, &c], 0), None);
        c.set();
        b.set();
        assert_eq!(Event::wait_any(&[&a, &b, &c], 0), Some(1));
        b.reset();
        assert_eq!(Event::wait_any(&[&a, &b, &c], 0), Some(2));
        assert_eq!(Event::wait_any(&[&a, &b, &c], 0), None);
    }

    #[test]
    fn a_set_from_another_thread_wakes_a_waiter() {
        let events = Arc::new([Event::new(false), Event::new(false)]);
        let setter = Arc::clone(&events);
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            setter[1].set();
        });
        let [a, b] = &*events;
        assert_eq!(Event::wait_any(&[a, b], INFINITE), Some(1));
        t.join().unwrap();
        // the waiter unregistered itself
        assert!(lock(&a.state).waiters.is_empty() && lock(&b.state).waiters.is_empty());
    }

    #[test]
    fn a_timed_wait_ends() {
        // waits count game milliseconds: hold the harness clock at real time
        let _guard = crate::plat_core::test_globals();
        let e = Event::new(true);
        let start = Instant::now();
        assert!(!e.wait_timeout(30));
        assert!(start.elapsed() >= Duration::from_millis(25));
    }

    #[test]
    fn a_writer_waits_for_the_readers() {
        let l = Arc::new(ReadWriteLock::new());
        l.read_lock();
        l.read_lock();
        assert_eq!(l.read_count(), 2);
        let wrote = Arc::new(AtomicU32::new(0));
        let (l2, w2) = (Arc::clone(&l), Arc::clone(&wrote));
        let t = std::thread::spawn(move || {
            l2.write_lock();
            w2.store(1, SeqCst);
            l2.write_unlock();
        });
        std::thread::sleep(Duration::from_millis(20));
        l.read_unlock();
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(wrote.load(SeqCst), 0);
        l.read_unlock();
        t.join().unwrap();
        assert_eq!(wrote.load(SeqCst), 1);
        l.write_lock();
        l.write_unlock();
        l.write_unlock(); // unmatched: nothing
        l.read_lock();
        l.read_unlock();
    }
}
