//! Shared sequencing for admitted physics ticks. The game and standalone
//! runner supply the same explicit owner. Only the outer driver needs it.
//! Gameplay phases take fresh World borrows around reentrant operations.

use super::physics_tick::{CivTimer, PhysicsTick, Weather, WeatherSample};
use crate::app::{active, capture::Divergence, storm::StormSchedule};
use crate::astar::pm::{PathMutation, PathUpdate};
use crate::tech::calamity_record::CalamityTick;
use crate::world::environment::StormProjection;
use crate::world::game_hooks::GameWorld;
use crate::world::{Player, WorldView};
use ee_data::tables::SimulationData;
use ee_data::world_constants::EEWorldConstant;
use std::sync::Arc;

#[cfg(not(test))]
#[path = "tick_ai.rs"]
pub mod ai;
#[path = "tick_offline.rs"]
pub mod offline;

/// An admitted tick with the active lists ready for civilization, resource
/// and weather work. Idle and terminal clocks do not admit the active lists.
#[must_use]
pub struct TickDriver<'a> {
    owner: &'a dyn GameWorld,
    timing: PhysicsTick,
    civilization_enabled: bool,
    data: Arc<SimulationData>,
    clock: &'a super::physics_save::SessionClock,
    random: &'a ee_base::random::RandomStream,
    recording: &'a crate::app::capture::Recording,
    calamities: &'a Arc<crate::tech::calamity_record::Calamities>,
}

/// Only the active civilization timer needs role and local slot information.
/// A spectator may still be the authority for warning and expiry messages.
#[derive(Default)]
pub struct CivilizationInputs {
    pub server: bool,
    pub scenario_editor: bool,
    pub scenario_game: bool,
    pub local_pending: bool,
}

impl CivilizationInputs {
    fn consume(self, saved: &mut super::physics_save::EeUnitsPhysicsSaved) -> CivTimer {
        let can_buy = !self.scenario_editor && !self.scenario_game;
        saved.civilization(self.server, can_buy, can_buy && self.local_pending)
    }

    /// Copy the decision while the local slot is borrowed. The timer runs
    /// after the caller has released its roster view.
    pub fn with_local(mut self, player: Option<&Player>) -> Self {
        self.local_pending = player.is_some_and(active::needs_civilization);
        self
    }
}

/// A notice can change the clock before the resource timer runs.
#[must_use]
pub struct ResourceCheck<'a>(TickDriver<'a>);

/// A resource notification precedes sampling the current weather.
#[must_use]
pub struct WeatherStep<'a> {
    tick: TickDriver<'a>,
    pub resources_due: bool,
}

/// The session admits only its enabled manager. The synthetic clock replay
/// checks deadlines alone, without admitting storm work or extra draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WeatherManager {
    Installed { manager: usize, schedule: StormSchedule },
    ClockOnly { deadline: u32 },
}

fn resource_delay(data: &SimulationData) -> i32 {
    data.world_entry(EEWorldConstant::kWorldDeathmatchJitManufacturingDelay as u32).unwrap_or_default().mLongValue
}

fn weather_deadline(world: &crate::World, manager: Option<WeatherManager>) -> Option<u32> {
    match manager {
        Some(WeatherManager::Installed { manager, schedule }) => {
            (world.storms.enabled_manager() == Some(manager)).then_some(schedule.next_step)
        }
        Some(WeatherManager::ClockOnly { deadline }) => Some(deadline),
        None => None,
    }
}

/// With no notices between timers, the final activation edit can commit
/// all three in order. Wind still draws after the clock has been published.
pub(crate) struct StandaloneTimers {
    server: bool,
    scenario_game: bool,
    local: Option<crate::ids::PlayerId>,
    time_of_day: f32,
    weather: Option<WeatherManager>,
}

#[derive(Default)]
pub(crate) struct TimerSample {
    civilization: CivTimer,
    resources_due: bool,
    weather: Option<WeatherDraw>,
}

struct WeatherDraw {
    sample: WeatherSample,
    wind: Option<f32>,
}

impl WeatherDraw {
    /// Publish daylight before deciding whether the wind draw can run in
    /// the same edit. No storm advances until the caller applies the sample.
    fn prepare(world: &mut crate::World, sample: WeatherSample) -> Self {
        Self { sample, wind: world.draw_before_delivery() }
    }
}

impl StandaloneTimers {
    pub(crate) fn consume(self, world: &mut crate::World, data: &SimulationData) -> TimerSample {
        let inputs =
            CivilizationInputs { server: self.server, scenario_game: self.scenario_game, ..Default::default() }
                .with_local(self.local.and_then(|id| world.player(id)));
        let delay = resource_delay(data);
        let deadline = weather_deadline(world, self.weather);
        let (civilization, resources_due, sample) = world.update_physics(|saved| {
            let civilization = inputs.consume(saved);
            let resources_due = saved.resource_timer_due(delay);
            (civilization, resources_due, saved.prepare_weather(self.time_of_day, deadline))
        });
        TimerSample { civilization, resources_due, weather: Some(WeatherDraw::prepare(world, sample)) }
    }
}

struct DueStorms {
    manager: usize,
    schedule: StormSchedule,
    time: u32,
}

/// Publish daylight, yaw and wind direction before advancing any due storms.
#[must_use]
pub struct StormStep<'a> {
    tick: TickDriver<'a>,
    due: Option<DueStorms>,
}

/// Carry the schedule forward to the next tick. Movement and expiration
/// are already committed even if no renderer consumes the projections.
pub struct StormUpdate {
    pub manager: usize,
    pub schedule: StormSchedule,
    pub changes: Vec<StormProjection>,
}

/// Publish the manager's new schedule and visual changes before pathfinding.
#[must_use]
pub struct PathStep<'a>(TickDriver<'a>);

/// Area effects have run when due. A recorder may inspect the result
/// before the shift clock is sampled.
#[must_use]
pub struct AreaCheck<'a> {
    tick: TickDriver<'a>,
    pub area_due: bool,
}

/// Run any due shift check before entering the deferred player output scope.
#[must_use]
pub struct PlayerUpdate<'a> {
    tick: TickDriver<'a>,
    pub shift_due: bool,
}

/// Delivery of queued unit outputs and presentation work can reenter
/// before the active cast list and its elapsed time are sampled.
#[must_use]
pub struct AfterUnits<'a>(TickDriver<'a>);

#[must_use]
pub struct CalamityPhase<'a> {
    tick: TickDriver<'a>,
    casts: CalamityTick,
}

/// Use one game time for the log and subsequent AI work, even if advancing
/// the log changes the published clock.
#[must_use]
pub struct TickLog<'a> {
    tick: TickDriver<'a>,
    time: u32,
}

/// Commit the tick after AI, scenario and result work.
#[must_use]
pub struct TickCompletion<'a> {
    owner: &'a dyn GameWorld,
    clock: &'a super::physics_save::SessionClock,
}

impl<'a> TickDriver<'a> {
    pub fn begin(owner: &'a dyn GameWorld, start_ms: u32) -> Option<Self> {
        Self::admit(owner, start_ms, None, active::TurnSetup::Live).map(|(tick, _)| tick)
    }

    fn admit(
        owner: &'a dyn GameWorld,
        start_ms: u32,
        inputs: Option<StandaloneTimers>,
        setup: active::TurnSetup<'_>,
    ) -> Option<(Self, TimerSample)> {
        let session = owner.tick_session()?;
        let active::AdmittedTurn { timing, data, civilization_enabled, timers } =
            active::activate_for_turn(owner, session, start_ms, inputs, setup)?;
        Some((
            Self {
                owner,
                timing,
                civilization_enabled,
                data,
                clock: &session.clock,
                random: &session.random,
                recording: &session.recording,
                calamities: &session.environment.calamities,
            },
            timers,
        ))
    }

    pub fn clock_ms(&self) -> f32 {
        self.timing.clock_ms
    }

    /// Each preceding notice may retire the arena. A stale timer cannot
    /// fire on the replacement or consume an interval from its clock.
    fn timer<R: Default>(&self, check: impl FnOnce(&mut crate::World) -> R, sim_world: &mut crate::World) -> R {
        {
            let world = &mut *sim_world;
            if std::ptr::eq(world.shared.clock.as_ref(), self.clock) {
                check(world)
            } else {
                R::default()
            }
        }
    }

    /// Immediately after activation, decide whether to query the UI and
    /// network role. The timer itself checks the live state again on commit.
    pub fn needs_civilization_inputs(&self) -> bool {
        self.civilization_enabled
    }

    pub fn civilization(
        self,
        inputs: CivilizationInputs,
        sim_world: &mut crate::World,
    ) -> (ResourceCheck<'a>, CivTimer) {
        let timer = self.timer(|world| world.update_physics(|saved| inputs.consume(saved)), sim_world);
        (ResourceCheck(self), timer)
    }
}

impl<'a> ResourceCheck<'a> {
    pub fn after_civilization(self, sim_world: &mut crate::World) -> WeatherStep<'a> {
        let delay = resource_delay(&self.0.data);
        let resources_due =
            self.0.timer(|world| world.update_physics(|saved| saved.resource_timer_due(delay)), sim_world);
        WeatherStep { tick: self.0, resources_due }
    }
}

impl<'a> WeatherStep<'a> {
    pub fn manufacturing_notice(&self, resources: u32, local: Option<&Player>) -> bool {
        let power = crate::tech_consts::EECivPowerID::kCivPowerJustInTimeManufacturing as i32;
        self.resources_due
            && resources == 4
            && local.is_some_and(|p| super::player_civ::has_power(&self.tick.data, p, power))
    }

    pub fn weather(
        self,
        time_of_day: f32,
        yaw: f32,
        manager: Option<WeatherManager>,
        sim_world: &mut crate::World,
    ) -> (StormStep<'a>, Weather) {
        let sample = self.sample_weather(time_of_day, manager, sim_world);
        self.finish_weather(yaw, manager, sample, sim_world)
    }

    fn sample_weather(
        &self,
        time_of_day: f32,
        manager: Option<WeatherManager>,
        sim_world: &mut crate::World,
    ) -> Option<WeatherDraw> {
        // Resolve the installed manager and consume daylight together.
        self.tick.timer(
            |world| {
                let deadline = weather_deadline(world, manager);
                let sample = world.update_physics(|saved| saved.prepare_weather(time_of_day, deadline));
                Some(WeatherDraw::prepare(world, sample))
            },
            sim_world,
        )
    }

    /// Daylight is visible to output handlers before wind is sampled.
    pub fn weather_connected(
        self,
        time_of_day: f32,
        yaw: f32,
        manager: Option<WeatherManager>,
        store: &crate::world::game_hooks::WorldStore,
        sink: &dyn crate::world::game_hooks::OutputSink,
    ) -> (StormStep<'a>, Weather) {
        let (sample, batch) =
            store.commit_at(std::panic::Location::caller(), |world| self.sample_weather(time_of_day, manager, world));
        if let Some(batch) = batch {
            sink.deliver(batch);
        }
        let sample = self.complete_sample(store, sample);
        store.update(|world| self.finish_weather(yaw, manager, sample, world))
    }

    fn complete_sample(
        &self,
        store: &crate::world::game_hooks::WorldStore,
        sample: Option<WeatherDraw>,
    ) -> Option<WeatherDraw> {
        sample.and_then(|mut sample| {
            if sample.wind.is_none() {
                let session = self.tick.owner.tick_session()?;
                let (draw, notice) = store.inspect(|world| {
                    std::ptr::eq(world.shared.as_ref(), session).then(|| session.random.begin_draw())
                })?;
                notice.deliver();
                if !store.inspect(|world| std::ptr::eq(world.shared.as_ref(), session)) {
                    return None;
                }
                sample.wind = Some(draw);
            }
            Some(sample)
        })
    }

    fn finish_weather(
        self,
        yaw: f32,
        manager: Option<WeatherManager>,
        sample: Option<WeatherDraw>,
        sim_world: &mut crate::World,
    ) -> (StormStep<'a>, Weather) {
        let input = sample.and_then(|WeatherDraw { sample, wind }| {
            let draw = match wind {
                Some(draw) => draw,
                None => {
                    let session = self.tick.owner.tick_session()?;
                    if !std::ptr::eq(session.clock.as_ref(), self.tick.clock) {
                        return None;
                    }
                    self.tick.owner.draw_after_delivery(session, sim_world)?
                }
            };
            Some((sample, draw))
        });
        let Some((sample, draw)) = input else {
            // A retired session cannot schedule work on a replacement manager.
            return (StormStep { tick: self.tick, due: None }, Weather::unchanged(yaw));
        };
        let weather = sample.finish(yaw, draw);
        let due = match (manager, weather.environment_ms) {
            (Some(WeatherManager::Installed { manager, schedule }), Some(time)) => {
                Some(DueStorms { manager, schedule, time })
            }
            _ => None,
        };
        (StormStep { tick: self.tick, due }, weather)
    }
}

impl<'a> StormStep<'a> {
    /// Consume the admitted time once. Storm callbacks can change the
    /// game speed used for subsequent deadlines, but not the sampled time.
    pub fn advance_storms(self, sim_world: &mut crate::World) -> (PathStep<'a>, Option<StormUpdate>) {
        let Self { tick, due } = self;
        let update = due.map(|DueStorms { manager, mut schedule, time }| {
            let changes = crate::world::environment::Storms::advance_storms(
                tick.owner,
                manager,
                time,
                tick.recording,
                tick.random,
                &mut schedule,
                sim_world,
            );
            StormUpdate { manager, schedule, changes }
        });
        (PathStep(tick), update)
    }
}

impl<'a> PathStep<'a> {
    pub fn after_weather(self, sim_world: &mut crate::World) -> AreaCheck<'a> {
        self.after_weather_in(false, sim_world)
    }

    fn paths(owner: &dyn GameWorld, sim_world: &mut crate::World) {
        if let Some(mut paths) = PathUpdate::begin(owner, sim_world) {
            while let Some(mut edit) = paths.run(sim_world) {
                // Every capture can use the published queues. Resume
                // the same repair only after its writer returns.
                while let Some(output) = edit.advance(sim_world) {
                    let Some(repair) = output.commit() else { break };
                    edit = PathMutation::Repair(repair);
                }
            }
        }
    }

    pub fn after_weather_connected(
        self,
        store: &crate::world::game_hooks::WorldStore,
        sink: &dyn crate::world::game_hooks::OutputSink,
    ) -> AreaCheck<'a> {
        use crate::tech::area_manager::AreaSweep;
        let tick = self.0;
        let ((), batch) = store.commit_at(std::panic::Location::caller(), |world| Self::paths(tick.owner, world));
        if let Some(batch) = batch {
            sink.deliver(batch);
        }
        let (area_due, batch) =
            store.commit_at(std::panic::Location::caller(), |world| tick.timer(crate::World::area_check_due, world));
        if let Some(batch) = batch {
            sink.deliver(batch);
        }
        if area_due {
            let mut sweep = AreaSweep::default();
            loop {
                let (more, batch) = store.commit_at(std::panic::Location::caller(), |world| {
                    let Some(callback) =
                        tick.timer(|world| sweep.advance(world, PhysicsTick::AREA_PERIOD_MS, false), world)
                    else {
                        return false;
                    };
                    sweep.deliver(tick.owner, callback, world);
                    true
                });
                if let Some(batch) = batch {
                    sink.deliver(batch);
                }
                if !more {
                    break;
                }
            }
        }
        AreaCheck { area_due, tick }
    }

    fn after_weather_in(self, cinematic: bool, sim_world: &mut crate::World) -> AreaCheck<'a> {
        use crate::tech::area_manager::{AreaSweep, Callback};
        let tick = self.0;
        let owner = tick.owner;
        Self::paths(owner, sim_world);
        // The path guard must be released before an area effect can change a unit.
        let mut area_due = false;
        let mut sweep = AreaSweep::default();
        while let Some(callback) = tick.timer(
            |world| {
                if !area_due {
                    area_due = world.area_check_due();
                    if !area_due {
                        return None;
                    }
                    // Deliver pending path outputs before reading the roster. Yield
                    // only once: standalone owners retain outputs for their caller.
                    if world.has_outputs() {
                        return Some(Callback::Publish);
                    }
                }
                sweep.advance(world, PhysicsTick::AREA_PERIOD_MS, cinematic)
            },
            sim_world,
        ) {
            sweep.deliver(owner, callback, sim_world);
        }
        AreaCheck { area_due, tick }
    }
}

impl<'a> AreaCheck<'a> {
    pub fn after_area(self, sim_world: &mut crate::World) -> PlayerUpdate<'a> {
        let shift_due = self.tick.timer(crate::World::shift_check_due, sim_world);
        PlayerUpdate { shift_due, tick: self.tick }
    }
}

impl<'a> PlayerUpdate<'a> {
    /// Sample the sweep clock inside the caller's output scope. Return the
    /// capture result separately so delivery finishes before error handling.
    pub fn update_units(
        self,
        roster: Option<WorldView<'_>>,
        sim_world: &mut crate::World,
    ) -> (AfterUnits<'a>, Result<(), Divergence>) {
        let owner = self.tick.owner;
        let mut updates = super::player_tick::UnitUpdates::new(roster, self.tick.recording);
        while let Some(phase) = updates.run(owner, sim_world) {
            phase.prepare(sim_world);
        }
        // Only the capture footer needs the post-callback tick count.
        let result = if self.tick.recording.active() {
            updates.finish(self.tick.clock.saved().mNumTicksDone)
        } else {
            drop(updates);
            Ok(())
        };
        (AfterUnits(self.tick), result)
    }
}

impl<'a> AfterUnits<'a> {
    /// Sample the admitted simulation after unit notifications. The renderer
    /// adds the viewer, display speeds and wind to this same clock sample.
    pub fn effect_tick(&self) -> crate::world::effect_store::EffectTick {
        self.0.clock.saved().into()
    }

    pub fn after_effects(self) -> CalamityPhase<'a> {
        let elapsed = self.0.clock.saved().mTickTime;
        let casts = CalamityTick::begin(self.0.calamities, elapsed);
        CalamityPhase { tick: self.0, casts }
    }
}

impl<'a> CalamityPhase<'a> {
    /// Finish the live list, including orders appended by earlier casts,
    /// before sampling the clock for logging and AI.
    pub fn after_calamities(mut self, sim_world: &mut crate::World) -> TickLog<'a> {
        self.casts.advance(self.tick.owner, sim_world);
        TickLog { time: self.tick.clock.saved().mGameTime as u32, tick: self.tick }
    }
}

impl TickLog<'_> {
    /// Game log headers use the same rules snapshot as tick admission.
    pub fn data(&self) -> &Arc<SimulationData> {
        &self.tick.data
    }

    pub fn time(&self) -> u32 {
        self.time
    }
}

impl TickCompletion<'_> {
    /// Flush outstanding work and return whether this session has a
    /// one-shot game-start notification for the UI.
    pub fn finish(self, end_ms: u32, sim_world: &mut crate::World) -> bool {
        self.finish_round(end_ms, None, sim_world)
    }

    /// Complete placement and deliver its notifications before consuming the start flag.
    pub fn finish_connected(
        self,
        end_ms: u32,
        store: &crate::world::game_hooks::WorldStore,
        sink: &dyn crate::world::game_hooks::OutputSink,
    ) -> bool {
        let current = |world: &crate::World| std::ptr::eq(self.clock, world.shared.clock.as_ref());
        // A pending callback can replace the session before placement begins.
        let ((), pending) = store.commit_at(std::panic::Location::caller(), |_| ());
        if let Some(batch) = pending {
            sink.deliver(batch);
        }
        let ((), batch) = store.commit_at(std::panic::Location::caller(), |world| {
            if current(world) {
                active::flush_world(self.owner, world);
            }
        });
        if let Some(batch) = batch {
            sink.deliver(batch);
        }
        store.update(|world| current(world) && world.finish_physics_tick(end_ms))
    }

    fn finish_round(
        self,
        end_ms: u32,
        manager: Option<crate::ids::ScenarioManagerId>,
        sim_world: &mut crate::World,
    ) -> bool {
        active::finish_tick(self.owner, manager, self.clock, end_ms, sim_world)
    }
}
