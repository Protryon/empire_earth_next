//! World access for the active unit lists, including explicit World borrows for save and restore.

use std::cell::RefCell;

use super::active::{Lists, StepList};

/// Activate a unit in the supplied world.
pub fn activate_in(world: &mut crate::World, id: u32) -> bool {
    let cell = RefCell::new(world);
    Lists::InWorld(&cell).activate(id)
}

/// [`ee_app_active_deactivate`] operating directly on `world`.
pub fn deactivate_in(world: &mut crate::World, id: u32) -> bool {
    let cell = RefCell::new(world);
    Lists::InWorld(&cell).deactivate(id)
}

/// `DeactivateUnit` for a unit with an id -> true when queued (take a reference; a born unit's reference moves).
pub fn ee_app_active_deactivate(id: u32) -> bool {
    Lists::world().deactivate(id)
}

/// [`active_list`] operating directly on `world`.
pub fn active_list_in(world: &crate::World, list: StepList) -> Vec<u32> {
    list.ids(&world.active_lists, &world.update_order).to_vec()
}

/// The list `list`.
pub fn active_list(list: StepList) -> Vec<u32> {
    Lists::world().list(list)
}

/// [`active_set_list`] operating directly on `world`.
pub fn active_set_list_in(world: &mut crate::World, list: StepList, ids: &[u32]) {
    let cell = RefCell::new(world);
    Lists::InWorld(&cell).set_list(list, ids);
}

/// The list `list` replaced by `ids`.
pub fn active_set_list(list: StepList, ids: &[u32]) {
    Lists::world().set_list(list, ids)
}

/// [`ee_app_active_set`] operating directly on `world`.
pub fn set_active_in(world: &mut crate::World, id: u32, on: bool) {
    let cell = RefCell::new(world);
    Lists::InWorld(&cell).set_active(id, on);
}

/// A unit put in the stepped set or taken out of it.
pub fn ee_app_active_set(id: u32, on: bool) {
    Lists::world().set_active(id, on)
}

/// [`ee_app_active_at`] operating directly on `world`.
pub fn active_at_in(world: &crate::World, list: StepList, index: usize) -> u32 {
    list.ids(&world.active_lists, &world.update_order).get(index).copied().unwrap_or(u32::MAX)
}

/// The list `which`'s id at `index` (0xffffffff past its end: the tick's step by index).
pub fn ee_app_active_at(which: StepList, index: usize) -> u32 {
    Lists::world().at(which, index).unwrap_or(u32::MAX)
}

/// Queue an activation or deactivation, taking exactly one reference on insertion.
/// Path points never step. Units without ids may wait for deactivation only.
#[cfg(not(test))]
pub(crate) fn queue_unit(unit: u64, activate: bool) {
    Lists::world().queue_unit(unit, activate);
}
