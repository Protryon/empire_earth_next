//! Exercise the production upgrade driver without a game or media consumer.
use ee_sim::ids::PlayerId;
use ee_sim::tech::node_media::NodeMedia;
use ee_sim::world::{game_hooks::WorldStore, Player, UnitClassUpgrade};

#[test]
fn node_load_and_unload_balance_both_class_references_without_a_sink() {
    let store = WorldStore::default();
    let (player, node, key) = store.update(|world| {
        let key = world.register_upgrade(UnitClassUpgrade::new(None));
        let id = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.objects.upgrades = vec![0, key];
        world.set_player(id, player);
        let tech = world.tech_mut();
        let node = tech.new_node(false);
        let data = tech.new_data();
        tech.fields_mut(node).mData = Some(data);
        let fields = &mut tech.data_mut(data).unwrap().fields;
        fields.mMakesUnit = true;
        fields.mUnitClass = 1;
        (world.player_handle(id) as usize, node, key)
    });
    for (load, count) in [(true, 1), (true, 2), (false, 1), (false, 0)] {
        let media = store.inspect(|world| NodeMedia::read(world.tech(), node));
        store.update(|sim_world| media.apply(&store, player, load, sim_world));
        store.update(|world| {
            let fields = &world.upgrade(key).unwrap().fields;
            assert_eq!((fields.mMediaCount, fields.mButtonLoadCount), (count, count));
            assert!(world.take_outputs().is_none());
        });
    }
}
