//! When a computer player last raised its militia and last fled from ships, by the game's clock. Part of its strategy,
//! so a loaded game holds the intervals the saved one had.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReflexTimes {
    pub militia: u32,
    pub naval: u32,
}

impl ReflexTimes {
    pub(super) fn too_soon(&mut self, militia: bool, now: u32, ms: u32) -> bool {
        let last = if militia { &mut self.militia } else { &mut self.naval };
        // Rejections do not extend the interval. A clock rewind or wrap
        // starts a fresh interval.
        if *last != 0 && now >= *last && now - *last < ms {
            return true;
        }
        *last = now;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_action_has_its_own_clock() {
        let mut a = ReflexTimes::default();
        assert!(!a.too_soon(true, 5000, 4000));
        assert!(a.too_soon(true, 8999, 4000));
        assert!(!a.too_soon(false, 8999, 4000));
        assert!(!a.too_soon(true, 9000, 4000));
        assert_eq!(a, ReflexTimes { militia: 9000, naval: 8999 });
    }

    #[test]
    fn zero_and_rewinding_clocks() {
        let mut times = ReflexTimes::default();
        let mut try_at = |time| times.too_soon(false, time, 4000);
        assert!(!try_at(0));
        assert!(!try_at(2));
        assert!(try_at(3));
        assert!(!try_at(u32::MAX));
        assert!(!try_at(2));
        assert!(try_at(3));
    }
}
