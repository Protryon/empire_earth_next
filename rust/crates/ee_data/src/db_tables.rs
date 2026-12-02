//! The database's tables of C++ objects (were the `static std::vector<T*>` members of EETerrainTable.cpp's classes:
//! `EETerrainTable::sTable`, `sCliffTable`, `EEAnimal::sTable`, `EETerrainColorTable::sTable`, and `EEButtonObject::sTable`; and EEDataPreLoading.cpp's `gMediaTable` and `gSoundObjects`): Rust owns each
//! array; C++ reads `mData[i]` and `mSize` through the record (ee/EEDatabaseTables.h, ee/EEAnimal.h,
//! ee/EETerrainColorTable.h declare the statics `extern "C"`), the loaders (ee_game gamecpp db_media.rs) fill them.
#![allow(non_upper_case_globals, non_snake_case)]

use std::ffi::c_void;
use std::ptr::{addr_of_mut, null_mut};

/// A table of object pointers Rust owns: the elements, their count and the allocation's capacity.
#[repr(C)]
pub struct EeDbPtrTable {
    pub mData: *mut *mut c_void,
    pub mSize: usize,
    pub mCapacity: usize,
}

impl EeDbPtrTable {
    pub const fn new() -> EeDbPtrTable {
        EeDbPtrTable { mData: null_mut(), mSize: 0, mCapacity: 0 }
    }

    fn with<R>(&mut self, f: impl FnOnce(&mut Vec<*mut c_void>) -> R) -> R {
        let mut v = if self.mData.is_null() {
            Vec::new()
        } else {
            // SAFETY: the parts of a Vec this table took apart below
            unsafe { Vec::from_raw_parts(self.mData, self.mSize, self.mCapacity) }
        };
        let r = f(&mut v);
        let mut v = std::mem::ManuallyDrop::new(v);
        self.mData = v.as_mut_ptr();
        self.mSize = v.len();
        self.mCapacity = v.capacity();
        r
    }

    /// `resize(n, NULL)`: new elements null, the storage kept when it shrinks.
    pub fn resize(&mut self, n: usize) {
        self.with(|v| v.resize(n, null_mut()));
    }

    pub fn len(&self) -> usize {
        self.mSize
    }

    pub fn is_empty(&self) -> bool {
        self.mSize == 0
    }

    /// The element `i` (null past the table).
    pub fn at(&self, i: usize) -> *mut c_void {
        if i < self.mSize {
            // SAFETY: an element of the table
            unsafe { *self.mData.add(i) }
        } else {
            null_mut()
        }
    }

    /// Sets the element `i` (a no-op past the table).
    pub fn set(&mut self, i: usize, p: *mut c_void) {
        if i < self.mSize {
            // SAFETY: as above
            unsafe { *self.mData.add(i) = p };
        }
    }
}

impl Default for EeDbPtrTable {
    fn default() -> Self {
        Self::new()
    }
}

/// `EETerrainTable::sTable` (db\dbterrain.dat's terrains by index).
#[no_mangle]
pub static mut ee_db_terrains: EeDbPtrTable = EeDbPtrTable::new();
/// `EETerrainTable::sCliffTable` (db\dbcliffterrain.dat's cliff terrains).
#[no_mangle]
pub static mut ee_db_cliff_terrains: EeDbPtrTable = EeDbPtrTable::new();
/// `EEAnimal::sTable` (db\dbanimals.dat's animal types).
#[no_mangle]
pub static mut ee_db_animals: EeDbPtrTable = EeDbPtrTable::new();
/// `EETerrainColorTable::sTable` (the colour palette's entries).
#[no_mangle]
pub static mut ee_db_terrain_colors: EeDbPtrTable = EeDbPtrTable::new();
/// `EEButtonObject::sTable` (db\dbbuttons.dat's button images by index).
#[no_mangle]
pub static mut ee_db_buttons: EeDbPtrTable = EeDbPtrTable::new();

/// The terrains' table (the loading thread fills it; the others read it after the load).
pub fn terrains() -> &'static mut EeDbPtrTable {
    // SAFETY: the one table; its users are the database's load, unload and readers, never at once
    unsafe { &mut *addr_of_mut!(ee_db_terrains) }
}

/// The cliff terrains' table.
pub fn cliff_terrains() -> &'static mut EeDbPtrTable {
    // SAFETY: as `terrains`
    unsafe { &mut *addr_of_mut!(ee_db_cliff_terrains) }
}

/// The animal types' table.
pub fn animals() -> &'static mut EeDbPtrTable {
    // SAFETY: as `terrains`
    unsafe { &mut *addr_of_mut!(ee_db_animals) }
}

/// The terrain colours' table.
pub fn terrain_colors() -> &'static mut EeDbPtrTable {
    // SAFETY: as `terrains`
    unsafe { &mut *addr_of_mut!(ee_db_terrain_colors) }
}

/// The button images' table.
pub fn buttons() -> &'static mut EeDbPtrTable {
    // SAFETY: as `terrains`
    unsafe { &mut *addr_of_mut!(ee_db_buttons) }
}

/// `gMediaTable` (db\dbgraphics.dat's graphic objects by media index, `EEMedia*`s: `EEMedia::Get`).
#[no_mangle]
pub static mut ee_db_media: EeDbPtrTable = EeDbPtrTable::new();
/// `gSoundObjects` (db\dbsounds.dat's sounds by index: `EESoundObject::Get`).
#[no_mangle]
pub static mut ee_db_sounds: EeDbPtrTable = EeDbPtrTable::new();

/// The media table.
pub fn media() -> &'static mut EeDbPtrTable {
    // SAFETY: as `terrains` (the pre-loading thread's loads run before any reader)
    unsafe { &mut *addr_of_mut!(ee_db_media) }
}

/// The sounds' table.
pub fn sounds() -> &'static mut EeDbPtrTable {
    // SAFETY: as `media`
    unsafe { &mut *addr_of_mut!(ee_db_sounds) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_grows_sets_and_shrinks() {
        let mut t = EeDbPtrTable::new();
        assert!(t.at(0).is_null());
        t.resize(3);
        let mut x = 5u8;
        t.set(1, &mut x as *mut u8 as *mut c_void);
        assert_eq!(t.len(), 3);
        assert!(t.at(0).is_null() && !t.at(1).is_null() && t.at(3).is_null());
        t.resize(0);
        assert!(t.is_empty() && t.mCapacity >= 3);
        t.with(|v| *v = Vec::new());
    }
}
