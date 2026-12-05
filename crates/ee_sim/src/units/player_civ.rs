//! A player's civilization record (`EECivilization`, which `EEPlayer` holds as `mCivilization`; player/tech round 8).
//! The class derives from [`EeGameCivFields`] and adds nothing: its two upgrade lists (were two
//! `std::vector<EECivUpgrade>`) are Rust-owned arrays ([`EeCivUpgradeList`]), its name a `UWideString` handle
//! (xtask split.rs `CPP_VALUES`: the handle's constructor and destructor run as the class's base does). The bodies
//! are ee_game civilization.rs's; the lists' storage is here, freed by the class's destructor
//! ([`ee_civ_free`]).

use std::ffi::c_ulong;

use ee_base::ustring::EeUWideStringObj;

/// A civilization's upgrade list: its elements (a Rust `Vec<u32>`'s buffer: null when it never had one), count and
/// capacity. C++ reads `mItems[i]` and `mCount`; it changes a list only through [`ee_civ_upgrades_clear`].
#[repr(C)]
#[allow(non_snake_case)]
#[derive(Debug)]
pub struct EeCivUpgradeList {
    pub mItems: *mut u32,
    pub mCount: usize,
    pub mCapacity: usize,
}

impl Default for EeCivUpgradeList {
    fn default() -> Self {
        EeCivUpgradeList { mItems: std::ptr::null_mut(), mCount: 0, mCapacity: 0 }
    }
}

impl EeCivUpgradeList {
    /// The upgrades in order.
    pub fn as_slice(&self) -> &[u32] {
        if self.mItems.is_null() {
            &[]
        } else {
            // SAFETY: the buffer holds mCount initialised elements (the Vec's)
            unsafe { std::slice::from_raw_parts(self.mItems, self.mCount) }
        }
    }

    /// The list changed as a `Vec` (its buffer kept by the record afterwards).
    fn with<R>(&mut self, f: impl FnOnce(&mut Vec<u32>) -> R) -> R {
        let mut v = if self.mItems.is_null() {
            Vec::new()
        } else {
            // SAFETY: the parts of a Vec<u32> this record took over (below)
            unsafe { Vec::from_raw_parts(self.mItems, self.mCount, self.mCapacity) }
        };
        let r = f(&mut v);
        let mut v = std::mem::ManuallyDrop::new(v);
        (self.mItems, self.mCount, self.mCapacity) =
            if v.capacity() == 0 { (std::ptr::null_mut(), 0, 0) } else { (v.as_mut_ptr(), v.len(), v.capacity()) };
        r
    }

    /// `push_back`.
    pub fn push(&mut self, upgrade: u32) {
        self.with(|v| v.push(upgrade));
    }

    /// `clear()` (the buffer kept, as the vector's).
    pub fn clear(&mut self) {
        self.with(|v| v.clear());
    }

    /// The buffer freed (the destructor's).
    pub fn free(&mut self) {
        self.with(|v| *v = Vec::new());
    }
}

/// `EECivilization`'s members (their C++ names; the class's only base, so a civilization's address is its record's).
#[repr(C)]
#[allow(non_snake_case)]
#[derive(Debug)]
pub struct EeGameCivFields {
    /// the bought upgrades (saved)
    pub mPurchasedUpgrades: EeCivUpgradeList,
    /// the bought upgrades of the deferred kind a loaded game applies at its first tick (`Reapply`, `ApplyDeferred`)
    pub mDeferredUpgrades: EeCivUpgradeList,
    /// the civilization's name (saved)
    pub mName: EeUWideStringObj,
    /// the points left to spend (`unsigned long`: they wrap as the C++'s did)
    pub mAvailablePoints: c_ulong,
    pub mMaxPoints: c_ulong,
    pub mNoPointsAdded: bool,
    pub mUnchanged: bool,
}

impl Default for EeGameCivFields {
    /// empty lists, a null name handle (no text: the test fakes' state; the C++ constructor makes the record)
    fn default() -> Self {
        EeGameCivFields {
            mPurchasedUpgrades: EeCivUpgradeList::default(),
            mDeferredUpgrades: EeCivUpgradeList::default(),
            mName: EeUWideStringObj { rec: std::ptr::null_mut() },
            mAvailablePoints: 0,
            mMaxPoints: 0,
            mNoPointsAdded: false,
            mUnchanged: false,
        }
    }
}

/// `mList.clear()` (the C++'s clears: the builder's, the editor's).
///
/// # Safety
/// `list` is a live civilization's list.
#[no_mangle]
pub unsafe extern "C" fn ee_civ_upgrades_clear(list: *mut EeCivUpgradeList) {
    // SAFETY: the caller's contract
    unsafe { (*list).clear() };
}

/// `~EECivilization()`'s: the two lists' buffers freed (the name is the handle's destructor's).
///
/// # Safety
/// `civilization` is a civilization being destroyed.
#[no_mangle]
pub unsafe extern "C" fn ee_civ_free(civilization: *mut EeGameCivFields) {
    // SAFETY: the caller's contract
    unsafe {
        (*civilization).mPurchasedUpgrades.free();
        (*civilization).mDeferredUpgrades.free();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_keeps_its_upgrades_and_frees_its_buffer() {
        let mut l = EeCivUpgradeList::default();
        assert!(l.as_slice().is_empty());
        l.push(7);
        l.push(0x30001);
        assert_eq!(l.as_slice(), &[7, 0x30001]);
        l.clear();
        assert!(l.as_slice().is_empty() && !l.mItems.is_null());
        l.push(3);
        assert_eq!(l.as_slice(), &[3]);
        l.free();
        assert!(l.mItems.is_null() && l.mCount == 0 && l.mCapacity == 0);
    }
}
