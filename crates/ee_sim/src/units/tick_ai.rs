//! The AI stage of the shared tick driver. Keep the owner here, outside the
//! micro scan and strategy decisions. Every call into Lua, capture or file
//! selection happens after the preceding arena edit has released its borrow.

use super::{GameWorld, TickCompletion, TickLog};
use crate::ai::llm::LlmResponse;
pub use crate::ai::next_game::schedule::Request;
use crate::ai::next_game::{
    schedule::{Run, Tick},
    ScriptInputs,
};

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
        (TickCompletion(self.tick), ai)
    }
}

impl<'w> AiTick<'w> {
    pub fn trace_line(&self) -> Option<&[u8]> {
        self.tick.trace_line()
    }

    /// Consume this tick's reply exactly once before looking for due work.
    /// An idle scan or skipped seat completes without needing a script VM.
    pub fn start<'s>(self, reply: Option<LlmResponse>) -> Option<Decisions<'w, 's>> {
        let mut decisions = Decisions { owner: self.owner, run: self.tick.start(reply) };
        decisions.advance().then_some(decisions)
    }
}

#[must_use]
pub struct Decisions<'w, 's> {
    owner: &'w dyn GameWorld,
    run: Run<'s>,
}

impl<'s> Decisions<'_, 's> {
    fn advance(&mut self) -> bool {
        self.owner.update(|world| self.run.advance_in(world))
    }

    /// Run through all internal decisions. Resume only after an external
    /// request returns, including a failed civilization file application.
    pub fn run(&mut self, scripts: ScriptInputs<'s>) -> Option<Request> {
        loop {
            if let std::ops::ControlFlow::Break(request) = self.run.dispatch(scripts) {
                return request;
            }
            if !self.advance() {
                return None;
            }
        }
    }

    pub fn report_profile(&mut self, micros: i64) {
        self.run.report_profile(micros);
    }
}
