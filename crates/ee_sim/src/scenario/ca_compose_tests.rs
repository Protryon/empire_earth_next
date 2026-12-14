use super::*;
use crate::scenario::fields::EeScenarioEffectFields;
use crate::scenario::world_route::WorldOp;

/// A fake world: player handle 10, upgrade 20, class 30, units 100.. (unit 101 of another class, 102 not complex),
/// records the statements in order.
struct World {
    ops: Vec<(WorldOp, Vec<i64>)>,
    upgrade: EeUnitsUnitClassUpgradeFields,
    class: EeUnitsUnitClassFields,
    effect: EeScenarioEffectFields,
    added: Option<EeScenarioEffectFields>,
    has_upgrade: bool,
}

impl World {
    fn new() -> World {
        let mut w = World {
            ops: Vec::new(),
            upgrade: EeUnitsUnitClassUpgradeFields::default(),
            class: EeUnitsUnitClassFields::default(),
            effect: EeScenarioEffectFields::default(),
            added: None,
            has_upgrade: true,
        };
        w.class.mUnitType = 7;
        w.class.mReloadTime = 3;
        w.class.mRange = 4.5;
        w.class.mArmor = [1, 2, 3, 4, 5, 6];
        w.upgrade.mPower = -9;
        w.upgrade.mAttack = 2.25;
        w.upgrade.mArmor[2] = 8.5;
        w
    }

    fn run(&mut self, op: WorldOp, a: [i64; 6]) -> i64 {
        let class = self.class;
        let mut upgrade = self.upgrade;
        let w = self;
        let mut cpp = |op: WorldOp, v: [i64; 6]| -> i64 {
            w.ops.push((op, v.to_vec()));
            match op {
                WorldOp::Player => 10,
                WorldOp::Upgrade => {
                    if w.has_upgrade {
                        20
                    } else {
                        0
                    }
                }
                WorldOp::UpgradeFields => core::ptr::from_mut(&mut w.upgrade) as usize as i64,
                WorldOp::AttributeClass => 30,
                WorldOp::ClassFields => core::ptr::from_mut(&mut w.class) as usize as i64,
                WorldOp::PlayerId => 3,
                WorldOp::EffectNew => {
                    let id =
                        crate::scenario::store::new_element(crate::scenario::lists::EE_SCENARIO_LIST_EFFECTS).unwrap();
                    crate::scenario::store::with_effect_mut(id, |ef| ef.mFields = w.effect);
                    id.to_raw() as i64
                }
                WorldOp::AttributeEffectFields => v[0],
                WorldOp::EffectAdd => {
                    let id = crate::ids::ScenarioElementId::from_raw(v[0] as u64).unwrap();
                    w.added = crate::scenario::store::with_effect(id, |ef| ef.mFields);
                    0
                }
                WorldOp::EffectFree => {
                    if let Some(id) = crate::ids::ScenarioElementId::from_raw(v[0] as u64) {
                        crate::scenario::store::remove_element(id);
                    }
                    0
                }
                WorldOp::AttributeFirstUnit => 100,
                WorldOp::AttributeNextUnit => {
                    if v[0] < 102 {
                        v[0] + 1
                    } else {
                        0
                    }
                }
                WorldOp::AttributeUnitComplex => (v[0] != 102) as i64,
                WorldOp::UnitClass => {
                    if v[0] == 101 {
                        31
                    } else {
                        30
                    }
                }
                _ => 0,
            }
        };
        let res =
            compose(&mut cpp, |_class, f| f(&class), |_up, f| f(&mut upgrade), op, a).expect("a class attribute op");
        drop(cpp);
        w.upgrade = upgrade;
        res
    }

    fn ops(&self) -> Vec<WorldOp> {
        self.ops.iter().map(|(op, _)| *op).collect()
    }
}

#[test]
fn other_ops_are_the_cpps() {
    let mut cpp = |_: WorldOp, _: [i64; 6]| -> i64 { panic!("no statement") };
    assert_eq!(compose(&mut cpp, |_, _| {}, |_, _| {}, WorldOp::CuSet, [0; 6]), None);
    assert_eq!(compose(&mut cpp, |_, _| {}, |_, _| {}, WorldOp::Unit, [0; 6]), None);
}

#[test]
fn upgrade_test_looks_up_player_then_upgrade() {
    let mut w = World::new();
    assert_eq!(w.run(WorldOp::CaUpgrade, [2, 7, 0, 0, 0, 0]), 1);
    assert_eq!(w.ops(), vec![WorldOp::Player, WorldOp::Upgrade]);
    assert_eq!(w.ops[1].1[..2], [10, 7]);
    let mut w = World::new();
    w.has_upgrade = false;
    assert_eq!(w.run(WorldOp::CaUpgrade, [2, 7, 0, 0, 0, 0]), 0);
    // no player: no lookups at all
    let mut w = World::new();
    assert_eq!(w.run(WorldOp::CaUpgrade, [-1, 7, 0, 0, 0, 0]), 0);
    assert!(w.ops.is_empty());
    let mut w = World::new();
    assert_eq!(w.run(WorldOp::CaUpgrade, [2, -1, 0, 0, 0, 0]), 0);
    assert_eq!(w.ops(), vec![WorldOp::Player]);
}

#[test]
fn values_by_kind() {
    let mut w = World::new();
    assert_eq!(w.run(WorldOp::CaValue, [2, 7, POWER_PLUS, 0, 0, 0]), -9);
    assert_eq!(w.run(WorldOp::CaValue, [2, 7, ATTACK_PLUS, 0, 0, 0]), bits(2.25));
    assert_eq!(w.run(WorldOp::CaValue, [2, 7, 22, 0, 0, 0]), bits(8.5));
    w.upgrade.mIsInitialized = true;
    assert_eq!(w.run(WorldOp::CaValue, [2, 7, ANIMAL_AI_ACTIVE_PLUS, 0, 0, 0]), 1);
    assert_eq!(w.run(WorldOp::CaBase, [2, 7, RELOAD_TIME_PLUS, 0, 0, 0]), bits(3.0));
    assert_eq!(w.run(WorldOp::CaBase, [2, 7, RANGE_PLUS, 0, 0, 0]), bits(4.5));
    assert_eq!(w.run(WorldOp::CaBase, [2, 7, 25, 0, 0, 0]), bits(6.0));
}

#[test]
fn plain_sets_write_the_record() {
    let mut w = World::new();
    w.run(WorldOp::CaSet, [2, 7, HIT_POINTS_PLUS, 450, 0, 0]);
    assert_eq!(w.upgrade.mMaxHitPoints, 450);
    w.run(WorldOp::CaSet, [2, 7, CAMERA_FOCUS_PLUS, bits(1.5), 0, 0]);
    assert_eq!(w.upgrade.mCameraFocus, 1.5);
    w.run(WorldOp::CaSet, [2, 7, SHOCK_ARMOR_PLUS, bits(0.25), 0, 0]);
    assert_eq!(w.upgrade.mArmor[0], 0.25);
    let mut w = World::new();
    w.run(WorldOp::CaSet, [2, 7, RANGE_PLUS, bits(9.0), 0, 0]);
    assert_eq!(w.ops(), vec![WorldOp::Player, WorldOp::Upgrade, WorldOp::AttributeClass, WorldOp::SetRange]);
    assert_eq!(w.ops[3].1[..2], [20, bits(9.0)]);
    assert_eq!(w.upgrade.mRange, 0.0, "the setter's, not the record's");
}

#[test]
fn line_of_sight_goes_off_then_on() {
    let mut w = World::new();
    w.run(WorldOp::CaSet, [2, 7, LINE_OF_SIGHT_PLUS, bits(12.0), 0, 0]);
    let sight: Vec<(WorldOp, i64)> = w
        .ops
        .iter()
        .filter(|(op, _)| *op == WorldOp::SightOff || *op == WorldOp::SightOn)
        .map(|(op, v)| (*op, v[0]))
        .collect();
    // unit 100 only: 101 is another class, 102 has no complex unit
    assert_eq!(sight, vec![(WorldOp::SightOff, 100), (WorldOp::SightOn, 100)]);
    assert_eq!(w.upgrade.mLineOfSight, 12.0);
    // the class test runs only for complex units
    let classes = w.ops.iter().filter(|(op, _)| *op == WorldOp::UnitClass).count();
    assert_eq!(classes, 2);
}

#[test]
fn animal_flag_sets_the_herds_last_first() {
    let mut w = World::new();
    w.run(WorldOp::CaSet, [2, 7, ANIMAL_AI_ACTIVE_PLUS, 1, 0, 0]);
    assert!(w.upgrade.mIsInitialized);
    let mut world = crate::World::default();
    let (_, first) = world.areas_mut().alloc_herd(9);
    let (_, second) = world.areas_mut().alloc_herd(9);
    let herds = [second as usize, first as usize];
    set_herd_activity(&mut world, &herds, w.upgrade.mIsInitialized);
    assert!(world.areas().herd_fields(first).unwrap().mIsActive);
    assert!(world.areas().herd_fields(second).unwrap().mIsActive);
    set_herd_activity(&mut world, &herds[..1], false);
    assert!(world.areas().herd_fields(first).unwrap().mIsActive);
    assert!(!world.areas().herd_fields(second).unwrap().mIsActive);
}

#[test]
fn pending_effect_and_capture() {
    let mut w = World::new();
    w.run(WorldOp::CaPending, [2, 7, ATTACK_PLUS, 1, 15, 2]);
    let e = w.added.expect("added");
    assert_eq!(e.mAttributeUnit, u32::MAX);
    assert_eq!((e.mType, e.mObjectAction), (EFFECT_OBJECT, OBJECT_ACTION_UNIT_ATTRIBUTE));
    assert_eq!((e.mAttributeUnitType, e.mAttributePlayer, e.mObject), (7, 3, 0));
    assert_eq!((e.mAttribute, e.mUsesPercent, e.mAttributeAmount, e.mAttributeMode), (27, true, 15, 2));
    assert_eq!(*w.ops().last().unwrap(), WorldOp::EffectFree);
    let mut w = World::new();
    w.has_upgrade = false;
    w.run(WorldOp::CaCapture, [2, -1, ATTACK_PLUS | 1 << 32, 15, 2, 99]);
    assert_eq!(*w.ops().last().unwrap(), WorldOp::Capture);
    assert_eq!(w.ops.last().unwrap().1[3..6], [10, 0, 99]);
}
