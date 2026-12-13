//! Temporary unit lists shared by several steps of a wall plan, farm search or goal.
//! Only the generational key travels through the dispatcher. A callback may trigger
//! further queries, so never keep the arena locked while calling one.

use crate::{arena::Arena, ids::UnitListId};
use std::sync::{LazyLock, Mutex};

static LISTS: LazyLock<Mutex<Arena<UnitListId, Vec<u64>>>> = LazyLock::new(|| Mutex::new(Arena::new()));

pub(super) fn units_vector_new() -> u64 {
    LISTS.lock().unwrap().insert(Vec::new()).to_raw()
}

pub(super) fn units_vector_delete(raw: u64) {
    if let Some(id) = UnitListId::from_raw(raw) {
        LISTS.lock().unwrap().remove(id);
    }
}

pub(super) fn units_of_handle(raw: u64) -> Vec<u64> {
    UnitListId::from_raw(raw).and_then(|id| LISTS.lock().unwrap().get(id).cloned()).unwrap_or_default()
}

pub(super) fn edit_units<R>(raw: u64, edit: impl FnOnce(&mut Vec<u64>) -> R) -> R {
    let mut units = units_of_handle(raw);
    let result = edit(&mut units);
    if let Some(id) = UnitListId::from_raw(raw) {
        if let Some(slot) = LISTS.lock().unwrap().get_mut(id) {
            *slot = units;
        }
    }
    result
}

pub(super) fn with_units_vector<R>(units: &[u64], f: impl FnOnce(u64) -> R) -> R {
    struct Scope(u64);
    impl Drop for Scope {
        fn drop(&mut self) {
            units_vector_delete(self.0);
        }
    }
    let list = Scope(LISTS.lock().unwrap().insert(units.to_vec()).to_raw());
    f(list.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_queries_preserve_order_and_release_both_lists() {
        let outer = with_units_vector(&[4, 1, 4], |a| {
            let inner = with_units_vector(&[9], |b| {
                assert_eq!(units_of_handle(b), [9]);
                edit_units(a, |items| items.push(3));
                b
            });
            assert!(units_of_handle(inner).is_empty());
            assert_eq!(units_of_handle(a), [4, 1, 4, 3]);
            a
        });
        assert!(units_of_handle(outer).is_empty());
    }

    #[test]
    fn late_write_cannot_overwrite_a_replacement() {
        let first = units_vector_new();
        let next = edit_units(first, |items| {
            items.push(99);
            units_vector_delete(first);
            let next = units_vector_new();
            edit_units(next, |v| v.push(1));
            next
        });
        assert_ne!(first, next);
        units_vector_delete(first);
        assert_eq!(units_of_handle(next), [1]);
        units_vector_delete(next);
    }
}
