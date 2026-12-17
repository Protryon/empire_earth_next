//! One standalone server boundary. Transport has already validated packet
//! fields and resolved their order. No files, network clients or clock
//! callbacks are needed for a turn.
use super::{
    advance_started, Inputs, OfflineInputs, OfflineRound, Outcome, PlayerId, Scripts, WeatherManager, WorldStore,
};
use crate::netmsg::{
    batch::TickHeader,
    bodies::replay::{self, Cursor, Message, Rules},
};
use crate::world::{game_hooks::RestoreRecord, outputs::Output};
use std::sync::Arc;

/// Carry alongside the owning world across steps. A restored match also
/// needs its remaining packet tape, scripts, round and physics save.
#[derive(Default)]
pub struct Server {
    pub cursor: Cursor,
    pub time_of_day: f32,
    pub yaw: f32,
    pub weather: Option<WeatherManager>,
}

pub struct Batch<'a, 'b> {
    pub header: TickHeader,
    pub messages: &'a mut [Message<'b>],
    pub ticks_per_second: u32,
    pub cheats_enabled: bool,
}

#[derive(Default)]
pub struct Turn<'a> {
    pub local: Option<PlayerId>,
    /// A completion belongs to its admitted batch. Pass None while draining tick debt.
    pub dialog: Option<crate::scenario::round::DialogCompletion>,
    pub message_fields: &'a [replay::Supplement<'a>],
    pub scenario_game: bool,
    pub scripts: Option<Scripts<'a>>,
    pub scenario: OfflineInputs<'a>,
    pub round: Option<&'a mut OfflineRound>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ServerError {
    OutstandingTicks,
    MissingDialogContext,
    Input(replay::Error),
    Tick(super::Error),
}

pub struct Step {
    /// The server never performs host diagnostic dumps.
    pub skipped_dumps: Vec<String>,
    /// Includes pending output from setup, repairs and commands in order.
    pub outputs: Vec<Output>,
    /// None means the batch requested no physics step.
    pub tick: Result<Option<Outcome>, ServerError>,
}

/// Finish admission in the final repair edit, before installing a new batch.
/// The load queue can restore debt even on a previously idle server.
pub(crate) struct Admission<'a> {
    server: &'a mut Server,
    has_batch: bool,
    valid: &'a mut Result<(), ServerError>,
}

impl Admission<'_> {
    pub(crate) fn after_repairs(self, world: &mut crate::World) {
        if self.has_batch && world.saved_physics().mTicksToProcess != 0 {
            *self.valid = Err(ServerError::OutstandingTicks);
            return;
        }
        if self.valid.is_ok() {
            let pending = &mut self.server.cursor.pending_daylight;
            if let Some(hour) = world.apply_daylight(pending) {
                self.server.time_of_day = hour;
            }
            pending.clear();
        }
    }
}

impl Server {
    /// Run pending repairs, deliver previously posted daylight commands,
    /// admit at most one batch and process at most one tick. For additional
    /// ticks from a batch pass None. Empty batches can still change state.
    /// Recover from a checkpoint on command or simulation failure. Return
    /// queued outputs even after a partially committed turn.
    pub fn step(&mut self, store: &Arc<WorldStore>, batch: Option<Batch<'_, '_>>, turn: Turn<'_>) -> Step {
        self.step_at_speed(store, batch, turn, None)
    }

    pub(crate) fn step_at_speed(
        &mut self,
        store: &Arc<WorldStore>,
        batch: Option<Batch<'_, '_>>,
        turn: Turn<'_>,
        speed: Option<f32>,
    ) -> Step {
        let mut valid = Self::validate(batch.as_ref(), &turn);
        let admission = Admission { server: self, has_batch: batch.is_some(), valid: &mut valid };
        let skipped_dumps = crate::world::game_hooks::LoadQueue::server_records(
            store,
            turn.round.as_ref().map(|r| r.victory),
            admission,
        )
        .map(|RestoreRecord::Dump(path)| path)
        .collect();
        let tick = valid.and_then(|()| self.run(store, batch, turn, speed));
        let outputs = store.update(crate::World::take_outputs).unwrap_or_default();
        Step { skipped_dumps, outputs, tick }
    }

    fn validate(batch: Option<&Batch<'_, '_>>, turn: &Turn<'_>) -> Result<(), ServerError> {
        if let Some(input) = batch {
            if !replay::valid_counts(input.header, input.messages.len(), turn.message_fields.len()) {
                return Err(ServerError::Input(replay::Error::Count));
            }
        } else if !turn.message_fields.is_empty() {
            return Err(ServerError::Input(replay::Error::Count));
        }
        if turn.dialog.is_some() && (batch.is_none() || turn.round.is_none()) {
            return Err(ServerError::MissingDialogContext);
        }
        Ok(())
    }

    fn run(
        &mut self,
        store: &Arc<WorldStore>,
        batch: Option<Batch<'_, '_>>,
        mut turn: Turn<'_>,
        game_speed: Option<f32>,
    ) -> Result<Option<Outcome>, ServerError> {
        if let Some(input) = batch {
            let rules = Rules {
                ticks_per_second: input.ticks_per_second,
                cheats_enabled: input.cheats_enabled,
                victory: turn.round.as_ref().map(|round| round.victory),
            };
            let local = replay::LocalInputs { player: turn.local, fields: turn.message_fields, dialog: turn.dialog };
            self.cursor
                .play_at_speed(store, rules, input.header, input.messages, local, game_speed)
                .map_err(ServerError::Input)?;
        }
        let speed = turn.round.as_mut().map(|round| &mut round.speed);
        let setup = crate::app::active::TurnSetup::Server(speed);
        let admitted = super::TickDriver::admit(store.as_ref(), 0, turn.local, setup);
        let inputs = Inputs {
            authority: true,
            local: turn.local,
            scenario_game: turn.scenario_game,
            processed: self.cursor.processed,
            time_of_day: self.time_of_day,
            yaw: self.yaw,
            weather: self.weather,
            scripts: turn.scripts,
            scenario: turn.scenario,
            round: turn.round,
        };
        let result = advance_started(store, inputs, admitted).map_err(ServerError::Tick)?;
        if let Some(outcome) = &result {
            self.weather = self.weather.map(|previous| outcome.next_weather(previous));
            self.time_of_day = outcome.time_of_day;
            self.yaw = outcome.weather.yaw;
        }
        Ok(result)
    }
}
