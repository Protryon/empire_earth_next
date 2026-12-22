//! The computer players' schedule (was EEArtificialIntelligence.cpp, the AI Thread cluster's round 8): the game's
//! computer players collected after a game is set up, and the physics tick's AI step: the game log's tick, the sim
//! hash (EE_AI_TRACE), the next engine's micro step, then one computer player's Update per interval (1000 ms over
//! the players), timed for the EE-AIPROF lines while the trace is on. A child module of `next_game`.

use super::*;
use crate::ai::llm::{Delivery, ReplyReplay, ReplySlot};
use crate::ai::manifest::Entry;
use crate::cp::player_game::{ScheduledPlayer, TurnPause};
use crate::cp::player_ops::{finish_turn, TurnAction};
use crate::ids::PlayerHandle;
use crate::units::world_save::SavedSchedule;
use crate::world::{game_hooks::WorldStore, view::WorldPublication};

/// Computer seats in turn order, their interval and the next scheduled turn.
#[derive(Debug)]
pub(crate) struct Schedule {
    players: Vec<CpHandle>,
    // A saved inactive seat may still be waiting for its first active turn.
    // Remove a seat after its own turn commits, including across skipped seats.
    pending_start: Vec<CpHandle>,
    pub(in crate::ai) installed: bool,
    interval: u32,
    cursor: SavedSchedule,
    // Restored VMs resolve permissions once on open. A later seat must
    // see the same manifest, even if the caller replaced its input slice.
    pub(in crate::ai) replay_catalog: Option<Box<[Entry]>>,
    // Supplied afresh with each admitted round. A script-only turn falls
    // back to the installed match options, never the preceding round.
    pub(in crate::ai) round_victory: Option<(bool, u32)>,
}

impl Schedule {
    pub(crate) const fn new() -> Self {
        Self {
            replay_catalog: None,
            round_victory: None,
            players: Vec::new(),
            pending_start: Vec::new(),
            installed: false,
            interval: 1000,
            cursor: SavedSchedule { next_time: 0, next_player: 0 },
        }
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
    schedule.installed = false;
    schedule.pending_start.clear();
    schedule.cursor = SavedSchedule::default();
}

/// Schedule fresh computer seats after installing the match options, roster,
/// technology trees, lists and placement. Each active seat runs its own
/// civilization selection and initial grants on its first scheduled turn.
pub fn start_installed_players(world: &mut crate::World) -> Result<(), &'static str> {
    install(world, None)
}

/// Rebuild a saved match in slot order without a game header.
pub fn restore_installed_players(world: &mut crate::World, saved: SavedSchedule) -> Result<(), &'static str> {
    install(world, Some(saved))
}

fn install(world: &mut crate::World, saved: Option<SavedSchedule>) -> Result<(), &'static str> {
    if WorldView::from_world(world).is_some() {
        return Err("AI replay already has a published roster");
    }
    let mut players = Vec::new();
    let mut pending_start = Vec::new();
    for (slot, p) in world.players() {
        let Some(cp) = p.computer() else { continue };
        if slot.index() == 0 {
            continue;
        }
        // A scenario can leave a computer dormant until a later trigger.
        // Keep its slot in the rotation without granting startup resources.
        let starting = saved.is_none() || (!cp.fields.mActive && !cp.fields.mIsStarted);
        check_installed(world, slot, p, starting)?;
        let handle = CpHandle(p.handle());
        if starting {
            pending_start.push(handle);
        }
        players.push(handle);
    }
    let mut cursor = SavedSchedule::default();
    cursor.restore(saved.unwrap_or_default(), players.len())?;
    if saved.is_none() {
        // Do not construct name records until the full roster validates.
        for &handle in &players {
            let player = world.player_by_handle_mut(handle.0).expect("validated computer seat");
            player.names.mCivilizationFile.ensure_allocated();
        }
    }
    let schedule = &mut world.ai_schedule;
    schedule.interval = 1000 / players.len() as u32;
    schedule.pending_start = pending_start;
    schedule.players = players;
    schedule.installed = true;
    schedule.cursor = cursor;
    Ok(())
}

fn check_installed(
    world: &crate::World,
    slot: crate::ids::PlayerId,
    player: &crate::world::Player,
    starting: bool,
) -> Result<(), &'static str> {
    let cp = player.computer().expect("computer seat");
    if player.raw_id() as usize != slot.index() || slot.index() == 0 {
        return Err("AI replay computer slot mismatch");
    }
    if starting && (world.standalone_options.is_none() || world.population_rules.is_none()) {
        return Err("AI startup requires installed match options and population rules");
    }
    if cp.fields.mIsStarted == starting
        || cp.fields.mLists.is_none()
        || cp.objects.placement.is_none()
        || player.objects.mTechnologies.and_then(|id| world.tech().tree(id)).is_none()
    {
        return Err("AI replay requires restored computer managers");
    }
    Ok(())
}

enum Work {
    Restore(MicroDeadline, ScriptStart),
    Start(ScriptStart),
    Run(CpHandle, LuaHost),
    Release(LuaHost),
    Error(MicroError),
    Strategy(CpHandle, ScheduledPlayer),
    Player(TurnAction),
    Activity(Box<trace::Activity>),
    Finish,
}

/// Advance as many seats as possible without entering the host. Lua callbacks
/// can replace the VM, its units or another seat, so never scan ahead of one.
#[derive(Default)]
struct Micro {
    scan: crate::ai::units_bind::MicroScan,
    installed: bool,
    pending: Option<MicroDeadline>,
    returned: Option<(CpHandle, LuaHost)>,
    error: Option<MicroError>,
}

impl Micro {
    fn advance_in(&mut self, w: &mut crate::World, time: u32, catalog: &[Entry]) -> Option<Work> {
        fn live(w: &mut crate::World, cp: CpHandle) -> &LiveNext {
            LiveNext::for_player(w, cp).1
        }
        // A micro call hands its VM back in the same edit as
        // the next scan. A VM displaced by re-entry must close outside it.
        if let Some((cp, mut lua)) = self.returned.take() {
            if w.ai_session.inputs().reload && live(w, cp).apply(|s| s.park(&mut lua)) {
                return Some(Work::Release(lua));
            }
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
        while let Some(deadline) = self.scan.next(w, time as i32, self.installed) {
            let (id, state, world) = LiveNext::for_player(w, deadline.player);
            match state.apply(|s| micro_vm(s, deadline.due)) {
                MicroVm::Wait => continue,
                MicroVm::Schedule => {
                    let _ = deadline.apply(w);
                }
                MicroVm::Restore => {
                    // Restore is only selected for a due, nonfailed seat with no VM.
                    let start =
                        state.apply(|s| ScriptStart::plan(world, s, id, catalog)).expect("pending script restore");
                    return Some(Work::Restore(deadline, start));
                }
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
        if let Some(&player) = s.players.get(s.cursor.next_player as usize) {
            if let Some(seat) = ScheduledPlayer::active_in(w, player.0) {
                return Some(Work::Strategy(player, seat));
            }
        }
        // No file, profiling or strategy callback for a skipped player.
        w.ai_schedule.cursor = finish_turn(None, false, s.cursor, s.players.len(), s.interval, time);
        None
    }
}

/// One game-log tick. Unit checksums must precede the physics counter sample.
pub(crate) struct Tick {
    time: u32,
    session: Arc<Session>,
    trace: Option<String>,
    pub input_tick: ReplySlot,
    pub publication: WorldPublication,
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
        Some(Self {
            time,
            session: session.clone(),
            trace,
            input_tick: ReplySlot::read(w),
            publication: WorldPublication::from_world(w),
        })
    }

    /// Validate all retained identities before consuming the recorded reply.
    /// No script runs and no capture is emitted on a rejected turn.
    fn admit_replay(
        &self,
        world: &mut crate::World,
        store: &Arc<WorldStore>,
        catalog: &[Entry],
        replies: &mut ReplyReplay,
        victory: Option<crate::units::game_over::OfflineVictory>,
    ) -> Result<Option<Delivery>, &'static str> {
        if !Arc::ptr_eq(&self.session, world.ai_session()) {
            return Err("AI replay session replaced");
        }
        if self.input_tick != ReplySlot::read(world) {
            return Err("stale AI replay turn");
        }
        if !self.publication.matches_world(world) {
            return Err("AI replay publication replaced");
        }
        let schedule = &world.ai_schedule;
        if schedule
            .replay_catalog
            .as_deref()
            .is_some_and(|saved| !crate::ai::manifest::same_replay_catalog(saved, catalog))
        {
            return Err("AI replay catalog changed");
        }
        if schedule.players.iter().any(|&handle| !world.players().any(|(_, p)| CpHandle::for_player(p) == Some(handle)))
        {
            return Err("AI replay roster changed");
        }
        let view = WorldView::from_world(world);
        if !schedule.players.is_empty() && schedule.installed == view.is_some() {
            return Err("AI replay roster source changed");
        }
        for (slot, player) in world.players() {
            let Some(cp) = player.computer() else { continue };
            let me = CpHandle(player.handle());
            let scheduled = schedule.players.contains(&me);
            let micro = cp.fields.mActive && cp.objects.mUnitsState.is_some() && cp.objects.has_strategy();
            // Check the restored managers again before issuing any command
            // or consuming a reply. A micro-only seat needs no managers.
            if micro && view.is_none() && (slot.index() == 0 || player.rts.mPlayerID as usize != slot.index()) {
                return Err("AI replay computer slot mismatch");
            }
            if scheduled && schedule.installed {
                let starting = schedule.pending_start.contains(&me);
                check_installed(world, slot, player, starting)?;
            } else if scheduled || (micro && view.is_some()) {
                let published =
                    view.filter(|v| slot.index() < v.num_players() as usize).and_then(|v| v.player(slot.index()));
                if published.is_none_or(|p| p.handle() != player.handle().raw_u64()) {
                    return Err("AI replay player is not published");
                }
            }
            let Some(state) = LiveNext::existing(&cp.objects) else { continue };
            if state.apply(|s| s.lua.as_ref().is_some_and(|vm| !vm.replay_matches(store, world, me))) {
                return Err("AI replay interpreter replaced");
            }
        }
        let reply = replies.take(self.input_tick)?;
        world.ai_schedule.replay_catalog.get_or_insert_with(|| catalog.into());
        world.ai_schedule.round_victory = victory.map(|v| (v.enabled, v.wonders));
        Ok(reply)
    }

    /// Emit this line after releasing the read and before loading the AI catalog.
    pub fn trace_line(&self) -> Option<&[u8]> {
        self.trace.as_deref().map(str::as_bytes)
    }

    pub fn start<'a>(self, scripts: ScriptInputs<'a>) -> Run<'a> {
        let installed = matches!(scripts.source, VmSource::Standalone(_)) && scripts.world.view().is_none();
        Run {
            tick: self,
            scripts,
            pending: None,
            player: None,
            profiling: false,
            phase: Phase::Micro(Micro { installed, ..Default::default() }),
        }
    }
}

/// The initial response source is borrowed for admission only. Lua work
/// never retains access to the remaining replay tape.
pub(crate) enum TurnInput<'a> {
    Live(Option<Delivery>),
    Replay {
        store: &'a Arc<WorldStore>,
        catalog: &'a [Entry],
        replies: &'a mut ReplyReplay,
        victory: Option<crate::units::game_over::OfflineVictory>,
    },
}

/// Only clock sampling and civilization file I/O leave the tick driver.
pub enum Request {
    StartProfile,
    Civilization { player: PlayerHandle, path: crate::cp::events::CivilizationFile },
    EndProfile,
}

enum Phase<'a> {
    Micro(Micro),
    Prepare(Option<ScheduledPlayer>),
    Active { turn: Box<crate::cp::player_game::Update<'a>>, start_script: bool, activity_scope: Option<&'static str> },
    Report,
    Commit,
    Done,
}

/// Outcomes of a single borrowed edit. A profile target contains only
/// simulation data. The driver combines it with the external measurement.
pub(crate) enum Advance {
    Work,
    Done,
    Profile { player: u32, time: u32 },
}

/// One simulation turn. The game can pause it for external inputs without
/// keeping either a World borrow or a clock callback in the simulation.
#[must_use]
pub(crate) struct Run<'a> {
    tick: Tick,
    scripts: ScriptInputs<'a>,
    pending: Option<Work>,
    /// The seat whose turn it is, once one was selected.
    player: Option<CpHandle>,
    profiling: bool,
    phase: Phase<'a>,
}

impl<'a> Run<'a> {
    /// Validate the roster and consume the delivery in the same edit as
    /// the first scan. The binary AIRE record precedes any seat decisions.
    pub fn admit_in(&self, world: &mut crate::World, input: TurnInput<'_>) -> Result<(), &'static str> {
        let reply = match input {
            TurnInput::Live(reply) => reply,
            TurnInput::Replay { store, catalog, replies, victory } => {
                self.tick.admit_replay(world, store, catalog, replies, victory)?
            }
        };
        if let Some(response) = reply.and_then(|r| self.tick.input_tick.consume(r, &self.tick.session.recording)) {
            world.llm.complete(response);
        }
        Ok(())
    }

    /// Displaced VMs stay alive until the driver releases its borrow.
    pub fn advance_in(&mut self, world: &mut crate::World) -> Advance {
        assert!(self.pending.is_none(), "undispatched AI work");
        if matches!(self.phase, Phase::Report) {
            let player = self
                .player
                .and_then(|seat| seat.read_in(world, |_, (player, _)| player.rts.mPlayerID as u32))
                .unwrap_or(0);
            self.phase = Phase::Commit;
            return Advance::Profile { player, time: self.tick.time };
        }
        self.pending = self.step_in(world);
        // An earlier dispatch may have reentered the simulation. Sample
        // the installed game clock anew before each Lua dispatch, including
        // module load. The scheduler deadline can differ from the game time.
        if matches!(
            self.pending,
            Some(Work::Start(_) | Work::Restore(..) | Work::Run(..) | Work::Player(TurnAction::Engine { .. }))
        ) && matches!(self.scripts.source, VmSource::Standalone(_))
            && self.scripts.world.view().is_none()
        {
            self.scripts.installed_time = Some(world.saved_physics().mGameTime);
        }
        if self.pending.is_some() {
            Advance::Work
        } else {
            self.phase = Phase::Done;
            Advance::Done
        }
    }

    fn step_in(&mut self, world: &mut crate::World) -> Option<Work> {
        let time = self.tick.time;
        match &mut self.phase {
            Phase::Micro(micro) => micro.advance_in(world, time, self.scripts.catalog),
            Phase::Active { turn, start_script, activity_scope } => {
                let seat = self.player.expect("an active turn's seat");
                // Sample after the profiling pause, before reveal and grants.
                // Ready scripts need no extra dispatch or player lookup.
                if std::mem::take(start_script) {
                    let (id, state, world) = LiveNext::for_player(world, seat);
                    if let Some(start) = state.apply(|s| ScriptStart::plan(world, s, id, self.scripts.catalog)) {
                        return Some(Work::Start(start));
                    }
                }
                // Lua can replace the roster. Resolve the seat again before
                // reading its kill queue, and only yield if a report is due.
                if let Some(saved) = *activity_scope {
                    let activity = seat
                        .read_in(world, |world, (player, _)| trace::Activity::sample(world, player, time))
                        .flatten();
                    if let Some(activity) = activity {
                        return Some(Work::Activity(Box::new(activity)));
                    }
                    *activity_scope = None;
                    scope(world, saved);
                    turn.finish_engine(world);
                }
                let s = &world.ai_schedule;
                let (cursor, seats, interval) = (s.cursor, s.players.len(), s.interval);
                if let Some(action) = turn.advance_in(world, time, self.scripts) {
                    return Some(Work::Player(action));
                }
                let p = world.player_by_handle_mut(seat.0).expect("registered player");
                let fields = &mut p.computer_mut().expect("computer player").fields;
                world.ai_schedule.cursor = finish_turn(Some(fields), self.profiling, cursor, seats, interval, time);
                world.ai_schedule.pending_start.retain(|&handle| handle != seat);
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

    /// Deliver the last edit's work before requesting another World borrow.
    /// Lua, profiling and civilization selection can all re-enter the game.
    pub fn dispatch(&mut self, store: &crate::world::game_hooks::WorldStore) -> std::ops::ControlFlow<Option<Request>> {
        use std::ops::ControlFlow::{Break, Continue};
        let time = self.tick.time;
        let session = &self.tick.session;
        let scripts = self.scripts;
        let seat = || self.player.expect("an active turn's seat");
        if let Some(work) = self.pending.take() {
            match work {
                Work::Start(start) => {
                    start.issue(session, seat(), scripts, store);
                }
                Work::Restore(deadline, start) => {
                    let Phase::Micro(micro) = &mut self.phase else { unreachable!() };
                    micro.pending = start.issue(session, deadline.player, scripts, store).then_some(deadline);
                }
                Work::Run(player, mut lua) => {
                    lua.set_installed_time(scripts.installed_time);
                    let Phase::Micro(micro) = &mut self.phase else { unreachable!() };
                    let (lua, outcome) = micro_script(time, player, lua);
                    micro.returned = Some((player, lua));
                    match outcome {
                        Ok(pending) => micro.pending = pending,
                        Err(error) => micro.error = Some(error),
                    }
                }
                Work::Error(error) => error.report(session, store),
                Work::Release(lua) => drop(lua),
                Work::Strategy(player, seat) => {
                    self.player = Some(player);
                    self.profiling = trace_on(session);
                    self.phase = Phase::Prepare(Some(seat));
                    if self.profiling {
                        return Break(Some(Request::StartProfile));
                    }
                }
                Work::Player(action) => {
                    let Phase::Active { turn, activity_scope, .. } = &mut self.phase else { unreachable!() };
                    match turn.dispatch(action, scripts, store) {
                        Some(TurnPause::Civilization(path)) => {
                            return Break(Some(Request::Civilization { player: seat().0, path }))
                        }
                        Some(TurnPause::Activity { saved }) => *activity_scope = Some(saved),
                        None => {}
                    }
                }
                Work::Activity(report) => {
                    let Phase::Active { turn, activity_scope, .. } = &mut self.phase else { unreachable!() };
                    let previous = store.inspect(|world| scope(world, "cp"));
                    let player = seat();
                    report.write_losses(store, player);
                    let population = store.inspect(|world| {
                        let economy =
                            crate::units::player_econ::game::EconomyView { world, player: player.0.raw_u64() };
                        i64::from(economy.total_population(true, true))
                    });
                    report.write(store, player, population);
                    let outer = activity_scope.take().expect("pending activity");
                    store.inspect(|world| {
                        scope(world, previous);
                        scope(world, outer);
                        turn.finish_engine(world);
                    });
                }
                Work::Finish => {
                    let Phase::Active { turn, .. } = std::mem::replace(&mut self.phase, Phase::Done) else {
                        unreachable!()
                    };
                    store.inspect(|world| turn.finish(world));
                    if !self.profiling {
                        return Break(None);
                    }
                    self.phase = Phase::Report;
                    return Break(Some(Request::EndProfile));
                }
            }
        }
        if let Phase::Prepare(seat) = &mut self.phase {
            let seat = seat.take().expect("pending seat");
            let start_script = seat.starts_script();
            let turn = crate::cp::player_game::Update::prepare(seat, scripts, store);
            self.phase = Phase::Active { turn: Box::new(turn), start_script, activity_scope: None };
        }
        match &mut self.phase {
            Phase::Report => return Break(Some(Request::EndProfile)),
            Phase::Done => return Break(None),
            _ => {}
        }
        Continue(())
    }
}

/// A standalone strategy checkpoint must reproduce the same ordered turns.
/// Never promote a micro-only seat to the strategy schedule during restore.
pub(crate) fn installed_snapshot(world: &crate::World) -> Result<SavedSchedule, &'static str> {
    let schedule = &world.ai_schedule;
    if !schedule.installed || schedule.players.is_empty() || WorldView::from_world(world).is_some() {
        return Err("expected installed AI schedule");
    }
    let mut handles = schedule.players.iter();
    for (id, player) in world.players() {
        let Some(cp) = player.computer() else { continue };
        let handle = CpHandle(player.handle());
        let starting = !cp.fields.mActive && schedule.pending_start.contains(&handle);
        check_installed(world, id, player, starting)?;
        if handles.next().copied() != Some(handle) {
            return Err("AI schedule roster changed");
        }
    }
    if handles.next().is_some() || schedule.cursor.next_player as usize >= schedule.players.len() {
        return Err("invalid AI schedule");
    }
    Ok(schedule.cursor)
}

/// Save only the cursor. The roster itself is rebuilt at setup.
pub fn snapshot(world: &crate::World) -> SavedSchedule {
    world.ai_schedule.cursor
}

/// Run at the original first-tick position. Validate and restore in one
/// World edit, leaving any diagnostic output until after that edit ends.
pub fn queue_restore(saved: SavedSchedule, fixups: &mut crate::world::game_hooks::LoadQueue) {
    fixups.queue(crate::world::game_hooks::WorldFixup::Schedule(saved));
}

impl Schedule {
    pub(crate) fn restore(&mut self, saved: SavedSchedule) -> Result<(), &'static str> {
        self.cursor.restore(saved, self.players.len())
    }
}
