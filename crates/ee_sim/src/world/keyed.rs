//! [`Keyed`]: values that the world owns behind the keys its records carry for them.

use crate::ids::{IssuedKey, KeyIssuer};
use std::collections::BTreeMap;

/// Values by their key. No key is given out twice, and a key of another store does not fit.
pub struct Keyed<K, T> {
    keys: KeyIssuer<K>,
    live: BTreeMap<K, T>,
}

impl<K, T> Default for Keyed<K, T> {
    fn default() -> Self {
        Self { keys: KeyIssuer::new(), live: BTreeMap::new() }
    }
}

impl<K: IssuedKey + Ord, T> Keyed<K, T> {
    pub fn insert(&mut self, value: T) -> K {
        let key = self.keys.issue();
        self.live.insert(key, value);
        key
    }

    pub fn get(&self, key: K) -> Option<&T> {
        self.live.get(&key)
    }

    pub fn get_mut(&mut self, key: K) -> Option<&mut T> {
        self.live.get_mut(&key)
    }

    pub fn remove(&mut self, key: K) -> Option<T> {
        self.live.remove(&key)
    }
}

/// The keys only: a value may hold what nobody can print.
impl<K: std::fmt::Debug, T> std::fmt::Debug for Keyed<K, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.live.keys()).finish()
    }
}

#[test]
fn a_released_key_names_no_later_value() {
    let mut values = Keyed::<crate::ids::EnvironmentHandle, char>::default();
    let old = values.insert('a');
    assert_eq!(values.remove(old), Some('a'));
    let next = values.insert('b');
    assert_ne!(old, next);
    assert_eq!(values.remove(old), None);
    assert_eq!(values.get(old), None);
    *values.get_mut(next).unwrap() = 'c';
    assert_eq!(values.get(next), Some(&'c'));
}
