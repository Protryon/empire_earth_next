//! Lockstep checksum. The normal network check (flag 1) runs in a single
//! shared borrow. Diagnostic checks can invoke live goals and move the map
//! cursor, so sample their successors only after each operation returns.

use crate::World;

pub struct SyncChecksum {
    sum: u32,
    flags: u32,
    unit: u64,
}

impl SyncChecksum {
    pub fn begin(world: &World, flags: u32) -> Self {
        let (sum, head) = world.checksum_inputs(flags);
        Self { sum, flags, unit: head as u64 }
    }

    /// The unit store has already supplied the first two contributions.
    pub fn pending_unit(&self) -> Option<(u64, u32)> {
        (self.unit != 0).then_some((self.unit, self.flags & !3))
    }

    pub fn unit_completed(&mut self, world: &World, contribution: u32) {
        self.sum = self.sum.wrapping_add(contribution);
        self.unit = world.units().get_by_handle(self.unit).and_then(|u| u.tile_node).map_or(0, |link| link.next as u64);
    }

    /// Read the final roster, tick and random stream after any goal callbacks.
    pub fn finish_units(self, world: &World, processed: u32) -> ChecksumParts {
        assert_eq!(self.unit, 0, "unfinished checksum traversal");
        let mut sum = self.sum;
        if self.flags & (0x200 | 0x40) != 0 {
            if let Some(view) = crate::world::WorldView::from_world(world) {
                let players = view.published_players().map(|p| p.handle());
                sum = sum.wrapping_add(super::group_obj::PlayerGroups::sync_checksum(world, players, self.flags));
            }
        }
        sum = sum
            .wrapping_add(world.shared.clock.saved().mCurrentTick as u32)
            .wrapping_add(world.shared.random.seed())
            .wrapping_add(processed)
            .wrapping_add(crate::ai::checksum(world));
        ChecksumParts { sum, flags: self.flags }
    }
}

/// Map sampling updates the map cursor. Continent state must be read after
/// that update and before accessing the live calamity list.
pub struct ChecksumParts {
    sum: u32,
    flags: u32,
}

impl ChecksumParts {
    pub fn includes_map(&self) -> bool {
        self.flags & 4 != 0
    }
    pub fn includes_continents(&self) -> bool {
        self.flags & 0x100 != 0
    }
    pub fn includes_calamities(&self) -> bool {
        self.flags & 0x10 != 0
    }
    pub fn finish(self, map: u32, continents: u32, calamities: u32) -> u32 {
        self.sum.wrapping_add(map).wrapping_add(continents).wrapping_add(calamities)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_checks_are_session_local_and_do_not_advance_the_random_stream() {
        let world = World::new();
        let other = World::new();
        world.shared.clock.update(|clock| clock.mCurrentTick = 7);
        world.shared.random.set_seed(u32::MAX);
        other.shared.random.set_seed(19);
        let check = || SyncChecksum::begin(&world, 1).finish_units(&world, 5).finish(0, 0, 0);
        assert_eq!(check(), 11);
        other.shared.random.generate();
        assert_eq!(check(), 11);
        assert_eq!(world.shared.random.seed(), u32::MAX);
    }

    #[test]
    fn unit_callback_changes_the_following_link_and_final_seed() {
        let mut world = World::new();
        let (id, first) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let (_, next) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        world.units_mut().chain_first = Some(id);
        let mut check = SyncChecksum::begin(&world, 0x13f);
        assert_eq!(check.pending_unit(), Some((first, 0x13c)));
        world.units_mut().get_mut(id).unwrap().tile_node =
            Some(crate::world::unit::RtsUnitLink { next: next as usize, prev: 0 });
        check.unit_completed(&world, u32::MAX);
        assert_eq!(check.pending_unit(), Some((next, 0x13c)));
        world.shared.random.set_seed(7);
        check.unit_completed(&world, 1);
        assert_eq!(check.pending_unit(), None);
        let parts = check.finish_units(&world, 3);
        assert!(parts.includes_map() && parts.includes_continents() && parts.includes_calamities());
        assert_eq!(parts.finish(1, 2, 3), 16);
    }
}
