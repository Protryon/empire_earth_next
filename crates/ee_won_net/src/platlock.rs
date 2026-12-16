//! The mutex of WON's objects (WONCommon's `CriticalSection` and `AutoCrit`): a recursive
//! [`ReentrantMutex`], lent to the objects that lock it as a raw pointer. An object owns its mutex as a
//! [`PlatLock`]; a scope holds it as a [`Held`] (released when dropped, or early with [`Held::leave`] as
//! `AutoCrit::Leave` did).

pub use ee_base::ts::ReentrantMutex;

/// A new mutex on the heap, to be freed with [`mutex_free`].
pub(crate) fn mutex_new() -> *mut ReentrantMutex {
    Box::into_raw(Box::new(ReentrantMutex::new()))
}

/// # Safety
/// `m` is from [`mutex_new`] and not used again.
pub(crate) unsafe fn mutex_free(m: *mut ReentrantMutex) {
    // SAFETY: the caller's contract
    drop(unsafe { Box::from_raw(m) });
}

/// # Safety
/// `m` is a live mutex.
pub(crate) unsafe fn mutex_lock(m: *mut ReentrantMutex) {
    // SAFETY: the caller's contract
    unsafe { (*m).enter() };
}

/// # Safety
/// `m` is a live mutex.
pub(crate) unsafe fn mutex_unlock(m: *mut ReentrantMutex) {
    // SAFETY: the caller's contract
    unsafe { (*m).leave() };
}

/// An owned mutex: created with its object, freed when dropped.
pub(crate) struct PlatLock(*mut ReentrantMutex);

impl PlatLock {
    pub(crate) fn new() -> PlatLock {
        PlatLock(mutex_new())
    }

    /// The mutex (lent to the objects that lock it while this one lives).
    pub(crate) fn raw(&self) -> *mut ReentrantMutex {
        self.0
    }

    /// The mutex held for a scope.
    pub(crate) fn hold(&self) -> Held {
        Held::new(self.0)
    }
}

impl Drop for PlatLock {
    fn drop(&mut self) {
        // SAFETY: created in `new`, freed once
        unsafe { mutex_free(self.0) };
    }
}

/// A mutex held for a scope (`AutoCrit`); a null mutex holds nothing.
pub(crate) struct Held(*mut ReentrantMutex, bool);

impl Held {
    /// Locks `m`: null, or the live mutex of an object the caller holds (a [`PlatLock`]'s, lent with
    /// [`PlatLock::raw`]).
    pub(crate) fn new(m: *mut ReentrantMutex) -> Held {
        if m.is_null() {
            return Held(m, false);
        }
        // SAFETY: a live mutex (the lender outlives the scope)
        unsafe { mutex_lock(m) };
        Held(m, true)
    }

    /// `AutoCrit::Leave`: released now rather than at the scope's end.
    pub(crate) fn leave(&mut self) {
        if self.1 {
            self.1 = false;
            // SAFETY: locked in `new`
            unsafe { mutex_unlock(self.0) };
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.leave();
    }
}
