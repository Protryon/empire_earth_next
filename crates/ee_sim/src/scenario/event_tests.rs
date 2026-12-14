use super::*;
use std::collections::BTreeMap;

/// A world of one player, its unit class and upgrade, the effect table and the units (fake handles), recording
/// every statement.
struct Fake {
    effects: Vec<EeScenarioEvEffect>,
    player: Box<EeUnitsPlayerFields>,
    class: Box<EeUnitsUnitClassFields>,
    upgrade: Box<EeUnitsUnitClassUpgradeFields>,
    events: Vec<Vec<i32>>,
    /// answers by op (default 0)
    answers: BTreeMap<u32, i64>,
    /// unit handle -> (hit points, complex, next)
    units: BTreeMap<i64, (i64, bool, i64)>,
    capture: bool,
    enabled: bool,
    names: Vec<(i64, f32)>,
    log: Vec<(u32, [i64; 4])>,
    records: Vec<Record>,
    steps: Vec<(u32, bool, i32)>,
    walks: Vec<[i32; 5]>,
    rescales: Vec<(i32, u32, i32)>,
    of_type: Vec<u64>,
    class_sets: BTreeMap<u32, Vec<i64>>,
    visited_classes: Vec<i64>,
}

const PLAYER: i64 = 0x1000;
const CLASS: i64 = 0x2000;
const UPGRADE: i64 = 0x3000;

impl Fake {
    fn new() -> Fake {
        let class = EeUnitsUnitClassFields {
            mUnitType: 7,
            mAttack: 10,
            mHitPoints: 100,
            mTechnology: 55,
            ..Default::default()
        };
        let upgrade = EeUnitsUnitClassUpgradeFields { mAttack: 12.0, mMaxHitPoints: 100, ..Default::default() };
        Fake {
            effects: Vec::new(),
            player: Box::default(),
            class: Box::new(class),
            upgrade: Box::new(upgrade),
            events: Vec::new(),
            answers: BTreeMap::new(),
            units: BTreeMap::new(),
            capture: false,
            enabled: false,
            names: Vec::new(),
            log: Vec::new(),
            records: Vec::new(),
            steps: Vec::new(),
            walks: Vec::new(),
            rescales: Vec::new(),
            of_type: Vec::new(),
            class_sets: BTreeMap::new(),
            visited_classes: Vec::new(),
        }
    }
    fn ops(&self) -> Vec<u32> {
        self.log.iter().map(|(o, _)| *o).collect()
    }
    fn has(&self, op: u32) -> Vec<[i64; 4]> {
        self.log.iter().filter(|(o, _)| *o == op).map(|(_, a)| *a).collect()
    }
}

impl EvHost for Fake {
    fn op(&mut self, op: u32, a: [i64; 4]) -> i64 {
        self.log.push((op, a));
        match op {
            EE_SCENARIO_EV_PLAYER | EE_SCENARIO_EV_CURRENT_PLAYER => PLAYER,
            EE_SCENARIO_EV_PLAYER_ID => 2,
            EE_SCENARIO_EV_PLAYER_FIELDS => &mut *self.player as *mut _ as usize as i64,
            EE_SCENARIO_EV_CLASS => CLASS,
            EE_SCENARIO_EV_CLASS_FIELDS => &mut *self.class as *mut _ as usize as i64,
            EE_SCENARIO_EV_UPGRADE | EE_SCENARIO_EV_GET_UPGRADE => UPGRADE,
            EE_SCENARIO_EV_UPGRADE_FIELDS => &mut *self.upgrade as *mut _ as usize as i64,
            EE_SCENARIO_EV_UPGRADE_CLASS => CLASS,
            EE_SCENARIO_EV_CLASS_COUNT => 10,
            EE_SCENARIO_EV_FIRST_UNIT => self.units.keys().next().copied().unwrap_or(0),
            EE_SCENARIO_EV_NEXT_UNIT => self.units[&a[0]].2,
            EE_SCENARIO_EV_UNIT_TYPE => 7,
            EE_SCENARIO_EV_UNIT_HIT_POINTS => self.units[&a[0]].0,
            EE_SCENARIO_EV_UNIT_COMPLEX => {
                if self.units[&a[0]].1 {
                    a[0] + 1
                } else {
                    0
                }
            }
            EE_SCENARIO_EV_COMPLEX_BUILT => 1,
            EE_SCENARIO_EV_UNIT_ON_TILE => 1,
            EE_SCENARIO_EV_UNIT_ID => a[0] & 0xff,
            EE_SCENARIO_EV_COMPLEX_AS_UNIT => a[0],
            _ => self.answers.get(&op).copied().unwrap_or(0),
        }
    }
    fn capturing(&mut self) -> bool {
        self.capture
    }
    fn commit(&mut self, record: &Record) {
        self.records.push(record.clone());
    }
    fn unit_step(&mut self, id: u32, _t: i32, _hp: i32, _f: u32, _fl: i32, applies: bool, value: i32) {
        self.steps.push((id, applies, value));
    }
    fn unit_walk(&mut self, walk: i32, effect: i32, unit_type: i32, a: i32, b: i32) {
        self.walks.push([walk, effect, unit_type, a, b]);
    }
    fn rescale(&mut self, what: i32, unit: u32, value: i32, _old: u32, _new: i32, _amount: f32) {
        self.rescales.push((what, unit, value));
    }
    fn units_of_type(&mut self, _unit_type: i32, _index: i32) -> Vec<u64> {
        self.of_type.clone()
    }
    fn effect_state(&mut self, k: u32) -> (Option<EeScenarioEvEffect>, bool) {
        (self.effects.get(k as usize).copied(), self.enabled)
    }
    fn event_count(&mut self, event: i32) -> Option<usize> {
        self.events.get(event as usize).map(Vec::len)
    }
    fn event_effect(&mut self, event: i32, index: usize) -> Option<i32> {
        self.events.get(event as usize)?.get(index).copied()
    }
    fn set_name(&mut self, upgrade: i64, id: f32) {
        self.names.push((upgrade, id));
    }
    fn classes_in_set(&mut self, set: u32) -> Vec<i64> {
        self.class_sets.get(&set).cloned().unwrap_or_default()
    }
    fn class_fields(&mut self, class: i64) -> EeUnitsUnitClassFields {
        self.visited_classes.push(class);
        *self.class
    }
    fn with_player_fields(&mut self, _player: i64, f: &mut dyn FnMut(&mut EeUnitsPlayerFields)) {
        f(&mut self.player);
    }
    fn with_upgrade_fields(&mut self, _upgrade: i64, f: &mut dyn FnMut(&mut EeUnitsUnitClassUpgradeFields)) {
        f(&mut self.upgrade);
    }
}

fn effect(kind: i32, attribute: i32) -> EeScenarioEvEffect {
    EeScenarioEvEffect { mKind: kind, mAttribute: attribute, mUnitClass: 3, mUnitSet: -1, ..Default::default() }
}

#[test]
fn the_effect_record_is_the_dbeffects_row() {
    assert_eq!(std::mem::size_of::<EeScenarioEvEffect>(), 88);
    assert_eq!(std::mem::offset_of!(EeScenarioEvEffect, mRunOnLoad), 0x44);
    let mut raw = [0u8; 88];
    raw[8..12].copy_from_slice(&1.5f32.to_le_bytes());
    raw[20..24].copy_from_slice(&42i32.to_le_bytes());
    raw[32..36].copy_from_slice(&2i32.to_le_bytes());
    raw[68] = 1;
    raw[70..72].copy_from_slice(&0x1234u16.to_le_bytes());
    raw[84..88].copy_from_slice(&(-7i32).to_le_bytes());
    let decoded = EeScenarioEvEffect::from_le_bytes(&raw);
    assert_eq!(decoded.mValue, 1.5);
    assert_eq!(decoded.mUnitClass, 42);
    assert_eq!(decoded.mKind, 2);
    assert_eq!(decoded.mRunOnLoad, 1);
    assert_eq!(decoded.mUnused4, 0x1234);
    assert_eq!(decoded.mUnused8, -7);
}

#[test]
fn the_upgrade_block_zeroes_the_media_counts() {
    let f = EeUnitsUnitClassUpgradeFields { mMediaCount: 5, mButtonLoadCount: 6, mAttack: 2.0, ..Default::default() };
    let b = upgrade_bytes(&f);
    let size = 228usize; // C ABI offset of mIsInitialized (30*f32 + 26*i32/u32 + 4*bool)
    assert_eq!(b.len(), size + 4);
    assert_eq!(u32::from_le_bytes(b[0..4].try_into().unwrap()) as usize, size);
    // mMediaCount and mButtonLoadCount sit at C ABI offsets 208 and 212 (after 30 f32 + 22 i32)
    let media = 4 + (30 + 22) * 4;
    assert!(b[media..media + 8].iter().all(|&x| x == 0));
    // mAttack is the 22nd f32 (index 21)
    let attack = 4 + 21 * 4;
    assert_eq!(&b[attack..attack + 4], &2.0f32.to_le_bytes());
    // Changing media counts does not change the serialized bytes
    assert_eq!(b, upgrade_bytes(&EeUnitsUnitClassUpgradeFields { mAttack: 2.0, ..Default::default() }));
}

#[test]
fn an_attack_effect_changes_the_upgrade_and_records_evat_then_evrn() {
    let mut h = Fake::new();
    h.effects = vec![effect(9, 0), EeScenarioEvEffect { mOffset: 3.0, ..effect(2, 1) }];
    h.events = vec![vec![1]];
    h.capture = true;
    assert_eq!(trigger(&mut h, 0, 4, 77, 0, 0), 0);
    assert_eq!(h.upgrade.mAttack, 15.0); // the upgrade's 12 plus the offset
    let tags: Vec<u32> = h.records.iter().map(|r| r.tag).collect();
    assert_eq!(tags, vec![tag(b"EVAT"), tag(b"EVAT"), tag(b"EVRN")]);
    // the class record: 1, effect 1, type 7, the block before and after, the result 0 between them
    let class = &h.records[0].data;
    assert_eq!(&class[0..12], &[1, 0, 0, 0, 1, 0, 0, 0, 7, 0, 0, 0]);
    // the call record: 0, effect 1, attribute 1, the player index 4, the player block (id 2, bonus 0, fee 0, flag
    // 0), the class count, the result, the player block again
    let call = &h.records[1].data;
    let words: Vec<i32> = call.chunks(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect();
    assert_eq!(words, vec![0, 1, 1, 4, 2, 0, 0, 0, 1, 0, 2, 0, 0, 0]);
    let run: Vec<i32> = h.records[2].data.chunks(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect();
    assert_eq!(run, vec![1, 2, 1, 4, 77, -1, 0, 0]);
}

#[test]
fn without_capture_no_record_and_the_player_attributes_apply_once() {
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mFactor: 0.25, ..effect(2, 38) }];
    h.events = vec![vec![0]];
    trigger(&mut h, 0, 1, 0, PLAYER, 0);
    assert_eq!(h.player.mTributeFee, 0.25);
    assert!(h.records.is_empty());
    assert!(h.has(EE_SCENARIO_EV_UPGRADE).is_empty());
}

#[test]
fn a_bad_event_or_effect_runs_nothing() {
    let mut h = Fake::new();
    h.events = vec![vec![5]];
    assert_eq!(trigger(&mut h, -1, 0, 0, 0, 0), 0);
    assert_eq!(trigger(&mut h, 3, 0, 0, 0, 0), 0);
    assert_eq!(trigger(&mut h, 0, 0, 0, 0, 0), 9); // effect 5 is not in the table
}

#[test]
fn max_hit_points_rescale_the_units_then_the_pending_ones() {
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mOffset: 100.0, ..effect(2, 6) }];
    h.events = vec![vec![0]];
    h.answers.insert(EE_SCENARIO_EV_VARIANT_FACTOR, 1.0f32.to_bits() as i64);
    h.units.insert(0x10, (50, true, 0));
    h.capture = true;
    trigger(&mut h, 0, 1, 0, PLAYER, 0);
    assert_eq!(h.upgrade.mMaxHitPoints, 200);
    assert_eq!(h.has(EE_SCENARIO_EV_SET_HIT_POINTS), vec![[0x10, 100, 0, 0]]);
    assert_eq!(h.rescales, vec![(0, 0x10, 50)]);
    assert_eq!(h.walks.iter().map(|w| w[0]).collect::<Vec<_>>(), vec![2, 3]);
    assert_eq!(h.walks[0][3..], [100, 200]);
}

#[test]
fn line_of_sight_turns_sight_off_changes_it_and_on_again() {
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mValue: 9.0, ..effect(2, 4) }];
    h.events = vec![vec![0]];
    h.units.insert(0x10, (50, false, 0));
    trigger(&mut h, 0, 1, 0, PLAYER, 0);
    let ops: Vec<u32> =
        h.ops().into_iter().filter(|&o| o == EE_SCENARIO_EV_SIGHT_OFF || o == EE_SCENARIO_EV_SIGHT_ON).collect();
    assert_eq!(ops, vec![EE_SCENARIO_EV_SIGHT_OFF, EE_SCENARIO_EV_SIGHT_ON]);
    assert_eq!(h.upgrade.mLineOfSight, 9.0);
}

#[test]
fn terrain_changes_the_mask_and_walks_the_set() {
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mValue: 1.0, mTerrainType: 3, mUnitSet: 4, ..effect(2, 42) }];
    h.events = vec![vec![0]];
    h.answers.insert(EE_SCENARIO_EV_UNIT_SET, 0x77);
    trigger(&mut h, 0, 1, 0, PLAYER, 0);
    assert_eq!(h.upgrade.mTerrainMask as u32, effects::terrain_mask(0, 3, true));
    assert_eq!(h.has(EE_SCENARIO_EV_PATHFINDING), vec![[0x77, PLAYER, 3, 1]]);
    h.upgrade.mTerrainMask = 0;
    assert!(pathfinding(&mut h, PLAYER, 3, true, 2));
    assert_eq!(h.upgrade.mTerrainMask as u32, effects::terrain_mask(0, 3, true));
    h.upgrade.mTerrainMask = 0;
    assert!(pathfinding(&mut h, PLAYER, 3, true, 12)); // past the class table
    assert_eq!(h.upgrade.mTerrainMask, 0);
}

#[test]
fn the_button_refreshes_the_local_players_groups_of_the_class() {
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mButton: 4, mTechnology: 9, ..effect(1, 0) }];
    h.events = vec![vec![0]];
    h.answers.insert(EE_SCENARIO_EV_TREE_NODE, 0x50);
    h.answers.insert(EE_SCENARIO_EV_BUTTON, 0x60);
    h.answers.insert(EE_SCENARIO_EV_GROUP_FIRST, 0x10);
    h.answers.insert(EE_SCENARIO_EV_UNIT_CLASS, CLASS);
    h.answers.insert(EE_SCENARIO_EV_UI_EXISTS, 1);
    assert_eq!(trigger(&mut h, 0, 1, 0, PLAYER, 0), 0);
    assert_eq!(h.has(EE_SCENARIO_EV_NODE_SET_BUTTON), vec![[0x50, 4, 0, 0]]);
    assert_eq!(h.has(EE_SCENARIO_EV_SET_CLASS_BUTTON), vec![[PLAYER, 7, 0x60, 0]]);
    assert_eq!(h.has(EE_SCENARIO_EV_POST_REFRESH_GROUP).len(), 20);
    h.answers.remove(&EE_SCENARIO_EV_BUTTON);
    assert_eq!(trigger(&mut h, 0, 1, 0, PLAYER, 0), 9);
}

#[test]
fn a_conversion_of_every_unit_copies_the_levels_and_replaces_them() {
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mNewUnitClass: 5, ..effect(19, 0) }];
    h.events = vec![vec![0]];
    h.enabled = true;
    h.answers.insert(EE_SCENARIO_EV_REPLACE_UNIT, 0x99);
    h.units.insert(0x10, (50, true, 0));
    h.of_type = vec![0x10];
    assert_eq!(trigger(&mut h, 0, 1, 0, 0, 0), 0);
    assert_eq!(h.has(EE_SCENARIO_EV_COPY_LEVELS), vec![[UPGRADE, UPGRADE, 0, 0]]);
    assert_eq!(h.has(EE_SCENARIO_EV_REPLACE_QUEUED), vec![[PLAYER, CLASS, 55, 0]]);
    assert_eq!(h.has(EE_SCENARIO_EV_REPLACE_UNIT), vec![[0x10, 1, CLASS, 0]]);
    assert_eq!(h.walks, vec![[7, 0, 3, 0, 5]]);
    h.of_type.clear();
    h.walks.clear();
    assert_eq!(trigger(&mut h, 0, 1, 0, 0, 0), 3);
    assert_eq!(h.walks, vec![[7, 0, 3, 4, 5]]);
}

#[derive(Default)]
struct File {
    opened: bool,
    length: Option<u32>,
    numbers: std::collections::VecDeque<(u32, i32)>,
    blocks: std::collections::VecDeque<(Vec<u8>, i32)>,
}

impl EventFile for File {
    fn open_read(&mut self) {
        assert!(!self.opened);
        self.opened = true;
    }
    fn length_or(&self, fallback: u32) -> u32 {
        assert!(self.opened);
        self.length.unwrap_or(fallback)
    }
    fn number(&mut self) -> (u32, i32) {
        self.numbers.pop_front().unwrap()
    }
    fn block(&mut self, out: &mut [u8]) -> i32 {
        let (data, status) = self.blocks.pop_front().unwrap();
        out.copy_from_slice(&data);
        status
    }
}

#[test]
fn event_databases_keep_length_fallback_empty_rows_and_last_read_status() {
    let mut effects = File { length: Some(216), blocks: [(vec![0; 176], 9)].into(), ..Default::default() };
    let mut events = File {
        numbers: [(7, 0), (0, 4), (8, 0), (0, 5)].into(),
        blocks: [(vec![0; 100], 1), (vec![0; 100], 2)].into(),
        ..Default::default()
    };
    let (table, status) = EvTable::load(&mut events, &mut effects);
    assert_eq!(status, 5);
    assert_eq!(table.effects.len(), 2);
    assert_eq!(table.events.len(), 2);
    let ev = table.event_by_id(1).unwrap();
    assert_eq!((ev.mID, ev.mNumEffects), (8, 0));
    assert!(ev.effects.is_empty());
    assert!(table.event_by_id(-1).is_none() && table.event_by_id(2).is_none());
}

#[test]
fn event_block_reads_keep_the_file_status_and_little_endian_record_order() {
    let mut data = vec![0; 176];
    data[96..100].copy_from_slice(&1.25_f32.to_le_bytes());
    let mut effects = File { length: Some(176), blocks: [(data, 8)].into(), ..Default::default() };
    let mut events = File {
        length: Some(116),
        numbers: [(7, 0), (2, 3)].into(),
        blocks: [(vec![0; 100], 0), (vec![1, 0, 0, 0, 255, 255, 255, 255], 7)].into(),
        ..Default::default()
    };
    let (table, status) = EvTable::load(&mut events, &mut effects);
    assert_eq!(status, 7);
    let row = table.event_by_id(0).unwrap();
    assert_eq!((row.mID, row.mNumEffects), (7, 2));
    assert_eq!(row.effects, [1, -1]);
    assert_eq!(table.effect_by_index(0).unwrap().mValue, 0.);
    assert_eq!(table.effect_by_index(1).unwrap().mValue, 1.25);
    assert!(table.effect_by_index(2).is_none());
}

#[test]
fn attribute_uses_the_set_snapshot_in_order_and_skips_empty_sets() {
    let mut h = Fake::new();
    h.effects = vec![EeScenarioEvEffect { mOffset: 3.0, mUnitClass: -1, mUnitSet: 4, ..effect(2, 1) }];
    h.events = vec![vec![0]];
    assert_eq!(trigger(&mut h, 0, 1, 0, PLAYER, 0), 0);
    assert!(h.visited_classes.is_empty());
    assert_eq!(h.upgrade.mAttack, 12.0);
    h.class_sets.insert(4, vec![CLASS + 2, CLASS]);
    assert_eq!(trigger(&mut h, 0, 1, 0, PLAYER, 0), 0);
    assert_eq!(h.visited_classes, [CLASS + 2, CLASS]);
    assert_eq!(h.upgrade.mAttack, 18.0);
}

#[test]
fn event_suppression_is_local_to_the_world() {
    let mut first = crate::World::new();
    let second = crate::World::new();
    assert!(!first.event_table.suppressed);
    first.event_table.set_events_enabled(false);
    assert!(first.event_table.suppressed);
    assert!(!second.event_table.suppressed);
    first.event_table.set_events_enabled(true);
    assert!(!first.event_table.suppressed);
}
