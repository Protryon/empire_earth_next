//! Game-side player resources. Build the strings, civilization and alerts before
//! handing the player to the simulation. Recover the allocation on deletion
//! before shutting down the alerts and freeing the civilization.

use ee_sim::ids::{PlayerHandle, PlayerId, PlayerKey};

pub use ee_sim::units::player_body::NewKind;

use ee_sim::units::player_body::game::{Construction, PlayerRetirement};
use ee_sim::world::game_hooks::GameWorld;
use std::ops::ControlFlow::{Break, Continue};

fn construct(owner: &dyn GameWorld, mut step: Construction, sim_world: &mut ee_sim::World) -> PlayerHandle {
    loop {
        step = match step.advance(sim_world) {
            Break(player) => return player.report(),
            Continue(pause) => pause.resume(owner, sim_world),
        };
    }
}

fn retire(
    owner: &dyn GameWorld,
    mut step: PlayerRetirement,
    sim_world: &mut ee_sim::World,
) -> Option<Box<ee_sim::world::Player>> {
    loop {
        step = match step.advance(sim_world) {
            Break(player) => return player,
            Continue(pause) => pause.resume(owner, sim_world)?,
        };
    }
}

pub(crate) fn reset_scripts(owner: &dyn GameWorld, player: ee_sim::ai::CpHandle, sim_world: &mut ee_sim::World) {
    drop(retire(owner, PlayerRetirement::reset_scripts(player.player_handle()), sim_world));
}

#[cfg(not(test))]
mod game {
    use super::{GameWorld, NewKind, PlayerHandle, PlayerId, PlayerKey};
    use ee_sim::world::player::Player;

    /// A new player, with a name and an id or without either.
    pub fn new(
        owner: &dyn GameWorld,
        kind: NewKind,
        named: Option<(&[u8], PlayerId)>,
        sim_world: &mut ee_sim::World,
    ) -> PlayerHandle {
        let mut player = Box::new(Player::new());
        // RTSPlayer::Reset starts with empty lists, zero counters and no lobby slot.
        player.rts.slot = 0xff;
        use ee_sim::units::player_objects::CivilizationFile;
        use ee_sim::wide_text::WideText;
        player.names.name = WideText::new();
        player.names.civilization_file = CivilizationFile::allocated();
        player.names.human_name = WideText::new();
        crate::civilization::civ_init(&mut player.civilization);
        player.statistics.name = WideText::new();
        if let Some((name, id)) = named {
            player.names.name.assign_bytes(name);
            player.rts.player_id = id;
            player.rts.save_vis_map = id != PlayerId::GAIA;
        }
        super::construct(owner, super::Construction::new(player, kind, named.is_some()), sim_world)
    }

    /// `EEPlayer::Delete`: tears down computer-player state (if any), runs the destructor body, detaches from
    /// `World`, releases owned member resources and drops the `Box<Player>`.
    pub fn delete(owner: &dyn GameWorld, player: impl PlayerKey, sim_world: &mut ee_sim::World) {
        let Some(player) = player.key() else { return };
        let Some(mut pl) = super::retire(owner, super::PlayerRetirement::destroy(player), sim_world) else {
            return;
        };
        ee_sim::units::player_civ::civ_free(&mut pl.civilization);
    }
}

#[cfg(not(test))]
pub use game::{delete, new};

/// The tests run no C++: a call is a bug of the test.
#[cfg(test)]
pub fn new(
    _: &dyn GameWorld,
    kind: NewKind,
    _: Option<(&[u8], PlayerId)>,
    _sim_world: &mut ee_sim::World,
) -> PlayerHandle {
    panic!("no players in the tests ({kind:?})")
}
#[cfg(test)]
pub fn delete(_: &dyn GameWorld, _: impl PlayerKey, _sim_world: &mut ee_sim::World) {
    panic!("no players in the tests")
}

#[test]
fn script_reset_keeps_the_staged_player_and_controller_registered() {
    let sim_world = &mut ee_sim::World::new();
    let owner = crate::sim_world::WorldCell::isolated();
    let player = {
        let world = &mut *sim_world;
        world.register_unplaced_player(Box::new(ee_sim::world::Player::new_computer()))
    };
    let cp = ee_sim::ai::CpHandle::resolve(sim_world, player).unwrap();
    reset_scripts(&owner, cp, sim_world);
    ({
        let world = &*sim_world;
        assert!(world.player_by_handle(player).unwrap().computer().is_some())
    });
    let removed = sim_world.register_unplaced_player(Box::new(ee_sim::world::Player::new()));
    drop(sim_world.take_player_by_addr(removed).unwrap());
    assert!(retire(&owner, PlayerRetirement::destroy(removed), sim_world).is_none());
}

#[test]
fn create_and_destroy_publish_the_same_allocation() {
    let sim_world = &mut ee_sim::World::new();
    let owner = crate::sim_world::WorldCell::isolated();
    let player =
        construct(&owner, Construction::new(Box::new(ee_sim::world::Player::new()), NewKind::Human, true), sim_world);
    ({
        let world = &*sim_world;
        let p = world.player_by_handle(player).unwrap();
        assert!(p.is_human());
        let tree = p.objects.technologies.unwrap();
        assert_eq!(world.tech().tree_fields(tree).player, Some(player));
    });
    let released = retire(&owner, PlayerRetirement::destroy(player), sim_world).unwrap();
    assert_eq!(released.handle(), player);
    ({
        let world = &*sim_world;
        assert!(world.player_by_handle(player).is_none())
    });
}
