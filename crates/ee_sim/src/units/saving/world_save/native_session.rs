//! Transfer a verified native candidate into its own standalone server.
//! The session is the sole driver. No caller can replace its World or run
//! a tick independently of its scenario, clock and weather state.
use super::super::native_store::session_store;
use super::{NativeSetup, Phase};
use crate::{
    app::storm::StormSchedule,
    ids::{NetSlot, PlayerId},
    scenario::round::{OfflineInputs, OfflineRound},
    units::tick_driver::offline::{Batch, MatchArchive, RestoredBatch, Scripts, Server, Step, Turn},
    world::game_hooks::WorldStore,
    World,
};
use std::rc::Rc;

pub struct NativeSession {
    pub(super) store: Rc<WorldStore>,
    pub(super) round: OfflineRound,
    pub(super) server: Server,
    counters: [u32; 8],
}

/// State observed at a batch boundary, with the same fields as EE-SIM.
#[derive(Debug, PartialEq, Eq)]
pub struct NativeSample {
    pub tick: u32,
    pub completed: u32,
    pub ms: i32,
    pub rng: u32,
    pub oos: u32,
    pub units: (u32, u32),
    pub ai: u32,
}

/// The host remains the scenario's local player in every simulation. The
/// other humans are numbered in the same order as the relay's guests.
fn network_seats(world: &mut World, host: PlayerId) -> Result<Vec<PlayerId>, &'static str> {
    if world.player(host).is_none_or(|p| !p.is_human() || p.rts.observer_mode || p.rts.slot != NetSlot::Host.raw()) {
        return Err("missing match host");
    }
    let mut seats = vec![host];
    for (id, player) in world.players() {
        if id == PlayerId::GAIA || id == host {
            continue;
        }
        if player.rts.observer_mode {
            return Err("a network worker needs active players");
        }
        if player.is_human() {
            seats.push(id);
        }
    }
    if !(2..PlayerId::MAX_SLOTS).contains(&seats.len()) {
        return Err("a network match needs two to sixteen humans");
    }
    for (i, &guest) in seats[1..].iter().enumerate() {
        world.player_mut(guest).ok_or("missing match guest")?.rts.slot = NetSlot::Client(i as u8).raw();
    }
    Ok(seats)
}

impl NativeSession {
    /// Take ownership of the world immediately after the native random-map
    /// startup. Its players, strategies, effects and scenario are already
    /// installed. No saved-game repair or replay belongs on this path.
    pub fn from_generated(mut world: World, network: bool) -> Result<(Self, Option<Vec<PlayerId>>), &'static str> {
        use crate::units::{game_over::OfflineVictory, tick_driver::WeatherManager};
        let options = world.game_options.fields;
        let player = PlayerId::from_index(world.world_record.current_player as usize).ok_or("missing local player")?;
        let seats = network.then(|| network_seats(&mut world, player)).transpose()?;
        let victory = OfflineVictory {
            manager: world.world_record.scenario_manager.ok_or("missing scenario")?,
            enabled: options.victory,
            cinematic: false,
            scenario: options.is_scenario_game,
            local: Some(player),
            wonders: options.wonders_for_victory,
        };
        let speed = world.staged_game.fields.game_speed;
        let time_of_day = world.world_record.time_of_day;
        let round = OfflineRound { victory, difficulty: options.difficulty as i32, time_of_day, speed };
        let manager = world.world_record.environment_manager.ok_or("missing weather")?;
        let schedule = StormSchedule::from(world.environments.get(manager).ok_or("missing environment")?);
        let weather = Some(WeatherManager::Installed { manager, schedule });
        world.standalone_options = Some(options);
        let player_limit =
            crate::world::WorldView::from_world(&world).ok_or("missing host")?.player_population_limit() as i32;
        world.population_rules = Some(crate::units::player_econ::PopulationRules {
            player_limit,
            deathmatch: crate::app::options_fields::is_deathmatch(&options),
            lobby_difficulty: options.difficulty,
            wonders_to_win: options.wonders_for_victory,
        });
        crate::astar::pm::detach_game_host(&mut world)?;
        world.detach_game_host();
        world.install_offline_farms();
        world.sight_updates_enabled = true;
        // The scheduler requires at least one computer. A two-human
        // random map has no computer turns to schedule.
        if world.players().any(|(id, p)| id != PlayerId::GAIA && p.computer().is_some()) {
            crate::ai::next_game::schedule::start_installed_players(&mut world)?;
        }
        world.retire_clock();
        world.configure_rate(40, speed, true);
        world.bind_offline_round(Some(victory));
        let _ = world.take_outputs();
        Ok((
            Self {
                store: session_store(&mut world)?,
                round,
                server: Server { time_of_day, weather, ..Default::default() },
                counters: [0; 8],
            },
            seats,
        ))
    }

    /// Borrow the world for presentation between batches. A view cannot outlive
    /// its callback and a host never receives the mutable session store.
    pub fn inspect<R>(&self, read: impl FnOnce(&World) -> R) -> R {
        self.store.inspect(read)
    }

    /// Run the desktop form between turns, with its own viewer and selection.
    /// Local selection must never replace the network selection carried into
    /// the next tick, a saved game or another peer's command.
    pub fn present<R>(
        &mut self,
        viewer: PlayerId,
        selected: &[u32],
        show: impl FnOnce(&mut World) -> R,
    ) -> Result<R, &'static str> {
        use crate::ids::SavedUnitId;
        use crate::world::view::PublishedWorld;
        self.store.update(|world| {
            let p = world.player(viewer).ok_or("Missing HUD player")?;
            let selection = p.objects.selected_group;
            let viewed = p.objects.selected_viewed_unit;
            let group = selection.or(p.objects.active_group).ok_or("Missing selection group")?;
            let mut units = Vec::new();
            let mut inspect = None;
            for &id in selected.iter().take(200) {
                let Some(unit) = world.units().get_by_saved(SavedUnitId::new(id)) else { continue };
                let Some(key) = unit.key() else { continue };
                if !unit.rts.is_valid || unit.rts.is_queued_for_delete {
                    continue;
                }
                if unit.rts.player == Some(viewer) {
                    units.push(key);
                } else if selected.len() == 1 {
                    inspect = Some(key);
                }
            }
            let active = world.groups_mut().get_mut(group).ok_or("Missing HUD group")?;
            std::mem::swap(&mut active.units, &mut units);
            let player = world.player_mut(viewer).unwrap();
            player.objects.selected_group = Some(group);
            player.objects.selected_viewed_unit = inspect;

            let rts = world.rts_record;
            let fields = world.world_record;
            let game = world.game_options.fields;
            let lobby = world.lobby_options.fields;
            let mut local = rts;
            local.map = world.map().and_then(|map| map.key());
            local.players = std::array::from_fn(|i| world.player_key(PlayerId::from_index(i)?));
            local.num_players = world.players().count() as u32;
            // Portable matches restore their authoritative limit in the
            // standalone rules. The desktop form reads the temporary RTS
            // header and applies the player's bonuses itself.
            if let Some(rules) = world.population_rules {
                local.player_population_limit = rules.player_limit;
            }
            let mut header = fields;
            header.current_player = viewer.raw() as i32;
            let options = world.standalone_options.unwrap_or(game);
            debug_assert!(world.published().is_none());
            world.publish(PublishedWorld::standalone(local, header, options, options));
            let result = show(world);
            world.detach_game_host();
            world.rts_record = rts;
            world.world_record = fields;
            world.game_options.fields = game;
            world.lobby_options.fields = lobby;
            let player = world.player_mut(viewer).unwrap();
            player.objects.selected_group = selection;
            player.objects.selected_viewed_unit = viewed;
            world.groups_mut().get_mut(group).unwrap().units = units;
            Ok(result)
        })
    }

    /// Run the native score calculation once after the terminal tick. Calculation
    /// consumes gameplay draws, so the driver must publish its final checksum first.
    pub fn finish_scoring(
        &mut self,
        settings: crate::app::statistics::ScoreSettings<'_>,
        teams: [u32; 16],
    ) -> crate::app::statistics::ScoreHistory {
        use crate::app::statistics::{ArchiveSettings, ScoreSheet};
        self.store.update(|world| {
            let players = world.players().map(|(_, player)| Some(player.handle())).collect::<Vec<_>>();
            let archive = ArchiveSettings { teams, recording: settings.recording };
            let sheet = ScoreSheet::capture(world, &players, settings);
            sheet.calculate(world).publish(world, &players, archive)
        })
    }

    pub fn local_player(&self) -> Option<crate::ids::PlayerId> {
        self.round.victory.local
    }

    /// Resume a portable checkpoint on a fresh, unpublished catalog with
    /// its script modules installed. Transport counters travel separately.
    /// The saved turn restores the rate, clock, RNG streams and input cursor.
    /// Scenario startup effects have already run in the original session.
    pub fn from_portable(mut world: World, bytes: &[u8], counters: [u32; 8]) -> Result<Self, &'static str> {
        let mut saved = MatchArchive::decode(bytes)?;
        if world.data().targeting.is_none() {
            return Err("missing native targeting weights");
        }
        if saved.ai.is_none() {
            return Err("missing native AI checkpoint");
        }
        saved.install_catalog_world(&mut world)?;
        let store = session_store(&mut world)?;
        let manager = crate::ids::EnvironmentHandle::from_raw(1).expect("not zero");
        let weather = (manager, StormSchedule::default().max_storms);
        let (server, round) = saved
            .resume(&store, Some(weather), None)
            .and_then(|(server, round)| round.map(|round| (server, round)).ok_or("missing native scenario"))
            .inspect_err(|_| close_strategies(&store))?;
        let session = Self { store, round, server, counters };
        if session.store.update(World::take_outputs).is_some_and(|pending| !pending.is_empty()) {
            return Err("unexpected portable startup output");
        }
        Ok(session)
    }

    pub fn sample(&self) -> NativeSample {
        use crate::units::sync_checksum::{placed_units, ChecksumParts, TRACE_FLAGS};
        self.store.inspect(|world| {
            let clock = world.saved_physics();
            let parts = ChecksumParts::read(world, TRACE_FLAGS, self.server.cursor.processed as u32);
            NativeSample {
                tick: clock.current_tick,
                completed: clock.num_ticks_done,
                ms: clock.game_time,
                rng: parts.gameplay_seed(),
                oos: parts.finish_in(world, 0),
                units: placed_units(world),
                ai: crate::ai::installed_checksum(world),
            }
        })
    }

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

    /// Admit an ordered recording against the seat and scenario that were
    /// actually restored. A zero-tick batch still delivers its commands.
    /// Return one step per physics tick, or one command-only step when paused.
    /// Stop at the first failed or terminal step, keeping its output and
    /// all preceding output in order. Discard a failed session before retrying.
    pub fn replay_batch(
        &mut self,
        recorded: &mut RestoredBatch<'_>,
        scripts: Scripts<'_>,
        scenario: OfflineInputs<'_>,
    ) -> Result<(u8, Vec<Step>), &'static str> {
        let (batch, turn) = recorded.resume(Turn::default());
        if turn.local != self.round.victory.local || turn.scenario_game != self.round.victory.scenario {
            return Err("recorded batch belongs to a different seat or scenario");
        }
        let ticks = batch.header.ticks;
        let mut steps = Vec::with_capacity(usize::from(ticks.max(1)));
        let mut first = Some(batch);
        for _ in 0..ticks.max(1) {
            // Commands and dialog receipts belong only to admission. The
            // same script reply cursor advances across the entire batch.
            let (fields, dialog) = if first.is_some() { (turn.message_fields, turn.dialog) } else { (&[][..], None) };
            let inputs =
                Scripts { catalog: scripts.catalog, civilizations: scripts.civilizations, replies: scripts.replies };
            let step = self.step(first.take(), inputs, scenario, fields, dialog);
            let stop = !matches!(step.tick, Ok(Some(_)));
            steps.push(step);
            if stop {
                break;
            }
        }
        Ok((ticks, steps))
    }

    /// Apply one EE-SIM --calamities sweep between communications ticks.
    /// These orders originate in the test driver, outside the recorded input
    /// stream. Ordinary sessions never synthesize them.
    pub fn cast_calamities(&mut self, mut orders: crate::tech::calamity_cast_world::CastSweep) {
        while let Some(admission) = self.store.update(|world| orders.advance(world)) {
            self.store.update(|world| admission.finish(self.store.as_ref(), world));
        }
    }

    /// Exercise the full portable writer and decoder at a drained boundary.
    /// Returns the encoded size. Installation and subsequent tick equality
    /// require a separate fresh destination with matching definitions.
    pub fn check_portable_checkpoint(&self) -> Result<usize, &'static str> {
        let bytes = self.portable_checkpoint()?;
        MatchArchive::decode(&bytes)?;
        Ok(bytes.len())
    }

    /// Save all supported simulation sections. Input tapes and external
    /// transport counters remain with the caller.
    pub fn portable_checkpoint(&self) -> Result<Vec<u8>, &'static str> {
        use crate::units::tick_driver::offline::{MatchSections, MatchUnits};
        let before = self.sample();
        let sections = MatchSections { units: MatchUnits::All, round: Some(&self.round), ai: true, terrain: true };
        let bytes = MatchArchive::save_with_progress(&self.store, &self.server, sections);
        if self.sample() != before {
            return Err("checkpoint changed the native simulation sample");
        }
        bytes
    }

    pub fn processed_inputs(&self) -> u32 {
        self.server.cursor.processed as u32
    }

    /// The saved transport counters are independent of the server's input
    /// message count, which starts at zero on a native load.
    pub fn transport_counters(&self) -> [u32; 8] {
        self.counters
    }
}

// Lua finalizers may inspect the session. Release the roster edit before
// closing any VM, including after a partial controller restore.
fn close_strategies(store: &WorldStore) {
    for vm in store.update(crate::ai::next_game::detach_native_strategies) {
        vm.close();
    }
}

impl Drop for NativeSession {
    fn drop(&mut self) {
        close_strategies(&self.store);
    }
}

impl NativeSetup {
    /// Reattach both human controllers before the first batch of a two-seat
    /// match. Ordinary offline loading restores only the host slot. Both
    /// peers keep that same host as the scenario's local player, even when
    /// the presentation follows the guest.
    pub fn into_duel(mut self) -> Result<(NativeSession, [PlayerId; 2]), &'static str> {
        let host = self.pending.seats.local;
        if self.world.players().any(|(id, p)| id != PlayerId::GAIA && !p.is_human()) {
            return Err("duel requires exactly two active human players");
        }
        let seats = network_seats(&mut self.world, host)?.try_into().map_err(|_| "expected exactly two humans")?;
        Ok((self.into_session(Default::default())?, seats))
    }

    /// Consume a candidate returned by NativeChunks::prepare. Pending
    /// effects replay once, before accepting the first command batch.
    /// Default inputs use the installed terrain, rules and population.
    pub fn into_session(mut self, inputs: OfflineInputs<'_>) -> Result<NativeSession, &'static str> {
        if self.phase != Phase::Verified {
            return Err("native session requires verified repairs");
        }
        // The archive checksum covers the restored objects, not the
        // targeting weights that will decide their very next orders.
        if self.world.data().targeting.is_none() {
            return Err("missing native targeting weights");
        }
        let round = self.round.take().ok_or("missing native scenario")?;
        let weather = self.weather.take().ok_or("missing native weather")?;
        let mut session = NativeSession {
            store: session_store(&mut self.world)?,
            round,
            server: Server { weather: Some(weather), ..Server::default() },
            counters: self.counters,
        };
        session
            .store
            .update(|world| session.round.start_saved(session.store.as_ref(), inputs, world))
            .map_err(|_| "native scenario startup failed")?;
        session.server.time_of_day = session.round.time_of_day;
        Ok(session)
    }
}
