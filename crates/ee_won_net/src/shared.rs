//! A process-wide object table for the lobby's objects (models, logics, controls, ...): a slot per object, read and
//! written under one re-entrant lock.
//!
//! The lobby's objects were raw `Box` pointers that any thread could follow (the game's session messages reach the
//! lobby's model from the game thread, the lobby runs its own loop on another). A `thread_local!` table, as an
//! earlier pass made them, gives another thread an empty table, so the game thread's look-ups found nothing (the LAN
//! game's create-game step panicked "a NULL object"). This table is shared: one thread at a time holds it, and the
//! holder may re-enter it (a look-up inside a look-up, as the thread-local tables allowed).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

/// The table: one `Rc` per live object, indexed by the object's 1-based id.
pub struct SharedTable<T> {
    lock: Mutex<()>,
    /// the holding thread's token (0: none)
    owner: AtomicUsize,
    slots: RefCell<Vec<Option<Rc<T>>>>,
}

// SAFETY: `slots` is touched only by the thread holding `lock` (recorded in `owner`), so its RefCell and the Rc
// counts it holds are never used by two threads at once. An Rc a caller takes out lives on that caller's thread;
// the lobby's objects are used by one thread at a time (the game and the lobby hand over control), as the raw
// pointers they replace were.
unsafe impl<T> Sync for SharedTable<T> {}

/// This thread's token: the address of a thread-local, never 0.
fn token() -> usize {
    thread_local! {
        static T: u8 = const { 0 };
    }
    T.with(|t| std::ptr::from_ref(t).addr())
}

/// Releases the lock (and the ownership) when the outermost `with` ends, also on unwind.
struct Held<'a> {
    owner: &'a AtomicUsize,
    _guard: MutexGuard<'a, ()>,
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.owner.store(0, Ordering::Release);
    }
}

impl<T> SharedTable<T> {
    pub const fn new() -> Self {
        Self { lock: Mutex::new(()), owner: AtomicUsize::new(0), slots: RefCell::new(Vec::new()) }
    }

    /// Runs `f` on the slots, holding the table (re-entrant on the holding thread).
    pub fn with<R>(&self, f: impl FnOnce(&RefCell<Vec<Option<Rc<T>>>>) -> R) -> R {
        let me = token();
        if self.owner.load(Ordering::Acquire) == me {
            return f(&self.slots);
        }
        let guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        self.owner.store(me, Ordering::Release);
        let _held = Held { owner: &self.owner, _guard: guard };
        f(&self.slots)
    }
}

impl<T> Default for SharedTable<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static TABLE: SharedTable<i32> = SharedTable::new();

    #[test]
    fn another_thread_sees_the_objects_and_the_holder_may_reenter() {
        TABLE.with(|c| c.borrow_mut().push(Some(Rc::new(7))));
        let seen =
            std::thread::spawn(|| TABLE.with(|c| c.borrow().first().cloned().flatten().map(|r| *r))).join().unwrap();
        assert_eq!(seen, Some(7));
        let nested = TABLE.with(|_| TABLE.with(|c| c.borrow().len()));
        assert_eq!(nested, 1);
    }
}
