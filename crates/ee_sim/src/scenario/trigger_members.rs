//! Typed trigger editing and evaluation over the scenario store.
//! All arena borrows end before condition callbacks or timed effects run.

#[cfg(test)]
use super::host::Host;
#[cfg(not(test))]
use super::kinds::PlayerValue;
use super::kinds::{ConditionKind, Join};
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

/// The two fields a trigger row edits together. Delay is in seconds.
/// The next operator belongs to the chain and survives this edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TriggerEffect {
    pub delay: u32,
    pub effect: u32,
}

impl ScenarioStore {
    fn trigger(&self, id: ScenarioElementId) -> &super::elements::EESMTrigger {
        self.element(id).and_then(|e| e.as_trigger()).expect("live trigger")
    }
    fn trigger_mut(&mut self, id: ScenarioElementId) -> &mut super::elements::EESMTrigger {
        self.element_mut(id).and_then(|e| e.as_trigger_mut()).expect("live trigger")
    }

    /// A row can disappear between displaying the trigger and committing
    /// a form event. Resolve both the generation and the current row.
    pub fn trigger_entries_at(
        &mut self,
        id: ScenarioElementId,
        list: TriggerList,
        index: usize,
    ) -> Option<store::TriggerEntries<'_>> {
        self.try_trigger_entries(id).filter(|rows| index < rows.len(list))
    }

    pub(super) fn entry_count(&self, t: ScenarioElementId, k: TriggerList) -> usize {
        let tr = self.trigger(t);
        match k {
            Conditions => tr.conditions.items.len(),
            Effects => tr.effects.items.len(),
        }
    }

    pub(super) fn trigger_entry(&self, t: ScenarioElementId, k: TriggerList, index: usize) -> EeScenarioEntry {
        let tr = self.trigger(t);
        match k {
            Conditions => {
                let c = self.cond_entry(tr.conditions.items[index]).expect("live condition entry");
                EeScenarioEntry { first: c.is_not as u32, op: c.operator.code(), value: c.value }
            }
            Effects => {
                let e = self.eff_entry(tr.effects.items[index]).expect("live effect entry");
                EeScenarioEntry { first: e.delay, op: e.operator.code(), value: e.effect_index }
            }
        }
    }
}

impl store::TriggerEntries<'_> {
    fn len(&self, kind: TriggerList) -> usize {
        match kind {
            Conditions => self.trigger.conditions.items.len(),
            Effects => self.trigger.effects.items.len(),
        }
    }

    pub fn set_condition(&mut self, index: usize, is_not: bool, condition: u32) {
        let id = self.trigger.conditions.items[index];
        let c = self.conditions.get_mut(id).expect("live condition entry");
        c.is_not = is_not;
        c.value = condition;
    }

    pub fn set_effect(&mut self, index: usize, TriggerEffect { delay, effect }: TriggerEffect) {
        let id = self.trigger.effects.items[index];
        let e = self.effects.get_mut(id).expect("live effect entry");
        e.delay = delay;
        e.effect_index = effect;
    }

    /// A nonterminal operator at the end adds the next blank wrapper.
    pub fn set_operator(&mut self, k: TriggerList, index: usize, op: Join) {
        let append = op != Join::End && self.len(k).checked_sub(1) == Some(index);
        match k {
            Conditions => {
                if append {
                    let next = self.conditions.insert(Default::default());
                    self.trigger.conditions.items.push(next);
                }
                let id = self.trigger.conditions.items[index];
                self.conditions.get_mut(id).expect("live condition entry").operator = op;
            }
            Effects => {
                if append {
                    let next = self.effects.insert(Default::default());
                    self.trigger.effects.items.push(next);
                }
                let id = self.trigger.effects.items[index];
                self.effects.get_mut(id).expect("live effect entry").operator = op;
            }
        }
    }

    pub(super) fn put(&mut self, k: TriggerList, index: usize, entry: EeScenarioEntry) {
        match k {
            Conditions => self.set_condition(index, entry.first != 0, entry.value),
            Effects => self.set_effect(index, TriggerEffect { delay: entry.first, effect: entry.value }),
        }
        self.set_operator(k, index, Join::from_code(entry.op));
    }

    /// Each chain keeps at least one entry, including a new blank trigger.
    pub fn delete(&mut self, k: TriggerList, index: usize) -> bool {
        let len = self.len(k);
        if len <= 1 || index >= len {
            return false;
        }
        match k {
            Conditions => {
                let id = self.trigger.conditions.items[index];
                self.conditions.remove(id);
                self.trigger.conditions.items.remove(index);
            }
            Effects => {
                let id = self.trigger.effects.items[index];
                self.effects.remove(id);
                self.trigger.effects.items.remove(index);
            }
        }
        if index == len - 1 {
            self.set_operator(k, index - 1, Join::End);
        }
        true
    }
}

impl ScenarioStore {
    /// Preserve the destination's first wrappers and condition start time.
    pub fn copy_trigger(&mut self, to: ScenarioElementId, from: ScenarioElementId) {
        if let Some((dst, src)) = self.get2_mut(to, from) {
            let dst = dst.as_trigger_mut().unwrap();
            let src = src.as_trigger().unwrap();
            dst.name.assign(&src.name);
            dst.text.assign(&src.text);
        }
        for k in [Conditions, Effects] {
            while self.entry_count(to, k) > 1 {
                self.trigger_entries(to).delete(k, 1);
            }
            for i in 0..self.entry_count(from, k) {
                let entry = self.trigger_entry(from, k, i);
                self.trigger_entries(to).put(k, i, entry);
            }
        }
        let mut fields = self.trigger(from).fields;
        let dst = self.trigger_mut(to);
        fields.condition_start_time = dst.fields.condition_start_time;
        dst.fields = fields;
    }
}

/// Owned entries selected by the scheduler. A condition can change the
/// trigger while running, but it cannot retroactively change this chain.
#[derive(Debug, PartialEq)]
pub(super) struct Evaluation {
    state: EeScenarioTriggerState,
    conditions: Vec<EeScenarioConditionEntry>,
    effects: Vec<EeScenarioEffectEntry>,
}

pub(super) struct Outcome {
    state: EeScenarioTriggerState,
    pub(super) timed: Vec<trigger::EeScenarioTimedEffect>,
}

impl Evaluation {
    pub(super) fn read(s: &ScenarioStore, t: ScenarioElementId) -> Self {
        let tr = s.trigger(t);
        let n = &tr.fields;
        let state = EeScenarioTriggerState {
            is_on: n.is_on,
            has_fired: n.has_fired,
            is_looping: n.is_looping,
            is_in_cinematic: n.is_in_cinematic,
            condition_duration: n.condition_duration,
            condition_start_time: n.condition_start_time,
        };
        let conditions = tr
            .conditions
            .items
            .iter()
            .map(|id| {
                let c = s.cond_entry(*id).expect("live condition entry");
                EeScenarioConditionEntry { condition: c.value, op: c.operator, is_not: c.is_not }
            })
            .collect::<Vec<_>>();
        let effects = tr
            .effects
            .items
            .iter()
            .map(|id| {
                let e = s.eff_entry(*id).expect("live effect entry");
                EeScenarioEffectEntry { op: e.operator, delay: e.delay, effect: e.effect_index }
            })
            .collect::<Vec<_>>();
        Self { state, conditions, effects }
    }

    #[cfg(test)]
    pub(super) fn evaluate(
        mut self,
        host: &mut impl Host,
        time: f32,
        cinematic: bool,
        sim_world: &mut crate::World,
    ) -> Outcome {
        let mut timed = Vec::new();
        trigger::evaluate(
            host,
            &mut self.state,
            cinematic,
            &self.conditions,
            &self.effects,
            time,
            &mut timed,
            sim_world,
        );
        Outcome { state: self.state, timed }
    }
}

impl Outcome {
    /// Write only the fields owned by Evaluate. Queued effects use the
    /// post-callback cinematic flag and the currently published manager.
    pub(super) fn commit(
        self,
        store: &mut ScenarioStore,
        id: ScenarioElementId,
        manager: Option<crate::ids::ScenarioManagerId>,
    ) {
        let fields = &mut store.trigger_mut(id).fields;
        fields.is_on = self.state.is_on;
        fields.has_fired = self.state.has_fired;
        fields.condition_start_time = self.state.condition_start_time;
        let cinematic = fields.is_in_cinematic;
        if let Some(mgr) = manager.and_then(|id| store.manager_mut(id)) {
            for effect in self.timed {
                mgr.timed.add(effect.effect as i32, effect.time, cinematic);
            }
        }
    }
}

/// Inputs supplied by the caller for one trigger in a standalone scenario.
/// The manager's simulation clock supplies elapsed time in milliseconds.
#[derive(Clone, Copy, Debug)]
pub struct OfflineTrigger {
    pub manager: crate::ids::ScenarioManagerId,
    pub difficulty: i32,
    pub time_of_day: f32,
    pub cinematic: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerError {
    MissingSession,
    MissingManager,
    MissingTrigger,
    UnsupportedCondition { index: u32, kind: Option<ConditionKind> },
}

// Parent selection and proximity both evaluate other objects. Validate
// dependencies before rebuilding any lists. Only an edge to an active
// ancestor is a cycle, two checks may legitimately share the same target.
#[cfg(not(test))]
pub(super) fn supported_object(
    lists: &store::ScenarioLists<'_>,
    geography: &super::area::Geography<'_, '_>,
    index: u32,
) -> bool {
    enum Visit {
        Enter(u32),
        Leave(u32),
    }
    let mut pending = Vec::new();
    let mut visited = std::collections::BTreeMap::new();
    let mut next = Some(Visit::Enter(index));
    while let Some(visit) = next.take().or_else(|| pending.pop()) {
        let index = match visit {
            Visit::Leave(id) => {
                visited.insert(id, true);
                continue;
            }
            Visit::Enter(id) => id,
        };
        if let Some(&done) = visited.get(&index) {
            if done {
                continue;
            }
            return false;
        }
        let Some(object) = lists.object(index as usize) else { continue };
        let f = &object.fields;
        if f.visible_by_check != 0 && !geography.has_map() {
            return false;
        }
        if f.in_area_check != 0
            && lists.area(f.area as usize).is_some_and(|area| {
                let a = &area.fields;
                a.select_mode == 1 && !a.is_unset() && !a.is_off_map()
            })
            && !geography.has_continents()
        {
            return false;
        }
        let parent = !f.is_select_on_map && (f.is_dynamic || object.units.items.is_empty()) && f.parent != 0;
        if !parent && f.near_check == 0 {
            continue;
        }
        visited.insert(index, false);
        pending.push(Visit::Leave(index));
        if f.near_check != 0 {
            pending.push(Visit::Enter(f.near_object));
        }
        if parent {
            if lists.object(f.parent as usize).is_none() {
                return false;
            }
            pending.push(Visit::Enter(f.parent));
        }
    }
    true
}

#[cfg(not(test))]
impl OfflineTrigger {
    /// Evaluate one trigger in list order and append its timed effects. Returns
    /// whether this evaluation fired. The caller advances the manager clock
    /// and runs due effects separately. An unsupported condition stops this
    /// trigger before committing state or drawing an effect group.
    pub fn evaluate(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        index: usize,
        sim_world: &mut crate::World,
    ) -> Result<bool, TriggerError> {
        self.evaluate_with_inputs(owner, index, Default::default(), sim_world)
    }

    /// Use the session's A* manager for continent area checks without
    /// installing an address in the world. Sparse tables reference areas
    /// in this same world. Recursive object checks share this record.
    pub fn evaluate_with_continents(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        index: usize,
        continents: &crate::astar::cm::EeAStarCmRecord,
        sim_world: &mut crate::World,
    ) -> Result<bool, TriggerError> {
        self.evaluate_with_inputs(
            owner,
            index,
            super::round::OfflineInputs { continents: Some(continents), ..Default::default() },
            sim_world,
        )
    }

    /// Evaluate a trigger against the current installed seats with explicit match rules.
    pub fn evaluate_with_inputs(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        index: usize,
        inputs: super::round::OfflineInputs<'_>,
        sim_world: &mut crate::World,
    ) -> Result<bool, TriggerError> {
        use super::round::{OfflineRun, RoundError};
        match OfflineRun::Trigger(self, index).drive(owner, inputs, sim_world) {
            Ok(super::round::Completed::Trigger(fired)) => Ok(fired),
            Err(RoundError::MissingSession) => Err(TriggerError::MissingSession),
            Err(RoundError::Trigger(error)) => Err(error),
            _ => unreachable!("a single trigger cannot advance the round"),
        }
    }

    pub(super) fn start(self, world: &crate::World, index: usize) -> Result<OfflineCheck, TriggerError> {
        use super::lists::ScenarioElementKind::Triggers;
        let store = world.scenario();
        let lists = store::ScenarioLists::new(store, Some(self.manager));
        let time = lists.manager().ok_or(TriggerError::MissingManager)?.fields.time;
        let id = *lists.list(Triggers).get(index).ok_or(TriggerError::MissingTrigger)?;
        lists.trigger(index).ok_or(TriggerError::MissingTrigger)?;
        let input = Evaluation::read(store, id);
        Ok(OfflineCheck { trigger: self, index, id, check: TriggerCheck::new(input, time, self.cinematic) })
    }
}

#[cfg(not(test))]
pub(super) struct OfflineCheck {
    trigger: OfflineTrigger,
    index: usize,
    id: ScenarioElementId,
    check: TriggerCheck,
}

#[derive(Debug, PartialEq)]
pub(super) enum TriggerCall {
    Condition { id: ScenarioElementId, seed: Option<u32>, check: super::condition::Evaluation },
    Draw(i32),
}

/// Keep the selected wrappers and timestamp across callbacks. Both schedulers
/// resolve the next condition against the current manager after a callback.
pub(super) struct TriggerCheck {
    time: f32,
    input: Evaluation,
    chain: Option<trigger::Chain>,
    fired: bool,
    chosen: i32,
}

impl TriggerCheck {
    pub(super) fn new(input: Evaluation, time: f32, cinematic: bool) -> Self {
        let chain = trigger::Chain::start(&input.state, cinematic);
        Self { time, input, chain, fired: false, chosen: 0 }
    }

    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        scene: super::world_views::ScenarioContext<'_>,
        difficulty: i32,
    ) -> Result<std::ops::ControlFlow<Outcome, TriggerCall>, TriggerError> {
        use super::condition::Evaluation as Condition;
        use std::ops::ControlFlow::{Break, Continue};

        if let Some(mut chain) = self.chain.take() {
            while let Some(index) = chain.next(&self.input.conditions) {
                let lists = match scene.offline {
                    Some(trigger) => store::ScenarioLists::new(world.scenario(), Some(trigger.manager)),
                    None => store::ScenarioLists::current(world),
                };
                if scene.offline.is_some() && lists.manager().is_none() {
                    return Err(TriggerError::MissingManager);
                }
                let Some((id, test)) = lists.condition_test(index as usize) else {
                    // Missing conditions read as -1 in the game, before negation.
                    chain.answer(&self.input.conditions, false);
                    continue;
                };
                let seed = scene.capturing().then(|| scene.seed(world));
                let day = if test.kind == Some(ConditionKind::GameAttribute) && test.uses_hour {
                    scene.time_of_day(world)
                } else {
                    0.
                };
                let check = Condition::prepare(&lists, id, test, day, difficulty);
                #[cfg(not(test))]
                if let Some(trigger) = scene.offline {
                    let records = super::world_views::ScenarioRecords::installed(world, trigger);
                    let unsupported = match &check {
                        // The base population limit comes from the game options header.
                        Condition::Players(c) if c.kind == Some(ConditionKind::PlayerAttribute) => {
                            let missing = |side: super::condition::PlayerOperand| {
                                side.attribute == Some(PlayerValue::PopulationLimit)
                                    && !records.supports_population(side.player, scene.inputs.population)
                            };
                            missing(c.subject) || (c.uses_player_attribute && missing(c.other))
                        }
                        Condition::Object(object) => {
                            let mut geography = records.geography();
                            geography.continents = scene.inputs.continents;
                            !supported_object(&lists, &geography, *object)
                        }
                        _ => false,
                    };
                    if unsupported {
                        return Err(TriggerError::UnsupportedCondition { index, kind: test.kind });
                    }
                }
                let value = match check {
                    Condition::Ready(result) if seed.is_none() => result,
                    Condition::Players(c) if seed.is_none() && c.fixed_players() => {
                        super::world_views::fixed_player_condition(world, scene, &c)
                    }
                    Condition::Chat { needle, message } if seed.is_none() => {
                        super::object_reads::chat_contains(needle, message)
                    }
                    check => {
                        self.chain = Some(chain);
                        return Ok(Continue(TriggerCall::Condition { id, seed, check }));
                    }
                };
                chain.answer(&self.input.conditions, value);
            }
            self.fired = chain.finish(&mut self.input.state, self.time);
            if self.fired {
                let last = trigger::last_group(&self.input.effects);
                if last > 0 {
                    return Ok(Continue(TriggerCall::Draw(last)));
                }
            }
        }
        let mut outcome = Outcome { state: self.input.state, timed: Vec::new() };
        if self.fired {
            trigger::schedule(&self.input.effects, self.time, &mut outcome.timed, self.chosen);
        }
        Ok(Break(outcome))
    }

    pub(super) fn answer(&mut self, result: bool) {
        self.chain.as_mut().expect("pending condition").answer(&self.input.conditions, result);
    }

    #[cfg(not(test))]
    pub(super) fn resume(
        &mut self,
        scene: super::world_views::ScenarioContext<'_>,
        call: TriggerCall,
        sim_world: &mut crate::World,
    ) {
        match call {
            TriggerCall::Condition { id, seed, check } => {
                self.answer(super::entry::game::resolve_condition(scene, id, seed, check, sim_world));
            }
            TriggerCall::Draw(last) => self.chosen = scene.draw(0, last, sim_world),
        }
    }
}

#[cfg(not(test))]
impl OfflineCheck {
    fn scene<'a>(
        trigger: OfflineTrigger,
        shared: &'a crate::world::game_hooks::SharedWorld,
        inputs: super::round::OfflineInputs<'a>,
    ) -> super::world_views::ScenarioContext<'a> {
        super::world_views::ScenarioContext {
            inputs,
            offline: Some(trigger),
            shared: Some(shared),
            recording: Some(&shared.recording),
            ..Default::default()
        }
    }

    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        inputs: super::round::OfflineInputs<'_>,
    ) -> Result<std::ops::ControlFlow<bool, TriggerCall>, TriggerError> {
        use super::lists::ScenarioElementKind::Triggers;
        use std::ops::ControlFlow::{Break, Continue};
        let shared = world.shared.clone();
        let scene = Self::scene(self.trigger, &shared, inputs);
        let outcome = match self.check.advance(world, scene, self.trigger.difficulty)? {
            Continue(call) => return Ok(Continue(call)),
            Break(outcome) => outcome,
        };
        // A draw can replace the trigger. Commit only to the original generation.
        let store = world.scenario_mut();
        let manager = store.manager(self.trigger.manager).ok_or(TriggerError::MissingManager)?;
        if manager.lists.list(Triggers).get(self.index) != Some(&self.id)
            || store.element(self.id).and_then(|e| e.as_trigger()).is_none()
        {
            return Err(TriggerError::MissingTrigger);
        }
        outcome.commit(store, self.id, Some(self.trigger.manager));
        Ok(Break(self.check.fired))
    }

    pub(super) fn resume(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        shared: &crate::world::game_hooks::SharedWorld,
        inputs: super::round::OfflineInputs<'_>,
        call: TriggerCall,
        sim_world: &mut crate::World,
    ) {
        let mut scene = Self::scene(self.trigger, shared, inputs);
        scene.owner = Some(owner);
        self.check.resume(scene, call, sim_world);
    }
}

#[cfg(test)]
#[path = "trigger_members_tests.rs"]
mod tests;
