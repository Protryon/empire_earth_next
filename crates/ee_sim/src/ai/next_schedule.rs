//! The computer players' schedule (was EEArtificialIntelligence.cpp, the AI Thread cluster's round 8): the game's
//! computer players collected after a game is set up, and the physics tick's AI step: the game log's tick, the sim
//! hash (EE_AI_TRACE), the next engine's micro step, then one computer player's Update per interval (1000 ms over
//! the players), timed for the EE-AIPROF lines while the trace is on. A child module of `next_game`.

use super::*;

/// `EEArtificialIntelligence`'s members: the players (`EEComputerPlayer*`), the interval, the next time and player.
#[derive(Debug)]
pub(crate) struct Schedule {
    players: Vec<u64>,
    interval: u32,
    next_time: u32,
    next_player: u32,
}

impl Schedule {
    pub(crate) const fn new() -> Self {
        Self { players: Vec::new(), interval: 1000, next_time: 0, next_player: 0 }
    }
}

/// `CollectComputerPlayers` (after a game is set up): the players' computer players in slot order.
pub fn ee_ai_collect_computer_players() {
    crate::ai::ai_world_mut(|world| {
        // Read the same external slot order as the old scheduler while
        // constructing the schedule in its owning World.
        let players: Vec<u64> = WorldView::from_world(world).map_or(Vec::new(), |w| {
            (0..w.num_players())
                .filter_map(|i| w.player(i as usize))
                .map(|p| computer(&p))
                .filter(|&c| c != 0)
                .collect()
        });
        let s = &mut world.ai_schedule;
        if !players.is_empty() {
            s.interval = 1000 / players.len() as u32;
        }
        s.players = players;
        s.next_player = 0;
        s.next_time = 0;
    });
}

fn computer(p: &PlayerView<'_>) -> u64 {
    p.computer_player_handle()
}

/// One game-log tick. Unit checksums must precede the physics counter sample.
pub struct Tick {
    time: u32,
    session: Arc<Session>,
}

impl Tick {
    /// A restored player may have a micro step before the first scheduled strategy update.
    /// Leave the game catalog unloaded when there is no computer player at all.
    pub fn begin(time: u32, log: bool) -> Option<(Self, Option<trace::TraceSample>)> {
        let (count, session, has_players) = crate::ai::ai_world(|w| {
            let count = w.ai_schedule.players.len();
            let has_players = count > 0 || w.players().any(|(_, player)| player.computer().is_some());
            (count, w.ai_session.clone(), has_players)
        });
        if log {
            crate::ai::personality::set_trace_on(&session);
        }
        if !has_players {
            return None;
        }
        let hash = if crate::ai::personality::trace_hash_on(&session) && count > 0 {
            trace::unit_hash(&session, time)
        } else {
            None
        };
        Some((Self { time, session }, hash))
    }

    /// Advance micro scripts, then prepare this interval's player, if due.
    pub fn prepare(self, scripts: ScriptInputs<'_>) -> Option<Turn<'_>> {
        let Self { time, session } = self;
        ee_ai_next_micro_tick(&session, time, scripts);
        let (player, ready) = crate::ai::ai_world(|w| {
            let s = &w.ai_schedule;
            let ready = time >= s.next_time && !s.players.is_empty();
            (s.players.get(s.next_player as usize).copied().unwrap_or(0), ready)
        });
        if !ready {
            return None;
        }
        let active = player != 0 && crate::cp::player_game::ctx_of(player).read_fields(|fields| fields.mActive);
        let profile = (active && trace_on(&session)).then(std::time::Instant::now);
        let update = active.then(|| crate::cp::player_game::Update::prepare(player, scripts));
        Some(Turn { time, session, player: CpHandle(player), profile, update, scripts })
    }
}

/// A scheduled turn, including inactive players whose slot still advances.
#[must_use = "finish the scheduled turn after loading any selected civilization"]
pub struct Turn<'a> {
    time: u32,
    session: Arc<Session>,
    player: CpHandle,
    profile: Option<std::time::Instant>,
    update: Option<crate::cp::player_game::Update>,
    scripts: ScriptInputs<'a>,
}

impl Turn<'_> {
    pub fn civilization_file(&self) -> Option<(u64, &'static [u8])> {
        self.update.as_ref()?.civilization_file()
    }

    pub fn finish(self) {
        let Self { time, session, player, profile, update, scripts } = self;
        if let Some(update) = update {
            update.finish(time, scripts);
            if let Some(start) = profile {
                // Real-time profiling includes file I/O and never feeds back into the simulation.
                let microseconds = start.elapsed().as_micros() as i64;
                trace::ee_ai_trace_profile(&session, player_id(player), time, microseconds);
            }
        }
        crate::ai::ai_world_mut(|w| {
            let s = &mut w.ai_schedule;
            s.next_player += 1;
            if s.next_player as usize == s.players.len() {
                s.next_player = 0;
            }
            s.next_time = s.interval.wrapping_add(time);
        });
    }
}

/// The save's part (EEPWorldHelper: `EE_UNITS_WORLD_AI_SCHEDULE`): the next player and time -> the player count.
pub fn ee_ai_schedule_get(next_player: &mut i64, next_time: &mut i64) -> i64 {
    crate::ai::ai_world(|w| {
        let s = &w.ai_schedule;
        *next_player = s.next_player as i64;
        *next_time = s.next_time as i64;
        s.players.len() as i64
    })
}

/// A load's schedule (`EE_UNITS_WORLD_AI_SET_SCHEDULE`) -> 0.
pub fn ee_ai_schedule_set(next_player: i64, next_time: i64) -> i64 {
    crate::ai::ai_world_mut(|w| {
        let s = &mut w.ai_schedule;
        s.next_player = next_player as u32;
        s.next_time = next_time as u32;
    });
    0
}
