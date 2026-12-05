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

pub struct HandleTable<T> {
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

pub trait Handled: Sized + 'static {
    #[doc(hidden)]
    fn handle_table() -> &'static HandleTable<Self>;
}

pub(crate) fn insert<T: Handled>(value: T) -> *mut T {
    T::handle_table().insert(value) as *mut T
}

pub fn lookup<T: Handled>(handle: usize) -> Option<Arc<T>> {
    T::handle_table().get(handle)
}

pub(crate) fn remove<T: Handled>(handle: usize) -> Option<Arc<T>> {
    T::handle_table().remove(handle)
}

/// A typed handle-table id: never a pointer, so it cannot be dereferenced or mistaken for a `Box` address.
/// [`Handle::raw`] is the value C-layout memory and the registry store; 0 is none.
pub struct Handle<T>(usize, std::marker::PhantomData<fn() -> T>);

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Handle<T> {}
impl<T> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
impl<T> Eq for Handle<T> {}
impl<T> std::fmt::Debug for Handle<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Handle({:#x})", self.0)
    }
}

impl<T> Handle<T> {
    /// No object.
    pub const NONE: Self = Handle(0, std::marker::PhantomData);
    /// The handle a raw value names (a value [`Handle::raw`] gave, or 0).
    pub const fn from_raw(raw: usize) -> Self {
        Handle(raw, std::marker::PhantomData)
    }
    /// The raw value (for C-layout slots and the registry).
    pub const fn raw(self) -> usize {
        self.0
    }
    /// Whether it names no object.
    pub const fn is_none(self) -> bool {
        self.0 == 0
    }
}

impl<T: Handled> Handle<T> {
    /// The object, if it is still in its table.
    pub fn get(self) -> Option<Arc<T>> {
        lookup::<T>(self.0)
    }
}

/// Inserts `value` into its table and returns its typed handle.
pub(crate) fn insert_handle<T: Handled>(value: T) -> Handle<T> {
    Handle::from_raw(T::handle_table().insert(value))
}

/// A `Cell` for handle-table objects (they are shared across threads, so `Sync`): a `Copy` value under a lock.
#[derive(Default, Debug)]
pub(crate) struct SyncCell<T: Copy>(Mutex<T>);

impl<T: Copy> SyncCell<T> {
    pub(crate) const fn new(value: T) -> Self {
        Self(Mutex::new(value))
    }
    pub(crate) fn get(&self) -> T {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub(crate) fn set(&self, value: T) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = value;
    }
    pub(crate) fn replace(&self, value: T) -> T {
        std::mem::replace(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()), value)
    }
}
