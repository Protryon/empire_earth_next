//! The data pre-loading thread's media objects' bodies (world lane round 2): the graphic object table's dump and
//! delete and the turret part lookup (`EEGraphicObject`), the graphic effects' links, dump, unload and random graphic
//! (`EEGraphicEffect`), the sound table's dump and unload and a one-shot play (`EESoundObject`), the music table's
//! "New Music.txt" override and shared per-epoch songs.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::gamecpp::database;
use ee_audio::sound::conductorobj::{ConductorError, ConductorId};
use ee_audio::sound::managerobj::{Node, SoundManagerId};
use ee_base::fs::{FileHandle, FsFile};
use ee_base::ustring::ByteText;
use ee_data::keys::KeyIssuer;
use ee_data::media::MediaUse;
use ee_sim::ids::SoundInstanceHandle;
use ee_sim::units::audio::{Audio, SoundRecord, Sounds, VoiceAction};
use ee_sim::world::environment::Environment;
use ee_sim::world::unit_class_fields::SoundObjectHandle;

use ee_data::tables::EeDataSoundFields;
use ee_render::gfx::gobj_media::{self, GraphicMedia};

use ee_base::fs::ResultCode as _;
#[cfg(test)]
use ee_sim::geom::graphic::Tags;
#[cfg(test)]
use ee_sim::geom::model_handle::ModelHandle;
#[cfg(test)]
use ee_sim::world::unit_fields::EeUnitsWheel;

type P = usize;

// ---- Rust-allocated EEGraphicObject, EEGraphicEffect, EEMusicObject

pub use ee_sim::geom::graphic_store::EeGameGraphicObject;
#[cfg(test)]
use ee_sim::geom::graphic_store::{EeOrbital, EeTurretPart};
use ee_sim::geom::graphic_store::{
    GraphicAllocation, GraphicLibrary, GraphicMediaLoader, GraphicParts, GraphicRow, GraphicTable, GRAPHIC_NAMES,
};
/// A song shared by the epoch catalog and the music thread.
pub(crate) struct EeGameMusicObject {
    key: SongKey,
    pub(crate) fields: ee_data::tables::EeDataMusicFields,
    usage: MediaUse,
    filename: Box<[u8]>,
    score_id: AtomicI32,
}

use ee_sim::geom::collision::CollisionStore;

fn load_graphic(row: &GraphicRow) -> Result<(), i32> {
    let loader = row.media.as_ref().expect("game graphic without a media loader");
    match loader.load(row) {
        0 => Ok(()),
        status => Err(status),
    }
}

/// Media I/O lives entirely on the game side. The row is pinned through the
/// entire operation, including callbacks which replace the active table.
fn use_graphic(row: &GraphicRow, load: bool) -> i32 {
    if load {
        ee_data::media::acquire(&row.usage, &MEDIA_LOCK, || load_graphic(row), || {}, false).err().unwrap_or(0)
    } else {
        let loader = row.media.as_ref().expect("game graphic without a media loader");
        ee_data::media::release(&row.usage, &MEDIA_LOCK, || loader.unload(row));
        0
    }
}

pub(crate) fn release_retired(graphics: &GraphicLibrary) {
    for row in graphics.take_retired() {
        if row.usage.count() != 0 && !row.storage.is_poisoned() {
            row.usage.set_count(1);
            use_graphic(&row, false);
        }
    }
}

thread_local! {
    // Only the preloader's edit and the output callbacks it invokes on this thread can add to this batch.
    // Other threads use the ordinary acquire, including its wait for a first load in progress.
    static PENDING_GRAPHICS: std::cell::RefCell<Option<Vec<Arc<GraphicRow>>>> = const { std::cell::RefCell::new(None) };
}

/// Reserve graphic uses during a world edit, then load their models and textures in request order
/// once the writer is released. Nested edits share the outer batch.
pub(crate) fn with_graphic_loads_deferred<R>(graphics: &GraphicLibrary, edit: impl FnOnce() -> R) -> R {
    if PENDING_GRAPHICS.with_borrow(Option::is_some) {
        return edit();
    }
    // Complete the reservations even if the edit unwinds. Take the batch out before calling any loaders.
    struct Finish<'a>(&'a GraphicLibrary);
    impl Drop for Finish<'_> {
        fn drop(&mut self) {
            for row in PENDING_GRAPHICS.take().expect("active preload batch") {
                finish_graphic(&row);
            }
            release_retired(self.0);
        }
    }
    PENDING_GRAPHICS.set(Some(Vec::new()));
    let _finish = Finish(graphics);
    edit()
}

fn finish_graphic(row: &GraphicRow) {
    // Preload requests have no synchronous error consumer. Like the ordinary graphic load, keep
    // the counted use on failure so that the matching release still balances it.
    let _ = ee_data::media::finish_acquire(&row.usage, &MEDIA_LOCK, load_graphic(row), || {}, false);
}

// A release or a model read in the edit that reserved this row must
// complete its own load. Never run the loader inside the batch borrow.
fn finish_pending(row: &Arc<GraphicRow>) {
    let pending = PENDING_GRAPHICS.with_borrow_mut(|batch| {
        let rows = batch.as_mut()?;
        let index = rows.iter().position(|r| Arc::ptr_eq(r, row))?;
        Some(rows.remove(index))
    });
    if let Some(pending) = pending {
        finish_graphic(&pending);
    }
}

fn wait_for_graphic(row: &Arc<GraphicRow>) {
    finish_pending(row);
    ee_data::media::wait_loaded(&row.usage, &MEDIA_LOCK);
}

fn request_graphic(row: &Arc<GraphicRow>, load: bool) -> i32 {
    use ee_data::media::{begin_acquire, wait_loaded, Acquired};
    if !PENDING_GRAPHICS.with_borrow(Option::is_some) {
        return use_graphic(row, load);
    }
    if !load {
        finish_pending(row);
        return use_graphic(row, false);
    }
    match begin_acquire(&row.usage, &MEDIA_LOCK) {
        Acquired::First => PENDING_GRAPHICS.with_borrow_mut(|batch| {
            batch.as_mut().expect("active preload batch").push(row.clone());
        }),
        Acquired::Later => {
            let ours = row.usage.is_loading()
                && PENDING_GRAPHICS
                    .with_borrow(|batch| batch.as_ref().is_some_and(|rows| rows.iter().any(|r| Arc::ptr_eq(r, row))));
            if !ours {
                wait_loaded(&row.usage, &MEDIA_LOCK);
            }
        }
    }
    0
}

pub(crate) fn graphic_request(graphics: &GraphicLibrary, row: Arc<GraphicRow>, load: bool) -> i32 {
    let result = request_graphic(&row, load);
    drop(row);
    release_retired(graphics);
    result
}

/// Effect references do not propagate individual media errors.
pub(crate) fn effect_graphic(graphics: &GraphicLibrary, row: Arc<GraphicRow>, load: bool) {
    graphic_request(graphics, row, load);
}

// Legacy media callbacks only carry a row key. Its catalog tells which
// session issued it, even if a different session has loaded its own table.
// Hold neither the index lock nor a world borrow during a media callback.
#[derive(Clone)]
struct MediaRows {
    graphics: std::sync::Weak<GraphicLibrary>,
    effects: std::sync::Weak<ee_sim::world::graphic_effects::GraphicEffects>,
}

/// The sessions with media rows by the catalog their keys are numbered in. Catalog 0 belongs to unregistered tables.
struct MediaCatalogs {
    last: u16,
    owners: BTreeMap<u16, MediaRows>,
}

static MEDIA_CATALOGS: Mutex<MediaCatalogs> = Mutex::new(MediaCatalogs { last: 0, owners: BTreeMap::new() });

/// Call before the session loads a media table. A session keeps its catalog when it loads another table.
fn register_catalog(session: &ee_sim::world::game_hooks::SharedWorld) {
    let mut catalogs = MEDIA_CATALOGS.lock().unwrap();
    let catalogs = &mut *catalogs;
    catalogs.owners.retain(|_, entry| entry.graphics.strong_count() != 0 || entry.effects.strong_count() != 0);
    let next = catalogs.last.checked_add(1).expect("media catalogs exhausted");
    for used in [session.graphics.enter_catalog(next), session.graphic_effects.enter_catalog(next)] {
        catalogs.last = catalogs.last.max(used);
        catalogs.owners.insert(
            used,
            MediaRows {
                graphics: Arc::downgrade(&session.graphics),
                effects: Arc::downgrade(&session.graphic_effects),
            },
        );
    }
}

fn media_rows(handle: usize) -> Option<MediaRows> {
    MEDIA_CATALOGS.lock().unwrap().owners.get(&ee_data::keys::catalog_of(handle)).cloned()
}

fn graphic_row(handle: usize) -> Option<Arc<GraphicRow>> {
    media_rows(handle)?.graphics.upgrade()?.lookup(handle)
}

fn replace_graphics(
    session: &ee_sim::world::game_hooks::SharedWorld,
    file: Option<(FileHandle, ee_render::media::GameMedia)>,
) -> i32 {
    register_catalog(session);
    let (result, table) = match file {
        Some((file, media)) => read_graphics(file, &session.graphics, &session.collision, media),
        None => (0, Some(GraphicTable::default())),
    };
    let Some(table) = table else { return result };
    let old = session.graphics.replace(table, |next| database::edit(|data| data.media = next.keys()));
    session.graphics.retire(old);
    release_retired(&session.graphics);
    result
}

fn graphic_new(names: Box<[Box<[u8]>; GRAPHIC_NAMES]>) -> GraphicAllocation {
    let record =
        EeGameGraphicObject { file_name_hash: ee_render::gfx::rfil::text32(Some(&names[0])), ..Default::default() };
    GraphicAllocation { record, names, parts: GraphicParts::default() }
}

impl EeGameMusicObject {
    fn from_record(record: &ee_data::tables::DbMusic, key: SongKey) -> Arc<Self> {
        let fields = ee_data::tables::music_fields(record);
        let mut name = ee_data::tables::music_file_name(record).0;
        name.extend_from_slice(b".sgt");
        Arc::new(Self {
            key,
            fields,
            usage: MediaUse::default(),
            filename: name.into_boxed_slice(),
            score_id: AtomicI32::new(-1),
        })
    }

    pub(crate) fn handle(&self) -> usize {
        self.key.raw()
    }

    pub(crate) fn score_id(&self) -> i32 {
        self.score_id.load(Ordering::Acquire)
    }

    /// The first use loads the score (`load` answers its id); a failed load leaves the song unused.
    fn load_with(&self, load: impl FnOnce(&[u8]) -> Result<i32, ConductorError>) -> Result<(), ConductorError> {
        ee_data::media::acquire(
            &self.usage,
            &MEDIA_LOCK,
            || load(&self.filename).map(|id| self.score_id.store(id, Ordering::Release)),
            || {},
            true,
        )
    }

    pub(crate) fn load(&self) -> Result<(), ConductorError> {
        self.load_with(|name| conductor().ok_or(ConductorError::Invalid)?.load_score(name))
    }

    /// The last use unloads the score; a busy conductor keeps that use for the retry.
    fn unload_with(&self, unload: impl FnOnce(i32) -> Result<(), ConductorError>) -> Result<(), ConductorError> {
        let mut result = Ok(());
        ee_data::media::release(&self.usage, &MEDIA_LOCK, || {
            result = unload(self.score_id());
            if result == Err(ConductorError::Busy) {
                return false;
            }
            self.score_id.store(-1, Ordering::Release);
            true
        });
        result
    }

    pub(crate) fn unload(&self) -> Result<(), ConductorError> {
        self.unload_with(|id| conductor().ok_or(ConductorError::Invalid)?.unload_score(id))
    }
}

#[derive(Default)]
struct EpochSongs {
    songs: Vec<usize>,
    shuffled: Vec<usize>,
}

#[derive(Default)]
struct MusicCatalog {
    songs: BTreeMap<usize, Arc<EeGameMusicObject>>,
    epochs: Vec<EpochSongs>,
    /// The music thread can still name a song of an earlier catalog.
    keys: KeyIssuer<SongKey>,
}

impl MusicCatalog {
    /// An empty catalog to replace this one.
    fn next(&self) -> Self {
        Self { keys: self.keys.continued(), ..Self::default() }
    }

    fn add_epoch(&mut self, songs: impl IntoIterator<Item = Arc<EeGameMusicObject>>) {
        let mut epoch = EpochSongs::default();
        for song in songs {
            let handle = song.handle();
            epoch.songs.push(handle);
            self.songs.entry(handle).or_insert(song);
        }
        self.epochs.push(epoch);
    }

    fn add_rows(&mut self, songs: &[Arc<EeGameMusicObject>], rows: &[i32]) {
        self.add_epoch(rows.iter().filter_map(|&row| songs.get(usize::try_from(row).ok()?).cloned()));
    }

    fn pick(&mut self, epoch: i32, draw: impl FnMut(i32, i32) -> i32) -> Option<Arc<EeGameMusicObject>> {
        let epoch = self.epochs.get_mut(usize::try_from(epoch).ok()?)?;
        let handle = ee_data::tables::pick_song(&epoch.songs, &mut epoch.shuffled, draw)?;
        self.songs.get(&handle).cloned()
    }
}

fn catalog() -> std::sync::MutexGuard<'static, MusicCatalog> {
    static MUSIC: std::sync::LazyLock<Mutex<MusicCatalog>> = std::sync::LazyLock::new(Default::default);
    MUSIC.lock().unwrap_or_else(|e| e.into_inner())
}

/// Clearing the playlists releases their songs. The music thread keeps its
/// current track alive until it finishes unloading it.
pub fn clear_songs() {
    let mut current = catalog();
    *current = current.next();
}

/// The registry lock is released before entering media callbacks. Keep the
/// row alive and serialize access to its mutable fields through the last step.
fn edit_graphic<T>(object: &GraphicRow, edit: impl FnOnce(&mut GraphicMedia<'_>, &mut GraphicParts) -> T) -> T {
    let mut storage = object.storage.lock().unwrap();
    let GraphicAllocation { record, names, parts } = &mut *storage;
    let mut view = GraphicMedia {
        fields: &record.fields,
        tags: &mut record.mTags,
        default_point: &mut record.mDefaultPoint,
        top_point: &mut record.mTopPoint,
        bar: &mut record.mBar,
        model_name: &names[0][..],
        texture_name: &names[1][..],
        shadow_model_name: &names[30][..],
        shadow_texture_name: &names[31][..],
        model_names: std::array::from_fn(|i| &names[3 + 2 * i][..]),
        texture_names: std::array::from_fn(|i| &names[2 + 2 * i][..]),
        textures: &mut record.mTextures,
        models: &mut record.mModels,
        model: &mut record.mModel,
        texture: &mut record.mTexture,
        shadow_model: &mut record.mShadowModel,
        shadow_texture: &mut record.mShadowTexture,
        sounds: [&record.mSounds1, &record.mSounds2],
    };
    edit(&mut view, parts)
}

struct Loader(ee_render::media::GameMedia);

impl Loader {
    fn host(&self) -> gobj_media::EeGfxGobjHost<'_> {
        gobj_media::EeGfxGobjHost {
            textures: &self.0.textures,
            sound_load: |sound| {
                let _ = sound_load_media(SoundObjectHandle::from_raw(sound));
            },
            sound_unload: |sound| {
                sound_unload_media(SoundObjectHandle::from_raw(sound));
            },
            load_texture: crate::gamecpp::ro_models::load_animated,
            release_texture: crate::gamecpp::ro_models::release_loaded,
        }
    }
}

impl GraphicMediaLoader for Loader {
    fn wait_loaded(&self, row: &Arc<GraphicRow>) {
        wait_for_graphic(row);
    }

    fn load(&self, object: &GraphicRow) -> i32 {
        #[cfg(not(test))]
        {
            let data_path = crate::gamecpp::startup::data_path();
            let host = self.host();
            let collision = &object.collision;
            let load = crate::gamecpp::global_objects::with_settings(|p| gobj_media::EeGfxGobjLoad {
                collision,
                data_path: data_path.as_deref(),
                pixel_depth: p.mTextureBitDepth as u32,
                mip_levels_to_drop: p.mMIPLevelsToDrop as u32,
                trilinear: p.mTrilinearFilter,
                host: &host,
                models: &self.0.models,
            });
            edit_graphic(object, |view, parts| view.load_media(parts, &load))
        }
        #[cfg(test)]
        {
            let _ = object;
            panic!("no graphics in the tests")
        }
    }

    fn unload(&self, object: &GraphicRow) -> bool {
        edit_graphic(object, |view, parts| {
            view.unload_media(&self.host(), &self.0.models);
            *parts = GraphicParts::default();
        });
        true
    }
}

#[cfg(not(test))]
fn conductor() -> Option<ConductorId> {
    ee_audio::sound::mixerobj::active_conductor()
}

#[cfg(test)]
fn conductor() -> Option<ConductorId> {
    panic!("no conductor in the tests")
}

/// `EEMedia::GetCount()`: the media table's size (the area effects' capture).
#[cfg(not(test))]
pub(crate) fn media_count() -> u64 {
    database::data().media.len() as u64
}

/// `EEMedia::Get(index)`: the media table's entry, NULL past its end.
pub(crate) fn media_get(index: u64) -> P {
    usize::try_from(index).map_or(0, |index| database::data().media_handle(index))
}

/// `media->LoadMedia()` (`load`) or `UnloadMedia()`: the kind's body.
pub(crate) fn media_load(media: P, load: bool) {
    media_load_inner(media, load);
}

/// `fprintf` of one line the Rust side formatted.
pub(crate) fn print(file: FileHandle, line: &[u8]) {
    if file.is_null() {
        return;
    }
    let text = ee_base::ustring::until_nul(line);
    file.try_with(|f| f.spec_mut().write_stream(text));
}

/// Sound handles are opaque keys. A playback operation holds a reference while the
/// table is unlocked, including across callbacks into the sound manager.
pub(crate) struct Sound {
    filename: Box<[u8]>,
    record: Arc<SoundRecord>,
    sample: AtomicU32,
    usage: MediaUse,
}

impl Sound {
    fn new(filename: Box<[u8]>, fields: EeDataSoundFields) -> Self {
        Self {
            filename,
            record: Arc::new(SoundRecord::new(fields)),
            sample: AtomicU32::new(0),
            usage: MediaUse::default(),
        }
    }

    pub(crate) fn fields(&self) -> EeDataSoundFields {
        self.record.snapshot()
    }

    pub(crate) fn sample(&self) -> u32 {
        self.sample.load(Ordering::Acquire)
    }

    /// Loads the row's sample. The row keeps the C++ member's raw value: 0 before a load and after the
    /// release, `u32::MAX` after a failed load (the release still hands that value to the manager).
    fn load_sample(&self, load: impl FnOnce(&[u8], EeDataSoundFields) -> Option<u32>) -> Option<u32> {
        if self.filename.is_empty() {
            return None;
        }
        let id = load(&self.filename, self.fields());
        self.sample.store(id.unwrap_or(u32::MAX), Ordering::Release);
        id
    }

    fn load_with(&self, load: impl FnOnce(&[u8], EeDataSoundFields) -> Option<u32>) -> Result<(), NoSample> {
        ee_data::media::acquire(
            &self.usage,
            &MEDIA_LOCK,
            || self.load_sample(load).map(drop).ok_or(NoSample),
            || {},
            false,
        )
    }

    fn unload_with(&self, unload: impl FnOnce(u32)) {
        ee_data::media::release(&self.usage, &MEDIA_LOCK, || {
            unload(self.sample());
            self.sample.store(0, Ordering::Release);
            true
        });
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        if self.usage.count() != 0 {
            self.usage.set_count(1);
            self.unload_with(unload_sample);
        }
    }
}

#[derive(Default)]
struct SoundTable {
    rows: Vec<Arc<Sound>>,
    /// The rows' keys, in the same order.
    keys: Vec<SoundKey>,
    issuer: KeyIssuer<SoundKey>,
}

ee_data::issued_keys! {
    SoundKey = Sound;
    pub(crate) SongKey = Song;
}

impl SoundTable {
    const fn new(issuer: KeyIssuer<SoundKey>) -> Self {
        Self { rows: Vec::new(), keys: Vec::new(), issuer }
    }

    /// An empty table to replace the current one, whose keys it does not repeat.
    fn next() -> Self {
        Self::new(sounds().issuer.continued())
    }

    fn push(&mut self, sound: Sound) {
        self.rows.push(Arc::new(sound));
        self.keys.push(self.issuer.issue());
    }

    fn handle(&self, index: u32) -> SoundObjectHandle {
        self.keys.get(index as usize).map_or(SoundObjectHandle::NONE, |key| SoundObjectHandle::from_raw(key.raw()))
    }

    fn publish(&self, sounds: &ee_sim::units::audio::Sounds) {
        sounds.replace(self.rows.iter().zip(&self.keys).map(|(row, key)| {
            let sample = Arc::downgrade(&row.record);
            (key.raw(), sample, row.filename.as_ref())
        }));
    }

    fn index_of(&self, sound: SoundObjectHandle) -> Option<usize> {
        // Keys are issued in row order.
        self.keys.binary_search_by_key(&sound.raw(), |key| key.raw()).ok()
    }

    fn lookup(&self, sound: SoundObjectHandle) -> Option<Arc<Sound>> {
        self.index_of(sound).map(|i| Arc::clone(&self.rows[i]))
    }
}

fn sounds() -> std::sync::MutexGuard<'static, SoundTable> {
    static TABLE: Mutex<SoundTable> = Mutex::new(SoundTable::new(KeyIssuer::new()));
    TABLE.lock().unwrap()
}

fn replace_sounds(owner: &ee_sim::world::game_hooks::SharedWorld, table: SoundTable) {
    // Release the table lock before the old rows unload their samples.
    let old = {
        let mut current = sounds();
        table.publish(&owner.sounds);
        std::mem::replace(&mut *current, table)
    };
    drop(old);
}

pub(crate) fn sound_obj(sound: SoundObjectHandle) -> Option<Arc<Sound>> {
    sounds().lookup(sound)
}

pub(crate) fn sound_fields(sound: SoundObjectHandle) -> EeDataSoundFields {
    sound_obj(sound).map_or_else(EeDataSoundFields::default, |sound| sound.fields())
}

/// `gSoundManager` (the game's; the tests run none).
#[cfg(not(test))]
fn sound_manager() -> Option<SoundManagerId> {
    ee_audio::sound::managerobj::current()
}

#[cfg(test)]
fn sound_manager() -> Option<SoundManagerId> {
    panic!("no sound manager in the tests")
}

/// The sample id (`None`: no sound manager, or the load failed).
fn load_sample(name: &[u8], fields: EeDataSoundFields) -> Option<u32> {
    sound_manager().and_then(|m| m.load(name, fields.mCategory as u32, fields.mMaxInstances as u32))
}

fn unload_sample(id: u32) {
    if let Some(m) = sound_manager() {
        let _ = m.unload(id);
    }
}

/// Serializes use counts for graphics, samples and songs. Media callbacks can reenter.
static MEDIA_LOCK: parking_lot::ReentrantMutex<()> = parking_lot::const_reentrant_mutex(());

// ---- EEGraphicObject

/// `EEDumpGraphicObjectTable`: each graphic object still loaded, with its file name and use count.
pub fn dump_graphic_objects(file: FileHandle) {
    print(file, b"\n\n**********Graphic Object Table*********\n\n");
    for &object in &database::data().media {
        if let Some(row) = graphic_row(object) {
            let count = row.usage.count() as i32;
            if count > 0 {
                let name = row.storage.lock().unwrap().names[0].clone();
                print(file, &media_count_line(&name, b" (filename)", count));
            }
        }
    }
}

/// "\t<name><what> has a media count of <count>\n" (the dumps' `%s ... %ld`).
pub fn media_count_line(name: &[u8], what: &[u8], count: i32) -> Vec<u8> {
    [b"\t", name, what, format!(" has a media count of {count}\n").as_bytes()].concat()
}

/// `EEDeleteMediaTable`: every entry deleted, the table emptied.
pub(crate) fn delete_media_table(session: &ee_sim::world::game_hooks::SharedWorld) {
    replace_graphics(session, None);
}

// ---- EEGraphicEffect

/// `DumpIDs`: each effect used without being preloaded (its recorded id read as a table index, as the original).
pub fn dump_effect_ids(file: FileHandle, effects: &ee_sim::world::graphic_effects::GraphicEffects) {
    let ids = effects.ids();
    print(file, b"\n\nMEDIA DUMP OF ALL GRAPHIC EFFECTS THAT WERE NOT LOADED CORRECTLY\n\n");
    for id in ids {
        let Some(fields) = effects.fields(id) else { continue };
        let id = fields.mID as i32;
        print(
            file,
            format!(
                "The Graphic Effect {id} (name not available in release) was used without being preloaded, notify a \
                 programmer about this.\n"
            )
            .as_bytes(),
        );
    }
}

pub(crate) fn unload_effects(session: &ee_sim::world::game_hooks::SharedWorld) {
    session.graphic_effects.replace(Vec::new());
}

// ---- EESoundObject

/// `EESoundObject::Dump`: each sound still loaded, with its use count.
pub fn dump_sounds(file: FileHandle) {
    print(file, b"\n\n**********Sound Object Table*********\n\n");
    let rows = sounds().rows.clone();
    for row in rows {
        let count = row.usage.count() as i32;
        if count > 0 {
            print(file, &media_count_line(&row.filename, b"", count));
        }
    }
}

pub(crate) fn unload_sounds(session: &ee_sim::world::game_hooks::SharedWorld) {
    replace_sounds(session, SoundTable::next());
}

/// `EESoundObject::Play(volume, pan, pitch)`: loads the sample and plays it once (registered as a one-shot; the
/// sample unloaded again when it does not play); 9 when it fails.
pub fn play_sound(sound: SoundObjectHandle, volume: f32, pan: f32, pitch: f32) -> i32 {
    let Some(sound) = sound_obj(sound) else { return 9 };
    sound.play_once([volume, pan, pitch])
}

impl Sound {
    fn play_once(&self, [volume, pan, pitch]: [f32; 3]) -> i32 {
        let Some(sample) = self.load_sample(load_sample) else { return 9 };
        let m = sound_manager();
        let Some(handle) = m.and_then(|m| m.play(sample, volume, pan, pitch, false)) else {
            unload_sample(sample);
            return 9;
        };
        if let Some(m) = m {
            m.register_one_shot(sample, handle);
        }
        0
    }
}

impl Sound {
    fn play(&self, sample: u32, [volume, pan, pitch]: [f32; 3], looping: bool) {
        if let Some(m) = sound_manager() {
            m.play(sample, volume, pan, pitch, looping);
        }
    }
    fn referenced(&self, [volume, pan, pitch]: [f32; 3], looping: bool) -> Option<Arc<Playing>> {
        let node = sound_manager()?.play_node(self.sample(), volume, pan, pitch, looping)?;
        std::num::NonZeroUsize::new(node.0).map(|node| Arc::new(Playing(node)))
    }
}

#[derive(Debug)]
struct Playing(std::num::NonZeroUsize);

impl Playing {
    fn node(&self) -> Node {
        Node(self.0.get())
    }
    fn active(&self) -> bool {
        sound_manager().and_then(|m| m.node_instance_id(self.node())).is_some()
    }
    fn looping(&self) -> bool {
        sound_manager().and_then(|m| m.node_is_looping(self.node())).unwrap_or(false)
    }
    fn stop(&self, immediate: bool) {
        if let Some(m) = sound_manager() {
            m.stop_node(self.node(), immediate);
        }
    }
    fn parameters(&self, [volume, pan, pitch]: [f32; 3]) {
        if let Some(m) = sound_manager() {
            let _ = m.node_set_parameters(self.node(), volume, pan, pitch);
        }
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        ee_audio::sound::objects::node_dereference(self.0.get());
    }
}

/// One native reference per logical voice. The simulation counts unit holders.
/// Never call the sound manager (including
/// dropping a reference) under the map lock. Playback can reenter the game.
struct VoicePool<T>(Mutex<BTreeMap<SoundInstanceHandle, Arc<T>>>);

impl<T> Default for VoicePool<T> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<T> VoicePool<T> {
    fn add(&self, id: SoundInstanceHandle, node: Arc<T>) {
        let old = self.0.lock().unwrap().insert(id, node);
        drop(old);
    }
    fn get(&self, id: SoundInstanceHandle) -> Option<Arc<T>> {
        self.0.lock().unwrap().get(&id).cloned()
    }
    fn release(&self, id: SoundInstanceHandle) {
        let node = self.0.lock().unwrap().remove(&id);
        drop(node);
    }
    fn clear(&self) {
        let old = std::mem::take(&mut *self.0.lock().unwrap());
        drop(old);
    }
}

#[derive(Default)]
pub(crate) struct Voices(VoicePool<Playing>);

/// Resolve through the issuing session before touching native media.
/// An unavailable sound fails its load as a missing file does; its unload does nothing.
pub(crate) fn sound_media(catalog: &Sounds, handle: SoundObjectHandle, load: bool) -> Result<(), NoSample> {
    let record = catalog.record(handle.raw());
    let sound = record.and_then(|record| sound_obj(handle).filter(|sound| Arc::ptr_eq(&sound.record, &record)));
    match (sound, load) {
        (Some(sound), true) => sound.load_with(load_sample),
        (Some(sound), false) => {
            sound.unload_with(unload_sample);
            Ok(())
        }
        (None, true) => Err(NoSample),
        (None, false) => Ok(()),
    }
}

/// A sound without a sample: it has no file name, is not in the session, or its sample did not load (the media
/// table's status [`NoSample::STATUS`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoSample;

impl NoSample {
    /// `kErrorFailed`.
    pub const STATUS: i32 = 9;
}

impl Voices {
    /// Drain before the native sound manager frees its node pool. Replacing
    /// the sound table alone does not retire active voices.
    pub(crate) fn clear(&self) {
        self.0.clear();
    }

    /// The simulation keeps its voices itself and learns nothing from the device, so unheard ones stay undelivered.
    pub(crate) fn deliver(&self, catalog: &Sounds, request: Audio) {
        if catalog.unheard() {
            return;
        }
        let row = |handle| {
            let record = catalog.record(handle)?;
            sound_obj(SoundObjectHandle::from_raw(handle)).filter(|sound| Arc::ptr_eq(&sound.record, &record))
        };
        match request {
            Audio::OneShot { handle, params } => {
                if let Some(sound) = row(handle) {
                    sound.play_once(params);
                }
            }
            Audio::Play { handle, params, looping, voice } => {
                let Some(sound) = row(handle) else { return };
                if let Some(id) = voice {
                    // On a recurring frame, reuse a live loop. If the device
                    // refused the previous start, try again on this frame.
                    if let Some(node) = self.0.get(id) {
                        if node.active() && node.looping() {
                            node.parameters(params);
                            return;
                        }
                        self.0.release(id);
                    }
                    if let Some(node) = sound.referenced(params, looping) {
                        self.0.add(id, node);
                    }
                } else {
                    sound.play(sound.sample(), params, looping);
                }
            }
            Audio::Voice { id, action: VoiceAction::Release } => self.0.release(id),
            Audio::Voice { id, action } => {
                let Some(node) = self.0.get(id) else { return };
                match action {
                    VoiceAction::Release => unreachable!(),
                    VoiceAction::Stop { unless_looping } => node.stop(unless_looping && !node.looping()),
                    VoiceAction::Parameters(params) => {
                        if node.active() {
                            node.parameters(params);
                        }
                    }
                }
            }
        }
    }
}

// ---- EEMusicObject

/// `ReadNewMusic`: "Data\Music\New Music.txt" (a score name and four reverb values) as a music record, or the
/// first failing file call's error.
pub fn read_new_music() -> ee_base::fs::Result<ee_data::tables::DbMusic> {
    use ee_base::fs::spec::TempSpec;
    let mut directory = TempSpec::startup();
    let startup = TempSpec::startup();
    let mut file = TempSpec::new();
    // the original's "Data\Music\\" (sic: "\M" is an M)
    directory.0.directory.append_bytes(b"DataMusic\\");
    directory.0.first_file(c"New Music.txt", &mut file.0, &startup.0.volume, &startup.0.directory)?;
    file.0.fopen(c"r")?;
    let (name, reverb) = scan_new_music(&file.0.read_stream());
    let nlen = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    let record = ee_data::tables::new_music_record(&name[..nlen], reverb);
    file.0.close()?;
    Ok(record)
}

/// `fscanf(file, "%255s\n")` then four `fscanf(file, "%f\n")`: the score's name (at most 255 bytes, NUL-terminated)
/// and the reverb values (a value that does not scan stays 0, and so do the ones after it).
fn scan_new_music(text: &[u8]) -> ([u8; 0x100], [f32; 4]) {
    let mut name = [0u8; 0x100];
    let mut reverb = [0f32; 4];
    let mut words = text.split(|b| b.is_ascii_whitespace()).filter(|w| !w.is_empty());
    if let Some(word) = words.next() {
        let n = word.len().min(255);
        name[..n].copy_from_slice(&word[..n]);
        for value in reverb.iter_mut() {
            match words.next().and_then(|w| std::str::from_utf8(w).ok()).and_then(|w| w.parse::<f32>().ok()) {
                Some(v) => *value = v,
                None => break,
            }
        }
    }
    (name, reverb)
}

// ---- the tables' loads (EEDbReadLeadRecords' shape: the count, then each record after its lead strings)

/// Reads a counted table from an open file: the u32 count, `begin(count)` (false: no records), then for each record
/// `lead(index)` and `each(index, bytes)` (a failed read still hands the buffer on). Returns the last read status.
pub fn read_records<F: FsFile>(
    file: &mut F,
    size: usize,
    begin: impl FnMut(u32) -> bool,
    mut lead: impl FnMut(u32),
    mut each: impl FnMut(u32, &[u8]),
) -> i32 {
    read_prefixed(file, size, begin, |_, i| lead(i), |i, bytes, ()| each(i, bytes))
}

/// Move the row's owned prefix into its decoder, including on a short read.
fn read_prefixed<F: FsFile, T>(
    file: &mut F,
    size: usize,
    mut begin: impl FnMut(u32) -> bool,
    mut lead: impl FnMut(&mut F, u32) -> T,
    mut each: impl FnMut(u32, &[u8], T),
) -> i32 {
    let mut record = vec![0u8; size];
    let mut count = 0u32;
    let mut result = file.read_u32().store_in(&mut count);
    if result == 0 && begin(count) {
        for i in 0..count {
            let prefix = lead(file, i);
            result = file.read_bytes(&mut record).code() as i32;
            each(i, &record, prefix);
        }
    }
    result
}

/// [`read_records`] over the C++ file `file`, opened for reading first and closed after.
fn read_table<T>(
    mut file: FileHandle,
    size: usize,
    begin: impl FnMut(u32) -> bool,
    lead: impl FnMut(&mut FileHandle, u32) -> T,
    each: impl FnMut(u32, &[u8], T),
) -> i32 {
    let _ = crate::gamecpp::db_text::file_open_read(file);
    let result = read_prefixed(&mut file, size, begin, lead, each);
    let _ = crate::gamecpp::db_text::file_close(file);
    result
}

/// `EESoundObject::Get`: the sound at a table index, none past the end.
pub(crate) fn sound_get(index: u32) -> SoundObjectHandle {
    sounds().handle(index)
}

/// The calamity capture stores the table size for an unknown sound.
pub(crate) fn sound_object_index(sound: SoundObjectHandle) -> i64 {
    let table = sounds();
    table.index_of(sound).unwrap_or(table.rows.len()) as i64
}

/// Publish the complete table after decoding all rows. As before, a missing
/// count leaves the old table intact and a short row is still decoded.
pub(crate) fn load_sounds(session: &ee_sim::world::game_hooks::SharedWorld, file: FileHandle) -> i32 {
    let mut next = SoundTable::next();
    let mut started = false;
    let result = read_table(
        file,
        ee_data::tables::DbSound::SIZE,
        |_| {
            started = true;
            true
        },
        |file, _| {
            let mut name = ByteText::new();
            let _ = name.load(file);
            Box::<[u8]>::from(name.bytes())
        },
        |_, record, name| {
            let fields = ee_data::tables::sound_fields(&ee_data::tables::DbSound::from_bytes(record));
            next.push(Sound::new(name, fields));
        },
    );
    if started {
        replace_sounds(session, next);
    }
    result
}

/// File, texture, fourteen pairs of part names, shadow model and texture.
fn graphic_names(file: &mut dyn FsFile) -> Box<[Box<[u8]>; GRAPHIC_NAMES]> {
    let mut name = ByteText::new();
    let _ = name.load(file); // skipped name
    Box::new(std::array::from_fn(|_| {
        let _ = name.load(file);
        Box::<[u8]>::from(name.bytes())
    }))
}

/// A graphic is published only after its record and sound links are complete.
pub(crate) fn load_graphic_objects(
    session: &ee_sim::world::game_hooks::SharedWorld,
    file: FileHandle,
    media: ee_render::media::GameMedia,
) -> i32 {
    replace_graphics(session, Some((file, media)))
}

// Keep the registry that owns this table's model IDs through deferred loads.
fn read_graphics(
    file: FileHandle,
    graphics: &GraphicLibrary,
    collision: &CollisionStore,
    media: ee_render::media::GameMedia,
) -> (i32, Option<GraphicTable>) {
    use ee_render::openformats::find::{FsPathHost, GraphicDefinitions};
    let path = crate::gamecpp::startup::data_path();
    let mut definitions = GraphicDefinitions::new(FsPathHost(path.as_deref()));
    let mut next = graphics.next_table(Some(Arc::new(Loader(media))));
    let mut started = false;
    let result = read_table(
        file,
        ee_data::tables::DbGraphicObject::SIZE,
        |_| {
            started = true;
            true
        },
        |file, _| graphic_names(file),
        |_, record, names| {
            let mut owner = graphic_new(names);
            let obj = &mut owner.record;
            let record = ee_data::tables::DbGraphicObject::from_bytes(record);
            let sounds = ee_data::tables::graphic_object_fields(&record, &mut obj.fields);
            for k in 0..sounds.sound1.len() {
                let s1 = sound_get(sounds.sound1[k]);
                obj.mSounds1[k] = s1.raw();
                if s1.is_null() {
                    obj.fields.mSound1Frames[k] = u32::MAX;
                }
                let s2 = sound_get(sounds.sound2[k]);
                obj.mSounds2[k] = s2.raw();
                if s2.is_null() {
                    obj.fields.mSound2Frames[k] = u32::MAX;
                }
            }
            // Install shared turrets, animation weapon counts and part zero's
            // radius. Skip unused rows, textures and shadow models.
            let geometry = if obj.fields.mMediaIndex == 0 {
                Default::default()
            } else {
                definitions.for_graphic(
                    &owner.names[0],
                    std::array::from_fn(|i| &owner.names[3 + 2 * i][..]),
                    &obj.fields,
                )
            };
            next.push_with_geometry(owner, collision, geometry);
        },
    );
    (result, started.then_some(next))
}

/// `EEGraphicEffect::LoadTable`: the effects (rows that are not effects stay NULL), their follow-on links, the table.
pub(crate) fn load_effects(session: &ee_sim::world::game_hooks::SharedWorld, file: FileHandle) -> i32 {
    let mut rows = Vec::new();
    let result = read_table(
        file,
        ee_data::tables::DbGraphicEffect::SIZE,
        |_| true,
        |_, _| {},
        |_, record, ()| {
            let effect = ee_data::tables::graphic_effect_fields(&ee_data::tables::DbGraphicEffect::from_bytes(record));
            rows.push(effect.map(|(fields, link)| ee_sim::world::graphic_effects::EffectRow {
                fields,
                object: media_get(link.media as u64),
                linked: link.linked,
            }));
        },
    );
    register_catalog(session);
    session.graphic_effects.replace(rows);
    result
}

/// `EEMusicObject::LoadTable`: the songs by epoch (a "New Music.txt" override plays in every epoch instead of the
/// table); the rules' per-epoch music from each row's flags (a no-op when epochs.yaml names it).
pub fn load_music(file: FileHandle) -> i32 {
    let size = ee_data::tables::DbMusic::SIZE;
    let mut next = catalog().next();
    music_random().seed = ee_base::time::current_time();
    let override_song = read_new_music();
    let mut result = 0;
    if let Ok(record) = &override_song {
        let song = EeGameMusicObject::from_record(record, next.keys.issue());
        for _ in &database::data().rules.epochs {
            next.add_epoch([Arc::clone(&song)]);
        }
    } else {
        let mut songs = Vec::new();
        result = read_table(
            file,
            size,
            |_| true,
            |_, _| {},
            |index, row, ()| {
                let key = next.keys.issue();
                songs.push(EeGameMusicObject::from_record(&ee_data::tables::DbMusic::from_bytes(row), key));
                let flags = ee_data::tables::music_epochs(&ee_data::tables::DbMusic::from_bytes(row));
                database::edit(|data| data.rules.set_music_from_flags(index as i32, &flags));
            },
        );
        for epoch in &database::data().rules.epochs {
            next.add_rows(&songs, &epoch.music);
        }
    }
    *catalog() = next;
    result
}

/// The first user loads the sample.
pub fn sound_load_media(sound: SoundObjectHandle) -> Result<(), NoSample> {
    sound_obj(sound).ok_or(NoSample)?.load_with(load_sample)
}

/// The last user releases the sample.
pub fn sound_unload_media(sound: SoundObjectHandle) {
    if let Some(row) = sound_obj(sound) {
        row.unload_with(unload_sample);
    }
}

/// One more user of the sound's sample (`load`), or one fewer.
pub(crate) fn sound_use(sound: SoundObjectHandle, load: bool) {
    if load {
        // A failed load affects playback only.
        let _ = sound_load_media(sound);
    } else {
        sound_unload_media(sound);
    }
}

/// `gMusicRandom` (EEMusicObject.cpp's song shuffle generator; `URandomIntegers()`: seed 1, reseeded by the
/// music table's load).
fn music_random() -> std::sync::MutexGuard<'static, ee_base::random::LcgRandom> {
    static RANDOM: std::sync::Mutex<ee_base::random::LcgRandom> = std::sync::Mutex::new(ee_base::random::LcgRandom {
        seed: 1,
        multiplier: 0x343fd,
        modulus: 0x8000_0000,
        increment: 0x269ec3,
    });
    RANDOM.lock().unwrap_or_else(|e| e.into_inner())
}

/// Draw from the epoch's shuffled list. The caller owns the selected song.
pub(crate) fn random_song(epoch: i32) -> Option<Arc<EeGameMusicObject>> {
    catalog().pick(epoch, |minimum, maximum| music_random().generate_int(minimum, maximum))
}

// ---- the C++ forwards

pub(crate) fn load_music_file(file: FileHandle) -> i32 {
    load_music(file)
}

/// Ignore cleared or stale selections in the debug sound controls.
pub(crate) fn sound_set_volume(sound: SoundObjectHandle, volume: f32) {
    if let Some(row) = sound_obj(sound) {
        row.record.set_volume(volume);
    }
}

/// Copy the aim point while the graphic is registered and its model is loaded.
pub(crate) fn graphic_default_point(object: usize) -> Option<ee_base::math::types::Ge3DPoint> {
    with_graphic(object, |record| record.mModel.map(|_| record.mDefaultPoint))?
}

pub(crate) fn graphic_sound(model: usize, second: bool, index: usize) -> SoundObjectHandle {
    let Some(row) = graphic_row(model) else { return SoundObjectHandle::NONE };
    let storage = row.storage.lock().unwrap();
    let record = &storage.record;
    let slots = if second { &record.mSounds2 } else { &record.mSounds1 };
    slots.get(index).copied().map_or(SoundObjectHandle::NONE, SoundObjectHandle::from_raw)
}

/// Take a snapshot before calling back into the game or renderer.
pub(crate) fn with_graphic<R>(handle: usize, read: impl FnOnce(&EeGameGraphicObject) -> R) -> Option<R> {
    let row = graphic_row(handle)?;
    let storage = row.storage.lock().unwrap();
    Some(read(&storage.record))
}

/// `((EESoundObject*)sound)->mSampleID`.
pub(crate) fn sound_sample_id(sound: SoundObjectHandle) -> u32 {
    sound_obj(sound).map_or(0, |row| row.sample())
}

/// Load or unload a graphic object, or every graphic of a graphic effect. The handle names its own catalog,
/// and one that is no longer registered does nothing.
pub(crate) fn media_load_inner(handle: P, load: bool) -> i32 {
    if handle == 0 {
        return 0;
    }
    let Some(rows) = media_rows(handle) else { return 0 };
    let Some(graphics) = rows.graphics.upgrade() else { return 0 };
    if let Some(row) = graphics.lookup(handle) {
        return graphic_request(&graphics, row, load);
    }
    if let Some(effects) = rows.effects.upgrade() {
        for row in effects.media_rows(&graphics, handle, false) {
            effect_graphic(&graphics, row, load);
        }
    }
    0
}

/// Resolve every index after the previous load or release has completed.
pub(crate) fn effect_batch(environment: &Environment, indices: impl IntoIterator<Item = i64>, loading: bool) {
    for i in indices {
        let handle = environment.graphic_effects().get(i as u32);
        if handle != 0 {
            effect_media(environment, handle, loading);
        }
    }
}

pub(crate) fn effect_media(environment: &Environment, effect: P, loading: bool) {
    let graphics = environment.graphics();
    for row in environment.graphic_effects().media_rows(graphics, effect, false) {
        effect_graphic(graphics, row, loading);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_handles_resolve_by_row_and_playback_can_outlive_the_table() {
        let mut table = SoundTable::default();
        let fields = EeDataSoundFields { mVolume: 0.5, mCategory: 3, mLooping: true, ..Default::default() };
        table.push(Sound::new(Box::from(&b"first.wav"[..]), fields));
        let key = table.handle(0);
        table.push(Sound::new(Box::from(&b"second.wav"[..]), fields));
        assert!(!key.is_null());
        assert_eq!(table.handle(0), key);
        assert_ne!(table.handle(1), key);
        assert!(table.handle(2).is_null());
        assert!(table.lookup(SoundObjectHandle::NONE).is_none());
        assert!(table.lookup(SoundObjectHandle::from_raw(usize::MAX)).is_none());
        let sounds = ee_sim::units::audio::Sounds::default();
        table.publish(&sounds);
        let pinned = sounds.record(key.raw()).unwrap();
        let playing = table.lookup(key).unwrap();
        let weak = Arc::downgrade(&playing);
        let other = Arc::downgrade(&table.rows[1]);
        playing.record.set_volume(0.75);
        assert_eq!(table.lookup(key).unwrap().fields().mVolume, 0.75);
        assert_eq!(table.rows[1].fields(), fields);
        drop(table);
        assert!(other.upgrade().is_none());
        assert_eq!(&*playing.filename, b"first.wav");
        assert!(playing.fields().mLooping);
        drop(playing);
        assert!(weak.upgrade().is_none()); // a metadata reader does not pin the sample
        assert_eq!(pinned.snapshot().mVolume, 0.75);
        drop(pinned);
        assert!(weak.upgrade().is_none());
        assert!(sounds.record(key.raw()).is_none());
    }

    #[test]
    fn voice_release_and_shutdown_drop_native_references_after_unlocking() {
        struct Probe(std::sync::Weak<VoicePool<Probe>>);
        impl Drop for Probe {
            fn drop(&mut self) {
                assert!(self.0.upgrade().unwrap().0.try_lock().is_ok());
            }
        }
        let pool = Arc::new(VoicePool::default());
        let id = SoundInstanceHandle::from_raw(7).unwrap();
        pool.add(id, Arc::new(Probe(Arc::downgrade(&pool))));
        pool.add(id, Arc::new(Probe(Arc::downgrade(&pool))));
        assert!(pool.get(id).is_some());
        pool.release(id);
        assert!(pool.get(id).is_none());
        pool.add(id, Arc::new(Probe(Arc::downgrade(&pool))));
        pool.clear();
        assert!(pool.get(id).is_none());
        pool.release(id);
    }

    #[test]
    fn sound_first_load_and_last_release_share_one_sample() {
        let sound = Sound::new(Box::from(&b"test.wav"[..]), EeDataSoundFields::default());
        let first = sound.load_with(|name, _| {
            assert_eq!(name, b"test.wav");
            Some(71)
        });
        let second = sound.load_with(|_, _| unreachable!());
        let sample = sound.sample();
        let mut released = Vec::new();
        sound.unload_with(|id| released.push(id));
        let remaining = sound.sample();
        sound.unload_with(|id| released.push(id));
        assert_eq!((first, second), (Ok(()), Ok(())));
        assert_eq!((sample, remaining), (71, 71));
        assert_eq!(released, [71]);
        assert_eq!(sound.sample(), 0);
        assert_eq!(sound.usage.count(), 0);
    }

    #[test]
    fn failed_sound_load_still_needs_the_matching_release() {
        for (name, expected) in [(&b""[..], 0), (&b"missing.wav"[..], u32::MAX)] {
            let sound = Sound::new(Box::from(name), EeDataSoundFields::default());
            let result = sound.load_with(|_, _| None);
            let count = sound.usage.count();
            let mut released = None;
            sound.unload_with(|id| released = Some(id));
            assert_eq!((result, count, released), (Err(NoSample), 1, Some(expected)));
            assert_eq!(sound.sample(), 0);
        }
    }

    fn test_song(name: &[u8], keys: &mut KeyIssuer<SongKey>) -> Arc<EeGameMusicObject> {
        let record = ee_data::tables::new_music_record(name, [0.25, 0.5, 0.75, 1.0]);
        EeGameMusicObject::from_record(&record, keys.issue())
    }

    #[test]
    fn epochs_share_songs_and_playback_outlives_catalog_teardown() {
        let mut library = MusicCatalog::default();
        let songs = [&b"first"[..], b"second", b"unused"].map(|name| test_song(name, &mut library.keys));
        let unused = Arc::downgrade(&songs[2]);
        library.add_rows(&songs, &[-1, 0, 9, 1]);
        library.add_rows(&songs, &[1, 1]);
        drop(songs);
        assert!(unused.upgrade().is_none());
        assert_eq!(library.songs.len(), 2);
        assert!(library.pick(-1, |_, _| unreachable!()).is_none());
        assert!(library.pick(2, |_, _| unreachable!()).is_none());
        let selected = library.pick(0, |lo, _| lo).unwrap();
        assert_eq!(&*selected.filename, b"second.sgt");
        assert_eq!(selected.fields.mReverbGain, 0.25);
        assert_eq!(&*library.pick(0, |_, _| unreachable!()).unwrap().filename, b"first.sgt");
        assert!(Arc::ptr_eq(&selected, &library.pick(1, |lo, _| lo).unwrap()));
        assert!(Arc::ptr_eq(&selected, &library.pick(1, |_, _| unreachable!()).unwrap()));
        let weak = Arc::downgrade(&selected);
        drop(library);
        assert_eq!(Arc::strong_count(&selected), 1);
        drop(selected);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn score_load_failure_and_busy_unload_keep_the_expected_reference_counts() {
        let song = test_song(b"Theme", &mut KeyIssuer::new());
        assert_eq!(song.load_with(|_| Err(ConductorError::Invalid)), Err(ConductorError::Invalid));
        assert_eq!((song.score_id(), song.usage.count()), (-1, 0));
        assert_eq!(song.load_with(|_| Err(ConductorError::Music)), Err(ConductorError::Music));
        assert_eq!((song.score_id(), song.usage.count()), (-1, 0));
        assert_eq!(
            song.load_with(|name| {
                assert_eq!(name, b"Theme.sgt");
                Ok(12)
            }),
            Ok(())
        );
        assert_eq!(song.load_with(|_| unreachable!()), Ok(()));
        assert_eq!((song.score_id(), song.usage.count()), (12, 2));
        assert_eq!(song.unload_with(|_| unreachable!()), Ok(()));
        assert_eq!(song.unload_with(|_| Err(ConductorError::Busy)), Err(ConductorError::Busy));
        assert_eq!((song.score_id(), song.usage.count()), (12, 1));
        assert_eq!(
            song.unload_with(|id| {
                assert_eq!(id, 12);
                Ok(())
            }),
            Ok(())
        );
        assert_eq!((song.score_id(), song.usage.count()), (-1, 0));
    }

    #[test]
    fn the_dump_lines_are_the_printf_texts() {
        assert_eq!(media_count_line(b"a.cem", b" (filename)", 3), b"\ta.cem (filename) has a media count of 3\n");
        assert_eq!(media_count_line(b"boom", b"", -1), b"\tboom has a media count of -1\n");
    }

    #[test]
    fn effect_batches_resolve_the_originating_environment() {
        use ee_sim::world::graphic_effects::EffectRow;
        let env = Environment::default();
        let mut table = GraphicTable::with_media(Arc::new(Loader(Default::default())));
        let row = graphic_new(Box::new(std::array::from_fn(|_| Box::<[u8]>::default())));
        let object = table.push(row, &CollisionStore::new());
        drop(env.graphics().replace(table, |_| {}));
        let graphic = env.graphics().lookup(object).unwrap();
        // An existing reference avoids device I/O on both transitions.
        graphic.usage.set_count(1);
        env.graphic_effects()
            .replace(vec![None, Some(EffectRow { fields: Default::default(), object, linked: [0; 3] })]);
        effect_batch(&env, [1], true);
        assert_eq!(graphic.usage.count(), 2);
        effect_batch(&Environment::default(), [1], false);
        assert_eq!(graphic.usage.count(), 2);
        effect_batch(&env, [1], false);
        assert_eq!(graphic.usage.count(), 1);
        graphic.usage.set_count(0);
    }

    #[test]
    fn legacy_media_handles_keep_their_own_catalog_without_retaining_the_match() {
        fn install() -> (ee_sim::World, usize, usize) {
            use ee_sim::world::graphic_effects::EffectRow;
            let world = ee_sim::World::new();
            let session = &world.shared;
            register_catalog(session);
            let mut table = session.graphics.next_table(Some(Arc::new(Loader(Default::default()))));
            let object = table.push(graphic_new(Box::default()), &session.collision);
            drop(session.graphics.replace(table, |_| {}));
            session.graphics.lookup(object).unwrap().usage.set_count(1);
            session
                .graphic_effects
                .replace(vec![None, Some(EffectRow { fields: Default::default(), object, linked: [0; 3] })]);
            let effect = session.graphic_effects.get(1);
            (world, object, effect)
        }

        let (a, first, effect) = install();
        let (b, second, _) = install();
        let released = Arc::downgrade(&a.shared.graphics);
        media_load_inner(effect, true);
        assert_eq!(graphic_row(first).unwrap().usage.count(), 2);
        assert_eq!(graphic_row(second).unwrap().usage.count(), 1);
        media_load_inner(first, false);
        assert_eq!(graphic_row(first).unwrap().usage.count(), 1);
        drop(a);
        assert!(released.upgrade().is_none());
        assert!(graphic_row(first).is_none());
        media_load_inner(effect, false);
        assert_eq!(b.shared.graphics.lookup(second).unwrap().usage.count(), 1);
    }

    #[test]
    fn stale_media_handles_do_not_read_unallocated_kind_words() {
        for handle in [0, 1, usize::MAX] {
            assert_eq!(media_load_inner(handle, true), 0);
            assert_eq!(media_load_inner(handle, false), 0);
        }
    }

    /// A table file in memory: count followed by optional lead strings and records.
    struct Mem(Vec<u8>, usize);

    impl FsFile for Mem {
        fn read_u32(&mut self) -> ee_base::fs::Result<u32> {
            if self.1 + 4 > self.0.len() {
                return Err(ee_base::fs::Error::Native);
            }
            let value = u32::from_le_bytes(self.0[self.1..self.1 + 4].try_into().unwrap());
            self.1 += 4;
            Ok(value)
        }
        fn read_bytes(&mut self, out: &mut [u8]) -> ee_base::fs::Result<usize> {
            let n = out.len().min(self.0.len() - self.1);
            out[..n].copy_from_slice(&self.0[self.1..self.1 + n]);
            self.1 += n;
            if n == out.len() {
                Ok(n)
            } else {
                Err(ee_base::fs::Error::Native)
            }
        }
    }

    #[test]
    fn graphic_names_keep_their_layout_and_row_ownership() {
        let mut data = 2_u32.to_le_bytes().to_vec();
        for row in 0..2u8 {
            for slot in 0..=GRAPHIC_NAMES {
                let name = format!("{row}-{slot}\0ignored\0");
                data.extend_from_slice(&(name.len() as u32).to_le_bytes());
                data.extend_from_slice(name.as_bytes());
            }
            data.push(row);
        }
        let mut file = Mem(data, 0);
        let mut owners = Vec::new();
        let result = read_prefixed(
            &mut file,
            1,
            |count| count == 2,
            |file, _| graphic_names(file),
            |row, record, names| {
                assert_eq!(record, &[row as u8]);
                owners.push(graphic_new(names));
            },
        );
        assert_eq!(result, 0);
        assert_eq!(owners.len(), 2);
        for (row, owner) in owners.iter().enumerate() {
            assert_eq!(owner.record.file_name_hash, ee_render::gfx::rfil::text32(Some(format!("{row}-1").as_bytes())));
            for (slot, name) in owner.names.iter().enumerate() {
                assert_eq!(name.as_ref(), format!("{row}-{}", slot + 1).as_bytes());
            }
        }
    }

    #[test]
    fn absent_graphic_has_no_model_tags_or_parts() {
        let graphics = GraphicLibrary::new();
        let part = graphics.part(0, 0, Tags::WeaponWithTurrets);
        assert!(part.model.is_none());
        assert_eq!(part.tag_count, None);
        assert!(part.points.is_empty());
        assert!(graphics.turret(0, 0).is_none());
    }

    #[test]
    fn graphic_part_reads_one_animation_and_survives_teardown() {
        let mut row = graphic_new(Box::new(std::array::from_fn(|_| Box::<[u8]>::default())));
        let model = ModelHandle::new(2, std::num::NonZeroU32::MIN);
        row.record.mModel = Some(model);
        row.record.mModels[3] = Some(model);
        row.record.mSounds1[3] = 15;
        row.record.mSounds2[3] = 32;
        row.record.mTopPoint.z = 4.0;
        row.parts.turrets.push(EeTurretPart {
            mPosition: Default::default(),
            mTransformation: Default::default(),
            mModel: Some(model),
        });
        let graphics = GraphicLibrary::new();
        let mut table = GraphicTable::with_media(Arc::new(Loader(Default::default())));
        row.record.fields.mMediaIndex = 1;
        let handle = table.push(row, &CollisionStore::new()) as u64;
        drop(graphics.replace(table, |_| {}));
        let missing = graphics.part(handle, usize::MAX, Tags::Count);
        assert_eq!(missing.model, None);
        assert_eq!(missing.main, Some(model));
        assert_eq!(missing.sounds, [0, 0]);
        assert_eq!(missing.turrets, 1);
        assert!(missing.turret_models.is_empty());
        let part = graphics.part(handle, 3, Tags::WeaponWithTurrets);
        drop(graphics);
        assert_eq!(part.model, Some(model));
        assert_eq!(part.sounds, [15, 32]);
        assert_eq!(part.top[2], 4.0);
        assert_eq!(part.turret_models, [Some(model)]);
        assert_eq!(part.tag_count, None);
        assert!(part.points.is_empty());
    }

    #[test]
    fn graphic_handles_expire_without_invalidating_an_in_flight_reader() {
        let mut table = GraphicTable::with_media(Arc::new(Loader(Default::default())));
        let registry = CollisionStore::new();
        let make = || graphic_new(Box::new(std::array::from_fn(|_| Box::<[u8]>::default())));
        let mut skipped = make();
        skipped.record.fields.mMediaIndex = 0;
        table.push(skipped, &registry);
        assert_eq!(table.row_count(), 1);
        assert_eq!(table.handles().count(), 0);
        assert!(table.lookup(0).is_none());
        let mut owner = make();
        owner.record.fields.mMediaIndex = 7;
        table.push(owner, &registry);
        let handle = table.handles().next().unwrap();
        for _ in 0..32 {
            table.push(make(), &registry);
        }
        let library = ee_sim::geom::graphic_store::GraphicLibrary::new();
        drop(library.replace(table, |_| {}));
        let reader = library.lookup(handle).unwrap();
        let weak = Arc::downgrade(&reader);
        assert_eq!(reader.storage.lock().unwrap().record.fields.mMediaIndex, 7);
        assert_eq!(reader.storage.lock().unwrap().record.file_name_hash, ee_render::gfx::rfil::text32(Some(b"")));
        edit_graphic(&reader, |_, parts| {
            parts.wheels.push(EeUnitsWheel { model: None, radius: 4.0, angle: 1.0 });
        });
        reader.usage.set_count(2);
        edit_graphic(&reader, |_, parts| {
            for i in 0..128 {
                parts.orbitals.push(EeOrbital { mModel: None, mSpeed: i as f32, mAngle: 0.0 });
            }
        });
        assert_eq!(library.components(handle as u64).wheels[0].radius, 4.0);
        assert_eq!(library.components(handle as u64).orbitals[127].speed, 127.0);
        library.retire(library.replace(GraphicTable::default(), |_| {}));
        assert!(library.take_retired().iter().all(|row| row.usage.count() == 0));
        assert!(library.lookup(handle).is_none());
        assert!(library.components(handle as u64).orbitals.is_empty());
        assert_eq!(reader.storage.lock().unwrap().parts.wheels[0].radius, 4.0);
        assert_eq!(use_graphic(&reader, false), 0);
        assert_eq!(reader.usage.count(), 1);
        assert_eq!(use_graphic(&reader, true), 0);
        assert_eq!(reader.usage.count(), 2);
        drop(reader);
        let retired = library.take_retired();
        assert_eq!(retired.len(), 1);
        assert_eq!(retired[0].usage.count(), 2);
        assert_eq!(retired[0].storage.lock().unwrap().record.fields.mMediaIndex, 7);
        let mut next = library.next_table(None);
        assert_ne!(next.push(make(), &registry), handle);
        assert!(retired[0].collision.shares_storage(&registry));
        assert!(library.take_retired().is_empty());
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn a_final_media_request_collects_a_row_retired_while_it_was_in_flight() {
        let library = GraphicLibrary::new();
        let media = ee_render::media::GameMedia::default();
        let retained = Arc::downgrade(&media.textures);
        let mut table = GraphicTable::with_media(Arc::new(Loader(media)));
        let mut object = graphic_new(Box::new(std::array::from_fn(|_| Box::default())));
        object.record.fields.mMediaIndex = 1;
        let registry = CollisionStore::new();
        let weak = registry.downgrade();
        let handle = table.push(object, &registry);
        drop(registry);
        drop(library.replace(table, |_| {}));
        let request = library.lookup(handle).unwrap();
        request.usage.set_count(3);
        library.retire(library.replace(GraphicTable::default(), |_| {}));
        release_retired(&library);
        assert!(weak.upgrade().is_some());
        assert!(retained.upgrade().is_some());
        assert_eq!(graphic_request(&library, request, false), 0);
        assert!(retained.upgrade().is_none());
        assert!(weak.upgrade().is_none());
        assert!(library.take_retired().is_empty());
    }

    #[test]
    fn placement_waits_for_a_reserved_model_without_acquiring_another_use() {
        use std::sync::mpsc;
        use std::time::Duration;

        struct Deferred {
            reading: mpsc::Sender<()>,
            model: ModelHandle,
        }
        impl GraphicMediaLoader for Deferred {
            fn wait_loaded(&self, row: &Arc<GraphicRow>) {
                self.reading.send(()).unwrap();
                wait_for_graphic(row);
            }
            fn load(&self, row: &GraphicRow) -> i32 {
                let mut storage = row.storage.lock().unwrap();
                storage.record.mModel = Some(self.model);
                storage.record.mModels[7] = Some(self.model);
                0
            }
            fn unload(&self, row: &GraphicRow) -> bool {
                let mut storage = row.storage.lock().unwrap();
                storage.record.mModel = None;
                storage.record.mModels[7] = None;
                true
            }
        }
        let model = ModelHandle::new(2, std::num::NonZeroU32::MIN);
        let (reading, started) = mpsc::channel();
        let mut table = GraphicTable::with_media(Arc::new(Deferred { reading, model }));
        let mut object = graphic_new(Box::new(std::array::from_fn(|_| Box::default())));
        object.record.fields.mMediaIndex = 1;
        let handle = table.push(object, &CollisionStore::new());
        let library = GraphicLibrary::new();
        drop(library.replace(table, |_| {}));
        let row = library.lookup(handle).unwrap();

        // Simulate the window after the epoch preload releases the world
        // but before it publishes the replacement tower's animation.
        std::thread::scope(|scope| {
            let reader = with_graphic_loads_deferred(&library, || {
                graphic_request(&library, row.clone(), true);
                let reader = scope.spawn(|| library.model(handle as u64, 7));
                started.recv_timeout(Duration::from_secs(5)).expect("reader encountered the pending load");
                assert!(row.usage.is_loading());
                reader
            });
            assert_eq!(reader.join().unwrap(), Some(model));
        });
        assert_eq!(row.usage.count(), 1);
        graphic_request(&library, row.clone(), false);
        assert_eq!(library.main(handle as u64), None);

        // A nested read by the preloader itself must not wait on its own batch.
        with_graphic_loads_deferred(&library, || {
            graphic_request(&library, row.clone(), true);
            assert_eq!(library.main(handle as u64), Some(model));
            assert!(!row.usage.is_loading());
        });
        assert_eq!(row.usage.count(), 1);
        graphic_request(&library, row.clone(), false);
        assert_eq!(row.usage.count(), 0);
    }

    #[test]
    fn deferred_graphic_loads_are_counted_at_once_and_loaded_after_the_edit() {
        #[derive(Default)]
        struct Counting {
            loads: AtomicU32,
            unloads: AtomicU32,
        }
        impl GraphicMediaLoader for Counting {
            fn wait_loaded(&self, row: &Arc<GraphicRow>) {
                wait_for_graphic(row);
            }

            fn load(&self, _: &GraphicRow) -> i32 {
                self.loads.fetch_add(1, Ordering::Relaxed);
                0
            }
            fn unload(&self, _: &GraphicRow) -> bool {
                self.unloads.fetch_add(1, Ordering::Relaxed);
                true
            }
        }
        let counting = Arc::new(Counting::default());
        let mut table = GraphicTable::with_media(counting.clone());
        let registry = CollisionStore::new();
        let mut handles = Vec::new();
        for index in 1..=2 {
            let mut object = graphic_new(Box::new(std::array::from_fn(|_| Box::default())));
            object.record.fields.mMediaIndex = index;
            handles.push(table.push(object, &registry));
        }
        let library = GraphicLibrary::new();
        drop(library.replace(table, |_| {}));
        let (a, b) = (library.lookup(handles[0]).unwrap(), library.lookup(handles[1]).unwrap());
        let loads = || counting.loads.load(Ordering::Relaxed);
        let unloads = || counting.unloads.load(Ordering::Relaxed);
        with_graphic_loads_deferred(&library, || {
            assert_eq!(graphic_request(&library, a.clone(), true), 0);
            assert_eq!((a.usage.count(), a.usage.is_loading(), loads()), (1, true, 0));
            // a second use of a row still to load here neither loads nor waits for itself
            assert_eq!(graphic_request(&library, a.clone(), true), 0);
            assert_eq!((a.usage.count(), loads()), (2, 0));
            // a nested scope is the outer one's
            with_graphic_loads_deferred(&library, || graphic_request(&library, b.clone(), true));
            assert_eq!((b.usage.count(), b.usage.is_loading(), loads()), (1, true, 0));
            // a release of a row still to load here: loaded first, then released as at once
            graphic_request(&library, b.clone(), false);
            assert_eq!((b.usage.count(), b.usage.is_loading(), loads(), unloads()), (0, false, 1, 1));
        });
        assert_eq!((a.usage.count(), a.usage.is_loading(), loads(), unloads()), (2, false, 2, 1));
        // outside a scope the first use loads at once
        graphic_request(&library, b.clone(), true);
        assert_eq!((b.usage.count(), b.usage.is_loading(), loads()), (1, false, 3));

        // If the table changes before the first load finishes, the batch is the last reader.
        graphic_request(&library, b.clone(), false);
        let pinned = Arc::downgrade(&b);
        with_graphic_loads_deferred(&library, || {
            graphic_request(&library, b, true);
            library.retire(library.replace(GraphicTable::default(), |_| {}));
            release_retired(&library);
            assert!(pinned.upgrade().is_some());
            assert_eq!((loads(), unloads()), (3, 2));
        });
        assert!(pinned.upgrade().is_none());
        assert_eq!((loads(), unloads()), (4, 3));
        drop(a);
        release_retired(&library);
        assert_eq!(unloads(), 4);
    }

    #[test]
    fn empty_debug_selections_do_not_touch_records() {
        assert!(graphic_sound(0, true, 13).is_null());
        assert!(graphic_default_point(0).is_none());
        sound_set_volume(SoundObjectHandle::NONE, 0.5);
    }

    #[test]
    fn a_table_is_its_count_then_each_record_after_its_lead() {
        let mut file = Mem(vec![2, 0, 0, 0, 1, 2, 3, 4, 5, 6], 0);
        let mut seen = Vec::new();
        let mut leads = Vec::new();
        let result = read_records(
            &mut file,
            3,
            |n| {
                assert_eq!(n, 2);
                true
            },
            |i| leads.push(i),
            |i, r| seen.push((i, r.to_vec())),
        );
        assert_eq!(result, 0);
        assert_eq!(leads, [0, 1]);
        assert_eq!(seen, [(0, vec![1, 2, 3]), (1, vec![4, 5, 6])]);
    }

    #[test]
    fn a_short_record_is_still_handed_on_and_its_status_returned() {
        let mut file = Mem(vec![2, 0, 0, 0, 1, 2, 3, 4], 0);
        let mut seen = Vec::new();
        let result = read_records(&mut file, 3, |_| true, |_| {}, |i, r| seen.push((i, r.to_vec())));
        assert_eq!(result, 1);
        // the buffer keeps the last record's bytes past a short read
        assert_eq!(seen, [(0, vec![1, 2, 3]), (1, vec![4, 2, 3])]);
    }

    #[test]
    fn no_count_or_a_refused_begin_reads_no_record() {
        let mut file = Mem(vec![1, 0], 0);
        assert_eq!(read_records(&mut file, 3, |_| panic!("no count"), |_| {}, |_, _| panic!()), 1);
        let mut file = Mem(vec![1, 0, 0, 0, 9, 9, 9], 0);
        assert_eq!(read_records(&mut file, 3, |_| false, |_| panic!(), |_, _| panic!()), 0);
        assert_eq!(file.1, 4);
    }
}
