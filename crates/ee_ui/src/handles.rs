//! Safe 1-based handle tables for opaque `ee_ui` objects.
//!
//! Public entry points expose opaque `*mut T` / `*const T` handles so callers outside `ee_ui`
//! keep their existing signatures. Internally each handle is a key of a `Mutex`-backed map of
//! `Arc<T>`, never reused (a stale handle finds nothing): `0` (null) is always invalid, lookups clone
//! the `Arc<T>` and drop the table lock immediately so re-entrant UI calls never deadlock, and
//! destruction simply takes the entry out of the table.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// A `Send + Sync` cell backed by a `Mutex`, drop-in replacement for `Cell`/`RefCell` inside
/// handle-table objects.
pub(crate) struct SyncCell<T>(Mutex<T>);

#[allow(dead_code)]
impl<T> SyncCell<T> {
    pub(crate) const fn new(v: T) -> Self {
        Self(Mutex::new(v))
    }

    pub(crate) fn get(&self) -> T
    where
        T: Copy,
    {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn set(&self, v: T) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = v;
    }

    pub(crate) fn replace(&self, v: T) -> T {
        core::mem::replace(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()), v)
    }

    pub(crate) fn borrow(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn borrow_mut(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn get_mut(&mut self) -> &mut T {
        self.0.get_mut().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn take(&self) -> T
    where
        T: Default,
    {
        core::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub(crate) fn as_ptr(&self) -> *const T {
        &*self.0.lock().unwrap_or_else(|e| e.into_inner()) as *const T
    }
}

/// A handle table storing `Arc<T>` objects under non-zero handles that are never reused: each insert takes the
/// next number, so a stale handle (its object removed) finds nothing instead of a later object in the same slot.
pub(crate) struct HandleTable<T> {
    inner: Mutex<Inner<T>>,
}

struct Inner<T> {
    next: usize,
    items: BTreeMap<usize, Arc<T>>,
}

impl<T> HandleTable<T> {
    /// Creates an empty handle table.
    pub(crate) const fn new() -> Self {
        Self { inner: Mutex::new(Inner { next: 1, items: BTreeMap::new() }) }
    }

    fn lock(&self) -> MutexGuard<'_, Inner<T>> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Inserts `value` and returns its new non-zero handle encoded as `*mut T`.
    pub(crate) fn insert(&self, value: T) -> *mut T {
        let mut g = self.lock();
        let id = g.next;
        g.next = id.wrapping_add(1).max(1);
        g.items.insert(id, Arc::new(value));
        id as *mut T
    }

    /// Looks up `handle` and returns a cloned `Arc<T>`, releasing the table lock immediately.
    pub(crate) fn get(&self, handle: *const T) -> Option<Arc<T>> {
        self.lock().items.get(&(handle as usize)).cloned()
    }

    /// Removes `handle` from the table and returns its `Arc<T>` (if present).
    pub(crate) fn remove(&self, handle: *mut T) -> Option<Arc<T>> {
        self.lock().items.remove(&(handle as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::HandleTable;

    #[test]
    fn a_stale_handle_finds_nothing() {
        let t = HandleTable::new();
        let a = t.insert(1);
        assert_eq!(t.get(a).as_deref(), Some(&1));
        assert!(t.remove(a).is_some());
        let b = t.insert(2);
        assert_ne!(a, b);
        assert!(t.get(a).is_none());
        assert!(t.remove(a).is_none());
        assert_eq!(t.get(b).as_deref(), Some(&2));
        assert!(t.get(core::ptr::null()).is_none());
    }
}
