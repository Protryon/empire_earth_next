//! Advance a standalone session after its ordered input batch. Load repairs
//! must run before that batch. No file, network or presentation callbacks run
//! here. Drain queued outputs separately, even when a replay is rejected.
use super::{CivTimer, Divergence, StormUpdate, TickDriver, Weather, WeatherManager};
use crate::{
    ai::{llm::ReplyReplay, manifest::Entry},
    ids::PlayerId,
    scenario::round::{OfflineInputs, OfflineRound, RoundError},
    tech::civ_file::Civilization,
    world::game_hooks::WorldStore,
};
use std::collections::BTreeMap;
use std::rc::Rc;

pub struct Scripts<'a> {
    pub catalog: &'a [Entry],
    pub civilizations: &'a BTreeMap<Vec<u8>, Civilization>,
    pub replies: &'a mut ReplyReplay,
}

#[derive(Default)]
pub struct Inputs<'a> {
    pub authority: bool,
    pub local: Option<PlayerId>,
    pub scenario_game: bool,
    pub processed: i32,
    pub time_of_day: f32,
    pub yaw: f32,
    pub weather: Option<WeatherManager>,
    pub scripts: Option<Scripts<'a>>,
    pub scenario: OfflineInputs<'a>,
    pub round: Option<&'a mut OfflineRound>,
}

pub struct Outcome {
    pub civilization: CivTimer,
    pub resources_due: bool,
    pub weather: Weather,
    pub time_of_day: f32,
    pub storms: Option<StormUpdate>,
    pub area_due: bool,
    pub shift_due: bool,
    pub result: Option<i64>,
}

impl Outcome {
    /// Carry the previous deadline across disabled and not-yet-due ticks.
    /// A sweep can only publish to the manager that supplied its schedule.
    /// Scenario or load work may have selected another manager since then.
    pub fn next_weather(&self, previous: WeatherManager) -> WeatherManager {
        match (previous, self.storms.as_ref()) {
            (WeatherManager::Installed { manager, .. }, Some(update)) if manager == update.manager => {
                WeatherManager::Installed { manager, schedule: update.schedule }
            }
            _ => previous,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Capture(Divergence),
    MissingScripts,
    Ai(&'static str),
    Scenario(RoundError),
}

/// The session clock admits at most one tick. The caller carries daylight,
/// yaw and [the storm schedule](Outcome::next_weather) into the next tick. An error stops the
/// replay at the failing phase. Earlier edits remain committed, so recover
/// from a checkpoint instead of retrying the input on this session.
pub fn advance(store: &Rc<WorldStore>, input: Inputs<'_>) -> Result<Option<Outcome>, Error> {
    advance_started(store, input, false)
}

fn advance_started(store: &Rc<WorldStore>, mut input: Inputs<'_>, server_turn: bool) -> Result<Option<Outcome>, Error> {
    use crate::app::active::TurnSetup;
    let setup = if server_turn {
        TurnSetup::Server(input.round.as_mut().map(|round| &mut round.speed))
    } else {
        TurnSetup::Direct(input.round.as_ref().map(|r| r.victory))
    };
    let timers = super::StandaloneTimers {
        server: input.authority,
        scenario_game: input.scenario_game,
        local: input.local,
        time_of_day: input.time_of_day,
        weather: input.weather,
    };
    // Profiling is disabled during deterministic replay.
    let Some((tick, super::TimerSample { civilization, resources_due, weather })) =
        TickDriver::admit(store.as_ref(), 0, Some(timers), setup)
    else {
        return Ok(None);
    };
    let step = super::WeatherStep { tick, resources_due };
    let weather = step.complete_sample(store.as_ref(), weather);
    let (step, weather) = store.update(|world| step.finish_weather(input.yaw, input.weather, weather, world));
    let (log, storms, area_due, shift_due) = store.update(|sim_world| -> Result<_, Error> {
        let (paths, storms) = step.advance_storms(sim_world);
        let area = paths.after_weather_in(input.round.as_ref().is_some_and(|round| round.victory.cinematic), sim_world);
        let area_due = area.area_due;
        let players = area.after_area(sim_world);
        let shift_due = players.shift_due;
        let (units, capture) = players.update_units(None, sim_world);
        capture.map_err(Error::Capture)?;
        crate::world::effect_store::offline::update(store.as_ref(), units.effect_tick(sim_world), sim_world);
        let log = units.after_effects(sim_world).after_calamities(sim_world);
        Ok((log, storms, area_due, shift_due))
    })?;
    let victory = input.round.as_ref().map(|round| round.victory);
    let completion = log.advance_ai(store, input.processed, input.scripts, victory)?;
    store.update(|sim_world| {
        let mut time_of_day = weather.daylight.unwrap_or(input.time_of_day);
        let manager = input.round.as_ref().map(|round| round.victory.manager);
        let result = if let Some(round) = input.round {
            round.time_of_day = time_of_day;
            let result = round.run_with_inputs(store.as_ref(), input.scenario, sim_world).map_err(Error::Scenario)?;
            time_of_day = round.time_of_day;
            Some(result)
        } else {
            None
        };
        completion.finish_round(0, manager, sim_world);
        Ok(Some(Outcome { civilization, resources_due, weather, time_of_day, storms, area_due, shift_due, result }))
    })
}

#[path = "offline_server.rs"]
mod server;
pub(crate) use server::Admission;
pub use server::{Batch, Server, ServerError, Step, Turn};

#[path = "offline_batch.rs"]
mod batch;
pub use batch::{InputTape, RestoredBatch};

#[path = "offline_checkpoint.rs"]
mod checkpoint;
#[path = "offline_group_routes.rs"]
mod group_routes;
pub(crate) use group_routes::GroupRoutes;
#[path = "offline_sections.rs"]
mod sections;

#[path = "offline_roster.rs"]
mod roster;
pub use roster::{ComputerSeat, PlayerModifiers, Roster, Seat, SeatActivity, SeatIdentity};

#[path = "offline_ai_checkpoint.rs"]
mod ai_checkpoint;
pub use ai_checkpoint::AiCheckpoint;
#[path = "offline_units.rs"]
mod ordinary;
pub use ordinary::UnitArchive;

#[path = "offline_match.rs"]
mod archive;
#[path = "offline_civilizations.rs"]
mod civilizations;
#[path = "offline_research.rs"]
mod research;
#[path = "offline_towns.rs"]
mod towns;
#[path = "offline_upgrades.rs"]
mod upgrades;
pub use archive::{MatchArchive, MatchSections, MatchUnits};

#[path = "offline_terrain.rs"]
pub(crate) mod terrain;
pub use terrain::TerrainArchive;
