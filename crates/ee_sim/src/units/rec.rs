//! A unit's records by its handle (units round 15, the data records pass): the hosts' field-only C++ cases
//! (`return theUnit->mHitPoints;` and the like) are answered here, before the C++ host is asked, from the records the
//! C++ classes derive from (world unit_fields.rs, unit_class_fields.rs, stats_fields.rs). A handle is the unit's
//! `RTSUnit*` (the first base of every unit object); each answer keeps the C++ statement's conversion.

// the game hosts use it; the unit tests' hosts answer from their own tables
#![cfg_attr(test, allow(dead_code))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::tech::nodes::{EeTechNodeDataFields, EeTechNodeFields};
use crate::world::layout::layout;
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use crate::world::unit::Unit;
use crate::world::unit_class_fields::EeUnitsUnitClassFields;
use crate::world::unit_fields::{bool_byte, EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};
use crate::world::{UnitView, WorldRead, WorldView};
use ee_data::tables::EeDataGraphicObjectFields;

/// Runs `f` on the world's [`Units`](crate::world::unit::Units) arena.
/// Never call any host function or `with_store` inside `f` (lock ordering invariant).
#[inline]
pub(crate) fn with_units<R>(f: impl FnOnce(&crate::world::unit::Units) -> R) -> R {
    crate::world::game_hooks::with_world(|w| f(w.units()))
}

/// Runs `f` mutably on the world's [`Units`](crate::world::unit::Units) arena.
/// Never call any host function or `with_store` inside `f` (lock ordering invariant).
#[inline]
pub(crate) fn with_units_mut<R>(f: impl FnOnce(&mut crate::world::unit::Units) -> R) -> R {
    crate::world::game_hooks::with_world_mut(|w| f(w.units_mut()))
}

/// Safe [`UnitView`] lookup for a live or dying unit handle via `w`'s [`Units`](crate::world::unit::Units) arena.
#[inline]
pub fn unit_view_in<'t>(t: &'t WorldRead, w: &crate::World, handle: u64) -> Option<UnitView<'t>> {
    if handle == 0 {
        return None;
    }
    let id = w.units().id_of_handle(handle)?;
    UnitView::of_id(t, id)
}

/// Safe [`UnitView`] lookup for a live or dying unit handle via the [`Units`](crate::world::unit::Units) arena.
#[inline]
pub(crate) fn unit_view<'t>(t: &'t WorldRead, handle: u64) -> Option<UnitView<'t>> {
    if handle == 0 {
        return None;
    }
    let id = with_units(|units| units.id_of_handle(handle))?;
    UnitView::of_id(t, id)
}

/// Looks up the arena [`Unit`] for `handle` in `w`, returning `None` if `handle == 0` or not in `Units`.
#[inline]
pub fn unit_in(w: &crate::World, handle: u64) -> Option<&Unit> {
    if handle == 0 {
        return None;
    }
    w.units().get_by_handle(handle)
}

/// Looks up the arena [`Unit`] mutably for `handle` in `w`, returning `None` if `handle == 0` or not in `Units`.
#[inline]
pub fn unit_mut_in(w: &mut crate::World, handle: u64) -> Option<&mut Unit> {
    if handle == 0 {
        return None;
    }
    w.units_mut().get_by_handle_mut(handle)
}

/// Runs `f` on the arena [`Unit`] for `handle`, returning `None` if `handle == 0` or not in `Units`.
/// Never call any host function or `with_store` inside `f` (lock ordering invariant).
#[inline]
pub(crate) fn with_unit<R>(handle: u64, f: impl FnOnce(&Unit) -> R) -> Option<R> {
    if handle == 0 {
        return None;
    }
    with_units(|units| units.get_by_handle(handle).map(f))
}

/// Runs `f` mutably on the arena [`Unit`] for `handle`, returning `None` if `handle == 0` or not in `Units`.
/// Never call any host function or `with_store` inside `f` (lock ordering invariant).
#[inline]
pub(crate) fn with_unit_mut<R>(handle: u64, f: impl FnOnce(&mut Unit) -> R) -> Option<R> {
    if handle == 0 {
        return None;
    }
    with_units_mut(|units| units.get_by_handle_mut(handle).map(f))
}

fn at<T>(object: usize, offset: u64) -> *mut T {
    std::ptr::with_exposed_provenance_mut(object + offset as usize)
}

/// `RTSUnit`'s record.
pub fn rts(unit: u64) -> *mut EeUnitsRtsUnitFields {
    with_unit_mut(unit, |u| std::ptr::addr_of_mut!(u.rts))
        .unwrap_or_else(|| at(unit as usize, std::mem::offset_of!(Unit, rts) as u64))
}

/// `EEUnit`'s record.
pub fn unit(unit: u64) -> *mut EeUnitsUnitFields {
    with_unit_mut(unit, |u| std::ptr::addr_of_mut!(u.unit))
        .unwrap_or_else(|| at(unit as usize, std::mem::offset_of!(Unit, unit) as u64))
}

/// `EEComplexUnit`'s record.
pub(crate) fn complex(unit: u64) -> *mut EeUnitsComplexUnitFields {
    with_unit_mut(unit, |u| std::ptr::addr_of_mut!(u.complex))
        .unwrap_or_else(|| at(unit as usize, std::mem::offset_of!(Unit, complex) as u64))
}

/// `mUnitClass`'s record.
///
/// # Safety
/// A live `EEUnit` with a class.
pub unsafe fn class(u: u64) -> *mut EeUnitsUnitClassFields {
    let cls =
        with_unit(u, |unit| unit.unit.mUnitClass as usize).unwrap_or_else(|| unsafe { (*unit(u)).mUnitClass as usize });
    at(cls, std::mem::offset_of!(crate::world::UnitClass, fields) as u64)
}

/// `mStats`' record.
///
/// # Safety
/// A live `EEUnit` with stats.
pub unsafe fn stats(u: u64) -> *mut EeUnitsUnitClassUpgradeFields {
    let st = with_unit(u, |unit| unit.unit.mStats as usize).unwrap_or_else(|| unsafe { (*unit(u)).mStats as usize });
    at(st, std::mem::offset_of!(crate::world::UnitClassUpgrade, fields) as u64)
}

/// `mComplexUnit`'s handle.
///
/// # Safety
/// A live `EEUnit`.
pub(crate) unsafe fn complex_unit(u: u64) -> u64 {
    with_unit(u, |unit| unit.unit.mComplexUnit as usize as u64)
        .unwrap_or_else(|| unsafe { (*unit(u)).mComplexUnit as usize as u64 })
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

/// Reads `gPhysics`'s saved block (`EeUnitsPhysicsSaved`), if `gPhysics` is live.
pub(crate) fn physics_saved(w: &WorldView<'_>) -> Option<crate::units::physics_save::EeUnitsPhysicsSaved> {
    Some(*w.physics()?.get())
}

/// `gPhysics->mTickRandom` (0 before the physics exists).
pub(crate) fn tick_random() -> i64 {
    // SAFETY: as `loading_saved_game`
    let t = unsafe { WorldRead::begin() };
    WorldView::global(&t).and_then(|w| physics_saved(&w)).map_or(0, |p| i64::from(p.mTickRandom))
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

/// Element `index` of a record's array member, as the C++ subscript (no bounds check: the C++ had none).
///
/// # Safety
/// `index` is inside the array.
pub(crate) unsafe fn item<T: Copy, const N: usize>(array: *const [T; N], index: i64) -> T {
    // SAFETY: the caller's contract
    unsafe { *array.cast::<T>().offset(index as isize) }
}
