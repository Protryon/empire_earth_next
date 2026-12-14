use super::*;

/// A world of one player (handle 104, id 1) with units 11, 12 listed, the chain 11 -> 12, every checksum 3; the store
/// agrees unless told otherwise.
#[derive(Default)]
struct Mock {
    stopped: bool,
    filled: Vec<(u64, u32, u64)>,
    records: Vec<Record>,
    off_map: u32,
    store_flags: (u64, u64),
}

impl UsHost for Mock {
    fn roster(&mut self, slot: usize) -> Option<Roster> {
        let mut enemies = [0; 17];
        enemies[0] = 9;
        (slot == 1).then_some(Roster { player: 104, owner: 1, first: 11, enemies })
    }
    fn live_record(&mut self, unit: u64, list: Option<(u32, u64)>) -> (EeUnitRecord, u64) {
        let (owner, player) = list.unwrap();
        self.filled.push((unit, owner, player));
        (EeUnitRecord { id: unit as u32, ..Default::default() }, if unit == 11 { 12 } else { 0 })
    }
    fn chain_first(&mut self) -> u64 {
        11
    }
    fn chain_entry(&mut self, unit: u64) -> (u32, [u32; 2], u64) {
        (unit as u32, [3, 3], if unit == 11 { 12 } else { 0 })
    }
    fn update_order(&mut self) -> Vec<u32> {
        vec![11, 12]
    }
    fn tick(&mut self) -> u32 {
        0
    }
    fn stop(&mut self) {
        assert_eq!(self.records.len(), 1);
        self.stopped = true;
    }
    fn store_check(&mut self, objects: &[EeUnitRecord]) -> EeUnitStoreCheck {
        EeUnitStoreCheck { compared: objects.len() as u32, ..Default::default() }
    }
    fn store_unlisted(&mut self) -> Vec<u64> {
        vec![]
    }
    fn store_check_unlisted(&mut self, _objects: &[EeUnitRecord], _check: &mut EeUnitStoreCheck) -> u32 {
        0
    }
    fn store_check_on_map(&mut self, ids: &[u32], objects: &[u64]) -> u32 {
        assert_eq!(ids, &[11, 12]);
        assert_eq!(objects, &[11, 12]);
        self.off_map
    }
    fn store_checksum_flags(&mut self) -> (u64, u64) {
        self.store_flags
    }
    fn player_check(&mut self, objects: &[u64], ids: &[u32], enemies: &[u32]) -> u32 {
        assert_eq!((objects, ids, enemies.len(), enemies[0]), (&[104u64][..], &[1u32][..], 17, 9));
        0
    }
    fn order_check(&mut self, ids: &[u32]) -> (u32, Option<u32>) {
        assert_eq!(ids, &[11, 12]);
        (0, None)
    }
    fn order_count(&mut self) -> u32 {
        2
    }
    fn record(&mut self, r: &Record) {
        self.records.push(r.clone());
    }
}

#[test]
fn the_usck_tag_is_the_combat_tags_order() {
    assert_eq!(USCK, 0x4b43_5355);
}

#[test]
fn a_consistent_world_records_usck_and_goes_on() {
    let mut h = Mock { store_flags: (6, 6), ..Default::default() };
    assert_eq!(check(&mut h, 7), 2);
    assert_eq!(h.filled, vec![(11, 1, 104), (12, 1, 104)]);
    assert_eq!(h.records.len(), 1);
    assert_eq!(h.records[0].tag, USCK);
    assert_eq!(h.records[0].data, [7u32, 2, 0].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
    assert!(!h.stopped);
}

#[test]
fn a_checksum_difference_stops_the_run() {
    let mut h = Mock { store_flags: (6, 5), ..Default::default() };
    check(&mut h, 1);
    assert_eq!(h.records[0].data[8], 1);
    assert!(h.stopped);
}
