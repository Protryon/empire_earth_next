//! Owned values behind numeric keys still carried by the legacy interfaces.
//! Readers retain the value across callbacks. No callback runs under the table lock.
use std::collections::BTreeMap;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};

pub(crate) struct Slots<T>(Mutex<BTreeMap<usize, Arc<T>>>);

impl<T> Slots<T> {
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }
    pub(crate) fn insert(&self, value: T) -> usize {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let key = NEXT
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |k| k.checked_add(1))
            .expect("handle space exhausted");
        self.0.lock().unwrap().insert(key, Arc::new(value));
        key
    }
    pub(crate) fn get(&self, key: usize) -> Option<Arc<T>> {
        self.0.lock().unwrap().get(&key).cloned()
    }
    pub(crate) fn remove(&self, key: usize) -> Option<Arc<T>> {
        self.0.lock().unwrap().remove(&key)
    }
    pub(crate) fn take(&self, key: usize) -> T {
        let value = self.remove(key).expect("live record");
        Arc::try_unwrap(value).unwrap_or_else(|_| panic!("record in use at ownership transfer"))
    }
}
#[test]
fn removing_a_key_keeps_existing_readers_alive_and_cannot_select_a_replacement() {
    let table = Slots::new();
    let old = table.insert(1);
    let read = table.get(old).unwrap();
    table.remove(old);
    let new = table.insert(2);
    assert_eq!(*read, 1);
    assert!(table.get(old).is_none());
    assert!(table.remove(old).is_none());
    assert_eq!(table.take(new), 2);
}
