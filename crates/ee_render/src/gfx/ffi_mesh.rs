//! The effect manager's capture (`effect_store.rs`, `EEEffectManager.cpp`).

use ee_sim::world::effect_store::EffectStore;

// ---- the effect manager's capture (effect_store.rs, manager_obj.rs)

/// TEST ONLY (tools/sim_capture.py EFMU): the manager's state folded into six words: the last handle, the index's,
/// the list's and the destruction queue's sizes, and an FNV-1a 64 (low, high) of the index (handle, the effect's
/// kind and own handle, in handle order), the list (own handle and kind from the head) and the queue.
pub fn capture_words<K: Copy + Eq + std::hash::Hash>(s: &EffectStore<K>, record: &dyn Fn(K) -> (u32, u32)) -> [u32; 6] {
    /// FNV-1a 64 over little-endian words
    struct Fnv(u64);
    impl Fnv {
        fn word(&mut self, value: u32) {
            for byte in value.to_le_bytes() {
                self.0 ^= u64::from(byte);
                self.0 = self.0.wrapping_mul(0x100000001b3);
            }
        }
    }
    let mut hash = Fnv(0xcbf29ce484222325u64);
    let mut cursor = 0u64;
    while let Some((handle, effect)) = s.at_or_after(cursor) {
        let (kind, own) = record(effect);
        hash.word(handle);
        hash.word(kind);
        hash.word(own);
        cursor = u64::from(handle) + 1;
    }
    let mut listed = 0u32;
    for effect in std::iter::successors(s.head(), |&effect| s.next(effect)) {
        let (kind, own) = record(effect);
        hash.word(own);
        hash.word(kind);
        listed += 1;
    }
    for i in 0..s.destroyed_len() {
        hash.word(s.destroyed_at(i));
    }
    [s.last_handle(), s.count() as u32, listed, s.destroyed_len() as u32, hash.0 as u32, (hash.0 >> 32) as u32]
}

#[cfg(test)]
mod capture_tests {
    use super::*;

    #[test]
    fn efmu_folds_the_index_the_list_and_the_queue() {
        let mut s = EffectStore::new();
        let a = s.add(0x100, true, 0);
        let b = s.add(0x200, true, 0);
        s.queue_destroy(a);
        let words = capture_words(&s, &|e| (e / 0x100, if e == 0x100 { a } else { b }));
        assert_eq!(words[0], s.last_handle());
        assert_eq!(words[1..4], [2, 2, 1]);
        let empty = capture_words(&EffectStore::<u32>::new(), &|_| (0, 0));
        assert_eq!(empty[4..], [0x84222325, 0xcbf29ce4]);
        assert_ne!(words[4..], empty[4..]);
    }
}
