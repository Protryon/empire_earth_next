//! The AI stage of the shared tick driver. Keep the owner here, outside the
//! micro scan and strategy decisions. Every call into Lua, profiling or file
//! selection happens after the preceding arena edit has released its borrow.

use super::{GameWorld, TickCompletion, TickLog};
use crate::ai::llm::{Delivery, ReplyReplay, ReplySlot};
use crate::ai::manifest::Entry;
pub use crate::ai::next_game::schedule::Request;
use crate::ai::next_game::{
    schedule::{Advance, Run, Tick, TurnInput},
    trace, ScriptInputs,
};
use crate::tech::civ_file::Civilization;
use crate::world::game_hooks::{Access, WorldStore};
use std::{collections::BTreeMap, sync::Arc};

#[must_use]
pub struct AiTick<'w> {
    owner: &'w dyn GameWorld,
    tick: Tick,
}

impl<'w> TickLog<'w> {
    /// Sample the log after it advances. Collect the checksum under a read
    /// before the game loads scripts or samples a language model response.
    pub fn after_log(self, log_open: bool, inputs: &i32) -> (TickCompletion<'w>, Option<AiTick<'w>>) {
        let owner = self.tick.owner;
        let ai = owner
            .inspect(|world| Tick::begin_in(world, self.time, log_open, inputs))
            .map(|tick| AiTick { owner, tick });
        (TickCompletion { owner, clock: self.tick.clock }, ai)
    }
}

impl<'w> AiTick<'w> {
    pub fn trace_line(&self) -> Option<&[u8]> {
        self.tick.trace_line()
    }

    pub fn input_tick(&self) -> ReplySlot {
        self.tick.input_tick
    }

    /// Run a recorded turn with the same micro and strategy code as the game.
    /// The caller installs Lua modules on the AI session at setup. A missing
    /// civilization file still commits the choice, as a failed game load does.
    /// Profiling is diagnostic only and consumes no wall clock during replay.
    /// Before strategy collection, a restored micro script can query installed
    /// players, units, memory, visibility, time and replies without a published
    /// RTS header. Use [`crate::ai::next_game::schedule::start_installed_players`]
    /// to schedule a new match or [`crate::ai::next_game::schedule::restore_installed_players`]
    /// for an already started strategy roster.
    /// Commands that need game-only services still require publication.
    pub fn replay(
        self,
        store: &Arc<WorldStore>,
        catalog: &[Entry],
        civilizations: &BTreeMap<Vec<u8>, Civilization>,
        replies: &mut ReplyReplay,
    ) -> Result<(), &'static str> {
        self.replay_round(store, catalog, civilizations, replies, None)
    }

    pub(super) fn replay_round(
        self,
        store: &Arc<WorldStore>,
        catalog: &[Entry],
        civilizations: &BTreeMap<Vec<u8>, Civilization>,
        replies: &mut ReplyReplay,
        victory: Option<crate::units::game_over::OfflineVictory>,
    ) -> Result<(), &'static str> {
        if !matches!(self.owner.access(std::panic::Location::caller()), Access::Standalone(actual) if std::ptr::eq(actual, store.as_ref()))
        {
            return Err("AI replay belongs to another store");
        }
        let input = TurnInput::Replay { store, catalog, replies, victory };
        let world = self.tick.publication.clone().read_for(store.as_ref());
        let scripts = ScriptInputs::standalone(store, &world, catalog);
        let Some(mut decisions) = self.start(scripts, input)? else { return Ok(()) };
        while let Some(request) = decisions.run() {
            match request {
                Request::StartProfile => {}
                Request::EndProfile => decisions.report_profile(0),
                Request::Civilization { player, path } => {
                    if let Some(choice) = civilizations.get(path) {
                        choice.apply(store.as_ref(), player);
                    }
                }
            }
        }
        Ok(())
    }

    /// Bind a live game turn to one arena and one immutable script catalog.
    /// Only file reads, profiling and output delivery need the game.
    pub fn start_game<'s>(
        self,
        owner: &'static dyn GameWorld,
        token: &'s crate::world::WorldRead<'s>,
        catalog: &'s [Entry],
        reply: Option<Delivery>,
    ) -> Option<Decisions<'w, 's>> {
        assert!(std::ptr::addr_eq(self.owner, owner), "AI tick belongs to another world");
        self.start(ScriptInputs::new(owner, token, catalog), TurnInput::Live(reply))
            .expect("only replay admission can fail")
    }

    /// Consume this tick's reply exactly once before looking for due work.
    /// An idle scan or skipped seat completes without needing a script VM.
    fn start<'s>(
        self,
        scripts: ScriptInputs<'s>,
        input: TurnInput<'_>,
    ) -> Result<Option<Decisions<'w, 's>>, &'static str> {
        let mut decisions = Decisions { owner: self.owner, run: self.tick.start(scripts) };
        match decisions.advance(Some(input))? {
            Advance::Work => Ok(Some(decisions)),
            Advance::Done => Ok(None),
            Advance::Profile { .. } => unreachable!("micro scan has no strategy profile"),
        }
    }
}

#[must_use]
pub struct Decisions<'w, 's> {
    owner: &'w dyn GameWorld,
    run: Run<'s>,
}

impl Decisions<'_, '_> {
    fn advance(&mut self, initial: Option<TurnInput<'_>>) -> Result<Advance, &'static str> {
        self.owner.update(|world| {
            if let Some(input) = initial {
                self.run.admit_in(world, input)?;
            }
            Ok(self.run.advance_in(world))
        })
    }

    /// Run through all internal decisions. Resume only after an external
    /// request returns, including a failed civilization file application.
    pub fn run(&mut self) -> Option<Request> {
        loop {
            if let std::ops::ControlFlow::Break(request) = self.run.dispatch() {
                return request;
            }
            match self.advance(None).expect("already admitted") {
                Advance::Work => {}
                Advance::Done => return None,
                Advance::Profile { .. } => unreachable!("profile requires an external clock sample"),
            }
        }
    }

    /// Resolve the current seat after sampling the clock. Report after
    /// releasing the arena, then commit the cursor on the next edit.
    pub fn report_profile(&mut self, micros: i64) {
        let Advance::Profile { session, player, time } = self.advance(None).expect("already admitted") else {
            unreachable!("AI turn did not request a profile")
        };
        trace::ee_ai_trace_profile(&session, player, time, micros);
    }
}
