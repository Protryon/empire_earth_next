//! The database's tables of game objects (were the `static std::vector<T*>` members of EETerrainTable.cpp's classes:
//! `EETerrainTable::sTable`, `sCliffTable`, `EEAnimal::sTable`, `EETerrainColorTable::sTable`, and
//! `EEButtonObject::sTable`; and EEDataPreLoading.cpp's `gMediaTable`).

use crate::tables::EeDataAnimalFields;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::RwLock;

/// A table of object pointers owned by Rust (stored as opaque addresses so `ee_data` stays 100% safe), with an index
/// of the addresses it holds ([`EeDbPtrTable::contains`] without a scan).
pub struct EeDbPtrTable(RwLock<PtrTable>);

struct PtrTable {
    items: Vec<usize>,
    /// each non-null address in `items` and how many slots hold it
    held: BTreeMap<usize, u32>,
}

impl PtrTable {
    fn hold(&mut self, p: usize) {
        if p != 0 {
            *self.held.entry(p).or_insert(0) += 1;
        }
    }
    fn release(&mut self, p: usize) {
        if let Some(n) = self.held.get_mut(&p) {
            *n -= 1;
            if *n == 0 {
                self.held.remove(&p);
            }
        }
    }
}

impl EeDbPtrTable {
    pub const fn new() -> EeDbPtrTable {
        EeDbPtrTable(RwLock::new(PtrTable { items: Vec::new(), held: BTreeMap::new() }))
    }

    /// `resize(n, NULL)`: new elements null, the storage kept when it shrinks.
    pub fn resize(&self, n: usize) {
        let mut t = self.0.write().unwrap();
        while t.items.len() > n {
            let p = t.items.pop().unwrap_or(0);
            t.release(p);
        }
        t.items.resize(n, 0);
    }

    pub fn len(&self) -> usize {
        self.0.read().unwrap().items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.read().unwrap().items.is_empty()
    }

    /// The element `i` (null past the table).
    pub fn at(&self, i: usize) -> *mut c_void {
        self.0.read().unwrap().items.get(i).copied().unwrap_or(0) as *mut c_void
    }

    /// Whether some element is the object whose handle (address) is `handle` (never for 0).
    pub fn contains(&self, handle: u64) -> bool {
        handle != 0 && self.0.read().unwrap().held.contains_key(&(handle as usize))
    }

    /// Sets the element `i` (a no-op past the table).
    pub fn set(&self, i: usize, p: *mut c_void) {
        let mut t = self.0.write().unwrap();
        if let Some(&old) = t.items.get(i) {
            t.release(old);
            t.items[i] = p as usize;
            t.hold(p as usize);
        }
    }

    /// Snapshot of all pointers in the table.
    pub fn snapshot(&self) -> Vec<*mut c_void> {
        self.0.read().unwrap().items.iter().map(|&p| p as *mut c_void).collect()
    }
}

impl Default for EeDbPtrTable {
    fn default() -> Self {
        Self::new()
    }
}

static TERRAINS: EeDbPtrTable = EeDbPtrTable::new();
static CLIFF_TERRAINS: EeDbPtrTable = EeDbPtrTable::new();
static ANIMALS: AnimalTable = AnimalTable(RwLock::new(Vec::new()));
static TERRAIN_COLORS: EeDbPtrTable = EeDbPtrTable::new();
static BUTTONS: EeDbPtrTable = EeDbPtrTable::new();
static MEDIA: EeDbPtrTable = EeDbPtrTable::new();

/// One loaded dbanimals.dat row. The game owns the media references until unload.
#[derive(Default)]
pub struct Animal {
    pub fields: EeDataAnimalFields,
    pub media: usize,
    pub sounds: Vec<usize>,
    pub list: Vec<i32>,
}

/// Rows are loaded in file order. A live herd uses slot + 1 so that zero
/// remains the absent handle, even for the first animal. Saves use mAnimalID.
#[derive(Default)]
pub struct AnimalTable(RwLock<Vec<Animal>>);

impl AnimalTable {
    pub fn push(&self, row: Animal) {
        self.0.write().unwrap().push(row);
    }

    /// Release media outside the table lock, in reverse load order.
    pub fn take(&self) -> Vec<Animal> {
        std::mem::take(&mut *self.0.write().unwrap())
    }

    pub fn handle(&self, slot: i32) -> u64 {
        if slot >= 0 && (slot as usize) < self.0.read().unwrap().len() {
            slot as u64 + 1
        } else {
            0
        }
    }

    pub fn fields(&self, handle: u64) -> Option<EeDataAnimalFields> {
        let index = usize::try_from(handle.checked_sub(1)?).ok()?;
        self.0.read().unwrap().get(index).map(|a| a.fields)
    }

    pub fn media(&self, handle: u64) -> Option<usize> {
        let index = usize::try_from(handle.checked_sub(1)?).ok()?;
        self.0.read().unwrap().get(index).map(|a| a.media)
    }

    fn find_id(&self, unit_type: i32) -> Option<i32> {
        self.0
            .read()
            .unwrap()
            .iter()
            .rev()
            .find(|row| row.fields.mUnitType == unit_type)
            .map(|row| row.fields.mAnimalID)
    }
}

/// `EEAnimal::Find` selects the last matching unit type, including ID zero.
pub fn find_animal_id(unit_type: i32) -> Option<i32> {
    ANIMALS.find_id(unit_type)
}

/// `EETerrainTable::sTable` (db\dbterrain.dat's terrains by index).
pub fn terrains() -> &'static EeDbPtrTable {
    &TERRAINS
}

/// `EETerrainTable::sCliffTable` (db\dbcliffterrain.dat's cliff terrains).
pub fn cliff_terrains() -> &'static EeDbPtrTable {
    &CLIFF_TERRAINS
}

/// `EEAnimal::sTable` (db\dbanimals.dat's animal types).
pub fn animals() -> &'static AnimalTable {
    &ANIMALS
}

/// `EETerrainColorTable::sTable` (the colour palette's entries).
pub fn terrain_colors() -> &'static EeDbPtrTable {
    &TERRAIN_COLORS
}

/// `EEButtonObject::sTable` (db\dbbuttons.dat's button images by index).
pub fn buttons() -> &'static EeDbPtrTable {
    &BUTTONS
}

/// `gMediaTable` (db\dbgraphics.dat's graphic objects by media index, `EEMedia*`s: `EEMedia::Get`).
pub fn media() -> &'static EeDbPtrTable {
    &MEDIA
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_loaded_matching_animal_retains_its_record_id() {
        let table = AnimalTable::default();
        assert_eq!(table.handle(0), 0);
        for (ty, id) in [(7, 10), (7, 0), (8, 40)] {
            table.push(Animal {
                fields: EeDataAnimalFields { mUnitType: ty, mAnimalID: id, ..Default::default() },
                media: 19,
                ..Default::default()
            });
            assert_eq!(table.find_id(ty), Some(id));
        }
        assert_eq!(table.find_id(7), Some(0));
        assert_eq!(table.find_id(9), None);
        let first = table.handle(0);
        assert_ne!(first, 0);
        assert_eq!(table.fields(first).unwrap().mAnimalID, 10);
        assert_eq!(table.media(first), Some(19));
        assert_eq!(table.handle(-1), 0);
        assert_eq!(table.handle(3), 0);
        assert_eq!(table.fields(0), None);
        assert_eq!(table.fields(u64::MAX), None);
        assert_eq!(table.take().len(), 3);
        assert_eq!(table.fields(first), None);
        assert_eq!(table.media(first), None);
        assert_eq!(table.find_id(7), None);
    }

    #[test]
    fn a_table_grows_sets_and_shrinks() {
        let t = EeDbPtrTable::new();
        assert!(t.at(0).is_null());
        t.resize(3);
        let mut x = 5u8;
        t.set(1, &mut x as *mut u8 as *mut c_void);
        assert_eq!(t.len(), 3);
        assert!(t.at(0).is_null() && !t.at(1).is_null() && t.at(3).is_null());
        t.resize(0);
        assert!(t.is_empty());
    }

    #[test]
    fn the_index_follows_sets_and_shrinks() {
        let t = EeDbPtrTable::new();
        let (x, y) = (0x10u64, 0x20u64);
        let at = |h: u64| std::ptr::without_provenance_mut::<u8>(h as usize).cast();
        t.resize(3);
        t.set(0, at(x));
        t.set(2, at(x));
        assert!(t.contains(x) && !t.contains(y) && !t.contains(0));
        t.set(0, at(y));
        assert!(t.contains(x) && t.contains(y), "slot 2 still holds x");
        t.resize(1);
        assert!(!t.contains(x) && t.contains(y));
    }
}
