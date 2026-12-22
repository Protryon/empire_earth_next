//! What the World's owner shows to threads without the World: the clock and a few settings, for display only.
//!
//! Each World edit of the session leaves a copy when it ends. A reader sees the last finished edit, so its value can
//! be older than the World's. Anything that goes into a network message, a save or the simulation reads the World.

use std::sync::Mutex;

use super::records::{world_rts, PhysicsStatus};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Status {
    pub physics: PhysicsStatus,
    pub game_speed: f32,
    /// The world has a map: a game, or the editor.
    pub has_map: bool,
}

impl Status {
    fn of(world: &ee_sim::World) -> Self {
        let rts = world_rts(&world.shared);
        Self { physics: PhysicsStatus::of(world), game_speed: rts.mGameSpeed, has_map: rts.mMap != 0 }
    }
}

/// The session's latest copy. The lock guards only the copy.
#[derive(Debug, Default)]
pub(crate) struct Published(Mutex<Status>);

impl Published {
    /// A World edit ended.
    pub(crate) fn note(&self, world: &ee_sim::World) {
        let status = Status::of(world);
        *self.0.lock().unwrap() = status;
    }
    pub(crate) fn latest(&self) -> Status {
        *self.0.lock().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamecpp::records::with_world_rts_mut;
    use std::panic::Location;

    #[test]
    fn readers_see_the_last_finished_edit() {
        let cell = crate::sim_world::WorldCell::isolated();
        cell.update(Location::caller(), |world| {
            world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
                mGameTime: 80,
                mNumTicksDone: 2,
                ..Default::default()
            });
            with_world_rts_mut(&world.shared, |r| (r.mGameSpeed, r.mMap) = (1.5, 7));
            // another thread does not wait for this edit
            let seen = std::thread::scope(|threads| threads.spawn(|| cell.status.latest()).join().unwrap());
            assert_eq!(seen, Status::default());
        });
        let seen = cell.status.latest();
        assert_eq!((seen.physics.game_ms, seen.physics.ticks, seen.game_speed, seen.has_map), (80, 2, 1.5, true));
    }
}
