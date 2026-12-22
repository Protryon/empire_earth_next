//! A trigger's firing (`EESMTrigger::Evaluate`): its AND/OR chain of conditions (`EESMTConditionWrapper::Evaluate`),
//! the duration the chain must hold, and the effects it schedules (all, or one random OR-separated group), as
//! outputs the C++ applies (`AddTimedEffect` in order, the trigger's state).

use crate::scenario::ftol;
#[cfg(test)]
use crate::scenario::host::ScenarioRead;
#[cfg(test)]
use crate::scenario::host::*;

/// `kSMTriggerOperator*`.
pub const EE_SCENARIO_OPERATOR_END: i32 = 0;
pub const EE_SCENARIO_OPERATOR_AND: i32 = 1;
pub const EE_SCENARIO_OPERATOR_OR: i32 = 2;

/// One condition entry (`EESMTConditionWrapper`): the condition index, the operator after it, the negation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioConditionEntry {
    pub condition: u32,
    pub op: i32,
    pub is_not: bool,
}

/// One effect entry (`EESMTEffectWrapper`): the operator after it, the delay in seconds, the effect index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioEffectEntry {
    pub op: i32,
    pub delay: u32,
    pub effect: u32,
}

/// A trigger's state (in and out).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioTriggerState {
    pub is_on: bool,
    pub has_fired: bool,
    pub is_looping: bool,
    pub is_in_cinematic: bool,
    pub condition_duration: u32,
    pub condition_start_time: u32,
}

/// One timed effect the trigger schedules (`AddTimedEffect(effect, time, the trigger's cinematic flag)`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioTimedEffect {
    pub effect: u32,
    pub time: u32,
}

/// `EESMTConditionWrapper::Evaluate`: the entry's condition (negated if set); `next` whether the chain goes on (AND:
/// the result, OR: its negation, end: never; another operator leaves it).
#[cfg(test)]
pub fn entry<H: Host>(
    host: &mut H,
    e: &EeScenarioConditionEntry,
    next: &mut bool,
    sim_world: &mut crate::World,
) -> bool {
    let result = host.read(ScenarioRead::Condition(e.condition as i32), sim_world) == 1;
    combine(e, result, next)
}

fn combine(e: &EeScenarioConditionEntry, mut result: bool, next: &mut bool) -> bool {
    if e.is_not {
        result = !result;
    }
    match e.op {
        EE_SCENARIO_OPERATOR_OR => *next = !result,
        EE_SCENARIO_OPERATOR_AND => *next = result,
        EE_SCENARIO_OPERATOR_END => *next = false,
        _ => {}
    }
    result
}

/// `EESMTrigger::Evaluate(inTime)`: the new state, and the effects to schedule in order.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn evaluate<H: Host>(
    host: &mut H,
    state: &mut EeScenarioTriggerState,
    in_world_cinematic: bool,
    conditions: &[EeScenarioConditionEntry],
    effects: &[EeScenarioEffectEntry],
    time: f32,
    out: &mut Vec<EeScenarioTimedEffect>,
    sim_world: &mut crate::World,
) {
    let Some(mut chain) = Chain::start(state, in_world_cinematic) else { return };
    while let Some(index) = chain.next(conditions) {
        let value = host.read(ScenarioRead::Condition(index as i32), sim_world) == 1;
        chain.answer(conditions, value);
    }
    if chain.finish(state, time) {
        let last = last_group(effects);
        let chosen = if last > 0 { host.read(ScenarioRead::Random(0, last), sim_world) as i32 } else { 0 };
        schedule(effects, time, out, chosen);
    }
}

/// The wrapper position belongs to the original trigger snapshot, even
/// when evaluating one condition temporarily yields to gameplay.
pub(super) struct Chain {
    position: usize,
    result: bool,
}

impl Chain {
    pub(super) fn start(state: &EeScenarioTriggerState, cinematic: bool) -> Option<Self> {
        (state.is_on && (!cinematic || state.is_in_cinematic)).then_some(Self { position: 0, result: false })
    }

    pub(super) fn next(&self, entries: &[EeScenarioConditionEntry]) -> Option<u32> {
        entries.get(self.position).map(|entry| entry.condition)
    }

    pub(super) fn answer(&mut self, entries: &[EeScenarioConditionEntry], value: bool) {
        let entry = &entries[self.position];
        let mut next = true;
        self.result = combine(entry, value, &mut next);
        self.position += 1;
        if !next {
            // A false AND skips the OR wrapper too, then tries the next group.
            self.position = if entry.op == EE_SCENARIO_OPERATOR_AND {
                (self.position..entries.len())
                    .find(|&i| entries[i].op == EE_SCENARIO_OPERATOR_OR)
                    .map_or(entries.len(), |i| i + 1)
            } else {
                entries.len()
            };
        }
    }

    pub(super) fn finish(self, state: &mut EeScenarioTriggerState, time: f32) -> bool {
        if !self.result {
            state.condition_start_time = 0;
            return false;
        }
        if state.condition_duration != 0 {
            if state.condition_start_time == 0 {
                state.condition_start_time = ftol(time) as u32;
                return false;
            }
            if state.condition_duration as f32 > (time - state.condition_start_time as f32) * 0.001 {
                return false;
            }
        }
        state.has_fired = true;
        state.condition_start_time = 0;
        if !state.is_looping {
            state.is_on = false;
        }
        true
    }
}

pub(super) fn last_group(effects: &[EeScenarioEffectEntry]) -> i32 {
    effects.iter().filter(|e| e.op == EE_SCENARIO_OPERATOR_OR).count() as i32
}

pub(super) fn schedule(
    effects: &[EeScenarioEffectEntry],
    time: f32,
    out: &mut Vec<EeScenarioTimedEffect>,
    chosen: i32,
) {
    let mut group = 0i32;
    for e in effects {
        if group == chosen {
            out.push(EeScenarioTimedEffect { effect: e.effect, time: ftol(e.delay as f32 * 1000.0 + time) as u32 });
        }
        if e.op == EE_SCENARIO_OPERATOR_OR {
            group += 1;
        }
        if group > chosen {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Conditions by index with fixed results; a random stream; the reads in order.
    struct World {
        results: Vec<i64>,
        draws: Vec<i64>,
        log: Vec<ScenarioRead>,
    }

    impl Host for World {
        fn read(&mut self, op: ScenarioRead, _sim_world: &mut crate::World) -> i64 {
            self.log.push(op);
            match op {
                ScenarioRead::Condition(a) => *self.results.get(a as usize).unwrap_or(&-1),
                ScenarioRead::Random(_a, _b) => self.draws.remove(0),
                _ => panic!("unexpected read {op:?}"),
            }
        }
    }

    fn c(condition: u32, op: i32) -> EeScenarioConditionEntry {
        EeScenarioConditionEntry { condition, op, is_not: false }
    }

    fn e(op: i32, delay: u32, effect: u32) -> EeScenarioEffectEntry {
        EeScenarioEffectEntry { op, delay, effect }
    }

    fn on() -> EeScenarioTriggerState {
        EeScenarioTriggerState { is_on: true, ..EeScenarioTriggerState::default() }
    }

    fn evaluated(
        results: &[i64],
        conditions: &[EeScenarioConditionEntry],
        sim_world: &mut crate::World,
    ) -> (bool, Vec<i32>) {
        let mut w = World { results: results.to_vec(), draws: vec![], log: vec![] };
        let mut s = on();
        let mut out = vec![];
        evaluate(&mut w, &mut s, false, conditions, &[e(0, 0, 4)], 1000.0, &mut out, sim_world);
        (
            s.has_fired,
            w.log
                .iter()
                .map(|r| match *r {
                    ScenarioRead::Condition(i) | ScenarioRead::Random(i, _) => i,
                    _ => unreachable!(),
                })
                .collect(),
        )
    }

    #[test]
    fn the_chain_skips_a_false_and_group_to_after_the_next_or() {
        let sim_world = &mut crate::World::new();
        // (0 AND 1) OR (2 AND 3) END: 0 false skips to after entry 1 (the OR), so 2 and 3 decide
        let chain = [c(0, 1), c(1, 2), c(2, 1), c(3, 0)];
        assert_eq!(evaluated(&[0, 1, 1, 1], &chain, sim_world), (true, vec![0, 2, 3]));
        assert_eq!(evaluated(&[0, 1, 1, 0], &chain, sim_world), (false, vec![0, 2, 3]));
        // a true OR entry ends the chain at once
        assert_eq!(evaluated(&[1, 1, 0, 0], &chain, sim_world), (true, vec![0, 1]));
        // a false AND without an OR after it ends the chain false
        let all = [c(0, 1), c(1, 1), c(2, 0)];
        assert_eq!(evaluated(&[1, 0, 1], &all, sim_world), (false, vec![0, 1]));
        // a missing condition is false; a negated one true
        let mut not = c(9, 0);
        not.is_not = true;
        assert_eq!(evaluated(&[], &[not], sim_world), (true, vec![9]));
    }

    #[test]
    fn an_unknown_operator_leaves_the_chain_going() {
        let sim_world = &mut crate::World::new();
        assert_eq!(evaluated(&[0, 1], &[c(0, 7), c(1, 0)], sim_world), (true, vec![0, 1]));
    }

    #[test]
    fn the_duration_starts_then_waits_then_fires() {
        let sim_world = &mut crate::World::new();
        let mut w = World { results: vec![1], draws: vec![], log: vec![] };
        let mut s = on();
        s.condition_duration = 2;
        let mut out = vec![];
        let chain = [c(0, 0)];
        let fx = [e(0, 3, 5)];
        evaluate(&mut w, &mut s, false, &chain, &fx, 1500.7, &mut out, sim_world);
        assert_eq!((s.condition_start_time, s.has_fired, out.len()), (1500, false, 0));
        evaluate(&mut w, &mut s, false, &chain, &fx, 3499.0, &mut out, sim_world);
        assert_eq!((s.has_fired, out.len()), (false, 0));
        evaluate(&mut w, &mut s, false, &chain, &fx, 3500.0, &mut out, sim_world);
        assert_eq!((s.has_fired, s.is_on, s.condition_start_time), (true, false, 0));
        assert_eq!(out, vec![EeScenarioTimedEffect { effect: 5, time: 6500 }]);
        // a false chain clears the start time; an off trigger reads nothing
        let mut s = on();
        s.condition_start_time = 77;
        let mut w = World { results: vec![0], draws: vec![], log: vec![] };
        evaluate(&mut w, &mut s, false, &chain, &fx, 0.0, &mut out, sim_world);
        assert_eq!(s.condition_start_time, 0);
        s.is_on = false;
        evaluate(&mut w, &mut s, false, &chain, &fx, 0.0, &mut out, sim_world);
        assert_eq!(w.log.len(), 1);
        // a cinematic skips the triggers outside it
        s.is_on = true;
        evaluate(&mut w, &mut s, true, &chain, &fx, 0.0, &mut out, sim_world);
        assert_eq!(w.log.len(), 1);
    }

    #[test]
    fn or_groups_of_effects_take_one_random_group() {
        let sim_world = &mut crate::World::new();
        let fx = [e(1, 0, 1), e(2, 0, 2), e(1, 1, 3), e(2, 0, 4), e(0, 2, 5)];
        for (draw, want) in [(0, vec![1, 2]), (1, vec![3, 4]), (2, vec![5])] {
            let mut w = World { results: vec![1], draws: vec![draw], log: vec![] };
            let mut s = on();
            s.is_looping = true;
            let mut out = vec![];
            evaluate(&mut w, &mut s, false, &[c(0, 0)], &fx, 10.0, &mut out, sim_world);
            assert_eq!(out.iter().map(|t| t.effect).collect::<Vec<_>>(), want);
            assert_eq!(w.log.last(), Some(&ScenarioRead::Random(0, 2)));
            assert!(s.is_on && s.has_fired);
        }
        // a draw past the groups schedules nothing (the original's inclusive range)
        let mut w = World { results: vec![1], draws: vec![3], log: vec![] };
        let mut out = vec![];
        evaluate(&mut w, &mut on(), false, &[c(0, 0)], &fx, 10.0, &mut out, sim_world);
        assert!(out.is_empty());
    }
}
