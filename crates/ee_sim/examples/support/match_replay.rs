//! A two-seat match with a portable roster, turn and scenario. The fixture
//! supplies class definitions, external fire targets and the AI script.
use super::{climate::Climate, opponent::Opponent, Driver};
use ee_sim::netmsg::bodies::replay::Cursor;
use ee_sim::units::tick_driver::offline::{
    ComputerSeat, Inputs, MatchArchive, MatchSections, MatchUnits, Roster, Seat, Server, UnitArchive,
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
        round::OfflineRound,
        stream::new_offline_manager,
    },
    units::game_over::OfflineVictory,
    world::view::WorldView,
};
use std::io;

fn opponent() -> PlayerId {
    PlayerId::new(2).unwrap()
}

pub(super) fn setup(driver: &Driver, saved: Option<(MatchArchive<'_>, Server)>) -> io::Result<Match> {
    let (saved, restored) = if let Some((archive, server)) = saved {
        if driver.time_of_day.to_bits() != server.time_of_day.to_bits() || driver.yaw.to_bits() != server.yaw.to_bits()
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        (Some(archive), Some(server))
    } else {
        driver.store.shared().clock.retire();
        (None, None)
    };
    let round = driver.store.update(|world| -> io::Result<OfflineRound> {
        if let Some(archive) = &saved {
            let units = UnitArchive::capture_roster(world).map_err(io::Error::other)?;
            if archive.units.as_ref() != Some(&units) {
                return Err(io::Error::other("unit state changed on fresh installation"));
            }
            return archive.restore_round(world).map_err(io::Error::other)?.ok_or(io::ErrorKind::InvalidData.into());
        }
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
        let roster = Roster { seats: vec![first, second], teams: vec![vec![id], vec![opponent()]] };
        roster.install_with_human(world, id).map_err(io::Error::other)?;
        let manager = {
            let store = world.scenario_mut();
            let id = new_offline_manager(store);
            let trigger = store.new_element(Triggers);
            let condition = store.new_element(Conditions);
            let fields = &mut store.element_mut(condition).unwrap().as_condition_mut().unwrap().mFields;
            fields.mType = ee_sim::scenario::condition::EE_SCENARIO_CONDITION_GAME_ATTRIBUTE;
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
            entries.set_operator(ee_sim::scenario::trigger_members::TriggerList::Effects, 0, 1);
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
    let (climate, cursor) = if let Some(server) = restored {
        (Climate { manager: server.weather.ok_or(io::ErrorKind::InvalidData)? }, server.cursor)
    } else {
        (Climate::install(&driver.store, None)?, Cursor::default())
    };
    let ai = saved.map(|archive| archive.ai.ok_or(io::ErrorKind::InvalidData)).transpose()?;
    let opponent = Opponent::install(&driver.store, ai)?;
    Ok(Match { round, opponent, climate, cursor })
}

pub(super) fn save(driver: &Driver, state: &Match) -> io::Result<Vec<u8>> {
    let server = Server {
        cursor: state.cursor.clone(),
        weather: Some(state.climate.manager()),
        time_of_day: driver.time_of_day,
        yaw: driver.yaw,
    };
    let sections = MatchSections { terrain: true, units: MatchUnits::Roster, round: Some(&state.round), ai: true };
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
        let units = UnitArchive::capture_roster(world).expect("both player unit lists");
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

/// Independent expectations catch a regression common to both processes.
pub(super) fn check_tick(driver: &Driver, tick: u32, state: &Match) {
    assert_eq!(state.cursor.selection[1], if tick < 7 { 0 } else { 7 });
    let clock = &driver.store.shared().clock;
    assert!(clock.snapshot().is_none());
    assert_eq!(clock.saved().mCurrentTick, tick);
    assert_eq!(state.cursor.pending_daylight.len(), usize::from(matches!(tick, 8 | 9)));
    assert_eq!(clock.saved().mTimeOfDayRuns, tick != 9);
    if tick == 9 {
        assert_eq!(state.round.time_of_day, 0.35);
    }
    state.opponent.check_tick(tick);
    driver.store.inspect(|world| {
        let terminal = tick == END;
        assert_eq!(world.shared.clock.saved().mGameOver, terminal, "game over at tick {tick}");
        let winner = world.player(PlayerId::new(1).unwrap()).unwrap();
        assert_eq!(winner.saved.mGameResult, u32::from(terminal), "winner at tick {tick}");
        let other = world.player(opponent()).unwrap();
        assert_eq!(other.saved.mGameResult, if terminal { 2 } else { 0 }, "opponent at tick {tick}");
        assert_eq!(other.saved.mResourceCaps[3], if tick >= 16 { 17 } else { 0 }, "wood at tick {tick}");
    });
}
