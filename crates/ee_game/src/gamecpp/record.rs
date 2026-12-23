//! A record of the game behind one lock, which says so when a thread comes back to it instead of waiting for itself.

use std::cell::RefCell;

/// One record, or one family of them, and its lock, with a name for the message. The lock keeps the threads apart. The cell catches a thread that
/// comes back to a record it is changing, which panics instead of waiting for itself.
pub(super) struct Record<T> {
    name: &'static str,
    value: parking_lot::ReentrantMutex<RefCell<T>>,
}

impl<T> Record<T> {
    pub(super) const fn new(name: &'static str, value: T) -> Self {
        Self { name, value: parking_lot::ReentrantMutex::new(RefCell::new(value)) }
    }

    /// Read in place, with the lock held: `f` takes a copy or a look, and asks for no other record.
    pub(super) fn read<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        let value = self.value.lock();
        let Ok(value) = value.try_borrow() else {
            panic!("{} was read while its mutable access is live on this thread", self.name)
        };
        f(&value)
    }

    /// A copy. Nothing is held while the caller uses it.
    pub(super) fn get(&self) -> T
    where
        T: Copy,
    {
        self.read(|value| *value)
    }

    pub(super) fn edit<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let value = self.value.lock();
        let Ok(mut value) = value.try_borrow_mut() else {
            panic!("{} written while another access to it is live on this thread", self.name)
        };
        f(&mut value)
    }

    #[cfg(test)]
    pub(super) fn is_busy(&self) -> bool {
        self.value.try_lock().is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "the score written while another access to it is live on this thread")]
    fn a_thread_that_comes_back_to_a_record_it_changes_is_told_its_name() {
        let score = Record::new("the score", 1);
        score.edit(|_| score.edit(|value| *value = 2));
    }

    #[test]
    fn a_record_can_be_read_while_it_is_read() {
        let score = Record::new("the score", 1);
        assert_eq!(score.read(|value| *value + score.get()), 2);
    }
}
