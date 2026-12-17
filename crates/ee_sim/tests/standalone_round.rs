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
