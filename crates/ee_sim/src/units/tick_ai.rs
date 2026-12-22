//! The AI stage of the shared tick driver. Keep the owner here, outside the
//! micro scan and strategy decisions. Every call into Lua, profiling or file
//! selection happens after the preceding arena edit has released its borrow.

use super::{
    offline::{Error, Scripts},
    GameWorld, TickCompletion, TickLog,
};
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
    pub fn after_log(
        self,
        log_open: bool,
        inputs: &i32,
        sim_world: &crate::World,
    ) -> (TickCompletion<'w>, Option<AiTick<'w>>) {
        let owner = self.tick.owner;
        let ai = Tick::begin_in(sim_world, self.time, log_open, inputs).map(|tick| AiTick { owner, tick });
        (TickCompletion { owner, clock: self.tick.clock }, ai)
    }

    /// A standalone batch already supplies its script catalog and reply
    /// tape. Discover the roster, validate the tape and scan the first seat
    /// in the same edit. The publication token lives until dispatch ends.
    pub(super) fn advance_ai(
        self,
        store: &Arc<WorldStore>,
        processed: i32,
        scripts: Option<Scripts<'_>>,
        victory: Option<crate::units::game_over::OfflineVictory>,
    ) -> Result<TickCompletion<'w>, Error> {
        let owner = self.tick.owner;
        check_store(owner, store).map_err(Error::Ai)?;
        let mut publication = None;
        let civilizations = scripts.as_ref().map(|s| s.civilizations);
        let start =
            Start::Offline { store, publication: &mut publication, time: self.time, processed, scripts, victory };
        let pending = Decisions { owner, run: None };
        if let Some(decisions) = store.update(|world| pending.begin(start, world))? {
            decisions.replay(store, civilizations.expect("admitted script inputs"));
        }
        Ok(TickCompletion { owner, clock: self.tick.clock })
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
        check_store(self.owner, store)?;
        let input = TurnInput::Replay { store, catalog, replies, victory: None };
        let world = self.tick.publication.clone().read_for(store.as_ref());
        let scripts = ScriptInputs::standalone(store, &world, catalog);
        let pending = Decisions { owner: self.owner, run: Some(self.tick.start(scripts)) };
        match store.update(|world| pending.begin(Start::Prepared(input), world)) {
            Ok(Some(decisions)) => decisions.replay(store, civilizations),
            Ok(None) => {}
            Err(Error::Ai(message)) => return Err(message),
            Err(_) => unreachable!("a sampled turn has script inputs"),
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
        sim_world: &mut crate::World,
    ) -> Option<Decisions<'w, 's>> {
        assert!(std::ptr::addr_eq(self.owner, owner), "AI tick belongs to another world");
        let run = self.tick.start(ScriptInputs::new(owner, token, catalog));
        Decisions { owner: self.owner, run: Some(run) }
            .begin(Start::Prepared(TurnInput::Live(reply)), sim_world)
            .expect("only replay admission can fail")
    }
}

fn check_store(owner: &dyn GameWorld, store: &WorldStore) -> Result<(), &'static str> {
    if !matches!(owner.access(std::panic::Location::caller()), Access::Standalone(actual) if std::ptr::eq(actual, store))
    {
        return Err("AI replay belongs to another store");
    }
    Ok(())
}

enum Start<'s, 'store: 's> {
    Prepared(TurnInput<'s>),
    Offline {
        store: &'store Arc<WorldStore>,
        publication: &'s mut Option<crate::world::WorldRead<'store>>,
        time: u32,
        processed: i32,
        scripts: Option<Scripts<'s>>,
        victory: Option<crate::units::game_over::OfflineVictory>,
    },
}

#[must_use]
pub struct Decisions<'w, 's> {
    // held for the decisions' length (no callback reads it any more)
    #[allow(dead_code)]
    owner: &'w dyn GameWorld,
    run: Option<Run<'s>>,
}

impl<'w, 's> Decisions<'w, 's> {
    fn begin(mut self, start: Start<'s, '_>, sim_world: &mut crate::World) -> Result<Option<Self>, Error> {
        match self.advance(Some(start), sim_world)? {
            Advance::Work => Ok(Some(self)),
            Advance::Done => Ok(None),
            Advance::Profile { .. } => unreachable!("micro scan has no strategy profile"),
        }
    }

    fn advance(&mut self, initial: Option<Start<'s, '_>>, sim_world: &mut crate::World) -> Result<Advance, Error> {
        (|world: &mut crate::World| {
            if let Some(start) = initial {
                let input = match start {
                    Start::Prepared(input) => input,
                    Start::Offline { store, publication, time, processed, scripts, victory } => {
                        let Some(tick) = Tick::begin_in(world, time, false, &processed) else {
                            return Ok(Advance::Done);
                        };
                        let Scripts { catalog, replies, .. } = scripts.ok_or(Error::MissingScripts)?;
                        let token = publication.insert(tick.publication.clone().read_for(store.as_ref()));
                        self.run = Some(tick.start(ScriptInputs::standalone(store, token, catalog)));
                        TurnInput::Replay { store, catalog, replies, victory }
                    }
                };
                self.run.as_ref().expect("sampled turn").admit_in(world, input).map_err(Error::Ai)?;
            }
            Ok(self.run.as_mut().expect("admitted turn").advance_in(world))
        })(sim_world)
    }

    fn replay(mut self, store: &WorldStore, civilizations: &BTreeMap<Vec<u8>, Civilization>) {
        while let Some(request) = self.run(store) {
            match request {
                Request::StartProfile => {}
                Request::EndProfile => store.update(|world| self.report_profile(0, world)),
                Request::Civilization { player, path } => {
                    if let Some(choice) = civilizations.get(path.as_ref()) {
                        store.update(|world| choice.apply(store, player.raw_u64(), world));
                    }
                }
            }
        }
    }

    /// Run through all internal decisions. Resume only after an external
    /// request returns, including a failed civilization file application.
    pub fn run(&mut self, store: &crate::world::game_hooks::WorldStore) -> Option<Request> {
        loop {
            if let std::ops::ControlFlow::Break(request) = self.run.as_mut().expect("admitted turn").dispatch(store) {
                return request;
            }
            match store.update(|world| self.advance(None, world)).expect("already admitted") {
                Advance::Work => {}
                Advance::Done => return None,
                Advance::Profile { .. } => unreachable!("profile requires an external clock sample"),
            }
        }
    }

    /// Resolve the current seat after sampling the clock. Report after
    /// releasing the arena, then commit the cursor on the next edit.
    pub fn report_profile(&mut self, micros: i64, sim_world: &mut crate::World) {
        let Advance::Profile { player, time } = self.advance(None, sim_world).expect("already admitted") else {
            unreachable!("AI turn did not request a profile")
        };
        trace::ee_ai_trace_profile(sim_world, player, time, micros);
    }
}
