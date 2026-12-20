//! The media use count of the database objects that load their media on first use and release it with the last
//! user: `EEButtonObject`, `EESoundObject`, `EEGraphicObject`, `EETerrainTable` (its mesh textures), `EEMusicObject`
//! (its score) and `EEUnitClassUpgrade` (its media and its buttons). Each class repeated the same pattern around its
//! unit's database lock; here it is once.
//!
//! - **acquire**: under the lock, the first user sets the count to 1 and the loading flag, leaves the lock and loads;
//!   a failed load may reset the count (the buttons, the scores); back under the lock the `after` step runs (the
//!   terrain attaches its textures to the mesh) and the flag clears. A later user counts itself and waits (polling the
//!   flag, a 1 ms sleep each time) until the first load is done, then passes through the lock once.
//! - **release**: waits for a load to end, then under the lock the last user's `unload` step runs (it may keep the
//!   use: a score the conductor cannot unload yet) and the count goes to 0; an earlier user counts down.
//! - **locked**: waits for a load to end and runs a step under the lock (the setters that swap a loaded medium).
//!
//! There is no use guard: a medium is acquired and released by separate calls (`load_media(true)` and
//! `load_media(false)` from different owners and frames), so nothing holds a scope across the use.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// A use count and its loading flag (the classes' `mMediaCount` and `mIsLoading`).
#[derive(Debug, Default)]
pub struct MediaUse {
    count: AtomicU32,
    /// Set while the first user loads (other threads poll it).
    loading: AtomicBool,
}

impl MediaUse {
    pub const fn new(count: u32, loading: bool) -> Self {
        Self { count: AtomicU32::new(count), loading: AtomicBool::new(loading) }
    }

    pub fn count(&self) -> u32 {
        self.count.load(Ordering::Relaxed)
    }

    pub fn set_count(&self, count: u32) {
        self.count.store(count, Ordering::Relaxed);
    }

    pub fn is_loading(&self) -> bool {
        self.loading.load(Ordering::Acquire)
    }

    pub fn set_loading(&self, loading: bool) {
        self.loading.store(loading, Ordering::Release);
    }

    fn wait(&self, lock: &impl MediaLock) {
        while self.is_loading() {
            lock.sleep();
        }
    }
}

/// A reentrant lock held only for media bookkeeping and callbacks that require it.
pub trait MediaLock {
    type Guard<'a>
    where
        Self: 'a;
    fn hold(&self) -> Self::Guard<'_>;
    fn sleep(&self) {
        ee_base::plat_core::time::sleep(1);
    }
}

impl MediaLock for parking_lot::ReentrantMutex<()> {
    type Guard<'a> = parking_lot::ReentrantMutexGuard<'a, ()>;
    fn hold(&self) -> Self::Guard<'_> {
        self.lock()
    }
}

/// The first use loads: see the module. Returns the load's result (`Ok` for a later user).
pub fn acquire<E>(
    usage: &MediaUse,
    lock: &impl MediaLock,
    load: impl FnOnce() -> Result<(), E>,
    after: impl FnOnce(),
    reset_on_failure: bool,
) -> Result<(), E> {
    match begin_acquire(usage, lock) {
        Acquired::Later => {
            wait_loaded(usage, lock);
            Ok(())
        }
        Acquired::First => finish_acquire(usage, lock, load(), after, reset_on_failure),
    }
}

/// Whether the caller owns the load or shares another user's load.
#[must_use = "a first user must finish the load before other users can proceed"]
#[derive(Debug, PartialEq, Eq)]
pub enum Acquired {
    /// The first user: the count is 1 and the loading flag set; it loads, then calls [`finish_acquire`].
    First,
    /// A later user, counted: [`wait_loaded`] waits for the first user's load.
    Later,
}

/// Reserve a use under the lock. The first caller marks the medium as loading and must call
/// [`finish_acquire`] once the I/O completes. A later caller waits via [`wait_loaded`] before use.
pub fn begin_acquire(usage: &MediaUse, lock: &impl MediaLock) -> Acquired {
    let _guard = lock.hold();
    if usage.count() != 0 {
        usage.set_count(usage.count().wrapping_add(1));
        return Acquired::Later;
    }
    usage.set_count(1);
    usage.set_loading(true);
    Acquired::First
}

/// A later user's wait for the first user's load, then one pass through the lock.
pub fn wait_loaded(usage: &MediaUse, lock: &impl MediaLock) {
    usage.wait(lock);
    // Synchronize with the loader's final unlock before returning.
    drop(lock.hold());
}

/// Finish the first user's load. Run `after` under the lock before clearing the flag for waiting users.
pub fn finish_acquire<E>(
    usage: &MediaUse,
    lock: &impl MediaLock,
    result: Result<(), E>,
    after: impl FnOnce(),
    reset_on_failure: bool,
) -> Result<(), E> {
    if result.is_err() && reset_on_failure {
        let _guard = lock.hold();
        usage.set_count(0);
    }
    let _guard = lock.hold();
    after();
    usage.set_loading(false);
    result
}

/// The last use unloads: see the module.
pub fn release(usage: &MediaUse, lock: &impl MediaLock, unload: impl FnOnce() -> bool) {
    usage.wait(lock);
    let _guard = lock.hold();
    match usage.count() {
        0 => {}
        1 => {
            if unload() {
                usage.set_count(0);
            }
        }
        n => usage.set_count(n - 1),
    }
}

/// Waits for a load to end and runs `step` under the lock.
pub fn locked(usage: &MediaUse, lock: &impl MediaLock, step: impl FnOnce()) {
    usage.wait(lock);
    let _guard = lock.hold();
    step();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// A recording lock: a reentrant one would be the C++'s; the tests' steps never nest.
    static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
    static GUARD: Mutex<()> = Mutex::new(());

    /// Records its steps.
    struct LogLock;

    struct LogGuard;
    impl Drop for LogGuard {
        fn drop(&mut self) {
            LOG.lock().unwrap().push("leave".into());
        }
    }
    impl MediaLock for LogLock {
        type Guard<'a> = LogGuard;
        fn hold(&self) -> LogGuard {
            LOG.lock().unwrap().push("enter".into());
            LogGuard
        }
        fn sleep(&self) {
            LOG.lock().unwrap().push("sleep".into());
        }
    }
    #[test]
    fn loading_releases_the_section_and_callbacks_can_reenter() {
        let lock = parking_lot::ReentrantMutex::new(());
        let usage = MediaUse::default();
        acquire(
            &usage,
            &lock,
            || {
                assert!(!lock.is_locked());
                Ok::<_, ()>(())
            },
            || {
                assert!(lock.is_owned_by_current_thread());
                let _nested = lock.lock();
            },
            false,
        )
        .unwrap();
        release(&usage, &lock, || {
            assert!(lock.is_owned_by_current_thread());
            true
        });
        assert!(!lock.is_locked());
        assert_eq!(usage.count(), 0);
    }

    fn ok() -> Result<(), u8> {
        LOG.lock().unwrap().push("load".into());
        Ok(())
    }
    fn fail() -> Result<(), u8> {
        LOG.lock().unwrap().push("load".into());
        Err(9)
    }
    fn after() {
        LOG.lock().unwrap().push("after".into());
    }
    fn unload() -> bool {
        LOG.lock().unwrap().push("unload".into());
        true
    }
    fn keep() -> bool {
        LOG.lock().unwrap().push("keep".into());
        false
    }

    fn lock() -> LogLock {
        LogLock
    }
    fn take() -> String {
        std::mem::take(&mut *LOG.lock().unwrap()).join(" ")
    }

    #[test]
    fn the_first_use_loads_outside_the_lock_and_the_last_unloads_inside() {
        let _g = GUARD.lock().unwrap();
        take();
        let u = MediaUse::default();
        let l = lock();
        assert_eq!(acquire(&u, &l, ok, after, false), Ok(()));
        assert_eq!(take(), "enter leave load enter after leave");
        assert_eq!((u.count(), u.is_loading()), (1, false));
        assert_eq!(acquire(&u, &l, ok, || {}, false), Ok(()));
        assert_eq!(take(), "enter leave enter leave");
        assert_eq!(u.count(), 2);
        release(&u, &l, unload);
        assert_eq!((take().as_str(), u.count()), ("enter leave", 1));
        release(&u, &l, unload);
        assert_eq!((take().as_str(), u.count()), ("enter unload leave", 0));
        release(&u, &l, unload);
        assert_eq!((take().as_str(), u.count()), ("enter leave", 0));
    }

    #[test]
    fn a_failed_load_resets_the_count_when_asked_and_a_kept_unload_keeps_it() {
        let _g = GUARD.lock().unwrap();
        take();
        let u = MediaUse::default();
        let l = lock();
        assert_eq!(acquire(&u, &l, fail, || {}, true), Err(9));
        assert_eq!(take(), "enter leave load enter leave enter leave");
        assert_eq!(u.count(), 0);
        assert_eq!(acquire(&u, &l, fail, || {}, false), Err(9));
        assert_eq!(u.count(), 1);
        take();
        release(&u, &l, keep);
        assert_eq!((take().as_str(), u.count()), ("enter keep leave", 1));
    }

    #[test]
    fn a_split_acquire_counts_at_once_and_loads_later() {
        let _g = GUARD.lock().unwrap();
        take();
        let u = MediaUse::default();
        let l = lock();
        assert_eq!(begin_acquire(&u, &l), Acquired::First);
        assert_eq!((take().as_str(), u.count(), u.is_loading()), ("enter leave", 1, true));
        // a later use while the load is still to come: counted, no load of its own
        assert_eq!(begin_acquire(&u, &l), Acquired::Later);
        assert_eq!((take().as_str(), u.count(), u.is_loading()), ("enter leave", 2, true));
        assert_eq!(finish_acquire(&u, &l, ok(), after, false), Ok(()));
        assert_eq!((take().as_str(), u.count(), u.is_loading()), ("load enter after leave", 2, false));
        wait_loaded(&u, &l);
        assert_eq!(take(), "enter leave");
        // a failed deferred load resets the count when asked, as acquire's
        let u = MediaUse::default();
        assert_eq!(begin_acquire(&u, &l), Acquired::First);
        assert_eq!(finish_acquire(&u, &l, fail(), || {}, true), Err(9));
        assert_eq!((u.count(), u.is_loading()), (0, false));
        take();
    }

    #[test]
    fn a_later_user_waits_while_the_first_loads() {
        let _g = GUARD.lock().unwrap();
        take();
        let u = Arc::new(MediaUse::new(1, true));
        let u2 = Arc::clone(&u);
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(20));
            u2.set_loading(false);
        });
        assert_eq!(acquire(&u, &lock(), ok, || {}, false), Ok(()));
        t.join().unwrap();
        let log = take();
        assert!(log.starts_with("enter leave sleep") && log.ends_with("enter leave") && !log.contains("load"), "{log}");
        assert_eq!(u.count(), 2);
        locked(&u, &lock(), after);
        assert_eq!(take(), "enter after leave");
    }
}
