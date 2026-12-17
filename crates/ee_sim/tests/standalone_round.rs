use ee_sim::{
    ids::PlayerId,
    scenario::{round::OfflineRound, stream::new_offline_manager},
    units::game_over::OfflineVictory,
    world::Player,
    World,
};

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
    use std::sync::Arc;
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
    let store = Arc::new(WorldStore::new(world));
    let mut server = Server::default();
    let batch = Batch {
        header: TickHeader { inputs: 0, ticks: 0, speed_divisor: 1 },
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
        world.shared.clock.set_standalone_rate(2, speed);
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
    assert_eq!(round.run(&owner), Ok(0));
    assert!(round.victory.cinematic);
    assert_eq!(round.speed, 0.5);
    assert_eq!(round.time_of_day, 0.);
    let image = owner.update(|world| {
        let outputs = world.take_outputs().unwrap();
        assert!(outputs.contains(&Output::ScenarioCamera(ScenarioCamera::Save(manager))));
        assert!(outputs.contains(&Output::Cinematic(CinematicCue::Letterbox { enabled: true, duration_ms: 3000 })));
        assert_eq!(world.shared.clock.saved().mTickSeconds, 0.25);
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
        assert_eq!(round.run(owner), Ok(0));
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
    ee_sim::scenario::effect::apply_offline(&restored, &mut copy.victory, change, true, &mut copy.time_of_day).unwrap();
    let immediate = restored.update(|world| copy.checkpoint(world).unwrap());
    let mut snapshot = roster(0.2);
    assert_eq!(OfflineRound::restore(&mut snapshot, &immediate).unwrap().speed, 0.2);
    let pending = step(&owner, &mut round);
    assert_eq!(step(&restored, &mut copy), pending);
    let mut resumed = roster(0.2);
    let mut ending = OfflineRound::restore(&mut resumed, &pending).unwrap();
    let restored = WorldStore::new(resumed);
    for (owner, round) in [(&owner, &mut round), (&restored, &mut ending)] {
        assert_eq!(round.run(owner), Ok(0));
        assert!(!round.victory.cinematic);
        assert_eq!(round.speed, 1.);
        assert_eq!(owner.shared().clock.saved().mTickSeconds, 0.5);
        assert_eq!(owner.inspect(|world| world.scenario().manager(round.victory.manager).unwrap().fields.mTime), 1500.);
        for _ in 0..5 {
            assert_eq!(round.run(owner), Ok(0));
        }
        assert_eq!(round.time_of_day, 0.125);
    }
}
