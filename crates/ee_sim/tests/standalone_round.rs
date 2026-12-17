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
