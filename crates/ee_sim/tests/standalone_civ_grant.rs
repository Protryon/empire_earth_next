//! The same accepted-choice path as multiplayer without the game adapter.
use ee_sim::ids::{CivUpgrade, PlayerId};
use ee_sim::tech::{civ_file::Civilization, civ_session::GrantRules};
use ee_sim::world::{game_hooks::WorldStore, Player};

#[test]
fn approved_choices_complete_even_without_a_class_database_or_file_capture() {
    let session = WorldStore::default();
    let slot = PlayerId::new(2).unwrap();
    let rules = GrantRules { can_buy: true, allow_custom: true, local: Some(slot) };
    let choice =
        Civilization { name: b"Local".to_vec(), upgrades: [1, 2].map(|level| CivUpgrade::new(0, level)).to_vec() };
    assert!(session.update(|sim_world| choice.accept(&session, slot, rules, sim_world).is_none()));
    session.update(|world| {
        let mut player = Box::new(Player::new());
        player.rts.player_id = PlayerId::new(2).unwrap();
        player.civilization.available_points = 8;
        world.set_player(slot, player);
    });
    let purchase = session.update(|sim_world| choice.accept(&session, slot, rules, sim_world).unwrap());
    assert!(purchase.capture().is_none());
    session.update(|sim_world| purchase.finish(sim_world));
    assert!(session.update(|sim_world| choice.accept(&session, slot, rules, sim_world).is_none()));
    session.inspect(|world| {
        let p = world.player(slot).unwrap();
        assert!(p.saved.civ_upgrades_purchased);
        assert!(!p.saved.civilization_locked && !p.saved.civilization_chosen);
        assert_eq!(p.civilization.name.bytes_vec(), b"Local");
        // An unavailable effect does not reject a committed item or skip its successor.
        assert_eq!(p.civilization.purchased_upgrades.as_slice(), &[1, 2].map(|level| CivUpgrade::new(0, level)));
        assert_eq!(p.civilization.available_points, 8);
    });
}

#[test]
fn server_validates_without_spending_and_finishes_denial_after_chat() {
    use ee_sim::tech::civ_file::{RequestOptions, RequestRules, UpgradeRequest};
    let session = WorldStore::default();
    let seat = PlayerId::new(2).unwrap();
    let player = session.update(|world| {
        let mut player = Box::new(Player::new());
        player.names.name = ee_sim::wide_text::WideText::from_bytes(b"remote");
        player.rts.player_id = PlayerId::new(2).unwrap();
        player.civilization.available_points = 8;
        world.set_player(seat, player);
        world.player_key(seat)
    });
    let rules = RequestRules {
        game: Some(RequestOptions { allow_custom: true, scenario: false }),
        lobby_custom: true,
        editor: false,
    };
    let choice =
        Civilization { name: b"Test".to_vec(), upgrades: [1, 2].map(|level| CivUpgrade::new(0, level)).to_vec() };
    let validate = || {
        session.inspect(|world| {
            UpgradeRequest { name: &choice.name, upgrades: &choice.upgrades }.validate(world, player, player, rules)
        })
    };
    session.update(|world| world.restore_gameplay_seed(123));
    assert_eq!(validate().ok(), Some(0));
    session.inspect(|world| {
        let civ = &world.player(seat).unwrap().civilization;
        assert_eq!(civ.available_points, 8);
        assert!(civ.purchased_upgrades.as_slice().is_empty());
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
    session.update(|world| world.player_mut(seat).unwrap().names.name.assign_bytes(b"renamed"));
    session.update(|world| world.draw_int(1, 5));
    assert_eq!(refusal.requester, b"remote");
    assert_eq!(refusal.local, b"remote");
    session.update(|sim_world| refusal.finish(&session, sim_world));
    let mut expected = ee_base::random::URandom::new(123);
    expected.generate_int(1, 5);
    expected.generate_int(0, 1);
    assert_eq!(session.inspect(|world| world.gameplay_seed()), expected.seed);
}
