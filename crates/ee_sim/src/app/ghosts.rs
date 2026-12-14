//! EEWorld's ghost units (game core lane, round 15; was the C++'s `EEWorld::mGhostUnits`, a
//! `std::vector<EEGhostUnit*>` at +0x9c0 whose standard-library size moved every later member of the world): the
//! placement ghosts of the build gate and the scenario editor, in the order they were added. The ghosts are the
//! world's (`World::ghost`); the list holds their ids. The ghosts' own lock (`mGhostUnitsLock`) stays the callers'
//! to hold around a walk, as before; world borrows end before media callbacks.

use crate::ids::GhostId;
use crate::world::game_hooks::{with_world, with_world_mut};

/// [`count`] operating directly on `w`.
pub fn count_in(w: &crate::World) -> usize {
    w.app_ghosts.len()
}

/// The number of ghosts (`EEWorld::GetNumGhostUnits`).
pub fn count() -> usize {
    status().0
}

/// Snapshot the draw flag and bounds under the same borrow.
pub fn status() -> (usize, bool) {
    with_world(|w| (count_in(w), w.ghost_units_changed))
}

/// Updates the draw flag separately from list membership, as in ghost placement.
pub fn set_changed(changed: bool) {
    with_world_mut(|w| w.ghost_units_changed = changed);
}

/// [`at`] operating directly on `w`.
pub fn at_in(w: &crate::World, i: usize) -> Option<GhostId> {
    w.app_ghosts.get(i).copied()
}

/// The ghost `i` (`mGhostUnits[i]`), None past the end.
pub fn at(i: usize) -> Option<GhostId> {
    with_world(|w| at_in(w, i))
}

/// `mGhostUnits.size()`.
pub fn ee_app_ghost_count() -> usize {
    count()
}

/// [`push`] operating directly on `w`.
pub fn push_in(w: &mut crate::World, ghost: GhostId) {
    w.app_ghosts.push(ghost);
}

/// `mGhostUnits.push_back(ghost)` (EEWorld::AddGhostUnit).
pub fn push(ghost: GhostId) {
    with_world_mut(|w| push_in(w, ghost));
}

/// Take the last placement ghost, including a stale entry.
pub fn pop_in(w: &mut crate::World) -> Option<GhostId> {
    w.app_ghosts.pop()
}

// Finish the previous destruction and validate the next generation in one borrow.
// A destructor can reenter, remove a ghost, or append another one.
fn next_live(w: &mut crate::World, destroyed: Option<GhostId>) -> Option<GhostId> {
    if let Some(id) = destroyed {
        w.remove_ghost(id);
    }
    while let Some(id) = pop_in(w) {
        if w.ghost(id).is_some() {
            return Some(id);
        }
    }
    None
}

/// Clear placement ghosts in reverse order. The count check precedes the
/// recursive lock, and each removal releases its world borrow before callbacks.
/// A hostless fixture only drops the list, without invoking game media operations.
pub fn clear() {
    if count() == 0 {
        return;
    }
    let _guard = crate::world::game_hooks::shared().ghost_units.lock();
    let mut destroyed = None;
    while let Some(ghost) = with_world_mut(|w| next_live(w, destroyed.take())) {
        #[cfg(not(test))]
        if crate::world::game_hooks::is_installed() {
            crate::units::ghost_more::destroy(&mut crate::units::ghost_body::game::Game::default(), ghost.to_raw());
            destroyed = Some(ghost);
        }
        #[cfg(test)]
        let _ = ghost;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ghost_sections_belong_to_individual_worlds_and_allow_reentrant_clears() {
        use crate::world::game_hooks::{shared, WorldAccess};
        let first = shared();
        let other = WorldAccess::new(crate::World::new());
        let _guard = first.ghost_units.lock();
        assert!(std::sync::Arc::ptr_eq(&first.ghost_units, &shared().ghost_units));
        assert!(!std::sync::Arc::ptr_eq(&first.ghost_units, &other.shared().ghost_units));
        push(GhostId::from_parts(1, 1));
        clear();
        assert_eq!(count(), 0);
    }

    #[test]
    fn destruction_skips_stale_ids_and_visits_a_reentrant_placement_first() {
        let mut w = crate::World::new();
        let first = w.register_ghost(Default::default());
        let last = w.register_ghost(Default::default());
        push_in(&mut w, first);
        push_in(&mut w, last);
        push_in(&mut w, last);
        assert_eq!(next_live(&mut w, None), Some(last));
        assert!(w.remove_ghost(last).is_some());
        let extra = w.register_ghost(Default::default());
        push_in(&mut w, extra);
        assert_eq!(next_live(&mut w, Some(last)), Some(extra));
        assert!(w.ghost(extra).is_some());
        assert_eq!(next_live(&mut w, Some(extra)), Some(first));
        assert!(w.ghost(extra).is_none());
        assert_eq!(next_live(&mut w, Some(first)), None);
        assert!(w.ghost(first).is_none());
    }

    #[test]
    fn the_ghosts_keep_their_order_and_pop_from_the_back() {
        let (a, b) = (GhostId::from_parts(0, 1), GhostId::from_parts(1, 1));
        assert_eq!(ee_app_ghost_count(), 0);
        let mut w = crate::World::new();
        assert!(pop_in(&mut w).is_none());
        push(a);
        push(b);
        assert_eq!((count(), at(0), at(1), at(2)), (2, Some(a), Some(b), None));
        push_in(&mut w, a);
        push_in(&mut w, b);
        assert_eq!(pop_in(&mut w), Some(b));
        assert_eq!(pop_in(&mut w), Some(a));
        set_changed(true);
        assert_eq!(status(), (2, true));
        clear();
        assert_eq!(status(), (0, true));
        set_changed(false);
        assert_eq!(count(), 0);
    }
}
