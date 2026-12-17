//! Resolve results with owned seats and clock, without publishing a game header.
use ee_sim::{
    app::teams_ffi,
    ids::PlayerId,
    units::{game_over::OfflineVictory, player_kind::EeUnitsPlayerKindTag},
    world::{view::WorldView, Player},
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
        world.shared.clock.update(|clock| clock.mGameTime = 42_000);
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
    world.shared.defeat_guard.configure(true);
    let local = rules.local.unwrap();
    assert!(!rules.player_result(&mut world, local, false));
    assert_eq!(world.shared.defeat_guard.hits(), 2);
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
