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
#[cfg(not(test))]
use crate::world::game_hooks;

impl UnitStep<'_> {
    /// The first list schedules the two-pass restore even when it is empty.
    /// Older saves without a contact section still need the original unit ID.
    fn stage_contacts(self, contacts: Option<Vec<u32>>) -> (u32, bool) {
        let Some(contacts) = contacts else { return (self.id, false) };
        let saved = &mut self.world.dop_contacts_loaded;
        let first = saved.is_empty();
        saved.push((self.handle, self.id, contacts));
        (self.id, first)
    }
}

/// A complete unit record and its originating world's deferred work queue.
pub(super) struct LoadedUnit {
    fixups: std::sync::Arc<crate::world::game_hooks::LoadQueue>,
    unit: u64,
    id: u32,
    first: bool,
    state: Box<super::dop_load::EeUnitsLiveState>,
}

impl LoadedUnit {
    pub(super) fn stage(world: &mut crate::World, unit: u64, mut state: super::dop_load::EeUnitsLiveState) -> Self {
        let fixups = world.shared.fixups.clone();
        let (id, first) = UnitStep::for_tick(world, unit).stage_contacts(state.contacts.take());
        Self { fixups, unit, id, first, state: Box::new(state) }
    }

    /// Outside the world borrow, queue the two-pass restore before the first unit's state.
    #[cfg(not(test))]
    pub(super) fn queue(self) {
        let Self { fixups, unit, id, first, state } = self;
        if first {
            fixups.queue(game_hooks::WorldFixup::ReleaseContacts);
        }
        fixups.queue(game_hooks::WorldFixup::Unit { unit, saved_id: id, state });
    }
}

#[test]
fn contact_restore_begins_with_the_first_present_list_and_preserves_loaded_ids() {
    let mut world = crate::World::new();
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(key).unwrap().rts.mUnitID = 74;
    assert_eq!(UnitStep::new(&mut world, unit, false).stage_contacts(None), (74, false));
    assert!(world.dop_contacts_loaded.is_empty());
    let mut state = super::dop_load::EeUnitsLiveState::default();
    state.contacts = Some(vec![]);
    let loaded = LoadedUnit::stage(&mut world, unit, state);
    assert!(std::sync::Arc::ptr_eq(&loaded.fixups, &world.shared.fixups));
    assert_eq!((loaded.unit, loaded.id, loaded.first, loaded.state.contacts.as_ref()), (unit, 74, true, None));
    world.units_mut().get_mut(key).unwrap().rts.mUnitID = 75;
    assert_eq!(UnitStep::new(&mut world, unit, false).stage_contacts(Some(vec![4, 3])), (75, false));
    assert_eq!(world.dop_contacts_loaded, [(unit, 74, vec![]), (unit, 75, vec![4, 3])]);
}
