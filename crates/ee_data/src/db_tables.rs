//! The database's tables of game objects (`EEAnimal::sTable`, `EEButtonObject::sTable`) and the index of the loaded
//! graphics (EEDataPreLoading.cpp's `gMediaTable`). The game owns its terrain tables (`gamecpp/db_media.rs`).

use crate::keys::KeyIssuer;
use crate::tables::EeDataAnimalFields;
use std::sync::{Arc, RwLock};

/// The loaded graphic rows' keys by media index. The rows belong to the session's graphic library, which issues the
/// keys. An empty row has key 0.
#[derive(Default)]
pub struct MediaTable(RwLock<Vec<usize>>);

impl MediaTable {
    /// Replace the whole table.
    pub fn replace(&self, keys: Vec<usize>) {
        *self.0.write().unwrap() = keys;
    }

    pub fn len(&self) -> usize {
        self.0.read().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.read().unwrap().is_empty()
    }

    /// The row at `index` (0: empty or past the table).
    pub fn at(&self, index: usize) -> usize {
        self.0.read().unwrap().get(index).copied().unwrap_or(0)
    }

    /// Whether `key` is in the table now.
    pub fn contains(&self, key: usize) -> bool {
        key != 0 && self.0.read().unwrap().contains(&key)
    }

    pub fn snapshot(&self) -> Vec<usize> {
        self.0.read().unwrap().clone()
    }
}

static ANIMALS: AnimalTable = AnimalTable(RwLock::new(Vec::new()));
static BUTTONS: ButtonTable = ButtonTable(RwLock::new(ButtonRows { rows: Vec::new(), keys: KeyIssuer::new() }));
static MEDIA: MediaTable = MediaTable(RwLock::new(Vec::new()));

/// Each command image owns its renderer reference and immutable database metadata.
pub trait Button: Send + Sync {
    fn fields(&self) -> crate::tables::EeDataButtonFields;
    fn name(&self) -> &std::ffi::CStr;
    fn count(&self) -> u32;
    fn load_media(&self, load: bool) -> i32;
}

#[derive(Default)]
struct ButtonRows {
    rows: Vec<Option<ButtonRow>>,
    keys: KeyIssuer<ButtonKey>,
}

/// A loaded button and the key its slot got for it.
#[derive(Clone)]
struct ButtonRow {
    key: ButtonKey,
    button: Arc<dyn Button>,
}

crate::issued_keys! {
    ButtonKey = Button;
}

/// Resolve identities to shared owners before calling any media services.
#[derive(Default)]
pub struct ButtonTable(RwLock<ButtonRows>);

impl ButtonTable {
    /// Keep the game in control of media teardown, including texture release.
    pub(crate) fn simulation_rows(&self) -> Vec<Option<crate::tables::ButtonRef>> {
        self.0
            .read()
            .unwrap()
            .rows
            .iter()
            .map(|slot| slot.as_ref().map(|r| (r.key.raw(), Arc::downgrade(&r.button))))
            .collect()
    }

    pub fn reset(&self, count: usize) {
        let old = std::mem::replace(&mut self.0.write().unwrap().rows, vec![None; count]);
        // Texture destruction may itself look up another database object.
        for row in old {
            drop(row);
        }
    }

    pub fn set(&self, index: usize, row: impl Button + 'static) {
        let button: Arc<dyn Button> = Arc::new(row);
        let mut table = self.0.write().unwrap();
        let ButtonRows { rows, keys } = &mut *table;
        let Some(slot) = rows.get_mut(index) else { return };
        let old = slot.replace(ButtonRow { key: keys.issue(), button });
        // The old row's destructor may look at this table.
        drop(table);
        drop(old);
    }

    pub fn at(&self, index: usize) -> usize {
        self.0.read().unwrap().rows.get(index).and_then(Option::as_ref).map_or(0, |row| row.key.raw())
    }

    pub fn lookup(&self, handle: usize) -> Option<Arc<dyn Button>> {
        self.0.read().unwrap().rows.iter().flatten().find(|row| row.key.raw() == handle).map(|row| row.button.clone())
    }

    pub fn snapshot(&self) -> Vec<Arc<dyn Button>> {
        self.0.read().unwrap().rows.iter().flatten().map(|row| row.button.clone()).collect()
    }
}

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
    pub(crate) fn simulation_rows(&self) -> Vec<(EeDataAnimalFields, usize)> {
        self.0.read().unwrap().iter().map(|row| (row.fields, row.media)).collect()
    }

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

/// `EEAnimal::sTable` (db\dbanimals.dat's animal types).
pub fn animals() -> &'static AnimalTable {
    &ANIMALS
}

/// `EEButtonObject::sTable` (db\dbbuttons.dat's button images by index).
pub fn buttons() -> &'static ButtonTable {
    &BUTTONS
}

/// `gMediaTable` (dbgraphics' graphic rows by media index: `EEMedia::Get`).
pub fn media() -> &'static MediaTable {
    &MEDIA
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_texture_cleanup_can_reenter_the_table() {
        struct Image(std::sync::Weak<ButtonTable>);
        impl Button for Image {
            fn fields(&self) -> crate::tables::EeDataButtonFields {
                Default::default()
            }
            fn name(&self) -> &std::ffi::CStr {
                c"test"
            }
            fn count(&self) -> u32 {
                0
            }
            fn load_media(&self, _: bool) -> i32 {
                0
            }
        }
        impl Drop for Image {
            fn drop(&mut self) {
                let table = self.0.upgrade().unwrap();
                assert!(table.0.try_read().is_ok());
            }
        }

        let table = Arc::new(ButtonTable::default());
        let image = || Image(Arc::downgrade(&table));
        table.reset(1);
        table.set(1, image());
        assert!(table.snapshot().is_empty());
        table.set(0, image());
        let first = table.at(0);
        table.set(0, image());
        assert!(table.lookup(first).is_none());
        assert!(table.lookup(table.at(0)).is_some());
        table.reset(0);
        assert_eq!(table.at(0), 0);
    }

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
    fn the_media_table_holds_only_the_last_catalog() {
        let t = MediaTable::default();
        assert_eq!((t.at(0), t.is_empty()), (0, true));
        t.replace(vec![0, 7, 7]);
        assert_eq!((t.len(), t.at(0), t.at(2), t.at(3)), (3, 0, 7, 0));
        assert!(t.contains(7) && !t.contains(8) && !t.contains(0));
        t.replace(vec![8]);
        assert!(!t.contains(7) && t.contains(8));
        assert_eq!(t.snapshot(), [8]);
    }
}
