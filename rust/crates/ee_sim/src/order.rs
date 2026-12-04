//! Orders the simulation may rely on (docs/MODERNIZATION_PLAN.md G14): only what std documents, never what its
//! current implementation happens to do. The crate's clippy.toml bans the unspecified parts (`binary_search*`,
//! `sort_unstable*`, `BinaryHeap`, ...); these are their replacements.
//!
//! - [`search`] / [`search_by`]: `binary_search`'s answer from `partition_point`, whose result is specified for runs of
//!   equal keys too (the first of them). On a list of unique keys, which is every list the simulation searches, the
//!   answer is `binary_search`'s.
//! - [`MinQueue`]: a min-priority queue whose element is its whole key. Equal elements are equal values, so the order
//!   in which a heap gives them back cannot be seen.

use std::cmp::{Ordering, Reverse};

/// `binary_search` on a sorted slice: `Ok(index)` of the first element equal to `x`, else `Err(index)` where it would
/// be inserted to keep the order.
pub fn search<T: Ord>(s: &[T], x: &T) -> Result<usize, usize> {
    search_by(s, |e| e.cmp(x))
}

/// `binary_search_by`: `f` orders an element against the wanted key (`Less`: the element comes before it).
pub fn search_by<T>(s: &[T], mut f: impl FnMut(&T) -> Ordering) -> Result<usize, usize> {
    let at = s.partition_point(|e| f(e) == Ordering::Less);
    if at < s.len() && f(&s[at]) == Ordering::Equal {
        Ok(at)
    } else {
        Err(at)
    }
}

/// `binary_search_by_key`.
pub fn search_by_key<T, K: Ord>(s: &[T], key: &K, mut f: impl FnMut(&T) -> K) -> Result<usize, usize> {
    search_by(s, |e| f(e).cmp(key))
}

/// A min-priority queue of whole-key elements (`T`'s order over all of its fields, e.g. `(cost, cell)`): the
/// smallest comes out first, and equal elements are indistinguishable, so the result is the same whatever the heap's
/// algorithm. Never put a payload outside the key into `T`; add a sequence number to the key instead.
pub struct MinQueue<T: Ord>(
    #[allow(clippy::disallowed_types)] // G14: the one heap, of whole-key elements (see above)
    std::collections::BinaryHeap<Reverse<T>>,
);

impl<T: Ord> MinQueue<T> {
    #[allow(clippy::disallowed_types)] // G14: as the field
    pub fn new() -> Self {
        MinQueue(std::collections::BinaryHeap::new())
    }

    pub fn push(&mut self, value: T) {
        self.0.push(Reverse(value));
    }

    pub fn pop(&mut self) -> Option<T> {
        self.0.pop().map(|Reverse(v)| v)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<T: Ord> Default for MinQueue<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On unique keys, `search` answers as `binary_search` (the old calls), found or not, at both ends.
    #[test]
    #[allow(clippy::disallowed_methods)] // the comparison with the replaced call
    fn search_equals_binary_search_on_unique_keys() {
        let s: Vec<u32> = (0..200).map(|k| k * 3 + 1).collect();
        for x in 0..700u32 {
            assert_eq!(search(&s, &x), s.binary_search(&x), "{x}");
            assert_eq!(search_by_key(&s, &x, |&e| e), s.binary_search_by_key(&x, |&e| e), "{x}");
        }
        let empty: [u32; 0] = [];
        assert_eq!(search(&empty, &5), Err(0));
    }

    /// A run of equal keys answers its first element (binary_search may answer any of them).
    #[test]
    fn search_finds_the_first_of_equal_keys() {
        let s = [1, 2, 2, 2, 2, 3];
        assert_eq!(search(&s, &2), Ok(1));
        assert_eq!(search_by(&s, |e| e.cmp(&0)), Err(0));
        assert_eq!(search_by(&s, |e| e.cmp(&9)), Err(6));
    }

    #[test]
    fn min_queue_gives_the_smallest_first() {
        let mut q = MinQueue::new();
        for v in [(5, 1), (2, 9), (5, 0), (2, 9), (7, 3)] {
            q.push(v);
        }
        assert_eq!(q.len(), 5);
        let out: Vec<_> = std::iter::from_fn(|| q.pop()).collect();
        assert_eq!(out, vec![(2, 9), (2, 9), (5, 0), (5, 1), (7, 3)]);
        assert!(q.is_empty());
    }
}
