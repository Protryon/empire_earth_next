//! Which thread holds a lock: a second lock on the same thread panics with a text instead of waiting forever.

use std::sync::atomic::{AtomicUsize, Ordering};

use parking_lot::lock_api::GetThreadId;
use parking_lot::RawThreadId;

/// The thread that holds a lock (0: none).
#[derive(Default)]
pub(crate) struct Holder(AtomicUsize);

impl Holder {
    fn this_thread() -> usize {
        RawThreadId::INIT.nonzero_thread_id().get()
    }

    /// Before the lock is taken.
    ///
    /// # Panics
    /// With `text` when this thread already holds it.
    pub(crate) fn check(&self, text: &str) {
        assert!(self.0.load(Ordering::Acquire) != Self::this_thread(), "{text}");
    }

    /// The lock taken by this thread; drop the mark before the lock is released, so no other thread finds its own
    /// number here.
    pub(crate) fn mark(&self) -> Held<'_> {
        self.0.store(Self::this_thread(), Ordering::Release);
        Held(self)
    }
}

/// This thread holds the lock until this drops.
pub(crate) struct Held<'a>(&'a Holder);

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.0 .0.store(0, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_holding_thread_is_refused() {
        let holder = Holder::default();
        holder.check("free");
        let held = holder.mark();
        std::thread::scope(|s| {
            s.spawn(|| holder.check("another thread may wait")).join().expect("no panic");
        });
        let again = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| holder.check("taken again")));
        assert!(again.is_err());
        drop(held);
        holder.check("free again");
    }
}
