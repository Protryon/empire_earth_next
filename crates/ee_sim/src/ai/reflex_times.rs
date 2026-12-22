//! The militia and naval-flight timers are per game and player slot. A
//! resource or script callback can inspect the world, so only update a
//! timestamp here. An issued order always runs after this operation.

#[derive(Debug)]
pub(crate) struct ReflexTimes {
    militia: [u32; 64],
    naval: [u32; 64],
}

impl Default for ReflexTimes {
    fn default() -> Self {
        Self { militia: [0; 64], naval: [0; 64] }
    }
}

impl ReflexTimes {
    pub(super) fn too_soon(&mut self, player: u32, militia: bool, now: u32, ms: u32) -> bool {
        let stamps = if militia { &mut self.militia } else { &mut self.naval };
        let last = &mut stamps[player.min(63) as usize];
        // Rejections do not extend the interval. A clock rewind or wrap
        // starts a fresh interval, including after a saved game load.
        if *last != 0 && now >= *last && now - *last < ms {
            return true;
        }
        *last = now;
        false
    }
}

#[cfg(test)]
mod tests {
    use crate::World;

    #[test]
    fn each_game_and_action_has_its_own_clock() {
        let mut a = World::new();
        let mut b = World::new();
        assert!(!a.reflexes.too_soon(3, true, 5000, 4000));
        assert!(a.reflexes.too_soon(3, true, 8999, 4000));
        assert!(!a.reflexes.too_soon(3, false, 8999, 4000));
        assert!(!b.reflexes.too_soon(3, true, 8999, 4000));
        assert!(!a.reflexes.too_soon(3, true, 9000, 4000));
        a.reflexes = Default::default();
        assert!(!a.reflexes.too_soon(3, true, 9001, 4000));
        assert!(!a.reflexes.too_soon(3, false, 9001, 4000));
        assert!(b.reflexes.too_soon(3, true, 9001, 4000));
    }

    #[test]
    fn last_slot_and_zero_and_rewinding_clocks() {
        let mut world = World::new();
        let mut try_at = |id, time| world.reflexes.too_soon(id, false, time, 4000);
        assert!(!try_at(63, 0));
        assert!(!try_at(64, 1));
        assert!(try_at(63, 2));
        assert!(!try_at(62, 2));
        assert!(!try_at(64, u32::MAX));
        assert!(!try_at(63, 2));
        assert!(try_at(63, 3));
    }
}
