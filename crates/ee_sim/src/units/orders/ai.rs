//! Evaluate one unit AI script step. A callback can replace the unit,
//! its goal or its command, so no unit or World borrow survives a callback.
//! Trigger times use wrapping 32-bit arithmetic.

use crate::ids::UnitClassHandle;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::cls_condition::{Asked, TriggerReader};
use crate::units::eu_more::record::UnitEdit;
use crate::units::rec::UnitRef;
use crate::units::script::{self, Trigger};
use crate::units::step::UnitStep;
use crate::units::uck_kinds::{ActionChange, ClassUpdate};
use std::ops::ControlFlow::{self, Break, Continue};
use std::sync::Arc;

use crate::unit_ids::{EEUnitActionID, EEUnitTriggerID};

/// How far ahead an idle unit that was evaluated sets its next trigger time (ms).
pub(super) const IDLE_TRIGGER_DELAY: u32 = 350;

/// What `AIStep` reads of the unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct EeUnitsAIState {
    /// `mCommand ? mCommand->mType : 0`
    command: EEUnitActionID,
    /// `next_trigger_time`
    next_trigger_time: i64,
    /// the goal's kind
    goal_kind: Option<EEUnitGoalKind>,
}

/// Unit fields consumed together before AIStep can invoke any game callbacks.
/// The script follows `command`, the handle behind `state.command`.
#[derive(Clone, Copy)]
struct AIUnit {
    id: u32,
    is_citizen: bool,
    command: Option<crate::ids::ActionHandle>,
    goal: Option<crate::ids::GoalId>,
    state: EeUnitsAIState,
}

impl AIUnit {
    fn read(world: &crate::World, unit: crate::world::UnitView<'_>) -> Self {
        let cx = unit.complex_fields();
        Self {
            id: unit.id(),
            is_citizen: cx.is_citizen,
            command: unit.command_key(),
            goal: unit.goal_id(),
            state: EeUnitsAIState {
                command: unit.command_type(),
                next_trigger_time: i64::from(cx.next_trigger_time),
                goal_kind: unit.goal_in(world).and_then(|(kind, _)| kind),
            },
        }
    }
}

impl UnitStep<'_> {
    /// A unit that is gone reads as one with no command and no goal.
    fn read_ai(&self) -> AIUnit {
        self.key.and_then(|key| crate::world::UnitView::from_world_id(self.world, key)).map_or(
            AIUnit { id: 0, is_citizen: false, command: None, goal: None, state: EeUnitsAIState::default() },
            |unit| AIUnit::read(self.world, unit),
        )
    }

    /// The idle action of a citizen whose gather goal is no longer active.
    fn gather_action(&self, unit: &AIUnit) -> Option<EEUnitActionID> {
        let gather = unit.is_citizen && unit.state.goal_kind == Some(EEUnitGoalKind::kGoalGather);
        if gather {
            inactive_action(self.world, unit.goal)
        } else {
            None
        }
    }
}

impl EeUnitsAIState {
    fn waiting(self, time: i64) -> bool {
        self.command == EEUnitActionID::kActionIdle && (self.next_trigger_time as u32) < (time as u32)
    }
}

/// The condition belongs to the unit present after the callback. The step
/// belongs to the original unit, but its final fields come from the live one.
#[derive(Clone, Copy, Debug)]
enum AiNote {
    Condition { trigger: EEUnitTriggerID, event: u32 },
    Step { id: u32, before: [u32; 3], out: EeUnitsAIStepOut },
}

impl UnitStep<'_> {
    fn note_ai(&self, note: AiNote) {
        if !self.capture {
            return;
        }
        match note {
            AiNote::Condition { trigger, event } => {
                self.world.unit_notes().state(STATE_CONDITION, self.id, &[trigger as u32, event]);
            }
            AiNote::Step { id, before: [command, next, time], out } => {
                let [final_command, final_next] = self
                    .key
                    .and_then(|key| crate::world::UnitView::from_world_id(self.world, key))
                    .map(|unit| [unit.command_type() as u32, unit.complex_fields().next_trigger_time])
                    .unwrap_or_default();
                let words = [
                    command,
                    next,
                    time,
                    out.path,
                    out.action as u32,
                    out.first,
                    out.second,
                    final_command,
                    final_next,
                ];
                self.world.unit_notes().state(STATE_AI_STEP, id, &words);
            }
        }
    }
}

/// A missing goal state skips this path. A stale key retains the original
/// zero action, while a live inactive gather goal supplies its idle action.
fn inactive_action(world: &crate::World, goal: Option<crate::ids::GoalId>) -> Option<EEUnitActionID> {
    let id = goal?;
    match crate::units::goal_obj::goal_base_in(world, id) {
        Some(goal) => crate::units::goal_calls::idle_action(&goal),
        None => Some(EEUnitActionID::kActionInvalid),
    }
}

/// `kUnitStateAIStep`, `kUnitStateCondition` (ee/EEUnitStore.h: the USST kinds)
const STATE_AI_STEP: u32 = 1;
const STATE_CONDITION: u32 = 2;

/// What `AIStep` did (the USST words): the path (1 the gather goal restarted its action, 2 no command, 3 an idle
/// unit waiting, 4 evaluated), the gather's action, the two evaluations' results (`u32::MAX`: not evaluated).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EeUnitsAIStepOut {
    path: u32,
    action: EEUnitActionID,
    first: u32,
    second: u32,
}

impl UnitStep<'_> {
    fn script_class(&self) -> Option<UnitClassHandle> {
        self.key
            .and_then(|id| self.world.units().get(id))
            .and_then(|u| self.world.class(u.unit.unit_class?))
            .map(|c| c.as_handle())
    }

    /// Follow the script to its result, or to the first trigger that the records do not answer.
    fn evaluate(&self, script: &mut ScriptCursor, event: Option<i32>) -> ControlFlow<Evaluation, Asked> {
        let mut trigger = script.advance(event)?;
        let mut unit = TriggerReader::new(self.world, self.handle, self.script_class());
        loop {
            let event = match unit.ask(trigger) {
                Break(event) => event,
                Continue(asked) => return Continue(asked),
            };
            self.note_ai(AiNote::Condition { trigger, event: event as u32 });
            trigger = script.advance(Some(event))?;
        }
    }

    fn change_command(&mut self, action: Option<crate::ids::ActionHandle>) -> ActionChange {
        let unit = self.unit();
        UnitEdit::Command(action).apply_in(self.world, unit);
        ActionChange::for_unit(self.world, unit)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Evaluation {
    NoAction,
    Command(Option<crate::ids::ActionHandle>),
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

impl Trigger {
    fn pick(&self, passed: bool, finished: bool) -> Evaluation {
        let (id, action) = if passed { (self.true_id, self.true_action) } else { (self.false_id, self.false_action) };
        if id == EEUnitActionID::kActionInvalid {
            Evaluation::NoAction
        } else if finished {
            Evaluation::GoalFinished
        } else {
            Evaluation::Command(action)
        }
    }
}

/// The place in a command's triggers. A later trigger is evaluated only if the ones before it selected no action.
/// The script is immutable, so sharing its triggers keeps them stable across the condition calls.
struct ScriptCursor {
    triggers: Arc<Vec<Trigger>>,
    index: usize,
    /// The next condition of that trigger, and whether one of them found its goal finished.
    condition: usize,
    finished: bool,
}

impl ScriptCursor {
    /// A command that is not registered has no triggers.
    fn new(world: &crate::World, command: Option<crate::ids::ActionHandle>) -> Self {
        Self::over(script::action_triggers(world, command).unwrap_or_default())
    }

    fn over(triggers: Arc<Vec<Trigger>>) -> Self {
        Self { triggers, index: 0, condition: 0, finished: false }
    }

    fn advance(&mut self, mut event: Option<i32>) -> ControlFlow<Evaluation, EEUnitTriggerID> {
        while let Some(trigger) = self.triggers.get(self.index) {
            match Self::evaluate(trigger, &mut self.condition, &mut self.finished, event.take()) {
                Break(Evaluation::NoAction) => {
                    self.index += 1;
                    self.condition = 0;
                    self.finished = false;
                }
                step => return step,
            }
        }
        Break(Evaluation::NoAction)
    }

    fn evaluate(
        trigger: &Trigger,
        next: &mut usize,
        finished: &mut bool,
        event: Option<i32>,
    ) -> ControlFlow<Evaluation, EEUnitTriggerID> {
        let all = trigger.all_of;
        if !all && !trigger.any_of {
            return Break(Evaluation::NoAction);
        }
        if let Some(event) = event {
            // Remember a finished goal even when a later all-of condition fails.
            *finished |= event == 2;
            let passed = event != 0;
            if passed != all {
                return Break(trigger.pick(passed, *finished));
            }
        }
        let Some(&id) = trigger.conditions.get(*next) else {
            return Break(trigger.pick(all, *finished));
        };
        *next += 1;
        Continue(id)
    }
}

// A question is held in line: units ask many of them each tick, and a box would allocate for every one.
#[allow(clippy::large_enum_variant)]
#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
pub(super) enum Effect {
    Check(Asked),
    Start(EEUnitActionID),
    /// Boxed: it is large and rare, and the sweep moves every effect.
    Changed(Box<ActionChange>),
    DropGoals,
    Camouflage(Option<crate::ids::ActionHandle>),
}

pub(super) struct Answer {
    trigger: EEUnitTriggerID,
    event: i32,
}

enum Phase {
    Begin,
    Evaluate { script: ScriptCursor, after_drop: bool },
    AfterDrop,
    AfterStart { check_idle: bool },
    AfterCamouflage(Option<crate::ids::ActionHandle>),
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
            out: EeUnitsAIStepOut {
                path: 0,
                action: EEUnitActionID::kActionInvalid,
                first: u32::MAX,
                second: u32::MAX,
            },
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
                    let unit = step.read_ai();
                    self.id = unit.id;
                    self.before = [unit.state.command as u32, unit.state.next_trigger_time as u32, time as u32];
                    self.capture = step.capture;
                    if let Some(mut action) = step.gather_action(&unit) {
                        if action == EEUnitActionID::kActionIdle {
                            let Some(next) = step.resume_gather(unit.goal, time as u32) else {
                                self.out.path = 3;
                                continue;
                            };
                            action = next;
                        }
                        self.out.path = 1;
                        self.out.action = action;
                        self.phase = Phase::AfterStart { check_idle: false };
                        return Some(Effect::Start(action));
                    } else if unit.command.is_none() {
                        self.out.path = 2;
                    } else if unit.state.waiting(time) {
                        self.out.path = 3;
                    } else {
                        self.out.path = 4;
                        self.phase =
                            Phase::Evaluate { script: ScriptCursor::new(step.world, unit.command), after_drop: false };
                    }
                }
                Phase::Evaluate { mut script, after_drop } => {
                    let result = match step.evaluate(&mut script, event.take()) {
                        Continue(asked) => {
                            self.phase = Phase::Evaluate { script, after_drop };
                            return Some(Effect::Check(asked));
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
                            // A failed detour or a crowded target would otherwise
                            // enter the generic return-to-contact decision and
                            // then go idle.
                            if !after_drop
                                && script::action_kind_in(&step.world.scripts, action)
                                    == Some(EEUnitActionID::kActionShouldIReturnToInitialContactLocation)
                            {
                                let detour = self.before[0] == EEUnitActionID::kActionRepathAroundObstacle as u32;
                                let reach = self.before[0] == EEUnitActionID::kActionReacquireEnemyUnit as u32;
                                if detour && step.defer_fishing() {
                                    continue;
                                }
                                if (detour || reach) && step.retry_attack(reach) {
                                    self.phase = Phase::AfterStart { check_idle: false };
                                    // It may stand close enough by now.
                                    return Some(Effect::Start(EEUnitActionID::kActionCheckRange));
                                }
                            }
                            self.phase = Phase::AfterCamouflage(action);
                            return Some(Effect::Camouflage(action));
                        }
                        _ => {}
                    }
                }
                Phase::AfterDrop => {
                    let unit = step.read_ai();
                    if unit.goal.is_none() {
                        self.phase = Phase::AfterStart { check_idle: true };
                        return Some(Effect::Start(EEUnitActionID::kActionIdle));
                    }
                    self.phase =
                        Phase::Evaluate { script: ScriptCursor::new(step.world, unit.command), after_drop: true };
                }
                Phase::AfterStart { check_idle } => {
                    if check_idle {
                        self.phase = Phase::CheckIdle;
                    }
                    return Some(Effect::Changed(Box::new(ActionChange::for_unit(step.world, step.unit()))));
                }
                Phase::AfterCamouflage(action) => {
                    self.phase = Phase::CheckIdle;
                    #[cfg(not(test))]
                    if let Some(kind) = crate::units::script::action_kind_in(&step.world.scripts, action) {
                        let handle = step.handle;
                        crate::units::cu_body::announce_action(step.world, handle, kind);
                    }
                    return Some(Effect::Changed(Box::new(step.change_command(action))));
                }
                Phase::CheckIdle => {
                    if step.read_ai().state.command == EEUnitActionID::kActionIdle {
                        UnitEdit::NextTriggerTime(self.before[2].wrapping_add(IDLE_TRIGGER_DELAY))
                            .apply_in(step.world, step.unit());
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

impl UnitStep<'_> {
    /// Neither a blocked detour nor a crowd around the target ends a
    /// player's attack order. Start it afresh, so that the unit looks for
    /// another place. `reach` is a failed reach check, which has other causes
    /// until the attempts run out.
    fn retry_attack(&mut self, reach: bool) -> bool {
        use crate::combat::{cg_query::MAX_REACH_ATTEMPTS, goal_attack::obeys_attack_order};
        let goal = self.world.units().get_by_handle(self.handle).and_then(|u| u.complex.goal_state);
        let attempts = self.world.goals().get(goal).map_or(0, |order| order.path_attempts as u32);
        if reach && attempts <= MAX_REACH_ATTEMPTS || !obeys_attack_order(self.world, self.handle, goal) {
            return false;
        }
        if let Some(motion) = self.motion() {
            motion.stop_for_collision();
        }
        self.clear_blocked_route();
        crate::units::goal_obj::update_attempts(self.world.goals_mut(), goal, 0, None, true);
        true
    }
}

#[cfg(not(test))]
impl Effect {
    /// Only conditions supply a result to the next borrowed AI phase.
    pub(super) fn deliver(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<crate::ids::UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<Answer> {
        match self {
            Effect::Check(asked) => {
                let trigger = asked.condition().event;
                let event = crate::units::cls_host::finish_condition(owner, asked, sim_world);
                return Some(Answer { trigger, event });
            }
            Effect::Start(action) => {
                crate::units::uai_fwd_view::start_action(owner, unit, action, sim_world);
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

    /// Obstacle detected, and no more waypoints: two triggers that the records leave open.
    const OBSTACLE: EEUnitTriggerID = EEUnitTriggerID::kTriggerObstacleDetected;
    const WAYPOINTS: EEUnitTriggerID = EEUnitTriggerID::kTriggerNoMoreWaypoints;

    #[test]
    fn ai_reads_the_current_goal_and_trigger_from_the_supplied_world() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.rts.unit_id = 55;
        unit.complex.is_citizen = true;
        unit.complex.next_trigger_time = u32::MAX;
        let goal = crate::units::goal_obj::goal_new_in(&mut world, EEUnitGoalKind::kGoalGather, false, 12);
        unit.complex.goal_state = Some(goal);
        let (id, _) = world.units_mut().insert(unit, true);
        let read = |w: &crate::World| AIUnit::read(w, crate::world::UnitView::from_world_id(w, id).unwrap());
        let first = read(&world);
        assert_eq!(first.id, 55);
        assert!(first.is_citizen);
        assert_eq!(
            first.state,
            EeUnitsAIState {
                command: EEUnitActionID::kActionInvalid,
                next_trigger_time: i64::from(u32::MAX),
                goal_kind: Some(EEUnitGoalKind::kGoalGather)
            }
        );
        let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
        cx.goal_state = None;
        cx.next_trigger_time = 9;
        assert_eq!(
            read(&world).state,
            EeUnitsAIState { command: EEUnitActionID::kActionInvalid, next_trigger_time: 9, goal_kind: None }
        );
    }
    #[test]
    fn gather_inactivity_does_not_reuse_a_previous_action() {
        let mut world = crate::World::new();
        let (id, object) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        world.units_mut().get_mut(id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        assert_eq!(inactive_action(&world, world.units().get(id).unwrap().complex.goal_state), None);
        let goal = crate::units::goal_obj::goal_new_in(&mut world, EEUnitGoalKind::kGoalGather, false, 0);
        world.units_mut().get_mut(id).unwrap().complex.goal_state = Some(goal);
        assert_eq!(inactive_action(&world, world.units().get(id).unwrap().complex.goal_state), None);
        world.goals_mut().get_mut(goal).unwrap().is_active = false;
        assert_eq!(
            inactive_action(&world, world.units().get(id).unwrap().complex.goal_state),
            Some(EEUnitActionID::kActionIdle)
        );
        let action = |world: &mut crate::World| {
            let step = UnitStep::new(world, object, false);
            step.gather_action(&step.read_ai())
        };
        assert_eq!(action(&mut world), None);
        world.units_mut().get_mut(id).unwrap().complex.is_citizen = true;
        assert_eq!(action(&mut world), Some(EEUnitActionID::kActionIdle));
        crate::units::goal_obj::dealloc_in(&mut world, goal);
        assert_eq!(
            inactive_action(&world, world.units().get(id).unwrap().complex.goal_state),
            Some(EEUnitActionID::kActionInvalid)
        );
        world.units_mut().get_mut(id).unwrap().complex.goal_state = None;
        assert_eq!(inactive_action(&world, world.units().get(id).unwrap().complex.goal_state), None);
    }

    #[test]
    fn condition_uses_live_id_but_step_keeps_initial_id_even_after_removal() {
        let mut world = crate::World::new();
        let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.rts.unit_id = 25;
        unit.complex.next_trigger_time = 123;
        let mut expected = crate::units::notes::Notes::default();
        let condition = AiNote::Condition { trigger: OBSTACLE, event: 7 };
        let step = AiNote::Step {
            id: 17,
            before: [42, 100, 101],
            out: EeUnitsAIStepOut { path: 4, action: EEUnitActionID::kActionInvalid, first: 1, second: u32::MAX },
        };
        UnitStep::new(&mut world, handle, false).note_ai(condition);
        UnitStep::new(&mut world, handle, true).note_ai(condition);
        UnitStep::new(&mut world, handle, true).note_ai(step);
        expected.state(STATE_CONDITION, 25, &[OBSTACLE as u32, 7]);
        expected.state(STATE_AI_STEP, 17, &[42, 100, 101, 4, 0, 1, u32::MAX, 0, 123]);
        world.units_mut().remove(key);
        UnitStep::new(&mut world, handle, true).note_ai(condition);
        UnitStep::new(&mut world, handle, true).note_ai(step);
        expected.state(STATE_CONDITION, 0, &[OBSTACLE as u32, 7]);
        expected.state(STATE_AI_STEP, 17, &[42, 100, 101, 4, 0, 1, u32::MAX, 0, 0]);
        assert_eq!(world.unit_notes().commit(77), expected.commit(77));
    }

    fn action(w: &mut crate::World, kind: EEUnitActionID, triggers: Vec<Trigger>) -> Option<crate::ids::ActionHandle> {
        let mut script = script::Script::default();
        script.actions.insert(kind, Box::new(script::Action::new(kind)));
        w.scripts.publish_action(&(kind as u32).to_le_bytes(), script, triggers)
    }

    fn add_unit(
        w: &mut crate::World,
        command: Option<crate::ids::ActionHandle>,
    ) -> (crate::ids::UnitId, crate::ids::UnitHandle) {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.rts.unit_id = 17;
        u.complex.next_trigger_time = 0;
        let (id, handle) = w.units_mut().insert(u, true);
        UnitEdit::Command(command).apply_in(w, handle);
        (id, handle)
    }

    /// A trigger that the scripts under test name but never reach.
    const THIRD: EEUnitTriggerID = EEUnitTriggerID::kTriggerAlwaysTrue;

    fn command(tag: usize) -> crate::ids::ActionHandle {
        crate::ids::ActionHandle::fixture(tag)
    }

    fn triggered(ids: &[EEUnitTriggerID], target: Option<crate::ids::ActionHandle>) -> Trigger {
        Trigger {
            conditions: ids.to_vec(),
            all_of: true,
            true_id: EEUnitActionID::kActionIdle,
            true_action: target,
            ..Default::default()
        }
    }

    #[test]
    fn all_of_stops_at_the_first_false_and_any_of_at_the_first_true() {
        let t = Trigger {
            false_id: EEUnitActionID::kActionIdle,
            false_action: Some(command(22)),
            ..triggered(&[OBSTACLE, WAYPOINTS, THIRD], Some(command(21)))
        };
        let mut all = ScriptCursor::over(Arc::new(vec![t.clone()]));
        assert_eq!(all.advance(None), Continue(OBSTACLE));
        assert_eq!(all.advance(Some(1)), Continue(WAYPOINTS));
        assert_eq!(all.advance(Some(0)), Break(Evaluation::Command(Some(command(22)))));
        let mut any = ScriptCursor::over(Arc::new(vec![Trigger { all_of: false, any_of: true, ..t }]));
        assert_eq!(any.advance(None), Continue(OBSTACLE));
        assert_eq!(any.advance(Some(0)), Continue(WAYPOINTS));
        assert_eq!(any.advance(Some(1)), Break(Evaluation::Command(Some(command(21)))));
    }

    #[test]
    fn handled_goal_survives_a_later_failed_condition_only_when_the_branch_picks() {
        for false_id in [EEUnitActionID::kActionInvalid, EEUnitActionID::kActionIdle] {
            let t = Trigger { false_id, any_of: true, ..triggered(&[OBSTACLE, WAYPOINTS], Some(command(21))) };
            let mut all = ScriptCursor::over(Arc::new(vec![t]));
            assert_eq!(all.advance(None), Continue(OBSTACLE));
            assert_eq!(all.advance(Some(2)), Continue(WAYPOINTS));
            let expected = if false_id == EEUnitActionID::kActionInvalid {
                Evaluation::NoAction
            } else {
                Evaluation::GoalFinished
            };
            assert_eq!(all.advance(Some(0)), Break(expected));
        }
    }

    #[test]
    fn script_skips_disabled_and_unlinked_branches_and_stops_at_the_first_pick() {
        let mut w = crate::World::new();
        let disabled = Trigger { all_of: false, ..triggered(&[OBSTACLE], Some(command(42))) };
        let missing = Trigger { true_id: EEUnitActionID::kActionInvalid, ..triggered(&[WAYPOINTS], Some(command(42))) };
        let any = Trigger {
            any_of: true,
            false_id: EEUnitActionID::kActionIdle,
            false_action: Some(command(19)),
            ..Default::default()
        };
        let script = action(
            &mut w,
            EEUnitActionID::kActionTakeoff,
            vec![disabled, missing, any, triggered(&[], Some(command(99)))],
        );
        let mut cursor = ScriptCursor::new(&w, script);
        assert_eq!(cursor.advance(None), Continue(WAYPOINTS));
        // The second trigger found a finished goal, which the third one's pick does not see.
        assert_eq!(cursor.advance(Some(2)), Break(Evaluation::Command(Some(command(19)))));
        assert_eq!(ScriptCursor::new(&w, Some(command(1))).advance(None), Break(Evaluation::NoAction));
    }

    #[test]
    fn each_condition_uses_the_live_class_and_camouflage_precedes_the_command_change() {
        let mut w = crate::World::new();
        let idle = action(&mut w, EEUnitActionID::kActionIdle, vec![]);
        let command = action(&mut w, EEUnitActionID::kActionTakeoff, vec![triggered(&[OBSTACLE, WAYPOINTS], idle)]);
        let (id, handle) = add_unit(&mut w, command);
        let mut ai = AiStep::new();
        assert_eq!(
            ai.advance(UnitStep::new(&mut w, handle, true), None),
            Some(Effect::Check(Asked::open(None, OBSTACLE)))
        );
        let key = crate::ids::ClassId::new(2);
        let class = w.unit_classes_mut().insert(key, crate::world::UnitClass::new());
        w.units_mut().get_mut(id).unwrap().unit.unit_class = Some(key);
        let answer = Some(Answer { trigger: OBSTACLE, event: 1 });
        assert_eq!(
            ai.advance(UnitStep::new(&mut w, handle, true), answer),
            Some(Effect::Check(Asked::open(Some(class), WAYPOINTS)))
        );
        let answer = Some(Answer { trigger: WAYPOINTS, event: 1 });
        assert_eq!(ai.advance(UnitStep::new(&mut w, handle, true), answer), Some(Effect::Camouflage(idle)));
        assert_eq!(crate::world::UnitView::from_world_id(&w, id).unwrap().command_key(), command);
        w.units_mut().get_mut(id).unwrap().unit.unit_class = None;
        assert_eq!(
            ai.advance(UnitStep::new(&mut w, handle, true), None),
            Some(Effect::Changed(ActionChange::for_unit(&w, handle).into()))
        );
        assert_eq!(crate::world::UnitView::from_world_id(&w, id).unwrap().command_key(), idle);
        assert_eq!(ai.advance(UnitStep::new(&mut w, handle, true), None), None);
        assert_eq!(w.units().get(id).unwrap().complex.next_trigger_time, 350);
        let mut expected = crate::units::notes::Notes::default();
        expected.state(STATE_CONDITION, 17, &[OBSTACLE as u32, 1]);
        expected.state(STATE_CONDITION, 17, &[WAYPOINTS as u32, 1]);
        expected.state(STATE_AI_STEP, 17, &[1000, 0, 0, 4, 0, 1, u32::MAX, 5000, 350]);
        assert_eq!(w.unit_notes().commit(77), expected.commit(77));
    }

    #[test]
    fn triggers_known_from_the_records_are_answered_and_noted_within_one_step() {
        const ALWAYS_TRUE: EEUnitTriggerID = EEUnitTriggerID::kTriggerAlwaysTrue;
        const HAS_GOAL: EEUnitTriggerID = EEUnitTriggerID::kTriggerUnitHasGoal;
        let mut w = crate::World::new();
        let goal = triggered(&[HAS_GOAL], Some(command(21)));
        let open = triggered(&[ALWAYS_TRUE, OBSTACLE], Some(command(21)));
        let command = action(&mut w, EEUnitActionID::kActionTakeoff, vec![goal.clone(), open]);
        let quiet = action(&mut w, EEUnitActionID::kActionFly, vec![goal]);
        let (_, handle) = add_unit(&mut w, command);
        let mut expected = crate::units::notes::Notes::default();
        let effect = AiStep::new().advance(UnitStep::new(&mut w, handle, true), None);
        assert_eq!(effect, Some(Effect::Check(Asked::open(None, OBSTACLE))));
        expected.state(STATE_CONDITION, 17, &[HAS_GOAL as u32, 0]);
        expected.state(STATE_CONDITION, 17, &[ALWAYS_TRUE as u32, 1]);
        UnitEdit::Command(quiet).apply_in(&mut w, handle);
        assert_eq!(AiStep::new().advance(UnitStep::new(&mut w, handle, true), None), None);
        expected.state(STATE_CONDITION, 17, &[HAS_GOAL as u32, 0]);
        let fly = EEUnitActionID::kActionFly as u32;
        expected.state(STATE_AI_STEP, 17, &[fly, 0, 0, 4, 0, 0, u32::MAX, fly, 0]);
        assert_eq!(w.unit_notes().commit(77), expected.commit(77));
    }

    #[test]
    fn dropping_a_goal_reloads_the_live_script_but_does_not_drop_twice() {
        let mut w = crate::World::new();
        let command = action(&mut w, EEUnitActionID::kActionTakeoff, vec![triggered(&[OBSTACLE], None)]);
        let replacement = action(&mut w, EEUnitActionID::kActionFly, vec![triggered(&[WAYPOINTS], None)]);
        let (id, handle) = add_unit(&mut w, command);
        let mut ai = AiStep::new();
        assert_eq!(
            ai.advance(UnitStep::for_tick(&mut w, handle), None),
            Some(Effect::Check(Asked::open(None, OBSTACLE)))
        );
        let answer = Some(Answer { trigger: OBSTACLE, event: 2 });
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), answer), Some(Effect::DropGoals));
        let goal = w.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
        w.units_mut().get_mut(id).unwrap().complex.goal_state = Some(goal);
        UnitEdit::Command(replacement).apply_in(&mut w, handle);
        assert_eq!(
            ai.advance(UnitStep::for_tick(&mut w, handle), None),
            Some(Effect::Check(Asked::open(None, WAYPOINTS)))
        );
        let answer = Some(Answer { trigger: WAYPOINTS, event: 2 });
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), answer), None);
        assert_eq!((ai.out.first, ai.out.second), (2, 2));
    }

    #[test]
    fn a_replacement_script_can_change_the_command_on_the_second_pass() {
        let mut w = crate::World::new();
        let idle = action(&mut w, EEUnitActionID::kActionIdle, vec![]);
        let command = action(&mut w, EEUnitActionID::kActionTakeoff, vec![triggered(&[OBSTACLE], None)]);
        let replacement = action(&mut w, EEUnitActionID::kActionFly, vec![triggered(&[], idle)]);
        let (id, handle) = add_unit(&mut w, command);
        let mut ai = AiStep::new();
        assert_eq!(
            ai.advance(UnitStep::for_tick(&mut w, handle), None),
            Some(Effect::Check(Asked::open(None, OBSTACLE)))
        );
        let answer = Some(Answer { trigger: OBSTACLE, event: 2 });
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), answer), Some(Effect::DropGoals));
        let goal = w.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
        w.units_mut().get_mut(id).unwrap().complex.goal_state = Some(goal);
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
        assert_eq!(w.units().get(id).unwrap().complex.next_trigger_time, 0);
    }

    #[test]
    fn dropping_the_last_goal_starts_idle_and_checks_the_new_command() {
        let mut w = crate::World::new();
        let command = action(&mut w, EEUnitActionID::kActionTakeoff, vec![triggered(&[OBSTACLE], None)]);
        let idle = action(&mut w, EEUnitActionID::kActionIdle, vec![]);
        let (id, handle) = add_unit(&mut w, command);
        let mut ai = AiStep::new();
        assert_eq!(
            ai.advance(UnitStep::for_tick(&mut w, handle), None),
            Some(Effect::Check(Asked::open(None, OBSTACLE)))
        );
        let answer = Some(Answer { trigger: OBSTACLE, event: 2 });
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), answer), Some(Effect::DropGoals));
        assert_eq!(
            ai.advance(UnitStep::for_tick(&mut w, handle), None),
            Some(Effect::Start(EEUnitActionID::kActionIdle))
        );
        UnitEdit::Command(idle).apply_in(&mut w, handle);
        assert_eq!(
            ai.advance(UnitStep::for_tick(&mut w, handle), None),
            Some(Effect::Changed(ActionChange::for_unit(&w, handle).into()))
        );
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), None), None);
        assert_eq!((ai.out.first, ai.out.second), (2, u32::MAX));
        assert_eq!(w.units().get(id).unwrap().complex.next_trigger_time, 350);
    }

    #[test]
    fn final_ai_phase_resolves_the_class_installed_by_the_action_callback() {
        let mut world = crate::World::new();
        let (id, unit) = add_unit(&mut world, None);
        let mut ai = AiStep::new();
        ai.phase = Phase::AfterStart { check_idle: false };
        assert!(matches!(ai.tick(&mut world, unit, None), Continue(Effect::Changed(_))));
        let class = crate::ids::ClassId::new(1);
        world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
        world.units_mut().get_mut(id).unwrap().unit.unit_class = Some(class);
        assert!(matches!(ai.tick(&mut world, unit, None), Break(Some(_))));
    }

    fn fishing_boat(w: &mut crate::World) -> (crate::ids::UnitId, crate::ids::UnitHandle, crate::ids::GoalId) {
        use crate::unit_ids::EEUnitCategory;
        use crate::units::{
            gather::Edit, goal_obj::GoalSeed, goals::EeUnitsGoalQueue, player_kind::EeUnitsPlayerKindTag,
        };
        w.set_standalone_rate(40, 1.);
        w.goals_mut().enable_fixture_orders();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let mut human = Box::new(crate::world::Player::new());
        human.kind.kind = EeUnitsPlayerKindTag::Human;
        w.set_player(player, human);
        let class = ee_data::known::unit::S02_FISHING_BOAT_STONE;
        let mut boat = crate::world::UnitClass::new();
        boat.fields.category = EEUnitCategory::kUnitCategoryNavalCitizen;
        boat.fields.domains = crate::unit_ids::Domains::SEA;
        w.unit_classes_mut().insert(class, boat);
        let command = action(w, EEUnitActionID::kActionPrepareToMove, vec![]);
        let (key, unit) = add_unit(w, command);
        let goal = GoalSeed::Gather { resource: None, storage: None }.insert_in(w, false).unwrap();
        let boat = w.units_mut().get_mut(key).unwrap();
        boat.rts.is_valid = true;
        boat.rts.player = Some(player);
        boat.unit.unit_class = Some(class);
        boat.unit.hit_points = 20;
        boat.waypoints = Some(Box::default());
        boat.complex.is_citizen = true;
        boat.complex.goal_state = Some(goal);
        boat.push_owned_goal_queue(Box::new(EeUnitsGoalQueue::default()));
        boat.owned_goal_queue_mut(0).unwrap().goals = vec![Some(goal)];
        Edit::WaitingArea([59., 128., 0.]).apply_in(w.goals_mut(), goal);
        Edit::Wait.apply_in(w.goals_mut(), goal);

        (key, unit, goal)
    }

    fn boat_tick(w: &mut crate::World, unit: crate::ids::UnitHandle, now: i32) -> Option<Effect> {
        w.update_physics(|p| p.game_time = now);
        AiStep::new().advance(UnitStep::for_tick(w, unit), None)
    }

    #[test]
    fn clipped_fishing_routes_wait_then_resume_without_retiring_the_job() {
        use crate::units::{
            gather::GatherHost,
            rust_goal::{EeUnitsGoalHost, OpHost},
        };
        use crate::world::game_hooks::{GameWorld, TestOwner};
        use EEUnitActionID::*;

        let owner: &dyn GameWorld = &TestOwner::default();
        let table = EeUnitsGoalHost::default();
        let mut host = OpHost::with_owner(&table, owner);
        owner.update(|w| {
            let (key, unit, goal) = fishing_boat(w);
            for (start, cargo, has_path, next) in [
                (10000, 0, true, kActionFindNewResource),
                (20000, 5, true, kActionFindNewStorage),
                (30000, 5, false, kActionFindNewStorage),
            ] {
                w.units_mut().get_mut(key).unwrap().unit.resource_amount = cargo;
                w.goals_mut().get_mut(goal).unwrap().path_attempts = 4;
                w.update_physics(|p| p.game_time = start);
                if has_path {
                    UnitStep::for_tick(w, unit).append_waypoint([57., 121., 0.], false);
                    assert_eq!(w.units().get(key).unwrap().waypoints.as_ref().unwrap().len(), 1);
                }
                host.path_taken(goal, unit, w);
                assert!(!w.goals().get(goal).unwrap().is_active);
                assert_eq!(boat_tick(w, unit, start + 1), None);
                assert_eq!(boat_tick(w, unit, start + 2999), None);
                assert_eq!(w.goals().get(goal).unwrap().path_attempts, 4);
                assert_eq!(boat_tick(w, unit, start + 3000), Some(Effect::Start(next)));
                let boat = w.units().get(key).unwrap();
                assert_eq!(boat.owned_goal_queue(0).unwrap().goals, [Some(goal)]);
                assert_eq!(boat.unit.resource_amount, cargo);
                assert!(boat.waypoints.as_ref().is_none_or(|path| path.is_empty()));
                assert!(w.goals().get(goal).unwrap().is_active);
                assert_eq!(w.goals().get(goal).unwrap().path_attempts, 0);
            }
        });
    }

    #[test]
    fn failed_fishing_detour_waits_instead_of_returning_to_contact() {
        use EEUnitActionID::*;
        let mut world = crate::World::new();
        let (key, unit, goal) = fishing_boat(&mut world);
        let give_up = action(&mut world, kActionShouldIReturnToInitialContactLocation, vec![]);
        let failure = Trigger {
            true_id: kActionShouldIReturnToInitialContactLocation,
            ..triggered(&[EEUnitTriggerID::kTriggerAlwaysTrue], give_up)
        };
        let repath = action(&mut world, kActionRepathAroundObstacle, vec![failure]);
        UnitEdit::Command(repath).apply_in(&mut world, unit);
        assert_eq!(boat_tick(&mut world, unit, 1000), None);
        assert!(!world.goals().get(goal).unwrap().is_active);
        assert_eq!(crate::world::UnitView::from_world_id(&world, key).unwrap().command_key(), repath);
        assert_eq!(boat_tick(&mut world, unit, 3999), None);
        assert_eq!(boat_tick(&mut world, unit, 4000), Some(Effect::Start(kActionFindNewResource)));
    }

    #[test]
    fn a_crowd_does_not_end_a_players_attack_order() {
        use crate::units::player_kind::EeUnitsPlayerKindTag::{Computer, Human};
        use crate::world::GoalKind;
        use EEUnitActionID::*;
        let mut world = crate::World::new();
        let (key, unit, _) = fishing_boat(&mut world);
        let player = world.units().get(key).unwrap().rts.player.unwrap();
        world.units_mut().get_mut(key).unwrap().complex.is_citizen = false;
        let idle = action(&mut world, kActionIdle, vec![]);
        let (enemy, target) = add_unit(&mut world, idle);
        let give_up = action(&mut world, kActionShouldIReturnToInitialContactLocation, vec![]);
        let mut failing = |command| {
            let failure = Trigger {
                true_id: kActionShouldIReturnToInitialContactLocation,
                ..triggered(&[EEUnitTriggerID::kTriggerAlwaysTrue], give_up)
            };
            action(&mut world, command, vec![failure])
        };
        let [repath, reacquire] = [kActionRepathAroundObstacle, kActionReacquireEnemyUnit].map(&mut failing);
        let mut now = 1000;
        for (command, ordered, kind, attempts, life, retries) in [
            (repath, true, Human, 1, 20, true),
            (reacquire, true, Human, 26, 20, true),
            // no route at all: the attempts are not used up
            (reacquire, true, Human, 3, 20, false),
            // a target the unit chose itself, a computer player's unit, a dead target
            (repath, false, Human, 1, 20, false),
            (repath, true, Computer, 1, 20, false),
            (repath, true, Human, 1, 0, false),
        ] {
            let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, ordered, 0);
            let attack = crate::combat::goal_attack::EeCombatAttackGoal {
                target: Some(target),
                sidestep: 1,
                ..Default::default()
            };
            let order = world.goals_mut().get_mut(goal).unwrap();
            order.state = GoalKind::AttackUnit(attack);
            order.path_attempts = attempts;
            world.player_mut(player).unwrap().kind.kind = kind;
            world.units_mut().get_mut(enemy).unwrap().unit.hit_points = life;
            let u = world.units_mut().get_mut(key).unwrap();
            u.complex.goal_state = Some(goal);
            u.owned_goal_queue_mut(0).unwrap().goals = vec![Some(goal)];
            UnitEdit::Command(command).apply_in(&mut world, unit);
            now += 1000;
            let retried = boat_tick(&mut world, unit, now) == Some(Effect::Start(kActionCheckRange));
            assert_eq!(retried, retries, "{ordered} {kind:?} {attempts} {life}");
            let left = world.goals().get(goal).unwrap().path_attempts;
            assert_eq!(left, if retries { 0 } else { attempts });
        }
    }

    #[test]
    fn a_fishing_retry_obeys_shift_stop_and_owner_changes() {
        use crate::units::player_kind::EeUnitsPlayerKindTag;
        let mut world = crate::World::new();
        let (key, unit, goal) = fishing_boat(&mut world);
        world.update_physics(|p| p.game_time = 300);
        let next = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
        assert!(UnitStep::for_tick(&mut world, unit).defer_fishing());
        let boat = world.units_mut().get_mut(key).unwrap();
        let owner = boat.rts.player.unwrap();
        boat.owned_goal_queue_mut(0).unwrap().goals.push(Some(next));
        // Idle finishes only the current job. The queued move can run immediately.
        assert_eq!(boat_tick(&mut world, unit, 301), Some(Effect::Start(EEUnitActionID::kActionIdle)));
        assert_eq!(world.units().get(key).unwrap().owned_goal_queue(0).unwrap().goals, [Some(goal), Some(next)]);
        assert!(!UnitStep::for_tick(&mut world, unit).defer_fishing());

        world.units_mut().get_mut(key).unwrap().owned_goal_queue_mut(0).unwrap().goals.pop();
        world.player_mut(owner).unwrap().kind.kind = EeUnitsPlayerKindTag::Computer;
        assert!(!UnitStep::for_tick(&mut world, unit).defer_fishing());
        assert_eq!(boat_tick(&mut world, unit, 302), Some(Effect::Start(EEUnitActionID::kActionIdle)));
        world.player_mut(owner).unwrap().kind.kind = EeUnitsPlayerKindTag::Human;

        let boat = world.units_mut().get_mut(key).unwrap();
        boat.complex.goal_state = None;
        boat.owned_goal_queue_mut(0).unwrap().goals.clear();
        assert_eq!(boat_tick(&mut world, unit, 4000), None);
    }

    #[test]
    fn no_command_and_gather_restart_both_skip_the_final_idle_read() {
        let mut w = crate::World::new();
        let (id, handle) = add_unit(&mut w, None);
        let mut ai = AiStep::new();
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), None), None);
        assert_eq!(ai.out.path, 2);
        let goal = crate::units::goal_obj::goal_new_in(&mut w, EEUnitGoalKind::kGoalGather, false, 0);
        w.goals_mut().get_mut(goal).unwrap().is_active = false;
        let cx = &mut w.units_mut().get_mut(id).unwrap().complex;
        cx.goal_state = Some(goal);
        cx.is_citizen = true;
        let mut ai = AiStep::new();
        assert_eq!(
            ai.advance(UnitStep::for_tick(&mut w, handle), None),
            Some(Effect::Start(EEUnitActionID::kActionIdle))
        );
        assert_eq!(
            ai.advance(UnitStep::for_tick(&mut w, handle), None),
            Some(Effect::Changed(ActionChange::for_unit(&w, handle).into()))
        );
        assert_eq!(ai.advance(UnitStep::for_tick(&mut w, handle), None), None);
        assert_eq!((ai.out.path, ai.out.action), (1, EEUnitActionID::kActionIdle));
    }
}
