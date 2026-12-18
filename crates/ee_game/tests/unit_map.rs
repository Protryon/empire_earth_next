//! Random map generation owns a map before the RTS world starts the game.
use ee_game::gamecpp::records::{with_world_rts_mut, world_rts};
use ee_sim::units::{uu::UuHost, uu_host::Session};
use ee_sim::world::Map;

#[test]
fn unit_creation_sees_only_the_map_published_to_rts() {
    let (owner, _session) = ee_game::init_with_owner(|_| {});
    let mut game = Session(owner);
    owner.command(|sim_world| {
        assert!(world_rts(&sim_world.shared).mMap.is_null());
        let first = sim_world.install_map(Box::new(Map::new(1.0)));
        // LevelGround must leave the terrain alone while the generator owns it.
        let generating = game.map(sim_world);
        with_world_rts_mut(&sim_world.shared, |r| r.mMap = std::ptr::with_exposed_provenance_mut(first as usize));
        let playing = game.map(sim_world);

        // Installing the next map does not switch the running game to it.
        let second = sim_world.install_map(Box::new(Map::new(1.0)));
        let preparing_next = game.map(sim_world);
        with_world_rts_mut(&sim_world.shared, |r| r.mMap = std::ptr::null_mut());
        {
            sim_world.remove_map(second).unwrap();
            sim_world.remove_map(first).unwrap();
        };

        assert_eq!(generating, 0);
        assert_eq!(playing, first);
        assert_eq!(preparing_next, first);
    });
}
