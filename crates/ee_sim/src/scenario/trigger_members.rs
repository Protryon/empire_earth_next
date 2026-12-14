//! Typed trigger editing and evaluation over the scenario store.
//! All arena borrows end before condition callbacks or timed effects run.

use super::host::Host;
use super::store::{self, ScenarioStore};
use super::stream::EeScenarioEntry;
use super::trigger::{self, EeScenarioConditionEntry, EeScenarioEffectEntry, EeScenarioTriggerState};
use crate::ids::ScenarioElementId;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TriggerList {
    Conditions,
    Effects,
}
use TriggerList::*;

impl TriggerList {
    pub(super) fn from_slot(slot: u32) -> Self {
        if slot == 0 {
            Conditions
        } else {
            Effects
        }
    }
}

impl ScenarioStore {
    fn trigger(&self, id: ScenarioElementId) -> &super::elements::EESMTrigger {
        self.element(id).and_then(|e| e.as_trigger()).expect("live trigger")
    }
    fn trigger_mut(&mut self, id: ScenarioElementId) -> &mut super::elements::EESMTrigger {
        self.element_mut(id).and_then(|e| e.as_trigger_mut()).expect("live trigger")
    }

    pub(super) fn entry_count(&self, t: ScenarioElementId, k: TriggerList) -> usize {
        let tr = self.trigger(t);
        match k {
            Conditions => tr.mConditions.items.len(),
            Effects => tr.mEffects.items.len(),
        }
    }

    pub(super) fn trigger_entry(&self, t: ScenarioElementId, k: TriggerList, index: usize) -> EeScenarioEntry {
        let tr = self.trigger(t);
        match k {
            Conditions => {
                let c = self.cond_entry(tr.mConditions.items[index]).expect("live condition entry");
                EeScenarioEntry { first: c.mIsNot as u32, op: c.mOperator, value: c.mValue }
            }
            Effects => {
                let e = self.eff_entry(tr.mEffects.items[index]).expect("live effect entry");
                EeScenarioEntry { first: e.mDelay, op: e.mOperator, value: e.mEffectIndex }
            }
        }
    }

    pub fn set_trigger_condition(&mut self, t: ScenarioElementId, index: usize, is_not: bool, condition: u32) {
        let id = self.trigger(t).mConditions.items[index];
        let c = self.cond_entry_mut(id).expect("live condition entry");
        c.mIsNot = is_not;
        c.mValue = condition;
    }

    pub fn set_trigger_effect(&mut self, t: ScenarioElementId, index: usize, delay: u32, effect: u32) {
        let id = self.trigger(t).mEffects.items[index];
        let e = self.eff_entry_mut(id).expect("live effect entry");
        e.mDelay = delay;
        e.mEffectIndex = effect;
    }

    /// A nonterminal operator at the end adds the next blank wrapper.
    pub fn set_trigger_operator(&mut self, t: ScenarioElementId, k: TriggerList, index: usize, op: i32) {
        let append = op != 0 && self.entry_count(t, k).checked_sub(1) == Some(index);
        match k {
            Conditions => {
                if append {
                    let next = self.new_cond_entry();
                    self.trigger_mut(t).mConditions.items.push(next);
                }
                let id = self.trigger(t).mConditions.items[index];
                self.cond_entry_mut(id).expect("live condition entry").mOperator = op;
            }
            Effects => {
                if append {
                    let next = self.new_eff_entry();
                    self.trigger_mut(t).mEffects.items.push(next);
                }
                let id = self.trigger(t).mEffects.items[index];
                self.eff_entry_mut(id).expect("live effect entry").mOperator = op;
            }
        }
    }

    pub(super) fn put_trigger_entry(
        &mut self,
        t: ScenarioElementId,
        k: TriggerList,
        index: usize,
        entry: EeScenarioEntry,
    ) {
        match k {
            Conditions => self.set_trigger_condition(t, index, entry.first != 0, entry.value),
            Effects => self.set_trigger_effect(t, index, entry.first, entry.value),
        }
        self.set_trigger_operator(t, k, index, entry.op);
    }

    pub fn delete_trigger_entry(&mut self, t: ScenarioElementId, k: TriggerList, index: usize) {
        match k {
            Conditions => {
                let id = self.trigger(t).mConditions.items[index];
                self.remove_cond_entry(id);
                self.trigger_mut(t).mConditions.items.remove(index);
            }
            Effects => {
                let id = self.trigger(t).mEffects.items[index];
                self.remove_eff_entry(id);
                self.trigger_mut(t).mEffects.items.remove(index);
            }
        }
        if index == self.entry_count(t, k) {
            self.set_trigger_operator(t, k, index - 1, super::ids::EE_SCENARIO_SM_TRIGGER_OPERATOR_END);
        }
    }

    /// Preserve the destination's first wrappers and condition start time.
    pub fn copy_trigger(&mut self, to: ScenarioElementId, from: ScenarioElementId) {
        if let Some((dst, src)) = self.get2_mut(to, from) {
            let dst = dst.as_trigger_mut().unwrap();
            let src = src.as_trigger().unwrap();
            dst.mName.assign(&src.mName);
            dst.mText.assign(&src.mText);
        }
        for k in [Conditions, Effects] {
            while self.entry_count(to, k) > 1 {
                self.delete_trigger_entry(to, k, 1);
            }
            for i in 0..self.entry_count(from, k) {
                let entry = self.trigger_entry(from, k, i);
                self.put_trigger_entry(to, k, i, entry);
            }
        }
        let mut fields = self.trigger(from).mFields;
        let dst = self.trigger_mut(to);
        fields.mConditionStartTime = dst.mFields.mConditionStartTime;
        dst.mFields = fields;
    }
}

fn evaluate(
    host: &mut impl Host,
    t: ScenarioElementId,
    time: f32,
    cinematic: impl FnOnce() -> bool,
) -> Vec<trigger::EeScenarioTimedEffect> {
    let (mut state, conditions, effects) = store::with(|s| {
        let tr = s.trigger(t);
        let n = &tr.mFields;
        let state = EeScenarioTriggerState {
            is_on: n.mIsOn,
            has_fired: n.mHasFired,
            is_looping: n.mIsLooping,
            is_in_cinematic: n.mIsInCinematic,
            condition_duration: n.mConditionDuration,
            condition_start_time: n.mConditionStartTime,
        };
        let conditions = tr
            .mConditions
            .items
            .iter()
            .map(|id| {
                let c = s.cond_entry(*id).expect("live condition entry");
                EeScenarioConditionEntry { condition: c.mValue, op: c.mOperator, is_not: c.mIsNot }
            })
            .collect::<Vec<_>>();
        let effects = tr
            .mEffects
            .items
            .iter()
            .map(|id| {
                let e = s.eff_entry(*id).expect("live effect entry");
                EeScenarioEffectEntry { op: e.mOperator, delay: e.mDelay, effect: e.mEffectIndex }
            })
            .collect::<Vec<_>>();
        (state, conditions, effects)
    });
    let mut timed = Vec::new();
    trigger::evaluate(host, &mut state, cinematic(), &conditions, &effects, time, &mut timed);
    store::with_trigger_mut(t, |tr| {
        tr.mFields.mIsOn = state.is_on;
        tr.mFields.mHasFired = state.has_fired;
        tr.mFields.mConditionStartTime = state.condition_start_time as _;
    })
    .expect("live trigger");
    timed
}

#[cfg(not(test))]
pub(super) fn evaluate_trigger(host: &mut impl Host, t: ScenarioElementId, time: f32) {
    use super::entry::{element_record, EE_SCENARIO_EN_MANAGER};
    use crate::ids::ScenarioManagerId;
    for effect in evaluate(host, t, time, super::world_views::in_cinematic) {
        let m = element_record(EE_SCENARIO_EN_MANAGER, 0);
        let cinematic = store::with_trigger(t, |tr| tr.mFields.mIsInCinematic).unwrap_or(false);
        if let Some(mid) = ScenarioManagerId::from_raw(m) {
            store::with_manager_mut(mid, |mgr| mgr.timed.add(effect.effect as i32, effect.time, cinematic));
        }
    }
}

#[cfg(test)]
#[path = "trigger_members_tests.rs"]
mod tests;
