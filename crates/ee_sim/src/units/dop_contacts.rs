//! A loaded game's contact lists and live state (units round 18, fork B; were EEComplexDoppelganger.cpp's
//! `sLoadedContacts`, `sDopContacts` and its `EEAfterLoad` lambdas).
//!
//! Save version 0.256: each loaded unit's contact (collision) list as saved, by unit id, head first. The load makes
//! its own contacts while it places the units, and EEPhysicsModel reads the list before it rebuilds it (a unit
//! without contacts skips its collision step), so the loaded units collided differently in their first tick. Put back
//! at the first tick in two passes over every unit (clear, then add: dop_file.rs `restore_loaded_contacts`):
//! ClearContacts also removes the unit from its contacts' lists, so a unit-by-unit rebuild would undo its
//! neighbours'.

use super::step::UnitStep;
use crate::world::game_hooks::WorldFixup;

impl UnitStep<'_> {
    /// Register the completed unit with the same world that supplied its ID.
    /// A missing contact section still restores live fields. The first
    /// present list, even an empty one, orders the two-pass repair before
    /// that unit's state and all subsequent contact-bearing units.
    pub(super) fn stage_live_state(self, mut state: super::dop_load::EeUnitsLiveState) {
        if let Some(contacts) = state.contacts.take() {
            if self.world.dop_contacts_loaded.is_empty() {
                self.world.fixups.queue(WorldFixup::ReleaseContacts);
            }
            self.world.dop_contacts_loaded.push((crate::ids::UnitHandle::opt_u64(self.handle), self.id, contacts));
        }
        self.world.fixups.queue(WorldFixup::Unit {
            unit: crate::ids::UnitHandle::opt_u64(self.handle),
            saved_id: self.id,
            state: Box::new(state),
        });
    }
}

#[test]
fn contact_restore_begins_with_the_first_present_list_and_preserves_loaded_ids() {
    use crate::world::game_hooks::LoadQueue;
    let mut world = crate::World::new();
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(key).unwrap().rts.mUnitID = 73;
    UnitStep::for_tick(&mut world, unit).stage_live_state(Default::default());
    assert!(world.dop_contacts_loaded.is_empty());
    for (id, contacts) in [(74, vec![]), (75, vec![4, 3])] {
        world.units_mut().get_mut(key).unwrap().rts.mUnitID = id;
        let mut state = super::dop_load::EeUnitsLiveState::default();
        state.contacts = Some(contacts);
        UnitStep::for_tick(&mut world, unit).stage_live_state(state);
    }
    assert_eq!(world.dop_contacts_loaded, [(unit, 74, vec![]), (unit, 75, vec![4, 3])]);
    world.units_mut().get_mut(key).unwrap().rts.mUnitID = 76;
    let mut seen = Vec::new();
    LoadQueue::run_with(&mut world, |_, task| match task {
        WorldFixup::ReleaseContacts => seen.push(None),
        WorldFixup::Unit { unit: handle, saved_id, state } => {
            assert_eq!(handle, unit);
            assert!(state.contacts.is_none());
            seen.push(Some(saved_id));
        }
        _ => panic!("unexpected unit repair"),
    });
    assert_eq!(seen, [Some(73), None, Some(74), Some(75)]);
    assert!(world.fixups.is_empty());
}
