//! Transfer a verified native candidate into its own standalone server.
//! The session is the sole driver. No caller can replace its World or run
//! a tick independently of its scenario, clock and weather state.
use super::{NativeSetup, Phase};
use crate::{
    app::storm::StormSchedule,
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

/// Publish a complete placement snapshot before any startup effect or AI
/// order can issue a path query. A newly allocated unit can already have a
/// tile and node when that query runs, before placement adds its influence.
fn session_store(world: &mut World) -> Result<Rc<WorldStore>, &'static str> {
    crate::cp::influence::EeCpInfluence::ensure_installed(world).ok_or("missing native influence grid")?;
    Ok(Rc::new(WorldStore::new(std::mem::take(world))))
}

impl NativeSession {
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

#[test]
fn first_query_during_placement_counts_the_new_unit_once() {
    use crate::{
        cp::influence::{EeCpInfluence, InfluenceChange},
        ids::{ClassId, PlayerId, TilePos},
        units::kinds::ObjectKind,
        world::{Map, Player, Unit, UnitClass},
    };

    let mut world = World::new();
    let owner = PlayerId::new(2).unwrap();
    let mut player = Box::new(Player::new());
    player.rts.player_id = owner;
    world.set_player(owner, player);
    let class = ClassId::new(4);
    let mut row = UnitClass::new();
    row.fields.influence = 250;
    world.unit_classes_mut().insert(class, row);
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 9;
    map.reserve_tiles(1);
    map.reset_grid(9 * 9);
    let (tile, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(2, 2, Some(tile));
    map.init_unit_regions(3, 3);
    world.install_map(map);

    let allocate = |world: &mut World| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = ObjectKind::ComplexUnit;
        unit.rts.is_valid = true;
        unit.rts.player = Some(owner);
        unit.unit.unit_class = Some(class);
        unit.rts.tile = Some(TilePos::new(2, 2));
        unit.rts.tile_xy = Some([2, 2]);
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().rts.tile_node = Some(key);
        handle
    };
    allocate(&mut world);
    let store = session_store(&mut world).unwrap();
    store.update(|world| {
        let incoming = allocate(world);
        EeCpInfluence::ensure_installed(world).unwrap();
        let value = |w: &World| w.map().unwrap().standalone_influence.as_ref().unwrap().value(2, [0, 0]);
        assert_eq!(value(world), 250);
        assert!(InfluenceChange::Place.apply_in(world, incoming));
        assert_eq!(value(world), 500);
        assert!(world.map().unwrap().standalone_influence.as_ref().unwrap().matches_placement(world));
    });
}
