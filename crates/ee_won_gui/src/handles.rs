//! Safe 1-based opaque handle tables for internal GUI objects.
//!
//! Each table encodes a 1-based slot index and a unique non-zero 8-bit tag into a `usize`
//! (`(slot << 8) | tag`), so handles are always non-null (`>= 256`), never collide across tables
//! (e.g. in [`crate::registry`]), and can be round-tripped through opaque `*mut T` / `*const T`
//! FFI signatures without dereferencing raw pointers.

use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// Thread-safe drop-in replacement for `RefCell` on handle-table objects.
#[derive(Default, Debug)]
pub(crate) struct StateCell<T>(RwLock<T>);

impl<T> StateCell<T> {
    pub(crate) const fn new(value: T) -> Self {
        Self(RwLock::new(value))
    }
    pub(crate) fn borrow(&self) -> RwLockReadGuard<'_, T> {
        self.0.read().unwrap_or_else(|e| e.into_inner())
    }
    pub(crate) fn borrow_mut(&self) -> RwLockWriteGuard<'_, T> {
        self.0.write().unwrap_or_else(|e| e.into_inner())
    }
}

pub(crate) struct HandleTable<T> {
    tag: u8,
    slots: Mutex<Vec<Option<Arc<T>>>>,
}

impl<T> HandleTable<T> {
    pub(crate) const fn new(tag: u8) -> Self {
        Self { tag, slots: Mutex::new(Vec::new()) }
    }

    pub(crate) fn insert(&self, value: T) -> usize {
        let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        let arc = Arc::new(value);
        for (i, slot) in slots.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(arc);
                return ((i + 1) << 8) | usize::from(self.tag);
            }
        }
        slots.push(Some(arc));
        (slots.len() << 8) | usize::from(self.tag)
    }

    pub(crate) fn get(&self, handle: usize) -> Option<Arc<T>> {
        if handle == 0 || (handle & 0xff) != usize::from(self.tag) {
            return None;
        }
        let idx = (handle >> 8).checked_sub(1)?;
        let slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        slots.get(idx).and_then(|s| s.as_ref().map(Arc::clone))
    }

    pub(crate) fn remove(&self, handle: usize) -> Option<Arc<T>> {
        if handle == 0 || (handle & 0xff) != usize::from(self.tag) {
            return None;
        }
        let idx = (handle >> 8).checked_sub(1)?;
        let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        slots.get_mut(idx).and_then(Option::take)
    }
}

pub(crate) trait Handled: Sized + 'static {
    fn handle_table() -> &'static HandleTable<Self>;
}

pub(crate) fn insert<T: Handled>(value: T) -> *mut T {
    T::handle_table().insert(value) as *mut T
}

pub(crate) fn lookup<T: Handled>(handle: usize) -> Option<Arc<T>> {
    T::handle_table().get(handle)
}

pub(crate) fn remove<T: Handled>(handle: usize) -> Option<Arc<T>> {
    T::handle_table().remove(handle)
}
