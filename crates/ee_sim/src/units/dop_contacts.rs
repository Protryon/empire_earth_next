//! A loaded game's contact lists and live state (units round 18, fork B; were EEComplexDoppelganger.cpp's
//! `sLoadedContacts`, `sDopContacts` and its `EEAfterLoad` lambdas).
//!
//! Save version 0.256: each loaded unit's contact (collision) list as saved, by unit id, head first. The load makes
//! its own contacts while it places the units, and EEPhysicsModel reads the list before it rebuilds it (a unit
//! without contacts skips its collision step), so the loaded units collided differently in their first tick. Put back
//! at the first tick in two passes over every unit (clear, then add: dop_file.rs `restore_loaded_contacts`):
//! ClearContacts also removes the unit from its contacts' lists, so a unit-by-unit rebuild would undo its
//! neighbours'.

#![cfg(not(test))]

use crate::units::dop_file::*;
use crate::world::game_hooks;

/// Queue the two-pass restore before the first saved unit's own state.
pub(crate) fn register_live_state(unit: u64, mut state: crate::units::dop_load::EeUnitsLiveState) {
    let (id, first) = game_hooks::with_world_mut(|world| {
        let id = crate::units::rec::unit_in(world, unit).map_or(0, |u| u.rts.mUnitID);
        let Some(contacts) = state.contacts.take() else { return (id, false) };
        let first = world.dop_contacts_loaded.is_empty();
        world.dop_contacts_loaded.push((unit, id, contacts));
        (id, first)
    });
    if first {
        game_hooks::WorldFixup::Then(Box::new(|world| {
            // Detach before clearing peers: releases may re-enter the world.
            let saved = std::mem::take(&mut world.dop_contacts_loaded);
            Some(Box::new(move || {
                use crate::units::cu_body::game::Game;
                restore_loaded_contacts(
                    saved,
                    game_hooks::world_unit,
                    game_hooks::world_complex,
                    |unit| crate::units::cu_world::clear_contacts(&mut Game::default(), unit),
                    |unit, peer| crate::units::cu_cargo::add_contact(&mut Game::default(), unit, peer),
                );
                None
            }))
        }))
        .queue();
    }
    crate::units::dop_load::queue(unit, id, state);
}
