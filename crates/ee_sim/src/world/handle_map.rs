//! [`HandleMap`]: records looked up by their issued handle (`ee_data::keys`: a kind above bit 48, a serial below).
//!
//! Every handle lookup of a tick goes through one of these, so the hash is one multiplication instead of the
//! standard library's keyed one: the keys are the program's own serials, never outside input. The map cannot be
//! iterated, so its order cannot reach the simulation.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// Hashes one `u64` handle, or one `u32` unit id: also the program's own.
#[derive(Default)]
pub(crate) struct HandleHasher(u64);

impl Hasher for HandleHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, _: &[u8]) {
        unreachable!("only u64 and u32 keys")
    }

    fn write_u32(&mut self, id: u32) {
        self.write_u64(id.into());
    }

    fn write_u64(&mut self, handle: u64) {
        // Serials follow one another, so their low bits must count. The table takes its bucket from the low bits and
        // its tag from the high ones; the product's low bits are its weakest, so fold the high half into them.
        let h = handle.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = h ^ (h >> 32);
    }
}

#[derive(Debug)]
pub(crate) struct HandleMap<V>(HashMap<u64, V, BuildHasherDefault<HandleHasher>>);

impl<V> Default for HandleMap<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V> HandleMap<V> {
    pub const fn new() -> Self {
        Self(HashMap::with_hasher(BuildHasherDefault::new()))
    }

    #[inline]
    pub fn get(&self, handle: u64) -> Option<&V> {
        self.0.get(&handle)
    }

    #[inline]
    pub fn get_mut(&mut self, handle: u64) -> Option<&mut V> {
        self.0.get_mut(&handle)
    }

    pub fn contains(&self, handle: u64) -> bool {
        self.0.contains_key(&handle)
    }

    pub fn insert(&mut self, handle: u64, value: V) -> Option<V> {
        self.0.insert(handle, value)
    }

    pub fn remove(&mut self, handle: u64) -> Option<V> {
        self.0.remove(&handle)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_neighbouring_handles_apart() {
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
        map.clear();
        assert_eq!(map.get(first + 1), None);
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
