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
use ee_render::gfx::gobj_media::{self, GraphicMedia, GraphicMediaLoader};

use ee_base::fs::ResultCode as _;
#[cfg(test)]
use ee_sim::geom::graphic::Tags;

type P = usize;

// ---- Rust-allocated EEGraphicObject, EEGraphicEffect, EEMusicObject

use ee_sim::geom::graphic_store::{GraphicDefinition, GraphicLibrary, GraphicRow, GraphicTable, GRAPHIC_NAMES};
/// A song shared by the epoch catalog and the music thread.
pub(crate) struct EeGameMusicObject {
    key: SongKey,
    pub(crate) fields: ee_data::tables::EeDataMusicFields,
    usage: MediaUse,
    filename: Box<[u8]>,
    score_id: AtomicI32,
}

fn graphic_media(row: &GraphicRow) -> &GraphicMedia {
    GraphicMedia::of(row).expect("game graphic without its media")
}

fn load_graphic(row: &GraphicRow) -> Result<(), i32> {
    match graphic_media(row).loader().load(row) {
        0 => Ok(()),
        status => Err(status),
    }
}

/// Media I/O lives entirely on the game side. The row is pinned through the
/// entire operation, including callbacks which replace the active table.
fn use_graphic(row: &GraphicRow, load: bool) -> i32 {
    let media = graphic_media(row);
    if load {
        ee_data::media::acquire(&media.usage, &MEDIA_LOCK, || load_graphic(row), || {}, false).err().unwrap_or(0)
    } else {
        ee_data::media::release(&media.usage, &MEDIA_LOCK, || media.loader().unload(row));
        0
    }
}

/// Release what the rows of earlier tables still have loaded, once nothing else holds them.
pub(crate) fn release_retired(graphics: &GraphicLibrary) {
    for row in graphics.unreachable_rows() {
        let Some(media) = GraphicMedia::of(row) else { continue };
        // Two threads can find the same row.
        let _releasing = MEDIA_LOCK.lock();
        if media.is_broken() {
            continue;
        }
        if media.usage.count() != 0 {
            media.usage.set_count(1);
            use_graphic(row, false);
        }
        media.retire();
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
    let _ = ee_data::media::finish_acquire(&graphic_media(row).usage, &MEDIA_LOCK, load_graphic(row), || {}, false);
}

// A release in the edit that reserved this row must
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

fn request_graphic(row: &Arc<GraphicRow>, load: bool) -> i32 {
    use ee_data::media::{begin_acquire, wait_loaded, Acquired};
    if !PENDING_GRAPHICS.with_borrow(Option::is_some) {
        return use_graphic(row, load);
    }
    if !load {
        finish_pending(row);
        return use_graphic(row, false);
    }
    let usage = &graphic_media(row).usage;
    match begin_acquire(usage, &MEDIA_LOCK) {
        Acquired::First => PENDING_GRAPHICS.with_borrow_mut(|batch| {
            batch.as_mut().expect("active preload batch").push(row.clone());
        }),
        Acquired::Later => {
            let ours = usage.is_loading()
                && PENDING_GRAPHICS
                    .with_borrow(|batch| batch.as_ref().is_some_and(|rows| rows.iter().any(|r| Arc::ptr_eq(r, row))));
            if !ours {
                wait_loaded(usage, &MEDIA_LOCK);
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
    media_rows(handle)?.graphics.upgrade()?.active().lookup(handle).cloned()
}

/// Give the World its graphic table. The media index follows it.
fn install_graphics(sim_world: &mut ee_sim::World, table: GraphicTable) {
    sim_world.install_graphics(table);
    database::edit(|data| data.media = sim_world.graphics().keys().to_vec());
    release_retired(&sim_world.shared.graphics);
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

/// Loads the graphics of one table. Its thread loads what a drawing asked for.
struct Loader {
    media: ee_render::media::GameMedia,
    wanted: std::sync::mpsc::Sender<Arc<GraphicRow>>,
}

impl Loader {
    fn new(media: ee_render::media::GameMedia, graphics: &Arc<GraphicLibrary>) -> Self {
        let (wanted, rows) = std::sync::mpsc::channel::<Arc<GraphicRow>>();
        let graphics = Arc::downgrade(graphics);
        // The thread ends with the loader, once no row of the table is left.
        std::thread::Builder::new()
            .name("graphic media".into())
            .spawn(move || {
                for row in rows {
                    let Some(graphics) = graphics.upgrade() else { break };
                    let start = std::time::Instant::now();
                    let name = String::from_utf8_lossy(&row.definition.names[0]).into_owned();
                    graphic_request(&graphics, row, true);
                    // Each line is a graphic that the preloader should have asked for.
                    ee_render::gx::ffi::log_line(&format!(
                        "graphic media: {name} loaded at its first drawing in {} ms",
                        start.elapsed().as_millis()
                    ));
                }
            })
            .expect("a thread for the graphics' media");
        Self { media, wanted }
    }
}

impl Loader {
    fn host(&self) -> gobj_media::EeGfxGobjHost<'_> {
        gobj_media::EeGfxGobjHost {
            textures: &self.media.textures,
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
    fn want(&self, row: Arc<GraphicRow>) {
        // Without the thread nothing is drawn, as for a file that is not there.
        let _ = self.wanted.send(row);
    }

    fn load(&self, object: &GraphicRow) -> i32 {
        #[cfg(not(test))]
        {
            let data_path = crate::gamecpp::startup::data_path();
            let host = self.host();
            let load = crate::gamecpp::global_objects::with_settings(|p| gobj_media::EeGfxGobjLoad {
                data_path: data_path.as_deref(),
                pixel_depth: p.mTextureBitDepth as u32,
                mip_levels_to_drop: p.mMIPLevelsToDrop as u32,
                trilinear: p.mTrilinearFilter,
                host: &host,
                models: &self.media.models,
            });
            // Drawings read the row's lock while they hold the World: load outside it.
            let mut loaded = gobj_media::LoadedGraphic::default();
            let status = loaded.load(&object.definition, &load);
            *graphic_media(object).loaded() = loaded;
            status
        }
        #[cfg(test)]
        {
            let _ = object;
            panic!("no graphics in the tests")
        }
    }

    fn unload(&self, object: &GraphicRow) -> bool {
        let mut loaded = std::mem::take(&mut *graphic_media(object).loaded());
        loaded.unload(&object.definition, &self.host(), &self.media.models);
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
            let count = graphic_media(&row).usage.count() as i32;
            if count > 0 {
                print(file, &media_count_line(&row.definition.names[0], b" (filename)", count));
            }
        }
    }
}

/// "\t<name><what> has a media count of <count>\n" (the dumps' `%s ... %ld`).
pub fn media_count_line(name: &[u8], what: &[u8], count: i32) -> Vec<u8> {
    [b"\t", name, what, format!(" has a media count of {count}\n").as_bytes()].concat()
}

/// `EEDeleteMediaTable`: every entry deleted, the table emptied.
pub(crate) fn delete_media_table(sim_world: &mut ee_sim::World) {
    register_catalog(&sim_world.shared);
    install_graphics(sim_world, GraphicTable::default());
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
        load_samples(sounds().rows.clone());
    }
    result
}

/// Load every sound's sample on a thread of its own and keep it, so that a sound plays whatever asks for it. All files
/// of the table together take about 35 MB.
fn load_samples(rows: Vec<Arc<Sound>>) {
    std::thread::Builder::new()
        .name("sound samples".into())
        .spawn(move || {
            for row in rows {
                // A sound without its file stays silent.
                let _ = row.load_with(load_sample);
            }
        })
        .expect("a thread for the sounds' samples");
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
    file: FileHandle,
    media: ee_render::media::GameMedia,
    sim_world: &mut ee_sim::World,
) -> i32 {
    register_catalog(&sim_world.shared);
    let loader = Arc::new(Loader::new(media, &sim_world.shared.graphics));
    let (result, table) = read_graphics(file, sim_world.shared.graphics.next_table(), loader);
    if let Some(table) = table {
        install_graphics(sim_world, table);
    }
    result
}

/// The graphic table, with every row's models for the simulation. Their textures and meshes load at a row's first use.
fn read_graphics(file: FileHandle, mut next: GraphicTable, loader: Arc<Loader>) -> (i32, Option<GraphicTable>) {
    use ee_render::openformats::find::{FsPathHost, GraphicDefinitions};
    let path = crate::gamecpp::startup::data_path();
    let mut definitions = GraphicDefinitions::with_catalog(FsPathHost(path.as_deref()));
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
            let mut row = GraphicDefinition { names, ..Default::default() };
            let record = ee_data::tables::DbGraphicObject::from_bytes(record);
            let sounds = ee_data::tables::graphic_object_fields(&record, &mut row.fields);
            for k in 0..sounds.sound1.len() {
                let s1 = sound_get(sounds.sound1[k]);
                row.sounds[0][k] = s1.raw();
                if s1.is_null() {
                    row.fields.mSound1Frames[k] = u32::MAX;
                }
                let s2 = sound_get(sounds.sound2[k]);
                row.sounds[1][k] = s2.raw();
                if s2.is_null() {
                    row.fields.mSound2Frames[k] = u32::MAX;
                }
            }
            // Install shared turrets, animation weapon counts and part zero's
            // radius. Skip unused rows, textures and shadow models.
            let geometry = definitions.for_row(
                next.row_count(),
                &row.names[0],
                std::array::from_fn(|i| &row.names[3 + 2 * i][..]),
                &row.fields,
            );
            next.push_with_media(row, geometry, Some(Box::new(GraphicMedia::new(loader.clone()))));
        },
    );
    next.install_models(Arc::new(definitions.finish_catalog()));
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

/// The aim point of a graphic that has a model.
pub(crate) fn graphic_default_point(object: usize) -> Option<ee_base::math::types::Ge3DPoint> {
    let row = graphic_row(object)?;
    let models = row.models()?;
    models.shared.map(|_| models.points.default_point)
}

pub(crate) fn graphic_sound(model: usize, second: bool, index: usize) -> SoundObjectHandle {
    let Some(row) = graphic_row(model) else { return SoundObjectHandle::NONE };
    let sounds = &row.definition.sounds[usize::from(second)];
    sounds.get(index).copied().map_or(SoundObjectHandle::NONE, SoundObjectHandle::from_raw)
}

/// The definition of a registered graphic.
pub(crate) fn with_graphic<R>(handle: usize, read: impl FnOnce(&GraphicDefinition) -> R) -> Option<R> {
    graphic_row(handle).map(|row| read(&row.definition))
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
    if let Some(row) = graphics.active().lookup(handle) {
        return graphic_request(&graphics, row.clone(), load);
    }
    if let Some(effects) = rows.effects.upgrade() {
        for row in effects.media_rows(graphics.active(), handle, false) {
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
    for row in environment.graphic_effects().media_rows(graphics.active(), effect, false) {
        effect_graphic(graphics, row, loading);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_render::gfx::gobj_media::EeOrbital;

    fn push_media(table: &mut GraphicTable, index: i32, loader: Arc<dyn GraphicMediaLoader>) -> usize {
        let mut row = GraphicDefinition::default();
        row.fields.mMediaIndex = index;
        table.push_with_media(row, Default::default(), Some(Box::new(GraphicMedia::new(loader))))
    }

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
        let mut world = ee_sim::World::new();
        let env = world.shared.environment.clone();
        let mut table = GraphicTable::default();
        let object = push_media(&mut table, 1, Arc::new(Loader::new(Default::default(), &Default::default())));
        world.install_graphics(table);
        let graphic = graphic_media(world.graphics().lookup(object).unwrap());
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
            let mut world = ee_sim::World::new();
            register_catalog(&world.shared);
            let mut table = world.shared.graphics.next_table();
            let object = push_media(&mut table, 1, Arc::new(Loader::new(Default::default(), &Default::default())));
            world.install_graphics(table);
            graphic_media(world.graphics().lookup(object).unwrap()).usage.set_count(1);
            let session = &world.shared;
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
        let uses = |handle| graphic_media(&graphic_row(handle).unwrap()).usage.count();
        assert_eq!((uses(first), uses(second)), (2, 1));
        media_load_inner(first, false);
        assert_eq!(uses(first), 1);
        drop(a);
        assert!(released.upgrade().is_none());
        assert!(graphic_row(first).is_none());
        media_load_inner(effect, false);
        assert_eq!(graphic_media(b.graphics().lookup(second).unwrap()).usage.count(), 1);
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
        let mut rows = Vec::new();
        let result = read_prefixed(
            &mut file,
            1,
            |count| count == 2,
            |file, _| graphic_names(file),
            |row, record, names| {
                assert_eq!(record, &[row as u8]);
                rows.push(names);
            },
        );
        assert_eq!(result, 0);
        assert_eq!(rows.len(), 2);
        for (row, names) in rows.iter().enumerate() {
            for (slot, name) in names.iter().enumerate() {
                assert_eq!(name.as_ref(), format!("{row}-{}", slot + 1).as_bytes());
            }
        }
    }

    #[test]
    fn absent_graphic_has_no_model_tags_or_parts() {
        let graphics = GraphicTable::default();
        let part = graphics.part(0, 0, Tags::WeaponWithTurrets);
        assert!(part.model.is_none());
        assert_eq!(part.tag_count, None);
        assert!(part.points.is_empty());
        assert!(graphics.turret(0, 0).is_none());
    }

    #[test]
    fn a_graphic_part_reads_one_animation() {
        let mut row = GraphicDefinition::default();
        row.sounds[0][3] = 15;
        row.sounds[1][3] = 32;
        row.fields.mMediaIndex = 1;
        let mut table = GraphicTable::default();
        let handle = table.push(row) as u64;
        assert_eq!(table.part(handle, usize::MAX, Tags::Count).sounds, [0, 0]);
        let part = table.part(handle, 3, Tags::WeaponWithTurrets);
        assert_eq!(part.sounds, [15, 32]);
        assert_eq!(part.tag_count, None);
        assert!(part.points.is_empty());
    }

    #[test]
    fn graphic_handles_expire_without_invalidating_an_in_flight_reader() {
        let loader: Arc<dyn GraphicMediaLoader> = Arc::new(Loader::new(Default::default(), &Default::default()));
        let mut table = GraphicTable::default();
        push_media(&mut table, 0, loader.clone());
        assert_eq!(table.row_count(), 1);
        assert_eq!(table.handles().count(), 0);
        assert!(table.lookup(0).is_none());
        let handle = push_media(&mut table, 7, loader.clone());
        assert_eq!(table.handles().next(), Some(handle));
        for _ in 0..32 {
            push_media(&mut table, 1, loader.clone());
        }
        let mut world = ee_sim::World::new();
        let library = world.shared.graphics.clone();
        world.install_graphics(table);
        let reader = world.graphics().lookup(handle).unwrap().clone();
        assert_eq!(reader.definition.fields.mMediaIndex, 7);
        let media = graphic_media(&reader);
        media.usage.set_count(2);
        for i in 0..128 {
            media.loaded().parts.orbitals.push(EeOrbital { mModel: None, mSpeed: i as f32, mAngle: 0.0 });
        }
        world.install_graphics(GraphicTable::default());
        assert!(world.graphics().lookup(handle).is_none());
        // Every other row can be released, not the one still read.
        assert_eq!(library.unreachable_rows().count(), 32);
        release_retired(&library);
        assert_eq!(media.loaded().parts.orbitals[127].mSpeed, 127.0);
        assert_eq!(use_graphic(&reader, false), 0);
        assert_eq!(media.usage.count(), 1);
        assert_eq!(use_graphic(&reader, true), 0);
        assert_eq!(media.usage.count(), 2);
        drop(reader);
        let row = library.unreachable_rows().find(|row| row.definition.fields.mMediaIndex == 7).unwrap();
        assert_eq!(graphic_media(row).usage.count(), 2);
        release_retired(&library);
        assert_eq!(graphic_media(row).usage.count(), 0);
        assert!(graphic_media(row).loaded().parts.orbitals.is_empty());
        let mut next = library.next_table();
        assert_ne!(push_media(&mut next, 7, loader), handle);
    }

    #[test]
    fn a_final_media_request_collects_a_row_retired_while_it_was_in_flight() {
        let mut world = ee_sim::World::new();
        let library = world.shared.graphics.clone();
        let media = ee_render::media::GameMedia::new();
        let retained = Arc::downgrade(&media.textures);
        let mut table = GraphicTable::default();
        let handle = push_media(&mut table, 1, Arc::new(Loader::new(media, &library)));
        world.install_graphics(table);
        let request = world.graphics().lookup(handle).unwrap().clone();
        graphic_media(&request).usage.set_count(3);
        world.install_graphics(GraphicTable::default());
        release_retired(&library);
        assert!(retained.upgrade().is_some());
        assert_eq!(graphic_request(&library, request, false), 0);
        assert!(retained.upgrade().is_none());
    }

    /// The simulation's models do not depend on the media: they are there before the first load and after the last
    /// release, and a placement neither waits for a pending load nor runs it.
    #[test]
    fn a_graphic_has_its_models_whether_or_not_its_media_is_loaded() {
        use ee_sim::geom::{catalog::CatalogBuilder, graphic::ModelKey, model_store::CemModel, model_tree::ModelTree};
        #[derive(Default)]
        struct Counting(AtomicU32);
        impl GraphicMediaLoader for Counting {
            fn want(&self, _: Arc<GraphicRow>) {
                panic!("nothing is drawn")
            }
            fn load(&self, _: &GraphicRow) -> i32 {
                self.0.fetch_add(1, Ordering::Relaxed);
                0
            }
            fn unload(&self, _: &GraphicRow) -> bool {
                true
            }
        }
        let loader = Arc::new(Counting::default());
        let mut models = CatalogBuilder::default();
        models.add_model(ModelKey::unshared(b"tower"), ModelTree::from_cem(&CemModel::refused(), &[]));
        models.add_row(0, b"tower", Default::default(), &GraphicDefinition::default().fields);
        let mut table = GraphicTable::default();
        let handle = push_media(&mut table, 1, loader.clone());
        table.install_models(Arc::new(models.finish()));
        let mut world = ee_sim::World::new();
        let library = world.shared.graphics.clone();
        world.install_graphics(table);
        let graphics = world.graphics();
        let row = graphics.lookup(handle).unwrap();
        let usage = &graphic_media(row).usage;
        let handle = handle as u64;
        let model = graphics.main(handle);
        assert!(model.is_some());
        with_graphic_loads_deferred(&library, || {
            graphic_request(&library, row.clone(), true);
            let placed = std::thread::scope(|scope| scope.spawn(|| graphics.model(handle, 7)).join().unwrap());
            assert_eq!(placed, model);
            assert!(usage.is_loading());
            assert_eq!(loader.0.load(Ordering::Relaxed), 0);
        });
        assert_eq!((usage.count(), loader.0.load(Ordering::Relaxed)), (1, 1));
        graphic_request(&library, row.clone(), false);
        assert_eq!((usage.count(), graphics.main(handle)), (0, model));
    }

    #[test]
    fn deferred_graphic_loads_are_counted_at_once_and_loaded_after_the_edit() {
        #[derive(Default)]
        struct Counting {
            loads: AtomicU32,
            unloads: AtomicU32,
        }
        impl GraphicMediaLoader for Counting {
            fn want(&self, _: Arc<GraphicRow>) {
                panic!("nothing is drawn")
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
        let mut table = GraphicTable::default();
        let handles = [1, 2].map(|index| push_media(&mut table, index, counting.clone()));
        let mut world = ee_sim::World::new();
        let library = world.shared.graphics.clone();
        world.install_graphics(table);
        let [a, b] = handles.map(|handle| world.graphics().lookup(handle).unwrap().clone());
        fn usage(row: &GraphicRow) -> &MediaUse {
            &graphic_media(row).usage
        }
        let loads = || counting.loads.load(Ordering::Relaxed);
        let unloads = || counting.unloads.load(Ordering::Relaxed);
        with_graphic_loads_deferred(&library, || {
            assert_eq!(graphic_request(&library, a.clone(), true), 0);
            assert_eq!((usage(&a).count(), usage(&a).is_loading(), loads()), (1, true, 0));
            // a second use of a row still to load here neither loads nor waits for itself
            assert_eq!(graphic_request(&library, a.clone(), true), 0);
            assert_eq!((usage(&a).count(), loads()), (2, 0));
            // a nested scope is the outer one's
            with_graphic_loads_deferred(&library, || graphic_request(&library, b.clone(), true));
            assert_eq!((usage(&b).count(), usage(&b).is_loading(), loads()), (1, true, 0));
            // a release of a row still to load here: loaded first, then released as at once
            graphic_request(&library, b.clone(), false);
            assert_eq!((usage(&b).count(), usage(&b).is_loading(), loads(), unloads()), (0, false, 1, 1));
        });
        assert_eq!((usage(&a).count(), usage(&a).is_loading(), loads(), unloads()), (2, false, 2, 1));
        // outside a scope the first use loads at once
        graphic_request(&library, b.clone(), true);
        assert_eq!((usage(&b).count(), usage(&b).is_loading(), loads()), (1, false, 3));

        // If the table changes before the first load finishes, the batch is the last reader.
        graphic_request(&library, b.clone(), false);
        with_graphic_loads_deferred(&library, || {
            graphic_request(&library, b, true);
            world.install_graphics(GraphicTable::default());
            release_retired(&library);
            assert_eq!((loads(), unloads()), (3, 2));
        });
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
