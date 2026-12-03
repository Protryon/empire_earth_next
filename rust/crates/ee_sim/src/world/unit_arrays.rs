//! `EEComplexUnit`'s containers as Rust-owned arrays (units round 18; were `std::vector`s and `std::deque`s): the
//! record's `Ee*Array` members (unit_fields.rs), each a pointer, a count and a capacity. Rust grows, erases and frees
//! them through a `Vec` made of their parts; C++ reads `mData[i]` and `mCount` in place. The constructor zeroes them
//! (`init`), the destructor frees them (`ee_units_cu_arrays_free`). A `std::vector`'s `clear()` kept its storage, so
//! does [`RawArray::clear`].

use std::mem::ManuallyDrop;
use std::ptr::null_mut;

use super::map_fields::{EeMapColoredRectangle, EeMapColoredRectangleArray, EeMapTileRun, EeMapTileRunArray};
use super::unit_fields::*;
use crate::tech::calamity_record::{EeCalamityArray, EeCalamityClassArray, EeCxxCalamity, EeCxxCalamityClass};

/// An array member's parts.
pub trait RawArray {
    type T: Copy;
    fn parts(&mut self) -> (&mut *mut Self::T, &mut usize, &mut usize);
    fn data(&self) -> (*mut Self::T, usize);

    /// The elements.
    fn as_slice(&self) -> &[Self::T] {
        let (data, count) = self.data();
        if data.is_null() || count == 0 {
            return &[];
        }
        // SAFETY: `count` initialized elements at `data`, owned by the array
        unsafe { std::slice::from_raw_parts(data, count) }
    }
    /// The elements, writable.
    fn as_mut_slice(&mut self) -> &mut [Self::T] {
        let (data, count) = self.data();
        if data.is_null() || count == 0 {
            return &mut [];
        }
        // SAFETY: as above
        unsafe { std::slice::from_raw_parts_mut(data, count) }
    }
    fn len(&self) -> usize {
        self.data().1
    }
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// `f` on the array as a `Vec` (its storage kept or handed back).
    fn with<R>(&mut self, f: impl FnOnce(&mut Vec<Self::T>) -> R) -> R {
        let (data, count, capacity) = self.parts();
        let mut v = if data.is_null() || *capacity == 0 {
            Vec::new()
        } else {
            // SAFETY: the parts of a Vec this module made (or zeroed: handled above)
            unsafe { Vec::from_raw_parts(*data, *count, *capacity) }
        };
        let r = f(&mut v);
        let mut v = ManuallyDrop::new(v);
        *capacity = v.capacity();
        *count = v.len();
        *data = if *capacity == 0 { null_mut() } else { v.as_mut_ptr() };
        r
    }
    fn push(&mut self, value: Self::T) {
        self.with(|v| v.push(value));
    }
    fn insert(&mut self, at: usize, value: Self::T) {
        self.with(|v| v.insert(at, value));
    }
    fn remove(&mut self, at: usize) {
        self.with(|v| {
            v.remove(at);
        });
    }
    fn clear(&mut self) {
        self.with(|v| v.clear());
    }
    /// `*this = other` (the elements copied, this array's storage reused)
    fn assign(&mut self, other: &[Self::T]) {
        self.with(|v| {
            v.clear();
            v.extend_from_slice(other);
        });
    }
    /// The storage freed, the array zeroed.
    fn free(&mut self) {
        self.with(|v| *v = Vec::new());
    }
    /// The parts zeroed without freeing (the constructor's: the member is not yet initialized).
    fn init(&mut self) {
        let (data, count, capacity) = self.parts();
        *data = null_mut();
        *count = 0;
        *capacity = 0;
    }
}

macro_rules! raw_array {
    ($name:ident, $t:ty) => {
        impl RawArray for $name {
            type T = $t;
            fn parts(&mut self) -> (&mut *mut $t, &mut usize, &mut usize) {
                (&mut self.mData, &mut self.mCount, &mut self.mCapacity)
            }
            fn data(&self) -> (*mut $t, usize) {
                (self.mData, self.mCount)
            }
        }
    };
}

raw_array!(EeUnitsComplexUnitArray, *mut EeCxxComplexUnit);
raw_array!(EeUnitsProductionArray, EeUnitsProductionEntry);
raw_array!(EeUnitsLongArray, std::os::raw::c_long);
raw_array!(EeUnitsTileArray, EeUnitsTilePoint);
raw_array!(EeUnitsUnitArray, *mut EeCxxUnit);
raw_array!(EeUnitsIgnoredArray, EeUnitsIgnoredTarget);
raw_array!(EeMapColoredRectangleArray, EeMapColoredRectangle);
raw_array!(EeMapTileRunArray, EeMapTileRun);
raw_array!(EeCalamityArray, *mut EeCxxCalamity);
raw_array!(EeCalamityClassArray, *mut EeCxxCalamityClass);

/// The constructor's: every array zeroed.
pub fn init(f: &mut EeUnitsComplexUnitFields) {
    f.mCargo.init();
    f.mBuildQueue.init();
    f.mHeldUnits.init();
    f.mUnitVariables.init();
    f.mBoundedPathTiles.init();
    f.mCitizenBuildQueue.init();
    f.mIgnoredTargets.init();
}

/// The destructor's: every array freed.
pub fn free(f: &mut EeUnitsComplexUnitFields) {
    f.mCargo.free();
    f.mBuildQueue.free();
    f.mHeldUnits.free();
    f.mUnitVariables.free();
    f.mBoundedPathTiles.free();
    f.mCitizenBuildQueue.free();
    f.mIgnoredTargets.free();
}

/// `EEComplexUnit::~EEComplexUnit`'s (after its FreeNode): the containers' storage freed.
///
/// # Safety
/// `unit` is a live `EEComplexUnit` (as `RTSUnit*`).
#[no_mangle]
pub unsafe extern "C" fn ee_units_cu_arrays_free(unit: *mut std::ffi::c_void) {
    // SAFETY: the caller's contract; the record at the complex head's offset
    free(unsafe { &mut *((unit as usize + super::heads::COMPLEX_UNIT_FIELDS) as *mut EeUnitsComplexUnitFields) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_erases_and_frees() {
        let mut f = EeUnitsComplexUnitFields::default();
        init(&mut f);
        assert!(f.mCargo.is_empty());
        for i in 1..=5usize {
            f.mCargo.push(i as *mut EeCxxComplexUnit);
        }
        f.mCargo.remove(1);
        f.mCargo.insert(0, 9 as *mut _);
        let cargo: Vec<usize> = f.mCargo.as_slice().iter().map(|&c| c as usize).collect();
        assert_eq!(cargo, [9, 1, 3, 4, 5]);
        f.mCargo.clear();
        assert!(f.mCargo.is_empty() && f.mCargo.mCapacity > 0);
        free(&mut f);
        assert!(f.mCargo.mData.is_null() && f.mCargo.mCapacity == 0);
    }
}
