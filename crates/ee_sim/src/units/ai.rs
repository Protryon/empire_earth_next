//! Evaluate one unit AI script step. The live state is compared with its recorded
//! counterpart before evaluating triggers. A callback can replace the unit,
//! its goal or its command, so no script or World borrow survives a callback.
//! Trigger times use wrapping 32-bit arithmetic.

use crate::units::eu_more::record::UnitEdit;
use crate::units::rec::UnitRef;
use crate::units::script::{self, Trigger};
use crate::units::step::UnitStep;
use crate::units::store::EeUnitRecord;
use crate::units::uck_kinds::{ActionChange, ClassUpdate};
use std::ops::ControlFlow::{self, Break, Continue};

use crate::unit_ids::EEUnitActionID;

/// What `AIStep` reads of the unit: from its record, or from the members when it has none (a killed unit still
/// stepped).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct EeUnitsAIState {
    /// `mCommand ? mCommand->mType : 0`
    command: i64,
    /// `mNextTriggerTime`
    next_trigger_time: i64,
    /// `mGoalState ? mGoalState->mKind : -1`
    goal_kind: i32,
}

impl EeUnitsAIState {
    fn of(r: &EeUnitRecord) -> Self {
        EeUnitsAIState { command: r.command, next_trigger_time: r.next_trigger_time, goal_kind: r.goal_kind }
    }
}

/// Unit fields consumed together before AIStep can invoke any game callbacks.
#[derive(Clone, Copy)]
struct AIUnit {
    id: u32,
    is_citizen: bool,
    state: EeUnitsAIState,
}

impl AIUnit {
    fn read(world: &crate::World, unit: crate::world::UnitView<'_>) -> Self {
        let cx = unit.complex_fields();
        Self {
            id: unit.id(),
            is_citizen: cx.mIsCitizen,
            state: EeUnitsAIState {
                command: i64::from(unit.command_type()),
                next_trigger_time: i64::from(cx.mNextTriggerTime),
                goal_kind: unit.goal_in(world).map_or(-1, |(kind, _)| i32::from(kind)),
            },
        }
    }
}

/// The live note words precede the store comparison. Only the state used
/// by the AI decision is replaced by a matching record.
struct StepRead {
    words: [u32; 3],
    unit: AIUnit,
    command: u64,
    capture: bool,
    gather_action: Option<u32>,
}

fn recorded_state(
    store: &mut crate::units::store::StoreCtx<'_>,
    reads: &mut crate::units::step::Reads,
    id: u32,
    object: u64,
    live: EeUnitsAIState,
) -> EeUnitsAIState {
    if let Some(record) = store.get(id).filter(|r| r.object == object) {
        let value = EeUnitsAIState::of(record);
        reads.mismatches += u32::from(value != live);
        value
    } else {
        reads.unrecorded += 1;
        live
    }
}

impl UnitStep<'_> {
    /// Keep the command handle together with its recorded state. The latter
    /// can disagree with the current unit, so the script always follows the
    /// live handle while the decision uses the reconciled command type.
    fn read_ai(&mut self, previous_id: Option<u32>, time: i64) -> StepRead {
        let object = self.handle;
        let world = &mut *self.world;
        let (mut unit, command, goal) = self
            .key
            .and_then(|key| crate::world::UnitView::from_world_id(world, key))
            .map(|u| (AIUnit::read(world, u), u.command_handle(), u.goal_id()))
            .unwrap_or((
                AIUnit { id: 0, is_citizen: false, state: EeUnitsAIState { goal_kind: -1, ..Default::default() } },
                0,
                None,
            ));
        let words = [unit.state.command as u32, unit.state.next_trigger_time as u32, time as u32];
        let id = previous_id.unwrap_or(unit.id);
        unit.state = world.with_unit_store_ctx(|store, diagnostics| {
            recorded_state(store, &mut diagnostics.unit_notes().reads, id, object, unit.state)
        });
        // The store may supply a different goal kind, but IsActive always
        // consults the unit's current goal. No callback intervenes here.
        let gather = unit.is_citizen && unit.state.goal_kind == i32::from(crate::units::gather::GOAL_GATHER);
        let gather_action = if previous_id.is_none() && gather { inactive_action(world, goal) } else { None };
        StepRead { words, unit, command, capture: self.capture, gather_action }
    }
}

impl EeUnitsAIState {
    fn waiting(self, time: i64) -> bool {
        self.command as u32 == EEUnitActionID::kActionIdle as u32 && (self.next_trigger_time as u32) < (time as u32)
    }
}

/// The condition belongs to the unit present after the callback. The step
/// belongs to the original unit, but its final fields come from the live one.
#[derive(Clone, Copy, Debug)]
enum AiNote {
    Condition { trigger: u32, event: u32 },
    Step { id: u32, before: [u32; 3], out: EeUnitsAIStepOut },
}

impl UnitStep<'_> {
    fn note_ai(&mut self, note: AiNote) {
        if !self.capture {
            return;
        }
        match note {
            AiNote::Condition { trigger, event } => {
                self.world.shared.recording.unit_notes().state(STATE_CONDITION, self.id, &[trigger, event]);
            }
            AiNote::Step { id, before: [command, next, time], out } => {
                let [final_command, final_next] = self
                    .key
                    .and_then(|key| crate::world::UnitView::from_world_id(self.world, key))
                    .map(|unit| [unit.command_type(), unit.complex_fields().mNextTriggerTime])
                    .unwrap_or_default();
                let words =
                    [command, next, time, out.path, out.action, out.first, out.second, final_command, final_next];
                self.world.shared.recording.unit_notes().state(STATE_AI_STEP, id, &words);
            }
        }
    }
}

/// A missing goal state skips this path. A stale key retains the original
/// zero action, while a live inactive gather goal supplies its idle action.
fn inactive_action(world: &crate::World, goal: Option<crate::ids::GoalId>) -> Option<u32> {
    let id = goal?;
    let mut action = 0;
    let active = crate::units::goal_obj::goal_base_in(world, id.to_raw())
        .is_some_and(|g| crate::units::goal_calls::is_active(&g, &mut action));
    (!active).then_some(action)
}

/// `kUnitStateAIStep`, `kUnitStateCondition` (ee/EEUnitStore.h: the USST kinds)
const STATE_AI_STEP: u32 = 1;
const STATE_CONDITION: u32 = 2;

/// What `AIStep` did (the USST words): the path (1 the gather goal restarted its action, 2 no command, 3 an idle
/// unit waiting, 4 evaluated), the gather's action, the two evaluations' results (`u32::MAX`: not evaluated).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EeUnitsAIStepOut {
    path: u32,
    action: u32,
    first: u32,
    second: u32,
}

impl UnitStep<'_> {
    fn script_class(&self) -> u64 {
        self.key
            .and_then(|id| self.world.units().get(id))
            .and_then(|u| self.world.class(u.unit.mUnitClass?))
            .map_or(0, |c| c.as_handle())
    }
    fn change_command(&mut self, action: u64) -> ActionChange {
        let unit = self.unit();
        UnitEdit::Command(action).apply_in(self.world, unit);
        ActionChange::for_unit(self.world, unit)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Evaluation {
    NoAction,
    Command(u64),
    GoalFinished,
}

impl Evaluation {
    fn capture_code(self) -> u32 {
        match self {
            Self::NoAction => 0,
            Self::Command(_) => 1,
            Self::GoalFinished => 2,
        }
    }
}

/// One trigger is stable across condition calls. A later trigger is read
/// from the script only if this one failed to select an action.
struct Conditions {
    trigger: Trigger,
    next: usize,
    finished: bool,
}

impl Conditions {
    fn pick(&self, passed: bool) -> Evaluation {
        let t = &self.trigger;
        let (id, action) = if passed { (t.true_id, t.true_action) } else { (t.false_id, t.false_action) };
        if id == 0 {
            Evaluation::NoAction
        } else if self.finished {
            Evaluation::GoalFinished
        } else {
            Evaluation::Command(action)
        }
    }

    fn advance(&mut self, event: Option<i32>) -> ControlFlow<Evaluation, u32> {
        let all = self.trigger.all_of;
        if !all && !self.trigger.any_of {
            return Break(Evaluation::NoAction);
        }
        if let Some(event) = event {
            // Remember a finished goal even when a later all-of condition fails.
            self.finished |= event == 2;
            let passed = event != 0;
            if passed != all {
                return Break(self.pick(passed));
            }
        }
        let Some(&id) = self.trigger.conditions.get(self.next) else {
            return Break(self.pick(all));
        };
        self.next += 1;
        Continue(id as u32)
    }
}

struct ScriptCursor {
    command: u64,
    index: usize,
    current: Option<Conditions>,
}

impl ScriptCursor {
    fn new(command: u64) -> Self {
        Self { command, index: 0, current: None }
    }

    fn advance(&mut self, world: &crate::World, mut event: Option<i32>) -> ControlFlow<Evaluation, u32> {
        loop {
            let mut conditions = match self.current.take() {
                Some(current) => current,
                None => {
                    let Some(trigger) = script::trigger_view(world, self.command, self.index) else {
                        return Break(Evaluation::NoAction);
                    };
                    self.index += 1;
                    Conditions { trigger, next: 0, finished: false }
                }
            };
            match conditions.advance(event.take()) {
                Break(Evaluation::NoAction) => {}
                Break(result) => return Break(result),
                Continue(trigger) => {
                    self.current = Some(conditions);
                    return Continue(trigger);
                }
            }
        }
    }
}

#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
pub(super) enum Effect {
    Check {
        class: u64,
        trigger: u32,
    },
    Start(u32),
    /// Boxed: most effects are checks, and the sweep moves every effect.
    Changed(Box<ActionChange>),
    DropGoals,
    Camouflage(u64),
}

pub(super) struct Answer {
    trigger: u32,
    event: i32,
}

enum Phase {
    Begin,
    Evaluate { script: ScriptCursor, after_drop: bool },
    AfterDrop,
    AfterStart { check_idle: bool },
    AfterCamouflage(u64),
    Finish,
    CheckIdle,
}

pub(super) struct AiStep {
    phase: Phase,
    id: u32,
    before: [u32; 3],
    capture: bool,
    out: EeUnitsAIStepOut,
}

impl AiStep {
    pub(super) fn new() -> Self {
        Self {
            phase: Phase::Begin,
            id: 0,
            before: [0; 3],
            capture: false,
            out: EeUnitsAIStepOut { path: 0, action: 0, first: u32::MAX, second: u32::MAX },
        }
    }

    /// Run until an operation may reenter simulation. No live record, class
    /// or script reference crosses that boundary.
    /// The final AI note and class selection share the same unit generation.
    /// An intermediate effect must complete before the next selection.
    pub(super) fn tick(
        &mut self,
        world: &mut crate::World,
        unit: impl Into<UnitRef>,
        answer: Option<Answer>,
    ) -> ControlFlow<Option<ClassUpdate>, Effect> {
        let unit = unit.into();
        match self.advance(UnitStep::for_tick(world, unit), answer) {
            Some(effect) => Continue(effect),
            None => Break(ClassUpdate::for_unit(world, unit)),
        }
    }

    fn advance(&mut self, mut step: UnitStep<'_>, answer: Option<Answer>) -> Option<Effect> {
        let mut event = answer.map(|answer| {
            if self.capture {
                step.note_ai(AiNote::Condition { trigger: answer.trigger, event: answer.event as u32 });
            }
            answer.event
        });
        // Each path ends in a single final note unless it schedules more work.
        loop {
            match std::mem::replace(&mut self.phase, Phase::Finish) {
                Phase::Begin => {
                    let time = i64::from(step.world.game_time_ms() as i32);
                    let read = step.read_ai(None, time);
                    self.id = read.unit.id;
                    self.before = read.words;
                    self.capture = read.capture;
                    if let Some(action) = read.gather_action {
                        self.out.path = 1;
                        self.out.action = action;
                        self.phase = Phase::AfterStart { check_idle: false };
                        return Some(Effect::Start(action));
                    } else if read.command == 0 {
                        self.out.path = 2;
                    } else if read.unit.state.waiting(time) {
                        self.out.path = 3;
                    } else {
                        self.out.path = 4;
                        self.phase = Phase::Evaluate { script: ScriptCursor::new(read.command), after_drop: false };
                    }
                }
                Phase::Evaluate { mut script, after_drop } => {
                    let result = match script.advance(step.world, event.take()) {
                        Continue(trigger) => {
                            self.phase = Phase::Evaluate { script, after_drop };
                            return Some(Effect::Check { class: step.script_class(), trigger });
                        }
                        Break(result) => result,
                    };
                    self.phase = Phase::CheckIdle;
                    if after_drop {
                        self.out.second = result.capture_code();
                    } else {
                        self.out.first = result.capture_code();
                    }
                    match result {
                        Evaluation::GoalFinished if !after_drop => {
                            self.phase = Phase::AfterDrop;
                            return Some(Effect::DropGoals);
                        }
                        Evaluation::Command(action) => {
                            self.phase = Phase::AfterCamouflage(action);
                            return Some(Effect::Camouflage(action));
                        }
                        _ => {}
                    }
                }
                Phase::AfterDrop => {
                    let read = step.read_ai(Some(self.id), 0);
                    if read.unit.state.goal_kind < 0 {
                        self.phase = Phase::AfterStart { check_idle: true };
                        return Some(Effect::Start(EEUnitActionID::kActionIdle as u32));
                    }
                    self.phase = Phase::Evaluate { script: ScriptCursor::new(read.command), after_drop: true };
                }
                Phase::AfterStart { check_idle } => {
                    if check_idle {
                        self.phase = Phase::CheckIdle;
                    }
                    return Some(Effect::Changed(Box::new(ActionChange::for_unit(step.world, step.unit()))));
                }
                Phase::AfterCamouflage(action) => {
                    self.phase = Phase::CheckIdle;
                    return Some(Effect::Changed(Box::new(step.change_command(action))));
                }
                Phase::CheckIdle => {
                    let state = step.read_ai(Some(self.id), 0).unit.state;
                    if state.command as u32 == EEUnitActionID::kActionIdle as u32 {
                        UnitEdit::NextTriggerTime(self.before[2].wrapping_add(350)).apply_in(step.world, step.unit());
                    }
                }
                Phase::Finish => {
                    if self.capture {
                        step.note_ai(AiNote::Step { id: self.id, before: self.before, out: self.out });
                    }
                    return None;
                }
            }
        }
    }
}

#[cfg(not(test))]
impl Effect {
    /// Only conditions supply a result to the next borrowed AI phase.
    pub(super) fn deliver(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        sim_world: &mut crate::World,
    ) -> Option<Answer> {
        match self {
            Effect::Check { class, trigger } => {
                let event = crate::units::cls_host::ee_units_cls_condition(owner, class, unit, trigger, sim_world);
                return Some(Answer { trigger, event });
            }
            Effect::Start(action) => {
                crate::units::uai_fwd_view::start_action(owner, unit, i64::from(action), sim_world);
            }
            Effect::Changed(change) => change.deliver(owner, sim_world),
            Effect::DropGoals => {
                crate::units::goals::unit_drop_finished_goals_in(owner, unit, false, sim_world);
            }
            Effect::Camouflage(action) => {
                crate::units::cu_misc::update_camouflage(
                    &mut crate::units::cu_body::game::Game::for_owner(owner),
                    unit,
                    crate::units::cu_misc::CamouflageCommand::Script(action),
                    sim_world,
                );
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_reads_the_current_goal_and_trigger_from_the_supplied_world() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mUnitID = 55;
        unit.complex.mIsCitizen = true;
        unit.complex.mNextTriggerTime = u32::MAX;
        let goal = crate::units::goal_obj::goal_new_in(&mut world, 6, false, 12);
        unit.complex.mGoalState = crate::ids::GoalId::from_raw(goal);
        let (id, _) = world.units_mut().insert(unit, true);
        let read = |w: &crate::World| AIUnit::read(w, crate::world::UnitView::from_world_id(w, id).unwrap());
        let first = read(&world);
        assert_eq!(first.id, 55);
        assert!(first.is_citizen);
        assert_eq!(first.state, EeUnitsAIState { command: 0, next_trigger_time: i64::from(u32::MAX), goal_kind: 6 });
        let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
        cx.mGoalState = None;
        cx.mNextTriggerTime = 9;
        assert_eq!(read(&world).state, EeUnitsAIState { command: 0, next_trigger_time: 9, goal_kind: -1 });
    }

    #[test]
    fn live_words_precede_the_store_comparison_and_stale_ids_fall_back() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mUnitID = 17;
        unit.complex.mNextTriggerTime = 33;
        let (_, object) = world.units_mut().insert(unit, true);
        let saved = EeUnitRecord { id: 17, object, goal_kind: -1, next_trigger_time: 91, ..Default::default() };
        world.with_unit_store_ctx(|store, _| store.insert(saved));
        let start = UnitStep::new(&mut world, object, true).read_ai(None, 81);
        assert!(start.capture);
        assert_eq!(start.words, [0, 33, 81]);
        assert_eq!(start.unit.state.next_trigger_time, 91);
        assert_eq!(world.shared.recording.unit_notes().reads.mismatches, 1);
        let (_, other) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        world.with_unit_store_ctx(|store, _| store.insert(EeUnitRecord { object: other, ..saved }));
        let next = UnitStep::new(&mut world, object, false).read_ai(Some(17), 0);
        assert_eq!(next.unit.state.next_trigger_time, 33);
        assert_eq!(world.shared.recording.unit_notes().reads.unrecorded, 1);
    }

    #[test]
    fn the_members_are_read_when_the_store_has_no_record() {
        let mut world = crate::World::new();
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.complex.mNextTriggerTime = 7;
        let (_, object) = world.units_mut().insert(u, true);
        let read = UnitStep::new(&mut world, object, false).read_ai(None, 900);
        assert_eq!(read.unit.state, EeUnitsAIState { command: 0, next_trigger_time: 7, goal_kind: -1 });
        assert_eq!(read.words, [0, 7, 900]);
        assert_eq!(world.shared.recording.unit_notes().reads.unrecorded, 1);
    }
    #[test]
    fn gather_inactivity_does_not_reuse_a_previous_action() {
        let mut world = crate::World::new();
        let (id, object) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        world.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        assert_eq!(inactive_action(&world, world.units().get(id).unwrap().complex.mGoalState), None);
        let goal = crate::units::goal_obj::goal_new_in(&mut world, crate::units::gather::GOAL_GATHER, false, 0);
        world.units_mut().get_mut(id).unwrap().complex.mGoalState = crate::ids::GoalId::from_raw(goal);
        assert_eq!(inactive_action(&world, world.units().get(id).unwrap().complex.mGoalState), None);
        world.goals_mut().get_raw_mut(goal).unwrap().is_active = false;
        assert_eq!(
            inactive_action(&world, world.units().get(id).unwrap().complex.mGoalState),
            Some(EEUnitActionID::kActionIdle as u32)
        );
        assert_eq!(UnitStep::new(&mut world, object, false).read_ai(None, 0).gather_action, None);
        world.units_mut().get_mut(id).unwrap().complex.mIsCitizen = true;
        let first = UnitStep::new(&mut world, object, false).read_ai(None, 0);
        assert_eq!(first.gather_action, Some(EEUnitActionID::kActionIdle as u32));
        assert_eq!(UnitStep::new(&mut world, object, false).read_ai(Some(0), 0).gather_action, None);
        crate::units::goal_obj::dealloc_in(&mut world, goal);
        assert_eq!(inactive_action(&world, world.units().get(id).unwrap().complex.mGoalState), Some(0));
        world.units_mut().get_mut(id).unwrap().complex.mGoalState = None;
        assert_eq!(inactive_action(&world, world.units().get(id).unwrap().complex.mGoalState), None);
    }

    #[test]
    fn condition_uses_live_id_but_step_keeps_initial_id_even_after_removal() {
        let mut world = crate::World::new();
        let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mUnitID = 25;
        unit.complex.mNextTriggerTime = 123;
        let mut expected = crate::units::notes::Notes::default();
        let condition = AiNote::Condition { trigger: 3, event: 7 };
        let step = AiNote::Step {
            id: 17,
            before: [42, 100, 101],
            out: EeUnitsAIStepOut { path: 4, action: 0, first: 1, second: u32::MAX },
        };
        UnitStep::new(&mut world, handle, false).note_ai(condition);
        UnitStep::new(&mut world, handle, true).note_ai(condition);
        UnitStep::new(&mut world, handle, true).note_ai(step);
        expected.state(STATE_CONDITION, 25, &[3, 7]);
        expected.state(STATE_AI_STEP, 17, &[42, 100, 101, 4, 0, 1, u32::MAX, 0, 123]);
        world.units_mut().remove(key);
        UnitStep::new(&mut world, handle, true).note_ai(condition);
        UnitStep::new(&mut world, handle, true).note_ai(step);
        expected.state(STATE_CONDITION, 0, &[3, 7]);
        expected.state(STATE_AI_STEP, 17, &[42, 100, 101, 4, 0, 1, u32::MAX, 0, 0]);
        assert_eq!(world.shared.recording.unit_notes().commit(77), expected.commit(77));
    }

    fn action(w: &mut crate::World, id: EEUnitActionID, triggers: Vec<Trigger>) -> u64 {
        let kind = id as u32;
        let mut script = script::Script::default();
        let mut action = Box::new(script::Action::new(kind));
        action.triggers = triggers;
        let command = std::ptr::from_ref(action.as_ref()) as u64;
        script.actions.insert(kind as i32, action);
        w.scripts.get_or_publish(&kind.to_le_bytes(), Some(Box::new(script))).unwrap();
        command
    }

    fn add_unit(w: &mut crate::World, command: u64) -> (crate::ids::UnitId, u64) {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.rts.mUnitID = 17;
        u.complex.mNextTriggerTime = 0;
        let (id, handle) = w.units_mut().insert(u, true);
        UnitEdit::Command(command).apply_in(w, handle);
        (id, handle)
    }

    fn triggered(ids: &[i64], target: u64) -> Trigger {
        Trigger { conditions: ids.to_vec(), all_of: true, true_id: 1, true_action: target, ..Default::default() }
    }

    #[test]
    fn all_of_stops_at_the_first_false_and_any_of_at_the_first_true() {
        let t = Trigger { false_id: 2, false_action: 22, ..triggered(&[10, 11, 12], 21) };
        let mut all = Conditions { trigger: t.clone(), next: 0, finished: false };
        assert_eq!(all.advance(None), Continue(10));
        assert_eq!(all.advance(Some(1)), Continue(11));
        assert_eq!(all.advance(Some(0)), Break(Evaluation::Command(22)));
        let mut any = Conditions { trigger: Trigger { all_of: false, any_of: true, ..t }, next: 0, finished: false };
        assert_eq!(any.advance(None), Continue(10));
        assert_eq!(any.advance(Some(0)), Continue(11));
        assert_eq!(any.advance(Some(1)), Break(Evaluation::Command(21)));
    }

    #[test]
    fn handled_goal_survives_a_later_failed_condition_only_when_the_branch_picks() {
        for false_id in [0, 2] {
            let t = Trigger { false_id, any_of: true, ..triggered(&[7, 9], 21) };
            let mut all = Conditions { trigger: t, next: 0, finished: false };
            assert_eq!(all.advance(None), Continue(7));
            assert_eq!(all.advance(Some(2)), Continue(9));
            let expected = if false_id == 0 { Evaluation::NoAction } else { Evaluation::GoalFinished };
            assert_eq!(all.advance(Some(0)), Break(expected));
        }
    }

    #[test]
    fn script_skips_disabled_and_unlinked_branches_and_stops_at_the_first_pick() {
        let mut w = crate::World::new();
        let disabled = Trigger { all_of: false, ..triggered(&[7], 42) };
        let missing = Trigger { true_id: 0, ..triggered(&[8], 42) };
        let any = Trigger { any_of: true, false_id: 3, false_action: 19, ..Default::default() };
        let command = action(&mut w, EEUnitActionID::kActionTakeoff, vec![disabled, missing, any, triggered(&[], 99)]);
        let mut cursor = ScriptCursor::new(command);
        assert_eq!(cursor.advance(&w, None), Continue(8));
        assert_eq!(cursor.advance(&w, Some(2)), Break(Evaluation::Command(19)));
    }

    #[test]
    fn each_condition_uses_the_live_class_and_camouflage_precedes_the_command_change() {
        let mut w = crate::World::new();
        let idle = action(&mut w, EEUnitActionID::kActionIdle, vec![]);
        let command = action(&mut w, EEUnitActionID::kActionTakeoff, vec![triggered(&[10, 11], idle)]);
        let (id, handle) = add_unit(&mut w, command);
        let mut ai = AiStep::new();
        assert_eq!(
            ai.advance(UnitStep::new(&mut w, handle, true), None),
            Some(Effect::Check { class: 0, trigger: 10 })
        );
        let key = crate::ids::ClassId::new(2);
        let class = w.unit_classes_mut().insert(key, crate::world::UnitClass::new());
        w.units_mut().get_mut(id).unwrap().unit.mUnitClass = Some(key);
        let answer = Some(Answer { trigger: 10, event: 1 });
        assert_eq!(ai.advance(UnitStep::new(&mut w, handle, true), answer), Some(Effect::Check { class, trigger: 11 }));
        let answer = Some(Answer { trigger: 11, event: 1 });
        assert_eq!(ai.advance(UnitStep::new(&mut w, handle, true), answer), Some(Effect::Camouflage(idle)));
        assert_eq!(crate::world::UnitView::from_world_id(&w, id).unwrap().command_handle(), command);
        w.units_mut().get_mut(id).unwrap().unit.mUnitClass = None;
        assert_eq!(
            ai.advance(UnitStep::new(&mut w, handle, true), None),
            Some(Effect::Changed(ActionChange::for_unit(&w, handle).into()))
        );
        assert_eq!(crate::world::UnitView::from_world_id(&w, id).unwrap().command_handle(), idle);
        assert_eq!(ai.advance(UnitStep::new(&mut w, handle, true), None), None);
        assert_eq!(w.units().get(id).unwrap().complex.mNextTriggerTime, 350);
        assert_eq!(w.shared.recording.unit_notes().reads.unrecorded, 2);
        let mut expected = crate::units::notes::Notes::default();
        expected.state(STATE_CONDITION, 17, &[10, 1]);
        expected.state(STATE_CONDITION, 17, &[11, 1]);
        expected.state(STATE_AI_STEP, 17, &[1000, 0, 0, 4, 0, 1, u32::MAX, 5000, 350]);
        assert_eq!(w.shared.recording.unit_notes().commit(77), expected.commit(77));
    }

    #[test]
    fn dropping_a_goal_reloads_the_live_script_but_does_not_drop_twice() {
        let mut w = crate::World::new();
        let command = action(&mut w, EEUnitActionID::kActionTakeoff, vec![triggered(&[12], 0)]);
        let replacement = action(&mut w, EEUnitActionID::kActionFly, vec![triggered(&[13], 0)]);
        let (id, handle) = add_unit(&mut w, command);
        let mut ai = AiStep::new();
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), None), Some(Effect::Check { class: 0, trigger: 12 }));
        let answer = Some(Answer { trigger: 12, event: 2 });
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), answer), Some(Effect::DropGoals));
        let goal = w.goals_mut().alloc(6, false, 0);
        w.units_mut().get_mut(id).unwrap().complex.mGoalState = Some(goal);
        UnitEdit::Command(replacement).apply_in(&mut w, handle);
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), None), Some(Effect::Check { class: 0, trigger: 13 }));
        let answer = Some(Answer { trigger: 13, event: 2 });
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), answer), None);
        assert_eq!((ai.out.first, ai.out.second), (2, 2));
        assert_eq!(w.shared.recording.unit_notes().reads.unrecorded, 3);
    }

    #[test]
    fn a_replacement_script_can_change_the_command_on_the_second_pass() {
        let mut w = crate::World::new();
        let idle = action(&mut w, EEUnitActionID::kActionIdle, vec![]);
        let command = action(&mut w, EEUnitActionID::kActionTakeoff, vec![triggered(&[12], 0)]);
        let replacement = action(&mut w, EEUnitActionID::kActionFly, vec![triggered(&[], idle)]);
        let (id, handle) = add_unit(&mut w, command);
        let mut ai = AiStep::new();
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), None), Some(Effect::Check { class: 0, trigger: 12 }));
        let answer = Some(Answer { trigger: 12, event: 2 });
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), answer), Some(Effect::DropGoals));
        let goal = w.goals_mut().alloc(6, false, 0);
        w.units_mut().get_mut(id).unwrap().complex.mGoalState = Some(goal);
        UnitEdit::Command(replacement).apply_in(&mut w, handle);
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), None), Some(Effect::Camouflage(idle)));
        assert_eq!(
            ai.advance(UnitStep::for_tick(&mut w, handle), None),
            Some(Effect::Changed(ActionChange::for_unit(&w, handle).into()))
        );
        // The action notification changes the command again before the idle check.
        UnitEdit::Command(command).apply_in(&mut w, handle);
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), None), None);
        assert_eq!((ai.out.first, ai.out.second), (2, 1));
        assert_eq!(w.units().get(id).unwrap().complex.mNextTriggerTime, 0);
        assert_eq!(w.shared.recording.unit_notes().reads.unrecorded, 3);
    }

    #[test]
    fn dropping_the_last_goal_starts_idle_and_checks_the_new_command() {
        let mut w = crate::World::new();
        let command = action(&mut w, EEUnitActionID::kActionTakeoff, vec![triggered(&[12], 0)]);
        let idle = action(&mut w, EEUnitActionID::kActionIdle, vec![]);
        let (id, handle) = add_unit(&mut w, command);
        let mut ai = AiStep::new();
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), None), Some(Effect::Check { class: 0, trigger: 12 }));
        let answer = Some(Answer { trigger: 12, event: 2 });
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), answer), Some(Effect::DropGoals));
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), None), Some(Effect::Start(5000)));
        UnitEdit::Command(idle).apply_in(&mut w, handle);
        assert_eq!(
            ai.advance(UnitStep::for_tick(&mut w, handle), None),
            Some(Effect::Changed(ActionChange::for_unit(&w, handle).into()))
        );
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), None), None);
        assert_eq!((ai.out.first, ai.out.second), (2, u32::MAX));
        assert_eq!(w.units().get(id).unwrap().complex.mNextTriggerTime, 350);
        assert_eq!(w.shared.recording.unit_notes().reads.unrecorded, 3);
    }

    #[test]
    fn final_ai_phase_resolves_the_class_installed_by_the_action_callback() {
        let mut world = crate::World::new();
        let (id, unit) = add_unit(&mut world, 0);
        let mut ai = AiStep::new();
        ai.phase = Phase::AfterStart { check_idle: false };
        assert!(matches!(ai.tick(&mut world, unit, None), Continue(Effect::Changed(_))));
        let class = crate::ids::ClassId::new(1);
        world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
        world.units_mut().get_mut(id).unwrap().unit.mUnitClass = Some(class);
        assert!(matches!(ai.tick(&mut world, unit, None), Break(Some(_))));
    }

    #[test]
    fn no_command_and_gather_restart_both_skip_the_final_idle_read() {
        let mut w = crate::World::new();
        let (id, handle) = add_unit(&mut w, 0);
        let mut ai = AiStep::new();
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), None), None);
        assert_eq!(ai.out.path, 2);
        let goal = crate::units::goal_obj::goal_new_in(&mut w, crate::units::gather::GOAL_GATHER, false, 0);
        w.goals_mut().get_raw_mut(goal).unwrap().is_active = false;
        let cx = &mut w.units_mut().get_mut(id).unwrap().complex;
        cx.mGoalState = crate::ids::GoalId::from_raw(goal);
        cx.mIsCitizen = true;
        let mut ai = AiStep::new();
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), None), Some(Effect::Start(5000)));
        assert_eq!(
            ai.advance(UnitStep::for_tick(&mut w, handle), None),
            Some(Effect::Changed(ActionChange::for_unit(&w, handle).into()))
        );
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), None), None);
        assert_eq!((ai.out.path, ai.out.action), (1, 5000));
        assert_eq!(w.shared.recording.unit_notes().reads.unrecorded, 2);
    }

    #[test]
    fn exhausted_script_uses_the_recorded_idle_state_once_for_the_final_check() {
        let mut w = crate::World::new();
        let command = action(&mut w, EEUnitActionID::kActionTakeoff, vec![]);
        let (id, object) = add_unit(&mut w, command);
        let rec = EeUnitRecord { id: 17, object, command: 5000, goal_kind: -1, ..Default::default() };
        w.with_unit_store_ctx(|store, _| store.insert(rec));
        let mut ai = AiStep::new();
        assert!(EeUnitsAIState::of(&rec).waiting(1));
        assert!(!EeUnitsAIState::of(&rec).waiting(0));
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, object), None), None);
        assert_eq!((ai.out.path, ai.out.first, ai.out.second), (4, 0, u32::MAX));
        assert_eq!(w.shared.recording.unit_notes().reads.mismatches, 2);
        assert_eq!(w.units().get(id).unwrap().complex.mNextTriggerTime, 350);
    }
}
