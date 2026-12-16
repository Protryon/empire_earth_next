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
    Profile(u32, i64),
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
    trace: Option<String>,
}

impl Tick {
    /// A restored player may have a micro step before the first scheduled strategy update.
    /// Leave the game catalog unloaded when there is no computer player at all.
    pub fn begin_in(w: &crate::World, time: u32, log: bool, inputs: &i32) -> Option<Self> {
        let session = &w.ai_session;
        if log {
            crate::ai::personality::set_trace_on(session);
        }
        let scheduled = !w.ai_schedule.players.is_empty();
        if !scheduled && !w.players().any(|(_, player)| player.computer().is_some()) {
            return None;
        }
        let trace = if scheduled && crate::ai::personality::trace_hash_on(session) {
            trace::tick_line(w, time, inputs)
        } else {
            None
        };
        Some(Self { time, session: session.clone(), trace })
    }

    /// Emit this line after releasing the read and before loading the AI catalog.
    pub fn trace_line(&self) -> Option<&[u8]> {
        self.trace.as_deref().map(str::as_bytes)
    }

    pub fn start<'a>(self, response: Option<crate::ai::llm::LlmResponse>) -> Run<'a> {
        Run {
            tick: self,
            pending: None,
            player: CpHandle::default(),
            profiling: false,
            phase: Phase::Micro(Micro { response, ..Default::default() }),
        }
    }
}

/// The driver supplies the World only for Advance. All other requests
/// may re-enter the simulation and must run outside the borrow.
pub enum Request {
    Advance,
    StartProfile,
    Civilization { player: u64, path: &'static [u8] },
    EndProfile,
}

enum Phase<'a> {
    Micro(Micro),
    Prepare(Option<ScheduledPlayer>),
    Active { turn: Box<crate::cp::player_game::Update<'a>>, scripts: ScriptInputs<'a>, bonus: Option<bool> },
    Elapsed(i64),
    Report,
    Commit,
    Done,
}

/// One simulation turn. The game can pause it for external inputs without
/// keeping either a World borrow or a clock callback in the simulation.
#[must_use]
pub struct Run<'a> {
    tick: Tick,
    pending: Option<Work>,
    player: CpHandle,
    profiling: bool,
    phase: Phase<'a>,
}

impl<'a> Run<'a> {
    /// Apply a single uninterrupted phase. Return false at the end of the
    /// tick. Displaced VMs stay alive until the driver releases its borrow.
    pub fn advance_in(&mut self, world: &mut crate::World) -> bool {
        assert!(self.pending.is_none(), "undispatched AI work");
        self.pending = self.step_in(world);
        if self.pending.is_none() {
            self.phase = Phase::Done;
            return false;
        }
        true
    }

    fn step_in(&mut self, world: &mut crate::World) -> Option<Work> {
        let time = self.tick.time;
        match &mut self.phase {
            Phase::Micro(micro) => micro.advance_in(world, time),
            Phase::Active { turn, scripts, bonus } => {
                let s = &world.ai_schedule;
                let (cursor, seats, interval) = (s.cursor, s.players.len(), s.interval);
                if let Some(action) = turn.advance_in(world, time, bonus.take(), *scripts) {
                    return Some(Work::Player(action));
                }
                let p = world.player_by_handle_mut(self.player.0).expect("registered player");
                let fields = &mut p.computer_mut().expect("computer player").fields;
                world.ai_schedule.cursor = finish_turn(Some(fields), self.profiling, cursor, seats, interval, time);
                Some(Work::Finish)
            }
            Phase::Elapsed(micros) => {
                let id = self.player.read_in(world, |_, (player, _)| player.rts.mPlayerID as u32).unwrap_or(0);
                Some(Work::Profile(id, *micros))
            }
            Phase::Commit => {
                let s = &mut world.ai_schedule;
                s.cursor = finish_turn(None, false, s.cursor, s.players.len(), s.interval, time);
                None
            }
            _ => unreachable!("external input pending"),
        }
    }

    /// Deliver the last edit's work before requesting another World borrow.
    /// Lua, profiling and civilization selection can all re-enter the game.
    pub fn request(&mut self, scripts: ScriptInputs<'a>) -> Option<Request> {
        let time = self.tick.time;
        let session = &self.tick.session;
        if let Some(work) = self.pending.take() {
            match work {
                Work::Restore(deadline) => {
                    let Phase::Micro(micro) = &mut self.phase else { unreachable!() };
                    micro.pending = ee_ai_next_prepare(session, deadline.player, scripts).then_some(deadline);
                }
                Work::Run(player, lua) => {
                    let Phase::Micro(micro) = &mut self.phase else { unreachable!() };
                    let (lua, outcome) = micro_script(time, player, lua);
                    micro.returned = Some((player, lua));
                    match outcome {
                        Ok(pending) => micro.pending = pending,
                        Err(error) => micro.error = Some(error),
                    }
                }
                Work::Error(error) => error.report(session),
                Work::Release(lua) => drop(lua),
                Work::Strategy(player, seat) => {
                    self.player = player;
                    self.profiling = trace_on(session);
                    self.phase = Phase::Prepare(Some(seat));
                    if self.profiling {
                        return Some(Request::StartProfile);
                    }
                }
                Work::Player(action) => {
                    let Phase::Active { turn, scripts, .. } = &mut self.phase else { unreachable!() };
                    turn.dispatch(action, time, *scripts);
                }
                Work::Profile(id, micros) => {
                    trace::ee_ai_trace_profile(session, id, time, micros);
                    self.phase = Phase::Commit;
                }
                Work::Finish => {
                    let Phase::Active { turn, .. } = std::mem::replace(&mut self.phase, Phase::Done) else {
                        unreachable!()
                    };
                    turn.finish();
                    if !self.profiling {
                        return None;
                    }
                    self.phase = Phase::Report;
                    return Some(Request::EndProfile);
                }
            }
        }
        if let Phase::Prepare(seat) = &mut self.phase {
            let turn = crate::cp::player_game::Update::prepare(seat.take().expect("pending seat"), scripts);
            let choice = turn.civilization_file();
            self.phase = Phase::Active { turn: Box::new(turn), scripts, bonus: None };
            if let Some((player, path)) = choice {
                return Some(Request::Civilization { player, path });
            }
        }
        match &mut self.phase {
            Phase::Active { turn, bonus, .. } => *bonus = turn.start_bonus(),
            Phase::Report => return Some(Request::EndProfile),
            Phase::Done => return None,
            _ => {}
        }
        Some(Request::Advance)
    }

    /// Resolve the current player ID in the first edit after the clock
    /// sample. The cursor advances only once the profile line is delivered.
    pub fn report_profile(&mut self, micros: i64) {
        assert!(matches!(self.phase, Phase::Report));
        self.phase = Phase::Elapsed(micros);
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

#[test]
fn restore_keeps_the_loaded_roster_and_only_accepts_a_valid_cursor() {
    let mut world = crate::World::new();
    world.ai_schedule.players.push(7);
    let saved = SavedSchedule { next_player: 0, next_time: 4200 };
    world.ai_schedule.restore(saved).unwrap();
    assert!(world.ai_schedule.restore(SavedSchedule { next_player: 1, next_time: 99 }).is_err());
    assert_eq!(snapshot(&world), saved);
    assert_eq!(world.ai_schedule.players, [7]);
}
