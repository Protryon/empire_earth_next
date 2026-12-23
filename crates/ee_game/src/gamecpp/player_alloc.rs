//! Game-side player resources. Build the strings, civilization and alerts before
//! handing the player to the simulation. Recover the allocation on deletion
//! before shutting down the alerts and freeing the civilization.

use super::P;
use ee_sim::ids::{PlayerHandle, PlayerKey};

pub use ee_sim::units::player_body::NewKind;

use ee_sim::units::player_body::game::{Construction, PlayerRetirement};
use std::ops::ControlFlow::{Break, Continue};

fn construct(
    owner: &crate::sim_world::WorldCell,
    mut step: Construction,
    sim_world: &mut ee_sim::World,
) -> PlayerHandle {
    loop {
        step = match step.advance(sim_world) {
            Break(player) => return player.report(),
            Continue(pause) => pause.resume(owner, sim_world),
        };
    }
}

fn retire(
    owner: &crate::sim_world::WorldCell,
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

pub(crate) fn reset_scripts(
    owner: &crate::sim_world::WorldCell,
    player: ee_sim::ai::CpHandle,
    sim_world: &mut ee_sim::World,
) {
    drop(retire(owner, PlayerRetirement::reset_scripts(player.player_handle()), sim_world));
}

#[cfg(not(test))]
mod game {
    use super::{NewKind, PlayerHandle, PlayerKey, P};
    use ee_sim::world::player::Player;

    /// A new player: `name` (a `UWideString*`, 0 for the unnamed constructor) and `id`.
    pub fn new(
        owner: &crate::sim_world::WorldCell,
        kind: NewKind,
        name: P,
        id: u32,
        sim_world: &mut ee_sim::World,
    ) -> PlayerHandle {
        let mut player = Box::new(Player::new());
        // RTSPlayer::Reset starts with empty lists, zero counters and no lobby slot.
        player.rts.mSlot = 0xff;
        use ee_sim::units::player_objects::CivilizationFile;
        use ee_sim::wide_text::WideText;
        player.names.mName = WideText::new();
        player.names.mCivilizationFile = CivilizationFile::allocated();
        player.names.mHumanName = WideText::new();
        crate::civilization::ee_gamecpp_civ_init(&mut player.civilization);
        player.statistics.mName = WideText::new();
        if name != 0 {
            player.names.mName.assign_bytes(&crate::gamecpp::wstr::bytes(name));
            player.rts.mPlayerID = id;
            player.rts.mSaveVisMap = id != 0;
        }
        super::construct(owner, super::Construction::new(player, kind, name != 0), sim_world)
    }

    /// `EEPlayer::Delete`: tears down computer-player state (if any), runs the destructor body, detaches from
    /// `World`, releases owned member resources and drops the `Box<Player>`.
    pub fn delete(owner: &crate::sim_world::WorldCell, player: impl PlayerKey, sim_world: &mut ee_sim::World) {
        let Some(player) = player.key() else { return };
        let Some(mut pl) = super::retire(owner, super::PlayerRetirement::destroy(player), sim_world) else {
            return;
        };
        ee_sim::units::player_civ::ee_civ_free(&mut pl.civilization);
    }
}

#[cfg(not(test))]
pub use game::{delete, new};

/// The tests run no C++: a call is a bug of the test.
#[cfg(test)]
pub fn new(
    _: &crate::sim_world::WorldCell,
    kind: NewKind,
    _: P,
    _: u32,
    _sim_world: &mut ee_sim::World,
) -> PlayerHandle {
    panic!("no players in the tests ({kind:?})")
}
#[cfg(test)]
pub fn delete(_: &crate::sim_world::WorldCell, _: impl PlayerKey, _sim_world: &mut ee_sim::World) {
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
        let tree = p.objects.mTechnologies.unwrap();
        assert_eq!(world.tech().tree_fields(tree).mPlayer.raw(), player.raw());
    });
    let released = retire(&owner, PlayerRetirement::destroy(player), sim_world).unwrap();
    assert_eq!(released.handle(), player);
    ({
        let world = &*sim_world;
        assert!(world.player_by_handle(player).is_none())
    });
}
