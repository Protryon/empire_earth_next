//! The data pre-loading thread's media objects' bodies (world lane round 2): the graphic object table's dump and
//! delete and the turret part lookup (`EEGraphicObject`), the graphic effects' links, dump, unload and random graphic
//! (`EEGraphicEffect`), the sound table's dump and unload and a one-shot play (`EESoundObject`), the music table's
//! "New Music.txt" override and shared per-epoch songs.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI32, AtomicU16, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::gamecpp::database;
use ee_audio::sound::conductorobj::{ConductorError, ConductorId, ScoreId};
use ee_audio::sound::managerobj::{CategoryId, Node, SampleId, SoundManagerId};
use ee_base::fs::spec::FileSpec;
use ee_base::fs::{FsFile, GameFile};
use ee_base::random::LcgRandom;
use ee_base::ustring::ByteText;
use ee_data::keys::KeyIssuer;
use ee_data::media::MediaUse;
use ee_sim::ids::{GraphicObjectHandle, SoundInstanceHandle, SoundObjectHandle};
use ee_sim::units::audio::{Audio, SoundRecord, Sounds, VoiceAction};

use ee_data::tables::EeDataSoundFields;
use ee_render::renderer::textures::TextureLibrary;
use ee_render::scene::gobj_media::{self, GraphicMedia, GraphicMediaLoader, LoadedGraphic};

#[cfg(test)]
use ee_sim::geom::graphic::Tags;

// ---- Rust-allocated EEGraphicObject, EEGraphicEffect, EEMusicObject

use ee_sim::geom::graphic_store::{GraphicDefinition, GraphicLibrary, GraphicRow, GraphicTable, GRAPHIC_NAMES};
/// A song shared by the epoch catalog and the music thread.
pub(crate) struct EeGameMusicObject {
    key: SongKey,
    pub(crate) fields: ee_data::tables::EeDataMusicFields,
    usage: MediaUse,
    filename: Box<[u8]>,
    /// The loaded score's id, -1 for none (kept in an atomic: see [`EeGameMusicObject::score_id`]).
    score_id: AtomicI32,
}

/// Release what the rows of earlier tables still have loaded, once nothing else holds them.
pub(crate) fn release_retired(graphics: &GraphicLibrary) {
    for row in graphics.unreachable_rows() {
        if let Some(media) = GraphicMedia::of(row) {
            media.retire(row);
        }
    }
}

/// Load a graphic that is about to be seen, unless someone asked for it already.
pub(crate) fn load_ahead(graphics: &GraphicLibrary, row: Arc<GraphicRow>) {
    if let Some(media) = GraphicMedia::of(&row).filter(|media| media.first_request()) {
        media.load(&row);
        drop(row);
        release_retired(graphics);
    }
}

/// Call before the session loads a media table. Its keys are numbered in a catalog that no other session has, and it
/// keeps the catalog when it loads another table. Catalog 0 belongs to tables without a session.
fn enter_catalog(session: &ee_sim::world::game_hooks::SharedWorld) {
    static LAST: AtomicU16 = AtomicU16::new(0);
    let next = || {
        let last = LAST.try_update(Ordering::Relaxed, Ordering::Relaxed, |last| last.checked_add(1));
        last.expect("media catalogs exhausted") + 1
    };
    session.graphics.enter_catalog(next);
    session.graphic_effects.enter_catalog(next);
}

/// Give the World its graphic table. The media index follows it.
fn install_graphics(sim_world: &mut ee_sim::World, table: GraphicTable) {
    sim_world.install_graphics(table);
    database::edit(|data| data.media = sim_world.graphics().media());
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

    pub(crate) fn handle(&self) -> u64 {
        self.key.raw()
    }

    pub(crate) fn score_id(&self) -> Option<ScoreId> {
        ScoreId::from_raw(self.score_id.load(Ordering::Acquire))
    }

    /// The first use loads the score (`load` answers its id); a failed load leaves the song unused.
    fn load_with(&self, load: impl FnOnce(&[u8]) -> Result<ScoreId, ConductorError>) -> Result<(), ConductorError> {
        self.usage.acquire(
            || load(&self.filename).map(|id| self.score_id.store(id.raw(), Ordering::Release)),
            || {},
            true,
        )
    }

    pub(crate) fn load(&self) -> Result<(), ConductorError> {
        self.load_with(|name| conductor().ok_or(ConductorError::Invalid)?.load_score(name))
    }

    /// The last use unloads the score; a busy conductor keeps that use for the retry.
    fn unload_with(&self, unload: impl FnOnce(ScoreId) -> Result<(), ConductorError>) -> Result<(), ConductorError> {
        let mut result = Ok(());
        self.usage.release(|| {
            result = self.score_id().map_or(Err(ConductorError::NotFound), unload);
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

/// The songs of each epoch as the last load left them, published with the database.
#[derive(Default)]
pub(crate) struct SongTable {
    epochs: Vec<Vec<Arc<EeGameMusicObject>>>,
    /// The music thread can still name a song of an earlier table.
    keys: KeyIssuer<SongKey>,
    /// Where the shuffles of these songs start.
    seed: u32,
}

impl SongTable {
    /// An empty table to replace the current one, whose keys it does not repeat.
    fn next() -> Self {
        Self { keys: database::songs().keys.continued(), ..Self::default() }
    }

    fn add_rows(&mut self, songs: &[Arc<EeGameMusicObject>], rows: &[i32]) {
        let songs = rows.iter().filter_map(|&row| songs.get(usize::try_from(row).ok()?).cloned());
        self.epochs.push(songs.collect());
    }
}

/// The music thread's shuffles of the published songs.
pub(crate) struct Playlist {
    songs: Arc<SongTable>,
    /// What each epoch has left to play.
    shuffled: Vec<Vec<u64>>,
    random: LcgRandom,
}

impl Default for Playlist {
    fn default() -> Self {
        // `URandomIntegers()`
        let random = LcgRandom { seed: 1, multiplier: 0x343fd, modulus: 0x8000_0000, increment: 0x269ec3 };
        Self { songs: Arc::default(), shuffled: Vec::new(), random }
    }
}

impl Playlist {
    /// The next song of the epoch's shuffled list. The caller owns it.
    pub(crate) fn next_song(&mut self, epoch: i32) -> Option<Arc<EeGameMusicObject>> {
        self.pick(database::songs(), epoch, LcgRandom::generate_int)
    }

    /// A song of the epoch's shuffled list, drawn by `draw` when that is empty. Another load's songs start new lists.
    fn pick(
        &mut self,
        songs: Arc<SongTable>,
        epoch: i32,
        mut draw: impl FnMut(&mut LcgRandom, i32, i32) -> i32,
    ) -> Option<Arc<EeGameMusicObject>> {
        if !Arc::ptr_eq(&self.songs, &songs) {
            self.shuffled = vec![Vec::new(); songs.epochs.len()];
            self.random.seed = songs.seed;
            self.songs = songs;
        }
        let epoch = usize::try_from(epoch).ok()?;
        let songs = self.songs.epochs.get(epoch)?;
        let handles: Vec<u64> = songs.iter().map(|song| song.handle()).collect();
        let handle = ee_data::tables::pick_song(&handles, &mut self.shuffled[epoch], |low, high| {
            draw(&mut self.random, low, high)
        })?;
        songs.iter().find(|song| song.handle() == handle).cloned()
    }
}

/// The music thread keeps its current track until it has unloaded it.
pub fn clear_songs() {
    database::set_songs(SongTable::next());
}

/// Loads the graphics of one table. Its thread loads what a drawing asked for.
struct Loader {
    media: ee_render::media::GameMedia,
    wanted: std::sync::mpsc::Sender<Arc<GraphicRow>>,
}

impl Loader {
    fn new(media: ee_render::media::GameMedia, graphics: &Arc<GraphicLibrary>) -> Self {
        let (wanted, rows) = std::sync::mpsc::channel::<Arc<GraphicRow>>();
        // SIM_MODE handles requests inline in want().
        if ee_base::plat_core::sim::SIM_MODE.get() {
            return Self { media, wanted };
        }
        let graphics = Arc::downgrade(graphics);
        // The thread ends with the loader, once no row of the table is left.
        std::thread::Builder::new()
            .name("graphic media".into())
            .spawn(move || {
                for row in rows {
                    let Some(graphics) = graphics.upgrade() else { break };
                    let start = std::time::Instant::now();
                    let name = String::from_utf8_lossy(&row.definition.names[0]).into_owned();
                    if let Some(media) = GraphicMedia::of(&row) {
                        media.load(&row);
                    }
                    drop(row);
                    release_retired(&graphics);
                    // Each line is a graphic that the preloader should have asked for.
                    ee_render::renderer::system::log_line(&format!(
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
    fn host(&self) -> gobj_media::GobjHost<'_> {
        gobj_media::GobjHost {
            textures: &self.media.textures,
            load_texture: TextureLibrary::load,
            release_texture: TextureLibrary::release,
        }
    }
}

impl GraphicMediaLoader for Loader {
    fn want(&self, row: Arc<GraphicRow>) {
        // A headless capture must not depend on when a thread runs.
        if ee_base::plat_core::sim::SIM_MODE.get() {
            if let Some(media) = GraphicMedia::of(&row) {
                media.load(&row);
            }
            return;
        }
        // Without the thread nothing is drawn, as for a file that is not there.
        let _ = self.wanted.send(row);
    }

    fn load(&self, object: &GraphicRow) -> LoadedGraphic {
        #[cfg(not(test))]
        {
            let data_path = crate::gamecpp::startup::data_path();
            let host = self.host();
            let load = crate::gamecpp::global_objects::with_settings(|p| gobj_media::GobjLoad {
                data_path: data_path.as_deref(),
                pixel_depth: p.texture_bit_depth as u32,
                mip_levels_to_drop: p.mip_levels_to_drop as u32,
                host: &host,
                models: &self.media.models,
            });
            LoadedGraphic::load(&object.definition, &load)
        }
        #[cfg(test)]
        {
            let _ = object;
            panic!("no graphics in the tests")
        }
    }

    fn unload(&self, object: &GraphicRow, loaded: LoadedGraphic) {
        loaded.unload(&object.definition, &self.host(), &self.media.models);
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
pub(crate) fn media_count() -> u32 {
    database::data().media.len() as u32
}

/// `EEMedia::Get(index)`: the media table's entry.
pub(crate) fn media_get(index: u32) -> Option<GraphicObjectHandle> {
    GraphicObjectHandle::from_media_index(&database::data(), index)
}

/// One line of a dump, up to its first NUL, into the file's stream.
pub(crate) fn print(file: &mut FileSpec, line: &[u8]) {
    file.write_stream(ee_base::ustring::until_nul(line));
}

/// Sound handles are opaque keys. A playback operation holds a reference while the
/// table is unlocked, including across callbacks into the sound manager.
pub(crate) struct Sound {
    filename: Box<[u8]>,
    record: Arc<SoundRecord>,
    /// The sample's raw id (`u32::MAX`: none).
    sample: AtomicU32,
    usage: MediaUse,
}

impl Sound {
    fn new(filename: Box<[u8]>, fields: EeDataSoundFields) -> Self {
        Self {
            filename,
            record: Arc::new(SoundRecord::new(fields)),
            sample: AtomicU32::new(u32::MAX),
            usage: MediaUse::default(),
        }
    }

    pub(crate) fn fields(&self) -> EeDataSoundFields {
        self.record.snapshot()
    }

    pub(crate) fn sample(&self) -> Option<SampleId> {
        SampleId::from_raw(self.sample.load(Ordering::Acquire))
    }

    /// Loads the row's sample. The row has none before a load, after a failed one and after the release.
    fn load_sample(&self, load: impl FnOnce(&[u8], EeDataSoundFields) -> Option<SampleId>) -> Option<SampleId> {
        if self.filename.is_empty() {
            return None;
        }
        let id = load(&self.filename, self.fields());
        self.sample.store(id.map_or(u32::MAX, SampleId::raw), Ordering::Release);
        id
    }

    fn load_with(&self, load: impl FnOnce(&[u8], EeDataSoundFields) -> Option<SampleId>) -> Result<(), NoSample> {
        self.usage.acquire(|| self.load_sample(load).map(drop).ok_or(NoSample), || {}, false)
    }

    fn unload_with(&self, unload: impl FnOnce(SampleId)) {
        self.usage.release(|| {
            if let Some(sample) = self.sample() {
                unload(sample);
            }
            self.sample.store(u32::MAX, Ordering::Release);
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

/// The sounds as the last load left them, published with the database.
#[derive(Default)]
pub(crate) struct SoundTable {
    rows: Vec<Arc<Sound>>,
    /// The rows' keys, in the same order.
    keys: Vec<SoundObjectHandle>,
    issuer: KeyIssuer<SoundObjectHandle>,
}

ee_data::issued_keys! {
    pub(crate) SongKey = Song;
}

impl SoundTable {
    /// An empty table to replace the current one, whose keys it does not repeat.
    fn next() -> Self {
        Self { issuer: database::sounds().issuer.continued(), ..Self::default() }
    }

    fn push(&mut self, sound: Sound) {
        self.rows.push(Arc::new(sound));
        self.keys.push(self.issuer.issue());
    }

    fn handle(&self, index: u32) -> Option<SoundObjectHandle> {
        self.keys.get(index as usize).copied()
    }

    fn publish(&self, sounds: &ee_sim::units::audio::Sounds) {
        sounds.replace(self.rows.iter().zip(&self.keys).map(|(row, &key)| {
            let sample = Arc::downgrade(&row.record);
            (key, sample, row.filename.as_ref())
        }));
    }

    fn index_of(&self, sound: SoundObjectHandle) -> Option<usize> {
        // Keys are issued in row order.
        self.keys.binary_search(&sound).ok()
    }

    fn lookup(&self, sound: SoundObjectHandle) -> Option<Arc<Sound>> {
        self.index_of(sound).map(|i| Arc::clone(&self.rows[i]))
    }
}

fn replace_sounds(owner: &ee_sim::world::game_hooks::SharedWorld, table: SoundTable) {
    table.publish(&owner.sounds);
    database::set_sounds(table);
}

pub(crate) fn sound_obj(sound: SoundObjectHandle) -> Option<Arc<Sound>> {
    database::sounds().lookup(sound)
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
fn load_sample(name: &[u8], fields: EeDataSoundFields) -> Option<SampleId> {
    sound_manager().and_then(|m| m.load(name, CategoryId(fields.category as u32), fields.max_instances as u32))
}

fn unload_sample(id: SampleId) {
    if let Some(m) = sound_manager() {
        let _ = m.unload(id);
    }
}

// ---- EEGraphicObject

/// `EEDumpGraphicObjectTable`: each graphic object that is loaded, with its file name.
pub fn dump_graphic_objects(file: &mut FileSpec, sim_world: &ee_sim::World) {
    print(file, b"\n\n**********Graphic Object Table*********\n\n");
    let graphics = sim_world.graphics();
    for row in graphics.rows() {
        if GraphicMedia::of(row).is_some_and(|media| media.loaded().is_some()) {
            print(file, &[b"\t", &row.definition.names[0][..], b" (filename) is loaded\n"].concat());
        }
    }
}

/// "\t<name><what> has a media count of <count>\n" (the dumps' `%s ... %ld`).
pub fn media_count_line(name: &[u8], what: &[u8], count: i32) -> Vec<u8> {
    [b"\t", name, what, format!(" has a media count of {count}\n").as_bytes()].concat()
}

/// `EEDeleteMediaTable`: every entry deleted, the table emptied.
pub(crate) fn delete_media_table(sim_world: &mut ee_sim::World) {
    enter_catalog(&sim_world.shared);
    install_graphics(sim_world, GraphicTable::default());
}

// ---- EEGraphicEffect

pub(crate) fn unload_effects(session: &ee_sim::world::game_hooks::SharedWorld) {
    session.graphic_effects.replace(Vec::new());
}

// ---- EESoundObject

/// `EESoundObject::Dump`: each sound still loaded, with its use count.
pub fn dump_sounds(file: &mut FileSpec) {
    print(file, b"\n\n**********Sound Object Table*********\n\n");
    for row in &database::sounds().rows {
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
    fn play(&self, sample: Option<SampleId>, [volume, pan, pitch]: [f32; 3], looping: bool) {
        if let (Some(m), Some(sample)) = (sound_manager(), sample) {
            m.play(sample, volume, pan, pitch, looping);
        }
    }
    fn referenced(&self, [volume, pan, pitch]: [f32; 3], looping: bool) -> Option<Arc<Playing>> {
        let node = sound_manager()?.play_node(self.sample()?, volume, pan, pitch, looping)?;
        Some(Arc::new(Playing(node)))
    }
}

#[derive(Debug)]
struct Playing(Node);

impl Playing {
    fn active(&self) -> bool {
        sound_manager().and_then(|m| m.node_instance_id(self.0)).is_some()
    }
    fn looping(&self) -> bool {
        sound_manager().and_then(|m| m.node_is_looping(self.0)).unwrap_or(false)
    }
    fn stop(&self, immediate: bool) {
        if let Some(m) = sound_manager() {
            m.stop_node(self.0, immediate);
        }
    }
    fn parameters(&self, [volume, pan, pitch]: [f32; 3]) {
        if let Some(m) = sound_manager() {
            let _ = m.node_set_parameters(self.0, volume, pan, pitch);
        }
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.0.dereference();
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

/// A sound without a sample: it has no file name, is not in the session, or its sample did not load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoSample;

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
            sound_obj(handle).filter(|sound| Arc::ptr_eq(&sound.record, &record))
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
/// `lead(index)` and `each(index, bytes)` (a failed read still hands the buffer on). Returns the last read's result.
pub fn read_records<F: FsFile>(
    file: &mut F,
    size: usize,
    begin: impl FnMut(u32) -> bool,
    mut lead: impl FnMut(u32),
    mut each: impl FnMut(u32, &[u8]),
) -> ee_base::fs::Result<()> {
    read_prefixed(file, size, begin, |_, i| lead(i), |i, bytes, ()| each(i, bytes))
}

/// Move the row's owned prefix into its decoder, including on a short read.
fn read_prefixed<F: FsFile, T>(
    file: &mut F,
    size: usize,
    mut begin: impl FnMut(u32) -> bool,
    mut lead: impl FnMut(&mut F, u32) -> T,
    mut each: impl FnMut(u32, &[u8], T),
) -> ee_base::fs::Result<()> {
    let mut record = vec![0u8; size];
    let count = file.read_u32();
    let mut result = count.map(drop);
    if let Some(count) = count.ok().filter(|&count| begin(count)) {
        for i in 0..count {
            let prefix = lead(file, i);
            result = file.read_bytes(&mut record).map(drop);
            each(i, &record, prefix);
        }
    }
    result
}

/// [`read_prefixed`] over `file`, opened for reading first and closed after.
fn read_table<T>(
    file: &mut GameFile,
    size: usize,
    begin: impl FnMut(u32) -> bool,
    lead: impl FnMut(&mut GameFile, u32) -> T,
    each: impl FnMut(u32, &[u8], T),
) -> ee_base::fs::Result<()> {
    let _ = file.as_file_mut().open(ee_base::lle_enums::FileAccess::Read);
    let result = read_prefixed(file, size, begin, lead, each);
    let _ = file.as_file_mut().close();
    result
}

/// `EESoundObject::Get`: the sound at a table index, none past the end.
pub(crate) fn sound_get(index: u32) -> Option<SoundObjectHandle> {
    database::sounds().handle(index)
}

/// The calamity capture stores the table size for an unknown sound.
pub(crate) fn sound_object_index(sound: SoundObjectHandle) -> i64 {
    let table = database::sounds();
    table.index_of(sound).unwrap_or(table.rows.len()) as i64
}

/// Publish the complete table after decoding all rows. As before, a missing
/// count leaves the old table intact and a short row is still decoded.
pub(crate) fn load_sounds(
    session: &ee_sim::world::game_hooks::SharedWorld,
    file: &mut GameFile,
) -> ee_base::fs::Result<()> {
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
        if !ee_base::plat_core::sim::match_worker() {
            load_samples(database::sounds().rows.clone());
        }
    }
    result
}

/// Load every sound's sample on a thread of its own and keep it, so that a sound plays whatever asks for it. All files
/// of the table together take about 24 MB, as in their files. The same thread loads the screens' music, which is never
/// kept waiting for the other sounds: decoding one track takes more than 100 ms.
fn load_samples(rows: Vec<Arc<Sound>>) {
    std::thread::Builder::new()
        .name("sound samples".into())
        .spawn(move || {
            let manager = sound_manager();
            for row in rows {
                if let Some(manager) = manager {
                    manager.load_music();
                }
                // A sound without its file stays silent.
                let _ = row.load_with(load_sample);
            }
            if let Some(manager) = manager {
                manager.serve_music();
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
    file: &mut GameFile,
    media: ee_render::media::GameMedia,
    sim_world: &mut ee_sim::World,
) -> ee_base::fs::Result<()> {
    enter_catalog(&sim_world.shared);
    let loader = Arc::new(Loader::new(media, &sim_world.shared.graphics));
    let (result, table) = read_graphics(file, sim_world.shared.graphics.next_table(), loader);
    if let Some(table) = table {
        install_graphics(sim_world, table);
    }
    result
}

/// The graphic table, with every row's models for the simulation. Their textures and meshes load at a row's first use.
fn read_graphics(
    file: &mut GameFile,
    mut next: GraphicTable,
    loader: Arc<Loader>,
) -> (ee_base::fs::Result<()>, Option<GraphicTable>) {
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
                row.sounds[0][k] = s1;
                if s1.is_none() {
                    row.fields.sound1_frames[k] = u32::MAX;
                }
                let s2 = sound_get(sounds.sound2[k]);
                row.sounds[1][k] = s2;
                if s2.is_none() {
                    row.fields.sound2_frames[k] = u32::MAX;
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
pub(crate) fn load_effects(
    session: &ee_sim::world::game_hooks::SharedWorld,
    file: &mut GameFile,
) -> ee_base::fs::Result<()> {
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
                object: media_get(link.media as u32),
                linked: link.linked,
            }));
        },
    );
    enter_catalog(session);
    session.graphic_effects.replace(rows);
    result
}

/// `EEMusicObject::LoadTable`: the songs by epoch (a "New Music.txt" override plays in every epoch instead of the
/// table); the rules' per-epoch music from each row's flags (a no-op when epochs.yaml names it).
pub fn load_music(file: &mut GameFile) -> ee_base::fs::Result<()> {
    let size = ee_data::tables::DbMusic::SIZE;
    let mut next = SongTable { seed: ee_base::time::current_time(), ..SongTable::next() };
    let override_song = read_new_music();
    let mut result = Ok(());
    if let Ok(record) = &override_song {
        let song = EeGameMusicObject::from_record(record, next.keys.issue());
        next.epochs = vec![vec![song]; database::data().rules.epochs.len()];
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
    database::set_songs(next);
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

// ---- the C++ forwards

/// Ignore cleared or stale selections in the debug sound controls.
pub(crate) fn sound_set_volume(sound: SoundObjectHandle, volume: f32) {
    if let Some(row) = sound_obj(sound) {
        row.record.set_volume(volume);
    }
}

/// The aim point of a graphic that has a model.
pub(crate) fn graphic_default_point(
    object: Option<GraphicObjectHandle>,
    sim_world: &ee_sim::World,
) -> Option<ee_base::math::types::Ge3DPoint> {
    let models = sim_world.graphics().lookup(object)?.models()?;
    models.shared.map(|_| models.points.default_point)
}

pub(crate) fn graphic_sound(
    model: Option<GraphicObjectHandle>,
    second: bool,
    index: usize,
    sim_world: &ee_sim::World,
) -> Option<SoundObjectHandle> {
    let row = sim_world.graphics().lookup(model)?;
    row.definition.sounds[usize::from(second)].get(index).copied().flatten()
}

/// The definition of a registered graphic.
pub(crate) fn graphic(handle: Option<GraphicObjectHandle>, sim_world: &ee_sim::World) -> Option<&GraphicDefinition> {
    sim_world.graphics().lookup(handle).map(|row| &row.definition)
}

/// The sound's sample (None: no such sound, or it is not loaded).
pub(crate) fn sound_sample_id(sound: SoundObjectHandle) -> Option<SampleId> {
    sound_obj(sound)?.sample()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Counts what it loads and unloads.
    #[derive(Default)]
    struct Counting {
        loads: AtomicU32,
        unloads: AtomicU32,
    }

    impl Counting {
        fn counts(&self) -> (u32, u32) {
            (self.loads.load(Ordering::Relaxed), self.unloads.load(Ordering::Relaxed))
        }
    }

    impl GraphicMediaLoader for Counting {
        fn want(&self, _: Arc<GraphicRow>) {
            panic!("nothing is drawn")
        }
        fn load(&self, _: &GraphicRow) -> LoadedGraphic {
            self.loads.fetch_add(1, Ordering::Relaxed);
            LoadedGraphic::default()
        }
        fn unload(&self, _: &GraphicRow, _: LoadedGraphic) {
            self.unloads.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn push_media(
        table: &mut GraphicTable,
        index: i32,
        loader: Arc<dyn GraphicMediaLoader>,
    ) -> Option<GraphicObjectHandle> {
        let mut row = GraphicDefinition::default();
        row.fields.media_index = index;
        table.push_with_media(row, Default::default(), Some(Box::new(GraphicMedia::new(loader))))
    }

    #[test]
    fn sound_handles_resolve_by_row_and_playback_can_outlive_the_table() {
        let mut table = SoundTable::default();
        let fields = EeDataSoundFields { volume: 0.5, category: 3, looping: true, ..Default::default() };
        table.push(Sound::new(Box::from(&b"first.wav"[..]), fields));
        let key = table.handle(0).unwrap();
        table.push(Sound::new(Box::from(&b"second.wav"[..]), fields));
        assert_eq!(table.handle(0), Some(key));
        assert_ne!(table.handle(1), Some(key));
        assert!(table.handle(2).is_none());
        assert!(table.lookup(SoundObjectHandle::from_raw(u64::MAX).unwrap()).is_none());
        let sounds = ee_sim::units::audio::Sounds::default();
        table.publish(&sounds);
        let pinned = sounds.record(key).unwrap();
        let playing = table.lookup(key).unwrap();
        let weak = Arc::downgrade(&playing);
        let other = Arc::downgrade(&table.rows[1]);
        playing.record.set_volume(0.75);
        assert_eq!(table.lookup(key).unwrap().fields().volume, 0.75);
        assert_eq!(table.rows[1].fields(), fields);
        drop(table);
        assert!(other.upgrade().is_none());
        assert_eq!(&*playing.filename, b"first.wav");
        assert!(playing.fields().looping);
        drop(playing);
        assert!(weak.upgrade().is_none()); // a metadata reader does not pin the sample
        assert_eq!(pinned.snapshot().volume, 0.75);
        drop(pinned);
        assert!(weak.upgrade().is_none());
        assert!(sounds.record(key).is_none());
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
            SampleId::from_raw(71)
        });
        let second = sound.load_with(|_, _| unreachable!());
        let sample = sound.sample();
        let mut released = Vec::new();
        sound.unload_with(|id| released.push(id.raw()));
        let remaining = sound.sample();
        sound.unload_with(|id| released.push(id.raw()));
        assert_eq!((first, second), (Ok(()), Ok(())));
        assert_eq!((sample, remaining), (SampleId::from_raw(71), SampleId::from_raw(71)));
        assert_eq!(released, [71]);
        assert_eq!(sound.sample(), None);
        assert_eq!(sound.usage.count(), 0);
    }

    #[test]
    fn a_sound_that_is_not_loaded_has_no_sample_to_play_or_release() {
        // (its sample was 0, which is the first sound loaded: it played that one, and its release took a load from it)
        for name in [&b""[..], b"missing.wav"] {
            let sound = Sound::new(Box::from(name), EeDataSoundFields::default());
            assert_eq!(sound.sample(), None);
            let result = sound.load_with(|_, _| None);
            let count = sound.usage.count();
            let mut released = None;
            sound.unload_with(|id| released = Some(id));
            assert_eq!((result, count, released), (Err(NoSample), 1, None));
            assert_eq!(sound.sample(), None);
        }
    }

    fn test_song(name: &[u8], keys: &mut KeyIssuer<SongKey>) -> Arc<EeGameMusicObject> {
        let record = ee_data::tables::new_music_record(name, [0.25, 0.5, 0.75, 1.0]);
        EeGameMusicObject::from_record(&record, keys.issue())
    }

    #[test]
    fn epochs_share_songs_and_playback_outlives_catalog_teardown() {
        let mut table = SongTable::default();
        let songs = [&b"first"[..], b"second", b"unused"].map(|name| test_song(name, &mut table.keys));
        let unused = Arc::downgrade(&songs[2]);
        table.add_rows(&songs, &[-1, 0, 9, 1]);
        table.add_rows(&songs, &[1, 1]);
        drop(songs);
        assert!(unused.upgrade().is_none());
        let table = Arc::new(table);
        let mut library = Playlist::default();
        assert!(library.pick(table.clone(), -1, |_, _, _| unreachable!()).is_none());
        assert!(library.pick(table.clone(), 2, |_, _, _| unreachable!()).is_none());
        let selected = library.pick(table.clone(), 0, |_, low, _| low).unwrap();
        assert_eq!(&*selected.filename, b"second.sgt");
        assert_eq!(selected.fields.reverb_gain, 0.25);
        assert_eq!(&*library.pick(table.clone(), 0, |_, _, _| unreachable!()).unwrap().filename, b"first.sgt");
        assert!(Arc::ptr_eq(&selected, &library.pick(table.clone(), 1, |_, low, _| low).unwrap()));
        assert!(Arc::ptr_eq(&selected, &library.pick(table.clone(), 1, |_, _, _| unreachable!()).unwrap()));
        let weak = Arc::downgrade(&selected);
        drop((library, table));
        assert_eq!(Arc::strong_count(&selected), 1);
        drop(selected);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn the_songs_of_another_load_start_new_shuffles_from_its_seed() {
        let load = |seed, keys: KeyIssuer<SongKey>| {
            let mut table = SongTable { seed, keys, ..Default::default() };
            let songs = [&b"a"[..], b"b", b"c"].map(|name| test_song(name, &mut table.keys));
            table.add_rows(&songs, &[0, 1, 2]);
            Arc::new(table)
        };
        let names = |list: &mut Playlist, table: &Arc<SongTable>, count: usize| -> Vec<Box<[u8]>> {
            let pick = |_| list.pick(table.clone(), 0, LcgRandom::generate_int).unwrap().filename.clone();
            (0..count).map(pick).collect()
        };
        let first = load(7, KeyIssuer::new());
        let second = load(7, first.keys.continued());
        let mut library = Playlist::default();
        let played = names(&mut library, &first, 2);
        // A song of the first load is not left over, and the generator starts again.
        let restarted = names(&mut library, &second, 3);
        assert_eq!(restarted[..2], played);
        assert_ne!(first.epochs[0][0].handle(), second.epochs[0][0].handle());
        let empty = Arc::new(SongTable { keys: second.keys.continued(), ..Default::default() });
        assert!(library.pick(empty, 0, |_, _, _| unreachable!()).is_none());
    }

    #[test]
    fn score_load_failure_and_busy_unload_keep_the_expected_reference_counts() {
        let song = test_song(b"Theme", &mut KeyIssuer::new());
        let twelve = ScoreId::from_raw(12).unwrap();
        assert_eq!(song.load_with(|_| Err(ConductorError::Invalid)), Err(ConductorError::Invalid));
        assert_eq!((song.score_id(), song.usage.count()), (None, 0));
        assert_eq!(song.load_with(|_| Err(ConductorError::Music)), Err(ConductorError::Music));
        assert_eq!((song.score_id(), song.usage.count()), (None, 0));
        assert_eq!(
            song.load_with(|name| {
                assert_eq!(name, b"Theme.sgt");
                Ok(twelve)
            }),
            Ok(())
        );
        assert_eq!(song.load_with(|_| unreachable!()), Ok(()));
        assert_eq!((song.score_id(), song.usage.count()), (Some(twelve), 2));
        assert_eq!(song.unload_with(|_| unreachable!()), Ok(()));
        assert_eq!(song.unload_with(|_| Err(ConductorError::Busy)), Err(ConductorError::Busy));
        assert_eq!((song.score_id(), song.usage.count()), (Some(twelve), 1));
        assert_eq!(
            song.unload_with(|id| {
                assert_eq!(id, twelve);
                Ok(())
            }),
            Ok(())
        );
        assert_eq!((song.score_id(), song.usage.count()), (None, 0));
    }

    #[test]
    fn the_dump_lines_are_the_printf_texts() {
        assert_eq!(media_count_line(b"a.cem", b" (filename)", 3), b"\ta.cem (filename) has a media count of 3\n");
        assert_eq!(media_count_line(b"boom", b"", -1), b"\tboom has a media count of -1\n");
    }

    #[test]
    fn a_graphic_key_finds_no_graphic_of_another_session() {
        fn install(index: i32) -> (ee_sim::World, Option<GraphicObjectHandle>) {
            let mut world = ee_sim::World::new();
            enter_catalog(&world.shared);
            let mut table = world.shared.graphics.next_table();
            let row = push_media(&mut table, index, Arc::new(Loader::new(Default::default(), &Default::default())));
            world.install_graphics(table);
            (world, row)
        }
        let (a, first) = install(1);
        let (b, second) = install(2);
        let index = |handle, world| graphic(handle, world).map(|graphic| graphic.fields.media_index);
        assert_eq!((index(first, &a), index(second, &a)), (Some(1), None));
        assert_eq!((index(first, &b), index(second, &b)), (None, Some(2)));
        for unknown in [0, 1, u64::MAX] {
            assert_eq!(index(GraphicObjectHandle::from_raw(unknown), &a), None);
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
        assert_eq!(result, Ok(()));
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
        let part = graphics.part(None, 0, Tags::WeaponWithTurrets);
        assert!(part.model.is_none());
        assert_eq!(part.tag_count, None);
        assert!(part.points.is_empty());
        assert!(graphics.turret(None, 0).is_none());
    }

    #[test]
    fn a_graphic_part_reads_one_animation() {
        let mut row = GraphicDefinition::default();
        row.sounds[0][3] = SoundObjectHandle::from_raw(15);
        row.sounds[1][3] = SoundObjectHandle::from_raw(32);
        row.fields.media_index = 1;
        let mut table = GraphicTable::default();
        let handle = table.push(row);
        assert_eq!(table.part(handle, usize::MAX, Tags::Count).sounds, [None, None]);
        let part = table.part(handle, 3, Tags::WeaponWithTurrets);
        assert_eq!(part.sounds, [15, 32].map(SoundObjectHandle::from_raw));
        assert_eq!(part.tag_count, None);
        assert!(part.points.is_empty());
    }

    #[test]
    fn graphic_handles_expire_without_invalidating_an_in_flight_reader() {
        let loader = Arc::new(Counting::default());
        let mut table = GraphicTable::default();
        push_media(&mut table, 0, loader.clone());
        assert_eq!(table.row_count(), 1);
        assert_eq!(table.handles().count(), 0);
        assert!(table.lookup(None).is_none());
        let handle = push_media(&mut table, 7, loader.clone());
        assert_eq!(table.handles().next(), handle);
        for _ in 0..32 {
            push_media(&mut table, 1, loader.clone());
        }
        let mut world = ee_sim::World::new();
        let library = world.shared.graphics.clone();
        world.install_graphics(table);
        let reader = world.graphics().lookup(handle).unwrap().clone();
        assert_eq!(reader.definition.fields.media_index, 7);
        for _ in 0..2 {
            load_ahead(&library, reader.clone());
        }
        assert_eq!(loader.counts(), (1, 0), "a row loads once, whoever asks");
        world.install_graphics(GraphicTable::default());
        assert!(world.graphics().lookup(handle).is_none());
        // Every other row can be released, not the one still read.
        assert_eq!(library.unreachable_rows().count(), 32);
        release_retired(&library);
        assert!(GraphicMedia::of(&reader).unwrap().loaded().is_some());
        assert_eq!(loader.counts(), (1, 0));
        drop(reader);
        release_retired(&library);
        release_retired(&library);
        assert_eq!(loader.counts(), (1, 1));
        let mut next = library.next_table();
        assert_ne!(push_media(&mut next, 7, loader), handle);
    }

    #[test]
    fn a_retired_row_lets_go_of_the_renderers_caches_once_its_last_reader_is_done() {
        let mut world = ee_sim::World::new();
        let library = world.shared.graphics.clone();
        let media = ee_render::media::GameMedia::default();
        let retained = Arc::downgrade(&media.textures);
        let mut table = GraphicTable::default();
        let handle = push_media(&mut table, 1, Arc::new(Loader::new(media, &library)));
        world.install_graphics(table);
        let request = world.graphics().lookup(handle).unwrap().clone();
        world.install_graphics(GraphicTable::default());
        release_retired(&library);
        assert!(retained.upgrade().is_some());
        drop(request);
        release_retired(&library);
        assert!(retained.upgrade().is_none());
    }

    /// What the start of a match does not list, such as a campaign's hero that a trigger creates or an object placed in
    /// the editor: its first drawing asks the thread for it, and neither the drawing nor the World waits for the load.
    #[test]
    fn a_graphic_that_no_list_named_loads_while_the_world_goes_on() {
        struct Held {
            thread: Loader,
            file: Mutex<std::sync::mpsc::Receiver<()>>,
        }
        impl GraphicMediaLoader for Held {
            fn want(&self, row: Arc<GraphicRow>) {
                self.thread.want(row);
            }
            fn load(&self, _: &GraphicRow) -> LoadedGraphic {
                self.file.lock().unwrap().recv().unwrap();
                LoadedGraphic::default()
            }
            fn unload(&self, _: &GraphicRow, _: LoadedGraphic) {}
        }
        let mut world = ee_sim::World::new();
        let thread = Loader::new(ee_render::media::GameMedia::default(), &world.shared.graphics);
        let (read, file) = std::sync::mpsc::channel();
        let mut table = GraphicTable::default();
        let hero = push_media(&mut table, 1, Arc::new(Held { thread, file: Mutex::new(file) }));
        world.install_graphics(table);
        let row = world.graphics().lookup(hero).unwrap().clone();
        let media = GraphicMedia::of(&row).unwrap();
        for _ in 0..3 {
            assert!(media.drawn(&row).is_none());
            // The World is still free to change: nothing here waits for the file.
            world.units_mut().insert(Box::new(ee_sim::world::Unit::new(false)), false);
        }
        read.send(()).unwrap();
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while media.drawn(&row).is_none() {
            assert!(std::time::Instant::now() < limit, "the thread has not loaded the graphic");
            std::thread::yield_now();
        }
    }

    /// The simulation's models do not depend on the media: they are there before the load, and a
    /// placement does not load it.
    #[test]
    fn a_graphic_has_its_models_before_its_media_is_loaded() {
        use ee_sim::geom::{catalog::CatalogBuilder, graphic::ModelKey, model_store::CemModel, model_tree::ModelTree};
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
        let model = graphics.main(handle);
        assert!(model.is_some());
        let placed = std::thread::scope(|scope| scope.spawn(|| graphics.model(handle, 7)).join().unwrap());
        assert_eq!((placed, loader.counts()), (model, (0, 0)));
        load_ahead(&library, row.clone());
        assert_eq!((graphics.main(handle), loader.counts()), (model, (1, 0)));
    }

    #[test]
    fn empty_debug_selections_do_not_touch_records() {
        let world = &ee_sim::World::new();
        assert!(graphic_sound(None, true, 13, world).is_none());
        assert!(graphic_default_point(None, world).is_none());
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
        assert_eq!(result, Ok(()));
        assert_eq!(leads, [0, 1]);
        assert_eq!(seen, [(0, vec![1, 2, 3]), (1, vec![4, 5, 6])]);
    }

    #[test]
    fn a_short_record_is_still_handed_on_and_its_status_returned() {
        let mut file = Mem(vec![2, 0, 0, 0, 1, 2, 3, 4], 0);
        let mut seen = Vec::new();
        let result = read_records(&mut file, 3, |_| true, |_| {}, |i, r| seen.push((i, r.to_vec())));
        assert_eq!(result, Err(ee_base::fs::Error::Native));
        // the buffer keeps the last record's bytes past a short read
        assert_eq!(seen, [(0, vec![1, 2, 3]), (1, vec![4, 2, 3])]);
    }

    #[test]
    fn no_count_or_a_refused_begin_reads_no_record() {
        let mut file = Mem(vec![1, 0], 0);
        let no_count = read_records(&mut file, 3, |_| panic!("no count"), |_| {}, |_, _| panic!());
        assert_eq!(no_count, Err(ee_base::fs::Error::Native));
        let mut file = Mem(vec![1, 0, 0, 0, 9, 9, 9], 0);
        assert_eq!(read_records(&mut file, 3, |_| false, |_| panic!(), |_, _| panic!()), Ok(()));
        assert_eq!(file.1, 4);
    }
}
