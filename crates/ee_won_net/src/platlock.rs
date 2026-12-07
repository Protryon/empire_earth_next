//! The platform layer's mutex for WON's objects (WONCommon's `CriticalSection` and `AutoCrit`): a recursive
//! `PlatMutex` (a `CRITICAL_SECTION` on Windows), the one place ee_won_net creates, locks, unlocks and destroys one.
//! An object owns its mutex as a [`PlatLock`]; a scope holds it as a [`Held`] (released when dropped, or early with
//! [`Held::leave`] as `AutoCrit::Leave` did).

use ee_base::plat_sys::thread::imp::{self as plat, PlatMutex};

/// An owned platform mutex: created with its object, destroyed when dropped.
pub(crate) struct PlatLock(*mut PlatMutex);

impl PlatLock {
    /// `PlatMutexCreate`.
    pub(crate) fn new() -> PlatLock {
        // SAFETY: a new mutex, destroyed in Drop
        PlatLock(unsafe { plat::PlatMutexCreate() })
    }

    /// The mutex (lent to the objects that lock it while this one lives).
    pub(crate) fn raw(&self) -> *mut PlatMutex {
        self.0
    }

    /// The mutex held for a scope.
    pub(crate) fn hold(&self) -> Held {
        Held::new(self.0)
    }
}

impl Drop for PlatLock {
    fn drop(&mut self) {
        // SAFETY: created in `new`, destroyed once
        unsafe { plat::PlatMutexDestroy(self.0) };
    }
}

/// A platform mutex held for a scope (`AutoCrit`); a null mutex holds nothing.
pub(crate) struct Held(*mut PlatMutex, bool);

impl Held {
    /// Locks `m`: null, or the live mutex of an object the caller holds (a [`PlatLock`]'s, lent with
    /// [`PlatLock::raw`]).
    pub(crate) fn new(m: *mut PlatMutex) -> Held {
        if m.is_null() {
            return Held(m, false);
        }
        // SAFETY: a live mutex (the lender outlives the scope)
        unsafe { plat::PlatMutexLock(m) };
        Held(m, true)
    }

    /// `AutoCrit::Leave`: released now rather than at the scope's end.
    pub(crate) fn leave(&mut self) {
        if self.1 {
            self.1 = false;
            // SAFETY: locked in `new`
            unsafe { plat::PlatMutexUnlock(self.0) };
        }
    }

    /// `AutoCrit::Enter` after a `leave`: held again.
    pub(crate) fn enter(&mut self) {
        if !self.1 && !self.0.is_null() {
            // SAFETY: as `new`
            unsafe { plat::PlatMutexLock(self.0) };
            self.1 = true;
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.leave();
    }
}

/// An owned platform event (auto-reset, unsignalled: `WONCommon::Event`), destroyed when dropped.
pub(crate) struct PlatSignal(*mut plat::PlatEvent);

impl PlatSignal {
    /// `PlatEventCreate(0, 0)`.
    pub(crate) fn new() -> PlatSignal {
        // SAFETY: a new event, destroyed in Drop
        PlatSignal(unsafe { plat::PlatEventCreate(0, 0) })
    }

    /// `PlatEventSet`.
    pub(crate) fn set(&self) {
        // SAFETY: the live event
        unsafe { plat::PlatEventSet(self.0) };
    }

    /// `PlatEventWait`: true when signalled within `milliseconds` of real time (never scaled by the harness
    /// time factor).
    pub(crate) fn wait(&self, milliseconds: u32) -> bool {
        let raw_wait = |ms: u32| -> bool {
            // SAFETY: the live event
            unsafe { plat::PlatEventWait(self.0, ms) == 0 }
        };
        if milliseconds == 0 || milliseconds == u32::MAX {
            return raw_wait(milliseconds);
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(u64::from(milliseconds));
        loop {
            let now = std::time::Instant::now();
            let Some(rem) = deadline.checked_duration_since(now) else {
                return false;
            };
            if rem.is_zero() {
                return false;
            }
            let rem_ms = rem.as_nanos().div_ceil(1_000_000).max(1);
            let virtual_ms = match ee_base::plat_core::sim_clock::scale() {
                Some(s) => {
                    let scaled = (rem_ms * u128::from(s.num)).div_ceil(u128::from(s.den));
                    scaled.clamp(1, u128::from(u32::MAX - 1)) as u32
                }
                None => rem_ms.min(u128::from(u32::MAX - 1)) as u32,
            };
            if raw_wait(virtual_ms) {
                return true;
            }
        }
    }
}

impl Drop for PlatSignal {
    fn drop(&mut self) {
        // SAFETY: created in `new`, destroyed once
        unsafe { plat::PlatEventDestroy(self.0) };
    }
}
