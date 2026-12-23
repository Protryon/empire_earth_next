//! [`HandleMap`]: records looked up by their issued handle (`ee_data::keys`: a kind above bit 48, a serial below).
//!
//! Every handle lookup of a tick goes through one of these.

use std::hash::Hasher;

/// Hashes one integer key (a `u64` handle, a `u32` unit id, an effect's key) in one multiplication, not the standard library's keyed hash:
/// they are the program's own serials, never outside input.
#[derive(Default)]
pub(crate) struct HandleHasher(u64);

impl Hasher for HandleHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, _: &[u8]) {
        unreachable!("only integer keys")
    }

    fn write_u32(&mut self, id: u32) {
        self.write_u64(id.into());
    }

    fn write_usize(&mut self, key: usize) {
        self.write_u64(key as u64);
    }

    fn write_u64(&mut self, handle: u64) {
        // Serials follow one another, so their low bits must count. The table takes its bucket from the low bits and
        // its tag from the high ones; the product's low bits are its weakest, so fold the high half into them.
        let h = handle.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = h ^ (h >> 32);
    }
}

/// Records by their handle. A table's serials follow one another, so they number the slots: a lookup is one bounds
/// check and one read. A handle of another kind lies far outside the slots and finds nothing.
#[derive(Debug)]
pub(crate) struct HandleMap<V> {
    /// The handle of the first slot.
    first: u64,
    /// A removed record leaves its slot empty: its serial is never issued again.
    slots: Vec<Option<V>>,
}

impl<V> Default for HandleMap<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V> HandleMap<V> {
    pub const fn new() -> Self {
        Self { first: 0, slots: Vec::new() }
    }

    #[inline]
    fn slot(&self, handle: u64) -> usize {
        handle.wrapping_sub(self.first) as usize
    }

    #[inline]
    pub fn get(&self, handle: u64) -> Option<&V> {
        self.slots.get(self.slot(handle))?.as_ref()
    }

    #[inline]
    pub fn get_mut(&mut self, handle: u64) -> Option<&mut V> {
        let slot = self.slot(handle);
        self.slots.get_mut(slot)?.as_mut()
    }

    pub fn contains(&self, handle: u64) -> bool {
        self.get(handle).is_some()
    }

    pub fn insert(&mut self, handle: u64, value: V) -> Option<V> {
        if self.slots.is_empty() {
            self.first = handle;
        } else if handle < self.first {
            // A record that keeps the handle of an earlier stay.
            let before = (self.first - handle) as usize;
            self.slots.splice(0..0, std::iter::repeat_with(|| None).take(before));
            self.first = handle;
        }
        let slot = self.slot(handle);
        debug_assert!(slot < 1 << 32, "handles of two kinds in one map");
        if slot >= self.slots.len() {
            self.slots.resize_with(slot + 1, || None);
        }
        self.slots[slot].replace(value)
    }

    pub fn remove(&mut self, handle: u64) -> Option<V> {
        let slot = self.slot(handle);
        self.slots.get_mut(slot)?.take()
    }

    pub fn clear(&mut self) {
        self.slots.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_each_handle_until_it_is_removed() {
        let mut map = HandleMap::default();
        let first = 15u64 << 48 | 1;
        for k in 0..1000u64 {
            assert_eq!(map.insert(first + k, k), None);
        }
        for k in 0..1000u64 {
            assert_eq!(map.get(first + k), Some(&k));
        }
        assert_eq!(map.insert(first, 7), Some(0));
        assert_eq!(map.remove(first), Some(7));
        assert!(!map.contains(first));
        assert_eq!(map.remove(first), None);
        for other in [0, 1, first - 1, first + 1000, 14u64 << 48 | 2, 16u64 << 48 | 2, u64::MAX] {
            assert!(map.get(other).is_none() && map.get_mut(other).is_none() && map.remove(other).is_none());
        }
        map.clear();
        assert_eq!(map.get(first + 1), None);
        assert_eq!(map.insert(first + 5000, 3), None);
        assert_eq!((map.get(first + 5000), map.get(first)), (Some(&3), None));
    }

    #[test]
    fn takes_a_handle_from_before_its_first() {
        let mut map = HandleMap::default();
        let first = 15u64 << 48 | 9;
        map.insert(first, 'a');
        map.insert(first - 3, 'b');
        map.insert(first + 2, 'c');
        let found: Vec<_> = (0..12).filter_map(|k| map.get(first - 5 + k).map(|v| (k, *v))).collect();
        assert_eq!(found, [(2, 'b'), (5, 'a'), (7, 'c')]);
    }

    /// Handles are serials: neighbours must not share a hash, whatever the step between the live ones.
    #[test]
    fn spreads_consecutive_serials() {
        for stride in [1u64, 2, 16, 64, 1024] {
            let mut hashes = std::collections::HashSet::new();
            let mut buckets = std::collections::HashSet::new();
            for k in 0..256u64 {
                let mut h = HandleHasher::default();
                h.write_u64((15u64 << 48) + 1 + k * stride);
                hashes.insert(h.finish());
                buckets.insert(h.finish() & 511);
            }
            assert_eq!(hashes.len(), 256, "stride {stride}");
            assert!(buckets.len() > 128, "stride {stride}: {} of 512 buckets for 256 records", buckets.len());
        }
    }
}
