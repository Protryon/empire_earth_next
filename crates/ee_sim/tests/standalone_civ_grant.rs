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
    assert!(choice.accept(&session, slot, rules).is_none());
    session.update(|world| {
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = 2;
        player.civilization.mAvailablePoints = 8;
        world.set_player(slot, player);
    });
    let purchase = choice.accept(&session, slot, rules).unwrap();
    assert!(purchase.capture().is_none());
    purchase.finish();
    assert!(choice.accept(&session, slot, rules).is_none());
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
