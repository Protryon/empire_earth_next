//! The scenario capture records over a table world: each record's bytes as the C++ wrote them.

use super::*;
use crate::app::capture_record::Record;
use crate::game_ids::ResourceType;
use crate::ids::PlayerId;
use crate::scenario::condition::PlayerReference;
use crate::scenario::fields::{
    EeScenarioConditionFields, EeScenarioEffectFields, EeScenarioObjectFields, EeScenarioTriggerFields,
};
use crate::scenario::world_views::{read_world, write_world};

fn draw(single: bool, players: Option<&[PlayerId]>, seed: u32) -> PlayerCapture<'_> {
    PlayerCapture { reference: PlayerReference(1), single, chosen: PlayerId::new(2), players, seed }
}

/// Saves write their element ID into the file.
#[derive(Default)]
struct Table {
    committed: Vec<Record>,

    manager: Option<ScenarioManagerId>,
    seed: u32,
    players: usize,
    files: Files,
    /// The header published in the World of the test.
    header: Option<crate::world::Header>,
    physics: Option<super::super::entry::ScenarioPhysics>,
}

#[derive(Default)]
struct Files {
    replace_next: Option<(ScenarioManagerId, ScenarioElementId)>,
    fail_on: Option<u64>,
    saved: Vec<CaptureSave>,
    made: usize,
    freed: usize,
}

impl CaptureFiles for Files {
    fn new_file(&mut self) -> MemoryFile {
        self.made += 1;
        MemoryFile::new(MemoryBuffer::new(1000, true, 1))
    }

    fn finish_file(&mut self, file: MemoryFile) {
        drop(file);
        self.freed += 1;
    }

    fn save_file(
        &mut self,
        world: &mut crate::World,
        target: CaptureSave,
        file: &mut MemoryFile,
        _: SaveVersion,
    ) -> i64 {
        self.saved.push(target);
        let object = match target {
            CaptureSave::Element(_, id) => id.to_raw(),
            CaptureSave::Manager(id) => id.to_raw(),
            CaptureSave::Groups(player) => player.raw_u64(),
        };
        let _ = file.state_mut().write(&object.to_le_bytes());
        if let Some((manager, next)) = self.replace_next.take() {
            if let Some(m) = world.scenario_mut().manager_mut(manager) {
                let triggers = m.lists.list_mut(ScenarioElementKind::Triggers);
                triggers[1] = next;
                triggers.push(next);
            }
        }
        if self.fail_on == Some(object) {
            -7
        } else {
            0
        }
    }
}

impl CaptureWorld for Table {
    fn commit(&mut self, record: Record) {
        self.committed.push(record);
    }

    type Files = Files;
    fn source(&mut self) -> (crate::scenario::world_views::ScenarioContext<'_>, &mut Files) {
        {
            let mut scene = crate::scenario::world_views::fixture_scene(self.header);
            scene.physics = self.physics;
            (scene, &mut self.files)
        }
    }

    fn seed(&mut self, _: &crate::World) -> u32 {
        self.seed
    }
    fn scene(&mut self, sim_world: &crate::World) -> CaptureScene {
        let cinematic = self.header.is_some_and(|header| header.of(sim_world).in_cinematic());
        CaptureScene { manager: self.manager, cinematic }
    }
    fn player_count(&mut self, _sim_world: &crate::World) -> usize {
        self.players
    }
}

fn round_save(w: &mut Table, manager: ScenarioManagerId, version: SaveVersion) {
    let (scene, files) = w.source();
    let record = scene.owner().update(|world| round_save_in(world, files, manager, version));
    w.commit(record);
}

fn words(r: &Record) -> Vec<u32> {
    r.data.chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect()
}

fn fnv_text(t: &str) -> u64 {
    fnv(FNV_BASIS, t.as_bytes())
}

/// The player's seat.
fn p(slot: u8) -> PlayerId {
    PlayerId::new(slot).unwrap()
}

#[test]
fn a_condition_record_holds_its_numbers_texts_clock_and_seeds() {
    let mut w = Table::default();
    let (cid, mid) = write_world(|world| {
        let store = world.scenario_mut();
        let cid = store.new_element(ScenarioElementKind::Conditions);
        let c = store.element_mut(cid).unwrap().as_condition_mut().unwrap();
        c.fields = EeScenarioConditionFields {
            kind: 3,
            technology: -2,
            id: 9,
            uses_hour: true,
            is_trigger_on: true,
            ..Default::default()
        };
        c.chat_text.assign_bytes(b"hello");
        let mid = store.new_manager();
        let m = store.manager_mut(mid).unwrap();
        m.fields.time = 1.5;
        m.data.last_chat_text.assign_bytes(b"Hello there");
        (cid, mid)
    });
    let c = cid;
    w.manager = Some(mid);
    w.seed = 77;
    crate::scenario::world_views::fixture_scene(None)
        .owner()
        .update(|sim_world| condition(&mut w, c, true, 5, sim_world));
    let r = &w.committed;
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].tag, u32::from_le_bytes(*b"SMCE"));
    let v = words(&r[0]);
    assert_eq!(&v[..8], &[9, 3, 0, 0, 0, 0, 0, (-2i32) as u32]);
    // the id and 15 numbers, then the flags word, the texts' hashes, the clock, the seeds and the result
    assert_eq!(v[16], 1 | 16);
    let d = &r[0].data;
    assert_eq!(u64::from_le_bytes(d[68..76].try_into().unwrap()), fnv_text("hello"));
    assert_eq!(u64::from_le_bytes(d[76..84].try_into().unwrap()), fnv_text("Hello there"));
    assert_eq!(f32::from_le_bytes(d[84..88].try_into().unwrap()), 1.5);
    assert_eq!(&v[22..], &[5, 77, 1]);
    write_world(|world| {
        world.scenario_mut().remove_manager(mid);
        world.scenario_mut().remove_element(cid);
    });
}

#[test]
fn a_condition_without_a_manager_has_empty_texts_and_clock() {
    let sim_world = &mut crate::World::new();
    let mut w = Table::default();
    let cid = write_world(|world| {
        let store = world.scenario_mut();
        let cid = store.new_element(ScenarioElementKind::Conditions);
        let c = store.element_mut(cid).unwrap().as_condition_mut().unwrap();
        c.fields = EeScenarioConditionFields::default();
        cid
    });
    condition(&mut w, cid, false, 0, sim_world);
    write_world(|world| world.scenario_mut().remove_element(cid));
    let r = &w.committed;
    let d = &r[0].data;
    assert_eq!(u64::from_le_bytes(d[68..76].try_into().unwrap()), FNV_BASIS); // a null chat text
    assert_eq!(u64::from_le_bytes(d[76..84].try_into().unwrap()), 0);
    assert_eq!(f32::from_le_bytes(d[84..88].try_into().unwrap()), 0.);
}

#[test]
fn interleaved_worlds_keep_separate_record_streams() {
    let sim_world = &mut crate::World::new();
    let mut first = Table::default();
    let mut second = Table::default();
    players(&mut first, CaptureScope::Scenario, draw(false, None, 11), sim_world);
    players(&mut second, CaptureScope::Scenario, draw(false, None, 22), sim_world);
    players(&mut first, CaptureScope::Scenario, draw(false, None, 33), sim_world);
    assert_eq!(first.committed.len(), 2);
    assert_eq!(second.committed.len(), 1);
    assert_eq!(words(&first.committed[0]), [1, 0, 2, u32::MAX, 0, 11, 0]);
    assert_eq!(words(&first.committed[1]), [1, 0, 2, u32::MAX, 0, 33, 0]);
    assert_eq!(words(&second.committed[0]), [1, 0, 2, u32::MAX, 0, 22, 0]);
}

#[test]
fn placement_retry_records_the_inner_attempt_before_the_outer_seed() {
    let sim_world = &mut crate::World::new();
    let mut table = Table { seed: 9, ..Default::default() };
    let id = ScenarioElementId::from_parts(3, 1);
    placement(&mut table, id, ClassId::new(41), false, true, [3.5, -1.0], 7, sim_world);
    placement(&mut table, id, ClassId::new(41), true, true, [3.5, -1.0], 2, sim_world);
    for (record, flags, seed) in [(&table.committed[0], 2, 7), (&table.committed[1], 3, 2)] {
        assert_eq!(record.tag, u32::from_le_bytes(*b"SMFP"));
        assert_eq!(words(record), [u32::MAX, 41, flags, 3.5f32.to_bits(), (-1.0f32).to_bits(), seed, 9]);
    }
}

#[test]
fn player_capture_preserves_missing_empty_and_ordered_lists() {
    let sim_world = &mut crate::World::new();
    let mut w = Table { players: 8, seed: 23, ..Default::default() };
    players(&mut w, CaptureScope::Scenario, draw(false, None, 17), sim_world);
    players(&mut w, CaptureScope::Scenario, draw(false, Some(&[]), 17), sim_world);
    players(&mut w, CaptureScope::Scenario, draw(false, Some(&[p(3), p(0), p(2)]), 17), sim_world);
    let records = &w.committed;
    assert_eq!(records.len(), 3);
    assert_eq!(words(&records[0]), [1, 0, 2, u32::MAX, 8, 17, 23]);
    assert_eq!(words(&records[1]), [1, 0, 2, 0, 8, 17, 23]);
    assert_eq!(words(&records[2]), [1, 0, 2, 3, 3, 0, 2, 8, 17, 23]);
}

#[test]
fn an_object_evaluate_keeps_the_choices_and_areas_inside_it_out() {
    let owner = crate::scenario::world_views::fixture_scene(None).owner();
    let mut w = Table::default();
    let (oid, mid) = write_world(|world| {
        let store = world.scenario_mut();
        let oid = store.new_element(ScenarioElementKind::Objects);
        let o = store.element_mut(oid).unwrap().as_object_mut().unwrap();
        o.fields = EeScenarioObjectFields { owner: 4, is_dynamic: true, ..Default::default() };
        o.units.items = vec![7, 8];
        let mid = store.new_manager();
        let [a, b] = std::array::from_fn(|_| store.new_element(ScenarioElementKind::Objects));
        store.manager_mut(mid).unwrap().lists.list_mut(ScenarioElementKind::Objects).extend([a, b, oid]);
        (oid, mid)
    });
    w.manager = Some(mid);
    let scene = crate::scenario::world_views::fixture_scene(None);
    let before = read_world(|world| {
        world
            .scenario()
            .element(oid)
            .and_then(|element| element.as_object())
            .map(|o| object_before(&o.units.items, w.seed))
    })
    .unwrap();
    let parent = scene.for_object();
    let nested = parent.for_object();
    let mut hash = FNV_BASIS;
    for id in [7u32, 8] {
        hash = fnv(hash, &id.to_le_bytes());
    }
    assert_eq!(before, EeScenarioCapObjectBefore { count: 2, hash, seed: 0 });
    crate::scenario::world_views::fixture_scene(None)
        .owner()
        .update(|sim_world| players(&mut w, nested.capture_scope, draw(true, None, 0), sim_world));
    crate::scenario::world_views::fixture_scene(None)
        .owner()
        .update(|sim_world| players(&mut w, parent.capture_scope, draw(true, None, 0), sim_world));
    owner.inspect(|world| {
        let lists = ScenarioLists::new(world.scenario(), Some(mid));
        assert!(area(parent.capture_scope, &lists, oid, AreaResult::Unit { id: 0, hit: false }).is_none());
    });
    write_world(|world| {
        if let Some(o) = world.scenario_mut().element_mut(oid).and_then(|element| element.as_object_mut()) {
            o.units.items = vec![9];
        }
    });
    crate::scenario::world_views::fixture_scene(None)
        .owner()
        .update(|sim_world| object_end(&mut w, oid, true, true, &before, sim_world));
    write_world(|world| world.scenario_mut().remove_manager(mid));
    crate::scenario::world_views::fixture_scene(None)
        .owner()
        .update(|sim_world| players(&mut w, scene.capture_scope, draw(true, None, 0), sim_world));
    let r = &w.committed;
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].tag, u32::from_le_bytes(*b"SMOB"));
    let v = words(&r[0]);
    assert_eq!(v[0], 2); // the object's index
    assert_eq!(v[1..3], [0, 4]); // l64, owner
    assert_eq!(v[23], 2); // is_attribute_percent clear, the dead flag
    assert_eq!(v[29], 1);
    assert_eq!(u64::from_le_bytes(r[0].data[120..128].try_into().unwrap()), fnv(FNV_BASIS, &9u32.to_le_bytes()));
    assert_eq!(r[1].tag, u32::from_le_bytes(*b"SMCP"));
    assert_eq!(words(&r[1])[3], 0xffff_ffff); // no list
}

#[test]
fn a_saved_list_hashes_its_elements_saves_and_stops_at_the_first_error() {
    let mut w = Table::default();

    let (mid, first) = write_world(|world| {
        let store = world.scenario_mut();
        let mid = store.new_manager();
        let [first, second] = std::array::from_fn(|_| store.new_element(ScenarioElementKind::Triggers));
        let m = store.manager_mut(mid).unwrap();
        m.lists.list_mut(ScenarioElementKind::Triggers).extend([first, second]);
        (mid, first)
    });
    w.files.fail_on = Some(first.to_raw());
    round_save(&mut w, mid, SaveVersion::default());
    write_world(|world| world.scenario_mut().remove_manager(mid));
    let r = &w.committed;
    assert_eq!(r[0].tag, u32::from_le_bytes(*b"SMSV"));
    let d = &r[0].data;
    assert_eq!(u32::from_le_bytes(d[8..12].try_into().unwrap()), 2);
    assert_eq!(i32::from_le_bytes(d[12..16].try_into().unwrap()), -7);
    let bytes = first.to_raw().to_le_bytes();
    assert_eq!(u64::from_le_bytes(d[16..24].try_into().unwrap()), fnv(FNV_BASIS, &bytes));
    // an empty list: no saves, the empty hash
    assert_eq!(u64::from_le_bytes(d[32..40].try_into().unwrap()), FNV_BASIS);
    // every file made was freed
    assert_eq!((w.files.made, w.files.freed), (7, 7));
}

/// Fixture HP, tile coordinates, command and position/height bits.
fn soldier_checksum() -> u32 {
    [90u32, 1, 1, 5000, 10f32.to_bits(), 20f32.to_bits(), 30f32.to_bits(), 1.5f32.to_bits()]
        .into_iter()
        .fold(0, u32::wrapping_add)
}

#[test]
fn record_checksum_follows_live_kind_and_missing_unit_fallbacks() {
    let sim_world = &mut crate::World::new();
    use crate::units::cu_life::tile_physics_checksum;
    let f = crate::world::view_tests::fixture(sim_world);
    write_world(|world| {
        let handle = f.soldier_addr;
        assert_eq!(tile_physics_checksum(world, None), 0);
        assert_eq!(tile_physics_checksum(world, Some(handle)), soldier_checksum());
        world.units_mut().get_mut(f.soldier_id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::Unit;
        assert_eq!(tile_physics_checksum(world, Some(handle)), 0);
    });
}

#[test]
fn an_effect_world_uses_the_admitted_input_count_and_walks_the_units() {
    let sim_world = &mut crate::World::new();
    let owner = crate::scenario::world_views::fixture_scene(None).owner();
    let mut w = Table::default();
    let eid = write_world(|world| {
        let store = world.scenario_mut();
        let eid = store.new_element(ScenarioElementKind::Effects);
        let e = store.element_mut(eid).unwrap().as_effect_mut().unwrap();
        e.fields = EeScenarioEffectFields { id: 6, ..Default::default() };
        eid
    });
    w.manager = Some(ScenarioManagerId::from_parts(0x200, 1));

    w.physics = Some(super::super::entry::ScenarioPhysics { ticks_per_second: 16, processed: 1234 });
    let f = crate::world::view_tests::fixture(sim_world);
    owner.update(|world| {
        world.units_mut().chain_first = Some(f.soldier_id);
        let unit = world.units_mut().get_mut(f.soldier_id).unwrap();
        unit.tile_node = Some(crate::world::unit::RtsUnitLink { next: Some(f.tree_addr), prev: None });
    });
    let mut header = crate::world::view_tests::FakeWorld::default();
    header.rts.game_speed = 2.0;
    w.header = Some(header.publish_installed());
    crate::scenario::world_views::fixture_scene(None)
        .owner()
        .update(|sim_world| effect_world(&mut w, eid, SaveVersion::default(), sim_world));
    let r = &w.committed;
    assert_eq!(r[0].tag, u32::from_le_bytes(*b"SMEW"));

    let sum =
        owner.inspect(|world| crate::units::sync_checksum::ChecksumParts::read(world, 0x153, 0).finish_in(world, 0));
    assert_eq!(words(&r[0])[4], sum.wrapping_add(1234));
    let v = words(&r[0]);
    // id, save result, hash (2 words), the sum, the count and the units' sum
    // The tree is not a complex unit and contributes zero.
    assert_eq!((v[0], v[5], v[6]), (6, 2, soldier_checksum()));
    owner.update(|world| world.units_mut().chain_first = None);
    write_world(|world| world.scenario_mut().remove_element(eid));
    // five objects missing, no players, then three media hashes, the counts, the triggers, the time of day
    assert_eq!(&v[8..13], &[0xffff_ffff; 5]);
    let speed_at = 13 + 1 + 6 + 2 + 1 + 1;
    assert_eq!(f32::from_bits(v[speed_at]), 2.0);
}

#[test]
fn every_120th_round_records_the_saves_too() {
    let mut world = crate::World::new();
    let mut files = Files::default();
    let mid = world.scenario_mut().new_manager();
    for _ in 0..118 {
        world.scenario_mut().next_capture_round();
    }
    world.scenario_mut().manager_mut(mid).unwrap().fields.time = 2.5;
    world.restore_gameplay_seed(71);
    let first = round_in(&mut world, &mut files, mid, None, SaveVersion::default());
    world.scenario_mut().manager_mut(mid).unwrap().fields.time = 3.5;
    world.restore_gameplay_seed(72);
    let mut second = round_in(&mut world, &mut files, mid, None, SaveVersion::default());
    world.scenario_mut().remove_manager(mid);
    second.trigger = Some(Record::payload(tag(b"SMTE")));
    let records: Vec<_> = first.into_records().chain(second.into_records()).collect();
    assert_eq!(words(&records[0]).last(), Some(&71));
    assert_eq!(words(&records[3]).last(), Some(&72));
    assert_eq!(words(&records[0])[0], 2.5f32.to_bits());
    assert_eq!(words(&records[3])[0], 3.5f32.to_bits());
    assert_eq!(words(&records[3])[2] & 1, 1);
    let tags: Vec<u32> = records.iter().map(|r| r.tag).collect();
    let (up, sv) = (u32::from_le_bytes(*b"SMUP"), u32::from_le_bytes(*b"SMSV"));
    assert_eq!(tags, vec![up, u32::from_le_bytes(*b"SMTE"), sv, up]);
}

// Scenario records are loaded by element ID from the store.
#[test]
fn the_manager_record_is_read_in_the_store_by_id() {
    let mut w = Table::default();
    let cid =
        write_world(|world| world.scenario_mut().new_element(crate::scenario::lists::ScenarioElementKind::Conditions));
    let mid = write_world(|world| world.scenario_mut().new_manager());
    write_world(|world| {
        if let Some(m) = world.scenario_mut().manager_mut(mid) {
            m.fields.time = 2.5;
        }
    });
    w.manager = Some(mid);
    crate::scenario::world_views::fixture_scene(None)
        .owner()
        .update(|sim_world| condition(&mut w, cid, false, 0, sim_world));
    write_world(|world| {
        world.scenario_mut().remove_manager(mid);
        world.scenario_mut().remove_element(cid);
    });
    let d = &w.committed[0].data;
    assert_eq!(f32::from_le_bytes(d[84..88].try_into().unwrap()), 2.5);
}

#[test]
fn the_condition_record_is_read_in_the_store_by_id() {
    let mut w = Table::default();
    let cid = write_world(|world| {
        let store = world.scenario_mut();
        let cid = store.new_element(ScenarioElementKind::Conditions);
        let c = store.element_mut(cid).unwrap().as_condition_mut().unwrap();
        c.fields = EeScenarioConditionFields { id: 41, kind: 2, ..Default::default() };
        cid
    });
    crate::scenario::world_views::fixture_scene(None)
        .owner()
        .update(|sim_world| condition(&mut w, cid, false, 0, sim_world));
    write_world(|world| world.scenario_mut().remove_element(cid));
    assert_eq!(&words(&w.committed[0])[..2], &[41, 2]);
}

#[test]
fn the_trigger_record_is_read_in_the_store_by_id() {
    let owner = crate::scenario::world_views::fixture_scene(None).owner();
    let tid = write_world(|world| {
        let store = world.scenario_mut();
        let tid = store.new_element(ScenarioElementKind::Triggers);
        let t = store.element_mut(tid).unwrap().as_trigger_mut().unwrap();
        t.fields = EeScenarioTriggerFields { id: 23, is_on: true, condition_start_time: 900, ..Default::default() };
        tid
    });
    let before = owner.inspect(|world| trigger_before_in(world.scenario(), tid));
    assert_eq!(before, EeScenarioCapTriggerBefore { is_on: true, has_fired: false, start: 900 });
    let capture = TriggerCapture { id: tid, before, time: 0., seed: 3 };
    let record = owner.inspect(|world| capture.record(world.scenario(), None, false, 5));
    write_world(|world| world.scenario_mut().remove_element(tid));
    assert_eq!(words(&record), [23, 1, 900, 0, 0, 0, 1, 1, 1, 900, 3, 5]);
    // a trigger gone from the store reads as the empty record
    assert_eq!(owner.inspect(|world| trigger_before_in(world.scenario(), tid)), EeScenarioCapTriggerBefore::default());
}

#[test]
fn the_object_record_is_read_in_the_store_by_id() {
    let mut w = Table::default();
    let oid = write_world(|world| {
        let store = world.scenario_mut();
        let oid = store.new_element(ScenarioElementKind::Objects);
        let o = store.element_mut(oid).unwrap().as_object_mut().unwrap();
        o.fields = EeScenarioObjectFields { l64: 12, owner: 3, ..Default::default() };
        oid
    });
    let before = object_before(&[], w.seed);
    crate::scenario::world_views::fixture_scene(None)
        .owner()
        .update(|sim_world| object_end(&mut w, oid, false, false, &before, sim_world));
    write_world(|world| world.scenario_mut().remove_element(oid));
    assert_eq!(words(&w.committed[0])[1..3], [12, 3]);
}

#[test]
fn the_effect_record_is_read_in_the_store_by_id() {
    let mut w = Table::default();
    let eid = write_world(|world| {
        let store = world.scenario_mut();
        let eid = store.new_element(ScenarioElementKind::Effects);
        let e = store.element_mut(eid).unwrap().as_effect_mut().unwrap();
        e.fields = EeScenarioEffectFields { id: 17, ..Default::default() };
        eid
    });
    w.manager = Some(ScenarioManagerId::from_parts(0x200, 1));
    crate::scenario::world_views::fixture_scene(None)
        .owner()
        .update(|sim_world| effect_world(&mut w, eid, SaveVersion::default(), sim_world));
    write_world(|world| world.scenario_mut().remove_element(eid));
    assert_eq!(words(&w.committed[0])[0], 17);
}

#[test]
fn capture_rounds_are_local_to_the_world() {
    let mut first = crate::World::new();
    let mut second = crate::World::new();
    assert_eq!(first.scenario_mut().next_capture_round(), 1);
    assert_eq!(first.scenario_mut().next_capture_round(), 2);
    assert_eq!(second.scenario_mut().next_capture_round(), 1);
}

#[test]
fn class_change_preserves_signed_player_and_optional_upgrade_words() {
    let sim_world = &mut crate::World::new();
    let mut w = Table { seed: 13, ..Default::default() };
    let change = AttributeChange { attribute: 27, percent: true, amount: -15, mode: 2 };
    unit_change(
        &mut w,
        ChangeTarget::Class { player: None, unit_type: None, upgrade: None },
        change,
        11,
        SaveVersion::default(),
        sim_world,
    );
    unit_change(
        &mut w,
        ChangeTarget::Class {
            player: PlayerId::new(4),
            unit_type: Some(ClassId::new(0x2e7)),
            upgrade: Some(&EeUnitsUnitClassUpgradeFields {
                attack: -0.5,
                max_hit_points: 42,
                camera_focus: 1.25,
                ..Default::default()
            }),
        },
        change,
        11,
        SaveVersion::default(),
        sim_world,
    );
    assert_eq!(words(&w.committed[0]), [1, 27, 1, u32::MAX, u32::MAX, (-15i32) as u32, 2, 0, 11, 13, u32::MAX, 0]);
    let data = words(&w.committed[1]);
    assert_eq!(&data[..12], &[1, 27, 1, 4, 0x2e7, (-15i32) as u32, 2, 0, 11, 13, 4, 1]);
    assert_eq!(data[19], (-0.5f32).to_bits());
    assert_eq!(data[25], 42);
    assert_eq!(data.last(), Some(&1.25f32.to_bits()));
}

#[test]
fn missing_and_stale_units_keep_their_distinct_id_sentinels() {
    let sim_world = &mut crate::World::new();
    let world = crate::World::new();
    assert_eq!(UnitIdentity::read(&world, None), UnitIdentity::MISSING);
    assert_eq!(
        UnitIdentity::read(&world, Some(UnitHandle::fixture(1))),
        UnitIdentity { handle: Some(UnitHandle::fixture(1)), saved: Some(SavedUnitId::new(0)) }
    );
    let mut w = Table { seed: 13, ..Default::default() };
    let change = AttributeChange { attribute: 1, percent: false, amount: 4, mode: 7 };
    // Removal and an unrecognized player both leave the requested ID in
    // the header, even when no unit can be read back from its bucket.
    for (index, raw) in [u32::MAX, 7, 0x8100_0007].into_iter().enumerate() {
        let saved = SavedUnitId::from_record(raw as i32);
        let target = ChangeTarget::Unit { saved, maximum: 5, random: true };
        unit_change(&mut w, target, change, 11, SaveVersion::default(), sim_world);
        assert_eq!(words(&w.committed[index]), [0, 1, 0, raw, 4, 5, 1, 7, 11, 13, 0]);
    }
}

#[test]
fn unit_change_keeps_signed_fields_and_writes_variables_without_a_length() {
    let sim_world = &mut crate::World::new();
    let f = crate::world::view_tests::fixture(sim_world);
    let unit = f.soldier_addr;
    let saved = Some(SavedUnitId::new(0x0100_0002));
    write_world(|world| {
        let bucket = &mut world.player_mut(p(1)).unwrap().buckets[2];
        bucket.first = Some(unit);
        bucket.count = 1;
        let u = world.units_mut().get_mut(f.soldier_id).unwrap();
        u.complex.times_updated = 0xfabcde01u32.wrapping_sub(soldier_checksum());
        u.unit.resource_amount = 300;
        u.unit.resource_type = ResourceType::STONE;
        u.complex.flight_time = 43;
        u.complex.garrison_count = 2;
        u.complex.ammunition = 17;
        u.physical_model.scale = 1.25;
        u.complex.reload_timer = 5;
        u.complex.rotting_away_time = 8;
        u.complex.is_built = true;
        u.complex.is_animation_paused = true;
        u.complex.unit_variables = vec![-8, 16];
        u.push_owned_goal_queue(Box::default());
        u.push_owned_goal_queue(Box::new(crate::units::goals::EeUnitsGoalQueue {
            goals: vec![None, f.goal],
            ..Default::default()
        }));
    });
    let mut w = Table { seed: 13, header: Some(f.world.publish_installed()), ..Default::default() };
    crate::scenario::world_views::fixture_scene(w.header).owner().update(|sim_world| {
        unit_change(
            &mut w,
            ChangeTarget::Unit { saved, maximum: 5, random: false },
            AttributeChange { attribute: 1, percent: true, amount: 4, mode: 7 },
            11,
            SaveVersion::default(),
            sim_world,
        )
    });
    assert_eq!(w.committed[0].tag, u32::from_le_bytes(*b"SMCU"));
    assert_eq!(
        words(&w.committed[0]),
        [
            0,
            1,
            1,
            0x0100_0002,
            4,
            5,
            0,
            7,
            11,
            13,
            1,
            0x01000002,
            0xfabcde01,
            90,
            300,
            4,
            0,
            1,
            43,
            2,
            17,
            1.25f32.to_bits(),
            5,
            (-2i32) as u32,
            8,
            3,
            (-8i32) as u32,
            16,
            5000,
            2,
            0,
            2
        ]
    );
}

#[test]
fn save_releases_lists_before_callbacks_and_resolves_the_next_slot_again() {
    let (mid, first, second, next) = write_world(|world| {
        let store = world.scenario_mut();
        let mid = store.new_manager();
        let [first, second, next] = std::array::from_fn(|_| store.new_element(ScenarioElementKind::Triggers));
        let m = store.manager_mut(mid).unwrap();
        m.lists.list_mut(ScenarioElementKind::Triggers).extend([first, second]);
        (mid, first, second, next)
    });
    let mut w = Table::default();
    w.files.replace_next = Some((mid, next));
    round_save(&mut w, mid, SaveVersion::default());
    let d = &w.committed[0].data;
    assert_eq!(u32::from_le_bytes(d[8..12].try_into().unwrap()), 2);
    let bytes = [first.to_raw().to_le_bytes(), next.to_raw().to_le_bytes()].concat();
    assert_eq!(u64::from_le_bytes(d[16..24].try_into().unwrap()), fnv(FNV_BASIS, &bytes));
    write_world(|world| world.scenario_mut().remove_manager(mid));
    write_world(|world| world.scenario_mut().remove_element(second));
}

#[test]
fn borrowed_effect_tail_uses_section_order_and_only_the_selected_managers_triggers() {
    let mut world = crate::World::new();
    let store = world.scenario_mut();
    let id = store.new_manager();
    let trigger = store.new_element(ScenarioElementKind::Triggers);
    let fields = &mut store.element_mut(trigger).unwrap().as_trigger_mut().unwrap().fields;
    fields.is_on = true;
    fields.has_fired = false;
    fields.condition_start_time = 7;
    let manager = store.manager_mut(id).unwrap();
    manager.lists.list_mut(ScenarioElementKind::Triggers).push(trigger);
    for (index, text) in [(0, "hints"), (2, "history"), (3, "instructions")] {
        manager.media_strings.section(index).assign_bytes(text.as_bytes());
    }
    let mut record = Record::payload(tag(b"SMEW"));
    effect_manager(&mut record, &ScenarioLists::new(store, Some(id)));
    for (bytes, text) in record.data[..24].as_chunks::<8>().0.iter().zip(["hints", "instructions", "history"]) {
        assert_eq!(u64::from_le_bytes(*bytes), fnv_text(text));
    }
    assert_eq!(&words(&record)[6..], &[0, 0, 1, 29]);
    store.remove_manager(id);
    let mut gone = Record::payload(tag(b"SMEW"));
    effect_manager(&mut gone, &ScenarioLists::new(store, Some(id)));
    assert_eq!(&words(&gone)[6..], &[0, 0, 0]);
}

#[test]
fn effect_roster_preserves_empty_slots_and_pending_then_running_group_counts() {
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.group_lists = Some(crate::units::group_obj::EeUnitsPlayerGroups {
        pending: [1, 2].map(|index| crate::ids::GroupId::from_parts(index, 1)).to_vec(),
        running: [3].map(|index| crate::ids::GroupId::from_parts(index, 1)).to_vec(),
        finished: [4, 5, 6].map(|index| crate::ids::GroupId::from_parts(index, 1)).to_vec(),
    });
    let handle = world.register_unplaced_player(player);
    let mut record = Record::payload(tag(b"SMEW"));
    effect_players(&mut record, &world, &[None, Some(handle)]);
    let values = words(&record);
    assert_eq!(&values[..3], &[2, 0, 1]);
    // Player result and flags, then one enemy word per slot precede the counts.
    assert_eq!(&values[7..9], &[2, 1]);
}

#[test]
fn manager_archive_writes_pending_as_effects_before_the_manager() {
    let mut w = Table::default();
    let mid = write_world(|world| world.scenario_mut().new_manager());
    let effect = write_world(|world| world.scenario_mut().new_element(ScenarioElementKind::Effects));
    let pending = write_world(|world| world.scenario_mut().new_element(ScenarioElementKind::Effects));
    write_world(|world| {
        if let Some(m) = world.scenario_mut().manager_mut(mid) {
            m.lists.list_mut(ScenarioElementKind::Effects).push(effect);
            m.lists.list_mut(ScenarioElementKind::Pending).push(pending);
        }
    });
    round_save(&mut w, mid, SaveVersion::default());
    assert!(matches!(w.files.saved.as_slice(), [
        CaptureSave::Element(ScenarioElementKind::Effects, first),
        CaptureSave::Element(ScenarioElementKind::Effects, second),
        CaptureSave::Manager(manager)
    ] if (*first, *second, *manager) == (effect, pending, mid)));
    let data = &w.committed[0].data;
    let pending_hash = fnv(FNV_BASIS, &pending.to_raw().to_le_bytes());
    assert_eq!(&data[96..104], &pending_hash.to_le_bytes());
    write_world(|world| world.scenario_mut().remove_manager(mid));
}

#[test]
fn area_capture_keeps_the_query_fields_and_hash_order() {
    let mut world = crate::World::new();
    let store = world.scenario_mut();
    let manager = store.new_manager();
    let id = store.new_element(ScenarioElementKind::Areas);
    store.manager_mut(manager).unwrap().lists.list_mut(ScenarioElementKind::Areas).push(id);
    let lists = ScenarioLists::new(store, Some(manager));
    let queries = [
        (AreaResult::Unit { id: -1, hit: false }, [u32::MAX, 0, 0, 0, 0, 0]),
        (AreaResult::Tile { x: -1, y: 2, hit: true }, [u32::MAX, 2, 1, 0, 0, 0]),
        (AreaResult::Center(4, 3), [0, 0, 4, 3, 0, 0]),
        (AreaResult::Tiles { time: 9, count: 4, hash: 0x0102030405060708 }, [9, 0, 4, 0, 0x05060708, 0x01020304]),
    ];
    for (kind, (query, expected)) in queries.into_iter().enumerate() {
        let record = area(CaptureScope::Scenario, &lists, id, query).unwrap();
        assert_eq!(record.tag, tag(b"SMAR"));
        let payload = words(&record);
        assert_eq!(&payload[..2], &[kind as u32, 0]);
        assert_eq!(&payload[10..], &expected);
    }
}

#[test]
fn detached_load_record_preserves_failure_and_matches_round_archive_bytes() {
    let owner = crate::scenario::world_views::fixture_scene(None).owner();
    let mid = write_world(|world| world.scenario_mut().new_manager());
    let trigger = write_world(|world| world.scenario_mut().new_element(ScenarioElementKind::Triggers));
    write_world(|world| {
        if let Some(m) = world.scenario_mut().manager_mut(mid) {
            m.lists.list_mut(ScenarioElementKind::Triggers).push(trigger);
        }
    });
    let mut w = Table::default();
    let record = owner.update(|world| loaded_in(world, &mut w.files, mid, -7, SaveVersion::default()));
    round_save(&mut w, mid, SaveVersion::default());
    write_world(|world| world.scenario_mut().remove_manager(mid));
    assert_eq!(record.tag, tag(b"SMSV"));
    assert_eq!(&words(&record)[..2], &[0, (-7i32) as u32]);
    assert_eq!(&words(&w.committed[0])[..2], &[1, 0]);
    assert_eq!(&record.data[8..], &w.committed[0].data[8..]);
}

#[test]
fn player_attribute_uses_the_retained_slot_and_saves_groups_before_pending() {
    let (handle, manager, pending) = write_world(|world| {
        let mut player = Box::new(crate::world::Player::new());
        player.saved.resource_caps[0] = 72;
        let handle = world.register_unplaced_player(player);
        let store = world.scenario_mut();
        let manager = store.new_manager();
        let pending = store.new_element(ScenarioElementKind::Effects);
        store.manager_mut(manager).unwrap().lists.list_mut(ScenarioElementKind::Pending).push(pending);
        (handle, manager, pending)
    });
    let mut header = Box::<crate::world::view_tests::FakeWorld>::default();
    header.rts.players[2] = Some(handle);
    let request = SetAttribute { attribute: u32::MAX, mode: i32::MIN, amount: -17 };
    let mut table =
        Table { manager: Some(manager), seed: 91, header: Some(header.publish_installed()), ..Default::default() };
    crate::scenario::world_views::fixture_scene(None)
        .owner()
        .update(|sim_world| player_attribute(&mut table, p(2), request, 9, SaveVersion::default(), sim_world));
    crate::scenario::world_views::fixture_scene(None)
        .owner()
        .update(|sim_world| player_attribute(&mut table, p(1), request, 9, SaveVersion::default(), sim_world));
    assert_eq!(&words(&table.committed[0])[..8], &[2, u32::MAX, 0x8000_0000, (-17i32) as u32, 9, 91, 1, 72]);
    assert_eq!(&words(&table.committed[1])[..7], &[1, u32::MAX, 0x8000_0000, (-17i32) as u32, 9, 91, 0]);
    assert!(matches!(table.files.saved.as_slice(),
        [CaptureSave::Groups(p), CaptureSave::Element(ScenarioElementKind::Effects, a),
        CaptureSave::Element(ScenarioElementKind::Effects, b)] if (*p, *a, *b) == (handle, pending, pending)
    ));
    drop(table);
    write_world(|world| {
        world.take_player_by_addr(handle);
        world.scenario_mut().remove_manager(manager);
        world.scenario_mut().remove_element(pending);
    });
}

#[test]
fn capture_releases_effect_reads_before_pending_saves_and_commits_in_order() {
    let (manager, pending) = write_world(|world| {
        let store = world.scenario_mut();
        let manager = store.new_manager();
        let pending = store.new_element(ScenarioElementKind::Effects);
        store.manager_mut(manager).unwrap().lists.list_mut(ScenarioElementKind::Pending).push(pending);
        store.element_mut(pending).unwrap().as_effect_mut().unwrap().fields.id = 17;
        (manager, pending)
    });
    let mut table = Table { manager: Some(manager), seed: 91, ..Default::default() };
    tokens(&mut table, b"raw", b"text", 7, &crate::World::new());
    crate::scenario::world_views::fixture_scene(None)
        .owner()
        .update(|sim_world| effect(&mut table, pending, false, 8, SaveVersion::default(), sim_world));
    crate::scenario::world_views::fixture_scene(None).owner().update(|sim_world| {
        player_attribute(
            &mut table,
            p(3),
            SetAttribute { attribute: 1, mode: 2, amount: 3 },
            9,
            SaveVersion::default(),
            sim_world,
        )
    });
    let tags: Vec<_> = table.committed.iter().map(|r| r.tag).collect();
    assert_eq!(tags, [tag(b"SMTK"), tag(b"SMEX"), tag(b"SMEW"), tag(b"SMPA")]);
    assert_eq!(&words(&table.committed[0])[4..], &[7, 91]);
    assert_eq!(words(&table.committed[1])[0], 17);
    assert_eq!(words(&table.committed[2])[0], 17);
    assert_eq!(&words(&table.committed[3])[..8], &[3, 1, 2, 3, 9, 91, 0, 1]);
    assert!(matches!(table.files.saved.as_slice(), [
        CaptureSave::Element(ScenarioElementKind::Effects, first),
        CaptureSave::Element(ScenarioElementKind::Effects, second)
    ] if *first==pending && *second==pending));
    assert_eq!((table.files.made, table.files.freed), (2, 2));
    write_world(|world| world.scenario_mut().remove_manager(manager));
}
