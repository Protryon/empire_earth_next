//! The computer players' schedule (was EEArtificialIntelligence.cpp, the AI Thread cluster's round 8): the game's
//! computer players collected after a game is set up, and the physics tick's AI step: the game log's tick, the sim
//! hash (EE_AI_TRACE), the next engine's micro step, then one computer player's Update per interval (1000 ms over
//! the players), timed for the EE-AIPROF lines while the trace is on. A child module of `next_game`.

use super::*;
use crate::units::world_save::SavedSchedule;

/// `EEArtificialIntelligence`'s members: the players (`EEComputerPlayer*`), the interval, the next time and player.
#[derive(Debug)]
pub(crate) struct Schedule {
    players: Vec<u64>,
    interval: u32,
    cursor: SavedSchedule,
}

impl Schedule {
    pub(crate) const fn new() -> Self {
        Self { players: Vec::new(), interval: 1000, cursor: SavedSchedule { next_time: 0, next_player: 0 } }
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
        s.cursor = SavedSchedule::default();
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
        crate::ai::ai_world(|w| {
            let scheduled = !w.ai_schedule.players.is_empty();
            let session = &w.ai_session;
            if log {
                crate::ai::personality::set_trace_on(session);
            }
            if !scheduled && !w.players().any(|(_, player)| player.computer().is_some()) {
                return None;
            }
            // Sample the unit chain and tick here. Physics reads its counters
            // after the borrow ends, before the separate AI checksum.
            let hash = if scheduled && crate::ai::personality::trace_hash_on(session) {
                trace::unit_hash(w, time)
            } else {
                None
            };
            Some((Self { time, session: session.clone() }, hash))
        })
    }

    /// Advance micro scripts, then prepare this interval's player, if due.
    pub fn prepare(self, scripts: ScriptInputs<'_>) -> Option<Turn<'_>> {
        let Self { time, session } = self;
        enum Work {
            Prepare(MicroDeadline),
            Run(CpHandle),
            Strategy(u64, bool),
        }
        let mut scan = crate::ai::units_bind::MicroScan::new();
        let mut pending: Option<MicroDeadline> = None;
        let (player, active) = loop {
            let work = crate::ai::ai_world_mut(|w| {
                if let Some(player) = pending.take().and_then(|deadline| deadline.apply(w)) {
                    return Some(Work::Run(player));
                }
                if let Some(deadline) = scan.next(w, time as i32) {
                    return Some(Work::Prepare(deadline));
                }
                let s = &w.ai_schedule;
                if time < s.cursor.next_time || s.players.is_empty() {
                    return None;
                }
                let player = s.players.get(s.cursor.next_player as usize).copied().unwrap_or(0);
                let active = player != 0
                    && w.player_by_handle(player)
                        .and_then(|p| p.computer())
                        .expect("registered computer player")
                        .fields
                        .mActive;
                Some(Work::Strategy(player, active))
            })?;

            match work {
                Work::Prepare(deadline) => {
                    let cp = deadline.player;
                    let ready = match with_next_mut(cp, |s| micro_vm(s, deadline.due)) {
                        MicroVm::Wait => false,
                        MicroVm::Restore => ee_ai_next_prepare(&session, cp, scripts),
                        MicroVm::Ready => true,
                    };
                    pending = ready.then_some(deadline);
                }
                Work::Run(cp) => pending = micro_script(&session, time, cp),
                Work::Strategy(player, active) => break (player, active),
            }
        };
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
            s.cursor.next_player += 1;
            if s.cursor.next_player as usize == s.players.len() {
                s.cursor.next_player = 0;
            }
            s.cursor.next_time = s.interval.wrapping_add(time);
        });
    }
}

/// Save only the cursor. The roster itself is rebuilt at setup.
pub fn snapshot() -> SavedSchedule {
    crate::ai::ai_world(|world| world.ai_schedule.cursor)
}

/// Run at the original first-tick position. Validate and restore in one
/// World edit, leaving any diagnostic output until after that edit ends.
pub fn queue_restore(saved: SavedSchedule) {
    crate::world::game_hooks::WorldFixup::Then(Box::new(move |world| {
        let schedule = &mut world.ai_schedule;
        let warning = schedule.cursor.restore(saved, schedule.players.len()).err()?;
        Some(Box::new(move || {
            ee_base::error::debug_out(warning.as_bytes());
            None
        }))
    }))
    .queue();
}
