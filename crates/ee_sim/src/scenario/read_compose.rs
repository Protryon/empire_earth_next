//! Compose scenario reads and pending population writes. Object and
//! condition evaluation can reenter the simulation, so preserve the
//! order of field reads, updates and restoration.

use crate::scenario::host::ScenarioRead;

use crate::scenario::world_route::WorldOp;

/// `kSMConditionPlayerAttribute`
const CONDITION_PLAYER_ATTRIBUTE: i64 = 2;

/// The read `op` composed of the world channel's statements `w`, or `None` for the C++'s.
pub fn compose(w: &mut dyn FnMut(WorldOp) -> i64, op: ScenarioRead) -> Option<i64> {
    let x = w;

    Some(match op {
        ScenarioRead::TechNode(a, b) => {
            let node = x(WorldOp::ReadTechNode(a, b)) as u64;
            if node == 0 {
                -1
            } else {
                (x(WorldOp::NodeMakesUnit(node)) != 0) as i64 | ((x(WorldOp::NodeResearched(node)) != 0) as i64) << 1
            }
        }
        ScenarioRead::TechAvailable(a, b) => {
            // available as if not researched: the flag dropped for the test and put back
            let node = x(WorldOp::ReadTechNode(a, b)) as u64;
            let researched = x(WorldOp::NodeResearched(node));
            x(WorldOp::NodeSetResearched(node, false));
            let available = x(WorldOp::ReadNodeAvailable(node));
            x(WorldOp::NodeSetResearched(node, researched != 0));
            (available != 0) as i64
        }
        ScenarioRead::Object(a) => {
            let object = x(WorldOp::Object(a)) as u64;
            if object == 0 {
                -1
            } else {
                x(WorldOp::ReadObjectEvaluate(object))
            }
        }
        ScenarioRead::Trigger(a) => {
            let trigger = x(WorldOp::Trigger(a)) as u64;
            if trigger == 0 {
                -1
            } else {
                (x(WorldOp::ReadTriggerFired(trigger)) != 0) as i64
                    | ((x(WorldOp::ReadTriggerOn(trigger)) != 0) as i64) << 1
            }
        }
        ScenarioRead::ObjectFirstUnitType(a) => {
            let object = x(WorldOp::Object(a)) as u64;
            let id = x(WorldOp::ObjectFirstUnit(object));
            let unit = if id < 0 { 0 } else { x(WorldOp::ReadUnit(id as u32)) as u64 };
            if unit != 0 {
                x(WorldOp::UnitType(unit))
            } else {
                -1
            }
        }
        ScenarioRead::TokenObject(a, b) => {
            let object = x(WorldOp::FindObject(a)) as u64;
            if object == 0 || (b != 0 && x(WorldOp::ObjectHasAttributeCheck(object)) == 0) {
                return Some(-1);
            }
            x(WorldOp::ReadObjectEvaluate(object));
            x(WorldOp::ObjectUnitCount(object))
        }
        ScenarioRead::TokenValue(a) => {
            let object = x(WorldOp::FindObject(a)) as u64;
            let attribute = x(WorldOp::ObjectAttribute(object));
            let percent = x(WorldOp::ObjectAttributePercent(object));
            let id = x(WorldOp::ObjectUnitAt(object, 0));
            let unit = x(WorldOp::ReadUnit(id as u32)) as u64;
            x(WorldOp::ObjectUnitAttribute(attribute as u32, percent != 0, unit))
        }
        ScenarioRead::TokenCondition(a, b) => {
            let condition = x(WorldOp::FindCondition(a)) as u64;
            if condition == 0 || x(WorldOp::ConditionType(condition)) != CONDITION_PLAYER_ATTRIBUTE {
                return Some(-1);
            }
            let field = if b == 0 { WorldOp::ConditionPlayer } else { WorldOp::ConditionAttribute };
            x(field(condition))
        }
        ScenarioRead::Condition(a) => {
            let condition = x(WorldOp::Condition(a)) as u64;
            if condition == 0 {
                -1
            } else {
                x(WorldOp::ConditionEvaluate(condition))
            }
        }
        _ => return None,
    })
}

/// Queue a copy of the effect so a saved game replays the new population cap.
pub fn pending_population(w: &mut dyn FnMut(WorldOp) -> i64, player: u32, amount: u32) {
    let effect = w(WorldOp::EffectNew) as u64;
    w(WorldOp::EffectCopy(effect));
    let eid = crate::ids::ScenarioElementId::from_raw(w(WorldOp::AttributeEffectFields(effect)) as u64)
        .expect("live effect id");
    crate::scenario::store::with_effect_mut(eid, |ef| {
        let e = &mut ef.mFields;
        e.mPlayer = player;
        e.mPlayerAttributeMode = 0;
        e.mPlayerAttributeAmount = amount;
    });
    w(WorldOp::EffectAdd(effect));
    w(WorldOp::EffectFree(effect));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::world_route::Trace;

    /// A fake world: handles 100 (node), 200 (object), 300 (trigger), 500 (condition), 600 (unit); the
    /// statements in order.
    fn run(op: ScenarioRead, answer: &dyn Fn(Trace, &[i64; 6]) -> Option<i64>) -> (Option<i64>, Vec<(Trace, i64)>) {
        let mut ops = Vec::new();
        let r = {
            let mut w = |request: WorldOp| -> i64 {
                let (op, v) = request.trace();
                ops.push((op, v[0]));
                answer(op, &v).unwrap_or(match op {
                    Trace::ReadTechNode => 100,
                    Trace::Object | Trace::FindObject => 200,
                    Trace::Trigger => 300,
                    Trace::Condition | Trace::FindCondition => 500,
                    Trace::ReadUnit => 600,
                    _ => 1,
                })
            };
            compose(&mut w, op)
        };
        (r, ops)
    }

    fn none(_: Trace, _: &[i64; 6]) -> Option<i64> {
        None
    }

    #[test]
    fn tech_reads() {
        assert_eq!(run(ScenarioRead::TechNode(1, 7), &none).0, Some(3));
        assert_eq!(run(ScenarioRead::TechNode(1, 7), &|op, _| (op == Trace::ReadTechNode).then_some(0)).0, Some(-1));
        let (r, ops) = run(ScenarioRead::TechAvailable(1, 7), &|op, _| (op == Trace::ReadNodeAvailable).then_some(0));
        assert_eq!(r, Some(0));
        let order: Vec<Trace> = ops.iter().map(|o| o.0).collect();
        assert_eq!(
            order,
            vec![
                Trace::ReadTechNode,
                Trace::NodeResearched,
                Trace::NodeSetResearched,
                Trace::ReadNodeAvailable,
                Trace::NodeSetResearched
            ]
        );
    }

    #[test]
    fn availability_restores_the_original_research_flag() {
        for researched in [false, true] {
            let mut state = researched;
            let mut world = |request| match request {
                WorldOp::ReadTechNode(0, -1) => -2,
                WorldOp::NodeResearched(node) if node == u64::MAX - 1 => i64::from(state),
                WorldOp::NodeSetResearched(node, value) if node == u64::MAX - 1 => {
                    state = value;
                    0
                }
                WorldOp::ReadNodeAvailable(node) if node == u64::MAX - 1 => i64::from(!state),
                unexpected => panic!("unexpected request {unexpected:?}"),
            };
            assert_eq!(compose(&mut world, ScenarioRead::TechAvailable(0, -1)), Some(1));
            assert_eq!(state, researched);
        }
    }

    #[test]
    fn objects_triggers_conditions() {
        assert_eq!(run(ScenarioRead::Object(2), &|op, _| (op == Trace::ReadObjectEvaluate).then_some(4)).0, Some(4));
        assert_eq!(run(ScenarioRead::Object(2), &|op, _| (op == Trace::Object).then_some(0)).0, Some(-1));
        assert_eq!(run(ScenarioRead::Trigger(2), &|op, _| (op == Trace::ReadTriggerFired).then_some(0)).0, Some(2));
        assert_eq!(run(ScenarioRead::Condition(2), &|op, _| (op == Trace::Condition).then_some(0)).0, Some(-1));
        assert_eq!(run(ScenarioRead::Difficulty, &none).0, None);
    }

    #[test]
    fn first_unit_type() {
        let (r, ops) = run(ScenarioRead::ObjectFirstUnitType(2), &|op, _| match op {
            Trace::ObjectFirstUnit => Some(55),
            Trace::UnitType => Some(17),
            _ => None,
        });
        assert_eq!(r, Some(17));
        assert!(ops.contains(&(Trace::ReadUnit, 55)));
        assert_eq!(ops[0], (Trace::Object, 2));
        let empty = run(ScenarioRead::ObjectFirstUnitType(2), &|op, _| (op == Trace::ObjectFirstUnit).then_some(-1));
        assert_eq!(empty.0, Some(-1));
        assert!(!empty.1.iter().any(|&(op, _)| op == Trace::ReadUnit));
    }

    #[test]
    fn tokens() {
        let (r, ops) = run(ScenarioRead::TokenObject(5, 1), &|op, _| match op {
            Trace::ObjectUnitCount => Some(3),
            _ => None,
        });
        assert_eq!(r, Some(3));
        assert!(ops.iter().any(|o| o.0 == Trace::ReadObjectEvaluate));
        assert_eq!(
            run(ScenarioRead::TokenObject(5, 1), &|op, _| (op == Trace::ObjectHasAttributeCheck).then_some(0)).0,
            Some(-1)
        );
        let (r, ops) = run(ScenarioRead::TokenValue(5), &|op, v| match op {
            Trace::ObjectAttribute => Some(12),
            Trace::ObjectUnitAttribute => Some(v[0] * 10 + v[1] + v[2]),
            _ => None,
        });
        assert_eq!(r, Some(120 + 1 + 600));
        assert_eq!(ops.last().unwrap().0, Trace::ObjectUnitAttribute);
        let cond = |op: Trace, _: &[i64; 6]| match op {
            Trace::ConditionType => Some(CONDITION_PLAYER_ATTRIBUTE),
            Trace::ConditionPlayer => Some(4),
            Trace::ConditionAttribute => Some(9),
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
        {
            let mut w = |request: WorldOp| -> i64 {
                let (op, v) = request.trace();
                ops.push((op, v[0]));
                match op {
                    Trace::EffectNew => ep,
                    Trace::AttributeEffectFields => ep,
                    _ => 0,
                }
            };
            pending_population(&mut w, 2, 150);
        }
        let e = crate::scenario::store::with_effect(eid, |ef| ef.mFields).unwrap();
        crate::scenario::store::remove_element(eid);
        assert_eq!((e.mPlayer, e.mPlayerAttributeMode, e.mPlayerAttributeAmount), (2, 0, 150));
        let order: Vec<Trace> = ops.iter().map(|o| o.0).collect();
        assert_eq!(
            order,
            vec![
                Trace::EffectNew,
                Trace::EffectCopy,
                Trace::AttributeEffectFields,
                Trace::EffectAdd,
                Trace::EffectFree
            ]
        );
    }
}
