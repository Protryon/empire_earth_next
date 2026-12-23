use ee_sim::{
    ids::PlayerId,
    scenario::{round::OfflineRound, stream::new_offline_manager},
    units::game_over::OfflineVictory,
    world::Player,
    World,
};
use std::rc::Rc;

#[test]
fn round_rebinds_manager_and_requires_saved_local_seat() {
    let mut source = World::new();
    let slot = PlayerId::new(7).unwrap();
    source.set_player(slot, Box::new(Player::new()));
    let manager = new_offline_manager(source.scenario_mut());
    let round = OfflineRound {
        victory: OfflineVictory {
            manager,
            enabled: false,
            cinematic: true,
            scenario: true,
            local: Some(slot),
            wonders: 3,
        },
        difficulty: 4,
        time_of_day: -0.0,
        speed: 1.125,
    };
    let image = round.checkpoint(&mut source).unwrap();
    let mut dest = World::new();
    let existing = new_offline_manager(dest.scenario_mut());
    assert!(OfflineRound::restore(&mut dest, &image).is_err());
    dest.set_player(slot, Box::new(Player::new()));
    for len in 0..image.len() {
        assert!(OfflineRound::restore(&mut dest, &image[..len]).is_err());
    }
    let mut bad = image.clone();
    bad.push(0);
    assert!(OfflineRound::restore(&mut dest, &bad).is_err());
    bad.pop();
    bad[5] = 2;
    assert!(OfflineRound::restore(&mut dest, &bad).is_err());
    let copy = OfflineRound::restore(&mut dest, &image).unwrap();
    assert_ne!(copy.victory.manager, existing);
    assert_eq!(copy.checkpoint(&mut dest).unwrap(), image);
}

#[test]
fn active_and_paused_dialogs_keep_their_acknowledgment_order_after_restore() {
    use ee_sim::scenario::round::{Dialog, DialogAction};
    let mut source = World::new();
    let manager = new_offline_manager(source.scenario_mut());
    let round = OfflineRound {
        victory: OfflineVictory { manager, enabled: false, cinematic: false, scenario: true, local: None, wonders: 0 },
        difficulty: 1,
        time_of_day: 0.,
        speed: 1.,
    };
    source.scenario_mut().manager_mut(manager).unwrap().messages.resize(3);
    let present = |world: &mut World, round: &OfflineRound| {
        let manager = round.victory.manager;
        let mut dialog = Dialog::Choose;
        assert!(matches!(dialog.resume(world, manager, false), DialogAction::Post(_)));
        assert!(matches!(dialog.resume(world, manager, false), DialogAction::Finish(0)));
        world.scenario().manager(manager).unwrap().fields.mShowingDialog.unwrap()
    };
    let first = present(&mut source, &round);
    let image = round.checkpoint(&mut source).unwrap();
    let mut dest = World::new();
    let mut corrupt = image.clone();
    corrupt[33..41].copy_from_slice(&2u64.to_le_bytes());
    assert!(OfflineRound::restore(&mut dest, &corrupt).is_err());
    let copy = OfflineRound::restore(&mut dest, &image).unwrap();
    assert_eq!(copy.checkpoint(&mut dest).unwrap(), image);
    assert_eq!(copy.victory.manager, manager, "invalid receipt allocated a manager slot");
    assert!(OfflineRound::restore(&mut dest, &image).is_err());
    assert!(copy.complete_dialog(&mut dest, first, true));
    assert!(!copy.complete_dialog(&mut dest, first, false));
    let paused = copy.checkpoint(&mut dest).unwrap();
    let mut resumed = World::new();
    let next = OfflineRound::restore(&mut resumed, &paused).unwrap();
    let second = present(&mut resumed, &next);
    assert_ne!(first, second);
    assert!(!next.complete_dialog(&mut resumed, first, false));
    assert!(next.complete_dialog(&mut resumed, second, false));
    assert!(!next.complete_dialog(&mut resumed, second, false));
    assert!(round.complete_dialog(&mut source, first, false));
    assert!(round.complete_dialog(&mut source, second, false));
    assert_eq!(next.checkpoint(&mut resumed).unwrap(), round.checkpoint(&mut source).unwrap());
}

#[test]
fn dialog_completion_replays_in_an_empty_batch_without_a_ui() {
    use ee_sim::{
        netmsg::batch::TickHeader,
        scenario::round::{Dialog, DialogAction, DialogCompletion},
        units::tick_driver::offline::{Batch, RestoredBatch, Server, ServerError, Turn},
        world::{game_hooks::WorldStore, outputs::Output},
    };
    let mut source = World::new();
    let manager = new_offline_manager(source.scenario_mut());
    let round = OfflineRound {
        victory: OfflineVictory { manager, enabled: false, cinematic: false, scenario: true, local: None, wonders: 0 },
        difficulty: 1,
        time_of_day: 0.,
        speed: 1.,
    };
    let queue = &mut source.scenario_mut().manager_mut(manager).unwrap().messages;
    queue.resize(2);
    queue.items[1].mText.assign_bytes(b"To the river");
    queue.items[1].mSound.assign_bytes(b"river.wav");
    let mut dialog = Dialog::Choose;
    assert!(matches!(dialog.resume(&mut source, manager, false), DialogAction::Post(_)));
    assert!(matches!(dialog.resume(&mut source, manager, false), DialogAction::Finish(0)));
    let id = source.scenario().manager(manager).unwrap().fields.mShowingDialog.unwrap();
    let image = round.checkpoint(&mut source).unwrap();
    let mut world = World::new();
    let mut copy = OfflineRound::restore(&mut world, &image).unwrap();
    let store = Rc::new(WorldStore::new(world));
    let mut server = Server::default();
    let batch = Batch {
        header: TickHeader { inputs: 0, ticks: 0, speed_divisor: 2 },
        messages: &mut [],
        ticks_per_second: 10,
        cheats_enabled: false,
    };
    let turn = Turn { dialog: Some(DialogCompletion { id, paused: false }), ..Default::default() };
    let bytes = batch.checkpoint(&turn).unwrap();
    for n in 0..bytes.len() {
        assert!(RestoredBatch::restore(&bytes[..n]).is_err());
    }
    let mut invalid = bytes.clone();
    invalid[13] = 2;
    assert!(RestoredBatch::restore(&invalid).is_err());
    let mut saved = RestoredBatch::restore(&bytes).unwrap();
    let (batch, turn) = saved.resume(Turn::default());
    assert_eq!(batch.checkpoint(&turn).unwrap(), bytes);
    assert!(matches!(server.step(&store, Some(batch), turn).tick, Err(ServerError::MissingDialogContext)));
    for repeated in [false, true] {
        let (batch, turn) = saved.resume(Turn { round: Some(&mut copy), ..Default::default() });
        let step = server.step(&store, Some(batch), turn);
        assert!(step.tick.unwrap().is_none());
        assert_eq!(copy.speed, 0.5);
        if repeated {
            assert!(step.outputs.is_empty());
        } else {
            let [Output::ScenarioDialog { id: next, message }] = step.outputs.as_slice() else {
                panic!("expected one queued dialog")
            };
            assert_ne!(*next, id);
            assert_eq!(message.mText.bytes(), b"To the river");
            assert_eq!(message.mSound.bytes(), b"river.wav");
            assert_eq!(
                Some(*next),
                store.inspect(|world| world.scenario().manager(copy.victory.manager).unwrap().fields.mShowingDialog)
            );
        }
    }
}

#[test]
fn cinematic_speed_and_delayed_orders_survive_a_mid_scene_checkpoint() {
    use ee_sim::{
        scenario::lists::ScenarioElementKind::Effects,
        units::player_kind::EeUnitsPlayerKindTag,
        world::{
            game_hooks::WorldStore,
            outputs::{CinematicCue, Output, ScenarioCamera},
        },
    };
    let seat = PlayerId::new(1).unwrap();
    let roster = |speed| {
        let mut world = World::new();
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = 1;
        player.kind.mKind = EeUnitsPlayerKindTag::Human;
        world.set_player(seat, player);
        world.initialize_player_groups(seat);
        world.set_standalone_rate(2, speed);
        world
    };
    let mut world = roster(1.);
    let store = world.scenario_mut();
    let manager = new_offline_manager(store);
    let mut round = OfflineRound {
        victory: OfflineVictory {
            manager,
            enabled: false,
            cinematic: false,
            scenario: true,
            local: Some(seat),
            wonders: 0,
        },
        difficulty: 1,
        time_of_day: 0.,
        speed: 1.,
    };
    // A due ordinary effect following Start must wait even on this same tick.
    for (action, hour, time, cinematic) in [(4, 4, 500, false), (0, 9, 500, false), (4, 1, 1000, true)] {
        let id = store.new_element(Effects);
        let f = &mut store.element_mut(id).unwrap().as_effect_mut().unwrap().mFields;
        f.mType = 5;
        f.mGameAction = action;
        f.mDaylightHour = hour;
        let m = store.manager_mut(manager).unwrap();
        let index = m.lists.list(Effects).len();
        m.lists.list_mut(Effects).push(id);
        m.timed.add(index as i32, time, cinematic);
    }
    let owner = WorldStore::new(world);
    assert_eq!(owner.update(|sim_world| round.run(&owner, sim_world)), Ok(0));
    assert!(round.victory.cinematic);
    assert_eq!(round.speed, 0.5);
    assert_eq!(round.time_of_day, 0.);
    let image = owner.update(|world| {
        let outputs = world.take_outputs().unwrap();
        assert!(outputs.contains(&Output::ScenarioCamera(ScenarioCamera::Save(manager))));
        assert!(outputs.contains(&Output::Cinematic(CinematicCue::Letterbox { enabled: true, duration_ms: 3000 })));
        assert_eq!(world.saved_physics().mTickSeconds, 0.25);
        let m = world.scenario().manager(manager).unwrap();
        assert_eq!(m.fields.mCinematicStartTime, 500.);
        assert_eq!(m.timed.entries.len(), 2);
        round.checkpoint(world).unwrap()
    });
    assert_eq!(&image[..5], b"EERN\x03");
    let mut resumed = roster(0.5);
    let mut bad = image.clone();
    bad[41..45].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(OfflineRound::restore(&mut resumed, &bad).is_err());
    let mut copy = OfflineRound::restore(&mut resumed, &image).unwrap();
    assert_eq!(copy.victory.manager, manager);
    assert_eq!(copy.checkpoint(&mut resumed).unwrap(), image);
    let restored = WorldStore::new(resumed);
    let step = |owner: &WorldStore, round: &mut OfflineRound| {
        assert_eq!(owner.update(|sim_world| round.run(owner, sim_world)), Ok(0));
        assert_eq!(round.speed, 0.2);
        owner.update(|world| {
            let m = world.scenario().manager(round.victory.manager).unwrap();
            assert_eq!(m.fields.mTime, 1000.);
            assert_eq!(m.fields.mCinematicStartTime, 500.);
            assert!(round.end_cinematic(world).unwrap());
            assert!(!round.end_cinematic(world).unwrap());
            let m = world.scenario().manager(round.victory.manager).unwrap();
            assert_eq!(m.timed.entries[0].mTime, 4000);
            round.checkpoint(world).unwrap()
        })
    };
    // An immediate request changes the session clock without a mutable
    // round. Reload and the next scheduler scan must both see that change.
    let change = restored.inspect(|world| world.scenario().manager(manager).unwrap().lists.list(Effects)[3]);
    restored.update(|sim_world| {
        ee_sim::scenario::effect::apply_offline(
            &restored,
            &mut copy.victory,
            change,
            true,
            &mut copy.time_of_day,
            sim_world,
        )
        .unwrap()
    });
    let immediate = restored.update(|world| copy.checkpoint(world).unwrap());
    let mut snapshot = roster(0.2);
    assert_eq!(OfflineRound::restore(&mut snapshot, &immediate).unwrap().speed, 0.2);
    let pending = step(&owner, &mut round);
    assert_eq!(step(&restored, &mut copy), pending);
    let mut resumed = roster(0.2);
    let mut ending = OfflineRound::restore(&mut resumed, &pending).unwrap();
    let restored = WorldStore::new(resumed);
    for (owner, round) in [(&owner, &mut round), (&restored, &mut ending)] {
        // Requesting an exit is not the exit itself. Damage remains visual
        // only until the final phase of the manager update, even on reload.
        let (id, handle) = owner.update(|world| {
            let mut target = Box::new(ee_sim::world::Unit::new(true));
            target.rts.mObjectKind.mValue = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            target.unit.mHitPoints = 100;
            world.units_mut().insert(target, false)
        });
        let strike = || {
            owner.update(|sim_world| {
                ee_sim::units::eu_hit::game::run_take_hit(
                    owner,
                    (ee_sim::ids::UnitHandle::from_u64(handle).unwrap(), None),
                    7,
                    0,
                    0,
                    sim_world,
                )
            });
            owner.inspect(|world| world.units().get(id).unwrap().unit.mHitPoints)
        };
        assert_eq!(strike(), 100);
        assert_eq!(owner.update(|sim_world| round.run(owner, sim_world)), Ok(0));
        assert!(!round.victory.cinematic);
        assert_eq!(strike(), 93);
        assert_eq!(round.speed, 1.);
        assert_eq!(owner.inspect(|world| world.saved_physics()).mTickSeconds, 0.5);
        assert_eq!(owner.inspect(|world| world.scenario().manager(round.victory.manager).unwrap().fields.mTime), 1500.);
        for _ in 0..5 {
            assert_eq!(owner.update(|sim_world| round.run(owner, sim_world)), Ok(0));
        }
        assert_eq!(round.time_of_day, 0.125);
    }
}

#[test]
fn campaign_triggers_keep_dialog_order_and_release_the_delayed_condition_after_reload() {
    use ee_sim::{
        scenario::{
            lists::ScenarioElementKind::{Effects, Triggers},
            trigger::EE_SCENARIO_OPERATOR_AND,
            trigger_members::TriggerList,
        },
        units::player_kind::EeUnitsPlayerKindTag,
        world::{game_hooks::WorldStore, outputs::Output},
    };
    let seat = PlayerId::new(1).unwrap();
    let roster = |speed| {
        let mut world = World::new();
        let mut p = Box::new(Player::new());
        p.rts.mPlayerID = 1;
        p.kind.mKind = EeUnitsPlayerKindTag::Human;
        world.set_player(seat, p);
        world.set_standalone_rate(2, speed);
        world
    };
    let mut source = roster(1.);
    let store = source.scenario_mut();
    let manager = new_offline_manager(store);
    let intro = store.new_element(Triggers);
    let after = store.new_element(Triggers);
    store.manager_mut(manager).unwrap().lists.list_mut(Triggers).extend([intro, after]);
    store.element_mut(intro).unwrap().as_trigger_mut().unwrap().mFields.mIsInCinematic = true;
    store.element_mut(after).unwrap().as_trigger_mut().unwrap().mFields.mConditionDuration = 1;
    // The first trigger starts a scene and schedules two lines, an end
    // request and a later daylight change that the end must cancel.
    for (action, hour, text) in [(4, 4, ""), (0, 0, "Hold."), (0, 0, "Advance."), (5, 0, ""), (0, 18, ""), (0, 12, "")]
    {
        let id = store.new_element(Effects);
        store.manager_mut(manager).unwrap().lists.list_mut(Effects).push(id);
        let effect = store.element_mut(id).unwrap().as_effect_mut().unwrap();
        if text.is_empty() {
            effect.mFields.mType = 5;
            effect.mFields.mGameAction = action;
            effect.mFields.mDaylightHour = hour;
        } else {
            effect.mFields.mType = 4;
            effect.mFields.mMediaAction = 2;
            effect.mFields.mMessagePlayer = 7;
            effect.mFields.mObject = 0;
            effect.mFields.mDuration = 2;
            effect.mMessage.assign_bytes(text.as_bytes());
        }
    }
    let mut entries = store.trigger_entries(intro);
    entries.set_condition(0, false, 0);
    for (i, delay) in [0, 1, 1, 1, 3].into_iter().enumerate() {
        if i > 0 {
            entries.set_operator(TriggerList::Effects, i - 1, EE_SCENARIO_OPERATOR_AND);
        }
        entries.set_effect(i, delay, i as u32 + 1);
    }
    let mut entries = store.trigger_entries(after);
    entries.set_condition(0, false, 0);
    entries.set_effect(0, 0, 6);
    let live = WorldStore::new(source);
    let mut round = OfflineRound {
        victory: OfflineVictory {
            manager,
            enabled: false,
            cinematic: false,
            scenario: true,
            local: Some(seat),
            wonders: 0,
        },
        difficulty: 1,
        time_of_day: 0.,
        speed: 1.,
    };
    let snapshot =
        |session: &WorldStore, round: &OfflineRound| session.update(|world| round.checkpoint(world).unwrap());
    let restore = |bytes: &[u8]| {
        let mut world = roster(0.5);
        new_offline_manager(world.scenario_mut());
        let copy = OfflineRound::restore(&mut world, bytes).unwrap();
        assert_ne!(copy.victory.manager, manager);
        assert_eq!(copy.checkpoint(&mut world).unwrap(), bytes);
        (WorldStore::new(world), copy)
    };
    let line = |session: &WorldStore, expected: &[u8]| {
        let dialogs: Vec<_> = session
            .update(World::take_outputs)
            .unwrap()
            .into_iter()
            .filter_map(|o| match o {
                Output::ScenarioDialog { id, message } => {
                    assert_eq!(message.mText.bytes(), expected);
                    assert!(message.mFields.mIsCinematic);
                    Some(id)
                }
                _ => None,
            })
            .collect();
        assert_eq!(dialogs.len(), 1);
        dialogs[0]
    };
    for _ in 0..4 {
        assert_eq!(live.update(|sim_world| round.run(&live, sim_world)), Ok(0));
    }
    assert!(round.victory.cinematic);
    let first = line(&live, b"Hold.");
    let (copy, mut loaded) = restore(&snapshot(&live, &round));
    let mut interrupted = None;
    for (session, round) in [(&live, &mut round), (&copy, &mut loaded)] {
        session.update(|world| {
            let m = world.scenario().manager(round.victory.manager).unwrap();
            assert_eq!(m.fields.mTime, 2000.);
            assert_eq!(m.fields.mShowingDialog, Some(first));
            assert_eq!(m.messages.items.len(), 1);
            assert!(round.complete_dialog(world, first, false));
            assert!(!round.complete_dialog(world, first, false));
        });
        let second = line(session, b"Advance.");
        assert_ne!(first, second);
        assert_eq!(session.update(|sim_world| round.run(session, sim_world)), Ok(0));
        assert!(round.victory.cinematic);
        session.update(|world| assert!(round.complete_dialog(world, second, false)));
        let before = snapshot(session, round);
        if let Some(saved) = &interrupted {
            assert_eq!(saved, &before);
        } else {
            interrupted = Some(before);
        }
        assert_eq!(session.update(|sim_world| round.run(session, sim_world)), Ok(0));
        assert!(!round.victory.cinematic);
        assert_eq!(round.speed, 1.);
        session.inspect(|world| {
            let store = world.scenario();
            let m = store.manager(round.victory.manager).unwrap();
            let delayed = store.element(m.lists.list(Triggers)[1]).unwrap().as_trigger().unwrap();
            assert_eq!(delayed.mFields.mConditionStartTime, 6000);
            assert!(!delayed.mFields.mHasFired);
            assert!(m.timed.entries.is_empty());
        });
        for _ in 0..7 {
            assert_eq!(session.update(|sim_world| round.run(session, sim_world)), Ok(0));
            assert_eq!(round.time_of_day, 0.);
        }
        assert_eq!(session.update(|sim_world| round.run(session, sim_world)), Ok(0));
        assert_eq!(round.time_of_day, 0.25);
    }
    assert_eq!(snapshot(&live, &round), snapshot(&copy, &loaded));
    // An explicit end between scans must not revive the canceled 3500 ms
    // daylight request when the manager payload is decoded.
    let (skip, skipping) = restore(&interrupted.unwrap());
    skip.update(|world| assert!(skipping.end_cinematic(world).unwrap()));
    let canceled = snapshot(&skip, &skipping);
    assert_eq!(&canceled[..5], b"EERN\x04");
    let mut invalid = canceled.clone();
    invalid[10] = 2;
    assert_eq!(OfflineRound::restore(&mut roster(0.5), &invalid).err(), Some("invalid round timer flags"));
    // Version 3 carried the pending exit but omitted timer flags. Its ordinary
    // timers have already been shifted, so recovery only needs to mark entries.
    let mut legacy = canceled.clone();
    legacy[4] = 3;
    let count = u32::from_le_bytes(canceled[6..10].try_into().unwrap()) as usize;
    legacy.drain(5..10 + count);
    let mut older = roster(0.5);
    let past = OfflineRound::restore(&mut older, &legacy).unwrap();
    assert_eq!(past.checkpoint(&mut older).unwrap(), canceled);
    let (resume, mut resumed) = restore(&canceled);
    resume.inspect(|world| {
        let m = world.scenario().manager(resumed.victory.manager).unwrap();
        assert!(m.fields.mIsEndingCinematic);
        assert!(!m.timed.entries.is_empty());
        assert!(m.timed.entries.iter().all(|entry| entry.mHasRun));
    });
    for _ in 0..7 {
        assert_eq!(resume.update(|sim_world| resumed.run(&resume, sim_world)), Ok(0));
        assert_eq!(resumed.time_of_day, 0.);
    }
    assert_eq!(resume.update(|sim_world| resumed.run(&resume, sim_world)), Ok(0));
    assert_eq!(resumed.time_of_day, 0.25);
}

#[test]
fn partially_consumed_duplicate_timers_keep_their_queue_positions() {
    let mut world = World::new();
    let manager = new_offline_manager(world.scenario_mut());
    let round = OfflineRound {
        victory: OfflineVictory { manager, enabled: false, cinematic: false, scenario: true, local: None, wonders: 0 },
        difficulty: 1,
        time_of_day: 0.,
        speed: 1.,
    };
    let timers = &mut world.scenario_mut().manager_mut(manager).unwrap().timed;
    timers.add(0, 500, false);
    timers.add(0, 500, false);
    timers.entries[0].mHasRun = true;
    let expected = timers.entries.clone();
    let bytes = round.checkpoint(&mut world).unwrap();
    // Keep a valid inner manager but truncate the supplement to one flag.
    let mut invalid = bytes.clone();
    invalid[6..10].copy_from_slice(&1u32.to_le_bytes());
    invalid.remove(11);
    let mut dest = World::new();
    assert_eq!(OfflineRound::restore(&mut dest, &invalid).err(), Some("invalid round timer count"));
    let copy = OfflineRound::restore(&mut dest, &bytes).unwrap();
    assert_eq!(dest.scenario().manager(copy.victory.manager).unwrap().timed.entries, expected);
    assert_eq!(copy.checkpoint(&mut dest).unwrap(), bytes);
}
