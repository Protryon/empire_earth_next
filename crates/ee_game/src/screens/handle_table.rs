//! Safe 1-based opaque handle table for internal `screens` objects (replaces `Box::into_raw`/`Box::from_raw`).
#![cfg_attr(test, allow(dead_code))]

use std::collections::BTreeMap;
use std::sync::Mutex;

/// Safe 1-based handle table storing `T` values behind non-zero `usize` handles.
///
/// `with` temporarily removes the value from the table before invoking the closure and reinserts it
/// afterwards, preserving re-entrancy (no lock or `&mut T` is held across callbacks) without any `unsafe`.
pub(crate) struct HandleTable<T> {
    inner: Mutex<Inner<T>>,
}

struct Inner<T> {
    next: usize,
    items: BTreeMap<usize, T>,
}

impl<T> HandleTable<T> {
    pub(crate) const fn new() -> Self {
        Self { inner: Mutex::new(Inner { next: 1, items: BTreeMap::new() }) }
    }

    /// Inserts `value` and returns its non-zero handle.
    pub(crate) fn insert(&self, value: T) -> usize {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let id = g.next;
        g.next = id.wrapping_add(1).max(1);
        g.items.insert(id, value);
        id
    }

    /// Removes and returns the value for `id` (returns `None` for 0 or unknown/already-removed handles).
    pub(crate) fn remove(&self, id: usize) -> Option<T> {
        if id == 0 {
            return None;
        }
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).items.remove(&id)
    }

    /// Takes `id` out of the table, runs `f(&mut value)`, and reinserts it (even if `f` re-enters the table
    /// for other handles). Returns `None` if `id` is 0 or not present.
    pub(crate) fn with<R>(&self, id: usize, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        let mut val = self.remove(id)?;
        let out = f(&mut val);
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).items.insert(id, val);
        Some(out)
    }

    /// Borrows `id` immutably while holding the table lock. For short, non-reentrant reads only.
    pub(crate) fn with_ref<R>(&self, id: usize, f: impl FnOnce(&T) -> R) -> Option<R> {
        if id == 0 {
            return None;
        }
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.items.get(&id).map(f)
    }

    /// Clones the entry for `id` (e.g. `Arc<T>` or `Copy` state) and releases the lock before use.
    pub(crate) fn cloned(&self, id: usize) -> Option<T>
    where
        T: Clone,
    {
        self.with_ref(id, Clone::clone)
    }
}
