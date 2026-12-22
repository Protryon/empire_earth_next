//! A list that only grows. Entries never change or move once added, so readers borrow
//! them without waiting. The catalogs use it: the db is loaded once in a session.
use std::sync::OnceLock;

pub struct Appended<T>(OnceLock<Box<(T, Appended<T>)>>);

impl<T> Default for Appended<T> {
    fn default() -> Self {
        Self(OnceLock::new())
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for Appended<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<T> Appended<T> {
    pub fn push(&self, value: T) {
        let mut tail = self;
        let mut entry = Box::new((value, Self::default()));
        loop {
            while let Some(next) = tail.0.get() {
                tail = &next.1;
            }
            match tail.0.set(entry) {
                Ok(()) => return,
                Err(back) => entry = back,
            }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        let mut tail = self;
        std::iter::from_fn(move || {
            let (value, next) = &**tail.0.get()?;
            tail = next;
            Some(value)
        })
    }
}

#[test]
fn entries_stay_in_place_and_in_order() {
    let list = Appended::default();
    assert_eq!(list.iter().count(), 0);
    list.push(3);
    let first = list.iter().next().unwrap();
    std::thread::scope(|scope| {
        for i in 0..4 {
            let list = &list;
            scope.spawn(move || list.push(10 + i));
        }
    });
    assert_eq!(*first, 3);
    let mut all: Vec<_> = list.iter().copied().collect();
    assert_eq!(all[0], 3);
    all.sort();
    assert_eq!(all, [3, 10, 11, 12, 13]);
}
