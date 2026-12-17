//! Transfer a verified native candidate into its own standalone server.
//! The session is the sole driver. No caller can replace its World or run
//! a tick independently of its scenario, clock and weather state.
use super::{NativeSetup, Phase};
use crate::{
    scenario::round::{OfflineInputs, OfflineRound},
    units::tick_driver::offline::{Batch, Scripts, Server, Step, Turn},
    world::game_hooks::WorldStore,
};
use std::sync::Arc;

pub struct NativeSession {
    pub(super) store: Arc<WorldStore>,
    pub(super) round: OfflineRound,
    pub(super) server: Server,
    counters: [u32; 8],
}

impl NativeSession {
    /// Admit one ordered batch or drain one outstanding tick. The session
    /// owns its local seat, scenario state, clock, weather and AI roster.
    pub fn step<'a>(
        &mut self,
        batch: Option<Batch<'_, '_>>,
        scripts: Scripts<'a>,
        scenario: OfflineInputs<'a>,
        message_fields: &'a [crate::netmsg::bodies::replay::Supplement<'a>],
        dialog: Option<crate::scenario::round::DialogCompletion>,
    ) -> Step {
        let speed = self.round.speed;
        let turn = Turn {
            local: self.round.victory.local,
            scenario_game: self.round.victory.scenario,
            dialog,
            message_fields,
            scripts: Some(scripts),
            scenario,
            round: Some(&mut self.round),
        };
        self.server.step_at_speed(&self.store, batch, turn, Some(speed))
    }

    /// The saved transport counters are independent of the server's input
    /// message count, which starts at zero on a native load.
    pub fn transport_counters(&self) -> [u32; 8] {
        self.counters
    }
}

impl Drop for NativeSession {
    fn drop(&mut self) {
        // Lua finalizers may inspect the session. Release the roster edit
        // before closing any VM, including after a failed saved startup.
        for vm in self.store.update(crate::ai::next_game::detach_native_strategies) {
            vm.close();
        }
    }
}

impl NativeSetup {
    /// Consume a candidate returned by NativeChunks::prepare. Pending
    /// effects replay once, before accepting the first command batch.
    /// Default inputs use the installed terrain, rules and population.
    pub fn into_session(mut self, inputs: OfflineInputs<'_>) -> Result<NativeSession, &'static str> {
        if self.phase != Phase::Verified {
            return Err("native session requires verified repairs");
        }
        let round = self.round.take().ok_or("missing native scenario")?;
        let weather = self.weather.take().ok_or("missing native weather")?;
        let mut session = NativeSession {
            store: Arc::new(WorldStore::new(std::mem::take(&mut self.world))),
            round,
            server: Server { weather: Some(weather), ..Server::default() },
            counters: self.counters,
        };
        session.round.start_saved(session.store.as_ref(), inputs).map_err(|_| "native scenario startup failed")?;
        session.server.time_of_day = session.round.time_of_day;
        Ok(session)
    }
}
