//! World access for the active unit lists, including explicit World borrows for save and restore.

use std::cell::RefCell;

use super::active::{Lists, StepList};

/// [`ee_app_active_activate`] operating directly on `world`.
pub fn activate_in(world: &mut crate::World, id: u32) -> bool {
    let cell = RefCell::new(world);
    Lists::InWorld(&cell).activate(id)
}

/// `ActivateUnit` after its checks -> true when queued (take a reference).
pub fn ee_app_active_activate(id: u32) -> bool {
    Lists::world().activate(id)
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

/// [`ee_app_active_start`] operating directly on `world`.
pub fn start_in(world: &mut crate::World, id: u32) {
    let cell = RefCell::new(world);
    Lists::InWorld(&cell).start(id);
}

/// A unit stepped from now (two references taken by the caller).
pub fn ee_app_active_start(id: u32) {
    Lists::world().start(id)
}

/// [`active_list`] operating directly on `world`.
pub fn active_list_in(world: &crate::World, list: StepList) -> Vec<u32> {
    list.ids(&world.active_lists, &world.update_order).to_vec()
}

/// The list `list`.
pub fn active_list(list: StepList) -> Vec<u32> {
    Lists::world().list(list)
}

/// The list `which` into `out` -> its length.
pub fn ee_app_active_list(which: StepList, out: &mut [u32]) -> usize {
    let ids = Lists::world().list(which);
    for (dst, &id) in out.iter_mut().zip(ids.iter()) {
        *dst = id;
    }
    ids.len()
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
    let Some((id, kind)) = crate::units::rec::with_unit_class(unit, |u, c| (u.rts.mUnitID, c.fields.mUnitType)) else {
        return;
    };
    const UNIT_TYPE_PATH_POINT: u32 = 0xdf;
    if kind == UNIT_TYPE_PATH_POINT {
        return;
    }
    let lists = Lists::world();
    let queued = if activate { id != u32::MAX && lists.activate(id) } else { lists.deactivate_unit(unit, id) };
    if queued {
        crate::units::cu_fwd_view::add_unit_ref(unit);
    }
}
