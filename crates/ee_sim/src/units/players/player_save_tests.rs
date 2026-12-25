use ee_data::known;
use std::collections::VecDeque;

use super::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trace {
    ConstructionPush,
    HerdsResize,
    HerdSnapshot,
    HerdTransfer,
    OffmapResize,
    PatrolClear,
    PatrolSave,
    SetGoalCounter,
    StorePlayerTable,
    TechDelete,
    TechCopy,
    UnitSave,
    UpgradeDummyDelete,
    UpgradeDummyNew,
    UpgradeLoad,
    WonderPush,
    WondersDetached,
    WondersClear,
    WondersForgotten,
    QueuePublished,
}

/// One value in the mock file: the primitives by their overload, a C++ part's record by its name and index.
#[derive(Clone, Debug, PartialEq)]
enum Tok {
    U(i64),
    L(i64),
    F(u32),
    B(bool),
    Obj(&'static str, i64),
    /// a part whose loader refuses what it read
    Refused,
}

/// A player's C++ side over a token file: saves append, loads consume (a read past the end fails with 5 and keeps
/// the old value, as the 4-byte adapters do).
#[derive(Default)]
struct Mock {
    saved: EeUnitsPlayerSaved,
    out: Vec<Tok>,
    input: VecDeque<Tok>,
    reads_tried: usize,
    /// the load's object operations and pushes, in order
    log: Vec<(Trace, u32, i64)>,
    // the save's C++ parts
    upgrades: Vec<bool>,
    patrols: Vec<u8>,
    tech: bool,
    goal_counter: i64,
    queued: Vec<(i64, f32)>,
    constructions: Vec<i64>,
    herds: usize,
    offmap: usize,
    wonders: Vec<i64>,
    // the load's queued map
    queued_loaded: Vec<(i64, f32)>,
}

impl Mock {
    fn read(&mut self) -> Option<Tok> {
        self.reads_tried += 1;
        self.input.pop_front()
    }
    fn obj(&mut self, name: &'static str, index: i64) -> i32 {
        match self.read() {
            Some(Tok::Obj(n, i)) => {
                assert_eq!((n, i), (name, index), "the part's record");
                0
            }
            Some(Tok::Refused) => 1,
            Some(t) => panic!("{name} {index}: read {t:?}"),
            None => 5,
        }
    }
}

impl PlayerSaveHost for Mock {
    fn read_ulong(&mut self, v: &mut u32) -> i32 {
        match self.read() {
            Some(Tok::U(x) | Tok::L(x)) => {
                *v = x as u32;
                OK
            }
            Some(t) => panic!("wrong token {t:?}"),
            None => 5,
        }
    }
    fn write_ulong(&mut self, v: u32) -> i32 {
        self.out.push(Tok::U(i64::from(v)));
        OK
    }
    fn read_long(&mut self, v: &mut i32) -> i32 {
        match self.read() {
            Some(Tok::U(x) | Tok::L(x)) => {
                *v = x as i32;
                OK
            }
            Some(t) => panic!("wrong token {t:?}"),
            None => 5,
        }
    }
    fn write_long(&mut self, v: i32) -> i32 {
        self.out.push(Tok::L(i64::from(v)));
        OK
    }
    fn read_float(&mut self, v: &mut f32) -> i32 {
        match self.read() {
            Some(Tok::F(x)) => {
                *v = f32::from_bits(x);
                OK
            }
            Some(t) => panic!("wrong token {t:?}"),
            None => 5,
        }
    }
    fn write_float(&mut self, v: f32) -> i32 {
        self.out.push(Tok::F(v.to_bits()));
        OK
    }
    fn read_bool(&mut self, v: &mut bool) -> i32 {
        match self.read() {
            Some(Tok::B(x)) => {
                *v = x;
                OK
            }
            Some(t) => panic!("wrong token {t:?}"),
            None => 5,
        }
    }
    fn write_bool(&mut self, v: bool) -> i32 {
        self.out.push(Tok::B(v));
        OK
    }
}
impl PlayerArchive for Mock {
    type Records<'w> = Self;
    fn record_phase<R>(
        &mut self,
        commit: QueueCommit,
        phase: impl FnOnce(&mut Self::Records<'_>, &mut EeUnitsPlayerSaved) -> R,
        _sim_world: &mut crate::World,
    ) -> R {
        let mut saved = self.saved;
        let result = phase(self, &mut saved);
        self.saved = saved;
        if commit == QueueCommit::Publish {
            self.log.push((Trace::QueuePublished, 0, 0));
        }
        result
    }
    fn load_rts(&mut self, _sim_world: &mut crate::World) -> i32 {
        self.obj("rts", 0)
    }
    fn save_rts(&mut self, _sim_world: &mut crate::World) -> i32 {
        self.out.push(Tok::Obj("rts", 0));
        OK
    }
    type HerdSnapshot = (u32, bool);
    fn new_herd(&mut self, _sim_world: &mut crate::World) -> HerdHandle {
        HerdHandle::fixture(1)
    }
    fn transfer_herd(&mut self, (index, save): Self::HerdSnapshot, _sim_world: &mut crate::World) -> i32 {
        self.log.push((Trace::HerdTransfer, index, i64::from(save)));
        if save {
            self.out.push(Tok::Obj("herd", i64::from(index)));
            OK
        } else {
            self.obj("herd", i64::from(index))
        }
    }
    fn missing_upgrade(&mut self, _line: u32) {
        panic!("unexpected stand-in failure")
    }
    fn end_upgrades(&mut self, _sim_world: &mut crate::World) {
        self.log.push((Trace::UpgradeDummyDelete, 0, 0));
    }
    type Technology = ();
    fn delete_tech(&mut self, _: Self::Technology, _sim_world: &mut crate::World) {
        self.log.push((Trace::TechDelete, 0, 0));
    }
    fn copy_database(&mut self, _: Self::Technology, _sim_world: &mut crate::World) {
        self.log.push((Trace::TechCopy, 0, 0));
    }
    fn load_patrol(&mut self, _sim_world: &mut crate::World) -> ee_base::fs::Result<()> {
        ee_base::fs::Error::check(self.obj("patrol", -1))
    }
    fn save_patrol(&mut self, patrol: PatrolSave) -> ee_base::fs::Result<()> {
        self.log.push((Trace::PatrolSave, patrol.fields.id, 0));
        self.out.push(Tok::Obj("patrol", -1));
        Ok(())
    }
    fn release_wonders(&mut self, _: WonderReleases, _sim_world: &mut crate::World) {
        self.log.push((Trace::WondersClear, 0, 0));
    }
}
impl PlayerRecords for Mock {
    fn clear_patrols(&mut self) {
        self.log.push((Trace::PatrolClear, 0, 0));
    }
    fn take_wonders(&mut self) -> WonderReleases {
        self.log.push((Trace::WondersDetached, 0, 0));
        WonderReleases::default()
    }
    fn forget_wonders(&mut self) {
        self.log.push((Trace::WondersForgotten, 0, 0));
    }
    type Herd = (u32, bool);
    fn herd_snapshot(&mut self, index: u32, replacement: Option<HerdHandle>) -> Self::Herd {
        self.log.push((Trace::HerdSnapshot, index, i64::from(replacement.is_none())));
        (index, replacement.is_none())
    }
    type Tree = ();
    fn tech_header(&mut self) -> (u32, Option<Self::Tree>) {
        (self.goal_counter as u32, self.tech.then_some(()))
    }
    fn before_delete(&mut self, goal_counter: Option<u32>) -> Option<Self::Tree> {
        if let Some(value) = goal_counter {
            self.log.push((Trace::SetGoalCounter, 0, value as i64));
        }
        Some(())
    }
    fn clear_tech(&mut self) {
        self.tech = false;
    }
    fn create_tech(&mut self) {
        self.tech = true;
    }
    fn load_copied_tech(&mut self) -> i32 {
        assert!(self.tech);
        self.obj("tech", 0)
    }
    fn save_tech(&mut self, _tree: Self::Tree) -> i32 {
        self.out.push(Tok::Obj("tech", 0));
        OK
    }
    fn begin_upgrades(&mut self, line: u32) -> bool {
        self.log.push((Trace::UpgradeDummyNew, line, 0));
        true
    }
    fn load_active(&mut self) -> i32 {
        self.obj("active", 0)
    }
    fn save_active(&mut self) -> i32 {
        self.out.push(Tok::Obj("active", 0));
        OK
    }
    fn load_group(&mut self, index: u32) -> i32 {
        self.obj("group", i64::from(index))
    }
    fn save_group(&mut self, index: u32) -> i32 {
        self.out.push(Tok::Obj("group", i64::from(index)));
        OK
    }
    fn load_saved_groups(&mut self) -> i32 {
        self.obj("saved groups", 0)
    }
    fn save_saved_groups(&mut self) -> i32 {
        self.out.push(Tok::Obj("saved groups", 0));
        OK
    }
    fn load_air(&mut self, index: u32) -> i32 {
        self.obj("air", i64::from(index))
    }
    fn save_air(&mut self, index: u32) -> i32 {
        self.out.push(Tok::Obj("air", i64::from(index)));
        OK
    }
    fn load_civ(&mut self) -> i32 {
        self.obj("civ", 0)
    }
    fn save_civ(&mut self) -> i32 {
        self.out.push(Tok::Obj("civ", 0));
        OK
    }
    fn load_civfile(&mut self) -> i32 {
        self.obj("civ file", 0)
    }
    fn save_civfile(&mut self) -> i32 {
        self.out.push(Tok::Obj("civ file", 0));
        OK
    }
    fn load_events(&mut self) -> i32 {
        self.obj("events", 0)
    }
    fn save_events(&mut self) -> i32 {
        self.out.push(Tok::Obj("events", 0));
        OK
    }
    fn load_offmap(&mut self, index: u32, _record: &mut EeUnitsOffMapInfo) -> i32 {
        self.obj("off map", i64::from(index))
    }
    fn save_offmap(&mut self, _record: EeUnitsOffMapInfo, index: u32) -> i32 {
        self.out.push(Tok::Obj("off map", i64::from(index)));
        OK
    }
    fn load_upgrade(&mut self, index: u32) -> i32 {
        self.log.push((Trace::UpgradeLoad, 0, i64::from(index)));
        self.obj("upgrade", i64::from(index))
    }
    fn upgrade_indices(&mut self) -> Vec<u32> {
        self.upgrades.iter().enumerate().filter_map(|(i, &present)| present.then_some(i as u32)).collect()
    }
    fn save_upgrade(&mut self, index: u32) -> i32 {
        self.out.push(Tok::Obj("upgrade", i64::from(index)));
        OK
    }
    fn store_player_table(&mut self, _: [u32; 17], _: [bool; 17]) {
        self.log.push((Trace::StorePlayerTable, 0, 0));
    }
    fn patrols(&mut self) -> Vec<PatrolSave> {
        self.patrols
            .iter()
            .enumerate()
            .filter(|&(_, &kind)| kind != 0)
            .map(|(index, &kind)| PatrolSave {
                fields: crate::units::patrol_group::GroupFields {
                    id: index as u32,
                    is_town_patrol: kind == 1,
                    is_loop: false,
                },
                ..Default::default()
            })
            .collect()
    }
    fn sites_and_herds(&mut self) -> (Vec<u32>, u32) {
        (self.constructions.iter().map(|&id| id as u32).collect(), self.herds as u32)
    }
    fn install_sites(&mut self, sites: Vec<i32>, herds: Option<u32>) {
        for id in sites {
            self.log.push((Trace::ConstructionPush, 0, i64::from(id)));
        }
        if let Some(count) = herds {
            self.log.push((Trace::HerdsResize, 0, i64::from(count)));
        }
    }
    fn offmap_and_wonders(&mut self) -> (Vec<(EeUnitsOffMapInfo, u32)>, Vec<u32>) {
        let offmap = (0..self.offmap as u32).map(|i| (EeUnitsOffMapInfo::default(), i)).collect();
        (offmap, self.wonders.iter().map(|&id| id as u32).collect())
    }
    fn install_offmap(&mut self, records: Vec<EeUnitsOffMapInfo>, wonders: Vec<i32>) {
        self.log.push((Trace::OffmapResize, 0, records.len() as i64));
        for id in wonders {
            self.log.push((Trace::WonderPush, 0, i64::from(id)));
        }
    }
    fn load_queue(&mut self, id: u32) -> i32 {
        let id = i64::from(id);
        if !self.queued_loaded.iter().any(|e| e.0 == id) {
            self.queued_loaded.push((id, 0.0));
        }
        let idx = self.queued_loaded.iter().position(|e| e.0 == id).unwrap();
        let mut first = self.queued_loaded[idx].1;
        let r = self.read_float(&mut first);
        self.queued_loaded[idx].1 = first;
        if r != OK {
            return r;
        }
        self.obj("queued list", id)
    }
    fn queue_len(&mut self) -> u32 {
        self.queued.len() as u32
    }
    fn queue_entry(&mut self, index: u32) -> (u32, f32) {
        let (id, value) = self.queued[index as usize];
        (id as u32, value)
    }
    fn save_queue_list(&mut self, index: u32) -> i32 {
        self.out.push(Tok::Obj("queued list", self.queued[index as usize].0));
        OK
    }
}
/// A record with every field distinct.
fn sample() -> EeUnitsPlayerSaved {
    let mut s = EeUnitsPlayerSaved::default();
    for (i, v) in s.scenario_variables.iter_mut().enumerate() {
        *v = 100 + i as u32;
    }
    for (i, v) in s.enemies.iter_mut().enumerate() {
        *v = (i % 2) as u32;
    }
    for (i, v) in s.tributes.iter_mut().enumerate() {
        *v = 200 + i as u32;
    }
    for (i, v) in s.resource_caps.iter_mut().enumerate() {
        *v = -300 - i as i32;
    }
    for (i, v) in s.resource_trade.iter_mut().enumerate() {
        *v = 400 + i as i32;
    }
    for (i, v) in s.insurance_refunds.iter_mut().enumerate() {
        *v = 500 + i as i32;
    }
    for (i, v) in s.send_chat_message.iter_mut().enumerate() {
        *v = i % 3 == 0;
    }
    s.chat_type = 2;
    s.combat_state = 1;
    s.game_result = 3;
    s.free_unit_counter = 7;
    s.free_unit_interval = 8;
    s.pop_limit = 200;
    s.population_count = 61;
    s.end_of_game_count = 59;
    s.num_capitols = 1;
    s.num_vital_buildings = 4;
    s.high_ground_bonus = 0.25;
    s.heal_timer = 1.5;
    s.shared_los = true;
    s.civilization_chosen = true;
    s.civ_upgrades_purchased = true;
    s
}

fn save_host() -> Mock {
    Mock {
        upgrades: vec![true, false, true, true, false],
        patrols: vec![2, 1, 0, 2],
        tech: true,
        goal_counter: 4242,
        queued: vec![(5, 0.5), (9, 2.0)],
        constructions: vec![31, 33],
        herds: 2,
        offmap: 1,
        wonders: vec![71, 72],
        ..Default::default()
    }
}

fn saved(major: u32, minor: u32, record: &EeUnitsPlayerSaved, sim_world: &mut crate::World) -> (Vec<Tok>, Mock) {
    let mut h = save_host();
    h.saved = *record;
    let r = save(&mut h, SaveVersion::new(major, minor), sim_world);
    assert_eq!(r, 0);
    assert_eq!(h.saved, *record, "a save leaves the record");
    (h.out.clone(), h)
}

fn loaded(
    major: u32,
    minor: u32,
    file: &[Tok],
    start: EeUnitsPlayerSaved,
    sim_world: &mut crate::World,
) -> (i32, EeUnitsPlayerSaved, Mock) {
    let mut h = Mock { saved: start, input: file.iter().cloned().collect(), ..Default::default() };
    let r = load(&mut h, SaveVersion::new(major, minor), sim_world);
    (r, h.saved, h)
}

#[test]
fn save_writes_the_original_order() {
    let sim_world = &mut crate::World::new();
    let (file, h) = saved(0, 280, &sample(), sim_world);
    let u = |v: i64| Tok::U(v);
    // the scenario variables, the upgrades' count and version, the present upgrades by index
    let mut head: Vec<Tok> = (100..110).map(u).collect();
    head.extend([u(3), u(0x10)]);
    for i in [0, 2, 3] {
        head.extend([u(i), Tok::Obj("upgrade", i)]);
    }
    head.extend([Tok::Obj("rts", 0), u(4242), Tok::B(true), Tok::Obj("tech", 0), Tok::L(200), u(7)]);
    head.extend((0..7).map(|i| Tok::L(-300 - i)));
    // 0.254 on: every patrol group, the towns' too, in order
    head.extend([u(3), Tok::Obj("patrol", -1), Tok::Obj("patrol", -1), Tok::Obj("patrol", -1)]);
    head.extend([Tok::Obj("saved groups", 0), Tok::L(61), Tok::L(59)]);
    assert_eq!(&file[..head.len()], &head[..]);
    let patrols: Vec<u32> = h.log.iter().filter(|e| e.0 == Trace::PatrolSave).map(|e| e.1).collect();
    assert_eq!(patrols, [0, 1, 3]);
    // the tail: off map, wonders, the free units, the trade and refunds, the vital buildings, the interval
    let mut tail = vec![u(1), Tok::Obj("off map", 0), u(2), u(71), u(72), u(7)];
    tail.extend((0..5).map(|i| Tok::L(400 + i)));
    tail.extend((0..5).map(|i| Tok::L(500 + i)));
    tail.extend([Tok::L(4), u(8)]);
    assert_eq!(&file[file.len() - tail.len()..], &tail[..]);
    // the queued improvements by key, the construction sites, the herds, the tributes' 2 x 5
    let at = |t: &Tok| file.iter().position(|x| x == t).unwrap();
    let q = at(&Tok::Obj("civ file", 0));
    assert_eq!(
        &file[q + 1..q + 12],
        &[
            u(2),
            u(5),
            Tok::F(0.5f32.to_bits()),
            Tok::Obj("queued list", 5),
            u(9),
            Tok::F(2.0f32.to_bits()),
            Tok::Obj("queued list", 9),
            u(2),
            u(31),
            u(33),
            u(2)
        ]
    );
    let t = at(&Tok::Obj("herd", 1));
    assert_eq!(&file[t + 1..t + 3], &[u(2), u(5)]);
    assert_eq!(&file[t + 3..t + 13], &(200..210).map(u).collect::<Vec<_>>()[..]);
}

#[test]
fn an_old_save_leaves_the_towns_patrols_out_and_writes_backwards() {
    let sim_world = &mut crate::World::new();
    let (file, h) = saved(0, 253, &sample(), sim_world);
    let patrols: Vec<u32> = h.log.iter().filter(|e| e.0 == Trace::PatrolSave).map(|e| e.1).collect();
    assert_eq!(patrols, [3, 0]);
    let caps = file.iter().position(|x| *x == Tok::L(-306)).unwrap();
    assert_eq!(file[caps + 1], Tok::U(2));
}

#[test]
fn load_reads_back_what_save_wrote() {
    let sim_world = &mut crate::World::new();
    let record = sample();
    let (file, _) = saved(0, 280, &record, sim_world);
    let (r, got, h) = loaded(0, 280, &file, EeUnitsPlayerSaved::default(), sim_world);
    assert_eq!(r, 0);
    assert!(h.input.is_empty(), "every value read: {:?}", h.input);
    // num_capitols is read and dropped
    assert_eq!(got, EeUnitsPlayerSaved { num_capitols: 0, ..record });
    assert_eq!(h.queued_loaded, [(5, 0.5), (9, 2.0)]);
    let pushes = |op: Trace| -> Vec<i64> { h.log.iter().filter(|e| e.0 == op).map(|e| e.2).collect() };
    assert_eq!(pushes(Trace::UpgradeLoad), [0, 2, 3]);
    assert_eq!(pushes(Trace::SetGoalCounter), [4242]);
    assert_eq!(pushes(Trace::ConstructionPush), [31, 33]);
    assert_eq!(pushes(Trace::HerdsResize), [2]);
    assert_eq!(pushes(Trace::OffmapResize), [1]);
    assert_eq!(pushes(Trace::WonderPush), [71, 72]);
    assert!(pushes(Trace::WondersClear).is_empty());
    assert_eq!(pushes(Trace::PatrolClear).len(), 1);
    // the diplomacy table goes to the store after the enemies, the tech tree is dropped before its read
    let order: Vec<Trace> = h.log.iter().map(|e| e.0).collect();
    let pos = |op: Trace| order.iter().position(|&o| o == op).unwrap();
    assert!(pos(Trace::UpgradeDummyNew) < pos(Trace::UpgradeLoad));
    assert!(pos(Trace::UpgradeDummyDelete) < pos(Trace::TechDelete));
    assert!(pos(Trace::TechDelete) < pos(Trace::TechCopy));
    assert!(pos(Trace::StorePlayerTable) < pos(Trace::ConstructionPush));
}

#[test]
fn each_era_stops_where_its_body_ended() {
    let sim_world = &mut crate::World::new();
    let (file, _) = saved(0, 280, &sample(), sim_world);
    let mut left = Vec::new();
    for (minor, line, clear) in [
        (0xd6, 4282, false),
        (0xd7, 4610, false),
        (0xe0, 4610, false),
        (0xe1, 4960, true),
        (0xe7, 4960, false),
        (0xe8, 5331, false),
    ] {
        let (_, got, h) =
            loaded(0, minor, &file, EeUnitsPlayerSaved { free_unit_counter: 99, ..Default::default() }, sim_world);
        let dummy = h.log.iter().find(|e| e.0 == Trace::UpgradeDummyNew).unwrap();
        assert_eq!(dummy.1, line, "minor {minor:#x}: the era's assertion line");
        assert_eq!(h.log.iter().any(|e| e.0 == Trace::WondersClear), clear, "minor {minor:#x}");
        assert_eq!(h.log.last().unwrap().0, Trace::QueuePublished);
        if clear {
            let tail = &h.log[h.log.len() - 4..];
            assert_eq!(
                tail.iter().map(|item| item.0).collect::<Vec<_>>(),
                [Trace::WondersDetached, Trace::WondersClear, Trace::WondersForgotten, Trace::QueuePublished,]
            );
        }
        assert_eq!(h.log.iter().filter(|e| e.0 == Trace::QueuePublished).count(), 1);
        assert_eq!(got.free_unit_counter, if minor == 0xe8 { 0 } else { 99 }, "minor {minor:#x}");
        left.push(h.input.len());
    }
    // era 1 leaves the off-map units, the wonders and era 4's words; era 2 the wonders and era 4's; 0xe8 sets the
    // free-unit counter without its word and reads no trade, refunds, vital buildings or interval (from 0xf1, 0xf2,
    // 0xf5, 0xf6)
    assert_eq!(left, [18, 16, 16, 13, 13, 13]);
    for (minor, rest) in [(0xe9, 12), (0xf0, 12), (0xf1, 7), (0xf2, 2), (0xf4, 2), (0xf5, 1), (0xf6, 0)] {
        let (_, _, h) = loaded(0, minor, &file, EeUnitsPlayerSaved::default(), sim_world);
        assert_eq!(h.input.len(), rest, "minor {minor:#x}");
    }
    let (_, _, h) = loaded(1, 0, &file, EeUnitsPlayerSaved::default(), sim_world);
    assert!(h.input.is_empty(), "a later major reads everything");
}

#[test]
fn a_short_file_keeps_the_old_values_and_the_ignored_results() {
    let sim_world = &mut crate::World::new();
    let record = sample();
    let (file, _) = saved(0, 280, &record, sim_world);
    // only three scenario variables
    let start = EeUnitsPlayerSaved { scenario_variables: [7; 10], pop_limit: 11, ..Default::default() };
    let (r, got, h) = loaded(0, 280, &file[..3], start, sim_world);
    assert_eq!(r, 5);
    assert_eq!(got.scenario_variables, [100, 101, 102, 7, 7, 7, 7, 7, 7, 7]);
    assert_eq!(got.pop_limit, 11);
    // the upgrades' count and version, the goal counter, the tech flag, the saved groups, the population and the
    // end-of-game count: the reads the original makes whatever came before
    assert_eq!(h.reads_tried, 4 + 2 + 1 + 1 + 1 + 1 + 1 + 1);
    assert!(h.log.iter().any(|e| e.0 == Trace::StorePlayerTable));
}

#[test]
fn truncated_lists_keep_completed_ids_and_only_resize_after_a_count() {
    let sim_world = &mut crate::World::new();
    let (file, _) = saved(0, 280, &sample(), sim_world);
    let mut trace = |end, op| {
        let (_, _, h) = loaded(0, 280, &file[..end], EeUnitsPlayerSaved::default(), sim_world);
        h.log.into_iter().filter(|entry| entry.0 == op).map(|entry| entry.2).collect::<Vec<_>>()
    };
    let herd = file.iter().position(|t| *t == Tok::Obj("herd", 0)).unwrap();
    assert_eq!(trace(herd - 2, Trace::ConstructionPush), [31]);
    assert_eq!(trace(herd - 1, Trace::ConstructionPush), [31, 33]);
    assert!(trace(herd - 1, Trace::HerdsResize).is_empty());
    assert_eq!(trace(herd, Trace::HerdsResize), [2]);
    let off = file.iter().position(|t| *t == Tok::Obj("off map", 0)).unwrap();
    assert!(trace(off - 1, Trace::OffmapResize).is_empty());
    assert_eq!(trace(off, Trace::OffmapResize), [1]);
    assert!(trace(off, Trace::WonderPush).is_empty());
    assert_eq!(trace(off + 3, Trace::WonderPush), [71]);
}

/// The count is the file's: 4 billion records of a file that holds two must not be allocated first.
#[test]
fn off_map_records_are_made_as_they_are_read() {
    let sim_world = &mut crate::World::new();
    let (mut file, _) = saved(0, 280, &sample(), sim_world);
    let off = file.iter().position(|t| *t == Tok::Obj("off map", 0)).unwrap();
    file.truncate(off + 1);
    file.push(Tok::Obj("off map", 1));
    file[off - 1] = Tok::U(i64::from(u32::MAX));
    let (result, _, h) = loaded(0, 280, &file, EeUnitsPlayerSaved::default(), sim_world);
    assert_eq!(result, 5);
    // the two, and the one that the file's end cut short
    assert!(h.log.contains(&(Trace::OffmapResize, 0, 3)));
}

#[test]
fn the_first_failed_queue_entry_ends_the_load() {
    let sim_world = &mut crate::World::new();
    let (file, _) = saved(0, 280, &sample(), sim_world);
    let q = file.iter().position(|x| *x == Tok::Obj("civ file", 0)).unwrap();
    // the count says 2: the file ends after it
    let (r, _, h) = loaded(0, 280, &file[..q + 2], EeUnitsPlayerSaved::default(), sim_world);
    assert_eq!(r, 5);
    assert_eq!(h.reads_tried - (q + 2), 1);
    // the first entry's list is refused; the second entry after it is good
    let list = file.iter().position(|x| matches!(x, Tok::Obj("queued list", _))).unwrap();
    let mut refused = file.clone();
    refused[list] = Tok::Refused;
    let (r, _, h) = loaded(0, 280, &refused, EeUnitsPlayerSaved::default(), sim_world);
    assert_eq!(r, 1);
    assert_eq!(h.input.len(), file.len() - (list + 1), "nothing is read after it");
}

#[test]
fn counts_past_the_arrays_read_into_a_scratch_word() {
    let sim_world = &mut crate::World::new();
    // 9 resource caps, then 3 x 5 tributes: no panic, the extra words skipped, the arrays filled
    let (file, _) = saved(0, 280, &sample(), sim_world);
    let caps = file.iter().position(|x| *x == Tok::U(7)).unwrap();
    let mut long = file[..caps].to_vec();
    long.push(Tok::U(9));
    long.extend((0..9).map(|i| Tok::L(i + 1)));
    let rest = &file[caps + 8..];
    let t = rest.iter().position(|x| *x == Tok::Obj("herd", 1)).unwrap();
    long.extend_from_slice(&rest[..t + 1]);
    long.extend([Tok::L(3), Tok::L(5)]);
    long.extend((0..15).map(|i| Tok::U(1000 + i)));
    long.extend_from_slice(&rest[t + 13..]);
    let (r, got, h) = loaded(0, 0xe8, &long, EeUnitsPlayerSaved::default(), sim_world);
    assert_eq!(r, 0);
    assert_eq!(got.resource_caps, [1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(got.tributes, [1000, 1001, 1002, 1003, 1004, 1005, 1006, 1007, 1008, 1009]);
    // the free-unit counter's word on (0xe8 reads none)
    assert_eq!(h.input.len(), 13);
}

#[test]
fn more_air_traffic_than_a_player_has_is_an_error() {
    let sim_world = &mut crate::World::new();
    let (mut file, _) = saved(0, 280, &sample(), sim_world);
    let count = file.iter().position(|x| *x == Tok::Obj("air", 0)).unwrap() - 1;
    assert_eq!(file[count], Tok::U(4));
    file[count] = Tok::U(5);
    let (r, _, h) = loaded(0, 280, &file, EeUnitsPlayerSaved::default(), sim_world);
    assert_ne!(r, 0);
    assert_eq!(h.input.front(), Some(&Tok::Obj("air", 0)));
}

/// File words and calls made during a unit transfer.
#[derive(Default)]
struct UnitIo {
    words: VecDeque<i64>,
    out: Vec<i64>,
    log: Vec<(Trace, i64, u8)>,
}

impl PlayerSaveHost for UnitIo {
    fn read_ulong(&mut self, v: &mut u32) -> i32 {
        let Some(x) = self.words.pop_front() else {
            return 5;
        };
        *v = x as u32;
        OK
    }
    fn write_ulong(&mut self, v: u32) -> i32 {
        self.out.push(i64::from(v));
        OK
    }
    fn read_long(&mut self, _v: &mut i32) -> i32 {
        unreachable!()
    }
    fn write_long(&mut self, _v: i32) -> i32 {
        unreachable!()
    }
    fn read_float(&mut self, _v: &mut f32) -> i32 {
        unreachable!()
    }
    fn write_float(&mut self, _v: f32) -> i32 {
        unreachable!()
    }
    fn read_bool(&mut self, v: &mut bool) -> i32 {
        let Some(x) = self.words.pop_front() else {
            return 5;
        };
        *v = x != 0;
        OK
    }
    fn write_bool(&mut self, v: bool) -> i32 {
        self.out.push(i64::from(v));
        OK
    }
}
impl UnitArchive for UnitIo {
    fn write_unit(&mut self, unit: &SavedUnit) -> i32 {
        self.log.push((Trace::UnitSave, unit.handle.raw_u64() as i64, unit.snapshot.depth() as u8));
        7
    }
}
#[test]
fn stand_in_required_for_missing_class_or_incompatible_record() {
    assert!(!class_fits(None, false));
    assert!(class_fits(Some((ClassId::new(5), 0)), false));
    assert!(!class_fits(Some((ClassId::new(5), 0)), true));
    assert!(class_fits(Some((ClassId::new(5), 1)), true));
    assert!(!class_fits(Some((known::unit::PATHPOINT, 0)), false));
    assert!(class_fits(Some((known::unit::PATHPOINT, 0)), true));
}
#[test]
fn a_path_point_is_saved_as_its_type_only_before_the_live_state() {
    let snapshot = || Box::new(super::super::unit_save::UnitSnapshot::capture(&crate::world::Unit::new(true)));
    let unit = SavedUnit {
        snapshot: snapshot(),
        handle: crate::ids::UnitHandle::fixture(1),
        unit_type: ClassId::new(5),
        complex: true,
    };
    let mut h = UnitIo::default();
    assert_eq!(save_unit(&mut h, &unit, SaveVersion::minor(0xe0)), 7);
    assert_eq!(h.out, [5, 1, 1]);
    let path = SavedUnit {
        snapshot: snapshot(),
        handle: crate::ids::UnitHandle::fixture(2),
        unit_type: known::unit::PATHPOINT,
        complex: false,
    };
    let mut h = UnitIo::default();
    assert_eq!(save_unit(&mut h, &path, SaveVersion::minor(0xe0)), 0);
    assert_eq!(h.out, [known::unit::PATHPOINT.raw().into(), 0]);
    assert!(h.log.is_empty());
    let mut h = UnitIo::default();
    save_unit(&mut h, &path, SaveVersion::minor(0x110));
    assert_eq!(h.out, [known::unit::PATHPOINT.raw().into(), 1, 0]);
}

#[test]
fn upgrade_fallback_uses_the_first_live_class_and_only_its_error_propagates() {
    assert_eq!(
        first_class(|i| [
            None,
            None,
            Some(crate::ids::UnitClassHandle::fixture(42)),
            Some(crate::ids::UnitClassHandle::fixture(45))
        ]
        .get(i)
        .copied()),
        Some(crate::ids::UnitClassHandle::fixture(42))
    );
    assert_eq!(first_class(|i| [None, None].get(i).copied()), None);
    assert_eq!(
        read_upgrade(Some(crate::ids::StatsHandle::fixture(8)), Some(crate::ids::StatsHandle::fixture(42)), |id| {
            assert_eq!(id, Some(crate::ids::StatsHandle::fixture(8)));
            5
        }),
        OK
    );
    assert_eq!(
        read_upgrade(None, Some(crate::ids::StatsHandle::fixture(42)), |id| {
            assert_eq!(id, Some(crate::ids::StatsHandle::fixture(42)));
            5
        }),
        5
    );
}

#[test]
fn tech_reset_on_failed_counter_read_preserves_counter_and_deletes_old_tree() {
    let sim_world = &mut crate::World::new();
    let (mut file, _) = saved(0, 280, &sample(), sim_world);
    file.truncate(file.iter().position(|t| *t == Tok::U(4242)).unwrap());
    let (_, _, h) = loaded(0, 280, &file, EeUnitsPlayerSaved::default(), sim_world);
    assert!(!h.log.iter().any(|e| e.0 == Trace::SetGoalCounter));
    assert_eq!(h.log.iter().filter(|e| e.0 == Trace::TechDelete).count(), 1);
}

#[test]
fn archive_resolves_replaced_technology_tree_after_copy() {
    use crate::units::player::PlayerQuery;
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let old = world.tech_mut().new_tree();
    let new = world.tech_mut().new_tree();
    world.player_by_handle_mut(player).unwrap().objects.technologies = Some(old);
    for goal_counter in [Some(0x8fff_ffff), None] {
        assert_eq!(ArchiveTree::BeforeDelete { player, goal_counter }.resolve(&mut world), Some(old));
        assert_eq!(world.goal_counter(), 0x8fff_ffff);
    }
    let saved = SavedTree.read(&world, Some(player));
    let p = world.player_by_handle_mut(player).unwrap();
    p.objects.technologies = Some(new);
    p.rts.player_id = crate::ids::PlayerId::new(12).unwrap();
    assert_eq!(ArchiveTree::AfterCopy { player }.resolve(&mut world), Some(new));
    assert_eq!(saved, (0x8fff_ffff, Some(old)));
    assert_eq!(SavedTree.read(&world, Some(player)), (0x8fff_ffff, Some(new)));
    assert_eq!(SavedTree.read(&world, None), (0x8fff_ffff, None));
    assert_eq!(world.tech().tree_fields(new).player_index, 12);
    assert_ne!(world.tech().tree_fields(old).player_index, 12);
}

#[test]
fn patrol_records_stay_with_the_saved_player_after_the_arena_changes() {
    use crate::units::patrol_group::new_group_in;
    use crate::units::player::PlayerQuery;

    let mut world = crate::World::new();
    let first = new_group_in(world.patrol_groups_mut());
    let second = new_group_in(world.patrol_groups_mut());
    let mut owner = Box::new(crate::world::Player::new());
    owner.lists = Some(Box::default());
    owner.lists.as_mut().unwrap().patrols.extend([second, first, second]);
    let player = world.register_unplaced_player(owner);
    let records = SavedPatrols.read(&world, Some(player));
    world.patrol_groups_mut().clear();
    assert_eq!(records.iter().map(|route| route.fields.id).collect::<Vec<_>>(), [1, 0, 1]);
    assert!(records.iter().all(|route| route.next_id == 2 && route.ids.is_empty()));
}

#[test]
fn partial_archive_commits_before_callbacks_but_keeps_the_queue_detached() {
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    world.player_by_handle_mut(player).unwrap().fields.queued.entry(crate::ids::ClassId::new(7)).0 = 1.0;
    let mut queued = None;
    let status = record_section(&mut world, player, &mut queued, QueueCommit::Detached, |_, saved, queue| {
        saved.population_count = 23;
        assert_eq!(queue.entry(crate::ids::ClassId::new(7)).0, 1.0);
        queue.entry(crate::ids::ClassId::new(7)).0 = 2.0;
        5
    });
    assert_eq!(status, 5);
    let pl = world.player_by_handle_mut(player).unwrap();
    assert_eq!(pl.saved.population_count, 23);
    assert_eq!(pl.fields.queued.entry(crate::ids::ClassId::new(7)).0, 1.0);
    pl.saved.population_count = 51;
    pl.fields.queued.entry(crate::ids::ClassId::new(7)).0 = 3.0;
    record_section(&mut world, player, &mut queued, QueueCommit::Publish, |_, saved, queue| {
        assert_eq!(saved.population_count, 51);
        assert_eq!(queue.entry(crate::ids::ClassId::new(7)).0, 2.0);
        saved.population_count = 63;
    });
    let pl = world.player_by_handle_mut(player).unwrap();
    assert_eq!(pl.saved.population_count, 63);
    assert_eq!(pl.fields.queued.entry(crate::ids::ClassId::new(7)).0, 2.0);
}

#[test]
fn short_tree_flag_clears_the_slot_without_copying_the_database() {
    let sim_world = &mut crate::World::new();
    let (mut file, _) = saved(0, 280, &sample(), sim_world);
    file.truncate(file.iter().position(|t| *t == Tok::U(4242)).unwrap() + 1);
    let mut h = Mock { tech: true, input: file.into(), ..Default::default() };
    load(&mut h, SaveVersion::minor(280), sim_world);
    assert!(!h.tech);
    assert!(h.log.contains(&(Trace::SetGoalCounter, 0, 4242)));
    assert!(h.log.contains(&(Trace::TechDelete, 0, 0)));
    assert!(!h.log.iter().any(|e| e.0 == Trace::TechCopy));
}

#[test]
fn herd_archives_resolve_the_next_entry_after_transfer() {
    let sim_world = &mut crate::World::new();
    let (file, writer) = saved(0, 280, &sample(), sim_world);
    let (_, _, reader) = loaded(0, 280, &file, EeUnitsPlayerSaved::default(), sim_world);
    for (host, saving) in [(writer, 1), (reader, 0)] {
        let herds: Vec<_> = host
            .log
            .into_iter()
            .filter(|(step, _, _)| matches!(step, Trace::HerdSnapshot | Trace::HerdTransfer))
            .collect();
        assert_eq!(
            herds,
            [
                (Trace::HerdSnapshot, 0, saving),
                (Trace::HerdTransfer, 0, saving),
                (Trace::HerdSnapshot, 1, saving),
                (Trace::HerdTransfer, 1, saving),
            ]
        );
    }
}
