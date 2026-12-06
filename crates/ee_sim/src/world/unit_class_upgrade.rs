//! Owned per-player unit-class upgrade / stats object (`UnitClassUpgrade`, Phase 3 WP-A).
//!
//! Replaces `EeUnitClassUpgradeObj` in `ee_game::gamecpp::unit_class_host`.
//! Each player owns one `UnitClassUpgrade` per unit class (`mUnitClassUpgrades[class_id]`),
//! and every unit's `mStats` points to its player's upgrade for its class.

use std::ffi::c_long;
use std::mem::offset_of;

use ee_base::ustring::{ee_uwstring_delete, ee_uwstring_new, EeUWideStringObj};

use crate::units::stats::{stats_from_fields, EeUnitStatsRecord};
use crate::world::heads::UnitClassUpgradeHead;
use crate::world::stats_fields::{EeUnitsUnitClassUpgradeFields, EeUnitsUnitClassUpgradeLinks};
use crate::world::unit_fields::EeCxxUnitClass;

/// Per-player upgraded stats for a unit class (`EEUnitClassUpgrade`).
///
/// The leading fields preserve the prefix offsets expected by transitional screen/UI code
/// (`UnitClassUpgradeHead`, `levels`, `total_cost`, `name`).
#[repr(C)]
pub struct UnitClassUpgrade {
    pub links: EeUnitsUnitClassUpgradeLinks,
    pub fields: EeUnitsUnitClassUpgradeFields,
    pub levels: [i32; 16],
    pub total_cost: c_long,
    pub name: EeUWideStringObj,
    pub is_loading_media: bool,
    pub is_loading_buttons: bool,
}

const _: () = {
    assert!(offset_of!(UnitClassUpgrade, links) == offset_of!(UnitClassUpgradeHead, links));
    assert!(offset_of!(UnitClassUpgrade, fields) == offset_of!(UnitClassUpgradeHead, fields));
};

impl UnitClassUpgrade {
    /// Allocates a fresh `UnitClassUpgrade` for `unit_class` with all improvement levels at 1.
    pub fn new(unit_class: *mut EeCxxUnitClass) -> Box<Self> {
        let links = EeUnitsUnitClassUpgradeLinks { mUnitClass: unit_class, ..Default::default() };
        Box::new(Self {
            links,
            fields: EeUnitsUnitClassUpgradeFields::default(),
            levels: [1; 16],
            total_cost: 0,
            name: EeUWideStringObj { rec: ee_uwstring_new() },
            is_loading_media: false,
            is_loading_buttons: false,
        })
    }

    /// Reads the compact [`EeUnitStatsRecord`] snapshot from `self.fields`.
    pub fn stats_record(&self) -> EeUnitStatsRecord {
        stats_from_fields(&self.fields)
    }

    /// Handle of the owning `UnitClass` (`mUnitClass`).
    pub fn class_handle(&self) -> u64 {
        self.links.mUnitClass as usize as u64
    }

    /// Handle of `mButton` (`EEButtonObject*`, 0: none).
    #[inline]
    pub fn button_handle(&self) -> u64 {
        self.links.mButton as usize as u64
    }

    /// Handle of `mModel` (`EEModel*`, 0: none).
    #[inline]
    pub fn model_handle(&self) -> u64 {
        self.links.mModel as usize as u64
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

    /// Borrows a live `UnitClassUpgrade` from its handle (`None` for 0).
    ///
    /// # Safety
    /// `handle` must be 0 or point to a live `UnitClassUpgrade` for `'a`.
    #[inline]
    pub unsafe fn from_handle<'a>(handle: u64) -> Option<&'a Self> {
        if handle == 0 {
            None
        } else {
            // SAFETY: caller guarantees `handle` points to a live `UnitClassUpgrade`.
            Some(unsafe { &*(handle as usize as *const Self) })
        }
    }

    /// Mutably borrows a live `UnitClassUpgrade` from its handle (`None` for 0).
    ///
    /// # Safety
    /// `handle` must be 0 or uniquely point to a live `UnitClassUpgrade` for `'a`.
    #[inline]
    pub unsafe fn from_handle_mut<'a>(handle: u64) -> Option<&'a mut Self> {
        if handle == 0 {
            None
        } else {
            // SAFETY: caller guarantees `handle` uniquely points to a live `UnitClassUpgrade`.
            Some(unsafe { &mut *(handle as usize as *mut Self) })
        }
    }
}

impl Drop for UnitClassUpgrade {
    fn drop(&mut self) {
        if !self.name.rec.is_null() {
            // SAFETY: `self.name.rec` was allocated with `ee_uwstring_new` and is owned by `self`.
            unsafe { ee_uwstring_delete(self.name.rec) };
            self.name.rec = std::ptr::null_mut();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrade_allocates_initializes_levels_and_drops_cleanly() {
        let mut upg = UnitClassUpgrade::new(std::ptr::null_mut());
        assert_eq!(upg.levels, [1; 16]);
        assert_eq!(upg.total_cost, 0);
        assert!(!upg.name.rec.is_null());
        upg.fields.mMaxHitPoints = 250;
        upg.fields.mCanFireOverWalls = true;
        let rec = upg.stats_record();
        assert_eq!(rec.max_hit_points, 250);
        assert_eq!(rec.can_fire_over_walls, 1);
    }
}
