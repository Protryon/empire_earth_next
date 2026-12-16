//! The computer players' schedule (was EEArtificialIntelligence.cpp, the AI Thread cluster's round 8): the game's
//! computer players collected after a game is set up, and the physics tick's AI step: the game log's tick, the sim
//! hash (EE_AI_TRACE), the next engine's micro step, then one computer player's Update per interval (1000 ms over
//! the players), timed for the EE-AIPROF lines while the trace is on. A child module of `next_game`.

use super::*;
use crate::cp::player_game::ScheduledPlayer;
use crate::cp::player_ops::{finish_turn, TurnAction};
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

/// Collect computer players in slot order after the game is set up.
pub fn collect_computer_players(world: &mut crate::World) {
    let players = crate::ai::next_sync::computer_players(WorldView::from_world(world));
    let schedule = &mut world.ai_schedule;
    if !players.is_empty() {
        schedule.interval = 1000 / players.len() as u32;
    }
    schedule.players = players;
    schedule.cursor = SavedSchedule::default();
}

enum Work {
    Restore(MicroDeadline),
    Run(CpHandle, LuaHost),
    Release(LuaHost),
    Error(MicroError),
    Strategy(CpHandle, ScheduledPlayer),
    Player(TurnAction),
    Finish,
}

/// Advance as many seats as possible without entering the host. Lua callbacks
/// can replace the VM, its units or another seat, so never scan ahead of one.
#[derive(Default)]
struct Micro {
    scan: crate::ai::units_bind::MicroScan,
    pending: Option<MicroDeadline>,
    returned: Option<(CpHandle, LuaHost)>,
    error: Option<MicroError>,
    response: Option<crate::ai::llm::LlmResponse>,
}

impl Micro {
    fn advance_in(&mut self, w: &mut crate::World, time: u32) -> Option<Work> {
        // Publish the sampled reply once, before the first micro script.
        if let Some(response) = self.response.take() {
            w.llm.complete(response);
        }
        let live = |w: &mut crate::World, cp: CpHandle| {
            let player = w.player_by_handle_mut(cp.0).expect("registered player");
            LiveNext::ensure_in(&mut player.computer_mut().expect("computer player").objects)
        };
        // A micro call hands its VM back in the same edit as
        // the next scan. A VM displaced by re-entry must close outside it.
        if let Some((cp, lua)) = self.returned.take() {
            if let Some(previous) = live(w, cp).apply(|s| s.lua.replace(lua)) {
                return Some(Work::Release(previous));
            }
        }
        if let Some(error) = self.error.take() {
            return Some(Work::Error(error));
        }
        if let Some(cp) = self.pending.take().and_then(|deadline| deadline.apply(w)) {
            if let Some(lua) = live(w, cp).apply(|s| s.lua.take()) {
                return Some(Work::Run(cp, lua));
            }
        }
        while let Some(deadline) = self.scan.next(w, time as i32) {
            let state = live(w, deadline.player);
            match state.apply(|s| micro_vm(s, deadline.due)) {
                MicroVm::Wait => continue,
                MicroVm::Restore => return Some(Work::Restore(deadline)),
                MicroVm::Ready => {
                    if let Some(cp) = deadline.apply(w) {
                        let lua = live(w, cp).apply(|s| s.lua.take()).expect("ready micro VM");
                        return Some(Work::Run(cp, lua));
                    }
                }
            }
        }
        let s = &w.ai_schedule;
        if time < s.cursor.next_time || s.players.is_empty() {
            return None;
        }
        let player = s.players.get(s.cursor.next_player as usize).copied().unwrap_or(0);
        if let Some(seat) = ScheduledPlayer::active_in(w, player) {
            return Some(Work::Strategy(CpHandle(player), seat));
        }
        // No file, profiling or strategy callback for a skipped player.
        w.ai_schedule.cursor = finish_turn(None, false, s.cursor, s.players.len(), s.interval, time);
        None
    }
}

/// One game-log tick. Unit checksums must precede the physics counter sample.
pub struct Tick {
    time: u32,
    session: Arc<Session>,
}

impl Tick {
    /// A restored player may have a micro step before the first scheduled strategy update.
    /// Leave the game catalog unloaded when there is no computer player at all.
    pub fn begin(owner: &dyn crate::world::game_hooks::GameWorld, time: u32, log: bool, inputs: &i32) -> Option<Self> {
        let (tick, line) = owner.inspect(|world| trace::tick_in(world, time, log, inputs))?;
        if let Some(line) = line {
            debug_out(&cstr(line.as_bytes()));
        }
        Some(tick)
    }

    /// A scheduled player can be temporarily absent from the live slots.
    /// Conversely a restored micro script may need work before collection.
    pub(super) fn start_in(w: &crate::World, time: u32, log: bool) -> Option<(Self, bool)> {
        let session = &w.ai_session;
        if log {
            crate::ai::personality::set_trace_on(session);
        }
        let scheduled = !w.ai_schedule.players.is_empty();
        if !scheduled && !w.players().any(|(_, player)| player.computer().is_some()) {
            return None;
        }
        let trace_hash = scheduled && crate::ai::personality::trace_hash_on(session);
        Some((Self { time, session: session.clone() }, trace_hash))
    }

    pub fn start(self, scripts: ScriptInputs<'_>, response: Option<crate::ai::llm::LlmResponse>) -> Run<'_> {
        Run {
            tick: self,
            scripts,
            player: CpHandle::default(),
            profiling: false,
            phase: Phase::Micro(Micro { response, ..Default::default() }),
        }
    }
}

/// Only the game can read the clock or apply a civilization file.
pub enum Request {
    StartProfile,
    Civilization { player: u64, path: &'static [u8] },
    EndProfile,
}

enum Phase<'a> {
    Micro(Micro),
    Prepare(Option<ScheduledPlayer>),
    Active(Box<crate::cp::player_game::Update<'a>>),
    Report,
    Commit,
    Done,
}

/// One simulation turn. The game can pause it for external inputs without
/// keeping either a World borrow or a clock callback in the simulation.
#[must_use]
pub struct Run<'a> {
    tick: Tick,
    scripts: ScriptInputs<'a>,
    player: CpHandle,
    profiling: bool,
    phase: Phase<'a>,
}

impl Run<'_> {
    fn advance_in(&mut self, world: &mut crate::World, bonus: Option<bool>) -> Option<Work> {
        let time = self.tick.time;
        match &mut self.phase {
            Phase::Micro(micro) => micro.advance_in(world, time),
            Phase::Active(turn) => {
                let s = &world.ai_schedule;
                let (cursor, seats, interval) = (s.cursor, s.players.len(), s.interval);
                if let Some(action) = turn.advance_in(world, time, bonus, self.scripts) {
                    return Some(Work::Player(action));
                }
                let p = world.player_by_handle_mut(self.player.0).expect("registered player");
                let fields = &mut p.computer_mut().expect("computer player").fields;
                world.ai_schedule.cursor = finish_turn(Some(fields), self.profiling, cursor, seats, interval, time);
                Some(Work::Finish)
            }
            Phase::Commit => {
                let s = &mut world.ai_schedule;
                s.cursor = finish_turn(None, false, s.cursor, s.players.len(), s.interval, time);
                None
            }
            _ => unreachable!("external input pending"),
        }
    }

    /// Advance until the next game input or the end of this tick.
    pub fn advance(&mut self) -> Option<Request> {
        let scripts = self.scripts;
        let time = self.tick.time;
        loop {
            if let Phase::Prepare(seat) = &mut self.phase {
                let turn = crate::cp::player_game::Update::prepare(seat.take().expect("pending seat"), scripts);
                let choice = turn.civilization_file();
                self.phase = Phase::Active(Box::new(turn));
                if let Some((player, path)) = choice {
                    return Some(Request::Civilization { player, path });
                }
            }
            let bonus = match &mut self.phase {
                Phase::Active(turn) => turn.start_bonus(),
                Phase::Report => return Some(Request::EndProfile),
                Phase::Done => return None,
                _ => None,
            };
            let work = scripts.owner.update(|world| self.advance_in(world, bonus));
            let session = &self.tick.session;
            match work {
                None => {
                    self.phase = Phase::Done;
                    return None;
                }
                Some(Work::Restore(deadline)) => {
                    let Phase::Micro(micro) = &mut self.phase else { unreachable!() };
                    micro.pending = ee_ai_next_prepare(session, deadline.player, scripts).then_some(deadline);
                }
                Some(Work::Run(player, lua)) => {
                    let Phase::Micro(micro) = &mut self.phase else { unreachable!() };
                    let (lua, outcome) = micro_script(time, player, lua);
                    micro.returned = Some((player, lua));
                    match outcome {
                        Ok(pending) => micro.pending = pending,
                        Err(error) => micro.error = Some(error),
                    }
                }
                Some(Work::Error(error)) => error.report(session),
                Some(Work::Release(lua)) => drop(lua),
                Some(Work::Strategy(player, seat)) => {
                    self.player = player;
                    self.profiling = trace_on(session);
                    self.phase = Phase::Prepare(Some(seat));
                    if self.profiling {
                        return Some(Request::StartProfile);
                    }
                }
                Some(Work::Player(action)) => {
                    let Phase::Active(turn) = &mut self.phase else { unreachable!() };
                    turn.dispatch(action, time, scripts);
                }
                Some(Work::Finish) => {
                    let Phase::Active(turn) = std::mem::replace(&mut self.phase, Phase::Done) else { unreachable!() };
                    turn.finish();
                    if !self.profiling {
                        return None;
                    }
                    self.phase = Phase::Report;
                    return Some(Request::EndProfile);
                }
            }
        }
    }

    /// Resolve the current player ID after the game samples its clock.
    pub fn report_profile(&mut self, micros: i64) {
        assert!(matches!(self.phase, Phase::Report));
        let id = self.player.read_for(self.scripts.owner, |_, (player, _)| player.rts.mPlayerID as u32).unwrap_or(0);
        trace::ee_ai_trace_profile(&self.tick.session, id, self.tick.time, micros);
        self.phase = Phase::Commit;
    }
}

/// Save only the cursor. The roster itself is rebuilt at setup.
pub(crate) fn snapshot(world: &crate::World) -> SavedSchedule {
    world.ai_schedule.cursor
}

/// Run at the original first-tick position. Validate and restore in one
/// World edit, leaving any diagnostic output until after that edit ends.
pub fn queue_restore(saved: SavedSchedule, fixups: &crate::world::game_hooks::LoadQueue) {
    fixups.queue(crate::world::game_hooks::WorldFixup::Schedule(saved));
}

impl Schedule {
    pub(crate) fn restore(&mut self, saved: SavedSchedule) -> Result<(), &'static str> {
        self.cursor.restore(saved, self.players.len())
    }
}
