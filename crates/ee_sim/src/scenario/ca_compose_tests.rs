use super::*;
use crate::scenario::fields::EeScenarioEffectFields;
use crate::scenario::world_route::ee_scenario_f32_bits as bits;
use crate::scenario::world_route::{Trace, WorldOp};

/// A fake world: player handle 10, upgrade 20, class 30, units 100.. (unit 101 of another class, 102 not complex),
/// records the statements in order.
struct World {
    ops: Vec<(Trace, Vec<i64>)>,
    upgrade: EeUnitsUnitClassUpgradeFields,
    class: EeUnitsUnitClassFields,
    effect: EeScenarioEffectFields,
    added: Option<EeScenarioEffectFields>,
    has_upgrade: bool,
    captured: Option<[i32; 7]>,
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
            captured: None,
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

    fn run(&mut self, op: WorldOp) -> i64 {
        let class = self.class;
        let mut upgrade = self.upgrade;
        let w = self;
        let mut cpp = |request: WorldOp| -> i64 {
            if let WorldOp::Capture(args, ..) = request {
                w.captured = Some(args);
            }
            let (op, v) = request.trace();
            w.ops.push((op, v.to_vec()));
            match op {
                Trace::Player => 10,
                Trace::Upgrade => {
                    if w.has_upgrade {
                        20
                    } else {
                        0
                    }
                }
                Trace::AttributeClass => 30,
                Trace::PlayerId => 3,
                Trace::EffectNew => {
                    let id = crate::scenario::store::new_element(crate::scenario::lists::ScenarioElementKind::Effects);
                    crate::scenario::store::with_effect_mut(id, |ef| ef.mFields = w.effect);
                    id.to_raw() as i64
                }
                Trace::EffectAdd => {
                    let id = crate::ids::ScenarioElementId::from_raw(v[0] as u64).unwrap();
                    w.added = crate::scenario::store::with_effect(id, |ef| ef.mFields);
                    0
                }
                Trace::EffectFree => {
                    if let Some(id) = crate::ids::ScenarioElementId::from_raw(v[0] as u64) {
                        crate::scenario::store::remove_element(id);
                    }
                    0
                }
                Trace::AttributeFirstUnit => 100,
                Trace::AttributeNextUnit => {
                    if v[0] < 102 {
                        v[0] + 1
                    } else {
                        0
                    }
                }
                Trace::AttributeUnitComplex => (v[0] != 102) as i64,
                Trace::UnitClass => {
                    if v[0] == 101 {
                        31
                    } else {
                        30
                    }
                }
                _ => 0,
            }
        };
        let res = compose(&mut cpp, |_class, f| f(&class), |_up, f| f(&mut upgrade), op).expect("a class attribute op");
        drop(cpp);
        w.upgrade = upgrade;
        res
    }

    fn ops(&self) -> Vec<Trace> {
        self.ops.iter().map(|(op, _)| *op).collect()
    }
}

#[test]
fn other_ops_are_the_cpps() {
    let mut cpp = |_: WorldOp| -> i64 { panic!("no statement") };
    assert_eq!(compose(&mut cpp, |_, _| {}, |_, _| {}, WorldOp::AreaCenter(0)), None);
    assert_eq!(
        compose(&mut cpp, |_, _| {}, |_, _| {}, WorldOp::Unit(0, crate::scenario::effect::EffectUnitField::Exists)),
        None
    );
}

#[test]
fn upgrade_test_looks_up_player_then_upgrade() {
    let mut w = World::new();
    assert_eq!(w.run(WorldOp::CaModify(2, 7, 5, false, 0, 0)), 1);
    assert_eq!(w.ops(), vec![Trace::Player, Trace::Upgrade]);
    assert_eq!(w.ops[1].1[..2], [10, 7]);
    let mut w = World::new();
    w.has_upgrade = false;
    assert_eq!(w.run(WorldOp::CaModify(2, 7, 5, false, 0, 0)), 0);
    // no player: no lookups at all
    let mut w = World::new();
    assert_eq!(w.run(WorldOp::CaModify(-1, 7, 5, false, 0, 0)), 0);
    assert!(w.ops.is_empty());
    let mut w = World::new();
    assert_eq!(
        w.run(WorldOp::CaCapture(
            2,
            None,
            crate::scenario::world_route::ClassChange { attribute: 5, percent: false, amount: 0, mode: 0 },
            0
        )),
        0
    );
    assert_eq!(w.ops(), vec![Trace::Player, Trace::PlayerId, Trace::Capture]);
}

#[test]
fn values_by_kind() {
    let mut w = World::new();
    w.run(WorldOp::CaModify(2, 7, POWER_PLUS as u32, false, 11, 0));
    assert_eq!(w.upgrade.mPower, 2);
    w.run(WorldOp::CaModify(2, 7, ATTACK_PLUS as u32, false, 2, 0));
    assert_eq!(w.upgrade.mAttack, 4.25);
    w.run(WorldOp::CaModify(2, 7, 22, true, 100, 0));
    assert_eq!(w.upgrade.mArmor[2], 11.5);
    w.run(WorldOp::CaModify(2, 7, RELOAD_TIME_PLUS as u32, true, 100, 0));
    assert_eq!(w.upgrade.mReloadTime, 3);
    assert_eq!(base(&w.class, RANGE_PLUS), 4.5);
    assert_eq!(base(&w.class, 25), 6.);
}

#[test]
fn plain_sets_write_the_record() {
    let mut w = World::new();
    w.run(WorldOp::CaModify(2, 7, HIT_POINTS_PLUS as u32, false, 450, 0));
    assert_eq!(w.upgrade.mMaxHitPoints, 450);
    w.run(WorldOp::CaModify(2, 7, CAMERA_FOCUS_PLUS as u32, false, 150, 0));
    assert_eq!(w.upgrade.mCameraFocus, 1.5);
    w.run(WorldOp::CaModify(2, 7, SHOCK_ARMOR_PLUS as u32, false, 2, 0));
    assert_eq!(w.upgrade.mArmor[0], 2.);
    let mut w = World::new();
    w.run(WorldOp::CaModify(2, 7, RANGE_PLUS as u32, false, 9, 0));
    assert_eq!(w.ops(), vec![Trace::Player, Trace::Upgrade, Trace::AttributeClass, Trace::SetRange]);
    assert_eq!(w.ops[3].1[..2], [20, bits(9.0)]);
    assert_eq!(w.upgrade.mRange, 0.0, "the setter's, not the record's");
}

#[test]
fn line_of_sight_goes_off_then_on() {
    let mut w = World::new();
    w.run(WorldOp::CaModify(2, 7, LINE_OF_SIGHT_PLUS as u32, false, 12, 0));
    let sight: Vec<(Trace, i64)> = w
        .ops
        .iter()
        .filter(|(op, _)| *op == Trace::SightOff || *op == Trace::SightOn)
        .map(|(op, v)| (*op, v[0]))
        .collect();
    // unit 100 only: 101 is another class, 102 has no complex unit
    assert_eq!(sight, vec![(Trace::SightOff, 100), (Trace::SightOn, 100)]);
    assert_eq!(w.upgrade.mLineOfSight, 12.0);
    // the class test runs only for complex units
    let classes = w.ops.iter().filter(|(op, _)| *op == Trace::UnitClass).count();
    assert_eq!(classes, 2);
}

#[test]
fn animal_flag_sets_the_herds_last_first() {
    let mut w = World::new();
    w.run(WorldOp::CaModify(2, 7, ANIMAL_AI_ACTIVE_PLUS as u32, false, 1, 0));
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
    w.run(WorldOp::CaPending(2, 7, ATTACK_PLUS as u32, true, 15, 2));
    let e = w.added.expect("added");
    assert_eq!(e.mAttributeUnit, u32::MAX);
    assert_eq!((e.mType, e.mObjectAction), (EFFECT_OBJECT, OBJECT_ACTION_UNIT_ATTRIBUTE));
    assert_eq!((e.mAttributeUnitType, e.mAttributePlayer, e.mObject), (7, 3, 0));
    assert_eq!((e.mAttribute, e.mUsesPercent, e.mAttributeAmount, e.mAttributeMode), (27, true, 15, 2));
    assert_eq!(*w.ops().last().unwrap(), Trace::EffectFree);
    let mut w = World::new();
    w.has_upgrade = false;
    w.run(WorldOp::CaCapture(
        2,
        None,
        crate::scenario::world_route::ClassChange { attribute: ATTACK_PLUS as u32, percent: true, amount: 15, mode: 2 },
        99,
    ));
    assert_eq!(*w.ops().last().unwrap(), Trace::Capture);
    assert_eq!(w.ops.last().unwrap().1[..], [ATTACK_PLUS | 1 << 32, 3 | (-1i64 << 32), 15 | (2 << 32), 10, 0, 99]);
}

#[test]
fn capture_keeps_signed_values_and_resolved_class_identity() {
    let mut w = World::new();
    w.class.mUnitType = 0x2e7;
    let change = crate::scenario::world_route::ClassChange { attribute: 27, percent: true, amount: -15, mode: 2 };
    w.run(WorldOp::CaCapture(2, Some(7), change, u32::MAX));
    assert_eq!(w.captured, Some([27, 1, 3, 0x2e7, -15, 2, 0]));
    assert_eq!(w.ops.last().unwrap().1[3..], [10, 20, i64::from(u32::MAX)]);
    w.run(WorldOp::CaCapture(-1, None, change, 0));
    assert_eq!(w.captured, Some([27, 1, -1, -1, -15, 2, 0]));
}
