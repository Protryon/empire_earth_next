//! A table of shared objects named by small integers, for callers whose records still carry integer handles (the
//! sound objects, the network queues, the editor's workers). 0 is never a handle.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub struct HandleTable<T> {
    slots: Mutex<Vec<Option<Arc<T>>>>,
}

impl<T> Default for HandleTable<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> HandleTable<T> {
    pub const fn new() -> Self {
        HandleTable { slots: Mutex::new(Vec::new()) }
    }
    fn slots(&self) -> MutexGuard<'_, Vec<Option<Arc<T>>>> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Adds `value` -> its handle (the lowest free one).
    pub fn insert(&self, value: Arc<T>) -> usize {
        let mut slots = self.slots();
        if let Some(i) = slots.iter().position(Option::is_none) {
            slots[i] = Some(value);
            i + 1
        } else {
            slots.push(Some(value));
            slots.len()
        }
    }
    pub fn get(&self, handle: usize) -> Option<Arc<T>> {
        let i = handle.checked_sub(1)?;
        self.slots().get(i).and_then(Clone::clone)
    }
    /// Several at once -> none when any handle is unknown.
    pub fn get_all(&self, handles: &[usize]) -> Option<Vec<Arc<T>>> {
        let slots = self.slots();
        handles.iter().map(|&h| h.checked_sub(1).and_then(|i| slots.get(i)).and_then(Clone::clone)).collect()
    }
    pub fn remove(&self, handle: usize) -> Option<Arc<T>> {
        let i = handle.checked_sub(1)?;
        self.slots().get_mut(i).and_then(Option::take)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_are_reused_and_zero_is_none() {
        let table = HandleTable::new();
        let a = table.insert(Arc::new('a'));
        let b = table.insert(Arc::new('b'));
        assert_eq!((a, b), (1, 2));
        assert_eq!(table.get(0), None);
        let both = table.get_all(&[2, 1]).unwrap();
        assert_eq!((*both[0], *both[1]), ('b', 'a'));
        assert_eq!(table.remove(1).as_deref(), Some(&'a'));
        assert_eq!(table.get(1), None);
        assert!(table.get_all(&[1, 2]).is_none());
        assert_eq!(table.insert(Arc::new('c')), 1);
    }
}
