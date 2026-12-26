use super::*;

/// A file of 4-byte words and a game side of unit ids and helpers.
#[derive(Default)]
struct MockIo {
    words: Vec<u32>,
    at: usize,
    ops: usize,
    fail_at: Option<usize>,
    helpers: Vec<Option<u32>>,
    loaded: Vec<u32>,
    cleared: bool,
}

impl MockIo {
    fn next_word(&mut self) -> u32 {
        self.at += 1;
        self.words[self.at - 1]
    }
}

impl ContagionFile for MockIo {
    fn number(&mut self, number: ContagionNumber<'_>) -> i32 {
        self.ops += 1;
        if self.fail_at == Some(self.ops - 1) {
            return 9;
        }
        match number {
            ContagionNumber::ReadUlong(v) => *v = self.next_word(),
            ContagionNumber::ReadLong(v) => *v = self.next_word() as i32,
            ContagionNumber::ReadFloat(v) => *v = f32::from_bits(self.next_word()),
            ContagionNumber::WriteUlong(v) => self.words.push(v),
            ContagionNumber::WriteLong(v) => self.words.push(v as u32),
            ContagionNumber::WriteFloat(v) => self.words.push(v.to_bits()),
        }
        0
    }
}

impl ManagerLoad for MockIo {
    fn clear(&mut self, _sim_world: &mut crate::World) {
        self.ops += 1;
        self.cleared = true;
    }
    fn load_helper(&mut self, calamity_index: u32) -> i32 {
        self.ops += 1;
        self.loaded.push(calamity_index);
        if self.fail_at == Some(self.ops - 1) {
            return 9;
        }
        self.at += 1; // the helper's own words: one here
        0
    }
}

impl ManagerSave for MockIo {
    fn helper_count(&mut self) -> u32 {
        self.ops += 1;
        self.helpers.len() as u32
    }
    fn helper_calamity(&mut self, index: u32) -> Option<u32> {
        self.ops += 1;
        self.helpers[index as usize]
    }
    fn save_helper(&mut self, _index: u32) -> i32 {
        self.ops += 1;
        self.words.push(0xabcd);
        0
    }
}

fn helper() -> EeContagionHelperFields {
    EeContagionHelperFields { helper_id: 4, time_since_last_spread: 250.5, time_since_last_update: 12.0 }
}

#[test]
fn a_helper_saves_and_loads_back() {
    let mut io = MockIo::default();
    let ids = [11, 12, 13];
    assert_eq!(helper_save(&mut io, &ids, &helper()), 0);
    assert_eq!(io.words[..4], [3, 11, 12, 13]);
    let mut io = MockIo { words: io.words, ..MockIo::default() };
    let mut back = EeContagionHelperFields::default();
    let mut loaded = Vec::new();
    assert_eq!(helper_load(&mut io, &mut loaded, &mut back, SaveVersion::minor(280)), 0);
    assert_eq!(back, helper());
    assert_eq!(loaded, [11, 12, 13]);
}

#[test]
fn an_old_helper_has_no_update_timer() {
    let mut io = MockIo::default();
    let ids = [5];
    helper_save(&mut io, &ids, &helper());
    let mut io = MockIo { words: io.words, ..MockIo::default() };
    let mut back = EeContagionHelperFields { time_since_last_update: 7.0, ..Default::default() };
    let mut loaded = Vec::new();
    assert_eq!(helper_load(&mut io, &mut loaded, &mut back, SaveVersion::minor(230)), 0);
    assert_eq!((back.helper_id, back.time_since_last_spread, back.time_since_last_update), (4, 250.5, 7.0));
    assert!(
        without_update_timer(SaveVersion::minor(230))
            && !without_update_timer(SaveVersion::minor(231))
            && !without_update_timer(SaveVersion::new(1, 0))
    );
}

#[test]
fn a_failed_unit_read_still_pushes_and_stops() {
    let mut io = MockIo { words: vec![3, 11, 12, 13, 4], fail_at: Some(2), ..MockIo::default() };
    let mut back = EeContagionHelperFields::default();
    let mut loaded = Vec::new();
    assert_eq!(helper_load(&mut io, &mut loaded, &mut back, SaveVersion::minor(280)), 9);
    // the failed read leaves the id the last one read (the original's one local)
    assert_eq!(loaded, [11, 11]);
}

#[test]
fn the_helper_checksum() {
    let f = helper();
    let want = (30i64 + 5 + 4 + 250.5f32.to_bits() as i64) as i32;
    assert_eq!(helper_checksum(&f, 30, 5), want);
}

#[test]
fn the_manager_saves_indexes_and_helpers_and_loads_them() {
    let sim_world = &mut crate::World::new();
    let mut io = MockIo { helpers: vec![Some(2), Some(0)], ..MockIo::default() };
    assert_eq!(manager_save(&mut io, 17, SaveVersion::minor(273)), 0);
    assert_eq!(io.words, [2, 2, 0xabcd, 0, 0xabcd, 17]);
    let mut io = MockIo { words: io.words, ..MockIo::default() };
    let mut next = -5;
    assert_eq!(manager_load(&mut io, &mut next, SaveVersion::minor(273), sim_world), 0);
    assert!(io.cleared);
    assert_eq!((io.loaded.clone(), next), (vec![2, 0], 17));
    let mut io = MockIo { words: vec![0, 99], ..MockIo::default() };
    assert_eq!(manager_load(&mut io, &mut next, SaveVersion::minor(272), sim_world), 0);
    assert_eq!(next, 0);
}

/// The clear, the count, an index, then the helper: nothing more is read after one that does not load.
#[test]
fn the_first_helper_that_does_not_load_ends_the_manager() {
    let words = vec![2, 5, 0xabcd, 6, 0xabcd, 17];
    let mut io = MockIo { words, fail_at: Some(3), ..MockIo::default() };
    let mut next = -5;
    assert_eq!(manager_load(&mut io, &mut next, SaveVersion::minor(273), &mut crate::World::new()), 9);
    assert_eq!((io.loaded, io.ops, next), (vec![5], 4, 0));
}

#[test]
fn a_helper_without_its_calamity_fails_the_save_with_9() {
    let mut io = MockIo { helpers: vec![Some(1), None, Some(0)], ..MockIo::default() };
    assert_eq!(manager_save(&mut io, 3, SaveVersion::minor(273)), 9);
    assert_eq!(io.words, [3, 1, 0xabcd]);
}

#[test]
fn helper_save_stops_at_a_failed_unit_before_writing_the_timers() {
    let mut io = MockIo { fail_at: Some(2), ..Default::default() };
    assert_eq!(helper_save(&mut io, &[11, 12, 13], &helper()), 9);
    assert_eq!(io.words, [3, 11]);
    assert_eq!(io.ops, 3);
}
