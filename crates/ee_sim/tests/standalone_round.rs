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
