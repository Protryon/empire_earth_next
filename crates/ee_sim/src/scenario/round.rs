//! `EEScenarioManager::Update`, each physics tick: the dialog queue, the clocks, and every 500 ms while a human
//! plays the trigger round (each trigger's `Evaluate`, the due timed effects run once each, the run ones erased,
//! the chat text cleared), then any pending cinematic exit. The manager state is read again after
//! every callback (an effect may start or end a cinematic, show a dialog, schedule or re-arm a timed effect).

#![allow(clippy::unnecessary_cast)]

use super::sm_capture::{EeScenarioCapTriggerBefore, TriggerCapture};
use super::trigger_members::{Evaluation, TriggerCall, TriggerCheck};
use super::{lists::ScenarioElementKind, manager::EeScenarioManagerFields, store::ScenarioManager};
use crate::ids::ScenarioElementId;

pub const TRIGGER_INTERVAL: f32 = 500.0;

/// Resume a round at the next numeric position. The count is fixed, but the
/// IDs, clock and timed queue must be read again after every gameplay call.
pub(super) struct TriggerRound {
    triggers: std::ops::Range<usize>,
    next_effect: usize,
}

#[derive(Debug, PartialEq)]
pub(super) enum Due {
    Trigger(usize),
    Effect(ScenarioElementId, bool),
}

impl TriggerRound {
    pub(super) fn start(manager: &ScenarioManager) -> Option<Self> {
        (manager.fields.mTriggerTimer >= TRIGGER_INTERVAL)
            .then(|| Self { triggers: 0..manager.lists.list(ScenarioElementKind::Triggers).len(), next_effect: 0 })
    }

    /// Consume only the work before the next callback. No arena reference
    /// escapes. Finishing the scan commits the cleanup before capture.
    pub(super) fn next(&mut self, manager: &mut ScenarioManager, cinematic: bool) -> Option<Due> {
        if let Some(index) = self.triggers.next() {
            return Some(Due::Trigger(index));
        }
        let time = manager.fields.mTime;
        let effects = manager.lists.list(ScenarioElementKind::Effects);
        while let Some(entry) = manager.timed.entries.get_mut(self.next_effect) {
            self.next_effect += 1;
            // A NaN clock makes no entry due.
            if entry.mTime as f32 <= time && !entry.mHasRun && (!cinematic || entry.mIsInCinematic) {
                if let Some(&effect) = effects.get(entry.mEffectIndex as usize) {
                    entry.mHasRun = true;
                    return Some(Due::Effect(effect, entry.mIsInCinematic));
                }
            }
        }
        manager.timed.erase_run();
        manager.fields.mTriggerTimer = 0.;
        manager.data.mLastChatText.clear();
        None
    }
}

/// A camera move may change the timer. Only decide whether a round is due
/// after the move returns, keeping the original human-player decision.
pub(super) enum Tick {
    MoveCamera,
    Ready(TriggerRound),
    Idle,
}

pub(super) fn advance(manager: &mut ScenarioManager, tick_ms: f32, speed: f32, cinematic: bool, human: bool) -> Tick {
    let delta = if cinematic { tick_ms / speed } else { tick_ms };
    manager.fields.mTime += delta;
    manager.fields.mTriggerTimer += delta;
    if !human {
        Tick::Idle
    } else if manager.fields.mIsMovingCamera && manager.fields.mTriggerTimer >= 0. {
        Tick::MoveCamera
    } else {
        TriggerRound::start(manager).map_or(Tick::Idle, Tick::Ready)
    }
}

pub use crate::units::player_econ::PopulationRules;

/// Optional session data for headerless conditions and effects. Missing
/// dependencies are errors only when their predicates are reached.
#[derive(Clone, Copy, Default)]
pub struct OfflineInputs<'a> {
    /// Campaign sound prefix, for example `een1ve1s_`.
    /// This prefix is also stored in queued dialogue in a saved game.
    pub sound_prefix: &'a [u8],
    pub continents: Option<&'a crate::astar::cm::EeAStarCmRecord>,
    pub population: Option<PopulationRules>,
    /// The session's epoch range and deathmatch rules drive AI attack delays.
    pub game_options: Option<&'a crate::app::options_fields::EeAppOptionsFields>,
}

/// Standalone inputs for the manager update. The caller advances the physics
/// clock first and retains this state between ticks for daylight and cinematics.
pub struct OfflineRound {
    pub victory: crate::units::game_over::OfflineVictory,
    pub difficulty: i32,
    pub time_of_day: f32,
    pub speed: f32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RoundError {
    MissingSession,
    MissingManager,
    Trigger(super::trigger_members::TriggerError),
    Effect(super::effect::EffectError),
}

/// Both a recorded end request and a standalone round close the same
/// manager. The next tick still observes the cinematic transition.
pub(crate) fn end_cinematic(
    world: &mut crate::World,
    victory: crate::units::game_over::OfflineVictory,
) -> Result<bool, RoundError> {
    let manager = world.scenario().manager(victory.manager).ok_or(RoundError::MissingManager)?;
    if !victory.cinematic || manager.fields.mIsEndingCinematic {
        return Ok(false);
    }
    super::cinematic::end_offline(world, victory.manager);
    Ok(true)
}

impl OfflineRound {
    /// Immediate effects receive the victory state and clock, while a
    /// scheduled effect can also update this round's speed directly.
    #[cfg(not(test))]
    pub(crate) fn current_speed(&self, world: &crate::World) -> f32 {
        if self.victory.cinematic
            && world.scenario().manager(self.victory.manager).is_some_and(|m| m.speed_before_cinematic.is_some())
        {
            return world.standalone_speed().unwrap_or(self.speed);
        }
        self.speed
    }

    /// A paused session consumes the completion but waits to show another
    /// message. Ignore stale IDs, including messages from a replaced manager.
    pub fn complete_dialog(&self, world: &mut crate::World, dialog: DialogId, paused: bool) -> bool {
        DialogCompletion { id: dialog, paused }.apply(world, self.victory)
    }

    /// Request an immediate end. Move timers and drop cinematic messages
    /// once now. The update still runs in cinematic mode until its final step.
    pub fn end_cinematic(&self, world: &mut crate::World) -> Result<bool, RoundError> {
        end_cinematic(world, self.victory)
    }

    /// Run one unpaused tick without a published world header. Earlier work
    /// stays committed on failure. A rejected effect remains queued and the
    /// match result is not resolved on that tick.
    #[cfg(not(test))]
    pub fn run(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> Result<i64, RoundError> {
        self.run_with_inputs(owner, OfflineInputs::default(), sim_world)
    }
    /// Run with the same borrowed scenario data throughout the tick,
    /// including recursively evaluated objects and due effects.
    #[cfg(not(test))]
    pub fn run_with_inputs(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        inputs: OfflineInputs<'_>,
        sim_world: &mut crate::World,
    ) -> Result<i64, RoundError> {
        match OfflineRun::Round(self).drive(owner, inputs, sim_world)? {
            Completed::Round(result) => Ok(result),
            Completed::Trigger(_) => unreachable!("a round continues after its triggers"),
        }
    }
}

/// A single trigger uses the same condition, draw and commit loop as a
/// scheduled trigger. It stops before consuming any manager time or effects.
#[cfg(not(test))]
pub(super) enum OfflineRun<'a> {
    Round(&'a mut OfflineRound),
    Trigger(super::trigger_members::OfflineTrigger, usize),
}

#[cfg(not(test))]
pub(super) enum Completed {
    Round(i64),
    Trigger(bool),
}

#[cfg(not(test))]
impl OfflineRun<'_> {
    pub(super) fn drive(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        mut inputs: OfflineInputs<'_>,
        sim_world: &mut crate::World,
    ) -> Result<Completed, RoundError> {
        use super::trigger_members::{OfflineCheck, OfflineTrigger};
        use std::ops::ControlFlow::{Break, Continue};
        // The session belongs to the admitting store. Only arena objects
        // need to be resolved again after an external operation.
        let shared = owner.tick_session().ok_or(RoundError::MissingSession)?;
        enum Boundary {
            Trigger(TriggerCall),
            Effect(super::effect::EffectCall),
            Publish,
        }
        let mut check: Option<OfflineCheck> = None;
        let mut state = None;
        let mut effect: Option<super::effect::TimedEffect> = None;
        loop {
            // Conditions, random draws and effects can reenter. Keep the
            // cursor, never a reference to a manager, across those calls.
            let work = (|world: &mut crate::World| {
                inputs.population = inputs.population.or(world.population_rules);
                let mut scheduled = match &mut self {
                    Self::Trigger(trigger, index) => {
                        if check.is_none() {
                            check = Some(trigger.start(world, *index).map_err(RoundError::Trigger)?);
                        }
                        None
                    }
                    Self::Round(round) => {
                        if check.is_none() {
                            world.scenario().manager(round.victory.manager).ok_or(RoundError::MissingManager)?;
                        }
                        let (before, schedule) = state.get_or_insert_with(|| {
                            world.bind_offline_round(Some(round.victory));
                            round.speed = round.current_speed(world);
                            (
                                Some(round.victory.before(world)),
                                Schedule::offline(round.speed, world.saved_physics().mTickSeconds),
                            )
                        });
                        Some((round, before, schedule))
                    }
                };
                loop {
                    if let Some(active) = &mut check {
                        match active.advance(world, inputs).map_err(RoundError::Trigger)? {
                            Continue(call) => return Ok(Continue(Boundary::Trigger(call))),
                            Break(fired) if scheduled.is_none() => return Ok(Break(Completed::Trigger(fired))),
                            Break(_) => check = None,
                        }
                    }
                    let (round, before, schedule) = scheduled.as_mut().expect("scheduled scenario work");
                    let id = round.victory.manager;
                    if let Some(active) = effect.take() {
                        let selected = active.id;
                        match active.advance(
                            world,
                            &mut round.victory,
                            &mut round.time_of_day,
                            inputs,
                            Some((round.difficulty, &mut round.speed)),
                        ) {
                            Err(error) => {
                                let manager = world.scenario_mut().manager_mut(id).expect("checked manager");
                                schedule.cursor.reject(manager, selected);
                                return Err(RoundError::Effect(error));
                            }
                            Ok(Some(call)) => return Ok(Continue(Boundary::Effect(call))),
                            Ok(None) if world.has_outputs() => return Ok(Continue(Boundary::Publish)),
                            Ok(None) => {}
                        }
                    }
                    let source = Roster::Installed { cinematic: round.victory.cinematic };
                    match schedule.cursor.select(world, source, id, schedule.tick_ms, schedule.speed) {
                        Selection::Due(Due::Trigger(index)) => {
                            let trigger = OfflineTrigger {
                                manager: id,
                                difficulty: round.difficulty,
                                time_of_day: round.time_of_day,
                                cinematic: round.victory.cinematic,
                            };
                            check = Some(trigger.start(world, index).map_err(RoundError::Trigger)?);
                        }
                        Selection::Due(Due::Effect(selected, cinematic)) => {
                            // The scan and direct mutations share one borrow.
                            // Observers can replace the effect on delivery.
                            effect = Some(super::effect::TimedEffect::new(selected, cinematic));
                            if world.has_outputs() {
                                return Ok(Continue(Boundary::Publish));
                            }
                        }
                        Selection::Finished(exit) => {
                            if exit {
                                round.victory.cinematic = false;
                                super::cinematic::exit_offline(world, id, &mut round.speed);
                            }
                            let before = before.take().expect("one result phase");
                            return Ok(Break(Completed::Round(round.victory.resolve(world, before))));
                        }
                        Selection::Dialog => unreachable!("standalone dialogs commit locally"),
                        // No presentation callback or capture boundary to wait for.
                        Selection::Idle | Selection::CompletedRound | Selection::Camera => {}
                    }
                }
            })(sim_world)?;
            owner.flush_outputs_in(sim_world);
            match work {
                Break(result) => return Ok(result),
                Continue(Boundary::Trigger(call)) => {
                    check.as_mut().expect("pending trigger").resume(owner, shared, inputs, call, sim_world)
                }
                Continue(Boundary::Effect(call)) => effect = call.run(owner, shared, inputs, sim_world),
                Continue(Boundary::Publish) => {}
            }
        }
    }
}

/// The cursor owns indices only. Each resume borrows the live manager through
/// the next external call, including the first trigger when a round starts.
pub(super) enum Update {
    Start,
    OfflineStart,
    AfterDialog,
    AfterCamera,
    Scanning(TriggerRound),
    CheckEnding,
    Done,
}

/// Tick inputs remain fixed across a dialog or camera callback.
pub(super) struct Schedule {
    cursor: Update,
    pending: Option<ActiveTrigger>,
    tick_ms: f32,
    speed: f32,
}

impl Schedule {
    pub fn new(speed: f32, tick_seconds: f32) -> Self {
        Self { cursor: Update::Start, pending: None, tick_ms: tick_seconds * 1000., speed }
    }

    pub(super) fn offline(speed: f32, tick_seconds: f32) -> Self {
        Self { cursor: Update::OfflineStart, ..Self::new(speed, tick_seconds) }
    }

    pub(super) fn finished(&self) -> bool {
        matches!(self.cursor, Update::Done)
    }
}

/// The trigger and its pre-evaluation capture fields come from the same
/// generation. No arena borrow is retained by the caller.
#[derive(Debug, PartialEq)]
pub(super) struct Trigger {
    id: ScenarioElementId,
    time: f32,
    before: Option<EeScenarioCapTriggerBefore>,
    input: Evaluation,
}

struct ActiveTrigger {
    id: ScenarioElementId,
    check: TriggerCheck,
    capture: Option<TriggerCapture>,
}

impl Schedule {
    /// Start after publishing any preceding trigger. A capture callback can
    /// change the random seed or cinematic state before this evaluation.
    pub(super) fn start_trigger(
        &mut self,
        trigger: Trigger,
        scene: super::world_views::ScenarioContext<'_>,
        world: &crate::World,
    ) {
        let Trigger { id, time, before, input } = trigger;
        let capture = before.map(|before| TriggerCapture { id, before, time, seed: scene.seed(world) });
        self.pending =
            Some(ActiveTrigger { id, check: TriggerCheck::new(input, time, scene.cinematic(world)), capture });
    }

    #[cfg(not(test))]
    pub(super) fn resume_trigger(
        &mut self,
        scene: super::world_views::ScenarioContext<'_>,
        call: TriggerCall,
        sim_world: &mut crate::World,
    ) {
        self.pending.as_mut().expect("pending trigger").check.resume(scene, call, sim_world);
    }
}

#[cfg_attr(test, derive(Debug, PartialEq))]
pub(super) enum Work {
    Dialog,
    Camera,
    Trigger(Trigger),
    TriggerCall(TriggerCall),
    Timed(super::manager_compose::ScheduledEffect, bool),
    EndCinematic {
        manager: crate::ids::ScenarioManagerId,
        elapsed: i32,
    },
    #[cfg(not(test))]
    Weather(Option<crate::world::environment::WeatherChange>),
    CompletedRound,
    Idle,
    Finished {
        exit_cinematic: bool,
    },
}

#[derive(Clone, Copy)]
enum Roster {
    Published(crate::world::view::Header),
    Installed { cinematic: bool },
}

enum Selection {
    Dialog,
    Camera,
    Due(Due),
    CompletedRound,
    Idle,
    Finished(bool),
}

impl Update {
    #[cfg(not(test))]
    fn reject(&self, manager: &mut ScenarioManager, effect: ScenarioElementId) {
        let Self::Scanning(cursor) = self else { unreachable!("only a scan can dispatch an effect") };
        let effects = manager.lists.list(ScenarioElementKind::Effects);
        if let Some(entry) = manager.timed.entries.get_mut(cursor.next_effect - 1) {
            if effects.get(entry.mEffectIndex as usize) == Some(&effect) {
                entry.mHasRun = false;
            }
        }
    }

    /// The same cursor drives both roster sources. A live update publishes
    /// capture records before resuming CheckEnding. Offline it resumes at once.
    fn select(
        &mut self,
        world: &mut crate::World,
        roster: Roster,
        id: crate::ids::ScenarioManagerId,
        tick_ms: f32,
        speed: f32,
    ) -> Selection {
        if matches!(self, Self::CheckEnding) {
            *self = Self::Done;
            let fields = &mut world.scenario_mut().manager_mut(id).expect("live manager").fields;
            return Selection::Finished(std::mem::take(&mut fields.mIsEndingCinematic));
        }
        let cinematic = match roster {
            Roster::Published(header) => header.of(world).in_cinematic(),
            Roster::Installed { cinematic } => cinematic,
        };
        if matches!(self, Self::OfflineStart) {
            offline_dialog(world, id, cinematic);
            *self = Self::AfterDialog;
        }
        if matches!(self, Self::Start) {
            let manager = world.scenario().manager(id).expect("live manager");
            if !manager.messages.items.is_empty() && manager.fields.mShowingDialog.is_none() {
                *self = Self::AfterDialog;
                return Selection::Dialog;
            }
        }
        if matches!(self, Self::Start | Self::AfterDialog) {
            // A dialog may change the roster and cinematic mode. The tick
            // duration and game speed were sampled before presenting it.
            let human = match roster {
                Roster::Published(header) => super::cinematic::human_playing(world, header.of(world)),
                Roster::Installed { .. } => world.players().any(|(_, p)| p.is_human() && !p.rts.mObserverMode),
            };
            let manager = world.scenario_mut().manager_mut(id).expect("live manager");
            *self = match advance(manager, tick_ms, speed, cinematic, human) {
                Tick::Idle => {
                    *self = Self::CheckEnding;
                    return Selection::Idle;
                }
                Tick::MoveCamera => {
                    *self = Self::AfterCamera;
                    return Selection::Camera;
                }
                Tick::Ready(round) => Self::Scanning(round),
            };
        }
        let manager = world.scenario_mut().manager_mut(id).expect("live manager");
        if matches!(self, Self::AfterCamera) {
            let Some(round) = TriggerRound::start(manager) else {
                *self = Self::CheckEnding;
                return Selection::Idle;
            };
            *self = Self::Scanning(round);
        }
        let Self::Scanning(cursor) = self else { unreachable!("only active rounds scan triggers") };
        if let Some(due) = cursor.next(manager, cinematic) {
            return Selection::Due(due);
        }
        *self = Self::CheckEnding;
        Selection::CompletedRound
    }

    fn resume(
        &mut self,
        world: &mut crate::World,
        roster: Roster,
        id: crate::ids::ScenarioManagerId,
        tick_ms: f32,
        speed: f32,
        capture: bool,
    ) -> Work {
        match self.select(world, roster, id, tick_ms, speed) {
            Selection::Dialog => Work::Dialog,
            Selection::Camera => Work::Camera,
            Selection::Idle => Work::Idle,
            Selection::CompletedRound => Work::CompletedRound,
            Selection::Finished(exit_cinematic) => Work::Finished { exit_cinematic },
            Selection::Due(Due::Trigger(index)) => {
                let manager = world.scenario().manager(id).expect("live manager");
                let id = manager.lists.list(ScenarioElementKind::Triggers)[index];
                Work::Trigger(Trigger {
                    id,
                    time: manager.fields.mTime,
                    before: capture.then(|| super::sm_capture::trigger_before_in(world.scenario(), id)),
                    input: Evaluation::read(world.scenario(), id),
                })
            }
            Selection::Due(Due::Effect(id, cinematic)) => {
                Work::Timed(super::manager_compose::ScheduledEffect::read(world.scenario(), id), cinematic)
            }
        }
    }
}

/// Presentation boundaries only. Resume the same round after handling each one.
pub enum RoundAction {
    Dialog,
    Camera,
}

/// Select after querying the game's paused state. A voice stops sounds
/// before the UI takes its copy, so return only the index and that decision.
pub(super) fn dialog(manager: &ScenarioManager, cinematic: bool) -> Option<(usize, bool)> {
    let (i, msg) = manager.messages.items.iter().enumerate().find(|(_, msg)| !cinematic || msg.mFields.mIsCinematic)?;
    Some((i, !msg.mSound.bytes().is_empty()))
}

/// Logical presentation order in this simulation. The UI's queue key never
/// enters the world, so replay can submit the same ID without a display.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DialogId(pub(super) u64);

// The retail manager archive stores queued messages, but the displayed
// message has already left the queue. Keep its logical receipt separately.
#[cfg(not(test))]
impl super::store::ScenarioStore {
    pub(crate) fn dialog_checkpoint(&self, manager: crate::ids::ScenarioManagerId) -> Option<[u64; 2]> {
        let active = self.manager(manager)?.fields.mShowingDialog.map_or(0, |id| id.0);
        Some([self.dialog_serial, active])
    }

    pub(crate) fn restore_round_manager(
        &mut self,
        payload: &[u8],
        [serial, active]: [u64; 2],
        timer_flags: Option<&[u8]>,
    ) -> Result<crate::ids::ScenarioManagerId, &'static str> {
        // Reusing a serial in a running session could acknowledge a different
        // message. Reject a conflicting sequence before allocating any slots.
        if self.dialog_serial != 0 || active > serial || serial == u64::MAX {
            return Err("invalid round dialog sequence");
        }
        let manager = super::stream::manager_load_bytes(self, payload, crate::save_versions::LoadSource::SavedGame)
            .map_err(|_| "invalid round manager")?;
        let state = self.manager_mut(manager).expect("restored manager");
        if let Some(flags) = timer_flags {
            if flags.len() != state.timed.entries.len() {
                self.remove_manager(manager);
                return Err("invalid round timer count");
            }
            for (entry, &flag) in state.timed.entries.iter_mut().zip(flags) {
                entry.mHasRun = flag != 0;
            }
        }
        state.fields.mShowingDialog = DialogId::from_serial(active);
        self.dialog_serial = serial;
        Ok(manager)
    }
}

/// Logical input captured at the presentation boundary before the next
/// command batch. A pause consumes the receipt without opening another line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogCompletion {
    pub id: DialogId,
    pub paused: bool,
}

impl DialogCompletion {
    pub(crate) fn apply(self, world: &mut crate::World, victory: crate::units::game_over::OfflineVictory) -> bool {
        if !self.id.complete(world, victory.manager) {
            return false;
        }
        if !self.paused {
            offline_dialog(world, victory.manager, victory.cinematic);
        }
        true
    }
}

impl DialogId {
    #[cfg(not(test))]
    pub(crate) fn serial(self) -> u64 {
        self.0
    }

    #[cfg(not(test))]
    pub(crate) fn from_serial(serial: u64) -> Option<Self> {
        (serial != 0 && serial != u64::MAX).then_some(Self(serial))
    }

    /// Accept once, before the pause check. A paused game leaves the next
    /// message queued until a later round can present it.
    pub fn complete(self, world: &mut crate::World, manager: crate::ids::ScenarioManagerId) -> bool {
        let Some(m) = world.scenario_mut().manager_mut(manager) else { return false };
        if m.fields.mShowingDialog != Some(self) {
            return false;
        }
        m.fields.mShowingDialog = None;
        true
    }
}

fn finish_dialog(manager: &mut ScenarioManager, index: usize, id: DialogId) {
    manager.messages.erase(index);
    manager.fields.mShowingDialog = Some(id);
}

fn commit_dialog(
    store: &mut super::store::ScenarioStore,
    manager: crate::ids::ScenarioManagerId,
    index: usize,
) -> DialogId {
    store.dialog_serial = store.dialog_serial.checked_add(1).expect("dialog serial exhausted");
    let id = DialogId(store.dialog_serial);
    finish_dialog(store.manager_mut(manager).expect("live manager"), index, id);
    id
}

/// With no presenter there is no callback between choosing the message
/// and recording it. Completion still requires an explicit dialog input.
fn offline_dialog(world: &mut crate::World, manager: crate::ids::ScenarioManagerId, cinematic: bool) {
    let store = world.scenario_mut();
    let Some(m) = store.manager(manager) else { return };
    if m.fields.mShowingDialog.is_none() {
        if let Some((index, _)) = dialog(m, cinematic) {
            let message = m.messages.items[index].clone_of();
            let id = commit_dialog(store, manager, index);
            world.scenario_dialog(id, message);
        }
    }
}

/// A posted message may replace its own queue slot. Keep only the index
/// and the facing decision over the camera callbacks.
pub enum Dialog {
    Choose,
    Stopped(usize),
    Posted(usize),
    Cleared(usize, bool),
    Moved(usize),
}

pub enum DialogAction {
    Hide,
    Stop,
    Post(super::elements::EESMDialogMessage),
    ClearCamera,
    Move { unit: Option<crate::ids::UnitHandle>, speed: i32, facing: bool },
    Finish(usize),
}

impl Dialog {
    /// Complete the queue mutation before allowing presentation to reenter.
    pub fn resume(
        &mut self,
        world: &mut crate::World,
        manager: crate::ids::ScenarioManagerId,
        cinematic: bool,
    ) -> DialogAction {
        let Some(m) = world.scenario().manager(manager) else { return DialogAction::Hide };
        let action = self.next(m, cinematic, |id| crate::units::uu_cases::world_unit_in(world, id));
        if let DialogAction::Finish(index) = action {
            commit_dialog(world.scenario_mut(), manager, index);
        }
        action
    }

    fn next(
        &mut self,
        manager: &ScenarioManager,
        cinematic: bool,
        resolve: impl FnOnce(u32) -> Option<crate::ids::UnitHandle>,
    ) -> DialogAction {
        use DialogAction::*;
        let index = match *self {
            Self::Choose => match dialog(manager, cinematic) {
                None => return Hide,
                Some((index, true)) => {
                    *self = Self::Stopped(index);
                    return Stop;
                }
                Some((index, false)) => index,
            },
            Self::Stopped(index) => index,
            Self::Posted(index) => {
                let f = manager.messages.items[index].mFields;
                if resolve(f.mUnitID).is_none() || f.mScrollSpeed < 0 {
                    return Finish(index);
                }
                *self = Self::Cleared(index, f.mScrollSpeed == 0);
                return ClearCamera;
            }
            Self::Cleared(index, facing) => {
                let f = manager.messages.items[index].mFields;
                *self = Self::Moved(index);
                return Move { unit: resolve(f.mUnitID), speed: f.mScrollSpeed, facing };
            }
            Self::Moved(index) => return Finish(index),
        };
        *self = Self::Posted(index);
        Post(manager.messages.items[index].clone_of())
    }
}

/// `EEScenarioManager::MoveCameraToStart`'s step: the camera's focus `at` moved by up to `step` (shared between x and
/// y by their distances, each step at most its distance) towards the scenario's start; at the start already,
/// `mIsMovingCamera` cleared and `false` (the focus unmoved).
pub fn camera_step(m: &mut EeScenarioManagerFields, at: &mut [f32; 2], step: f32) -> bool {
    if at[0] == m.mStartX && at[1] == m.mStartY {
        m.mIsMovingCamera = false;
        return false;
    }
    let dx = at[0] - m.mStartX;
    let abs_dx = dx.abs();
    let dy = at[1] - m.mStartY;
    let abs_dy = dy.abs();
    let total = abs_dy + abs_dx;
    let mut step_x = abs_dx * step / total;
    let mut step_y = abs_dy * step / total;
    if step_x > dx.abs() {
        step_x = dx.abs();
    }
    if at[0] > m.mStartX {
        step_x = -step_x;
    }
    if step_y > dy.abs() {
        step_y = dy.abs();
    }
    if at[1] > m.mStartY {
        step_y = -step_y;
    }
    at[0] += step_x;
    at[1] += step_y;
    true
}

/// Trigger updates carry the computer difficulty preference for the duration of the round.
pub struct EeScenarioRoundHost<'w> {
    /// The world stays the same while triggers run. Read fields afresh after callbacks.
    pub(crate) scene: super::world_views::ScenarioContext<'w>,
    pub manager: crate::ids::ScenarioManagerId,
    difficulty: Option<i32>,
}
impl<'w> EeScenarioRoundHost<'w> {
    pub(crate) fn new(
        manager: crate::ids::ScenarioManagerId,
        difficulty: Option<i32>,
        scene: super::world_views::ScenarioContext<'w>,
    ) -> Self {
        Self { manager, difficulty, scene }
    }
    pub(crate) fn view<'a>(&self, world: &'a crate::World) -> crate::world::WorldView<'a> {
        self.scene.header.expect("active scenario round").of(world)
    }
    pub(super) fn resume(
        &self,
        world: &mut crate::World,
        schedule: &mut Schedule,
    ) -> (Work, Option<crate::app::capture_record::Record>) {
        use std::ops::ControlFlow::{Break, Continue};
        loop {
            let mut record = None;
            if let Some(active) = &mut schedule.pending {
                // Standalone input checks do not apply to the published roster.
                let outcome =
                    match active.check.advance(world, self.scene, self.difficulty()).expect("published scenario") {
                        Continue(call) => return (Work::TriggerCall(call), None),
                        Break(outcome) => outcome,
                    };
                let ActiveTrigger { id, capture, .. } = schedule.pending.take().unwrap();
                let manager = super::entry::current_manager_in(world);
                outcome.commit(world.scenario_mut(), id, manager);
                // Format SMTE before the next slot can mark or erase a timer.
                record = capture.map(|capture| {
                    capture.record(
                        world.scenario(),
                        self.scene.manager(world),
                        self.scene.cinematic(world),
                        self.scene.seed(world),
                    )
                });
            }
            let work = schedule.cursor.resume(
                world,
                self.scene
                    .header
                    .map_or_else(|| Roster::Installed { cinematic: self.scene.cinematic(world) }, Roster::Published),
                self.manager,
                schedule.tick_ms,
                schedule.speed,
                self.scene.capturing(),
            );
            // The next trigger may depend on that record's publication or a
            // pending output. Otherwise continue directly under this borrow.
            if record.is_some() || world.has_outputs() || (matches!(work, Work::Timed(..)) && self.scene.capturing()) {
                return (work, record);
            }
            match work {
                Work::Trigger(selected) => {
                    schedule.start_trigger(selected, self.scene, world);
                }
                // Trigger edits have no external calls. A preceding record or
                // output must be published before choosing the current manager.
                Work::Timed(
                    super::manager_compose::ScheduledEffect {
                        action: super::effect::Action::Trigger { index, changes },
                        ..
                    },
                    _,
                ) => {
                    if let Some(manager) = super::entry::current_manager_in(world) {
                        super::player_effects::change_trigger_in(world.scenario_mut(), manager, index, changes);
                    }
                }
                Work::Timed(
                    super::manager_compose::ScheduledEffect { id, action: super::effect::Action::Gameplay(ref fields) },
                    _,
                ) if fields.mType == 5 && fields.mGameAction == 5 && self.scene.header.is_some() => {
                    // As in scene.round(), the retained publication picks
                    // the manager that must survive audio delivery.
                    let manager = self.scene.manager(world).expect("live manager");
                    let state = super::cinematic::Transition::new(world, manager, self.scene.header);
                    if let Some(elapsed) = state.timed_end(id) {
                        return (Work::EndCinematic { manager, elapsed }, None);
                    }
                }
                #[cfg(not(test))]
                Work::Timed(
                    super::manager_compose::ScheduledEffect {
                        action: super::effect::Action::Gameplay(ref fields), ..
                    },
                    _,
                ) if fields.mType == 5 && matches!(fields.mGameAction, 1 | 6) => {
                    let edit = super::world_views::ScenarioEdit::new(world, self.scene.header);
                    if fields.mGameAction == 1 {
                        edit.set_daylight_running(self.scene.session().shared, fields.mCycleTime > 0);
                    } else {
                        let cancel = edit.change_weather(fields.mIsOn);
                        // The projection or a graph cancellation can change
                        // the next timed slot. Resume only after delivery.
                        if cancel.is_some() || world.has_outputs() {
                            return (Work::Weather(cancel), None);
                        }
                    }
                }
                _ => return (work, record),
            }
        }
    }

    pub(crate) fn difficulty(&self) -> i32 {
        self.difficulty.expect("trigger evaluation during update")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitHandle;

    #[test]
    fn trigger_difficulty_belongs_to_the_update() {
        let mid = crate::ids::ScenarioManagerId::from_raw(1 << 32).unwrap();
        let first = EeScenarioRoundHost::new(mid, Some(2), Default::default());
        let second = EeScenarioRoundHost::new(mid, Some(1), Default::default());
        assert_eq!(first.difficulty(), 2);
        assert_eq!(second.difficulty(), 1);
        assert_eq!(first.difficulty(), 2);
    }
    #[test]
    fn completed_and_idle_ticks_exit_once_without_any_render_frames() {
        use crate::scenario::world_views::{ScenarioContext, TestOwner};
        use crate::world::view_tests::FakeWorld;
        let mut header = FakeWorld::default();
        header.fields.mInCinematic = true;
        let owner = TestOwner::new();
        let manager = owner.update(|world| world.scenario_mut().new_manager());
        let scene = ScenarioContext::from(owner.update(|world| header.publish_in(world)));
        let host = EeScenarioRoundHost::new(manager, Some(2), scene);

        for (completed, requested) in [(true, true), (false, false), (false, true), (false, false)] {
            let mut schedule = Schedule::new(2., 0.1);
            if completed {
                schedule.cursor = Update::Scanning(TriggerRound { triggers: 0..0, next_effect: 0 });
                // A triggered effect has requested the end. Capture must
                // still observe the pending bit on the issuing round.
                owner.update(|world| {
                    world.scenario_mut().manager_mut(manager).unwrap().fields.mIsEndingCinematic = true
                });
            }
            assert!(!schedule.finished());
            let (work, _) = owner.update(|world| host.resume(world, &mut schedule));
            assert_eq!(work, if completed { Work::CompletedRound } else { Work::Idle });
            if requested && !completed {
                // A callback can also request exit after scheduling.
                owner.update(|world| {
                    world.scenario_mut().manager_mut(manager).unwrap().fields.mIsEndingCinematic = true
                });
            }
            let ending = || owner.inspect(|world| world.scenario().manager(manager).unwrap().fields.mIsEndingCinematic);
            assert_eq!(ending(), requested);
            assert!(!schedule.finished());
            let (work, record) = owner.update(|world| host.resume(world, &mut schedule));
            assert_eq!(work, Work::Finished { exit_cinematic: requested });
            assert!(record.is_none());
            assert!(!ending());
            assert!(schedule.finished());
        }
    }

    #[test]
    fn a_late_camera_update_cannot_repeat_or_delay_the_exit() {
        let mut world = crate::World::new();
        let id = world.scenario_mut().new_manager();
        let manager = world.scenario_mut().manager_mut(id).unwrap();
        manager.fields.mTime = 95_037.5;
        manager.fields.mIsEndingCinematic = true;
        let host = EeScenarioRoundHost::new(id, Some(1), Default::default());
        let finish = |world: &mut crate::World| {
            let mut schedule = Schedule::new(2., 0.1);
            schedule.cursor = Update::CheckEnding;
            host.resume(world, &mut schedule).0
        };
        assert_eq!(finish(&mut world), Work::Finished { exit_cinematic: true });
        let manager = world.scenario_mut().manager_mut(id).unwrap();
        manager.fields.mSavedZoom = 0.5;
        // The very next physics tick uses normal speed, even while the
        // visual transition has most of its duration remaining.
        let _ = advance(manager, 100., 2., false, false);
        assert_eq!(manager.fields.mTime, 95_137.5);
        assert_eq!(finish(&mut world), Work::Finished { exit_cinematic: false });
    }

    #[test]
    fn the_camera_steps_towards_the_start() {
        let mut m =
            EeScenarioManagerFields { mStartX: 10.0, mStartY: 20.0, mIsMovingCamera: true, ..Default::default() };
        let mut at = [13.0f32, 24.0];
        assert!(camera_step(&mut m, &mut at, 5.0));
        // 3 + 4 = 7: x by 5 * 3 / 7, y by 5 * 4 / 7, both back towards the start
        assert_eq!(at, [13.0 - 3.0 * 5.0 / 7.0, 24.0 - 4.0 * 5.0 / 7.0]);
        let mut at = [11.0f32, 20.0];
        assert!(camera_step(&mut m, &mut at, 5.0));
        assert_eq!(at, [10.0, 20.0]);
        assert!(m.mIsMovingCamera);
        assert!(!camera_step(&mut m, &mut at, 5.0));
        assert!(!m.mIsMovingCamera);
    }
    use crate::scenario::manager::EeScenarioTimedEntry;

    fn entry(effect: u32, time: u32, cinematic: bool) -> EeScenarioTimedEntry {
        EeScenarioTimedEntry { mEffectIndex: effect, mTime: time, mIsInCinematic: cinematic, mHasRun: false }
    }

    fn element(n: u32) -> ScenarioElementId {
        ScenarioElementId::from_raw((1u64 << 32) + u64::from(n)).unwrap()
    }

    fn manager() -> ScenarioManager {
        let mut m = ScenarioManager::new();
        m.lists.list_mut(ScenarioElementKind::Effects).extend((0..5).map(element));
        m
    }

    #[test]
    fn a_due_autosave_waits_for_cinematics_and_the_displayed_dialog() {
        use crate::units::physics_tick::Autosave;
        let mut world = crate::World::new();
        let id = world.scenario_mut().new_manager();
        let input = |cinematic, manager| Autosave {
            interval_ms: 10,
            threshold_ms: std::num::NonZeroU32::new(10).unwrap(),
            cinematic,
            manager,
        };
        // No manager lookup at the exact threshold or during a cinematic.
        assert!(!world.take_autosave(input(false, None)));
        assert!(!world.take_autosave(input(true, None)));
        world.scenario_mut().manager_mut(id).unwrap().fields.mShowingDialog = Some(DialogId(1));
        assert!(!world.take_autosave(input(false, Some(id))));
        assert_eq!(world.saved_physics().mAutoSaveClock, 30);
        assert!(DialogId(1).complete(&mut world, id));
        assert!(world.take_autosave(input(false, Some(id))));
        assert_eq!(world.saved_physics().mAutoSaveClock, 0);
        assert!(!world.take_autosave(input(false, Some(id))));
    }

    #[test]
    fn resume_rechecks_the_roster_after_dialog_and_timer_after_camera_once() {
        let sim_world = &mut crate::World::new();
        use crate::scenario::world_views::write_world;
        let fixture = crate::world::view_tests::fixture(sim_world);
        let header = fixture.world.publish_installed();
        let id = write_world(|w| {
            let id = w.scenario_mut().new_manager();
            let m = w.scenario_mut().manager_mut(id).unwrap();
            m.messages.resize(1);
            m.fields.mIsMovingCamera = true;
            m.fields.mTime = 0.;
            m.fields.mTriggerTimer = 0.;
            id
        });
        let mut update = Update::Start;
        let mut next = || write_world(|w| update.resume(w, Roster::Published(header), id, 100., 1., false));
        assert_eq!(next(), Work::Dialog);
        write_world(|w| {
            assert_eq!(w.scenario().manager(id).unwrap().fields.mTime, 0.);
            let player = w.player_by_handle_mut(crate::ids::PlayerHandle::from_raw(fixture.player_addr)).unwrap();
            player.kind.mKind = crate::units::player_kind::EeUnitsPlayerKindTag::Human;
            player.rts.mObserverMode = false;
        });
        assert_eq!(next(), Work::Camera);
        let trigger = write_world(|w| {
            let store = w.scenario_mut();
            let trigger = store.new_element(ScenarioElementKind::Triggers);
            let m = store.manager_mut(id).unwrap();
            assert_eq!(m.fields.mTime, 100.);
            m.fields.mTriggerTimer = TRIGGER_INTERVAL;
            m.lists.list_mut(ScenarioElementKind::Triggers).extend([trigger, trigger]);
            trigger
        });
        let Work::Trigger(selected) = next() else { panic!("scheduled trigger") };
        assert_eq!((selected.id, selected.time, selected.before), (trigger, 100., None));
        // Resolve each position afresh after a callback, but do not expand
        // the original range when the callback inserts another trigger.
        let replacement = write_world(|w| {
            let store = w.scenario_mut();
            let replacement = store.new_element(ScenarioElementKind::Triggers);
            let m = store.manager_mut(id).unwrap();
            m.fields.mTime = 105.;
            let list = m.lists.list_mut(ScenarioElementKind::Triggers);
            list[1] = replacement;
            list.push(trigger);
            replacement
        });
        let Work::Trigger(selected) = next() else { panic!("replacement trigger") };
        assert_eq!((selected.id, selected.time), (replacement, 105.));
        assert_eq!(next(), Work::CompletedRound);
        write_world(|w| {
            let m = w.scenario().manager(id).unwrap();
            assert_eq!((m.fields.mTime, m.fields.mTriggerTimer), (105., 0.));
            w.scenario_mut().remove_manager(id);
        });
    }

    #[test]
    fn published_round_commits_dependent_triggers_and_selects_the_due_effect_in_one_borrow() {
        use crate::scenario::condition::EE_SCENARIO_CONDITION_TRIGGER_ATTRIBUTE;
        use crate::scenario::world_views::ScenarioContext;
        use crate::world::view_tests::FakeWorld;
        use ScenarioElementKind::{Conditions, Effects, Triggers};

        let mut header = FakeWorld::default();
        let mut world = crate::World::new();
        let store = world.scenario_mut();
        let manager = store.new_manager();
        let first = store.new_element(Triggers);
        let second = store.new_element(Triggers);
        let always = store.new_element(Conditions);
        store.element_mut(always).unwrap().as_condition_mut().unwrap().mFields.mType = 0;
        let fired = store.new_element(Conditions);
        let first_effect = store.new_element(Effects);
        let second_effect = store.new_element(Effects);
        let c = &mut store.element_mut(fired).unwrap().as_condition_mut().unwrap().mFields;
        c.mType = EE_SCENARIO_CONDITION_TRIGGER_ATTRIBUTE;
        c.mHasTriggerFired = true;
        c.mIsTriggerOn = false;
        c.mTrigger = 0;
        store.trigger_entries(first).set_effect(0, 2, 0);
        store.trigger_entries(second).set_condition(0, false, 1);
        store.trigger_entries(second).set_effect(0, 0, 1);
        let m = store.manager_mut(manager).unwrap();
        m.lists.list_mut(Triggers).extend([first, second]);
        m.lists.list_mut(Conditions).extend([always, fired]);
        m.lists.list_mut(Effects).extend([first_effect, second_effect]);
        m.fields.mTime = 500.;
        m.fields.mTriggerTimer = TRIGGER_INTERVAL;
        let mut schedule = Schedule::new(1., 0.1);
        schedule.cursor = Update::Scanning(TriggerRound::start(m).unwrap());
        header.fields.mScenarioManager = manager.to_raw() as usize;
        let published = header.publish_in(&mut world);
        // No GameWorld owner is present. Simple conditions and commits must
        // use this borrow, including the first read of the due effect.
        let host = EeScenarioRoundHost::new(manager, Some(1), ScenarioContext::from(published));
        let (work, record) = host.resume(&mut world, &mut schedule);
        assert!(record.is_none());
        let Work::Timed(selected, false) = work else { panic!("second trigger must fire") };
        assert_eq!(selected.id, second_effect);
        let m = world.scenario().manager(manager).unwrap();
        assert_eq!(
            m.timed.entries,
            [EeScenarioTimedEntry { mHasRun: true, ..entry(1, 500, false) }, entry(0, 2500, false)]
        );
        for trigger in [first, second] {
            assert!(world.scenario().element(trigger).unwrap().as_trigger().unwrap().mFields.mHasFired);
        }
    }

    #[test]
    fn uncaptured_timer_rearms_the_published_trigger_before_selecting_another_effect() {
        use crate::scenario::world_views::ScenarioContext;
        use crate::world::view_tests::FakeWorld;
        use ScenarioElementKind::{Effects, Triggers};

        let mut header = FakeWorld::default();
        let mut world = crate::World::new();
        let store = world.scenario_mut();
        let manager = store.new_manager();
        let trigger = store.new_element(Triggers);
        let f = &mut store.element_mut(trigger).unwrap().as_trigger_mut().unwrap().mFields;
        f.mIsOn = false;
        f.mConditionStartTime = 500;
        let reset = store.new_element(Effects);
        let effect = &mut store.element_mut(reset).unwrap().as_effect_mut().unwrap().mFields;
        effect.mType = 3;
        effect.mTriggerState = 0;
        effect.mTrigger = 0;
        let next = store.new_element(Effects);
        store.element_mut(next).unwrap().as_effect_mut().unwrap().mFields.mType = 1;
        let m = store.manager_mut(manager).unwrap();
        m.lists.list_mut(Triggers).push(trigger);
        m.lists.list_mut(Effects).extend([reset, next]);
        m.timed.add(0, 500, false);
        m.timed.add(1, 500, false);
        m.fields.mTime = 500.;
        m.fields.mTriggerTimer = TRIGGER_INTERVAL;
        let mut schedule = Schedule::new(1., 0.1);
        schedule.cursor = Update::Scanning(TriggerRound::start(m).unwrap());
        header.fields.mScenarioManager = manager.to_raw() as usize;
        let published = header.publish_in(&mut world);
        let host = EeScenarioRoundHost::new(manager, Some(1), ScenarioContext::from(published));
        let (work, record) = host.resume(&mut world, &mut schedule);
        assert!(record.is_none());
        let Work::Timed(selected, false) = work else { panic!("expected second effect") };
        assert_eq!(selected.id, next);
        let f = &world.scenario().element(trigger).unwrap().as_trigger().unwrap().mFields;
        assert!(f.mIsOn);
        assert_eq!(f.mConditionStartTime, 0);
    }

    #[test]
    fn timed_cinematic_exit_rearms_during_dialog_then_stops_at_the_audio_cue() {
        use crate::scenario::world_views::ScenarioContext;
        use crate::world::view_tests::FakeWorld;

        let mut header = FakeWorld::default();
        let mut world = crate::World::new();
        let store = world.scenario_mut();
        let manager = store.new_manager();
        let effect = store.new_element(ScenarioElementKind::Effects);
        let fields = &mut store.element_mut(effect).unwrap().as_effect_mut().unwrap().mFields;
        fields.mType = 5;
        fields.mGameAction = 5;
        let m = store.manager_mut(manager).unwrap();
        m.lists.list_mut(ScenarioElementKind::Effects).push(effect);
        m.timed.add(0, 100, true);
        m.fields.mTime = 550.;
        m.fields.mCinematicStartTime = 100.;
        m.fields.mShowingDialog = Some(DialogId(1));
        m.fields.mTriggerTimer = TRIGGER_INTERVAL;
        let mut schedule = Schedule::new(1., 0.1);
        schedule.cursor = Update::Scanning(TriggerRound::start(m).unwrap());
        header.fields.mScenarioManager = manager.to_raw() as usize;
        header.fields.mInCinematic = true;
        let published = header.publish_in(&mut world);
        let host = EeScenarioRoundHost::new(manager, Some(1), ScenarioContext::from(published));
        let (work, record) = host.resume(&mut world, &mut schedule);
        assert_eq!(work, Work::CompletedRound);
        assert!(record.is_none());
        assert!(!world.has_outputs());
        let m = world.scenario_mut().manager_mut(manager).unwrap();
        assert!(!m.timed.entries[0].mHasRun);
        m.fields.mShowingDialog = None;
        m.fields.mTriggerTimer = TRIGGER_INTERVAL;
        schedule.cursor = Update::Scanning(TriggerRound::start(m).unwrap());
        let (work, record) = host.resume(&mut world, &mut schedule);
        assert_eq!(work, Work::EndCinematic { manager, elapsed: 450 });
        assert!(record.is_none());
        assert!(world.has_outputs());
        let m = world.scenario().manager(manager).unwrap();
        assert!(m.timed.entries[0].mHasRun);
        assert!(!m.fields.mIsEndingCinematic);
        assert_eq!(m.fields.mCinematicStartTime, 100.);
    }

    #[test]
    fn trigger_commits_after_conditions_and_captures_before_the_due_effect_is_marked() {
        use crate::scenario::world_views::{ScenarioContext, TestOwner};
        use crate::world::view_tests::FakeWorld;

        let mut header = FakeWorld::default();
        let owner = TestOwner::new();
        let (manager, trigger, effect, cursor) = owner.update(|world| {
            let store = world.scenario_mut();
            let manager = store.new_manager();
            let trigger = store.new_element(ScenarioElementKind::Triggers);
            let condition = store.new_element(ScenarioElementKind::Conditions);
            store.element_mut(condition).unwrap().as_condition_mut().unwrap().mFields.mType =
                super::super::condition::EE_SCENARIO_CONDITION_OBJECT;
            let effect = store.new_element(ScenarioElementKind::Effects);
            let m = store.manager_mut(manager).unwrap();
            m.fields.mTime = 250.;
            m.fields.mTriggerTimer = TRIGGER_INTERVAL;
            m.lists.list_mut(ScenarioElementKind::Conditions).push(condition);
            m.lists.list_mut(ScenarioElementKind::Triggers).push(trigger);
            m.lists.list_mut(ScenarioElementKind::Effects).push(effect);
            (manager, trigger, effect, TriggerRound::start(m).unwrap())
        });
        header.fields.mScenarioManager = manager.to_raw() as usize;
        let published = owner.update(|world| header.publish_in(world));
        let scene = ScenarioContext::from(published);
        let mut schedule = Schedule::new(1., 0.1);
        schedule.cursor = Update::Scanning(cursor);
        let selected =
            owner.update(|world| schedule.cursor.resume(world, Roster::Published(published), manager, 100., 1., true));
        let Work::Trigger(selected) = selected else { panic!("trigger") };
        owner.inspect(|world| schedule.start_trigger(selected, scene, world));
        let host = EeScenarioRoundHost::new(manager, Some(2), scene);
        let (work, record) = owner.update(|world| host.resume(world, &mut schedule));
        assert!(record.is_none());
        assert!(matches!(
            work,
            Work::TriggerCall(TriggerCall::Condition { check: super::super::condition::Evaluation::Object(_), .. })
        ));
        owner.update(|world| {
            let store = world.scenario_mut();
            let fields = &mut store.element_mut(trigger).unwrap().as_trigger_mut().unwrap().mFields;
            assert!(!fields.mHasFired);
            fields.mIsInCinematic = true;
            store.trigger_entries(trigger).set_effect(0, 9, 7);
        });
        schedule.pending.as_mut().unwrap().check.answer(true);
        let (work, record) = owner.update(|world| host.resume(world, &mut schedule));
        assert!(schedule.pending.is_none());
        let record = record.expect("trigger capture");
        assert_eq!(record.tag, u32::from_le_bytes(*b"SMTE"));
        let fields: Vec<_> = record.data.as_chunks::<4>().0.iter().copied().map(u32::from_le_bytes).collect();
        assert_eq!(&fields[12..], &[1, 0, 250, 1]);
        let Work::Timed(snapshot, true) = work else { panic!("cinematic effect") };
        assert_eq!(snapshot.id, effect);
        owner.inspect(|world| {
            let store = world.scenario();
            let fields = store.element(trigger).unwrap().as_trigger().unwrap().mFields;
            assert!(fields.mHasFired && !fields.mIsOn && fields.mIsInCinematic);
            assert!(store.manager(manager).unwrap().timed.entries[0].mHasRun);
        });
    }

    #[test]
    fn trigger_capture_and_timed_effects_follow_their_selected_generation() {
        let sim_world = &mut crate::World::new();
        let fixture = crate::world::view_tests::fixture(sim_world);
        let mut world = crate::World::new();
        let header = fixture.world.publish_in(&mut world);
        let store = world.scenario_mut();
        let id = store.new_manager();
        let trigger = store.new_element(ScenarioElementKind::Triggers);
        let effect = store.new_element(ScenarioElementKind::Effects);
        store.element_mut(trigger).unwrap().as_trigger_mut().unwrap().mFields.mConditionStartTime = 33;
        let m = store.manager_mut(id).unwrap();
        m.fields.mTriggerTimer = TRIGGER_INTERVAL;
        m.fields.mTime = 200.;
        m.lists.list_mut(ScenarioElementKind::Triggers).push(trigger);
        m.lists.list_mut(ScenarioElementKind::Effects).push(effect);
        m.timed.add(0, 100, false);
        let mut update = Update::Scanning(TriggerRound::start(m).unwrap());
        let Work::Trigger(selected) = update.resume(&mut world, Roster::Published(header), id, 1., 1., true) else {
            panic!()
        };
        world.scenario_mut().element_mut(trigger).unwrap().as_trigger_mut().unwrap().mFields.mConditionStartTime = 99;
        assert_eq!(selected.before.unwrap().mStart, 33);
        world.scenario_mut().element_mut(effect).unwrap().as_effect_mut().unwrap().mFields.mPlayer = 7;
        let Work::Timed(snapshot, false) = update.resume(&mut world, Roster::Published(header), id, 1., 1., true)
        else {
            panic!()
        };
        assert_eq!(snapshot.id, effect);
        assert!(matches!(snapshot.action, crate::scenario::effect::Action::Gameplay(f) if f.mPlayer == 7));
        assert_eq!(update.resume(&mut world, Roster::Published(header), id, 1., 1., true), Work::CompletedRound);
    }

    #[test]
    fn the_clocks_run_every_tick_and_the_round_every_500_ms() {
        let mut m = manager();
        m.lists.list_mut(ScenarioElementKind::Triggers).extend([element(7), element(8)]);
        for _ in 0..4 {
            assert!(matches!(advance(&mut m, 100., 1., false, true), Tick::Idle));
        }
        assert_eq!(m.fields.mTime, 400.);
        let Tick::Ready(mut round) = advance(&mut m, 100., 1., false, true) else { panic!() };
        assert_eq!(round.next(&mut m, false), Some(Due::Trigger(0)));
        // A callback can replace a trigger and move the clock. An appended trigger waits for the next round.
        m.fields.mTime = 505.;
        m.lists.list_mut(ScenarioElementKind::Triggers)[1] = element(9);
        m.lists.list_mut(ScenarioElementKind::Triggers).push(element(10));
        assert_eq!(round.next(&mut m, false), Some(Due::Trigger(1)));
        m.data.mLastChatText.assign_bytes(b"trigger");
        assert_eq!(round.next(&mut m, false), None);
        assert_eq!(m.fields.mTriggerTimer, 0.);
        assert!(m.data.mLastChatText.bytes().is_empty());
        m.fields.mIsMovingCamera = true;
        assert!(matches!(advance(&mut m, 900., 1., false, false), Tick::Idle));
        assert_eq!(m.fields.mTriggerTimer, 900.);
        assert!(matches!(advance(&mut m, 100., 1., false, true), Tick::MoveCamera));
        m.fields.mTriggerTimer = 0.;
        assert!(TriggerRound::start(&m).is_none());
    }

    #[test]
    fn interleaved_managers_keep_distinct_cinematic_clocks() {
        let mut first = manager();
        let mut second = manager();
        assert!(matches!(advance(&mut first, 100., 0.25, true, true), Tick::Idle));
        assert!(matches!(advance(&mut second, 100., 0.25, false, true), Tick::Idle));
        assert_eq!(first.fields.mTime, 400.);
        assert_eq!(second.fields.mTime, 100.);
        assert!(matches!(advance(&mut first, 100., 1., true, true), Tick::Ready(_)));
        assert_eq!(second.fields.mTriggerTimer, 100.);
    }

    #[test]
    fn due_effects_run_once_in_order_and_the_run_ones_go() {
        let mut m = manager();
        m.fields.mTriggerTimer = 450.;
        m.fields.mTime = 1900.;
        m.timed.entries =
            vec![entry(1, 1000, false), entry(9, 1500, false), entry(2, 2000, false), entry(3, 3000, true)];
        let Tick::Ready(mut r) = advance(&mut m, 100., 1., false, true) else { panic!() };
        assert_eq!(r.next(&mut m, false), Some(Due::Effect(element(1), false)));
        assert_eq!(r.next(&mut m, false), Some(Due::Effect(element(2), false)));
        assert_eq!(r.next(&mut m, false), None);
        assert_eq!(m.timed.entries, [entry(9, 1500, false), entry(3, 3000, true)]);
    }

    #[test]
    fn timed_effects_refresh_the_clock_and_cinematic_after_a_callback() {
        let mut world = crate::World::new();
        let id = world.scenario_mut().new_manager();
        let m = world.scenario_mut().manager_mut(id).unwrap();
        m.lists.list_mut(ScenarioElementKind::Effects).extend((0..5).map(element));
        m.timed.entries = vec![entry(1, 100, false), entry(2, 200, false), entry(3, 1000, true)];
        let Tick::Ready(mut r) = advance(m, 500., 1., false, true) else { panic!() };
        assert_eq!(r.next(m, false), Some(Due::Effect(element(1), false)));
        assert!(m.timed.entries[0].mHasRun);
        let m = world.scenario_mut().manager_mut(id).unwrap();
        m.fields.mTime = 1000.;
        assert_eq!(r.next(m, true), Some(Due::Effect(element(3), true)));
        assert_eq!(r.next(m, true), None);
        assert_eq!(m.timed.entries, [entry(2, 200, false)]);
        m.fields.mTime = f32::NAN;
        let Tick::Ready(mut r) = advance(m, 500., 1., false, true) else { panic!() };
        assert_eq!(r.next(m, false), None);
        assert!(!m.timed.entries[0].mHasRun);
    }

    #[test]
    fn an_effect_may_add_or_rearm_timed_effects_inside_the_round() {
        let mut m = manager();
        m.timed.entries = vec![entry(1, 100, false), entry(2, 200, false)];
        let Tick::Ready(mut r) = advance(&mut m, 1000., 1., false, true) else { panic!() };
        assert_eq!(r.next(&mut m, false), Some(Due::Effect(element(1), false)));
        m.timed.add(4, 50, false);
        m.timed.set_has_run(Some(1), false);
        assert_eq!(r.next(&mut m, false), Some(Due::Effect(element(1), false)));
        assert_eq!(r.next(&mut m, false), Some(Due::Effect(element(2), false)));
        assert_eq!(r.next(&mut m, false), None);
        assert_eq!(m.timed.entries, [entry(4, 50, false)]);
    }

    #[test]
    fn standalone_dialog_uses_the_same_cinematic_filter_and_waits_for_completion() {
        let mut world = crate::World::new();
        let mid = world.scenario_mut().new_manager();
        let m = world.scenario_mut().manager_mut(mid).unwrap();
        m.messages.resize(2);
        m.messages.items[1].mFields.mIsCinematic = true;
        let mut header = crate::world::view_tests::FakeWorld::default();
        header.fields.mInCinematic = true;
        let host = EeScenarioRoundHost::new(mid, Some(1), header.publish_in(&mut world).into());
        let mut schedule = Schedule::offline(2., 0.1);
        assert_eq!(host.resume(&mut world, &mut schedule).0, Work::Idle);
        assert_eq!(world.scenario().manager(mid).unwrap().fields.mTime, 50.);
        let first = world.scenario().manager(mid).unwrap().fields.mShowingDialog.unwrap();
        offline_dialog(&mut world, mid, false);
        let m = world.scenario().manager(mid).unwrap();
        assert_eq!(m.messages.items.len(), 1);
        assert!(!m.messages.items[0].mFields.mIsCinematic);
        assert!(first.complete(&mut world, mid));
        offline_dialog(&mut world, mid, true);
        assert!(world.scenario().manager(mid).unwrap().fields.mShowingDialog.is_none());
        offline_dialog(&mut world, mid, false);
        let second = world.scenario().manager(mid).unwrap().fields.mShowingDialog.unwrap();
        assert_ne!(first, second);
        assert!(!first.complete(&mut world, mid));
        assert!(second.complete(&mut world, mid));
    }

    #[test]
    fn acknowledgments_are_ordered_across_pauses_resets_and_replacements() {
        fn present(world: &mut crate::World, manager: crate::ids::ScenarioManagerId) -> DialogId {
            let mut dialog = Dialog::Choose;
            assert!(matches!(dialog.resume(world, manager, false), DialogAction::Post(_)));
            assert!(world.scenario().manager(manager).unwrap().fields.mShowingDialog.is_none());
            assert!(matches!(dialog.resume(world, manager, false), DialogAction::Finish(0)));
            world.scenario().manager(manager).unwrap().fields.mShowingDialog.unwrap()
        }
        let mut world = crate::World::new();
        let mid = world.scenario_mut().new_manager();
        world.scenario_mut().manager_mut(mid).unwrap().messages.resize(3);
        let first = present(&mut world, mid);
        assert!(first.complete(&mut world, mid));
        // The game pauses before presenting again. No second dismissal or
        // queue mutation can occur as a side effect of a repeated input.
        assert!(!first.complete(&mut world, mid));
        assert_eq!(world.scenario().manager(mid).unwrap().messages.items.len(), 2);
        let second = present(&mut world, mid);
        assert!(!first.complete(&mut world, mid));
        assert_eq!(world.scenario().manager(mid).unwrap().fields.mShowingDialog, Some(second));
        let m = world.scenario_mut().manager_mut(mid).unwrap();
        crate::scenario::manager::reset(&mut m.fields, &mut m.timed);
        let third = present(&mut world, mid);
        assert!(!second.complete(&mut world, mid));
        world.scenario_mut().remove_manager(mid);
        let other = world.scenario_mut().new_manager();
        world.scenario_mut().manager_mut(other).unwrap().messages.resize(1);
        let fourth = present(&mut world, other);
        assert!(!third.complete(&mut world, mid));
        assert!(!third.complete(&mut world, other));
        assert!(fourth.complete(&mut world, other));
        assert!(!fourth.complete(&mut world, other));
    }

    #[test]
    fn a_voice_stop_and_camera_clear_each_refresh_the_live_slot() {
        use crate::ids::UnitHandle;
        use DialogAction::*;
        let mut m = manager();
        m.messages.resize(2);
        m.messages.items[1].mFields.mIsCinematic = true;
        m.messages.items[1].mSound.assign_bytes(b"voice");
        let mut dialog = Dialog::Choose;
        assert!(matches!(dialog.next(&m, true, |_| unreachable!()), Stop));
        m.messages.items[1].mFields.mUnitID = 7;
        let Post(snapshot) = dialog.next(&m, true, |_| unreachable!()) else { panic!() };
        assert_eq!(snapshot.mFields.mUnitID, 7);
        m.messages.items[1].mFields.mUnitID = 11;
        m.messages.items[1].mFields.mScrollSpeed = 0;
        assert!(matches!(
            dialog.next(&m, true, |id| {
                assert_eq!(id, 11);
                Some(UnitHandle::fixture(1))
            }),
            ClearCamera
        ));
        m.messages.items[1].mFields.mUnitID = 13;
        m.messages.items[1].mFields.mScrollSpeed = 4;
        let step = dialog.next(&m, true, |id| UnitHandle::from_u64(id.into()));
        let Move { unit, speed: 4, facing: true } = step else { panic!("the camera moves") };
        assert_eq!(unit, UnitHandle::from_u64(13));
        assert!(matches!(dialog.next(&m, true, |_| unreachable!()), Finish(1)));
        finish_dialog(&mut m, 1, DialogId(1));
        assert_eq!(m.fields.mShowingDialog, Some(DialogId(1)));
        assert_eq!(m.messages.items.len(), 1);
    }

    #[test]
    fn a_missing_unit_or_negative_speed_skips_camera_motion() {
        for (unit, speed) in [(0, 1), (1, -1)] {
            let mut m = manager();
            m.messages.resize(1);
            m.messages.items[0].mFields.mScrollSpeed = speed;
            let mut dialog = Dialog::Choose;
            assert!(matches!(dialog.next(&m, false, |_| unreachable!()), DialogAction::Post(_)));
            assert!(matches!(dialog.next(&m, false, |_| UnitHandle::from_u64(unit)), DialogAction::Finish(0)));
        }
    }

    #[test]
    fn a_cinematic_selects_only_its_messages_and_commit_uses_the_live_queue() {
        let mut m = manager();
        m.messages.resize(3);
        assert_eq!(dialog(&m, false), Some((0, false)));
        assert_eq!(dialog(&m, true), None);
        m.messages.items[1].mFields.mIsCinematic = true;
        m.messages.items[1].mSound.assign_bytes(b"voice");
        let (i, voiced) = dialog(&m, true).unwrap();
        assert_eq!((i, voiced), (1, true));
        // Simulate a callback inserting a different trailing record.
        m.messages.items[2].mFields.mUnitID = 42;
        finish_dialog(&mut m, i, DialogId(1));
        assert_eq!(m.messages.items.len(), 2);
        assert_eq!(m.messages.items[1].mFields.mUnitID, 42);
        assert_eq!(m.fields.mShowingDialog, Some(DialogId(1)));
    }
}
