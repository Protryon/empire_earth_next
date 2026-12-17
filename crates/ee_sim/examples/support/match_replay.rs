//! A fixed two-seat match. Static roster and rules are fixture data.
//! Persist the changing ledger alongside the production manager bytes.
use super::{climate::Climate, opponent::Opponent, Driver};
use ee_sim::netmsg::bodies::replay::Cursor;
use ee_sim::units::tick_driver::offline::Inputs;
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
    app::teams_ffi,
    ids::PlayerId,
    save_versions::LoadSource,
    scenario::{
        lists::ScenarioElementKind::{Conditions, Effects, Triggers},
        round::OfflineRound,
        stream::{manager_load_bytes, manager_save_bytes, new_offline_manager},
    },
    units::{game_over::OfflineVictory, player_kind::EeUnitsPlayerKindTag},
    world::{view::WorldView, Player},
};
use std::io;

fn opponent() -> PlayerId {
    PlayerId::new(2).unwrap()
}

pub(super) fn setup(driver: &Driver, saved: Option<&[u8]>) -> io::Result<Match> {
    fn section(bytes: &[u8]) -> io::Result<(&[u8], &[u8])> {
        let (len, rest) = bytes.split_first_chunk::<4>().ok_or(io::ErrorKind::InvalidData)?;
        rest.split_at_checked(u32::from_le_bytes(*len) as usize).ok_or(io::ErrorKind::InvalidData.into())
    }
    let mut cursor = Cursor::default();
    let saved = if let Some(bytes) = saved {
        let (input, rest) = section(bytes)?;
        cursor = Cursor::restore(input).map_err(|_| io::ErrorKind::InvalidData)?;
        Some(rest)
    } else {
        None
    };
    // This driver also supports a connected physics fixture. Remove
    // publication here so the match can only use installed inputs.
    driver.store.shared().clock.retire();
    let (saved, ai, projectiles, weather) = if let Some(bytes) = saved {
        let (scenario, rest) = section(bytes)?;
        let (ai, rest) = section(rest)?;
        let (projectiles, weather) = section(rest)?;
        (Some(scenario), Some(ai), Some(projectiles), Some(weather))
    } else {
        (None, None, None, None)
    };
    let round = driver.store.update(|world| -> io::Result<OfflineRound> {
        let mut second = Box::new(Player::new_computer());
        second.lists = Some(Box::default());
        world.set_player(opponent(), second);
        world.initialize_player_groups(opponent());
        for (team, slot) in [1u8, 2].into_iter().enumerate() {
            let player = world.player_mut(PlayerId::new(slot).unwrap()).unwrap();
            player.rts.mPlayerID = slot.into();
            player.rts.mSlot = slot;
            player.kind.mKind = if slot == 1 { EeUnitsPlayerKindTag::Human } else { EeUnitsPlayerKindTag::Computer };
            player.saved.mEndOfGameCount = 1;
            teams_ffi::set_team_in(world, team, &[slot.into()]);
        }
        let manager = if let Some(bytes) = saved {
            let (wood, payload) = bytes.split_first_chunk::<4>().ok_or(io::ErrorKind::InvalidData)?;
            world.player_mut(opponent()).unwrap().saved.mResourceCaps[3] = i32::from_le_bytes(*wood);
            manager_load_bytes(world.scenario_mut(), payload, LoadSource::SavedGame)
                .map_err(|_| io::ErrorKind::InvalidData)?
        } else {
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
    let climate = Climate::install(&driver.store, weather)?;
    let opponent = Opponent::install(&driver.store, ai)?;
    if let Some(bytes) = projectiles {
        driver.store.update(|world| world.restore_projectiles(bytes)).map_err(|_| io::ErrorKind::InvalidData)?;
    }
    Ok(Match { round, opponent, climate, cursor })
}

pub(super) fn save(driver: &Driver, state: &Match) -> io::Result<Vec<u8>> {
    let round = &state.round;
    let scenario = driver.store.update(|world| {
        let mut bytes = world.player(opponent()).unwrap().saved.mResourceCaps[3].to_le_bytes().to_vec();
        bytes.extend(manager_save_bytes(world.scenario_mut(), round.victory.manager).unwrap());
        bytes
    });
    let input = state.cursor.checkpoint().map_err(io::Error::other)?;
    let mut payload = (input.len() as u32).to_le_bytes().to_vec();
    payload.extend(input);
    payload.extend((scenario.len() as u32).to_le_bytes());
    payload.extend(scenario);
    let ai = state.opponent.save()?;
    payload.extend((ai.len() as u32).to_le_bytes());
    payload.extend(ai);
    let projectiles =
        driver.store.inspect(|world| world.checkpoint_projectiles()).map_err(|_| io::ErrorKind::InvalidData)?;
    payload.extend((projectiles.len() as u32).to_le_bytes());
    payload.extend(projectiles);
    payload.extend(state.climate.save(&driver.store)?);
    Ok(payload)
}

pub(super) fn observe(driver: &Driver, state: &Match, mut emit: impl FnMut(u32)) {
    let round = &state.round;
    emit(state.cursor.selection[1].into());
    emit(state.cursor.pending_daylight.len() as u32);
    state.opponent.observe(&mut emit);
    state.climate.observe(&driver.store, &mut emit);
    driver.store.inspect(|world| {
        assert!(WorldView::from_world(world).is_none());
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
            for amount in player.saved.mResourceCaps {
                emit(amount as u32);
            }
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
