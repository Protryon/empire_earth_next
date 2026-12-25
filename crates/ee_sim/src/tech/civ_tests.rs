//! The civilization manager's tables, its simulation and the civilization files (civ.rs, civ_apply.rs,
//! civ_file.rs) over the default rules (civbuilder.yaml's and civpowers.yaml's vanilla values) and test hosts.

use crate::ids::{CivPower, CivUpgrade, ClassId, PlayerId, TechnologyId};
use crate::tech::civ::*;
use crate::tech::civ_apply::*;
use crate::tech::civ_file::*;
use crate::unit_ids::EEUnitCategory;
use ee_base::fs::Error;
use ee_base::string_ids::{IDS_CIV_BONUS_BASE, IDS_CIV_POWER_BASE};
use ee_data::rules::Rules;
use std::os::raw::c_char;

const FIRST: PlayerId = PlayerId::new(1).unwrap();

fn with_tables<R>(f: impl FnOnce(&CivTables) -> R) -> R {
    f(&catalog())
}

fn with_tables_mut<R>(f: impl FnOnce(&mut CivTables) -> R) -> R {
    super::store::with_mut(|store| f(store.civ_mut()))
}

fn load_database(source: CivDatabase, bytes: &[u8]) -> ee_base::fs::Result<()> {
    super::store::with_mut(|store| source.install(store, bytes))
}

#[test]
fn database_install_targets_only_the_supplied_store() {
    let mut destination = super::store::TechStore::default();
    let before = destination.civ.clone();
    let mut made = EeTechCivEntry { name_id: 37, era_name_id: 99, ..Default::default() };
    made.file_name[0] = b'a' as _;
    // (a row without a file is one that a mod took out)
    let taken_out = EeTechCivEntry { name_id: 38, era_name_id: 98, index: 1, ..Default::default() };
    assert_eq!(CivDatabase::Premade.install(&mut destination, &bytes_of(&[made, taken_out])), Ok(()));
    assert!(before.civilizations.is_empty());
    assert_eq!((destination.civ.eras.as_slice(), destination.civ.civilizations.len()), (&[99][..], 1));
    assert_eq!(destination.civ.civilizations[0].name_id, 37);
}

/// Each worker already has a private test world. Save and restore its tables
/// so nested fixtures are independent and no world borrow spans a test.
pub(crate) struct CivFixture {
    saved: std::sync::Arc<CivTables>,
    saved_sets: crate::app::unit_sets::UnitSetTable,
    // The tables must go back to the same thread's world on drop.
    _thread: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl CivFixture {
    pub(crate) fn empty() -> Self {
        crate::world::game_hooks::with_world_mut(|world| Self {
            saved: std::mem::take(&mut world.tech_mut().civ),
            saved_sets: std::mem::take(&mut world.unit_classes_mut().unit_sets),
            _thread: std::marker::PhantomData,
        })
    }
}

impl Drop for CivFixture {
    fn drop(&mut self) {
        crate::world::game_hooks::with_world_mut(|world| {
            std::mem::swap(&mut world.tech_mut().civ, &mut self.saved);
            std::mem::swap(&mut world.unit_classes_mut().unit_sets, &mut self.saved_sets);
        });
    }
}

#[test]
fn builder_catalog_outlives_a_reload_and_keeps_its_original_prices() {
    let _fixture = CivFixture::empty();
    with_tables_mut(|tables| {
        tables.eras.push(5);
        tables.levels.push(vec![EeTechCivLevel { bonus: 0.5, value: 1. }]);
    });
    let old = catalog();
    assert!(std::sync::Arc::ptr_eq(&old, &catalog()));
    with_tables_mut(|tables| {
        tables.eras.clear();
        tables.levels[0][0].bonus = 0.75;
    });
    let new = catalog();
    assert!(!std::sync::Arc::ptr_eq(&old, &new));
    assert_eq!(old.eras, [5]);
    assert_eq!(old.levels[0][0].bonus, 0.5);
    assert!(new.eras.is_empty());
    assert_eq!(new.levels[0][0].bonus, 0.75);
}

#[test]
fn nested_fixtures_restore_the_outer_civilization_tables() {
    let _outer = CivFixture::empty();
    with_tables_mut(|tables| tables.eras.push(7));
    {
        let _inner = CivFixture::empty();
        assert_eq!(civ_era_count(), 0);
        with_tables_mut(|tables| tables.eras.push(9));
    }
    with_tables(|tables| assert_eq!(tables.eras, [7]));
}

fn category(index: i32, set: i32, cost: i32, levels: &[(f32, f32)]) -> EeTechCivCategory {
    let mut c = EeTechCivCategory {
        database_id: index + 100,
        index,
        unit_set: set,
        cost,
        name_id: 9000 + index,
        ..Default::default()
    };
    for (k, (v, b)) in levels.iter().enumerate() {
        c.levels[k] = EeTechCivLevel { value: *v, bonus: *b };
    }
    c
}

fn bytes_of<T: CivRecord>(records: &[T]) -> Vec<u8> {
    let mut out = (records.len() as u32).to_le_bytes().to_vec();
    for r in records {
        r.write_le_bytes(&mut out);
    }
    out
}

fn name(text: &str) -> [c_char; 100] {
    let mut out = [0 as c_char; 100];
    for (i, b) in text.bytes().enumerate() {
        out[i] = b as c_char;
    }
    out
}

fn power(id: i32, bonus: f32) -> EeTechCivPower {
    EeTechCivPower { id, bonus, technology: 7000 + id, mining_limit: 4, amount: 12.5, ..Default::default() }
}

/// 23 powers (ids 0x26..0x3c) and three categories (the second with index 0: skipped)
fn load_standard() {
    use crate::app::unit_sets::{replace_records, DbUnitSet};
    let mut rows = vec![DbUnitSet::default(); 6];
    rows[5].id = 5;
    rows[5].unit_types[..2].copy_from_slice(&[3, 2]);
    replace_records(&rows);
    let powers: Vec<EeTechCivPower> = (0..23).map(|i| power(0x26 + i, 0.25 + i as f32)).collect();
    assert_eq!(load_database(CivDatabase::Powers, &bytes_of(&powers)), Ok(()));
    let cats = [category(1, 5, 3, &[(0.1, 2.0), (0.2, 3.0)]), category(0, 6, 4, &[]), category(2, 7, 5, &[(0.5, 6.0)])];
    assert_eq!(load_database(CivDatabase::categories(77, &Rules::default(), &[]), &bytes_of(&cats)), Ok(()));
}

#[test]
fn records_keep_the_cpp_sizes() {
    assert_eq!(std::mem::size_of::<EeTechCivCategory>(), 600);
    assert_eq!(std::mem::size_of::<EeTechCivEntry>(), 120);
    assert_eq!(std::mem::size_of::<EeTechCivPower>(), 152);
    assert_eq!(std::mem::offset_of!(EeTechCivCategory, levels), 0x78);
    assert_eq!(std::mem::offset_of!(EeTechCivEntry, checksum), 0x6c);
    assert_eq!(std::mem::offset_of!(EeTechCivPower, amount), 0x84);
    assert_eq!(std::mem::offset_of!(EeTechCivPower, unit_type), 0x94);
}

#[test]
fn reader_reads_nothing_past_the_end() {
    let mut r = Reader::new(&[1, 0, 0, 0, 9]);
    assert_eq!(r.u32(), Ok(1));
    let mut e = EeTechCivEntry { index: 4, ..Default::default() };
    assert_eq!(r.record(&mut e), Err(Error::EndOfFile));
    assert_eq!(e, EeTechCivEntry::default());
    assert_eq!(r.u32(), Err(Error::EndOfFile));
    let mut one = [7u8];
    assert_eq!(r.bytes(&mut one), Ok(()));
    assert_eq!(one, [9]);
}

#[test]
fn load_skips_unindexed_categories_and_appends_the_powers() {
    let _fixture = CivFixture::empty();
    load_standard();
    with_tables(|t| {
        assert_eq!(t.category_count(), 3);
        assert_eq!(t.powers_category, 2);
        let p = t.category(2).unwrap();
        // the last indexed category's ids plus one; the rules' name, set and level value; the C++'s cost
        assert_eq!((p.database_id, p.index, p.name_id, p.unit_set, p.cost), (103, 3, 32850, 102, 77));
        // flaming arrows at level 38: its power's bonus, the rules' level value
        assert_eq!(t.category_level(2, 38), Some(EeTechCivLevel { value: 0.01, bonus: 0.25 }));
        assert_eq!(t.category_level(2, 60), Some(EeTechCivLevel { value: 0.01, bonus: 22.25 }));
        assert_eq!(t.category_level(2, 1), Some(EeTechCivLevel::default()));
        assert_eq!(t.level_count(0), 60);
        assert_eq!(t.lookup_level(CivUpgrade::new(0, 2)), Some(EeTechCivLevel { value: 0.2, bonus: 3.0 }));
        assert_eq!(t.lookup_level(CivUpgrade::new(0, 61)), Some(EeTechCivLevel::default()));
        assert_eq!(t.lookup_level(CivUpgrade::new(3, 1)), None);
        assert_eq!(t.extra_cost(CivUpgrade::new(1, 1)), 5);
        assert_eq!(t.extra_cost(CivUpgrade::new(9, 1)), 0);
        assert_eq!(t.upgrades().len(), 180);
        assert_eq!(t.upgrades()[61], CivUpgrade::new(1, 2));
        assert_eq!(t.power_upgrade(0x26), CivUpgrade::new(2, 0x26));
        // the default rules have no category texts: no ids, no keys
        assert!(t.ids.iter().all(|id| id.is_empty()));
        assert_eq!(t.upgrade_key(&Rules::default(), CivUpgrade::new(0, 1)), None);
    });
}

#[test]
fn loaded_levels_preserve_unknown_outputs_and_incremental_prices() {
    use super::civilization::{civ_can_afford, civ_can_afford_all};
    let _fixture = CivFixture::empty();
    load_standard();
    let (mut value, mut bonus) = (-1.0, -2.0);
    assert!(!civ_category_level(99, 1, &mut value, &mut bonus));
    assert_eq!((value, bonus), (-1.0, -2.0));
    assert!(civ_category_level(0, 2, &mut value, &mut bonus));
    assert_eq!(upgrade_info(0, 2).unwrap().name_id, 9001);
    assert_eq!((value, bonus), (0.2, 3.0));
    let items = [CivUpgrade::new(0, 1), CivUpgrade::new(0, 2)];
    let mut quoted = 0;
    let tables = catalog();
    assert!(!civ_can_afford(&tables, items[1], &items[..1], 302, true, Some(&mut quoted)));
    assert_eq!(quoted, 303);
    assert!(!civ_can_afford_all(&tables, &[], &items, 302, true));
    assert!(civ_can_afford_all(&tables, &[], &items, 303, true));
    assert!(civ_can_afford_all(&tables, &[], &items, 0, false));
}

#[test]
fn load_of_a_short_count_is_its_error() {
    let _fixture = CivFixture::empty();
    assert_eq!(load_database(CivDatabase::categories(0, &Rules::default(), &[]), &[1, 0]), Err(Error::EndOfFile));
    assert_eq!(with_tables(CivTables::category_count), 0);
    assert_eq!(load_database(CivDatabase::Powers, &[]), Err(Error::EndOfFile));
}

#[test]
fn keys_use_the_category_ids() {
    let _fixture = CivFixture::empty();
    load_standard();
    with_tables_mut(|t| {
        t.ids[0] = b"vanilla".to_vec();
        t.ids[2] = b"special_powers".to_vec();
        let r = &Rules::default();
        assert_eq!(t.upgrade_key(r, CivUpgrade::new(0, 5)), Some(b"vanilla.range".to_vec()));
        assert_eq!(t.upgrade_key(r, CivUpgrade::new(2, 0x31)), Some(b"special_powers.camouflage".to_vec()));
        assert_eq!(t.upgrade_key(r, CivUpgrade::new(1, 1)), None);
        assert_eq!(t.upgrade_key(r, CivUpgrade::new(0, 22)), None); // no attribute at level 22
        assert_eq!(t.find_upgrade_key(r, b"vanilla.range"), Some(CivUpgrade::new(0, 5)));
        assert_eq!(t.find_upgrade_key(r, b"special_powers.sas"), Some(CivUpgrade::new(2, 51)));
        assert_eq!(t.find_upgrade_key(r, b"vanilla"), None);
        assert_eq!(t.find_upgrade_key(r, b"vanilla.nothing"), None);
        assert_eq!(t.find_upgrade_key(r, b"nothing.range"), None);
    });
}

#[test]
fn premade_civilizations_sort_by_index_and_match_their_checksums() {
    let _fixture = CivFixture::empty();
    let civs = [
        EeTechCivEntry {
            index: 3,
            file_name: name("Rome"),
            checksum: 0,
            name_id: 11,
            era_name_id: 501,
            ..Default::default()
        },
        EeTechCivEntry {
            index: 1,
            file_name: name("Greece"),
            checksum: 0,
            name_id: 12,
            era_name_id: 500,
            ..Default::default()
        },
        EeTechCivEntry {
            index: 2,
            file_name: name("Egypt"),
            checksum: 0,
            name_id: 13,
            era_name_id: 501,
            ..Default::default()
        },
    ];
    assert_eq!(load_database(CivDatabase::Premade, &bytes_of(&civs)), Ok(()));
    let snapshot = premade_civilizations();
    with_tables_mut(|t| {
        assert_eq!(t.civilizations.iter().map(|c| c.index).collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(t.eras, vec![500, 501]);
        assert_eq!(t.civilizations_of_type(501).iter().map(|c| c.name_id).collect::<Vec<_>>(), vec![13, 11]);
        // checksum: the count, the characters, the legacy ids
        let upgrades = [CivUpgrade::new(1, 3), CivUpgrade::new(0, 38)];
        let characters: Vec<c_char> = "Ab".bytes().map(|b| b as c_char).collect();
        let sum = 2 + 65 + 98 + ((1 << 6) | 3) + 38;
        t.civilizations[2].checksum = sum;
        assert_eq!(t.matches_premade(b"Rome", &characters, &upgrades), (true, 11));
        assert_eq!(t.matches_premade(b"Rome", &characters, &upgrades[..1]), (false, 11));
        assert_eq!(t.matches_premade(b"Nowhere", &characters, &upgrades), (false, 0));
    });
    assert_eq!(load_database(CivDatabase::Premade, &bytes_of::<EeTechCivEntry>(&[])), Ok(()));
    with_tables(|t| assert!(t.civilizations.is_empty() && t.eras.is_empty()));
    assert_eq!(snapshot, [civs[1], civs[2], civs[0]]);
}

#[test]
fn character_bytes_read_each_characters_first_byte() {
    let text = "a\u{e9}b\0";
    let got = character_bytes(text.as_bytes(), 3);
    assert_eq!(got, vec![b'a' as c_char, 0xc3u8 as c_char, b'b' as c_char]);
    // past the end: the terminator
    assert_eq!(character_bytes(text.as_bytes(), 4)[3], 0);
}

#[test]
fn a_levels_name_and_power() {
    let r = &Rules::default();
    assert_eq!(level_name_id(r, 1), 29717);
    assert_eq!(level_name_id(r, 22), 22 + IDS_CIV_BONUS_BASE as i32);
    assert_eq!(level_name_id(r, 0x50), 0x50 + IDS_CIV_POWER_BASE as i32);
    assert!(!is_power_level(r, 21) && !is_power_level(r, 22) && is_power_level(r, 0x26) && is_power_level(r, 0x3d));
    assert_eq!(power_level(r, CivPower::new(0x31)), 49);
    assert_eq!(power_level(r, CivPower::new(0x70)), 0x70);
    assert!(has_power(r, &[CivUpgrade::new(4, 1), CivUpgrade::new(2, 49)], CivPower::new(0x31)));
    assert!(!has_power(r, &[CivUpgrade::new(2, 49)], CivPower::new(0x30)));
    assert!(!has_power(r, &[], CivPower::new(0x31)));
}

#[test]
fn powers_by_id() {
    let sim_world = &mut crate::World::new();
    let _fixture = CivFixture::empty();
    load_standard();
    with_tables(|t| {
        assert_eq!(t.power(CivPower::new(0x27)).map(|p| p.technology), Some(7039));
        assert_eq!(t.power(CivPower::new(0x25)), None);
        assert_eq!(t.power(CivPower::new(0x3d)), None);
    });
    with_tables_mut(|t| t.powers[1].id = 0);
    assert_eq!(with_tables(|t| t.power(CivPower::new(0x27)).copied()), None);
    assert_eq!(with_tables(|t| t.powers[1].id), 0);
    let mut w = World::new();
    apply_power(&mut w, FIRST, CivPower::new(0x27), sim_world);
    assert!(w.log.is_empty());
}

// ------------------------------------------------------------------------------------------------ the simulation

#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    HitPoints(i64, f32),
    Sight(i64, bool),
    ReadBonus,
    SetBonus(i32),
    Population,
    AreaEffects,
    Research(i64),
    Check(i64),
    Node(i64),
    Pulse(i64, f32),
    Mining(i32),
    Camouflage,
    Allow(i64, bool),
}

/// A test world: one player, unit types 1..=4 with stats; the set 5 holds types 2 and 3.
struct World {
    stats: Vec<EeTechCivStats>,
    log: Vec<Event>,
    conversion: f32,
    high_ground: f32,
    share_bonus: i32,
    population: i32,
    researched: bool,
}

impl World {
    fn new() -> World {
        let s = EeTechCivStats {
            up_attack: 10.0,
            up_reload_time: 1000,
            up_armor: [1.0, 2.0, 3.0, 4.0, 5.0, 0.0],
            up_range: 0.5,
            up_line_of_sight: 8.0,
            up_max_velocity: 2.0,
            up_flight_time: 3,
            up_area_effect: 2.0,
            up_gather_times: [100, 200, 300, 400, 500, 600, 700],
            up_build_time_scale: 1.0,
            up_repair_rate: 7,
            up_area_effect_scale: 4.0,
            up_cost_scale: 1.0,
            class_attack: 10,
            class_reload_time: 1000,
            class_armor: [1, 2, 3, 4, 5, 0],
            class_range: 0.5,
            class_line_of_sight: 8.0,
            class_max_velocity: 2.0,
            class_flight_time: 3,
            class_area_effect: 2.0,
            class_gather_times: [100, 200, 300, 400, 500, 600, 700],
            class_repair_rate: 7,
            class_area_effect_scale: 4.0,
            class_category: EEUnitCategory::kUnitCategoryLand,
        };
        World {
            stats: vec![s; 5],
            log: Vec::new(),
            conversion: 1.0,
            high_ground: 0.25,
            share_bonus: 10,
            population: 75,
            researched: true,
        }
    }
}

impl World {
    fn write_stat(&mut self, player: PlayerId, unit: ClassId, stat: UpgradeChange) {
        assert_eq!(player, FIRST);
        let s = &mut self.stats[unit.index()];
        match stat {
            UpgradeChange::Attack(v) => s.up_attack = v,
            UpgradeChange::ReloadTime(v) => s.up_reload_time = v,
            UpgradeChange::Armor(v) => s.up_armor = v,
            UpgradeChange::Range(v) => s.up_range = v,
            UpgradeChange::LineOfSight(v) => s.up_line_of_sight = v,
            UpgradeChange::Speed(v) => s.up_max_velocity = v,
            UpgradeChange::FlightTime(v) => s.up_flight_time = v,
            UpgradeChange::AreaEffect(v) => s.up_area_effect = v,
            UpgradeChange::GatherTimes(v) => s.up_gather_times = v,
            UpgradeChange::BuildTime(v) => s.up_build_time_scale = v,
            UpgradeChange::RepairRate(v) => s.up_repair_rate = v,
            UpgradeChange::AreaEffectScale(v) => s.up_area_effect_scale = v,
            UpgradeChange::Cost(v) => s.up_cost_scale = v,
        }
    }
}

impl CivHost for World {
    fn apply_stats(&mut self, player: PlayerId, batch: StatBatch<'_>, sim_world: &mut crate::World) {
        for &unit in batch.units {
            let Some(value) = self.checked_value(player, unit, batch.value, sim_world) else { continue };
            for apply in batch.changes {
                let stats = self.stats[unit.index()];
                match stat_step(apply, stats, value) {
                    StatStep::Skip => {}
                    StatStep::Write(stat) => {
                        self.write_stat(player, unit, stat);
                        if matches!(stat, UpgradeChange::AreaEffectScale(_)) {
                            assert_eq!(player, FIRST);
                            self.log.push(Event::AreaEffects);
                        }
                    }
                    StatStep::HitPoints => self.log.push(Event::HitPoints(unit.raw().into(), value)),
                    StatStep::Population(change) => {
                        self.log.push(Event::Population);
                        if change.uses_limit() {
                            self.log.push(Event::Population);
                        }
                        self.log.push(Event::ReadBonus);
                        self.share_bonus = change.bonus(self.share_bonus, self.population);
                        self.log.push(Event::SetBonus(self.share_bonus));
                        self.log.push(Event::Population);
                    }
                    StatStep::HighGround => self.high_ground = high_ground(self.high_ground, apply.mode, value),
                    StatStep::Conversion => self.conversion = conversion(self.conversion, apply.mode, value),
                }
            }
        }
    }
    fn checked_value(
        &mut self,
        player: PlayerId,
        unit: ClassId,
        value: LevelValue,
        _sim_world: &crate::World,
    ) -> Option<f32> {
        assert_eq!(player, FIRST);
        (1..5).contains(&unit.raw()).then(|| value.resolve(|| 0.5))
    }
    fn sight(&mut self, player: PlayerId, unit: ClassId, enabled: bool, _sim_world: &mut crate::World) {
        assert_eq!(player, FIRST);
        self.log.push(Event::Sight(unit.raw().into(), enabled))
    }
    fn change_player(&mut self, player: PlayerId, change: PlayerChange, _sim_world: &mut crate::World) {
        assert_eq!(player, FIRST);
        match change {
            PlayerChange::MiningLimit(value) => self.log.push(Event::Mining(value)),
            PlayerChange::Technology { technology, allow } => {
                self.log.push(Event::Allow(i64::from(technology.raw()), allow))
            }
        }
    }
    fn research(&mut self, player: PlayerId, tech: TechnologyId, _sim_world: &mut crate::World) {
        assert_eq!(player, FIRST);
        self.log.push(Event::Research(tech.raw().into()))
    }
    fn research_if(
        &mut self,
        player: PlayerId,
        prerequisite: TechnologyId,
        tech: TechnologyId,
        _sim_world: &mut crate::World,
    ) {
        assert_eq!(player, FIRST);
        self.log.push(Event::Check(i64::from(prerequisite.raw())));
        if self.researched {
            self.log.push(Event::Node(i64::from(tech.raw())));
        }
    }
    fn pulse_sight(&mut self, player: PlayerId, unit: ClassId, radius: f32, _sim_world: &mut crate::World) {
        assert_eq!(player, FIRST);
        self.log.push(Event::Pulse(unit.raw().into(), radius))
    }
    fn camouflage(&mut self, player: PlayerId, _sim_world: &mut crate::World) {
        assert_eq!(player, FIRST);
        self.log.push(Event::Camouflage)
    }
}
fn apply_upgrade_level(
    h: &mut World,
    index: u32,
    unit_type: ClassId,
    value: f32,
    player: PlayerId,
    sim_world: &mut crate::World,
) {
    let rules = Rules::default();
    let changes = find_attribute(&rules, index as i32).map(|a| a.applies.clone()).unwrap_or_default();
    let effect = with_tables(|tables| LevelEffect::resolve(tables, &rules, changes));
    apply_level(h, &effect, unit_type, value, player, sim_world);
}

fn apply_power(h: &mut World, player: PlayerId, id: CivPower, sim_world: &mut crate::World) {
    let effect = with_tables(|tables| LevelEffect::power(tables, &Rules::default(), id));
    apply_level(h, &effect, ClassId::new(0), 0., player, sim_world);
}

#[test]
fn each_eligible_class_researches_the_power_and_an_empty_row_suppresses_it() {
    let sim_world = &mut crate::World::new();
    let _fixture = CivFixture::empty();
    load_standard();
    let mut h = World::new();
    let level = CivUpgrade::new(0, 38);
    assert!(UpgradePlan::prepare(level).apply(&mut h, FIRST, sim_world));
    let mut expected = World::new();
    apply_upgrade_level(&mut expected, 38, ClassId::new(2), 0., FIRST, sim_world);
    apply_upgrade_level(&mut expected, 38, ClassId::new(3), 0., FIRST, sim_world);
    assert!(!expected.log.is_empty());
    assert_eq!(h.log, expected.log);
    h.log.clear();
    with_tables_mut(|t| t.powers[0].id = 0);
    assert!(UpgradePlan::prepare(level).apply(&mut h, FIRST, sim_world));
    assert!(h.log.is_empty());
}

#[test]
fn upgrade_targets_survive_set_replacement() {
    let _fixture = CivFixture::empty();
    load_standard();
    let upgrade = CivUpgrade::new(0, 1);
    let targets = UpgradePlan::prepare(upgrade).targets.unwrap();
    crate::app::unit_sets::replace_records(&[]);
    assert_eq!(targets.unit_types, [ClassId::new(2), ClassId::new(3)]);
    assert_eq!(targets.value, 0.1);
    assert!(UpgradePlan::prepare(upgrade).targets.unwrap().unit_types.is_empty());
}

#[test]
fn an_upgrade_walks_its_category_set() {
    let sim_world = &mut crate::World::new();
    let _fixture = CivFixture::empty();
    load_standard();
    let mut w = World::new();
    // category 0 (set 5), level 1 (attack, 0.1): types 2 and 3, a share of the base (at least 1)
    assert!(UpgradePlan::prepare(CivUpgrade::new(0, 1)).apply(&mut w, FIRST, sim_world));
    assert_eq!(w.stats[2].up_attack, 11.0);
    assert_eq!(w.stats[3].up_attack, 11.0);
    assert_eq!(w.stats[1].up_attack, 10.0);
    // a category whose set is missing still answers true; an unknown category false
    assert!(UpgradePlan::prepare(CivUpgrade::new(1, 1)).apply(&mut w, FIRST, sim_world));
    assert!(!UpgradePlan::prepare(CivUpgrade::new(7, 1)).apply(&mut w, FIRST, sim_world));
    assert_eq!(w.stats[2].up_attack, 11.0);
}

#[test]
fn hit_points_scale_by_the_game_variant() {
    let sim_world = &mut crate::World::new();
    let _fixture = CivFixture::empty();
    load_standard();
    let mut w = World::new();
    assert!(UpgradePlan::prepare(CivUpgrade::new(0, 2)).apply(&mut w, FIRST, sim_world));
    assert_eq!(w.log, [Event::HitPoints(2, 1.5f32 * 0.2), Event::HitPoints(3, 1.5f32 * 0.2)]);
}

#[test]
fn range_takes_the_sight_off_around_it() {
    let sim_world = &mut crate::World::new();
    let _fixture = CivFixture::empty();
    let mut w = World::new();
    apply_upgrade_level(&mut w, 5, ClassId::new(2), 0.1, FIRST, sim_world);
    assert_eq!(w.log, [Event::Sight(2, false), Event::Sight(2, true)]);
    // range: 0.5 + max(0.05, 1) (through SetRange); line of sight 8 + max(0.8, 1)
    assert_eq!(w.stats[2].up_range, 1.5);
    assert_eq!(w.stats[2].up_line_of_sight, 9.0);
}

#[test]
fn share_rules_per_stat() {
    let sim_world = &mut crate::World::new();
    let _fixture = CivFixture::empty();
    let mut w = World::new();
    apply_upgrade_level(&mut w, 3, ClassId::new(1), 0.25, FIRST, sim_world); // reload: 1000 - (long)(250.5)
    assert_eq!(w.stats[1].up_reload_time, 750);
    apply_upgrade_level(&mut w, 4, ClassId::new(1), 0.25, FIRST, sim_world); // armor: + max((long)(base * 0.25 + 0.5), 1)
    assert_eq!(w.stats[1].up_armor, [2.0, 3.0, 4.0, 5.0, 6.0, 1.0]);
    apply_upgrade_level(&mut w, 6, ClassId::new(1), 0.5, FIRST, sim_world); // speed: 2 * 0.5 + 2
    assert_eq!(w.stats[1].up_max_velocity, 3.0);
    apply_upgrade_level(&mut w, 7, ClassId::new(1), 0.1, FIRST, sim_world); // flight time: + max((long)0.8, 1)
    assert_eq!(w.stats[1].up_flight_time, 4);
    apply_upgrade_level(&mut w, 8, ClassId::new(1), 0.5, FIRST, sim_world); // area effect: + 2 * 0.5
    assert_eq!(w.stats[1].up_area_effect, 3.0);
    apply_upgrade_level(&mut w, 9, ClassId::new(1), 0.1, FIRST, sim_world); // gather slots 5 and 4, not the naval citizens
    assert_eq!(w.stats[1].up_gather_times, [100, 200, 300, 400, 450, 540, 700]);
    w.stats[1].class_category = EEUnitCategory::kUnitCategoryNavalCitizen;
    apply_upgrade_level(&mut w, 9, ClassId::new(1), 0.1, FIRST, sim_world);
    assert_eq!(w.stats[1].up_gather_times, [100, 200, 300, 400, 450, 540, 700]);
    apply_upgrade_level(&mut w, 17, ClassId::new(1), 0.1, FIRST, sim_world); // fishing: only the naval citizens
    assert_eq!(w.stats[1].up_gather_times[4], 400);
    apply_upgrade_level(&mut w, 15, ClassId::new(1), 0.2, FIRST, sim_world); // build time: x (1 - 0.2)
    assert_eq!(w.stats[1].up_build_time_scale, 0.8);
    apply_upgrade_level(&mut w, 16, ClassId::new(1), 0.5, FIRST, sim_world); // conversion: x 0.5
    assert_eq!(w.conversion, 0.5);
    apply_upgrade_level(&mut w, 18, ClassId::new(1), 0.1, FIRST, sim_world); // repair: + max((long)1.2, 1)
    assert_eq!(w.stats[1].up_repair_rate, 8);
    w.log.clear();
    apply_upgrade_level(&mut w, 19, ClassId::new(1), 0.1, FIRST, sim_world); // area effect scale: + max(0.4, 1), then the area effects
    assert_eq!(w.stats[1].up_area_effect_scale, 5.0);
    assert_eq!(w.log, [Event::AreaEffects]);
    apply_upgrade_level(&mut w, 20, ClassId::new(1), 0.5, FIRST, sim_world); // high ground: + 0.5
    assert_eq!(w.high_ground, 0.75);
    w.log.clear();
    apply_upgrade_level(&mut w, 21, ClassId::new(1), 0.1, FIRST, sim_world); // population: + (long)(75 * 0.1 + 0.5)
    assert_eq!(w.share_bonus, 18);
    assert_eq!(w.log, [Event::Population, Event::Population, Event::ReadBonus, Event::SetBonus(18), Event::Population]);
    apply_upgrade_level(&mut w, 23, ClassId::new(1), 0.25, FIRST, sim_world); // cost: x (1 - 0.25)
    assert_eq!(w.stats[1].up_cost_scale, 0.75);
    apply_upgrade_level(&mut w, 1, ClassId::new(1), 0.01, FIRST, sim_world); // attack: a share below 1 adds 1
    assert_eq!(w.stats[1].up_attack, 11.0);
    w.stats[1].class_attack = 0;
    apply_upgrade_level(&mut w, 1, ClassId::new(1), 0.5, FIRST, sim_world); // no base attack: nothing
    assert_eq!(w.stats[1].up_attack, 11.0);
    w.log.clear();
    apply_upgrade_level(&mut w, 22, ClassId::new(1), 0.5, FIRST, sim_world); // no attribute at level 22
    assert!(w.log.is_empty());
}

#[test]
fn modes_add_and_multiply() {
    assert_eq!(mode_f32(2.0, K_MODE_ADD, 0.5), 2.5);
    assert_eq!(mode_f32(2.0, K_MODE_MULTIPLY, 0.5), 3.0);
    assert_eq!(mode_long(10, K_MODE_ADD, 2.4), 12);
    assert_eq!(mode_long(10, K_MODE_ADD, -2.6), 7);
    assert_eq!(mode_long(10, K_MODE_MULTIPLY, 0.25), 13);
    assert_eq!(to_long(f32::NAN), i32::MIN);
    assert_eq!(to_long(-1.9), -1);
}

const K_MODE_ADD: i32 = ee_data::generated::rules_gen::K_CIV_MODE_ADD;
const K_MODE_MULTIPLY: i32 = ee_data::generated::rules_gen::K_CIV_MODE_MULTIPLY;

#[test]
fn a_power_level_applies_only_its_power() {
    let sim_world = &mut crate::World::new();
    let _fixture = CivFixture::empty();
    load_standard();
    let mut w = World::new();
    // flaming arrows (0x26): its technology, then each upgrade whose tech is researched
    apply_upgrade_level(&mut w, 38, ClassId::new(2), 1.0, FIRST, sim_world);
    assert_eq!(
        w.log,
        [
            Event::Research(7038),
            Event::Check(3060),
            Event::Node(3059),
            Event::Check(5080),
            Event::Node(5081),
            Event::Check(6080),
            Event::Node(6078)
        ]
    );
    w.log.clear();
    w.researched = false;
    apply_power(&mut w, FIRST, CivPower::new(0x26), sim_world);
    assert_eq!(w.log.len(), 4);
    // exploration: a pulse of the power's amount per unit type; advanced mining: its limit; camouflage
    w.log.clear();
    apply_power(&mut w, FIRST, CivPower::new(0x2c), sim_world);
    assert_eq!(w.log[1..], [Event::Pulse(35, 12.5), Event::Pulse(41, 12.5)]);
    w.log.clear();
    apply_power(&mut w, FIRST, CivPower::new(0x2f), sim_world);
    assert_eq!(w.log[1], Event::Mining(4));
    w.log.clear();
    apply_power(&mut w, FIRST, CivPower::new(0x31), sim_world);
    assert_eq!(w.log[1], Event::Camouflage);
    // expansionism: disallow, then allow
    w.log.clear();
    apply_power(&mut w, FIRST, CivPower::new(0x3a), sim_world);
    assert_eq!(w.log[1..], [Event::Allow(1028, false), Event::Allow(1025, true)]);
    // a power without a rule: only its technology; an unknown power: nothing
    w.log.clear();
    apply_power(&mut w, FIRST, CivPower::new(0x27 + 3), sim_world);
    assert_eq!(w.log[0], Event::Research(7042));
    w.log.clear();
    apply_power(&mut w, FIRST, CivPower::new(0x70), sim_world);
    assert!(w.log.is_empty());
}

// ------------------------------------------------------------------------------------------------ the files

fn legacy_file(name: &[u8], ids: &[u32]) -> Vec<u8> {
    let mut out = (name.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(name);
    out.extend_from_slice(&(ids.len() as u32).to_le_bytes());
    for id in ids {
        out.extend_from_slice(&id.to_le_bytes());
    }
    out
}

#[test]
fn a_legacy_file_reads_its_name_and_ids() {
    let _fixture = CivFixture::empty();
    with_tables(|t| {
        let f = read_file(t, &Rules::default(), &legacy_file(b"Rome\0junk", &[(1 << 6) | 2, 38]), b"Rome.civ");
        let upgrades = vec![CivUpgrade::new(1, 2), CivUpgrade::new(0, 38)];
        assert_eq!(f, CivFile { failure: None, name: Some(b"Rome".to_vec()), upgrades, error: None });
        let f = read_file(t, &Rules::default(), &legacy_file(b"", &[]), b"x.civ");
        assert_eq!(f.name, Some(Vec::new()));
        // short: the ids read so far, the read's error
        let mut b = legacy_file(b"Ab", &[1, 2]);
        b.truncate(b.len() - 2);
        let f = read_file(t, &Rules::default(), &b, b"x.civ");
        assert_eq!((f.failure, f.upgrades.clone()), (Some(Error::EndOfFile), vec![CivUpgrade::new(0, 1)]));
        // a name longer than the file: not set, and the count is read where the name was
        let f = read_file(t, &Rules::default(), &[9, 0, 0, 0, 1, 0, 0, 0], b"x.civ");
        assert_eq!((f.failure, f.name, f.upgrades), (Some(Error::EndOfFile), None, vec![]));
        let f = read_file(t, &Rules::default(), &[20, 0, 0, 0, 1, 0, 0, 0, 0x45, 0, 0, 0, 0, 0, 0, 0], b"x.civ");
        assert_eq!((f.failure, f.name, f.upgrades), (None, None, vec![CivUpgrade::new(1, 5)]));
        assert_eq!(read_file(t, &Rules::default(), &[], b"x.civ").failure, Some(Error::EndOfFile));
    });
}

#[test]
fn a_keyed_file_reads_its_keys_until_one_is_not_an_upgrade() {
    let _fixture = CivFixture::empty();
    load_standard();
    with_tables_mut(|t| t.ids[0] = b"vanilla".to_vec());
    with_tables(|t| {
        let text = b"eedata: civilization\nname: Sparta\nupgrades:\n  - vanilla.attack\n  - vanilla.armor\n";
        let f = read_file(t, &Rules::default(), text, b"Sparta.civ");
        let upgrades = vec![CivUpgrade::new(0, 1), CivUpgrade::new(0, 4)];
        assert_eq!(f, CivFile { failure: None, name: Some(b"Sparta".to_vec()), upgrades, error: None });
        let text = b"# mine\nname: Sparta\nupgrades:\n  - vanilla.attack\n  - vanilla.nothing\n  - vanilla.armor\n";
        let f = read_file(t, &Rules::default(), text, b"Sparta.civ");
        assert_eq!(f.failure, Some(Error::Failed));
        assert_eq!(f.upgrades, [CivUpgrade::new(0, 1)]);
        assert_eq!(f.name, Some(b"Sparta".to_vec()));
        assert_eq!(
            f.error.unwrap(),
            b"Sparta.civ line 5: 'vanilla.nothing' is not an upgrade (<dbcivilization id>.<civbuilder attribute id>)"
                .to_vec()
        );
        let f = read_file(t, &Rules::default(), b"# just a list\n- a\n- b\n", b"L.civ");
        assert_eq!(
            (f.failure, f.name, f.error),
            (Some(Error::Failed), None, Some(b"L.civ: not a civilization".to_vec()))
        );
        assert!(!is_keyed(b"#abc") && is_keyed(b"#abcde") && !is_keyed(b"eedat\0"));
    });
}

#[test]
fn only_the_premade_filename_selects_a_localized_name() {
    let _fixture = CivFixture::empty();
    let civs = [EeTechCivEntry {
        index: 1,
        file_name: name("Rome"),
        checksum: 2 + 65 + 98 + 3 + 4,
        name_id: 44,
        ..Default::default()
    }];
    with_tables_mut(|t| t.load_premade(&bytes_of(&civs))).unwrap();
    let tables = catalog();
    let mut choice =
        Civilization { name: b"Ab".to_vec(), upgrades: [3, 4].map(|level| CivUpgrade::new(0, level)).to_vec() };
    assert_eq!(choice.premade_name(&tables, b"Rome", 2), Some(44));
    choice.upgrades.clear();
    assert_eq!(choice.premade_name(&tables, b"Rome", 2), Some(44));
    assert_eq!(choice.premade_name(&tables, b"Other", 2), None);
}

#[test]
fn a_request_is_granted_only_when_allowed_valid_and_affordable() {
    let mut world = crate::World::new();
    let civs = [EeTechCivEntry {
        index: 1,
        file_name: name("Ab"),
        checksum: 1 + 65 + 98 + 7,
        name_id: 55,
        ..Default::default()
    }];
    let tables = world.tech_mut().civ_mut();
    tables.load_premade(&bytes_of(&civs)).unwrap();
    let mut category = EeTechCivCategory { cost: 4, ..Default::default() };
    category.levels[6].bonus = 0.25;
    tables.add_category(&category);
    let mut player = Box::new(crate::world::Player::new());
    player.civilization.available_points = 25;
    let handle = Some(world.register_unplaced_player(player));
    let mut rules = RequestRules { game: Some(RequestOptions::default()), editor: false, lobby_custom: true };
    let grant = |world: &crate::World, rules, levels: &[u32]| {
        let upgrades: Vec<_> = levels.iter().map(|&level| CivUpgrade::new(0, level)).collect();
        UpgradeRequest { name: b"Ab\0", upgrades: &upgrades }.validate(world, handle, handle, rules).ok()
    };
    assert_eq!(grant(&world, rules, &[7]), Some(55));
    assert_eq!(grant(&world, rules, &[8]), None);
    rules.game.as_mut().unwrap().allow_custom = true;
    assert_eq!(grant(&world, rules, &[8]), Some(0));
    // The second copy uses the stepped price. Neither quote spends points.
    assert_eq!(grant(&world, rules, &[7, 7]), None);
    rules.lobby_custom = false;
    assert_eq!(grant(&world, rules, &[7, 7]), Some(0));
    let player = world.player_by_handle_mut(handle).unwrap();
    assert!(player.civilization.purchased_upgrades.as_slice().is_empty());
    assert_eq!(player.civilization.available_points, 25);
    player.saved.civ_upgrades_purchased = true;
    assert_eq!(grant(&world, rules, &[8]), None);
    rules.game = Some(RequestOptions { scenario: true, allow_custom: false });
    assert_eq!(grant(&world, rules, &[8]), Some(0));
    rules.game = Some(RequestOptions::default());
    rules.editor = true;
    assert_eq!(grant(&world, rules, &[8]), Some(0));
}
