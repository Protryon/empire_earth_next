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

/// Register the two-pass restore only for the first completed contact list.
fn register_contacts(unit: u64, contacts: Vec<u32>) {
    let first = game_hooks::with_world_mut(|w| {
        let id = crate::units::rec::unit_in(w, unit).map_or(0, |u| u.rts.mUnitID);
        let first = w.dop_contacts_loaded.is_empty();
        w.dop_contacts_loaded.push((unit, id, contacts));
        first
    });
    if first {
        game_hooks::after_load(
            crate::world::game_hooks::LoadPhase::Restore,
            Box::new(|| {
                // Detach before clearing peers: releases may re-enter the world.
                let saved = game_hooks::with_world_mut(|w| std::mem::take(&mut w.dop_contacts_loaded));
                use crate::units::cu_body::game::Game;
                restore_loaded_contacts(
                    saved,
                    game_hooks::world_unit,
                    game_hooks::world_complex,
                    |unit| crate::units::cu_world::clear_contacts(&mut Game::default(), unit),
                    |unit, peer| crate::units::cu_cargo::add_contact(&mut Game::default(), unit, peer),
                );
            }),
        );
    }
}

/// Registers `state` to be applied to `unit` on the loaded game's first tick.
pub(crate) fn register_live_state(unit: u64, mut state: crate::units::dop_load::EeUnitsLiveState) {
    if let Some(contacts) = state.contacts.take() {
        register_contacts(unit, contacts);
    }
    let id = crate::units::rec::with_unit(unit, |u| u.rts.mUnitID).unwrap_or(0);
    game_hooks::after_load(
        crate::world::game_hooks::LoadPhase::Restore,
        Box::new(move || {
            crate::units::dop_load::game::apply(unit, id, &state);
        }),
    );
}
