//! Resolve results with owned seats and clock, without publishing a game header.
use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
use ee_sim::{
    app::teams_ffi,
    ids::PlayerId,
    scenario::{
        condition::EE_SCENARIO_CONDITION_GAME_ATTRIBUTE,
        lists::ScenarioElementKind::{Conditions, Effects, Triggers},
        round::{OfflineRound, RoundError},
    },
    units::{game_over::OfflineVictory, player_kind::EeUnitsPlayerKindTag},
    world::{game_hooks::WorldStore, view::WorldView, Player},
    World,
};

fn game() -> (World, OfflineVictory) {
    let mut world = World::new();
    for (team, slot) in [1_u8, 5].into_iter().enumerate() {
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = u32::from(slot);
        player.kind.mKind = EeUnitsPlayerKindTag::Human;
        player.saved.mEndOfGameCount = 1;
        world.set_player(PlayerId::new(slot).unwrap(), player);
        teams_ffi::set_team_in(&mut world, team, &[u32::from(slot)]);
    }
    let rules = OfflineVictory {
        manager: world.scenario_mut().new_manager(),
        enabled: true,
        cinematic: false,
        scenario: true,
        local: PlayerId::new(1),
        wonders: 0,
    };
    (world, rules)
}

#[test]
fn scripted_and_last_team_wins_finish_sparse_seats_on_the_installed_clock() {
    for scripted in [false, true] {
        let (mut world, rules) = game();
        let before = rules.before(&world);
        assert_eq!(rules.resolve(&mut world, before), 0);
        assert!(!world.shared.clock.saved().mGameOver);
        let before = rules.before(&world);
        world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 42_000, ..world.shared.clock.saved() });
        let winner = PlayerId::new(5).unwrap();
        let loser = PlayerId::new(1).unwrap();
        if scripted {
            assert!(rules.player_result(&mut world, winner, true));
            assert!(!rules.player_result(&mut world, winner, false));
            assert_eq!(teams_ffi::count_in(&world), 1);
        } else {
            world.player_mut(loser).unwrap().saved.mEndOfGameCount = 0;
        }
        assert_eq!(rules.resolve(&mut world, before), 2);
        assert_eq!(world.scenario().manager(rules.manager).unwrap().fields.mGameResult, 2);
        for (id, result) in [(winner, 1), (loser, 2)] {
            let player = world.player(id).unwrap();
            assert!(player.rts.mObserverMode);
            assert_eq!(player.rts.mSeesAll, result == 1);
            assert_eq!(player.saved.mGameResult, result);
            assert_eq!(player.statistics.mEndTime, 42_000);
        }
        assert_eq!(teams_ffi::count_in(&world), 0);
        assert!(world.shared.clock.saved().mGameOver);
        assert!(WorldView::from_world(&world).is_none());
    }
}

#[test]
fn local_defeat_guard_prevents_scripted_departure_and_result() {
    let (mut world, rules) = game();
    world.defeat_guard.configure(true);
    let local = rules.local.unwrap();
    assert!(!rules.player_result(&mut world, local, false));
    assert_eq!(world.defeat_guard.hits(), 2);
    let player = world.player(local).unwrap();
    assert_eq!(player.saved.mGameResult, 0);
    assert!(!player.rts.mObserverMode);
    assert_eq!(teams_ffi::count_in(&world), 2);
}

#[test]
fn cinematic_end_exposes_the_scenario_result_and_finishes_active_players() {
    let (mut world, mut rules) = game();
    rules.cinematic = true;
    let before = rules.before(&world);
    world.scenario_mut().manager_mut(rules.manager).unwrap().fields.mGameResult = 1;
    assert_eq!(rules.resolve(&mut world, before), 0);
    assert!(!world.shared.clock.saved().mGameOver);
    let before = rules.before(&world);
    rules.cinematic = false;
    assert_eq!(rules.resolve(&mut world, before), 1);
    assert!(world.shared.clock.saved().mGameOver);
    assert!(world.players().all(|(_, player)| player.saved.mGameResult == 1));
}

#[test]
fn headerless_round_schedules_then_runs_a_delayed_win_before_checking_victory() {
    let (mut world, victory) = game();
    let mut round = OfflineRound { victory, difficulty: 1, time_of_day: 0., speed: 1. };
    world.install_legacy_physics(EeUnitsPhysicsSaved { mTickSeconds: 0.25, ..world.shared.clock.saved() });
    let store = world.scenario_mut();
    let trigger = store.new_element(Triggers);
    let condition = store.new_element(Conditions);
    let effect = store.new_element(Effects);
    let manager = store.manager_mut(victory.manager).unwrap();
    manager.lists.list_mut(Triggers).push(trigger);
    manager.lists.list_mut(Conditions).push(condition);
    manager.lists.list_mut(Effects).push(effect);
    manager.fields.mIsMovingCamera = true;
    let fields = &mut store.element_mut(condition).unwrap().as_condition_mut().unwrap().mFields;
    fields.mType = EE_SCENARIO_CONDITION_GAME_ATTRIBUTE;
    fields.mUsesDifficulty = true;
    fields.mDifficulty = 2;
    let fields = &mut store.element_mut(effect).unwrap().as_effect_mut().unwrap().mFields;
    fields.mType = 2;
    fields.mPlayer = 7;
    fields.mPlayerAction = 0;
    let mut entries = store.trigger_entries(trigger);
    entries.set_condition(0, false, 0);
    entries.set_effect(0, 1, 0);
    let store = WorldStore::new(world);
    for tick in 1..=8 {
        if tick == 3 {
            round.difficulty = 2;
        }
        store.update(|world| {
            world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: tick * 250, ..world.shared.clock.saved() })
        });
        assert_eq!(store.update(|sim_world| round.run(&store, sim_world)), Ok(if tick == 8 { 2 } else { 0 }));
        store.inspect(|world| {
            let m = world.scenario().manager(victory.manager).unwrap();
            assert_eq!(m.fields.mTime, (tick * 250) as f32);
            assert_eq!(m.fields.mTriggerTimer, ((tick % 2) * 250) as f32);
            if (4..8).contains(&tick) {
                assert_eq!(m.timed.entries.len(), 1);
                assert_eq!(m.timed.entries[0].mTime, 2000);
            } else {
                assert!(m.timed.entries.is_empty());
            }
        });
    }
    store.inspect(|world| {
        let winner = world.player(PlayerId::new(1).unwrap()).unwrap();
        assert_eq!(winner.saved.mGameResult, 1);
        assert_eq!(winner.statistics.mEndTime, 2000);
        assert_eq!(world.player(PlayerId::new(5).unwrap()).unwrap().saved.mGameResult, 2);
        assert!(world.shared.clock.saved().mGameOver);
        assert!(WorldView::from_world(world).is_none());
    });
}

#[test]
fn unsupported_effect_stays_queued_without_replaying_prior_effects() {
    let (mut world, victory) = game();
    let mut round = OfflineRound { victory, difficulty: 1, time_of_day: 0., speed: 1. };
    world.install_legacy_physics(EeUnitsPhysicsSaved { mTickSeconds: 0.5, ..world.shared.clock.saved() });
    let store = world.scenario_mut();
    let daylight = store.new_element(Effects);
    let unsupported = store.new_element(Effects);
    let fields = &mut store.element_mut(daylight).unwrap().as_effect_mut().unwrap().mFields;
    fields.mType = 5;
    fields.mGameAction = 0;
    fields.mDaylightHour = 12;
    store.element_mut(unsupported).unwrap().as_effect_mut().unwrap().mFields.mType = 1;
    let manager = store.manager_mut(victory.manager).unwrap();
    manager.lists.list_mut(Effects).extend([daylight, unsupported]);
    manager.timed.add(0, 500, false);
    manager.timed.add(1, 500, false);
    let store = WorldStore::new(world);
    assert!(matches!(store.update(|sim_world| round.run(&store, sim_world)), Err(RoundError::Effect(_))));
    assert_eq!(round.time_of_day, 0.25);
    store.update(|world| {
        let manager = world.scenario_mut().manager_mut(victory.manager).unwrap();
        assert!(manager.timed.entries[0].mHasRun);
        assert!(!manager.timed.entries[1].mHasRun);
        manager.timed.remove_effect(1);
    });
    round.time_of_day = 0.75;
    assert_eq!(store.update(|sim_world| round.run(&store, sim_world)), Ok(0));
    assert_eq!(round.time_of_day, 0.75);
    store.inspect(|world| assert!(world.scenario().manager(victory.manager).unwrap().timed.entries.is_empty()));
}

#[test]
fn dialog_completion_advances_the_queue_once_and_respects_pause() {
    let (mut world, victory) = game();
    let mut round = OfflineRound { victory, difficulty: 1, time_of_day: 0., speed: 1. };
    world.install_legacy_physics(EeUnitsPhysicsSaved { mTickSeconds: 0.125, ..world.shared.clock.saved() });
    world.scenario_mut().manager_mut(victory.manager).unwrap().messages.resize(3);
    let store = WorldStore::new(world);
    assert_eq!(store.update(|sim_world| round.run(&store, sim_world)), Ok(0));
    store.update(|world| {
        let showing = |world: &World| world.scenario().manager(victory.manager).unwrap().fields.mShowingDialog;
        let first = showing(world).unwrap();
        assert!(round.complete_dialog(world, first, false));
        let second = showing(world).unwrap();
        assert_ne!(first, second);
        assert!(!round.complete_dialog(world, first, false));
        assert_eq!(showing(world), Some(second));
        assert!(round.complete_dialog(world, second, true));
        assert_eq!(showing(world), None);
        let m = world.scenario().manager(victory.manager).unwrap();
        assert_eq!(m.fields.mTime, 125.);
        assert_eq!(m.messages.items.len(), 1);
    });
    assert_eq!(store.update(|sim_world| round.run(&store, sim_world)), Ok(0));
    store.inspect(|world| {
        let m = world.scenario().manager(victory.manager).unwrap();
        assert_eq!(m.fields.mTime, 250.);
        assert!(m.fields.mShowingDialog.is_some());
        assert!(m.messages.items.is_empty());
    });
}

#[test]
fn cinematic_exit_shifts_timers_once_and_exposes_a_win_after_the_scaled_tick() {
    let (mut world, mut victory) = game();
    victory.cinematic = true;
    let mut round = OfflineRound { victory, difficulty: 1, time_of_day: 0., speed: 2. };
    world.install_legacy_physics(EeUnitsPhysicsSaved { mTickSeconds: 0.25, ..world.shared.clock.saved() });
    let m = world.scenario_mut().manager_mut(victory.manager).unwrap();
    m.fields.mTime = 700.;
    m.fields.mCinematicStartTime = 200.;
    m.fields.mGameResult = 1;
    m.messages.resize(2);
    m.messages.items[1].mFields.mIsCinematic = true;
    m.timed.add(0, 800, false);
    assert_eq!(round.end_cinematic(&mut world), Ok(true));
    assert_eq!(round.end_cinematic(&mut world), Ok(false));
    let m = world.scenario().manager(victory.manager).unwrap();
    assert_eq!(m.timed.entries[0].mTime, 4300);
    assert!(m.fields.mIsEndingCinematic);
    assert_eq!(m.messages.items.len(), 1);
    assert!(!m.messages.items[0].mFields.mIsCinematic);
    let store = WorldStore::new(world);
    assert_eq!(store.update(|sim_world| round.run(&store, sim_world)), Ok(1));
    assert!(!round.victory.cinematic);
    store.inspect(|world| {
        let m = world.scenario().manager(victory.manager).unwrap();
        assert!(!m.fields.mIsEndingCinematic);
        assert_eq!(m.fields.mTime, 825.);
        assert!(m.fields.mShowingDialog.is_none());
        assert!(world.shared.clock.saved().mGameOver);
        assert!(world.players().all(|(_, player)| player.saved.mGameResult == 1));
    });
}

#[test]
fn admitted_ticks_resolve_the_scheduled_win_and_stop_on_the_terminal_clock() {
    use ee_sim::units::tick_driver::offline::{advance, Inputs};
    use std::sync::Arc;
    let (mut world, victory) = game();
    for slot in [1, 5] {
        let id = PlayerId::new(slot).unwrap();
        world.player_mut(id).unwrap().lists = Some(Box::default());
        world.initialize_player_groups(id);
    }
    let store = world.scenario_mut();
    let win = store.new_element(Effects);
    let fields = &mut store.element_mut(win).unwrap().as_effect_mut().unwrap().mFields;
    fields.mType = 2;
    fields.mPlayer = 7;
    fields.mPlayerAction = 0;
    let manager = store.manager_mut(victory.manager).unwrap();
    manager.lists.list_mut(Effects).push(win);
    manager.timed.add(0, 1000, false);
    let mut round = OfflineRound { victory, difficulty: 1, time_of_day: 0., speed: 1. };
    world.set_standalone_rate(2, 1.);
    let store = Arc::new(WorldStore::new(world));
    assert!(advance(&store, Inputs::default()).unwrap().is_none());
    store.update(|world| {
        world.install_legacy_physics(EeUnitsPhysicsSaved { mTicksToProcess: 3, ..world.shared.clock.saved() })
    });
    for expected in [0, 2] {
        let input = Inputs { local: victory.local, scenario_game: true, round: Some(&mut round), ..Default::default() };
        let outcome = advance(&store, input).unwrap().expect("admitted tick");
        assert_eq!(outcome.result, Some(expected));
    }
    assert!(advance(&store, Inputs::default()).unwrap().is_none());
    store.inspect(|world| {
        let winner = world.player(victory.local.unwrap()).unwrap();
        assert_eq!((winner.saved.mGameResult, winner.statistics.mEndTime), (1, 1000));
        assert_eq!(world.scenario().manager(victory.manager).unwrap().fields.mTime, 1000.);
    });
}

#[test]
fn accepted_migration_moves_then_loses_a_sparse_seat_without_a_header() {
    use ee_sim::netmsg::{
        batch::Framing,
        bodies::replay::{Cursor, Message, Rules},
        execute::TYPE_MIGRATION_SLOT_INFO,
        records::{record_member, EE_NETMSG_RECORD_BYTES},
    };
    let (mut world, victory) = game();
    world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 42_000, ..world.shared.clock.saved() });
    let store = WorldStore::new(world);
    let mut cursor = Cursor::default();
    let rules = Rules { ticks_per_second: 1, cheats_enabled: false, victory: Some(victory) };
    let kind = TYPE_MIGRATION_SLOT_INFO;
    let mut message =
        Message { slot: u8::MAX, target: u8::MAX, kind, fast: 0, fields: [0; EE_NETMSG_RECORD_BYTES], list: &[] };
    message.fields[record_member(kind, 1).offset as usize] = 5;
    for (index, slot) in [7, u8::MAX, u8::MAX].into_iter().enumerate() {
        message.fields[record_member(kind, 2).offset as usize] = slot;
        cursor.execute(&store, rules, index as u32, Framing::Raw, &mut message).unwrap();
        store.inspect(|world| {
            let seat = world.player(PlayerId::new(5).unwrap()).unwrap();
            assert_eq!(seat.rts.mSlot, slot);
            assert_eq!(seat.rts.mObserverMode, index > 0);
            assert_eq!(seat.saved.mGameResult, if index == 0 { 0 } else { 2 });
            assert_eq!(teams_ffi::count_in(world), if index == 0 { 2 } else { 1 });
            if index > 0 {
                assert_eq!(seat.statistics.mEndTime, 42_000);
                assert!(!seat.rts.mSeesAll);
            }
        });
    }
}
