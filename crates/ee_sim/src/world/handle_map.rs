//! [`HandleMap`]: records looked up by their issued handle (`ee_data::keys`: a kind above bit 48, a serial below).
//!
//! Every handle lookup of a tick goes through one of these.

use std::{hash::Hasher, marker::PhantomData, num::NonZeroU64};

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
/// check and one read. `K` is the kind of handle: a map takes no other.
#[derive(Debug)]
pub(crate) struct HandleMap<K, V> {
    /// The handle of the first slot.
    first: u64,
    /// A removed record leaves its slot empty: its serial is never issued again.
    slots: Vec<Option<V>>,
    key: PhantomData<fn(K)>,
}

impl<K, V> Default for HandleMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> HandleMap<K, V> {
    pub const fn new() -> Self {
        Self { first: 0, slots: Vec::new(), key: PhantomData }
    }

    pub fn clear(&mut self) {
        self.slots.clear();
    }
}

impl<K: Into<NonZeroU64>, V> HandleMap<K, V> {
    #[inline]
    fn slot(&self, handle: K) -> Option<usize> {
        // Subtract at full width. A key from another catalog can have exactly
        // the same low word, so narrowing before the bounds check aliases it.
        usize::try_from(handle.into().get().checked_sub(self.first)?).ok()
    }

    #[inline]
    pub fn get(&self, handle: K) -> Option<&V> {
        self.slots.get(self.slot(handle)?)?.as_ref()
    }

    #[inline]
    pub fn get_mut(&mut self, handle: K) -> Option<&mut V> {
        let slot = self.slot(handle)?;
        self.slots.get_mut(slot)?.as_mut()
    }

    pub fn contains(&self, handle: K) -> bool {
        self.get(handle).is_some()
    }

    pub fn insert(&mut self, handle: K, value: V) -> Option<V> {
        let handle = handle.into().get();
        if self.slots.is_empty() {
            self.first = handle;
        } else {
            assert_eq!(handle >> 32, self.first >> 32, "handles from different tables in one map");
        }
        if handle < self.first {
            // A record that keeps the handle of an earlier stay.
            let before = usize::try_from(self.first - handle).expect("serial difference fits a slot");
            self.slots.splice(0..0, std::iter::repeat_with(|| None).take(before));
            self.first = handle;
        }
        let slot = usize::try_from(handle - self.first).expect("serial difference fits a slot");
        if slot >= self.slots.len() {
            self.slots.resize_with(slot + 1, || None);
        }
        self.slots[slot].replace(value)
    }

    pub fn remove(&mut self, handle: K) -> Option<V> {
        let slot = self.slot(handle)?;
        self.slots.get_mut(slot)?.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(raw: u64) -> NonZeroU64 {
        NonZeroU64::new(raw).unwrap()
    }

    #[test]
    fn finds_each_handle_until_it_is_removed() {
        let mut map = HandleMap::default();
        let first = 15u64 << 48 | 1;
        for k in 0..1000u64 {
            assert_eq!(map.insert(key(first + k), k), None);
        }
        for k in 0..1000u64 {
            assert_eq!(map.get(key(first + k)), Some(&k));
        }
        assert_eq!(map.insert(key(first), 7), Some(0));
        assert_eq!(map.remove(key(first)), Some(7));
        assert!(!map.contains(key(first)));
        assert_eq!(map.remove(key(first)), None);
        for other in [1, first - 1, first + 1000, 14 << 48 | 2, 16 << 48 | 2, u64::MAX].map(key) {
            assert!(map.get(other).is_none() && map.get_mut(other).is_none() && map.remove(other).is_none());
        }
        map.clear();
        assert_eq!(map.get(key(first + 1)), None);
        assert_eq!(map.insert(key(first + 5000), 3), None);
        assert_eq!((map.get(key(first + 5000)), map.get(key(first))), (Some(&3), None));
    }

    #[test]
    fn equal_serials_in_other_catalogs_do_not_share_a_slot() {
        let mut map = HandleMap::default();
        let first = 0x000f_0001_0000_0001;
        map.insert(key(first), 7);
        for other in [first - (1 << 32), first + (1 << 32), first + (1 << 48)].map(key) {
            assert_eq!(map.get(other), None);
            assert_eq!(map.get_mut(other), None);
            assert_eq!(map.remove(other), None);
        }
        assert_eq!(map.get(key(first)), Some(&7));
        map.clear();
        map.insert(key(first + (1 << 32)), 8);
        assert!(!map.contains(key(first)));
    }

    #[test]
    #[should_panic(expected = "handles from different tables")]
    fn insertion_cannot_cross_a_catalog_boundary() {
        let mut map = HandleMap::default();
        map.insert(key(0x000f_0000_ffff_ffff), 7);
        map.insert(key(0x000f_0001_0000_0001), 8);
    }

    #[test]
    fn takes_a_handle_from_before_its_first() {
        let mut map = HandleMap::default();
        let first = 15u64 << 48 | 9;
        map.insert(key(first), 'a');
        map.insert(key(first - 3), 'b');
        map.insert(key(first + 2), 'c');
        let found: Vec<_> = (0..12).filter_map(|k| map.get(key(first - 5 + k)).map(|v| (k, *v))).collect();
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
