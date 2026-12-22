//! [`AddrMap`]: records looked up by the address of a boxed record (the transitional `u64` handles).
//!
//! Every handle lookup of a tick goes through one of these, so the hash is one multiplication instead of the
//! standard library's keyed one: the keys are the program's own allocations, never outside input. The map cannot be
//! iterated: addresses differ between runs, and their order must not reach the simulation.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// Hashes one `u64` address.
#[derive(Default)]
struct AddrHasher(u64);

impl Hasher for AddrHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, _: &[u8]) {
        unreachable!("only u64 keys")
    }

    fn write_u64(&mut self, address: u64) {
        // Allocations are 16-byte aligned. The table takes its bucket from the low bits and its tag from the high
        // ones; the product's low bits are its weakest, so fold the high half into them.
        let h = (address >> 4).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = h ^ (h >> 32);
    }
}

#[derive(Debug)]
pub(crate) struct AddrMap<V>(HashMap<u64, V, BuildHasherDefault<AddrHasher>>);

impl<V> Default for AddrMap<V> {
    fn default() -> Self {
        Self(HashMap::default())
    }
}

impl<V> AddrMap<V> {
    #[inline]
    pub fn get(&self, address: u64) -> Option<&V> {
        self.0.get(&address)
    }

    #[inline]
    pub fn get_mut(&mut self, address: u64) -> Option<&mut V> {
        self.0.get_mut(&address)
    }

    pub fn contains(&self, address: u64) -> bool {
        self.0.contains_key(&address)
    }

    pub fn insert(&mut self, address: u64, value: V) -> Option<V> {
        self.0.insert(address, value)
    }

    pub fn remove(&mut self, address: u64) -> Option<V> {
        self.0.remove(&address)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_neighbouring_and_unaligned_addresses_apart() {
        let mut map = AddrMap::default();
        // 8 apart: two keys share each hash, and the keys themselves still tell them apart
        for k in 0..1000u64 {
            assert_eq!(map.insert(0x7f00_0000_0000 + k * 8, k), None);
        }
        for k in 0..1000u64 {
            assert_eq!(map.get(0x7f00_0000_0000 + k * 8), Some(&k));
        }
        assert_eq!(map.insert(0x7f00_0000_0000, 7), Some(0));
        assert_eq!(map.remove(0x7f00_0000_0000), Some(7));
        assert!(!map.contains(0x7f00_0000_0000));
        map.clear();
        assert_eq!(map.get(0x7f00_0000_0008), None);
    }

    #[test]
    fn spreads_the_addresses_of_equal_sized_records() {
        for stride in [16u64, 64, 1024, 4096, 1 << 16] {
            let mut buckets = std::collections::HashSet::new();
            for k in 0..256u64 {
                let mut h = AddrHasher::default();
                h.write_u64(0x7f12_3456_0000 + k * stride);
                buckets.insert(h.finish() & 511);
            }
            assert!(buckets.len() > 128, "stride {stride}: {} of 512 buckets for 256 records", buckets.len());
        }
    }
}
