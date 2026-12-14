use super::*;
use crate::scenario::world_route::WorldOp;

/// Runs `op` over a fake world: the effect record `e`, the answers `answer` gives (else 1 for handles), recording the
/// statements and their first two arguments.
fn run(
    op: WorldOp,
    a: [i64; 6],
    e: &mut EeScenarioEffectFields,
    answer: &dyn Fn(WorldOp, &[i64; 6]) -> Option<i64>,
) -> (Option<i64>, Vec<(WorldOp, i64, i64)>) {
    let eid = crate::scenario::store::new_element(crate::scenario::lists::EE_SCENARIO_LIST_EFFECTS).unwrap();
    crate::scenario::store::with_effect_mut(eid, |ef| ef.mFields = *e);
    let ep = eid.to_raw() as i64;
    let mut ops = Vec::new();
    let r = {
        let mut cpp = |op: WorldOp, v: [i64; 6]| -> i64 {
            ops.push((op, v[0], v[1]));
            if let Some(x) = answer(op, &v) {
                return x;
            }
            match op {
                WorldOp::TextEffectFields | WorldOp::AttributeEffectFields => ep,
                _ => 1,
            }
        };
        compose(&mut cpp, op, a)
    };
    *e = crate::scenario::store::with_effect(eid, |ef| ef.mFields).unwrap();
    crate::scenario::store::remove_element(eid);
    (r, ops)
}

fn none(_: WorldOp, _: &[i64; 6]) -> Option<i64> {
    None
}

fn ops(v: &[(WorldOp, i64, i64)]) -> Vec<WorldOp> {
    v.iter().map(|o| o.0).collect()
}

#[test]
fn other_ops_are_the_cpps() {
    let mut e = EeScenarioEffectFields::default();
    assert_eq!(run(WorldOp::AreaCenter, [0; 6], &mut e, &none).0, None);
    assert_eq!(run(WorldOp::CuSet, [3, 0, 0, 0, 0, 0], &mut e, &none).0, None);
}

#[test]
fn flare_and_sound() {
    let mut e = EeScenarioEffectFields::default();
    let (_, o) = run(WorldOp::Flare, [2, 10, 11, 0, 0, 0], &mut e, &|op, _| (op == WorldOp::Player).then_some(77));
    assert_eq!(o, vec![(WorldOp::Player, 2, 0), (WorldOp::TextFlare, 77, 10)]);
    // the instance is "none": no registration
    let none_instance = |op: WorldOp, _: &[i64; 6]| {
        if op == WorldOp::SoundLoad {
            Some(((5u64) | ((0xffff_ffffu64) << 32)) as i64)
        } else {
            None
        }
    };
    let (_, o) = run(WorldOp::PlaySound, [0; 6], &mut e, &none_instance);
    assert_eq!(ops(&o), vec![WorldOp::SoundLoad]);
    let some_instance = |op: WorldOp, _: &[i64; 6]| {
        if op == WorldOp::SoundLoad {
            Some(((5u64) | ((9u64) << 32)) as i64)
        } else {
            None
        }
    };
    let (_, o) = run(WorldOp::PlaySound, [0; 6], &mut e, &some_instance);
    assert_eq!(o[1], (WorldOp::SoundRegister, 5, 9));
}

#[test]
fn change_text_by_section() {
    let mut e = EeScenarioEffectFields::default();
    let (_, o) = run(WorldOp::ChangeText, [1, 0, 0, 0, 0, 0], &mut e, &|op, _| (op == WorldOp::SciForm).then_some(40));
    assert_eq!(
        o,
        vec![
            (WorldOp::SciForm, 0, 0),
            (WorldOp::SectionAppend, 3, 0),
            (WorldOp::SoundObject, SOUND_TRUMPETS, 0),
            (WorldOp::SoundPlay, 1, 0),
            (WorldOp::FormBlink, 40, 0)
        ]
    );
    let (_, o) =
        run(WorldOp::ChangeText, [2, 1, 0, 0, 0, 0], &mut e, &|op, _| (op == WorldOp::SoundObject).then_some(0));
    assert_eq!(ops(&o), vec![WorldOp::SciForm, WorldOp::SectionClear, WorldOp::SoundObject, WorldOp::FormBlink]);
    assert_eq!(o[1].1, 2);
    // out of range: no section
    let (_, o) = run(WorldOp::ChangeText, [3, 0, 0, 0, 0, 0], &mut e, &none);
    assert!(!ops(&o).contains(&WorldOp::SectionAppend));
}

#[test]
fn dialogue_with_and_without_a_unit() {
    let mut e = EeScenarioEffectFields { mDuration: 4, mObject: 6, mIntValue1: -2, ..Default::default() };
    let with = |op: WorldOp, _: &[i64; 6]| match op {
        WorldOp::MsgNew => Some(50),
        WorldOp::Object => Some(60),
        WorldOp::ObjectUnitCount => Some(2),
        WorldOp::ObjectUnitAt => Some(123),
        WorldOp::ReadUnit => Some(70),
        WorldOp::UnitType => Some(17),
        WorldOp::UnitId => Some(123),
        _ => None,
    };
    let (_, o) = run(WorldOp::Dialogue, [1, 0, 0, 0, 0, 0], &mut e, &with);
    assert!(o.contains(&(WorldOp::MsgDuration, 50, 4000)));
    assert!(o.contains(&(WorldOp::MsgCinematic, 50, 1)));
    assert!(o.contains(&(WorldOp::Object, 6, 0)));
    assert!(o.contains(&(WorldOp::MsgUnitType, 50, 17)));
    assert!(o.contains(&(WorldOp::MsgScroll, 50, -2)));
    assert!(o.contains(&(WorldOp::MsgUnitId, 50, 123)));
    assert_eq!(ops(&o)[ops(&o).len() - 3..], [WorldOp::MsgSound, WorldOp::MsgAdd, WorldOp::MsgFree]);
    let evaluate = ops(&o).iter().position(|&x| x == WorldOp::ReadObjectEvaluate).unwrap();
    let count = ops(&o).iter().position(|&x| x == WorldOp::ObjectUnitCount).unwrap();
    assert!(evaluate < count);
    let without = |op: WorldOp, v: &[i64; 6]| match op {
        WorldOp::ObjectUnitCount => Some(0),
        _ => with(op, v),
    };
    let (_, o) = run(WorldOp::Dialogue, [0; 6], &mut e, &without);
    assert!(o.contains(&(WorldOp::MsgUnitType, 50, 0)));
    assert!(!ops(&o).contains(&WorldOp::MsgScroll));
}

#[test]
fn chat_calamity_and_pending() {
    let mut e = EeScenarioEffectFields { mDuration: 3, ..Default::default() };
    let (_, o) = run(WorldOp::ChatLog, [0; 6], &mut e, &none);
    assert_eq!(o.last().unwrap(), &(WorldOp::TextChatLog, 3000, 0));
    let (_, o) = run(WorldOp::ChatBox, [0; 6], &mut e, &none);
    assert_eq!(ops(&o), vec![WorldOp::ChatText, WorldOp::TextChatBox]);
    let typed = |op: WorldOp, _: &[i64; 6]| (op == WorldOp::TextCalType).then_some(8);
    assert_eq!(run(WorldOp::CalType, [4, 0, 0, 0, 0, 0], &mut e, &typed).0, Some(8));
    let untyped = |op: WorldOp, _: &[i64; 6]| (op == WorldOp::TextCalType).then_some(-1);
    assert_eq!(run(WorldOp::CalType, [4, 0, 0, 0, 0, 0], &mut e, &untyped).0, Some(-1));
    let kind = |op: WorldOp, _: &[i64; 6]| (op == WorldOp::TextCalTargetKind).then_some(2);
    assert_eq!(run(WorldOp::CalTargetKind, [4, 0, 0, 0, 0, 0], &mut e, &kind).0, Some(2));
    let no_class = |op: WorldOp, _: &[i64; 6]| (op == WorldOp::TextCalClass).then_some(0);
    assert_eq!(run(WorldOp::CalTargetKind, [4, 0, 0, 0, 0, 0], &mut e, &no_class).0, Some(-1));
    let mut copy = EeScenarioEffectFields::default();
    let (_, o) = run(WorldOp::AddPendingPlayer, [5, 0, 0, 0, 0, 0], &mut copy, &none);
    assert_eq!(copy.mPlayer, 5);
    assert_eq!(
        ops(&o),
        vec![
            WorldOp::EffectNew,
            WorldOp::EffectCopy,
            WorldOp::AttributeEffectFields,
            WorldOp::EffectAdd,
            WorldOp::EffectFree
        ]
    );
}

#[test]
fn camera_key_rate() {
    let mut e = EeScenarioEffectFields::default();
    let (_, o) = run(WorldOp::CameraKey, [9, 4, 0, 0, 0, 0], &mut e, &|op, _| match op {
        WorldOp::ReadUnit => Some(70),
        WorldOp::KeyNew => Some(80),
        _ => None,
    });
    assert_eq!(o[0], (WorldOp::ReadUnit, 9, 0));
    assert!(o.contains(&(WorldOp::KeyFocus, 80, 70)));
    assert!(o.contains(&(WorldOp::KeyChanged, 80, 0)));
    assert!(o.contains(&(WorldOp::KeyRate, 80, bits(0.25))));
    let (_, o) = run(WorldOp::CameraKey, [9, 0, 0, 0, 0, 0], &mut e, &none);
    assert!(o.contains(&(WorldOp::KeyChanged, 1, 1)));
    assert!(o.contains(&(WorldOp::KeyRate, 1, bits(0.0))));
    assert_eq!(ops(&o)[ops(&o).len() - 2..], [WorldOp::KeyAdd, WorldOp::KeyFree]);
}

#[test]
fn change_unit_garrison_and_kill() {
    let mut e = EeScenarioEffectFields::default();
    let (_, o) = run(WorldOp::CuSet, [EE_SCENARIO_CU_GARRISON_WAIT, 0, 0, 0, 0, 0], &mut e, &none);
    assert_eq!(
        o,
        vec![
            (WorldOp::CuUnitsClear, 0, 0),
            (WorldOp::CuQueueGarrison, 0, 0),
            (WorldOp::CuStartAction, ACTION_WAIT_FOR_GARRISON_COST, 0),
            (WorldOp::CuActionChanged, 0, 0)
        ]
    );
    let (_, o) = run(WorldOp::CuSet, [EE_SCENARIO_CU_KILL, 0, 0, 0, 0, 0], &mut e, &none);
    assert_eq!(ops(&o), vec![WorldOp::CuKill]);
    let (_, o) = run(WorldOp::CuSet, [EE_SCENARIO_CU_KILL, 1, 0, 0, 0, 0], &mut e, &none);
    assert_eq!(ops(&o), vec![WorldOp::CuResourceZero, WorldOp::CuTaken, WorldOp::CuKillUnit]);
}
