//! Owned per-player unit-class upgrade / stats object (`UnitClassUpgrade`, Phase 3 WP-A).
//!
//! Replaces `EeUnitClassUpgradeObj` in `ee_game::gamecpp::unit_class_host`.
//! Each player owns one `UnitClassUpgrade` per unit class (`mUnitClassUpgrades[class_id]`),
//! and every unit's `mStats` points to its player's upgrade for its class.

use std::collections::HashMap;
use std::mem::{offset_of, size_of};
use std::sync::atomic::AtomicBool;
use std::sync::{LazyLock, RwLock};

use ee_base::ustring::{ee_uwstring_delete, EeUWideString, EeUWideStringObj};

use crate::ids::ClassId;
use crate::units::player_objects::UWideStringHandle;
use crate::units::stats::{stats_from_fields, EeUnitStatsRecord};
use crate::world::heads::UnitClassUpgradeHead;
use crate::world::stats_fields::{EeUnitsUnitClassUpgradeFields, EeUnitsUnitClassUpgradeLinks};
use crate::world::unit_class::UnitClass;

/// Per-player upgraded stats for a unit class (`EEUnitClassUpgrade`).
///
/// The leading fields preserve the prefix offsets expected by transitional screen/UI code
/// (`UnitClassUpgradeHead`, `levels`, `total_cost`, `name`).
#[repr(C)]
pub struct UnitClassUpgrade {
    pub links: EeUnitsUnitClassUpgradeLinks,
    pub fields: EeUnitsUnitClassUpgradeFields,
    pub levels: [i32; 16],
    pub total_cost: i32,
    /// Transitional `UWideString` record handle for `mName` (`Send + Sync`, same layout as `EeUWideStringObj`).
    name_rec: UWideStringHandle,
    pub is_loading_media: AtomicBool,
    pub is_loading_buttons: AtomicBool,
}

const _: () = {
    assert!(offset_of!(UnitClassUpgrade, links) == offset_of!(UnitClassUpgradeHead, links));
    assert!(offset_of!(UnitClassUpgrade, fields) == offset_of!(UnitClassUpgradeHead, fields));
    assert!(size_of::<UWideStringHandle>() == size_of::<EeUWideStringObj>());
};

const _: fn() = || {
    fn assert_send<T: Send>() {}
    fn assert_sync<T: Sync>() {}
    assert_send::<UnitClass>();
    assert_send::<UnitClassUpgrade>();
    assert_sync::<UnitClassUpgrade>();
};

impl UnitClassUpgrade {
    /// Byte offset of the transitional `mName` (`EeUWideStringObj`) field for screen/FX code.
    pub const NAME_REC_OFFSET: usize = offset_of!(UnitClassUpgrade, name_rec);

    /// Allocates a fresh `UnitClassUpgrade` for `unit_class` with all improvement levels at 1.
    pub fn new(unit_class: Option<ClassId>) -> Box<Self> {
        let links = EeUnitsUnitClassUpgradeLinks { mUnitClass: unit_class, ..Default::default() };
        Box::new(Self {
            links,
            fields: EeUnitsUnitClassUpgradeFields::default(),
            levels: [1; 16],
            total_cost: 0,
            name_rec: UWideStringHandle::new(),
            is_loading_media: AtomicBool::new(false),
            is_loading_buttons: AtomicBool::new(false),
        })
    }

    /// Transitional `EeUWideString` record pointer for `mName`.
    #[inline]
    pub fn name_rec(&self) -> *mut EeUWideString {
        self.name_rec.as_ptr()
    }

    /// Reads the compact [`EeUnitStatsRecord`] snapshot from `self.fields`.
    pub fn stats_record(&self) -> EeUnitStatsRecord {
        stats_from_fields(&self.fields)
    }

    /// Typed class id of the owning `UnitClass` (`mUnitClass`).
    #[inline]
    pub fn class_id(&self) -> Option<ClassId> {
        self.links.mUnitClass
    }

    /// Handle of the owning `UnitClass` (`mUnitClass`).
    pub fn class_handle(&self) -> u64 {
        crate::world::unit_class::class_id_to_handle(self.links.mUnitClass)
    }

    /// Handle of `mButton` (`EEButtonObject*`, 0: none).
    #[inline]
    pub fn button_handle(&self) -> u64 {
        self.links.mButton.raw() as u64
    }

    /// Handle of `mModel` (`EEModel*`, 0: none).
    #[inline]
    pub fn model_handle(&self) -> u64 {
        self.links.mModel.raw() as u64
    }

    /// Improvement levels (`mImprovement.mLevels`).
    #[inline]
    pub fn levels(&self) -> &[i32; 16] {
        &self.levels
    }

    /// Mutable improvement levels (`mImprovement.mLevels`).
    #[inline]
    pub fn levels_mut(&mut self) -> &mut [i32; 16] {
        &mut self.levels
    }
}

impl Drop for UnitClassUpgrade {
    fn drop(&mut self) {
        if !self.name_rec.is_null() {
            // SAFETY: `self.name_rec` was allocated with `UWideStringHandle::new` and is owned by `self`.
            unsafe { ee_uwstring_delete(self.name_rec.as_ptr()) };
            self.name_rec = UWideStringHandle::null();
        }
    }
}

/// Global Rust-owned store of live [`UnitClassUpgrade`] allocations (`mStats`).
///
/// Separate from `World` so preload, physics, UI, and render threads never contend with the world lock.
/// Each entry is heap-pinned in a `Box<UnitClassUpgrade>` so its address stays stable as a transitional `u64`
/// handle across `ee_sim`, `ee_game`, and `ee_render` while checked access goes through [`with_upgrade`] /
/// [`with_upgrade_mut`].
static UPGRADES: LazyLock<RwLock<HashMap<u64, Box<UnitClassUpgrade>>>> = LazyLock::new(|| RwLock::new(HashMap::new()));

/// Registers an owned [`UnitClassUpgrade`] in the global store and returns its stable handle address.
pub fn register_upgrade(obj: Box<UnitClassUpgrade>) -> u64 {
    let handle = std::ptr::from_ref(&*obj) as usize as u64;
    UPGRADES.write().unwrap_or_else(std::sync::PoisonError::into_inner).insert(handle, obj);
    handle
}

/// Allocates a fresh Rust-owned [`UnitClassUpgrade`] for `unit_class` in the global store and returns its stable
/// handle address.
pub fn new_upgrade(unit_class: Option<ClassId>) -> u64 {
    register_upgrade(UnitClassUpgrade::new(unit_class))
}

/// Returns `true` if `handle` names a live [`UnitClassUpgrade`] owned by the global store.
pub fn is_live_upgrade(handle: u64) -> bool {
    if handle == 0 {
        return false;
    }
    UPGRADES.read().unwrap_or_else(std::sync::PoisonError::into_inner).contains_key(&handle)
}

/// Shared checked access to a live [`UnitClassUpgrade`] by handle.
///
/// Callers must not invoke host callbacks that re-enter the upgrade store while inside `f`.
pub fn with_upgrade<R>(handle: u64, f: impl FnOnce(&UnitClassUpgrade) -> R) -> Option<R> {
    if handle == 0 {
        return None;
    }
    UPGRADES.read().unwrap_or_else(std::sync::PoisonError::into_inner).get(&handle).map(|obj| f(obj))
}

/// Mutable checked access to a live [`UnitClassUpgrade`] by handle.
///
/// Callers must not invoke host callbacks that re-enter the upgrade store while inside `f`.
pub fn with_upgrade_mut<R>(handle: u64, f: impl FnOnce(&mut UnitClassUpgrade) -> R) -> Option<R> {
    if handle == 0 {
        return None;
    }
    UPGRADES.write().unwrap_or_else(std::sync::PoisonError::into_inner).get_mut(&handle).map(|obj| f(obj))
}

/// Removes a live [`UnitClassUpgrade`] from the global store and returns ownership to the caller for dropping
/// outside the store lock.
pub fn remove_upgrade(handle: u64) -> Option<Box<UnitClassUpgrade>> {
    if handle == 0 {
        return None;
    }
    UPGRADES.write().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrade_allocates_initializes_levels_and_drops_cleanly() {
        let mut upg = UnitClassUpgrade::new(None);
        assert_eq!(upg.levels, [1; 16]);
        assert_eq!(upg.total_cost, 0);
        assert!(!upg.name_rec().is_null());
        upg.fields.mMaxHitPoints = 250;
        upg.fields.mCanFireOverWalls = true;
        let rec = upg.stats_record();
        assert_eq!(rec.max_hit_points, 250);
        assert_eq!(rec.can_fire_over_walls, 1);
    }

    #[test]
    fn upgrade_store_allocates_accesses_and_removes_handles() {
        assert!(!is_live_upgrade(0));
        assert!(with_upgrade(0, |u| u.total_cost).is_none());
        assert!(with_upgrade_mut(0, |u| u.total_cost = 1).is_none());
        assert!(remove_upgrade(0).is_none());

        let h = new_upgrade(Some(ClassId::new(7)));
        assert_ne!(h, 0);
        assert!(is_live_upgrade(h));
        assert_eq!(with_upgrade(h, |u| u.class_id()), Some(Some(ClassId::new(7))));
        assert_eq!(
            with_upgrade_mut(h, |u| {
                u.fields.mAttack = 42.5;
                u.total_cost = 120;
                u.levels[0] = 3;
                u.fields.mAttack
            }),
            Some(42.5)
        );
        assert_eq!(with_upgrade(h, |u| (u.fields.mAttack, u.total_cost, u.levels[0])), Some((42.5, 120, 3)));

        let removed = remove_upgrade(h);
        assert!(removed.is_some());
        assert!(!is_live_upgrade(h));
        assert!(with_upgrade(h, |u| u.total_cost).is_none());
        assert!(remove_upgrade(h).is_none());
    }
}
