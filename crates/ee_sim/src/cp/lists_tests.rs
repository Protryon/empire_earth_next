//! The computer player's lists: the centres' records and their keys, the digests (the forwarders run over the
//! game's host: the PLCE captures of the placement and oracle profiles check them).

use super::lists::*;

#[test]
fn centres_are_listed_at_either_end_and_keep_their_key() {
    let mut l = EeCpLists::default();
    let a = new_center();
    let b = new_center();
    l.list_center(a, false);
    let a_key = l.handle_at(0);
    l.list_center(b, true);
    let b_key = l.handle_at(0);
    l.center_mut(a_key).unwrap().units.push(7);
    assert_eq!(l.handles().collect::<Vec<_>>(), vec![b_key, a_key]);
    assert_eq!(l.handle_at(1), a_key);
    assert_eq!(l.centers[1].units, vec![7]);
    l.centers.reorder([a_key, b_key].into_iter().filter_map(crate::ids::CenterHandle::from_u64).collect());
    assert_eq!(l.center(a_key).unwrap().units, vec![7]);
    assert_eq!(l.handle_at(0), a_key);
    // A centre listed after the others went gets a new key.
    assert_eq!(l.centers.take().len(), 2);
    l.list_center(new_center(), false);
    assert!(l.handle_at(0) != a_key && l.handle_at(0) != b_key);
}

#[test]
fn the_digests_hash_the_lists_as_the_capture_did() {
    let l = EeCpLists {
        centers: [Box::new(CpCenter { units: vec![3, 4], main: 9, active: true })].into_iter().collect(),
        history: vec![(20, 1)],
        kill: vec![5, 6],
        zones: vec![EeCpDangerZone::default()],
    };
    // the FNV-1a 64 of the little-endian words (count, ids, main), as EECPPlaceCapture.cpp's
    let mut h: u64 = 0xcbf29ce484222325;
    for w in [2u32, 3, 4, 9] {
        for b in w.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
    }
    assert_eq!(centers_digest(&l), [1, h as u32, (h >> 32) as u32]);
    let d = lists_digest(&l);
    assert_eq!((d[0], d[2], d[3], d[4]), (1, 2, 1, 1));
}
