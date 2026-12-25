//! The loaded database: the tables and rules every reader sees, and the media only the game's unload releases.
//!
//! The tables are a published snapshot. A reader takes the current one and holds no lock while it uses it; a loader
//! replaces what it changes. The simulation gets its own reference at the load ([`ee_sim::World::install_data`]).

use crate::app::ambient::EeAppAmbientRecord;
use crate::preload_media::{SongTable, SoundTable};
use ee_data::db_tables::{Button, ButtonKey};
use ee_data::keys::KeyIssuer;
use ee_data::rules::Overrides;
use ee_data::tables::SimulationData;
use parking_lot::RwLock;
use std::sync::{Arc, LazyLock};

#[derive(Default)]
struct Database {
    tables: Arc<SimulationData>,
    terrains: Arc<super::db_media::TerrainTables>,
    sounds: Arc<SoundTable>,
    songs: Arc<SongTable>,
    ambient: Arc<Vec<Option<EeAppAmbientRecord>>>,
    /// The command images `tables` names weakly.
    buttons: Vec<Arc<dyn Button>>,
    button_keys: KeyIssuer<ButtonKey>,
    /// The media the animal types hold, in load order.
    /// EE-SIM's `--set` values, for the rules documents the loader reads.
    overrides: Overrides,
}

/// The published tables. Their lock stays: every thread reads them while a load can publish others. A reader copies an
/// `Arc` under it.
static DATABASE: LazyLock<RwLock<Database>> = LazyLock::new(RwLock::default);

/// The tables and rules as the last load left them.
pub(crate) fn data() -> Arc<SimulationData> {
    DATABASE.read().tables.clone()
}

/// Changes the published tables. `change` must not read them itself.
pub(crate) fn edit<R>(change: impl FnOnce(&mut SimulationData) -> R) -> R {
    change(Arc::make_mut(&mut DATABASE.write().tables))
}

/// The terrains, their colours and the cliffs as the last load left them.
pub(super) fn terrains() -> Arc<super::db_media::TerrainTables> {
    DATABASE.read().terrains.clone()
}

/// Changes the published terrain tables. `change` must not read them itself.
pub(super) fn edit_terrains<R>(change: impl FnOnce(&mut super::db_media::TerrainTables) -> R) -> R {
    change(Arc::make_mut(&mut DATABASE.write().terrains))
}

/// The sounds as the last load left them.
pub(crate) fn sounds() -> Arc<SoundTable> {
    DATABASE.read().sounds.clone()
}

/// Replaces the sounds. The old rows unload their samples after the lock is released.
pub(crate) fn set_sounds(table: SoundTable) {
    let old = std::mem::replace(&mut DATABASE.write().sounds, Arc::new(table));
    drop(old);
}

/// The songs as the last load left them.
pub(crate) fn songs() -> Arc<SongTable> {
    DATABASE.read().songs.clone()
}

pub(crate) fn set_songs(table: SongTable) {
    let old = std::mem::replace(&mut DATABASE.write().songs, Arc::new(table));
    drop(old);
}

/// The ambient sounds' records by slot, as the last load left them.
#[cfg(not(test))]
pub(crate) fn ambient() -> Arc<Vec<Option<EeAppAmbientRecord>>> {
    DATABASE.read().ambient.clone()
}

pub(super) fn set_ambient(records: Vec<Option<EeAppAmbientRecord>>) {
    DATABASE.write().ambient = Arc::new(records);
}

/// Replaces the command images. An old one gives its texture back after the lock is released.
pub(crate) fn set_buttons(images: Vec<Arc<dyn Button>>) {
    let old = {
        let mut db = DATABASE.write();
        let db = &mut *db;
        let rows = images.iter().map(|image| Some((db.button_keys.issue().raw(), Arc::downgrade(image)))).collect();
        Arc::make_mut(&mut db.tables).buttons = rows;
        std::mem::replace(&mut db.buttons, images)
    };
    drop(old);
}

pub(crate) fn overrides() -> Overrides {
    DATABASE.read().overrides.clone()
}

/// The values as a load left them, each with what became of it.
pub(crate) fn set_overrides(overrides: Overrides) {
    DATABASE.write().overrides = overrides;
}

pub(crate) fn add_override(spec: &[u8]) -> Result<(), ee_data::text::Failure> {
    DATABASE.write().overrides.add(spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reader_keeps_the_tables_it_took_and_sees_the_next_ones() {
        let took = data();
        edit(|data| data.media = vec![0, 7]);
        assert_eq!((took.media_handle(1), data().media_handle(1), data().media_handle(2)), (0, 7, 0));
        edit(|data| data.media.clear());
        assert_eq!(data().media_handle(1), 0);
    }
}
