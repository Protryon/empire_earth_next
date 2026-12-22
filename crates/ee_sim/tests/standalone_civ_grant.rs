//! The same accepted-choice path as multiplayer without the game adapter.
use ee_sim::ids::PlayerId;
use ee_sim::tech::{civ_file::Civilization, civ_session::GrantRules};
use ee_sim::world::{game_hooks::WorldStore, Player};

#[test]
fn approved_choices_complete_even_without_a_class_database_or_file_capture() {
    let session = WorldStore::default();
    let slot = PlayerId::new(2).unwrap();
    let rules = GrantRules { can_buy: true, allow_custom: true, local: Some(slot) };
    let choice = Civilization { name: b"Local".to_vec(), upgrades: vec![1, 2] };
    assert!(session.update(|sim_world| choice.accept(&session, slot, rules, sim_world).is_none()));
    session.update(|world| {
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = 2;
        player.civilization.mAvailablePoints = 8;
        world.set_player(slot, player);
    });
    let purchase = session.update(|sim_world| choice.accept(&session, slot, rules, sim_world).unwrap());
    assert!(purchase.capture().is_none());
    session.update(|sim_world| purchase.finish(sim_world));
    assert!(session.update(|sim_world| choice.accept(&session, slot, rules, sim_world).is_none()));
    session.inspect(|world| {
        let p = world.player(slot).unwrap();
        assert!(p.saved.mCivUpgradesPurchased);
        assert!(!p.saved.mCivilizationLocked && !p.saved.mCivilizationChosen);
        assert_eq!(p.civilization.mName.bytes_vec(), b"Local");
        // An unavailable effect does not reject a committed item or skip its successor.
        assert_eq!(p.civilization.mPurchasedUpgrades.as_slice(), &[1, 2]);
        assert_eq!(p.civilization.mAvailablePoints, 8);
    });
}

#[test]
fn server_validates_without_spending_and_finishes_denial_after_chat() {
    use ee_sim::tech::civ_file::{RequestOptions, RequestRules, UpgradeRequest};
    let session = WorldStore::default();
    let seat = PlayerId::new(2).unwrap();
    let player = session.update(|world| {
        let mut player = Box::new(Player::new());
        player.names.mName = ee_sim::wide_text::WideText::from_bytes(b"remote");
        player.rts.mPlayerID = 2;
        player.civilization.mAvailablePoints = 8;
        world.set_player(seat, player);
        world.player_handle(seat)
    });
    let rules = RequestRules {
        game: Some(RequestOptions { allow_custom: true, scenario: false }),
        lobby_custom: true,
        editor: false,
    };
    let choice = Civilization { name: b"Test".to_vec(), upgrades: vec![1, 2] };
    let validate = || {
        session.inspect(|world| {
            UpgradeRequest { name: &choice.name, upgrades: &choice.upgrades }.validate(world, player, player, rules)
        })
    };
    session.update(|world| world.restore_gameplay_seed(123));
    assert_eq!(validate().ok(), Some(0));
    session.inspect(|world| {
        let civ = &world.player(seat).unwrap().civilization;
        assert_eq!(civ.mAvailablePoints, 8);
        assert!(civ.mPurchasedUpgrades.as_slice().is_empty());
    });
    session.update(|sim_world| {
        choice
            .accept(&session, seat, GrantRules { can_buy: true, allow_custom: true, local: Some(seat) }, sim_world)
            .unwrap()
            .finish(sim_world)
    });
    let refusal = validate().unwrap_err();
    assert_eq!(session.inspect(|world| world.gameplay_seed()), 123);
    // Reentrant delivery can rename a player and draw from the stream.
    session.update(|world| world.player_mut(seat).unwrap().names.mName.assign_bytes(b"renamed"));
    session.update(|world| world.draw_int(1, 5));
    assert_eq!(refusal.requester, b"remote");
    assert_eq!(refusal.local, b"remote");
    session.update(|sim_world| refusal.finish(&session, sim_world));
    let mut expected = ee_base::random::URandom::new(123);
    expected.generate_int(1, 5);
    expected.generate_int(0, 1);
    assert_eq!(session.inspect(|world| world.gameplay_seed()), expected.seed);
}
