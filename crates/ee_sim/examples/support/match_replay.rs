//! A two-seat match with a portable roster, turn and scenario. The fixture
//! supplies class definitions and the AI script.
use super::{climate::Climate, opponent::Opponent, physics::WORKER, Driver};
use ee_sim::ids::PlayerHandle;
use ee_sim::ids::UnitHandle;
use ee_sim::netmsg::bodies::replay::Cursor;
use ee_sim::units::tick_driver::offline::{
    ComputerSeat, Inputs, MatchArchive, MatchSections, MatchUnits, Outcome, Roster, Seat, Server, Step, UnitArchive,
};
pub(super) const END: u32 = 4096;

pub(super) struct Match {
    round: OfflineRound,
    opponent: Opponent,
    climate: Climate,
    cursor: Cursor,
}

impl Match {
    pub(super) fn inputs(&mut self) -> (Inputs<'_>, &mut Climate, &mut Cursor) {
        (
            Inputs {
                authority: true,
                local: self.round.victory.local,
                scenario_game: true,
                round: Some(&mut self.round),
                scripts: Some(self.opponent.scripts()),
                ..Default::default()
            },
            &mut self.climate,
            &mut self.cursor,
        )
    }
}
use ee_sim::{
    ids::{PlayerId, SavedUnitId},
    scenario::{
        lists::ScenarioElementKind::{Conditions, Effects, Triggers},
        round::{DialogCompletion, DialogId, OfflineRound},
        stream::new_offline_manager,
    },
    units::game_over::OfflineVictory,
    world::view::WorldView,
};
use std::io;

fn opponent() -> PlayerId {
    PlayerId::new(2).unwrap()
}

const DESTINATION: [f32; 3] = [10.5, 9.5, 0.];
const BATTLE_POSITION: [f32; 3] = [10.5, 6.5, 0.];

fn citizen(driver: &Driver, id: SavedUnitId, tile: [u16; 2], class: ee_sim::ids::ClassId) -> u64 {
    use ee_sim::{
        ids::{StatsHandle, TileNodeHandle, TilePos},
        units::{goals::grow_unit_goal_queues, kinds::EE_OBJECT_COMPLEX_UNIT, placement, player},
        world::Unit,
    };
    let [x, y] = tile;
    let (player, worker) = driver.store.update(|world| {
        let owner = id.player().unwrap();
        let stats = world.player(owner).unwrap().objects.upgrades[class.index()];
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mPlayer = Some(owner);
        unit.rts.mUnitID = id.raw();
        unit.rts.mIsValid = true;
        unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mTileX = i32::from(x);
        unit.rts.mTileY = i32::from(y);
        unit.rts.mTile = Some(TilePos::new(x, y));
        unit.unit.mUnitClass = Some(class);
        unit.unit.mStats = StatsHandle::from_u64(stats);
        unit.unit.mHitPoints = 50;
        unit.complex.mIsBuilt = true;
        unit.complex.mIsCommandable = true;
        unit.complex.mIsDeletable = true;
        unit.complex.mCurrentPhysicsAction = 3;
        // Action changes release both optional effects. The complex-unit
        // constructor uses the all-ones sentinel for an absent handle.
        unit.complex.mHealEffect.mValue = u32::MAX;
        unit.complex.mConversionEffect.mValue = u32::MAX;
        unit.physical_model.location.m[0][3] = f32::from(x) + 0.5;
        unit.physical_model.location.m[1][3] = f32::from(y) + 0.5;
        unit.waypoints = Some(Box::default());
        world.units_mut().name(&mut unit);
        grow_unit_goal_queues(&mut unit, 1);
        let (key, handle) = world.units_mut().insert(unit, false);
        let actor = world.units_mut().get_mut(key).unwrap();
        actor.unit.mComplexUnit = Some(key);
        actor.rts.mTileNode = TileNodeHandle::from_u64(key.to_raw());
        actor.tile_node = Some(Default::default());
        let after = world.units().get_by_saved(SavedUnitId::new(super::physics::AMBIENT[0])).unwrap().as_handle();
        placement::link_in(world, UnitHandle::from_u64(handle).unwrap(), after as usize);
        // Transfer the initial arena hold to the starting tile. The
        // roster and active queues acquire their own holds on registration.
        world
            .map_mut()
            .unwrap()
            .tile_mut(i64::from(x), i64::from(y))
            .unwrap()
            .add_unit_raw(UnitHandle::from_u64(handle).unwrap());
        (world.player_handle(owner), handle)
    });
    let refs = player::refs_of(driver.store.as_ref(), PlayerHandle::from_u64(player)).unwrap();
    let owner = driver.store.as_ref();
    player::with_ref(&refs, |p| {
        owner.update(|sim_world| p.add_unit(owner, ee_sim::ids::UnitHandle::from_u64(worker).unwrap(), true, sim_world))
    });
    worker
}

/// Issue an independent location goal once. The worker script has to
/// request its own route, and a restored process must finish that order.
fn start_walk(driver: &Driver, guard: Option<SavedUnitId>) {
    use ee_sim::units::{
        goal_calls, goal_obj,
        goals::{unit_set_goal_in, QueueEntry},
        location::EeUnitsLocationGoal,
        rust_goal::GoalAction,
    };
    let owner = driver.store.as_ref();
    let class = owner.update(|world| {
        world.map_mut().unwrap().terrain.create_flat_mesh(6, 6);
        super::physics::worker_definition(world, WORKER.player().unwrap()).0
    });
    // The land sector is the eastern strip. Its intersection with the
    // playable diamond leaves a short, straight approach to the guard.
    let (start, location) = if guard.is_some() { ([10, 4], BATTLE_POSITION) } else { ([10, 1], DESTINATION) };
    let worker = citizen(driver, WORKER, start, class);
    if let Some(id) = guard {
        citizen(driver, id, [9, 6], class);
    }
    let goal = owner.update(|sim_world| {
        goal_calls::goal_new_location_in(
            owner,
            false,
            EeUnitsLocationGoal { location, forced_move: true, ..Default::default() },
            sim_world,
        )
    });
    owner.update(|sim_world| {
        unit_set_goal_in(owner, worker, QueueEntry { index: 0, goal: Some(goal) }, false, sim_world)
    });
    owner.update(|sim_world| {
        goal_obj::invoke_in(
            owner,
            goal,
            GoalAction::Start,
            ee_sim::units::rust_goal::GoalArgs::Unit(ee_sim::ids::UnitHandle::from_u64(worker)),
            sim_world,
        )
    });
}

fn check_walk(world: &ee_sim::World, tick: u32, destination: [f32; 3]) {
    let actor = world.units().get_by_saved(WORKER).expect("registered worker");
    let tile = actor.rts.mTile.expect("worker on terrain");
    let map = world.map().unwrap();
    assert_eq!(map.tile_at_pos(tile).unwrap().units(), &[actor.key().unwrap()]);
    assert_eq!(tile.x, destination[0] as u16);
    let y = actor.physical_model.location.m[1][3];
    assert_eq!(tile.y, y.floor() as u16, "worker tile at tick {tick}");
    let route = actor.waypoints.as_ref().unwrap();
    let queue = actor.owned_goal_queue(0).unwrap();
    if matches!(tick, 8 | 12 | 24) {
        let goal = actor.complex.mActiveGoal.expect("active movement goal");
        assert!(queue.goals.contains(&Some(goal)));
        assert_eq!(ee_sim::units::location::get_in(world, goal).location, destination);
        assert_eq!(actor.complex.mNumPathRequests, 1, "worker requested a replacement route at tick {tick}");
        assert!(actor.complex.mIsPathDone);
        // A straight one-tile leg takes four ticks. At each checkpoint
        // the actor still holds the waypoint it has just reached.
        assert_eq!(route.len(), 9 - tick as usize / 4, "worker route at tick {tick}");
        assert_eq!(y, 1.5 + tick as f32 * 0.25, "worker progress at tick {tick}");
        assert_eq!(actor.complex.mVelocity, 0.25);
        assert!(map.tile(10, 1).unwrap().is_units_empty());
    }
    if tick >= 40 {
        assert_eq!(tile.y, destination[1] as u16, "worker destination at tick {tick}");
        assert!((y - destination[1]).abs() < 0.1, "worker arrival at tick {tick}, y={y}");
        assert!(route.is_empty() && queue.goals.is_empty());
        assert!(actor.complex.mActiveGoal.is_none());
        assert_eq!(
            ee_sim::units::script::registered_command(world, actor.complex.mCommand),
            Some(ee_sim::unit_ids::EEUnitActionID::kActionIdle as u32)
        );
        assert_eq!(actor.complex.mVelocity, 0.);
        assert_eq!(actor.complex.mCurrentPhysicsAction, 3);
    }
}

pub(super) fn resume(
    driver: Driver,
    saved: MatchArchive<'_>,
    reservations: u32,
    weather: (ee_sim::ids::EnvironmentHandle, i32),
) -> io::Result<(Driver, Match)> {
    let ai = saved.ai.as_ref().ok_or(io::ErrorKind::InvalidData)?;
    let opponent = Opponent::install(&driver.store, Some(ai))?;
    let (server, round) = saved.resume(&driver.store, Some(weather), None).map_err(io::Error::other)?;
    let round = round.ok_or(io::ErrorKind::InvalidData)?;
    let driver = driver.restore_match(reservations, &server)?;
    let climate = Climate { manager: server.weather.ok_or(io::ErrorKind::InvalidData)? };
    Ok((driver, Match { round, opponent, climate, cursor: server.cursor }))
}

pub(super) fn setup(driver: &Driver) -> io::Result<Match> {
    setup_scenario(driver, None)
}

fn setup_scenario(driver: &Driver, guard: Option<SavedUnitId>) -> io::Result<Match> {
    let round = driver.store.update(|world| -> io::Result<OfflineRound> {
        world.retire_clock();
        // The arena allocation and player roster each held a reference.
        // Leave only the roster and any live step-list references, exactly
        // as the child gets from fresh installation.
        for raw in super::physics::AMBIENT {
            let key = world
                .units()
                .id_by_saved(SavedUnitId::new(raw))
                .ok_or_else(|| io::Error::other("missing registered actor"))?;
            if world.units_mut().release_holder(key).is_none_or(|n| n == 0) {
                return Err(io::Error::other("missing ambient roster hold"));
            }
        }
        let id = PlayerId::new(1).unwrap();
        let mut first = Seat::human(id);
        let player = world.player(id).unwrap();
        first.saved = player.saved;
        first.next_unit = player.rts.mNextUniqueID;
        first.heals_units = true;
        first.saved.mEndOfGameCount = 1;
        let mut second = Seat::computer(
            opponent(),
            ComputerSeat {
                difficulty: 0,
                active: true,
                started: true,
                population_cap: 31,
                next_population_time: i32::MAX,
            },
        );
        second.saved.mEndOfGameCount = 1;
        second.saved.mResourceCaps[5] = 1_000_000;
        if guard.is_some() {
            first.saved.mEnemies[2] = 1;
            second.saved.mEnemies[1] = 1;
            second.next_unit = 2;
        }
        let roster = Roster { seats: vec![first, second], teams: vec![vec![id], vec![opponent()]] };
        roster.install_with_human(world, id).map_err(io::Error::other)?;
        let manager = {
            let store = world.scenario_mut();
            let id = new_offline_manager(store);
            let trigger = store.new_element(Triggers);
            let condition = store.new_element(Conditions);
            let fields = &mut store.element_mut(condition).unwrap().as_condition_mut().unwrap().mFields;
            fields.mType = ee_sim::scenario::kinds::ConditionKind::GameAttribute.code();
            fields.mUsesDifficulty = true;
            fields.mDifficulty = 1;
            let grant = store.new_element(Effects);
            let win = store.new_element(Effects);
            let fields = &mut store.element_mut(grant).unwrap().as_effect_mut().unwrap().mFields;
            fields.mType = 2;
            fields.mPlayer = 8;
            fields.mPlayerAction = 4;
            fields.mPlayerAttribute = 4;
            fields.mPlayerAttributeMode = 1;
            fields.mPlayerAttributeAmount = 17;
            let fields = &mut store.element_mut(win).unwrap().as_effect_mut().unwrap().mFields;
            fields.mType = 2;
            fields.mPlayer = 7;
            fields.mPlayerAction = 0;
            let manager = store.manager_mut(id).unwrap();
            manager.lists.list_mut(Effects).extend([grant, win]);
            manager.lists.list_mut(Triggers).push(trigger);
            manager.lists.list_mut(Conditions).push(condition);
            // Built-in condition and effect occupy slot zero. A single
            // trigger schedules both actions on the first one-second tick.
            let mut entries = store.trigger_entries(trigger);
            entries.set_condition(0, false, 1);
            entries.set_effect(0, 15, 1);
            entries.set_operator(
                ee_sim::scenario::trigger_members::TriggerList::Effects,
                0,
                ee_sim::scenario::kinds::Join::And,
            );
            entries.set_effect(1, END - 1, 2);
            id
        };
        let victory = OfflineVictory {
            manager,
            enabled: true,
            cinematic: false,
            scenario: true,
            local: PlayerId::new(1),
            wonders: 0,
        };
        Ok(OfflineRound { victory, difficulty: 1, speed: 1., time_of_day: 0. })
    })?;
    // The opponent validates restored danger layers against this terrain.
    let climate = Climate::install(&driver.store, None)?;
    start_walk(driver, guard);
    let opponent = Opponent::install(&driver.store, None)?;
    Ok(Match { round, opponent, climate, cursor: Cursor::default() })
}

pub(super) fn save(driver: &Driver, state: &Match) -> io::Result<Vec<u8>> {
    let server = Server {
        cursor: state.cursor.clone(),
        weather: Some(state.climate.manager()),
        time_of_day: driver.time_of_day,
        yaw: driver.yaw,
    };
    let sections = MatchSections { terrain: true, units: MatchUnits::All, round: Some(&state.round), ai: true };
    MatchArchive::save(&driver.store, &server, sections).map_err(io::Error::other)
}

pub(super) fn observe(driver: &Driver, state: &Match, mut sample: impl FnMut(&'static str, u32)) {
    let round = &state.round;
    let mut block = |name, bytes: &[u8]| {
        sample(name, bytes.len() as u32);
        for chunk in bytes.chunks(4) {
            let mut word = [0; 4];
            word[..chunk.len()].copy_from_slice(chunk);
            sample(name, u32::from_le_bytes(word));
        }
    };
    block("commands", &state.cursor.checkpoint().expect("admitted commands"));
    driver.store.inspect(|world| {
        let roster = Roster::capture(world).expect("installed seats");
        block("roster", &roster.encode().expect("player ledger"));
        let units = UnitArchive::capture(world).expect("both player unit lists");
        block("units", &units.encode().expect("roster unit state"));
    });
    state.opponent.observe(|word| sample("AI", word));
    state.climate.observe(&driver.store, |word| sample("weather", word));
    driver.store.inspect(|world| {
        assert!(WorldView::from_world(world).is_none());
        let mut emit = |word| sample("scenario", word);
        emit(round.time_of_day.to_bits());
        emit(round.speed.to_bits());
        emit(round.difficulty as u32);
        emit(round.victory.wonders);
        emit(round.victory.enabled.into());
        emit(round.victory.cinematic.into());
        emit(round.victory.scenario.into());
        emit(round.victory.local.map_or(u32::MAX, |id| id.raw().into()));
        let manager = world.scenario().manager(round.victory.manager).unwrap();
        emit(manager.fields.mTime.to_bits());
        emit(manager.fields.mTriggerTimer.to_bits());
        emit(manager.timed.entries.len() as u32);
        for entry in &manager.timed.entries {
            emit(entry.mTime);
            emit(entry.mEffectIndex);
            emit(entry.mIsInCinematic.into());
            emit(entry.mHasRun.into());
        }
        for (_, player) in world.players() {
            emit(player.rts.mPlayerID);
            emit(player.saved.mGameResult);
            emit(player.statistics.mEndTime);
        }
    });
}

// Check identities inside each session. Equal bytes alone cannot tell us
// that a command reached the correct group, or that the formation is shared.
fn check_selection(world: &ee_sim::World, tick: u32) {
    use ee_sim::formations::units::formation_fields_in;
    let player = &world.player(WORKER.player().unwrap()).unwrap().objects;
    let active = world.groups().get_raw(player.mActiveGroup.map_or(0, ee_sim::ids::GroupId::to_raw)).unwrap();
    let hotkey = player.mGroups[3].map_or(0, ee_sim::ids::GroupId::to_raw);
    let saved = world.groups().get_raw(hotkey).unwrap();
    let worker = world.units().get_by_saved(WORKER).unwrap().as_handle();
    if tick >= 9 {
        assert_eq!(
            saved.units,
            [worker].map(|unit| ee_sim::ids::UnitHandle::from_u64(unit).unwrap()),
            "saved worker at tick {tick}"
        );
    } else {
        assert!(saved.units.is_empty());
    }
    if tick < 7 || (10..14).contains(&tick) {
        assert!(active.units.is_empty(), "cleared selection at tick {tick}");
        return;
    }
    assert_eq!(
        active.units,
        [worker].map(|unit| ee_sim::ids::UnitHandle::from_u64(unit).unwrap()),
        "network selection at tick {tick}"
    );
    if tick >= 9 {
        assert_eq!(active.saved_group, hotkey, "hotkey link at tick {tick}");
    }
    if tick >= 15 {
        assert_eq!(active.formation, saved.formation, "shared formation at tick {tick}");
        let shape = formation_fields_in(world, saved.formation);
        assert_eq!(shape.mType, if tick < 25 { 6 } else { 2 }, "formation command at tick {tick}");
    }
}

/// Independent expectations catch a regression common to both processes.
pub(super) fn check_tick(driver: &Driver, tick: u32, state: &Match) {
    let selection = match tick {
        0..=6 => 0,
        10..=13 => 8,
        _ => 7,
    };
    assert_eq!(state.cursor.selection[1], selection);
    let saved = driver.store.inspect(|world| {
        assert!(world.published_physics().is_none());
        world.saved_physics()
    });
    assert_eq!(saved.mCurrentTick, tick);
    assert_eq!(state.cursor.pending_daylight.len(), usize::from(matches!(tick, 8 | 9)));
    assert_eq!(saved.mTimeOfDayRuns, tick != 9);
    if tick == 9 {
        assert_eq!(state.round.time_of_day, 0.35);
    }
    state.opponent.check_tick(tick);
    driver.store.inspect(|world| {
        check_walk(world, tick, DESTINATION);
        check_selection(world, tick);
        let terminal = tick == END;
        assert_eq!(world.saved_physics().mGameOver, terminal, "game over at tick {tick}");
        let winner = world.player(PlayerId::new(1).unwrap()).unwrap();
        assert_eq!(winner.saved.mGameResult, u32::from(terminal), "winner at tick {tick}");
        let other = world.player(opponent()).unwrap();
        assert_eq!(other.saved.mGameResult, if terminal { 2 } else { 0 }, "opponent at tick {tick}");
        assert_eq!(other.saved.mResourceCaps[3], if tick >= 16 { 17 } else { 0 }, "wood at tick {tick}");
    });
}

/// A second comparison uses only admitted command batches. There are no
/// harness purchases, unit list edits, or auxiliary words between steps.
struct MatchRun {
    driver: Driver,
    state: Match,
}

impl MatchRun {
    fn new() -> io::Result<Self> {
        let driver = Driver::match_driver(123, 0, None).map_err(io::Error::other)?;
        let state = setup(&driver)?;
        // Both lines cross a checkpoint while visible. Replaying a receipt
        // for the first line must leave the second line on screen.
        driver.store.update(|world| {
            let queue = &mut world.scenario_mut().manager_mut(state.round.victory.manager).unwrap().messages;
            queue.resize(2);
            queue.items[0].mText.assign_bytes(b"Scout the river");
            queue.items[1].mText.assign_bytes(b"Return to camp");
        });
        Ok(Self { driver, state })
    }

    fn load(bytes: &[u8]) -> io::Result<Self> {
        let mut saved = MatchArchive::decode(bytes).map_err(io::Error::other)?;
        let driver = Driver::match_driver(0, 0, Some(&mut saved)).map_err(io::Error::other)?;
        let weather = (super::climate::MANAGER, ee_sim::app::storm::StormSchedule::default().max_storms);
        let (driver, state) = resume(driver, saved, 0, weather)?;
        Ok(Self { driver, state })
    }

    // Use the live network check in addition to matching portable saves.
    // Diagnostic map sampling mutates the scan cursor and must stay off.
    fn lockstep(&self, tick: u32) -> (u32, ee_sim::units::sync_checksum::ChecksumParts) {
        use ee_sim::units::sync_checksum::ChecksumParts;
        self.driver.store.inspect(|world| {
            let human = world.player(PlayerId::new(1).unwrap()).unwrap();
            assert_eq!(human.fields.mShiftMode, (8..14).contains(&tick), "shift mode at {tick}");
            let parts = ChecksumParts::read(world, 1, self.state.cursor.processed as u32);
            (parts.finish_in(world, 0), parts)
        })
    }

    fn advance(&mut self, bytes: &[u8]) -> io::Result<Step> {
        use ee_sim::units::tick_driver::offline::{RestoredBatch, Turn};
        let Self { driver, state } = self;
        let mut server = Server {
            cursor: std::mem::take(&mut state.cursor),
            weather: Some(state.climate.manager()),
            time_of_day: driver.time_of_day,
            yaw: driver.yaw,
        };
        let mut saved = RestoredBatch::restore(bytes).map_err(io::Error::other)?;
        let turn =
            Turn { scripts: Some(state.opponent.scripts()), round: Some(&mut state.round), ..Default::default() };
        let (batch, turn) = saved.resume(turn);
        let step = server.step(&driver.store, Some(batch), turn);
        assert!(step.skipped_dumps.is_empty());
        state.cursor = server.cursor;
        state.climate.manager = server.weather.unwrap();
        driver.time_of_day = server.time_of_day;
        driver.yaw = server.yaw;
        Ok(step)
    }

    fn step(&mut self, bytes: &[u8], tick: u32) -> io::Result<(Vec<u8>, Outcome, Option<DialogId>)> {
        let step = self.advance(bytes)?;
        let Self { driver, state } = self;
        use ee_sim::world::outputs::{
            Output::{Preload as Loader, ScenarioNotice as Notice, Ui as Interface},
            ScenarioNotice::{LocalPlayerOut, SeatOut},
        };
        use ee_sim::world::ui_posts::UiPost;
        // What the player is shown, apart from the interface's own queue. The media loader is asked for nothing: a
        // graphic is loaded when it is first drawn.
        let (requests, shown): (Vec<_>, Vec<_>) =
            step.outputs.iter().partition(|output| matches!(output, Loader(_) | Interface(_)));
        match tick {
            9 => assert_eq!(requests, [&Interface(UiPost::SavedGroup(4)); 2]),
            _ => assert!(requests.is_empty(), "unexpected requests at {tick}: {requests:?}"),
        }
        let posted = match tick {
            1 | 9 => {
                let [ee_sim::world::outputs::Output::ScenarioDialog { id, message }] = shown.as_slice() else {
                    panic!("expected one dialog at tick {tick}")
                };
                let expected: &[u8] = if tick == 1 { b"Scout the river" } else { b"Return to camp" };
                assert_eq!(message.mText.bytes(), expected);
                Some(*id)
            }
            END => {
                assert_eq!(shown, [&Notice(SeatOut(1)), &Notice(LocalPlayerOut)]);
                None
            }
            _ => {
                assert!(shown.is_empty(), "unexpected outputs at {tick}: {shown:?}");
                None
            }
        };
        driver.store.inspect(|world| {
            let manager = world.scenario().manager(state.round.victory.manager).unwrap();
            assert_eq!(manager.fields.mShowingDialog.is_some(), tick < 13, "dialog at tick {tick}");
            assert_eq!(manager.messages.items.len(), usize::from(tick < 9), "queued at tick {tick}");
        });
        let outcome = step.tick.expect("admitted server turn").expect("one tick");
        check_tick(driver, tick, state);
        Ok((save(driver, state)?, outcome, posted))
    }
}

// Projections that expire this tick can no longer be recovered from the
// archive. Compare them in delivery order, excluding process-local handles.
fn compare_turn(a: &Outcome, b: &Outcome, tick: u32) {
    assert_eq!(a.civilization, b.civilization, "civilization tick {tick}");
    assert_eq!(a.resources_due, b.resources_due, "resource tick {tick}");
    assert_eq!(a.area_due, b.area_due, "area tick {tick}");
    assert_eq!(a.shift_due, b.shift_due, "shift tick {tick}");
    assert_eq!(a.result, b.result, "result tick {tick}");
    assert_eq!(a.weather, b.weather, "weather tick {tick}");
    assert_eq!(a.time_of_day.to_bits(), b.time_of_day.to_bits(), "daylight tick {tick}");
    match (&a.storms, &b.storms) {
        (None, None) => {}
        (Some(a), Some(b)) => {
            assert_eq!(a.schedule, b.schedule, "storm schedule tick {tick}");
            assert_eq!(a.changes.len(), b.changes.len(), "storm count tick {tick}");
            for (i, (a, b)) in a.changes.iter().zip(&b.changes).enumerate() {
                assert_eq!((a.moved, a.expired), (b.moved, b.expired), "storm {i} transition tick {tick}");
                assert_eq!(a.output, b.output, "storm {i} output tick {tick}");
                assert_eq!(a.state.fields, b.state.fields, "storm {i} state tick {tick}");
                assert_eq!(a.state.center, b.state.center, "storm {i} center tick {tick}");
                assert_eq!(a.state.area.bounds(), b.state.area.bounds(), "storm {i} area tick {tick}");
                assert_eq!(a.state.tiles, b.state.tiles, "storm {i} tiles tick {tick}");
            }
        }
        _ => panic!("storm sweep presence tick {tick}"),
    }
}

/// The replay writes EEMA v2. A changed length prefix belongs to the
/// section it introduces, even when all subsequent offsets also change.
fn match_section(expected: &[u8], at: usize) -> &'static str {
    if !expected.starts_with(b"EEMA\x02") || at < 5 {
        return "header";
    }
    let mut offset = 5;
    for name in ["roster", "units", "turn", "scenario", "AI", "terrain"] {
        let Some((size, _)) = expected.get(offset..).and_then(|tail| tail.split_first_chunk::<4>()) else {
            return "truncated section";
        };
        offset += 4 + u32::from_le_bytes(*size) as usize;
        if at < offset {
            return name;
        }
    }
    "trailing bytes"
}

/// Compare every byte of every checkpoint, including the terminal state.
/// Rebuild one of the two interleaved sessions from its own previous save.
pub(super) fn verify_server(ticks: u32) -> io::Result<()> {
    run_server(ticks).map(drop)
}

fn run_server(ticks: u32) -> io::Result<MatchRun> {
    let mut reference = MatchRun::new()?;
    let mut replay = MatchRun::new()?;
    let mut receipts = Vec::new();
    for tick in 1..=ticks {
        let dialog = match tick {
            9 | 10 => Some(DialogCompletion { id: receipts[0], paused: false }),
            13 => Some(DialogCompletion { id: receipts[1], paused: false }),
            _ => None,
        };
        // Hold a queued-order modifier over two successive restorations.
        let shift = match tick {
            8 => Some(true),
            14 => Some(false),
            _ => None,
        };
        let bytes = super::physics::checkpoint_batch(tick, super::inputs(tick), dialog, shift);
        let (expected, turn, posted) = reference.step(&bytes, tick)?;
        let (actual, restored, received) = replay.step(&bytes, tick)?;
        assert_eq!(posted, received, "dialog ID at tick {tick}");
        if let Some(id) = posted {
            assert!(!receipts.contains(&id));
            receipts.push(id);
        }
        compare_turn(&turn, &restored, tick);
        let checksum = reference.lockstep(tick);
        assert_eq!(checksum, replay.lockstep(tick), "network checksum at tick {tick}");
        if expected != actual {
            let at = expected.iter().zip(&actual).position(|(a, b)| a != b).unwrap_or(expected.len().min(actual.len()));
            panic!(
                "tick {tick} {} archive byte {at}, restored {:?} ({} bytes) != reference {:?} ({} bytes), RNG {:08x} vs {:08x}",
                match_section(&expected, at),
                actual.get(at), actual.len(), expected.get(at), expected.len(),
                replay.driver.store.inspect(|world| world.gameplay_seed()), reference.driver.store.inspect(|world| world.gameplay_seed())
            );
        }
        if matches!(tick, 8 | 12 | 24 | 1027 | 3072) {
            replay = MatchRun::load(&actual)?;
            replay.driver.store.inspect(|world| check_selection(world, tick));
            assert_eq!(checksum, replay.lockstep(tick), "network checksum immediately after restoring tick {tick}");
        }
    }
    Ok(reference)
}

#[test]
fn admitted_batches_restore_worker_selection_formation_and_opponent_trade() {
    verify_server(40).unwrap();
}

#[cfg(test)]
use ee_sim::{
    message_ids::EEMessageID,
    netmsg::{
        batch::TickHeader,
        bodies::{replay::Message, Record},
        records::{record_member, EE_NETMSG_RECORD_BYTES},
    },
    units::tick_driver::offline::{Batch, Turn},
};

#[cfg(test)]
fn compare_orders(
    reference: &mut MatchRun,
    replay: &mut MatchRun,
    tick: u32,
    messages: &mut [Message<'_>],
) -> io::Result<()> {
    let turn = Turn { local: WORKER.player(), scenario_game: true, ..Default::default() };
    let batch = Batch {
        header: TickHeader { inputs: messages.len() as u32, ticks: 1, speed_divisor: 1 },
        messages,
        ticks_per_second: 1,
        cheats_enabled: false,
    };
    let bytes = batch.checkpoint(&turn).map_err(io::Error::other)?;
    let a = reference.advance(&bytes)?;
    let b = replay.advance(&bytes)?;
    assert_eq!(a.outputs, b.outputs, "order outputs at {tick}");
    compare_turn(&a.tick.unwrap().unwrap(), &b.tick.unwrap().unwrap(), tick);
    assert_eq!(reference.lockstep(tick), replay.lockstep(tick), "order checksum at {tick}");
    Ok(())
}

#[cfg(test)]
fn battle() -> io::Result<(MatchRun, SavedUnitId)> {
    let guard = SavedUnitId::from_parts(opponent(), 1);
    let driver = Driver::match_driver(123, 0, None).map_err(io::Error::other)?;
    let state = setup_scenario(&driver, Some(guard))?;
    let mut reference = MatchRun { driver, state };
    for tick in 1..=40 {
        let bytes = super::physics::checkpoint_batch(tick, super::inputs(tick), None, None);
        reference.advance(&bytes)?.tick.unwrap().unwrap();
    }
    reference.driver.store.inspect(|world| {
        check_walk(world, 40, BATTLE_POSITION);
        check_selection(world, 40);
        assert_eq!(world.units().get_by_saved(guard).unwrap().unit.mHitPoints, 50);
    });
    Ok((reference, guard))
}

#[test]
fn ground_attack_rebinds_the_group_and_member_then_resumes_combat() -> io::Result<()> {
    use ee_sim::{unit_ids::EEUnitActionID, world::GoalKind};
    let (mut reference, guard) = battle()?;
    let mut replay = MatchRun::load(&save(&reference.driver, &reference.state)?)?;
    // A malformed target must not sort the selection, allocate a group,
    // consume a draw or change the current order before the next valid batch.
    let before = save(&replay.driver, &replay.state)?;
    let (player, group) = replay.driver.store.inspect(|world| {
        let seat = world.player(WORKER.player().unwrap()).unwrap();
        assert!(!world.map().unwrap().terrain.is_valid_tile(9, 9));
        (Some(seat.handle()), seat.objects.mActiveGroup.map_or(0, ee_sim::ids::GroupId::to_raw))
    });
    for (x, y) in [(9.5, 9.5), (-0.1, 5.5), (f32::NAN, 6.), (5.5, f32::INFINITY)] {
        ee_sim::units::ffi::unit_order(
            replay.driver.store.as_ref(),
            player,
            group,
            ee_sim::netmsg::bodies::Order::AttackGround { x, y },
        );
    }
    assert_eq!(save(&replay.driver, &replay.state)?, before);
    let kind = EEMessageID::kMessageAttackGround as u8;
    let mut fields = [0; EE_NETMSG_RECORD_BYTES];
    let mut record = Record::new(kind, &mut fields);
    record.set_f32(1, 9.5);
    record.set_f32(2, 6.5);
    let mut orders = [Message { slot: 1, target: u8::MAX, kind, fast: 7, fields, list: &[] }];
    compare_orders(&mut reference, &mut replay, 41, &mut orders)?;
    let snapshot = save(&replay.driver, &replay.state)?;
    replay = MatchRun::load(&snapshot)?;
    assert_eq!(reference.lockstep(41), replay.lockstep(41));
    assert_eq!(save(&replay.driver, &replay.state)?, snapshot);
    for line in [&reference, &replay] {
        line.driver.store.inspect(|world| {
            let worker = world.units().get_by_saved(WORKER).unwrap();
            let group = world.groups().get_raw(worker.complex.mActiveGroup.unwrap().to_raw()).unwrap();
            let member = worker.complex.mActiveGoal;
            assert_ne!(group.goal, member);
            for goal in [group.goal, member] {
                let GoalKind::AttackGround(point) = &world.goals().get(goal).unwrap().state else {
                    panic!("expected ground attack");
                };
                assert_eq!(point.target.map(f32::from_bits), [9.5, 6.5, 0.]);
            }
            assert_eq!(
                ee_sim::units::script::registered_command(world, worker.complex.mCommand),
                Some(EEUnitActionID::kActionAttackLocation as u32)
            );
            assert_eq!(world.units().get_by_saved(guard).unwrap().unit.mHitPoints, 46);
            assert_eq!(worker.unit.mHitPoints, 50);
        });
    }
    compare_orders(&mut reference, &mut replay, 42, &mut [])?;
    // Replace the location order with a targeted attack. The direct target
    // must be excluded from splash damage on the second hit.
    let kind = EEMessageID::kMessageAttackUnit as u8;
    let mut fields = [0; EE_NETMSG_RECORD_BYTES];
    Record::new(kind, &mut fields).set_u32(1, guard.raw());
    let mut orders = [Message { slot: 1, target: u8::MAX, kind, fast: 7, fields, list: &[] }];
    compare_orders(&mut reference, &mut replay, 43, &mut orders)?;
    for line in [&reference, &replay] {
        line.driver.store.inspect(|world| {
            assert_eq!(world.units().get_by_saved(guard).unwrap().unit.mHitPoints, 42);
            assert_eq!(world.player(opponent()).unwrap().fields.mDamageFrom[1], 8);
        });
    }
    Ok(())
}

#[test]
fn recalled_worker_strikes_the_enemy_guard_after_reload() -> io::Result<()> {
    let (mut reference, guard) = battle()?;
    let mut replay = MatchRun::load(&save(&reference.driver, &reference.state)?)?;
    assert_eq!(reference.lockstep(40), replay.lockstep(40), "town immediately after reload");
    let kind = EEMessageID::kMessageAttackUnit as u8;
    let mut fields = [0; EE_NETMSG_RECORD_BYTES];
    Record::new(kind, &mut fields).set_u32(1, guard.raw());
    let mut orders = [Message { slot: 1, target: u8::MAX, kind, fast: 7, fields, list: &[] }];
    for tick in 41..=44 {
        let messages = if tick == 41 { orders.as_mut_slice() } else { &mut [] };
        compare_orders(&mut reference, &mut replay, tick, messages)?;
        if tick == 41 {
            replay.driver.store.inspect(|world| {
                let worker = world.units().get_by_saved(WORKER).unwrap();
                assert!(worker.complex.mActiveGoal.is_some());
                assert_eq!(world.units().get_by_saved(guard).unwrap().unit.mHitPoints, 46);
            });
            let snapshot = save(&replay.driver, &replay.state)?;
            replay = MatchRun::load(&snapshot)?;
            assert_eq!(reference.lockstep(tick), replay.lockstep(tick), "attack immediately after reload");
            assert_eq!(save(&replay.driver, &replay.state)?, snapshot);
        }
    }
    for line in [&reference, &replay] {
        line.driver.store.inspect(|world| {
            let worker = world.units().get_by_saved(WORKER).unwrap();
            let target = world.units().get_by_saved(guard).unwrap();
            assert_eq!(worker.unit.mHitPoints, 50);
            assert_eq!(target.unit.mHitPoints, 46);
            assert_eq!(world.player(WORKER.player().unwrap()).unwrap().fields.mNumAttacks, 2);
            assert_eq!(target.complex.mLastAttacker, world.units().id_by_saved(WORKER));
            let enemy = world.player(opponent()).unwrap();
            assert_eq!(enemy.fields.mDamageFrom[1], 4);
            let cp = enemy.computer().unwrap();
            assert_eq!(cp.objects.placement.as_ref().unwrap().town_tile(), [9, 6]);
            assert!(cp.fields.lists().zones.is_empty(), "home defense should not mark a retreat zone");
        });
    }
    // A second order must replace the restored goal and use the existing
    // last-attacker link without another hold or a second replay of hit one.
    compare_orders(&mut reference, &mut replay, 45, &mut orders)?;
    for line in [&reference, &replay] {
        line.driver.store.inspect(|world| {
            let target = world.units().get_by_saved(guard).unwrap();
            assert_eq!(target.unit.mHitPoints, 42);
            assert_eq!(world.player(opponent()).unwrap().fields.mDamageFrom[1], 8);
            assert_eq!(target.complex.mLastAttacker, world.units().id_by_saved(WORKER));
        });
    }
    Ok(())
}

#[test]
fn stale_delete_clears_the_selection_and_only_the_recalled_worker_dies() -> io::Result<()> {
    let mut reference = run_server(40)?;
    let mut replay = MatchRun::load(&save(&reference.driver, &reference.state)?)?;
    let delete = Message {
        slot: 1,
        target: u8::MAX,
        kind: EEMessageID::kMessageKillUnit as u8,
        fast: 8,
        fields: [0; EE_NETMSG_RECORD_BYTES],
        list: &[],
    };
    compare_orders(&mut reference, &mut replay, 41, &mut [delete])?;
    for line in [&reference, &replay] {
        line.driver.store.inspect(|world| {
            let p = &world.player(WORKER.player().unwrap()).unwrap().objects;
            assert!(world
                .groups()
                .get_raw(p.mActiveGroup.map_or(0, ee_sim::ids::GroupId::to_raw))
                .unwrap()
                .units
                .is_empty());
            assert_eq!(world.units().get_by_saved(WORKER).unwrap().unit.mHitPoints, 50);
        });
    }
    let mut recall = Message { kind: EEMessageID::kMessageSavedGroupSelect as u8, fast: 9, ..delete };
    recall.fields[record_member(recall.kind, 1).offset as usize] = 3;
    compare_orders(&mut reference, &mut replay, 42, &mut [recall])?;
    let bytes = save(&replay.driver, &replay.state)?;
    assert_eq!(bytes, save(&reference.driver, &reference.state)?);
    replay = MatchRun::load(&bytes)?;
    replay.driver.store.inspect(|world| check_selection(world, 42));
    compare_orders(&mut reference, &mut replay, 43, &mut [Message { fast: 9, ..delete }])?;
    for line in [&reference, &replay] {
        line.driver.store.inspect(|world| {
            assert!(world.units().get_by_saved(WORKER).is_none_or(|worker| worker.unit.mHitPoints == 0));
            let other = world.player(opponent()).unwrap().objects.mFirstUnit;
            assert_eq!(world.units().get_by_handle(other).unwrap().unit.mHitPoints, 10);
        });
    }
    Ok(())
}

// A new route must be planned by the restored selection. The worker
// starts idle at the river, with its initial scripted order retired.
#[test]
fn recalled_worker_returns_to_camp_across_a_mid_route_restore() -> io::Result<()> {
    let mut reference = run_server(40)?;
    let mut replay = MatchRun::load(&save(&reference.driver, &reference.state)?)?;
    let kind = EEMessageID::kMessagePathTo as u8;
    let mut fields = [0; EE_NETMSG_RECORD_BYTES];
    let mut record = Record::new(kind, &mut fields);
    record.set_f32(2, 10.5);
    record.set_f32(3, 1.5);
    fields[record_member(kind, 4).offset as usize] = 1; // forced move
    let mut orders = [Message { slot: 1, target: u8::MAX, kind, fast: 7, fields, list: &[] }];
    for tick in 41..=96 {
        let messages = if tick == 41 { orders.as_mut_slice() } else { &mut [] };
        compare_orders(&mut reference, &mut replay, tick, messages)?;
        if matches!(tick, 54 | 96) {
            let expected = save(&reference.driver, &reference.state)?;
            let actual = save(&replay.driver, &replay.state)?;
            assert_eq!(actual, expected, "return archive at {tick}");
            if tick == 54 {
                replay = MatchRun::load(&actual)?;
            }
            replay.driver.store.inspect(|world| {
                let worker = world.units().get_by_saved(WORKER).unwrap();
                let y = worker.physical_model.location.m[1][3];
                if tick == 54 {
                    assert!(1.5 < y && y < 9.5, "expected a return trip in progress, y={y}");
                    assert!(worker.complex.mActiveGoal.is_some());
                    assert!(!worker.waypoints.as_ref().unwrap().is_empty());
                } else {
                    assert!((y - 1.5).abs() < 0.1, "worker back at camp, y={y}");
                    assert!(worker.complex.mActiveGoal.is_none());
                    assert!(worker.waypoints.as_ref().unwrap().is_empty());
                    assert_eq!(world.map().unwrap().tile(10, 1).unwrap().units(), &[worker.as_handle()]);
                }
            });
        }
    }
    Ok(())
}

#[test]
fn replay_diagnostics_locate_section_lengths_and_payloads() {
    let mut archive = b"EEMA\x02".to_vec();
    for name in ["roster", "units", "turn", "scenario", "AI", "terrain"] {
        let start = archive.len();
        archive.extend(1u32.to_le_bytes());
        archive.push(77);
        assert_eq!(match_section(&archive, start), name);
        assert_eq!(match_section(&archive, start + 4), name);
    }
    assert_eq!(match_section(&archive, 4), "header");
    assert_eq!(match_section(&archive, archive.len()), "trailing bytes");
}
