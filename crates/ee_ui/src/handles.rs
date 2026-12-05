//! Safe 1-based handle tables for opaque `ee_ui` objects.
//!
//! Public entry points expose opaque `*mut T` / `*const T` handles so callers outside `ee_ui`
//! keep their existing signatures. Internally each handle is a 1-based index into a `Mutex`-backed
//! `Vec<Option<Arc<T>>>`: `0` (null) is always invalid, lookups clone the `Arc<T>` and drop the
//! table lock immediately so re-entrant UI calls never deadlock, and destruction simply takes the
//! slot out of the table.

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

/// A 1-based handle table storing `Arc<T>` objects.
pub(crate) struct HandleTable<T> {
    slots: Mutex<Vec<Option<Arc<T>>>>,
}

impl<T> HandleTable<T> {
    /// Creates an empty handle table.
    pub(crate) const fn new() -> Self {
        Self { slots: Mutex::new(Vec::new()) }
    }

    /// Inserts `value` and returns its non-zero 1-based handle encoded as `*mut T`.
    pub(crate) fn insert(&self, value: T) -> *mut T {
        let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        let arc = Arc::new(value);
        let id = if let Some((idx, slot)) = slots.iter_mut().enumerate().find(|(_, s)| s.is_none()) {
            *slot = Some(arc);
            idx + 1
        } else {
            slots.push(Some(arc));
            slots.len()
        };
        id as *mut T
    }

    /// Looks up `handle` and returns a cloned `Arc<T>`, releasing the table lock immediately.
    pub(crate) fn get(&self, handle: *const T) -> Option<Arc<T>> {
        let id = handle as usize;
        if id == 0 {
            return None;
        }
        let slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        slots.get(id - 1).and_then(|s| s.as_ref().cloned())
    }

    /// Removes `handle` from the table and returns its `Arc<T>` (if present).
    pub(crate) fn remove(&self, handle: *mut T) -> Option<Arc<T>> {
        let id = handle as usize;
        if id == 0 {
            return None;
        }
        let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        slots.get_mut(id - 1).and_then(Option::take)
    }
}
