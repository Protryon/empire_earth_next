//! Compose scenario reads and pending population writes. Object and
//! condition evaluation can reenter the simulation, so preserve the
//! order of field reads, updates and restoration.

use crate::scenario::host::*;
use crate::scenario::player::EE_SCENARIO_WRITE_PENDING_POPULATION;
use crate::scenario::tokens::{
    EE_SCENARIO_READ_TOKEN_CONDITION, EE_SCENARIO_READ_TOKEN_OBJECT, EE_SCENARIO_READ_TOKEN_VALUE,
};
use crate::scenario::world_route::WorldOp;

/// `kSMConditionPlayerAttribute`
const CONDITION_PLAYER_ATTRIBUTE: i64 = 2;

/// The read `op` composed of the world channel's statements `w`, or `None` for the C++'s.
pub fn compose(w: &mut dyn FnMut(WorldOp, [i64; 6]) -> i64, op: u32, a: i32, b: i32) -> Option<i64> {
    let mut x = |op: WorldOp, args: &[i64]| -> i64 {
        let mut v = [0i64; 6];
        v[..args.len()].copy_from_slice(args);
        w(op, v)
    };
    let (a, b) = (a as i64, b as i64);
    Some(match op {
        EE_SCENARIO_READ_TECH_NODE => {
            let node = x(WorldOp::ReadTechNode, &[a, b]);
            if node == 0 {
                -1
            } else {
                (x(WorldOp::NodeMakesUnit, &[node]) != 0) as i64
                    | ((x(WorldOp::NodeResearched, &[node]) != 0) as i64) << 1
            }
        }
        EE_SCENARIO_READ_TECH_AVAILABLE => {
            // available as if not researched: the flag dropped for the test and put back
            let node = x(WorldOp::ReadTechNode, &[a, b]);
            let researched = x(WorldOp::NodeResearched, &[node]);
            x(WorldOp::NodeSetResearched, &[node, 0]);
            let available = x(WorldOp::ReadNodeAvailable, &[node]);
            x(WorldOp::NodeSetResearched, &[node, (researched != 0) as i64]);
            (available != 0) as i64
        }
        EE_SCENARIO_READ_OBJECT => {
            let object = x(WorldOp::Object, &[a]);
            if object == 0 {
                -1
            } else {
                x(WorldOp::ReadObjectEvaluate, &[object])
            }
        }
        EE_SCENARIO_READ_TRIGGER => {
            let trigger = x(WorldOp::Trigger, &[a]);
            if trigger == 0 {
                -1
            } else {
                (x(WorldOp::ReadTriggerFired, &[trigger]) != 0) as i64
                    | ((x(WorldOp::ReadTriggerOn, &[trigger]) != 0) as i64) << 1
            }
        }
        EE_SCENARIO_READ_OBJECT_FIRST_UNIT_TYPE => {
            let object = x(WorldOp::Object, &[a]);
            let id = x(WorldOp::ObjectFirstUnit, &[object]);
            let unit = if id < 0 { 0 } else { x(WorldOp::ReadUnit, &[id]) };
            if unit != 0 {
                x(WorldOp::UnitType, &[unit])
            } else {
                -1
            }
        }
        EE_SCENARIO_READ_TOKEN_OBJECT => {
            let object = x(WorldOp::FindObject, &[a]);
            if object == 0 || (b != 0 && x(WorldOp::ObjectHasAttributeCheck, &[object]) == 0) {
                return Some(-1);
            }
            x(WorldOp::ReadObjectEvaluate, &[object]);
            x(WorldOp::ObjectUnitCount, &[object])
        }
        EE_SCENARIO_READ_TOKEN_VALUE => {
            let object = x(WorldOp::FindObject, &[a]);
            let attribute = x(WorldOp::ObjectAttribute, &[object]);
            let percent = x(WorldOp::ObjectAttributePercent, &[object]);
            let id = x(WorldOp::ObjectUnitAt, &[object, 0]);
            let unit = x(WorldOp::ReadUnit, &[id]);
            x(WorldOp::ObjectUnitAttribute, &[object, attribute, percent, unit])
        }
        EE_SCENARIO_READ_TOKEN_CONDITION => {
            let condition = x(WorldOp::FindCondition, &[a]);
            if condition == 0 || x(WorldOp::ConditionType, &[condition]) != CONDITION_PLAYER_ATTRIBUTE {
                return Some(-1);
            }
            let field = if b == 0 { WorldOp::ConditionPlayer } else { WorldOp::ConditionAttribute };
            x(field, &[condition])
        }
        EE_SCENARIO_READ_CONDITION => {
            let condition = x(WorldOp::Condition, &[a]);
            if condition == 0 {
                -1
            } else {
                x(WorldOp::ConditionEvaluate, &[condition])
            }
        }
        _ => return None,
    })
}

/// The write `op` composed (the pending population effect: a copy of the context's effect for player b, mode 0,
/// amount c, kept pending), or `false` for the C++'s.
pub fn compose_write(w: &mut dyn FnMut(WorldOp, [i64; 6]) -> i64, op: u32, b: i64, c: i64) -> bool {
    if op != EE_SCENARIO_WRITE_PENDING_POPULATION {
        return false;
    }
    let mut x = |op: WorldOp, a0: i64| w(op, [a0, 0, 0, 0, 0, 0]);
    let effect = x(WorldOp::EffectNew, 0);
    x(WorldOp::EffectCopy, effect);
    let eid = crate::ids::ScenarioElementId::from_raw(x(WorldOp::AttributeEffectFields, effect) as u64)
        .expect("live effect id");
    crate::scenario::store::with_effect_mut(eid, |ef| {
        let e = &mut ef.mFields;
        e.mPlayer = b as u32;
        e.mPlayerAttributeMode = 0;
        e.mPlayerAttributeAmount = c as u32;
    });
    x(WorldOp::EffectAdd, effect);
    x(WorldOp::EffectFree, effect);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake world: handles 100 (node), 200 (object), 300 (trigger), 500 (condition), 600 (unit); the
    /// statements in order.
    fn run(
        op: u32,
        a: i32,
        b: i32,
        answer: &dyn Fn(WorldOp, &[i64; 6]) -> Option<i64>,
    ) -> (Option<i64>, Vec<(WorldOp, i64)>) {
        let mut ops = Vec::new();
        let r = {
            let mut w = |op: WorldOp, v: [i64; 6]| -> i64 {
                ops.push((op, v[0]));
                answer(op, &v).unwrap_or(match op {
                    WorldOp::ReadTechNode => 100,
                    WorldOp::Object | WorldOp::FindObject => 200,
                    WorldOp::Trigger => 300,
                    WorldOp::Condition | WorldOp::FindCondition => 500,
                    WorldOp::ReadUnit => 600,
                    _ => 1,
                })
            };
            compose(&mut w, op, a, b)
        };
        (r, ops)
    }

    fn none(_: WorldOp, _: &[i64; 6]) -> Option<i64> {
        None
    }

    #[test]
    fn tech_reads() {
        assert_eq!(run(EE_SCENARIO_READ_TECH_NODE, 1, 7, &none).0, Some(3));
        assert_eq!(
            run(EE_SCENARIO_READ_TECH_NODE, 1, 7, &|op, _| (op == WorldOp::ReadTechNode).then_some(0)).0,
            Some(-1)
        );
        let (r, ops) =
            run(EE_SCENARIO_READ_TECH_AVAILABLE, 1, 7, &|op, _| (op == WorldOp::ReadNodeAvailable).then_some(0));
        assert_eq!(r, Some(0));
        let order: Vec<WorldOp> = ops.iter().map(|o| o.0).collect();
        assert_eq!(
            order,
            vec![
                WorldOp::ReadTechNode,
                WorldOp::NodeResearched,
                WorldOp::NodeSetResearched,
                WorldOp::ReadNodeAvailable,
                WorldOp::NodeSetResearched
            ]
        );
    }

    #[test]
    fn objects_triggers_conditions() {
        assert_eq!(
            run(EE_SCENARIO_READ_OBJECT, 2, 0, &|op, _| (op == WorldOp::ReadObjectEvaluate).then_some(4)).0,
            Some(4)
        );
        assert_eq!(run(EE_SCENARIO_READ_OBJECT, 2, 0, &|op, _| (op == WorldOp::Object).then_some(0)).0, Some(-1));
        assert_eq!(
            run(EE_SCENARIO_READ_TRIGGER, 2, 0, &|op, _| (op == WorldOp::ReadTriggerFired).then_some(0)).0,
            Some(2)
        );
        assert_eq!(run(EE_SCENARIO_READ_CONDITION, 2, 0, &|op, _| (op == WorldOp::Condition).then_some(0)).0, Some(-1));
        assert_eq!(run(EE_SCENARIO_READ_CONDITION + 1000, 0, 0, &none).0, None);
    }

    #[test]
    fn first_unit_type() {
        let (r, ops) = run(EE_SCENARIO_READ_OBJECT_FIRST_UNIT_TYPE, 2, 0, &|op, _| match op {
            WorldOp::ObjectFirstUnit => Some(55),
            WorldOp::UnitType => Some(17),
            _ => None,
        });
        assert_eq!(r, Some(17));
        assert!(ops.contains(&(WorldOp::ReadUnit, 55)));
        assert_eq!(ops[0], (WorldOp::Object, 2));
        let empty =
            run(EE_SCENARIO_READ_OBJECT_FIRST_UNIT_TYPE, 2, 0, &|op, _| (op == WorldOp::ObjectFirstUnit).then_some(-1));
        assert_eq!(empty.0, Some(-1));
        assert!(!empty.1.iter().any(|&(op, _)| op == WorldOp::ReadUnit));
    }

    #[test]
    fn tokens() {
        let (r, ops) = run(EE_SCENARIO_READ_TOKEN_OBJECT, 5, 1, &|op, _| match op {
            WorldOp::ObjectUnitCount => Some(3),
            _ => None,
        });
        assert_eq!(r, Some(3));
        assert!(ops.iter().any(|o| o.0 == WorldOp::ReadObjectEvaluate));
        assert_eq!(
            run(EE_SCENARIO_READ_TOKEN_OBJECT, 5, 1, &|op, _| (op == WorldOp::ObjectHasAttributeCheck).then_some(0)).0,
            Some(-1)
        );
        let (r, ops) = run(EE_SCENARIO_READ_TOKEN_VALUE, 5, 0, &|op, v| match op {
            WorldOp::ObjectAttribute => Some(12),
            WorldOp::ObjectUnitAttribute => Some(v[1] * 10 + v[2] + v[3]),
            _ => None,
        });
        assert_eq!(r, Some(120 + 1 + 600));
        assert_eq!(ops.last().unwrap().0, WorldOp::ObjectUnitAttribute);
        let cond = |op: WorldOp, _: &[i64; 6]| match op {
            WorldOp::ConditionType => Some(CONDITION_PLAYER_ATTRIBUTE),
            WorldOp::ConditionPlayer => Some(4),
            WorldOp::ConditionAttribute => Some(9),
            _ => None,
        };
        assert_eq!(run(EE_SCENARIO_READ_TOKEN_CONDITION, 5, 0, &cond).0, Some(4));
        assert_eq!(run(EE_SCENARIO_READ_TOKEN_CONDITION, 5, 1, &cond).0, Some(9));
        assert_eq!(run(EE_SCENARIO_READ_TOKEN_CONDITION, 5, 1, &none).0, Some(-1));
    }

    #[test]
    fn pending_population_copies_the_effect() {
        let eid = crate::scenario::store::new_element(crate::scenario::lists::EE_SCENARIO_LIST_EFFECTS).unwrap();
        crate::scenario::store::with_effect_mut(eid, |ef| ef.mFields.mPlayerAttributeMode = 3);
        let ep = eid.to_raw() as i64;
        let mut ops = Vec::new();
        let done = {
            let mut w = |op: WorldOp, v: [i64; 6]| -> i64 {
                ops.push((op, v[0]));
                match op {
                    WorldOp::EffectNew => ep,
                    WorldOp::AttributeEffectFields => ep,
                    _ => 0,
                }
            };
            assert!(!compose_write(&mut w, EE_SCENARIO_WRITE_PENDING_POPULATION + 1, 0, 0));
            compose_write(&mut w, EE_SCENARIO_WRITE_PENDING_POPULATION, 2, 150)
        };
        assert!(done);
        let e = crate::scenario::store::with_effect(eid, |ef| ef.mFields).unwrap();
        crate::scenario::store::remove_element(eid);
        assert_eq!((e.mPlayer, e.mPlayerAttributeMode, e.mPlayerAttributeAmount), (2, 0, 150));
        let order: Vec<WorldOp> = ops.iter().map(|o| o.0).collect();
        assert_eq!(
            order,
            vec![
                WorldOp::EffectNew,
                WorldOp::EffectCopy,
                WorldOp::AttributeEffectFields,
                WorldOp::EffectAdd,
                WorldOp::EffectFree
            ]
        );
    }
}
