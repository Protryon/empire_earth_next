//! A unit's records by its handle (units round 15, the data records pass): the hosts' field-only C++ cases
//! (`return theUnit->mHitPoints;` and the like) are answered here, before the C++ host is asked, from the records the
//! C++ classes derive from (world unit_fields.rs, unit_class_fields.rs, stats_fields.rs). A handle is the unit's
//! `RTSUnit*` (the first base of every unit object); each answer keeps the C++ statement's conversion.

// the game hosts use it; the unit tests' hosts answer from their own tables
#![cfg_attr(test, allow(dead_code))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::tech::nodes::{EeTechNodeDataFields, EeTechNodeFields};
use crate::units::goal_obj::EeUnitsGoalBase;
use crate::world::layout::layout;
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use crate::world::unit_class_fields::EeUnitsUnitClassFields;
use crate::world::unit_fields::{bool_byte, EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};
use crate::world::{WorldRead, WorldView};
use ee_data::tables::EeDataGraphicObjectFields;

fn at<T>(object: usize, offset: u64) -> *mut T {
    (object + offset as usize) as *mut T
}

/// `RTSUnit`'s record.
pub fn rts(unit: u64) -> *mut EeUnitsRtsUnitFields {
    at(unit as usize, crate::world::heads::RTS_UNIT_FIELDS as u64)
}

/// `EEUnit`'s record.
pub fn unit(unit: u64) -> *mut EeUnitsUnitFields {
    at(unit as usize, crate::world::heads::UNIT_FIELDS as u64)
}

/// `EEComplexUnit`'s record.
pub(crate) fn complex(unit: u64) -> *mut EeUnitsComplexUnitFields {
    at(unit as usize, crate::world::heads::COMPLEX_UNIT_FIELDS as u64)
}

/// `mUnitClass`'s record.
///
/// # Safety
/// A live `EEUnit` with a class.
pub unsafe fn class(u: u64) -> *mut EeUnitsUnitClassFields {
    // SAFETY: the caller's contract
    at(unsafe { (*unit(u)).mUnitClass } as usize, std::mem::offset_of!(crate::world::UnitClass, fields) as u64)
}

/// `mStats`' record.
///
/// # Safety
/// A live `EEUnit` with stats.
pub unsafe fn stats(u: u64) -> *mut EeUnitsUnitClassUpgradeFields {
    // SAFETY: the caller's contract
    at(unsafe { (*unit(u)).mStats } as usize, std::mem::offset_of!(crate::world::UnitClassUpgrade, fields) as u64)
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
pub unsafe fn flag(field: *const bool) -> i64 {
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

/// An `EETechTreeNode`'s record (units round 16).
pub(crate) fn node(node: u64) -> *mut EeTechNodeFields {
    crate::tech::tree_objects::node(node as usize)
}

/// An `EETechTreeNode`'s `mData` (the node data record itself).
///
/// # Safety
/// A live node.
pub(crate) unsafe fn node_data(n: u64) -> *mut EeTechNodeDataFields {
    // SAFETY: the caller's contract
    unsafe { (*node(n)).mData }
}

/// An `EEGraphicObject`'s (an `EEModel`'s) record (units round 16).
pub(crate) fn graphic(object: u64) -> *mut EeDataGraphicObjectFields {
    at(object as usize, layout().graphic_object_fields)
}

/// A goal object's head record (a goal's address is its `EeUnitsGoalBase`: goal_obj.rs).
pub(crate) fn goal(goal: u64) -> *mut EeUnitsGoalBase {
    goal as usize as *mut EeUnitsGoalBase
}

/// Element `index` of a record's array member, as the C++ subscript (no bounds check: the C++ had none).
///
/// # Safety
/// `index` is inside the array.
pub(crate) unsafe fn item<T: Copy, const N: usize>(array: *const [T; N], index: i64) -> T {
    // SAFETY: the caller's contract
    unsafe { *(array as *const T).offset(index as isize) }
}
