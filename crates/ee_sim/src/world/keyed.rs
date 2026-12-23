//! [`Keyed`]: values that the world owns behind the plain numbers its records carry for them.

use std::collections::BTreeMap;

/// Values by their number. No number is given out twice, and 0 names nothing.
pub struct Keyed<T> {
    last: usize,
    live: BTreeMap<usize, T>,
}

impl<T> Default for Keyed<T> {
    fn default() -> Self {
        Self { last: 0, live: BTreeMap::new() }
    }
}

impl<T> Keyed<T> {
    pub fn insert(&mut self, value: T) -> usize {
        self.last += 1;
        self.live.insert(self.last, value);
        self.last
    }

    pub fn get(&self, key: usize) -> Option<&T> {
        self.live.get(&key)
    }

    pub fn get_mut(&mut self, key: usize) -> Option<&mut T> {
        self.live.get_mut(&key)
    }

    pub fn remove(&mut self, key: usize) -> Option<T> {
        self.live.remove(&key)
    }
}

/// The numbers only: a value may hold what nobody can print.
impl<T> std::fmt::Debug for Keyed<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.live.keys()).finish()
    }
}

#[test]
fn a_released_number_names_no_later_value() {
    let mut values = Keyed::default();
    let old = values.insert('a');
    assert_eq!(values.remove(old), Some('a'));
    let next = values.insert('b');
    assert_ne!(old, next);
    assert_eq!(values.remove(old), None);
    assert_eq!((values.get(old), values.get(0)), (None, None));
    *values.get_mut(next).unwrap() = 'c';
    assert_eq!(values.get(next), Some(&'c'));
}
