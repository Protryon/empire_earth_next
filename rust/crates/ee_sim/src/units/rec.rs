//! A unit's records by its handle (units round 15, the data records pass): the hosts' field-only C++ cases
//! (`return theUnit->mHitPoints;` and the like) are answered here, before the C++ host is asked, from the records the
//! C++ classes derive from (world unit_fields.rs, unit_class_fields.rs, stats_fields.rs). A handle is the unit's
//! `RTSUnit*` (the first base of every unit object); each answer keeps the C++ statement's conversion.

// the game hosts use it; the unit tests' hosts answer from their own tables
#![cfg_attr(test, allow(dead_code))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::world::layout::layout;
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use crate::world::unit_class_fields::EeUnitsUnitClassFields;
use crate::world::unit_fields::{bool_byte, EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};
use crate::world::{WorldRead, WorldView};

fn at<T>(object: usize, offset: u64) -> *mut T {
    (object + offset as usize) as *mut T
}

/// `RTSUnit`'s record.
pub(crate) fn rts(unit: u64) -> *mut EeUnitsRtsUnitFields {
    at(unit as usize, layout().rts_unit_fields)
}

/// `EEUnit`'s record.
pub(crate) fn unit(unit: u64) -> *mut EeUnitsUnitFields {
    at(unit as usize, layout().unit_fields)
}

/// `EEComplexUnit`'s record.
pub(crate) fn complex(unit: u64) -> *mut EeUnitsComplexUnitFields {
    at(unit as usize, layout().complex_unit_fields)
}

/// `mUnitClass`'s record.
///
/// # Safety
/// A live `EEUnit` with a class.
pub(crate) unsafe fn class(u: u64) -> *mut EeUnitsUnitClassFields {
    // SAFETY: the caller's contract
    at(unsafe { (*unit(u)).mUnitClass } as usize, layout().unit_class_fields)
}

/// `mStats`' record.
///
/// # Safety
/// A live `EEUnit` with stats.
pub(crate) unsafe fn stats(u: u64) -> *mut EeUnitsUnitClassUpgradeFields {
    // SAFETY: the caller's contract
    at(unsafe { (*unit(u)).mStats } as usize, layout().stats_fields)
}

/// `mComplexUnit`'s handle.
///
/// # Safety
/// A live `EEUnit`.
pub(crate) unsafe fn complex_unit(u: u64) -> u64 {
    // SAFETY: the caller's contract
    unsafe { (*unit(u)).mComplexUnit as usize as u64 }
}

/// A `bool` member as the C++ `return` of it: 0 or 1 (any non-zero byte is true).
///
/// # Safety
/// `field` points to a live member.
pub(crate) unsafe fn flag(field: *const bool) -> i64 {
    // SAFETY: the caller's contract
    i64::from(unsafe { bool_byte(field) })
}

/// `gWorld.mLoadingSavedGame`.
pub(crate) fn loading_saved_game() -> bool {
    // SAFETY: the hosts' callers run on the thread that holds the world
    let t = unsafe { WorldRead::begin() };
    WorldView::global(&t).is_some_and(|w| w.loading_saved_game())
}

/// `gPhysics->mTickRandom` (0 before the physics exists).
pub(crate) fn tick_random() -> i64 {
    // SAFETY: as `loading_saved_game`
    let t = unsafe { WorldRead::begin() };
    WorldView::global(&t).and_then(|w| w.physics()).map_or(0, |p| i64::from(crate::world_field!(p, mTickRandom) as i32))
}
