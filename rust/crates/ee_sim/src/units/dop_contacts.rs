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
use crate::units::dop_load::*;
use crate::world::game_hooks;
use std::sync::Mutex;

/// A loaded unit (its `EEComplexUnit*`, its id) and its contacts' ids as saved.
type Loaded = (u64, u32, Vec<u32>);

/// the lists read so far (the load's), and those being restored (the first tick's)
static LOADED: Mutex<Vec<Loaded>> = Mutex::new(Vec::new());
static TAKEN: Mutex<Vec<Loaded>> = Mutex::new(Vec::new());

fn lock(m: &'static Mutex<Vec<Loaded>>) -> std::sync::MutexGuard<'static, Vec<Loaded>> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The load's statements on the lists and the fixups (`EE_UNITS_UNIT_LOAD_SET`'s and `_GET`'s) for the complex unit
/// `unit` being read (None: not one of them).
#[allow(clippy::unnecessary_cast)] // c_ulong is u32 on Windows, u64 on LP64
pub(crate) fn load_op(unit: u64, op: i32, index: u32, value: i64) -> Option<i64> {
    use crate::units::unit_load::EE_UNITS_UNIT_LOAD_SET;
    Some(match (op, index) {
        (EE_UNITS_UNIT_LOAD_GET, EE_UNITS_UNIT_LOAD_GET_CONTACTS_EMPTY) => i64::from(lock(&LOADED).is_empty()),
        (EE_UNITS_UNIT_LOAD_SET, EE_UNITS_UNIT_LOAD_SET_CONTACTS_REGISTER) => {
            game_hooks::after_load(Box::new(|| {
                restore_loaded_contacts(&mut crate::units::dop_repair::game::Game);
            }));
            0
        }
        (EE_UNITS_UNIT_LOAD_SET, EE_UNITS_UNIT_LOAD_SET_CONTACTS_BEGIN) => {
            // SAFETY: the live unit being loaded
            let id = unsafe { (*crate::units::rec::rts(unit)).mUnitID } as u32;
            lock(&LOADED).push((unit, id, Vec::new()));
            0
        }
        (EE_UNITS_UNIT_LOAD_SET, EE_UNITS_UNIT_LOAD_SET_CONTACT_ID) => {
            if let Some(last) = lock(&LOADED).last_mut() {
                last.2.push(value as u32);
            }
            0
        }
        (EE_UNITS_UNIT_LOAD_SET, EE_UNITS_UNIT_LOAD_SET_LIVE_REGISTER) => {
            // SAFETY: the live unit being loaded
            let id = unsafe { (*crate::units::rec::rts(unit)).mUnitID } as u32;
            let live = value as usize;
            game_hooks::after_load(Box::new(move || {
                // SAFETY: the state the load boxed for this fixup; the unit is compared with the world's of its id
                // before any other use
                unsafe {
                    crate::units::dop_load::game::ee_units_unit_live_apply(unit as usize as _, id, live as *const _);
                    crate::units::dop_load::ee_units_unit_live_free(live as *mut _);
                }
            }));
            0
        }
        _ => return None,
    })
}

/// The first tick's statements on the lists being restored (`EE_UNITS_DOP_CONTACTS_*`; None: not one of them).
///
/// # Safety
/// At the loaded game's first tick (the units the lists name are compared with the world's of their ids first).
pub(crate) unsafe fn restore_op(op: i32, a: u64, b: i64, c: i64) -> Option<i64> {
    let at = |i: i64| lock(&TAKEN)[i as usize].clone();
    Some(match op {
        EE_UNITS_DOP_CONTACTS_TAKE => {
            *lock(&TAKEN) = std::mem::take(&mut *lock(&LOADED));
            0
        }
        EE_UNITS_DOP_CONTACTS_COUNT => lock(&TAKEN).len() as i64,
        EE_UNITS_DOP_CONTACTS_VALID => {
            let (unit, id, _) = at(b);
            i64::from(game_hooks::world_unit(id) == unit)
        }
        EE_UNITS_DOP_CONTACTS_ID_COUNT => at(b).2.len() as i64,
        EE_UNITS_DOP_CONTACTS_UNIT => game_hooks::world_complex(at(b).2[c as usize]) as i64,
        EE_UNITS_DOP_CONTACTS_CLEAR => {
            // SAFETY: a live unit (CONTACTS_VALID)
            unsafe {
                crate::units::cu_body::game::ee_units_cu_body(
                    crate::units::cu_world::EE_UNITS_CU_DO_CLEAR_CONTACTS,
                    at(b).0 as usize as _,
                    0,
                    0,
                    0,
                )
            };
            0
        }
        EE_UNITS_DOP_CONTACTS_ADD => {
            // SAFETY: as above; `a` the world's complex unit of a saved id
            unsafe {
                crate::units::cu_body::game::ee_units_cu_body(
                    crate::units::cu_cargo::EE_UNITS_CU_DO_ADD_CONTACT,
                    at(b).0 as usize as _,
                    a as i64,
                    0,
                    0,
                )
            };
            0
        }
        _ => return None,
    })
}
