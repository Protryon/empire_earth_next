use crate::ids::FamilyId;
use std::collections::BTreeMap;

use super::*;

#[derive(Debug, Default)]
pub(crate) struct Records {
    pub(super) units: BTreeMap<UnitHandle, EeCombatStoredUnit>,
    pub(super) players: BTreeMap<PlayerHandle, EeCombatStoredPlayer>,
    pub(super) stats: BTreeMap<StatsHandle, EeCombatStoredStats>,
}

impl Records {
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn put_stats(&mut self, stats: usize, record: EeCombatStoredStats) {
        self.stats.insert(StatsHandle::fixture(stats), record);
    }

    pub(crate) fn put_unit(&mut self, record: EeCombatStoredUnit) {
        self.units.insert(record.object.expect("a record names its unit"), record);
    }

    pub(crate) fn put_player(&mut self, player: usize, id: u32, enemies: &[u32]) {
        let mut table = EeCombatStoredPlayer { id: RecordedPlayer::from_record(id), ..Default::default() };
        for &e in enemies {
            table.enemies[e as usize] = 1;
        }
        self.players.insert(PlayerHandle::fixture(player), table);
    }
}

fn complex(object: Option<UnitHandle>, id: u32, player: Option<PlayerHandle>) -> EeCombatStoredUnit {
    EeCombatStoredUnit {
        object,
        player,
        id,
        object_kind: crate::units::kinds::ObjectKind::ComplexUnit,
        complex: StoredComplex::Itself,
        goal_kind: None,
        unit_type: Some(ClassId::new(0x10)),
        category: Some(EEUnitCategory::kUnitCategoryAirplane),
        ..Default::default()
    }
}

#[test]
fn the_condition_record_takes_the_stores_fields() {
    let mut w = crate::World::new();
    let mut u = complex(Some(UnitHandle::fixture(0x100)), 41, Some(PlayerHandle::fixture(0x9000)));
    u.goal_kind = Some(EEUnitGoalKind::kGoalAttackUnit);
    u.reload_timer = 1500;
    u.herd = 1;
    u.crusader = 1;
    u.paratrooper_bomber = 1;
    u.heal_threshold = 0.75f32.to_bits();
    u.cloak_timer = 0xffff_fff0;
    u.flight_time = -7;
    w.combat_records.put_unit(u);
    let mut t = complex(Some(UnitHandle::fixture(0x200)), 42, Some(PlayerHandle::fixture(0x9100)));
    t.hit_points = 55;
    t.tile = Some([12, -10000]);
    t.cloak_radius = 3;
    t.family = FamilyId::new(-0x7fff_ffff);
    t.category = Some(EEUnitCategory::kUnitCategoryGate);
    t.land_building = 1;
    w.combat_records.put_unit(t);
    let mut c = complex(Some(UnitHandle::fixture(0x300)), 43, Some(PlayerHandle::fixture(0x9100)));
    c.velocity = 1.25f32.to_bits();
    c.cloakable = 0;
    c.cloaked = 1;
    c.container = 1;
    w.combat_records.put_unit(c);
    w.combat_records.put_player(0x9000, 1, &[2]);
    w.combat_records.put_player(0x9100, 2, &[]);
    let mut i = EeCombatConditionIn { human: 1, range: 9.0, reads: 3, ..Default::default() };
    fill_condition(
        &w,
        &mut i,
        CombatGoal::Heal,
        Some(UnitHandle::fixture(0x100)),
        EEUnitTriggerID::kTriggerNoMoreWaypoints,
        Some(UnitHandle::fixture(0x200)),
        Some(UnitHandle::fixture(0x300)),
    );
    let want = EeCombatConditionIn {
        kind: CombatGoal::Heal,
        event: EEUnitTriggerID::kTriggerNoMoreWaypoints,
        unit_id: 41,
        goal_kind: Some(EEUnitGoalKind::kGoalAttackUnit),
        reload_timer: 1500,
        herd: 1,
        crusader: 1,
        paratrooper_bomber: 1,
        heal_threshold: 0.75,
        cloaked: 0xffff_fff0,
        flight_time: -7,
        has_target: 1,
        target_id: 42,
        target_hp: 55,
        target_tile: Some([12, -10000]),
        target_complex: 1,
        target_velocity: 1.25,
        target_cloakable: 0,
        // not cloakable: never cloaked
        target_cloaked: 0,
        target_container: 1,
        target_same_player: 0,
        target_enemy: 1,
        target_enemy_of: 0,
        target_cloak_radius: 3,
        target_family: FamilyId::new(-0x7fff_ffff),
        target_category: Some(EEUnitCategory::kUnitCategoryGate),
        target_land_building: 1,
        ..Default::default()
    };
    assert_eq!(i, want, "zeroed first (the C++'s fields after), then the store's");
}

#[test]
fn the_condition_record_without_target_complex_class_or_players() {
    let mut w = crate::World::new();
    w.combat_records.put_unit(complex(Some(UnitHandle::fixture(0x110)), 51, None));
    let mut t = complex(Some(UnitHandle::fixture(0x210)), 52, None);
    t.unit_type = None;
    t.category = None;
    t.family = FamilyId::new(9);
    w.combat_records.put_unit(t);
    let mut i = EeCombatConditionIn::default();
    fill_condition(
        &w,
        &mut i,
        CombatGoal::AttackGround,
        Some(UnitHandle::fixture(0x110)),
        EEUnitTriggerID::kTriggerObstacleDetected,
        None,
        None,
    );
    assert_eq!(
        i,
        EeCombatConditionIn {
            kind: CombatGoal::AttackGround,
            event: EEUnitTriggerID::kTriggerObstacleDetected,
            unit_id: 51,
            goal_kind: None,
            target_tile: Some([0, 0]),
            ..Default::default()
        }
    );
    fill_condition(
        &w,
        &mut i,
        CombatGoal::AttackGround,
        Some(UnitHandle::fixture(0x110)),
        EEUnitTriggerID::kTriggerObstacleDetected,
        Some(UnitHandle::fixture(0x210)),
        None,
    );
    assert_eq!(i.has_target, 1);
    assert_eq!(i.target_id, 52);
    assert_eq!(i.target_complex, 0);
    // both without a player: the same (NULL == NULL), no enemy table read
    assert_eq!((i.target_same_player, i.target_enemy, i.target_enemy_of), (1, 0, 0));
    // no class: its fields stay 0
    assert_eq!((i.target_family, i.target_category), (FamilyId::default(), None));
}

#[test]
fn the_step_record_takes_command_and_ids() {
    let mut w = crate::World::new();
    let mut u = complex(Some(UnitHandle::fixture(0x120)), 61, None);
    u.command = crate::unit_ids::EEUnitActionID::kActionClosed;
    w.combat_records.put_unit(u);
    w.combat_records.put_unit(complex(Some(UnitHandle::fixture(0x220)), 62, None));
    let mut i = EeCombatStepIn { count: 4, reload_time: 3, ..Default::default() };
    fill_step(&w, &mut i, CombatGoal::Projectile, Some(UnitHandle::fixture(0x120)), Some(UnitHandle::fixture(0x220)));
    assert_eq!(
        i,
        EeCombatStepIn {
            kind: CombatGoal::Projectile,
            command: crate::unit_ids::EEUnitActionID::kActionClosed,
            unit_id: 61,
            target_id: 62,
            ..Default::default()
        }
    );
    fill_step(&w, &mut i, CombatGoal::Projectile, Some(UnitHandle::fixture(0x120)), None);
    assert_eq!(i.target_id, 0);
}

#[test]
fn no_object_no_record() {
    let w = crate::World::new();
    assert_eq!(unit_of_in(&w, None), None);
    assert_eq!(player_of_in(&w, None), None);
    assert_eq!(unit_of_in(&w, Some(UnitHandle::fixture(0xdead))), None);
    assert!(!at_war_in(&w, Some(PlayerHandle::fixture(0xdead)), RecordedPlayer::from_record(1)));
}

#[test]
fn a_missing_opponent_uses_nature_but_an_invalid_record_has_no_stance() {
    let mut w = crate::World::new();
    let owner = Some(PlayerHandle::fixture(0x710));
    w.combat_records.put_player(0x710, 2, &[0, 1]);
    let other = Some(PlayerHandle::fixture(0x810));
    assert!(at_war_in(&w, owner, player_number_in(&w, other)));
    w.combat_records.put_player(0x810, 257, &[]);
    let recorded = player_number_in(&w, other);
    assert_eq!(recorded.number(), 257);
    assert!(!at_war_in(&w, owner, recorded));
    w.combat_records.put_player(0x810, 1, &[]);
    assert!(at_war_in(&w, owner, player_number_in(&w, other)));
}

#[test]
fn the_heal_work_record_takes_command_hit_points_and_players() {
    let mut w = crate::World::new();
    let mut u = complex(Some(UnitHandle::fixture(0x130)), 71, Some(PlayerHandle::fixture(0x9200)));
    u.command = crate::unit_ids::EEUnitActionID::kActionHealUnit;
    w.combat_records.put_unit(u);
    let mut t = complex(Some(UnitHandle::fixture(0x230)), 72, Some(PlayerHandle::fixture(0x9300)));
    t.hit_points = 40;
    w.combat_records.put_unit(t);
    w.combat_records.put_player(0x9200, 1, &[]);
    w.combat_records.put_player(0x9300, 2, &[1]);
    let mut i = EeCombatHealWorkIn { elapsed: 9, healing: 3, ..Default::default() };
    fill_heal_work(&w, &mut i, Some(UnitHandle::fixture(0x130)), Some(UnitHandle::fixture(0x230)));
    let want = EeCombatHealWorkIn {
        command: crate::unit_ids::EEUnitActionID::kActionHealUnit,
        has_target: 1,
        target_hp: 40,
        same_player: 0,
        target_enemy_of: 1,
        ..Default::default()
    };
    assert_eq!(i, want);
    // no target: the command alone
    fill_heal_work(&w, &mut i, Some(UnitHandle::fixture(0x130)), None);
    assert_eq!(
        i,
        EeCombatHealWorkIn { command: crate::unit_ids::EEUnitActionID::kActionHealUnit, ..Default::default() }
    );
    // the same player: no enemy table read
    w.combat_records.put_unit(complex(Some(UnitHandle::fixture(0x231)), 73, Some(PlayerHandle::fixture(0x9200))));
    fill_heal_work(&w, &mut i, Some(UnitHandle::fixture(0x130)), Some(UnitHandle::fixture(0x231)));
    assert_eq!((i.same_player, i.target_enemy_of), (1, 0));
}

fn some_stats() -> EeCombatStoredStats {
    EeCombatStoredStats {
        scale: 1.5f32.to_bits(),
        range: 7.25f32.to_bits(),
        max_velocity: 2.0f32.to_bits(),
        attack: 12.5f32.to_bits(),
        flight_time: 900,
        reload_time: 2400,
        max_hit_points: 0x50,
        healing_points: 6,
        armor: [0; 6],
        can_fire_over_walls: 1,
    }
}

#[test]
fn the_records_take_the_stats_tables_fields() {
    let mut w = crate::World::new();
    w.combat_records.put_stats(0x7000, some_stats());
    let mut target_stats = some_stats();
    target_stats.attack = 3.0f32.to_bits();
    target_stats.max_hit_points = 250;
    w.combat_records.put_stats(0x7100, target_stats);
    let mut u = complex(Some(UnitHandle::fixture(0x140)), 81, None);
    u.stats = Some(StatsHandle::fixture(0x7000));
    w.combat_records.put_unit(u);
    let mut t = complex(Some(UnitHandle::fixture(0x240)), 82, None);
    t.stats = Some(StatsHandle::fixture(0x7100));
    w.combat_records.put_unit(t);
    let mut i = EeCombatConditionIn::default();
    fill_condition(
        &w,
        &mut i,
        CombatGoal::AttackGround,
        Some(UnitHandle::fixture(0x140)),
        EEUnitTriggerID::kTriggerObstacleDetected,
        Some(UnitHandle::fixture(0x240)),
        None,
    );
    assert_eq!((i.range, i.reload_time, i.fire_over_walls, i.flight_time_max), (7.25, 2400, 1, 900));
    // the `long`'s low 32 bits, as the C++'s cast
    assert_eq!((i.target_attack, i.target_max_hp), (3.0, 250));
    let mut s = EeCombatStepIn::default();
    fill_step(&w, &mut s, CombatGoal::AttackGround, Some(UnitHandle::fixture(0x140)), Some(UnitHandle::fixture(0x240)));
    assert_eq!((s.reload_time, s.fire_over_walls), (2400, 1));
    let mut h = EeCombatHealWorkIn::default();
    fill_heal_work(&w, &mut h, Some(UnitHandle::fixture(0x140)), Some(UnitHandle::fixture(0x240)));
    assert_eq!((h.healing, h.max_hp), (6, 250));
    // the target's own stats are the unit's here: max hit points 0x50
    t.stats = Some(StatsHandle::fixture(0x7000));
    w.combat_records.put_unit(t);
    fill_condition(
        &w,
        &mut i,
        CombatGoal::AttackGround,
        Some(UnitHandle::fixture(0x140)),
        EEUnitTriggerID::kTriggerObstacleDetected,
        Some(UnitHandle::fixture(0x240)),
        None,
    );
    assert_eq!(i.target_max_hp, 0x50);
}

#[test]
fn no_stats_object_leaves_the_stats_fields_zero() {
    let mut w = crate::World::new();
    let mut u = complex(Some(UnitHandle::fixture(0x150)), 91, None);
    // a stats object the table lacks reads as none
    u.stats = Some(StatsHandle::fixture(0x7fff));
    w.combat_records.put_unit(u);
    w.combat_records.put_unit(complex(Some(UnitHandle::fixture(0x250)), 92, None));
    let mut i = EeCombatConditionIn::default();
    fill_condition(
        &w,
        &mut i,
        CombatGoal::AttackGround,
        Some(UnitHandle::fixture(0x150)),
        EEUnitTriggerID::kTriggerObstacleDetected,
        Some(UnitHandle::fixture(0x250)),
        None,
    );
    assert_eq!((i.range, i.reload_time, i.fire_over_walls, i.flight_time_max), (0.0, 0, 0, 0));
    assert_eq!((i.target_attack, i.target_max_hp), (0.0, 0));
    let mut h = EeCombatHealWorkIn::default();
    fill_heal_work(&w, &mut h, Some(UnitHandle::fixture(0x150)), None);
    assert_eq!((h.healing, h.max_hp), (0, 0));
    assert_eq!(unit_stats_in(&w, Some(UnitHandle::fixture(0x150))), None);
    assert_eq!(stats_of_in(&w, None), None);
}

#[test]
fn world_store_reads_unit_class_stats_and_players_directly() {
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{Player, Unit, UnitClass, UnitClassUpgrade};

    let mut w = crate::World::new();
    let p1 = PlayerId::new(1).unwrap();
    let p2 = PlayerId::new(2).unwrap();
    let mut pl1 = Box::new(Player::new());
    pl1.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    pl1.saved.enemies[2] = 1;
    w.set_player(p1, pl1);
    let mut pl2 = Box::new(Player::new());
    pl2.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
    w.set_player(p2, pl2);
    let p1_handle = w.player_key(p1);
    let p2_handle = w.player_key(p2);

    let cid = ClassId::new(1);
    let mut cls = UnitClass::new();
    cls.fields.category = EEUnitCategory::kUnitCategoryHelicopter;
    cls.fields.unit_type = ClassId::new(0x2e6); // crusader
    cls.fields.domains = Domains::AIR | Domains::LAND;
    cls.fields.is_land_building_class = true;
    cls.fields.family = FamilyId::new(11);
    cls.fields.cloak_radius = 4;
    cls.fields.is_wall = true;
    cls.fields.is_melee = true;
    cls.fields.heal_threshold = 0.5;
    w.unit_classes_mut().insert(cid, cls);

    let mut upg = UnitClassUpgrade::new(Some(cid));
    upg.fields.range = 8.5;
    upg.fields.attack = 14.0;
    upg.fields.reload_time = 1200;
    upg.fields.max_hit_points = 300;
    upg.fields.healing_points = 9;
    upg.fields.can_fire_over_walls = true;
    let stats_handle = w.register_upgrade(upg);

    let gid = w.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, true, 55);

    let mut unit1 = Box::new(Unit::new(true));
    unit1.rts.unit_id = 101;
    unit1.rts.player = Some(p1);
    unit1.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit1.rts.tile_xy = Some([15, 25]);
    unit1.unit.hit_points = 180;
    unit1.unit.unit_class = Some(cid);
    unit1.unit.stats = Some(stats_handle);
    unit1.complex.is_built = true;
    unit1.complex.is_cloakable = true;
    unit1.complex.is_cloaked = true;
    unit1.complex.goal_state = Some(gid);
    unit1.complex.reload_timer = 450;
    unit1.physical_model.location.m[0][3] = 3.25;
    unit1.physical_model.location.m[1][3] = -1.5;
    unit1.physical_model.location.m[2][3] = 0.75;
    let (uid1, u1_handle) = w.units_mut().insert(unit1, false);
    w.units_mut().get_mut(uid1).unwrap().unit.complex_unit = Some(uid1);

    let mut unit2 = Box::new(Unit::new(true));
    unit2.rts.unit_id = 202;
    unit2.rts.player = Some(p2);
    unit2.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit2.rts.tile_xy = Some([16, 26]);
    unit2.unit.hit_points = 90;
    unit2.unit.unit_class = Some(cid);
    unit2.unit.stats = Some(stats_handle);
    let (uid2, u2_handle) = w.units_mut().insert(unit2, false);
    w.units_mut().get_mut(uid2).unwrap().unit.complex_unit = Some(uid2);

    let r1 = unit_of_in(&w, Some(u1_handle)).expect("u1 record");
    assert_eq!(
        (r1.id, r1.player, r1.goal_kind, r1.crusader),
        (101, p1_handle, Some(EEUnitGoalKind::kGoalAttackUnit), 1)
    );
    assert_eq!(
        (r1.category, r1.unit_type, r1.family, r1.cloak_radius),
        (Some(EEUnitCategory::kUnitCategoryHelicopter), Some(ClassId::new(0x2e6)), FamilyId::new(11), 4)
    );
    assert_eq!(r1.location, [3.25f32.to_bits(), (-1.5f32).to_bits(), 0.75f32.to_bits()]);
    assert_eq!(player_of_in(&w, p2_handle).unwrap().id.slot(), PlayerId::new(2));
    assert!(at_war_in(&w, p1_handle, RecordedPlayer::from_record(2)));
    assert!(!at_war_in(&w, p2_handle, RecordedPlayer::from_record(1)));
    assert_eq!(unit_stats_in(&w, Some(u1_handle)).unwrap().max_hit_points, 300);

    let mut cond = EeCombatConditionIn::default();
    fill_condition(
        &w,
        &mut cond,
        CombatGoal::Heal,
        Some(u1_handle),
        EEUnitTriggerID::kTriggerNoMoreWaypoints,
        Some(u2_handle),
        Some(u2_handle),
    );
    assert_eq!((cond.unit_id, cond.target_id, cond.target_enemy, cond.target_enemy_of), (101, 202, 1, 0));
    assert_eq!((cond.range, cond.target_max_hp, cond.crusader), (8.5, 300, 1));

    // A snapshot must see a subsequent upgrade, and a removed upgrade must not be dereferenced.
    w.upgrade_mut(stats_handle).unwrap().fields.max_hit_points = 400;
    assert_eq!(unit_stats_in(&w, Some(u1_handle)).unwrap().max_hit_points, 400);
    let live_unit = crate::world::UnitView::from_world_handle(&w, u1_handle).unwrap();
    assert_eq!(crate::combat::world_views::stats_in(&w, &live_unit).unwrap().max_hit_points(), 400);
    drop(w.remove_upgrade(stats_handle));
    let live_unit = crate::world::UnitView::from_world_handle(&w, u1_handle).unwrap();
    assert!(crate::combat::world_views::stats_in(&w, &live_unit).is_none());
    assert_eq!(unit_stats_in(&w, Some(u1_handle)), None);
}

#[test]
fn mock_records_are_local_to_one_world_and_reset_with_it() {
    let mut a = crate::World::new();
    let mut b = crate::World::new();
    a.combat_records.put_unit(complex(Some(UnitHandle::fixture(0x123)), 99, Some(PlayerHandle::fixture(0x456))));
    a.combat_records.put_player(0x456, 2, &[1]);
    a.combat_records.put_stats(0x789, some_stats());
    assert_eq!(unit_of_in(&a, Some(UnitHandle::fixture(0x123))).unwrap().id, 99);
    assert!(at_war_in(&a, Some(PlayerHandle::fixture(0x456)), RecordedPlayer::from_record(1)));
    assert_eq!(stats_of_in(&a, Some(StatsHandle::fixture(0x789))), Some(some_stats()));
    let assert_empty = |empty: &crate::World| {
        assert_eq!(unit_of_in(empty, Some(UnitHandle::fixture(0x123))), None);
        assert_eq!(player_of_in(empty, Some(PlayerHandle::fixture(0x456))), None);
        assert_eq!(stats_of_in(empty, Some(StatsHandle::fixture(0x789))), None);
    };
    assert_empty(&b);
    b.combat_records.put_unit(complex(Some(UnitHandle::fixture(0x123)), 7, Some(PlayerHandle::fixture(0x456))));
    assert_eq!(unit_of_in(&a, Some(UnitHandle::fixture(0x123))).unwrap().id, 99);
    a.clear();
    assert_empty(&a);
    assert_eq!(unit_of_in(&b, Some(UnitHandle::fixture(0x123))).unwrap().id, 7);
}
