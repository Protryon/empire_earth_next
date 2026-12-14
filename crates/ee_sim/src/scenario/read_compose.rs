//! The scenario host's reads and the pending population write that were C++ statement sequences
//! (Scenario Manager/EEScenarioHost.cpp's `Read` and `Write`; the scenario editor lane's round 4): a tech node's
//! flags and availability, an object's evaluation, a trigger's flags, an object's first unit's
//! type, the message tokens' objects, values and conditions, another condition's evaluation, the population effect
//! kept pending. Composed here of single C++ statements (`EE_SCENARIO_RX_*`, `SMEReadWorld` in EEScenarioHost.cpp,
//! reached through the world channel, which takes the objects' handles), in the C++'s order.

use crate::scenario::ca_compose::{
    EE_SCENARIO_WK_EFFECT_ADD, EE_SCENARIO_WK_EFFECT_FIELDS, EE_SCENARIO_WK_EFFECT_FREE, EE_SCENARIO_WK_EFFECT_NEW,
};
use crate::scenario::host::ScenarioRead;
use crate::scenario::player::EE_SCENARIO_WRITE_PENDING_POPULATION;

/// Player a0's tech node a1 (`GetTechTree()->Get(a1)`); node a0's `mData->mMakesUnit`, `mIsResearched`,
/// `mIsResearched = a1 != 0`, `GetIsAvailable()`.
pub const EE_SCENARIO_RX_TECH_NODE: u32 = 770;
pub const EE_SCENARIO_RX_NODE_MAKES_UNIT: u32 = 771;
pub const EE_SCENARIO_RX_NODE_RESEARCHED: u32 = 772;
pub const EE_SCENARIO_RX_NODE_SET_RESEARCHED: u32 = 773;
pub const EE_SCENARIO_RX_NODE_AVAILABLE: u32 = 774;
/// The manager's `GetScenarioObject(a0)`, `FindObjectByID(a0)`; object a0's `Evaluate(0)`, `mHasAttributeCheck`,
/// `mUnits.size()`, `GetUnitAt(a1)`, `GetAttribute()`, `GetIsAttributePercent()`, `GetUnitAttribute(a1, a2 != 0,
/// unit a3, 0, 0)`.
pub const EE_SCENARIO_RX_OBJECT: u32 = 775;
pub const EE_SCENARIO_RX_FIND_OBJECT: u32 = 776;
pub const EE_SCENARIO_RX_OBJECT_EVALUATE: u32 = 777;
pub const EE_SCENARIO_RX_OBJECT_HAS_ATTRIBUTE_CHECK: u32 = 778;
pub const EE_SCENARIO_RX_OBJECT_UNIT_COUNT: u32 = 779;
pub const EE_SCENARIO_RX_OBJECT_UNIT_AT: u32 = 780;
pub const EE_SCENARIO_RX_OBJECT_ATTRIBUTE: u32 = 781;
pub const EE_SCENARIO_RX_OBJECT_ATTRIBUTE_PERCENT: u32 = 782;
pub const EE_SCENARIO_RX_OBJECT_UNIT_ATTRIBUTE: u32 = 783;
/// First unit id as an unsigned value, or -1 for an empty object.
pub const EE_SCENARIO_RX_OBJECT_FIRST_UNIT: u32 = 784;
/// `gWorld.GetUnit(a0)`; unit a0's `mUnitClass->GetUnitType()`.
pub const EE_SCENARIO_RX_UNIT: u32 = 788;
pub const EE_SCENARIO_RX_UNIT_TYPE: u32 = 789;
/// The manager's `GetTrigger(a0)`; trigger a0's `mHasFired`, `mIsOn`.
pub const EE_SCENARIO_RX_TRIGGER: u32 = 790;
pub const EE_SCENARIO_RX_TRIGGER_FIRED: u32 = 791;
pub const EE_SCENARIO_RX_TRIGGER_ON: u32 = 792;
/// The manager's `GetCondition(a0)`, `FindConditionByID(a0)`; condition a0's `Evaluate()`, `mType`, `mPlayer`,
/// `mAttribute`.
pub const EE_SCENARIO_RX_CONDITION: u32 = 795;
pub const EE_SCENARIO_RX_FIND_CONDITION: u32 = 796;
pub const EE_SCENARIO_RX_CONDITION_EVALUATE: u32 = 797;
pub const EE_SCENARIO_RX_CONDITION_TYPE: u32 = 798;
pub const EE_SCENARIO_RX_CONDITION_PLAYER: u32 = 799;
pub const EE_SCENARIO_RX_CONDITION_ATTRIBUTE: u32 = 800;
/// Effect a0's `Copy(*the context's effect)`.
pub const EE_SCENARIO_RX_EFFECT_COPY: u32 = 801;

/// `kSMConditionPlayerAttribute`
const CONDITION_PLAYER_ATTRIBUTE: i64 = 2;

/// The read `op` composed of the world channel's statements `w`, or `None` for the C++'s.
pub fn compose(w: &mut dyn FnMut(u32, [i64; 6]) -> i64, op: ScenarioRead) -> Option<i64> {
    let mut x = |op: u32, args: &[i64]| -> i64 {
        let mut v = [0i64; 6];
        v[..args.len()].copy_from_slice(args);
        w(op, v)
    };

    Some(match op {
        ScenarioRead::TechNode(a, b) => {
            let a = i64::from(a);
            let b = i64::from(b);
            let node = x(EE_SCENARIO_RX_TECH_NODE, &[a, b]);
            if node == 0 {
                -1
            } else {
                (x(EE_SCENARIO_RX_NODE_MAKES_UNIT, &[node]) != 0) as i64
                    | ((x(EE_SCENARIO_RX_NODE_RESEARCHED, &[node]) != 0) as i64) << 1
            }
        }
        ScenarioRead::TechAvailable(a, b) => {
            let a = i64::from(a);
            let b = i64::from(b);
            // available as if not researched: the flag dropped for the test and put back
            let node = x(EE_SCENARIO_RX_TECH_NODE, &[a, b]);
            let researched = x(EE_SCENARIO_RX_NODE_RESEARCHED, &[node]);
            x(EE_SCENARIO_RX_NODE_SET_RESEARCHED, &[node, 0]);
            let available = x(EE_SCENARIO_RX_NODE_AVAILABLE, &[node]);
            x(EE_SCENARIO_RX_NODE_SET_RESEARCHED, &[node, (researched != 0) as i64]);
            (available != 0) as i64
        }
        ScenarioRead::Object(a) => {
            let a = i64::from(a);
            let object = x(EE_SCENARIO_RX_OBJECT, &[a]);
            if object == 0 {
                -1
            } else {
                x(EE_SCENARIO_RX_OBJECT_EVALUATE, &[object])
            }
        }
        ScenarioRead::Trigger(a) => {
            let a = i64::from(a);
            let trigger = x(EE_SCENARIO_RX_TRIGGER, &[a]);
            if trigger == 0 {
                -1
            } else {
                (x(EE_SCENARIO_RX_TRIGGER_FIRED, &[trigger]) != 0) as i64
                    | ((x(EE_SCENARIO_RX_TRIGGER_ON, &[trigger]) != 0) as i64) << 1
            }
        }
        ScenarioRead::ObjectFirstUnitType(a) => {
            let a = i64::from(a);
            let object = x(EE_SCENARIO_RX_OBJECT, &[a]);
            let id = x(EE_SCENARIO_RX_OBJECT_FIRST_UNIT, &[object]);
            let unit = if id < 0 { 0 } else { x(EE_SCENARIO_RX_UNIT, &[id]) };
            if unit != 0 {
                x(EE_SCENARIO_RX_UNIT_TYPE, &[unit])
            } else {
                -1
            }
        }
        ScenarioRead::TokenObject(a, b) => {
            let a = i64::from(a);
            let b = i64::from(b);
            let object = x(EE_SCENARIO_RX_FIND_OBJECT, &[a]);
            if object == 0 || (b != 0 && x(EE_SCENARIO_RX_OBJECT_HAS_ATTRIBUTE_CHECK, &[object]) == 0) {
                return Some(-1);
            }
            x(EE_SCENARIO_RX_OBJECT_EVALUATE, &[object]);
            x(EE_SCENARIO_RX_OBJECT_UNIT_COUNT, &[object])
        }
        ScenarioRead::TokenValue(a) => {
            let a = i64::from(a);
            let object = x(EE_SCENARIO_RX_FIND_OBJECT, &[a]);
            let attribute = x(EE_SCENARIO_RX_OBJECT_ATTRIBUTE, &[object]);
            let percent = x(EE_SCENARIO_RX_OBJECT_ATTRIBUTE_PERCENT, &[object]);
            let id = x(EE_SCENARIO_RX_OBJECT_UNIT_AT, &[object, 0]);
            let unit = x(EE_SCENARIO_RX_UNIT, &[id]);
            x(EE_SCENARIO_RX_OBJECT_UNIT_ATTRIBUTE, &[object, attribute, percent, unit])
        }
        ScenarioRead::TokenCondition(a, b) => {
            let a = i64::from(a);
            let b = i64::from(b);
            let condition = x(EE_SCENARIO_RX_FIND_CONDITION, &[a]);
            if condition == 0 || x(EE_SCENARIO_RX_CONDITION_TYPE, &[condition]) != CONDITION_PLAYER_ATTRIBUTE {
                return Some(-1);
            }
            let field = if b == 0 { EE_SCENARIO_RX_CONDITION_PLAYER } else { EE_SCENARIO_RX_CONDITION_ATTRIBUTE };
            x(field, &[condition])
        }
        ScenarioRead::Condition(a) => {
            let a = i64::from(a);
            let condition = x(EE_SCENARIO_RX_CONDITION, &[a]);
            if condition == 0 {
                -1
            } else {
                x(EE_SCENARIO_RX_CONDITION_EVALUATE, &[condition])
            }
        }
        _ => return None,
    })
}

/// The write `op` composed (the pending population effect: a copy of the context's effect for player b, mode 0,
/// amount c, kept pending), or `false` for the C++'s.
pub fn compose_write(w: &mut dyn FnMut(u32, [i64; 6]) -> i64, op: u32, b: i64, c: i64) -> bool {
    if op != EE_SCENARIO_WRITE_PENDING_POPULATION {
        return false;
    }
    let mut x = |op: u32, a0: i64| w(op, [a0, 0, 0, 0, 0, 0]);
    let effect = x(EE_SCENARIO_WK_EFFECT_NEW, 0);
    x(EE_SCENARIO_RX_EFFECT_COPY, effect);
    let eid = crate::ids::ScenarioElementId::from_raw(x(EE_SCENARIO_WK_EFFECT_FIELDS, effect) as u64)
        .expect("live effect id");
    crate::scenario::store::with_effect_mut(eid, |ef| {
        let e = &mut ef.mFields;
        e.mPlayer = b as u32;
        e.mPlayerAttributeMode = 0;
        e.mPlayerAttributeAmount = c as u32;
    });
    x(EE_SCENARIO_WK_EFFECT_ADD, effect);
    x(EE_SCENARIO_WK_EFFECT_FREE, effect);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake world: handles 100 (node), 200 (object), 300 (trigger), 500 (condition), 600 (unit); the
    /// statements in order.
    fn run(op: ScenarioRead, answer: &dyn Fn(u32, &[i64; 6]) -> Option<i64>) -> (Option<i64>, Vec<(u32, i64)>) {
        let mut ops = Vec::new();
        let r = {
            let mut w = |op: u32, v: [i64; 6]| -> i64 {
                ops.push((op, v[0]));
                answer(op, &v).unwrap_or(match op {
                    EE_SCENARIO_RX_TECH_NODE => 100,
                    EE_SCENARIO_RX_OBJECT | EE_SCENARIO_RX_FIND_OBJECT => 200,
                    EE_SCENARIO_RX_TRIGGER => 300,
                    EE_SCENARIO_RX_CONDITION | EE_SCENARIO_RX_FIND_CONDITION => 500,
                    EE_SCENARIO_RX_UNIT => 600,
                    _ => 1,
                })
            };
            compose(&mut w, op)
        };
        (r, ops)
    }

    fn none(_: u32, _: &[i64; 6]) -> Option<i64> {
        None
    }

    #[test]
    fn tech_reads() {
        assert_eq!(run(ScenarioRead::TechNode(1, 7), &none).0, Some(3));
        assert_eq!(
            run(ScenarioRead::TechNode(1, 7), &|op, _| (op == EE_SCENARIO_RX_TECH_NODE).then_some(0)).0,
            Some(-1)
        );
        let (r, ops) =
            run(ScenarioRead::TechAvailable(1, 7), &|op, _| (op == EE_SCENARIO_RX_NODE_AVAILABLE).then_some(0));
        assert_eq!(r, Some(0));
        let order: Vec<u32> = ops.iter().map(|o| o.0).collect();
        assert_eq!(
            order,
            vec![
                EE_SCENARIO_RX_TECH_NODE,
                EE_SCENARIO_RX_NODE_RESEARCHED,
                EE_SCENARIO_RX_NODE_SET_RESEARCHED,
                EE_SCENARIO_RX_NODE_AVAILABLE,
                EE_SCENARIO_RX_NODE_SET_RESEARCHED
            ]
        );
    }

    #[test]
    fn objects_triggers_conditions() {
        assert_eq!(
            run(ScenarioRead::Object(2), &|op, _| (op == EE_SCENARIO_RX_OBJECT_EVALUATE).then_some(4)).0,
            Some(4)
        );
        assert_eq!(run(ScenarioRead::Object(2), &|op, _| (op == EE_SCENARIO_RX_OBJECT).then_some(0)).0, Some(-1));
        assert_eq!(
            run(ScenarioRead::Trigger(2), &|op, _| (op == EE_SCENARIO_RX_TRIGGER_FIRED).then_some(0)).0,
            Some(2)
        );
        assert_eq!(run(ScenarioRead::Condition(2), &|op, _| (op == EE_SCENARIO_RX_CONDITION).then_some(0)).0, Some(-1));
        assert_eq!(run(ScenarioRead::Difficulty, &none).0, None);
    }

    #[test]
    fn first_unit_type() {
        let (r, ops) = run(ScenarioRead::ObjectFirstUnitType(2), &|op, _| match op {
            EE_SCENARIO_RX_OBJECT_FIRST_UNIT => Some(55),
            EE_SCENARIO_RX_UNIT_TYPE => Some(17),
            _ => None,
        });
        assert_eq!(r, Some(17));
        assert!(ops.contains(&(EE_SCENARIO_RX_UNIT, 55)));
        assert_eq!(ops[0], (EE_SCENARIO_RX_OBJECT, 2));
        let empty =
            run(ScenarioRead::ObjectFirstUnitType(2), &|op, _| (op == EE_SCENARIO_RX_OBJECT_FIRST_UNIT).then_some(-1));
        assert_eq!(empty.0, Some(-1));
        assert!(!empty.1.iter().any(|&(op, _)| op == EE_SCENARIO_RX_UNIT));
    }

    #[test]
    fn tokens() {
        let (r, ops) = run(ScenarioRead::TokenObject(5, 1), &|op, _| match op {
            EE_SCENARIO_RX_OBJECT_UNIT_COUNT => Some(3),
            _ => None,
        });
        assert_eq!(r, Some(3));
        assert!(ops.iter().any(|o| o.0 == EE_SCENARIO_RX_OBJECT_EVALUATE));
        assert_eq!(
            run(ScenarioRead::TokenObject(5, 1), &|op, _| (op == EE_SCENARIO_RX_OBJECT_HAS_ATTRIBUTE_CHECK)
                .then_some(0))
            .0,
            Some(-1)
        );
        let (r, ops) = run(ScenarioRead::TokenValue(5), &|op, v| match op {
            EE_SCENARIO_RX_OBJECT_ATTRIBUTE => Some(12),
            EE_SCENARIO_RX_OBJECT_UNIT_ATTRIBUTE => Some(v[1] * 10 + v[2] + v[3]),
            _ => None,
        });
        assert_eq!(r, Some(120 + 1 + 600));
        assert_eq!(ops.last().unwrap().0, EE_SCENARIO_RX_OBJECT_UNIT_ATTRIBUTE);
        let cond = |op: u32, _: &[i64; 6]| match op {
            EE_SCENARIO_RX_CONDITION_TYPE => Some(CONDITION_PLAYER_ATTRIBUTE),
            EE_SCENARIO_RX_CONDITION_PLAYER => Some(4),
            EE_SCENARIO_RX_CONDITION_ATTRIBUTE => Some(9),
            _ => None,
        };
        assert_eq!(run(ScenarioRead::TokenCondition(5, 0), &cond).0, Some(4));
        assert_eq!(run(ScenarioRead::TokenCondition(5, 1), &cond).0, Some(9));
        assert_eq!(run(ScenarioRead::TokenCondition(5, 1), &none).0, Some(-1));
    }

    #[test]
    fn pending_population_copies_the_effect() {
        let eid = crate::scenario::store::new_element(crate::scenario::lists::EE_SCENARIO_LIST_EFFECTS).unwrap();
        crate::scenario::store::with_effect_mut(eid, |ef| ef.mFields.mPlayerAttributeMode = 3);
        let ep = eid.to_raw() as i64;
        let mut ops = Vec::new();
        let done = {
            let mut w = |op: u32, v: [i64; 6]| -> i64 {
                ops.push((op, v[0]));
                match op {
                    EE_SCENARIO_WK_EFFECT_NEW => ep,
                    EE_SCENARIO_WK_EFFECT_FIELDS => ep,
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
        let order: Vec<u32> = ops.iter().map(|o| o.0).collect();
        assert_eq!(
            order,
            vec![
                EE_SCENARIO_WK_EFFECT_NEW,
                EE_SCENARIO_RX_EFFECT_COPY,
                EE_SCENARIO_WK_EFFECT_FIELDS,
                EE_SCENARIO_WK_EFFECT_ADD,
                EE_SCENARIO_WK_EFFECT_FREE
            ]
        );
    }
}
