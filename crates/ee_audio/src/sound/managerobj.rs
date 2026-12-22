//! `SESoundManager` whole in Rust: the manager's objects (the sound path, the mixer, the scavenger thread, its two
//! events and the lock) around its bookkeeping and decisions (`manager.rs`), over the Rust nodes and samples
//! (`objects.rs`). A manager is a [`SoundManagerId`]: never 0 and never reused, so a destroyed manager's handle names
//! nothing. Its calls are `SoundManagerId` methods: reads answer `None` for a missing manager, status calls
//! `Err(SoundError::Invalid)`, and the calls that always succeeded return nothing.
//!
//! Every lock is taken where the C++ took it, and the checks the C++ made before taking it (a none instance id) come
//! first, before the manager is touched.

use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub use crate::sound::manager::{result_code, Node, SoundError};
use crate::sound::manager::{FileSpec, Host, NodeFields, Sample, SoundManager, NONE};
use crate::sound::mixerobj::{self, spim, MixerId};
use crate::sound::objects;
use crate::sound::sys;

/// A retained search source. A lookup can finish on the old path during SetPath.
#[cfg(not(test))]
pub type SoundPath = Option<Arc<dyn Fn(&str) -> Option<FileSpec> + Send + Sync>>;

/// The original reference-count trace addresses mock paths by index.
#[cfg(test)]
pub type SoundPath = usize;

/// A sound manager (`SESoundManager*`): a handle that is never 0, so `Option<SoundManagerId>` stands for a nullable
/// manager pointer (the game's `gSoundManager`). Handles are not reused after a manager is destroyed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SoundManagerId(NonZeroUsize);

impl SoundManagerId {
    /// The handle a raw value names (a game global holding a manager; 0: none).
    pub const fn from_raw(raw: usize) -> Option<Self> {
        match NonZeroUsize::new(raw) {
            Some(n) => Some(SoundManagerId(n)),
            None => None,
        }
    }
    /// The raw value, for a game global holding a manager (never 0).
    pub const fn raw(self) -> usize {
        self.0.get()
    }
}

/// The manager.
struct EeSoundManager {
    state: Mutex<SoundManager>,
    menu_music: Mutex<super::menu_music::State>,
    path: Mutex<SoundPath>,
    mixer: Option<MixerId>,
    /// The scavenger thread, once started.
    thread: Mutex<Option<sys::Thread>>,
    finished: sys::Event,
    exit: sys::Event,
    lock: sys::Section,
    muted: AtomicBool,
    pace: Pace,
}

/// What paces the scavenger's passes.
enum Pace {
    /// Its thread: a pass every second of real time (the game).
    RealTime,
    /// The game's clock: a pass every second of game time, run by [`advance_game_clock`] (the headless simulation,
    /// whose mixer is on the game's clock too).
    GameClock(Mutex<GamePace>),
}

/// The game-clocked scavenger's place on the game's clock.
#[derive(Debug, Default)]
struct GamePace {
    /// the game time of the last advance; None before the first (the clock starts there)
    last_ms: Option<i64>,
    /// game time since the last pass
    since_pass_ms: i64,
}

/// A pass every second, as the scavenger thread's wait.
const SCAVENGE_INTERVAL_MS: i64 = 1000;

impl GamePace {
    /// The clock reached `game_ms`: the passes due since the last advance. A clock that went back (another game)
    /// starts again from there.
    fn advance_to(&mut self, game_ms: i64) -> i64 {
        let elapsed = match self.last_ms {
            Some(last) if game_ms >= last => game_ms - last,
            _ => 0,
        };
        self.last_ms = Some(game_ms);
        self.since_pass_ms += elapsed;
        let passes = self.since_pass_ms / SCAVENGE_INTERVAL_MS;
        self.since_pass_ms %= SCAVENGE_INTERVAL_MS;
        passes
    }
}

/// The live managers by handle, and the next handle (never reused).
struct Managers {
    live: BTreeMap<SoundManagerId, Arc<EeSoundManager>>,
    next: usize,
    current: Option<SoundManagerId>,
}

static MANAGERS: Mutex<Managers> = Mutex::new(Managers { live: BTreeMap::new(), next: 1, current: None });

fn managers() -> std::sync::MutexGuard<'static, Managers> {
    MANAGERS.lock().unwrap_or_else(|e| e.into_inner())
}

/// The manager the game plays through: the last one made, until its destruction starts.
pub fn current() -> Option<SoundManagerId> {
    managers().current
}

impl SoundManagerId {
    fn get(self) -> Option<Arc<EeSoundManager>> {
        managers().live.get(&self).cloned()
    }

    /// The manager's screen music, under its own mutex (nothing for a missing manager).
    pub(super) fn with_menu_music(self, f: impl FnOnce(&mut super::menu_music::State)) {
        if let Some(manager) = self.get() {
            let mut state = manager.menu_music.lock().unwrap_or_else(|e| e.into_inner());
            f(&mut state);
        }
    }
}

/// The objects as the decisions see them: the nodes and samples (Rust's), the manager's mixer and sound path.
struct Objects {
    mixer: Option<MixerId>,
    path: SoundPath,
}

impl Objects {
    fn spim(&self) -> mixerobj::Spim {
        spim(self.mixer)
    }
}

impl Host for Objects {
    fn node_new(&mut self) -> Node {
        objects::node_new()
    }
    fn node_reference(&mut self, n: Node) {
        n.reference()
    }
    fn node_dereference(&mut self, n: Node) {
        n.dereference()
    }
    fn node(&self, n: Node) -> NodeFields {
        n.fields().unwrap_or(objects::CLEARED)
    }
    fn set_node(&mut self, n: Node, f: &NodeFields) {
        n.set_fields(*f)
    }
    // a missing sample reads as the old handle table's defaults
    fn sample_is_looping(&self, s: Sample) -> bool {
        s.is_looping().unwrap_or(false)
    }
    fn sample_set_looping(&mut self, s: Sample, looping: bool) {
        s.set_looping(looping)
    }
    fn sample_volume(&self, s: Sample) -> f32 {
        s.volume().unwrap_or(0.0)
    }
    fn sample_pan(&self, s: Sample) -> f32 {
        s.pan().unwrap_or(0.0)
    }
    fn sample_pitch(&self, s: Sample) -> f32 {
        s.pitch().unwrap_or(0.0)
    }
    fn sample_set_volume(&mut self, s: Sample, v: f32) -> i32 {
        s.set_volume(v)
    }
    fn sample_set_pan(&mut self, s: Sample, v: f32) -> i32 {
        s.set_pan(v)
    }
    fn sample_set_pitch(&mut self, s: Sample, v: f32) -> i32 {
        s.set_pitch(v)
    }
    fn sample_mixer_channel(&self, s: Sample) -> u32 {
        s.mixer_channel().unwrap_or(NONE)
    }
    fn sample_set_mixer_channel(&mut self, s: Sample, channel: u32) {
        s.store_mixer_channel(channel)
    }
    fn sample_length(&self, s: Sample) -> u32 {
        s.length_in_samples().unwrap_or(0)
    }
    fn sample_rate(&self, s: Sample) -> u32 {
        s.rate().unwrap_or(0)
    }
    fn sample_load(&mut self, file: &mut FileSpec) -> Sample {
        let s = objects::sample_new();
        s.load_wave_data(file);
        s
    }
    fn sample_duplicate(&mut self, s: Sample) -> Option<Sample> {
        let mut copy = 0usize;
        self.spim().duplicate_sample.expect("SPIMDuplicateSample")(s.0, &mut copy);
        (copy != 0).then_some(Sample(copy))
    }
    fn sample_delete(&mut self, s: Option<Sample>) {
        if let Some(s) = s {
            s.delete()
        }
    }
    fn find_file(&mut self, name: &[u8]) -> Option<FileSpec> {
        let name = std::str::from_utf8(name).ok()?;
        #[cfg(not(test))]
        {
            self.path.as_ref()?(name)
        }
        #[cfg(test)]
        {
            if self.path == 0 {
                return None;
            }
            let f = sys::ee_soundcpp_find_file(self.path, name);
            (f != 0).then_some(FileSpec(f))
        }
    }
    fn file_delete(&mut self, f: FileSpec) {
        #[cfg(test)]
        sys::ee_soundcpp_file_delete(f.0);
        #[cfg(not(test))]
        drop(f);
    }
    fn stop_channel(&mut self, channel: u32) {
        self.spim().stop_channel.expect("SPIMStopChannel")(channel);
    }
    fn set_sample_offset(&mut self, s: Sample, offset: u32) {
        self.spim().set_sample_offset.expect("SPIMSetSampleOffset")(s.0, offset);
    }
    fn channel_state(&mut self, channel: u32) -> i32 {
        self.spim().is_channel_busy_playing.expect("SPIMIsChannelBusyPlaying")(channel)
    }
    fn playback_time(&mut self, s: Sample) -> (i32, i32) {
        let (mut total, mut remaining) = (0i32, 0i32);
        self.spim().get_sample_playback_time.expect("SPIMGetSamplePlayBackTime")(s.0, &mut total, &mut remaining);
        (total, remaining)
    }
    fn set_channel_sample(&mut self, channel: u32, s: Sample) -> i32 {
        self.spim().set_channel_sample.expect("SPIMSetChannelSample")(channel, s.0)
    }
    fn play_channel(&mut self, channel: u32) {
        self.spim().play_channel.expect("SPIMPlayChannel")(channel);
    }
    fn stop_all_channels(&mut self) {
        self.spim().stop_all_channels.expect("SPIMStopAllChannels")();
    }
    fn destroy_channels(&mut self) {
        self.spim().destroy_channels.expect("SPIMDestroyChannels")();
    }
    fn create_channels(&mut self, count: u32) -> i32 {
        self.spim().create_channels.expect("SPIMCreateChannels")(count, 0)
    }
}

impl EeSoundManager {
    /// The decisions under the manager's lock (taken by the caller where the C++ took it).
    fn run<R>(&self, f: impl FnOnce(&mut SoundManager, &mut Objects) -> R) -> R {
        let mut guard = self.state.try_lock().expect("ee_sound: the sound manager was re-entered");
        #[cfg(not(test))]
        let path = self.path.lock().unwrap().clone();
        #[cfg(test)]
        let path = *self.path.lock().unwrap();
        let mut h = Objects { mixer: self.mixer, path };
        f(&mut guard, &mut h)
    }

    fn locked<R>(&self, f: impl FnOnce(&mut SoundManager, &mut Objects) -> R) -> R {
        let _guard = self.lock.lock();
        self.run(f)
    }
}

/// The host for the node-only calls (they touch the node and its sample, not the manager's mixer or path).
fn node_objects() -> Objects {
    Objects { mixer: None, path: SoundPath::default() }
}

/// `SESoundManager::Create(path, mixer, categoryCount, channelCount)`: the pool lock, the path reference, the
/// channel count (from the mixer when 0), the manager's lock, its two events and the scavenger thread.
fn create(path: SoundPath, mixer: Option<MixerId>, category_count: u32, channel_count: u32) -> SoundManagerId {
    sys::verify(mixer.is_some(), b"inMixer != NULL\0", 204);
    sys::verify(category_count > 0, b"inCategoryCount > 0\0", 205);
    objects::create_pool_lock();
    #[cfg(test)]
    if path != 0 {
        sys::ee_soundcpp_path_reference(path);
    }
    let channels =
        if channel_count != 0 { channel_count } else { spim(mixer).get_channel_count.expect("SPIMGetChannelCount")() };
    let state = SoundManager::new(category_count, channels);
    let lock = sys::Section::default();
    let finished = sys::event_new(true);
    let exit = sys::event_new(true);
    let mgr = Arc::new(EeSoundManager {
        state: Mutex::new(state),
        menu_music: Mutex::default(),
        path: Mutex::new(path),
        mixer,
        thread: Mutex::new(None),
        finished,
        exit,
        lock,
        muted: AtomicBool::new(false),
        pace: if ee_base::plat_core::sim::SIM_MODE.get() != 0 {
            Pace::GameClock(Mutex::new(GamePace::default()))
        } else {
            Pace::RealTime
        },
    });

    let mgr_for_thread = Arc::clone(&mgr);
    let thread = sys::thread_spawn(Box::new(move || scavenger(&mgr_for_thread)), 0);
    sys::verify(
        thread.is_some(),
        b"TSScheduler::CreateThread(this->mScavengerThread, SESoundManager::Scavenger, this) == keseOK\0",
        255,
    );
    if let Some(thread) = &thread {
        sys::thread_set_name(thread, "SoundScavngr");
    }
    *mgr.thread.lock().unwrap_or_else(|e| e.into_inner()) = thread;

    let mut tbl = managers();
    let id = SoundManagerId::from_raw(tbl.next).expect("a sound manager handle is never 0");
    tbl.next += 1;
    tbl.live.insert(id, mgr);
    tbl.current = Some(id);
    id
}

/// `SESoundManager::Destroy` (the destructor): the scavenger stopped, the thread, events and lock gone, every paused
/// instance dropped, every sample and category deleted, the mixer's channels stopped and destroyed; the path
/// dereferenced.
fn destroy(m: SoundManagerId) {
    // No new sound may find the manager while its music and samples go.
    managers().current.take_if(|current| *current == m);
    super::menu_music::release(m);
    let Some(me) = managers().live.remove(&m) else {
        return;
    };
    sys::event_set(&me.exit);
    sys::event_wait(&me.finished, sys::WAIT_INFINITE);
    let thread = me.thread.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(thread) = thread {
        sys::thread_free(&thread);
    }
    sys::event_free(&me.finished);
    sys::event_free(&me.exit);
    #[cfg(test)]
    me.lock.record_destroy();
    me.run(|s, h| s.destroy(h));
    #[cfg(test)]
    let path = *me.path.lock().unwrap();
    drop(me);
    #[cfg(test)]
    if path != 0 {
        sys::ee_soundcpp_path_dereference(path);
    }
}

/// `EE_SOUND_STATS` set: the scavenger and the mixer log the channels, the plays and the output levels once a
/// second.
pub fn sound_stats() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("EE_SOUND_STATS").is_some_and(|v| !v.is_empty() && v != "0"))
}

/// Nobody hears the headless simulation's sounds. Only the statistics need them played.
pub fn unheard() -> bool {
    ee_base::plat_core::sim::SIM_MODE.get() != 0 && !sound_stats()
}

/// The scavenger thread: every second retires finished or silent channels, detaches the samples of silent paused
/// instances and restarts the loudest paused instances on free channels; the one-shot sounds are updated every turn.
fn scavenger(m: &Arc<EeSoundManager>) {
    let exit = &m.exit;
    sys::ee_soundcpp_fp_precision53();
    if let Pace::GameClock(_) = m.pace {
        // the passes run on the game's clock (advance_game_clock): the thread only waits for the exit
        sys::event_wait(exit, sys::WAIT_INFINITE);
        sys::event_clear(exit);
        sys::event_set(&m.finished);
        return;
    }
    loop {
        sys::ee_soundcpp_fp_check();
        m.locked(|s, h| s.update_one_shots(h));
        match sys::event_wait_any(&[exit], 1000) {
            sys::WaitAny::Set(_) => {
                sys::event_clear(exit);
                break;
            }
            sys::WaitAny::TimedOut => {
                let muted = m.muted.load(Ordering::SeqCst);
                m.locked(|s, h| {
                    s.scavenge(h, muted);
                    if sound_stats() {
                        let p = s.take_stats();
                        eprintln!(
                            "sound: {}/{} channels busy, {} paused; plays: {} started ({} on a taken channel), {} \
                             queued, {} dropped",
                            s.busy_channels(),
                            s.available_channels,
                            s.paused.len(),
                            p.started,
                            p.took_channel,
                            p.queued,
                            p.dropped
                        );
                    }
                });
                sys::sleep(1);
            }
            sys::WaitAny::Failed => {}
        }
    }
    sys::event_set(&m.finished);
}

/// The game's clock reached `game_ms` (the headless simulation, after each communications tick, on the physics
/// thread): the game-clocked mixer mixes the game time since the last call, then each game-clocked manager runs
/// the scavenger's passes due, one per second of game time (the thread's pass, then its one-shot update). So a
/// sound plays for its length in game time, and whether a channel is free is the same in every run.
pub fn advance_game_clock(game_ms: i64) {
    crate::mixer::device::advance_game_clock(game_ms);
    let live: Vec<Arc<EeSoundManager>> = managers().live.values().cloned().collect();
    for m in live {
        let Pace::GameClock(pace) = &m.pace else { continue };
        let passes = pace.lock().unwrap_or_else(|e| e.into_inner()).advance_to(game_ms);
        for _ in 0..passes {
            let muted = m.muted.load(Ordering::SeqCst);
            m.locked(|s, h| s.scavenge(h, muted));
            m.locked(|s, h| s.update_one_shots(h));
        }
    }
}

/// A node's fields ([`objects::CLEARED`] for a missing one).
fn node_fields(node: Node) -> NodeFields {
    node.fields().unwrap_or(objects::CLEARED)
}

/// An id, `None` for the engine's none.
fn some_id(id: u32) -> Option<u32> {
    (id != NONE).then_some(id)
}

impl SoundManagerId {
    /// `SESoundManager::Create(path, mixer, categoryCount, channelCount)`: a new manager on `mixer` (verified
    /// present) with `category_count` categories and `channel_count` channels (the mixer's count when 0), and its
    /// scavenger thread.
    pub fn create(path: SoundPath, mixer: Option<MixerId>, category_count: u32, channel_count: u32) -> Self {
        create(path, mixer, category_count, channel_count)
    }

    /// `SESoundManager::Destroy`: the manager and its scavenger gone (nothing for a missing manager). The handle
    /// names nothing afterwards.
    pub fn destroy(self) {
        destroy(self)
    }

    /// The decisions under the manager's lock (`None`: no such manager).
    fn locked<R>(self, f: impl FnOnce(&mut SoundManager, &mut Objects) -> R) -> Option<R> {
        self.get().map(|me| me.locked(f))
    }

    /// The manager's lock alone, around a node-only call (`None`: no such manager).
    pub(super) fn node_locked<R>(self, f: impl FnOnce() -> R) -> Option<R> {
        let me = self.get()?;
        let _guard = me.lock.lock();
        Some(f())
    }

    /// The manager's mixer plug-in (`None`: no such manager).
    fn spim(self) -> Option<mixerobj::Spim> {
        self.get().map(|me| spim(me.mixer))
    }

    /// `GetAvailableChannels`.
    pub fn available_channels(self) -> Option<u32> {
        self.locked(|s, _| s.available_channels)
    }

    /// `GetInstanceID(node)`, read under the lock (`None`: no manager, or the node is no instance).
    pub fn node_instance_id(self, node: Node) -> Option<u32> {
        self.node_locked(|| node_fields(node).instance_id).and_then(some_id)
    }

    /// `GetSampleID(node)`, read under the lock (`None`: no manager, or the node has no sample).
    pub fn node_sample_id(self, node: Node) -> Option<u32> {
        self.node_locked(|| node_fields(node).sample_id).and_then(some_id)
    }

    /// `GetIsLooping(node)`.
    pub fn node_is_looping(self, node: Node) -> Option<bool> {
        self.node_locked(|| SoundManager::node_is_looping(&node_objects(), node))
    }

    /// `GetIsPlaying(node)`.
    pub fn node_is_playing(self, node: Node) -> Option<bool> {
        self.node_locked(|| SoundManager::node_is_playing(&node_objects(), node))
    }

    /// `GetPan(node)`.
    pub fn node_pan(self, node: Node) -> Option<f32> {
        self.node_locked(|| SoundManager::node_pan(&node_objects(), node))
    }

    /// `GetPitch(node)`.
    pub fn node_pitch(self, node: Node) -> Option<f32> {
        self.node_locked(|| SoundManager::node_pitch(&node_objects(), node))
    }

    /// `GetIsLooping(id)` (false for the none id, without touching the manager).
    pub fn is_looping(self, id: u32) -> Option<bool> {
        if id == NONE {
            return self.get().map(|_| false);
        }
        self.locked(|s, h| s.is_looping(h, id))
    }

    /// `GetIsPlaying(id)`, and the other reads by instance id, under the lock.
    pub fn is_playing(self, id: u32) -> Option<bool> {
        self.locked(|s, h| s.is_playing(h, id))
    }
    pub fn pan(self, id: u32) -> Option<f32> {
        self.locked(|s, h| s.pan(h, id))
    }
    pub fn pitch(self, id: u32) -> Option<f32> {
        self.locked(|s, h| s.pitch(h, id))
    }
    pub fn volume(self, id: u32) -> Option<f32> {
        self.locked(|s, h| s.volume(h, id))
    }
    /// `GetSampleID(id)` (`None`: no manager, or no such instance).
    pub fn sample_id(self, id: u32) -> Option<u32> {
        self.locked(|s, h| s.sample_id(h, id)).and_then(some_id)
    }
    pub fn sample_rate(self, id: u32) -> Option<u32> {
        self.locked(|s, h| s.sample_rate(h, id))
    }
    /// `GetTimeLeftInMilli(id)`.
    pub fn time_left(self, id: u32) -> Option<i32> {
        self.locked(|s, h| s.time_left_of(h, id))
    }
    /// `GetTotalPlayTimeInMilli(sampleId)`.
    pub fn total_play_time(self, sample_id: u32) -> Option<i32> {
        self.locked(|s, h| s.total_play_time_of(h, sample_id))
    }

    /// `Unload(sampleId)`: [`SoundError::Failed`] for a sample that is not loaded.
    pub fn unload(self, sample_id: u32) -> Result<(), SoundError> {
        self.locked(|s, h| s.unload(h, sample_id)).unwrap_or(Err(SoundError::Invalid))
    }

    /// `GetAndReferenceSoundInstance(id)`: the instance's node with a new reference (`None`: no such instance).
    pub fn get_and_reference(self, id: u32) -> Option<Node> {
        if id == NONE {
            return None;
        }
        self.locked(|s, h| {
            let n = s.find_instance(h, id);
            if let Some(n) = n {
                h.node_reference(n);
            }
            n
        })
        .flatten()
    }

    /// `Load(name, category, maxInstances)`: the sample id (`None`: not loaded).
    pub fn load(self, name: &[u8], category: u32, max_instances: u32) -> Option<u32> {
        self.locked(|s, h| s.load(h, name, category, max_instances)).and_then(some_id)
    }

    /// `PlayAndReturnReferencedNode`: the new instance's node, referenced for the caller (`None`: not played).
    pub fn play_node(self, sample_id: u32, volume: f32, pan: f32, pitch: f32, looping: bool) -> Option<Node> {
        self.locked(|s, h| s.play(h, sample_id, volume, pan, pitch, looping)).flatten()
    }

    /// `Play`: the new instance's id (`None`: not played).
    pub fn play(self, sample_id: u32, volume: f32, pan: f32, pitch: f32, looping: bool) -> Option<u32> {
        let n = self.play_node(sample_id, volume, pan, pitch, looping)?;
        self.node_locked(|| {
            let id = node_fields(n).instance_id;
            n.dereference();
            id
        })
        .and_then(some_id)
    }

    /// `RegisterOneShotSound(sampleId, id)`: the sample is unloaded once the instance stops.
    pub fn register_one_shot(self, sample_id: u32, id: u32) {
        self.locked(|s, h| s.register_one_shot(h, sample_id, id));
    }

    /// `SetCategoryPercentage`: the category's new instance limit.
    pub fn set_category_percentage(self, category: u32, percent: f32) -> Option<u32> {
        let p = percent as f64;
        sys::verify((0.0..=1.0).contains(&p), b"inPercent >= 0.0 && inPercent <= 1.0\0", 2936);
        self.locked(|s, _| s.set_category_percentage(category, percent))
    }

    /// `SetCategoryPriority`: [`SoundError::NoCategory`] for a category that does not exist.
    pub fn set_category_priority(self, category: u32, priority: u32) -> Result<(), SoundError> {
        self.locked(|s, _| s.set_category_priority(category, priority)).unwrap_or(Err(SoundError::Invalid))
    }

    /// `SetMaxChannels`: [`SoundError::Failed`] for 0, [`SoundError::Mixer`] when the mixer could not make them.
    pub fn set_max_channels(self, count: u32) -> Result<(), SoundError> {
        self.locked(|s, h| s.set_max_channels(h, count)).unwrap_or(Err(SoundError::Invalid))
    }

    /// `SetPath`: the old path dropped, the new one kept.
    pub fn set_path(self, path: SoundPath) {
        let Some(me) = self.get() else {
            return;
        };
        let old = std::mem::replace(&mut *me.path.lock().unwrap(), path);
        #[cfg(not(test))]
        drop(old);
        #[cfg(test)]
        if old != 0 {
            sys::ee_soundcpp_path_dereference(old);
        }
        #[cfg(test)]
        if path != 0 {
            sys::ee_soundcpp_path_reference(path);
        }
    }

    /// `GetPath`.
    #[cfg(test)]
    pub fn path(self) -> Option<SoundPath> {
        self.get().map(|me| *me.path.lock().unwrap())
    }

    /// `SetVolume(id)`, `SetPan(id)`, `SetPitch(id)`, `SetSoundParameters(id)`: under the lock; the mixer's
    /// failure as [`SoundError::Mixer`]. An id that names no instance succeeds.
    pub fn set_volume(self, id: u32, v: f32) -> Result<(), SoundError> {
        self.locked(|s, h| s.set_volume(h, id, v)).unwrap_or(Err(SoundError::Invalid))
    }
    pub fn set_pan(self, id: u32, v: f32) -> Result<(), SoundError> {
        self.locked(|s, h| s.set_pan(h, id, v)).unwrap_or(Err(SoundError::Invalid))
    }
    pub fn set_pitch(self, id: u32, v: f32) -> Result<(), SoundError> {
        self.locked(|s, h| s.set_pitch(h, id, v)).unwrap_or(Err(SoundError::Invalid))
    }
    pub fn set_parameters(self, id: u32, volume: f32, pan: f32, pitch: f32) -> Result<(), SoundError> {
        self.locked(|s, h| s.set_parameters(h, id, volume, pan, pitch)).unwrap_or(Err(SoundError::Invalid))
    }

    /// The node forms of `SetVolume`, `SetPan`, `SetPitch`, under the lock.
    pub fn node_set_volume(self, node: Node, v: f32) -> Result<(), SoundError> {
        self.node_locked(|| SoundManager::node_set_volume(&mut node_objects(), node, v))
            .unwrap_or(Err(SoundError::Invalid))
    }
    pub fn node_set_pan(self, node: Node, v: f32) -> Result<(), SoundError> {
        self.node_locked(|| SoundManager::node_set_pan(&mut node_objects(), node, v))
            .unwrap_or(Err(SoundError::Invalid))
    }
    pub fn node_set_pitch(self, node: Node, v: f32) -> Result<(), SoundError> {
        self.node_locked(|| SoundManager::node_set_pitch(&mut node_objects(), node, v))
            .unwrap_or(Err(SoundError::Invalid))
    }

    /// `SetSoundParameters(node)`: the first of the mixer's failures.
    pub fn node_set_parameters(self, node: Node, volume: f32, pan: f32, pitch: f32) -> Result<(), SoundError> {
        self.node_locked(|| SoundManager::node_set_parameters(&mut node_objects(), node, volume, pan, pitch))
            .unwrap_or(Err(SoundError::Invalid))
    }

    /// `Stop(id, letFinish)`: stops the instance, or with `let_finish` lets it play out.
    pub fn stop(self, id: u32, let_finish: bool) {
        if id == NONE {
            return;
        }
        self.locked(|s, h| s.stop(h, id, let_finish));
    }

    /// `Stop(node, letFinish)`: by the node's instance id, read under the lock.
    pub fn stop_node(self, node: Node, let_finish: bool) {
        if let Some(id) = self.node_instance_id(node) {
            self.stop(id, let_finish);
        }
    }

    /// `StopAllOneShotSounds`.
    pub fn stop_all_one_shots(self) {
        self.locked(|s, h| s.stop_all_one_shots(h));
    }

    /// `GetIsMuted` (read by the scavenger's pass).
    pub fn muted(self) -> Option<bool> {
        self.get().map(|me| me.muted.load(Ordering::SeqCst))
    }

    /// `SetIsMuted`.
    pub fn set_muted(self, muted: bool) {
        if let Some(me) = self.get() {
            me.muted.store(muted, Ordering::SeqCst);
        }
    }

    /// `GetHighestTimerDelay` (the mixer's).
    pub fn highest_timer_delay(self) -> Option<u32> {
        self.spim().map(|s| s.get_highest_timer_delay.expect("SPIMGetHighestTimerDelay")())
    }

    /// `GetMaxChannels` (the mixer's).
    pub fn max_channels(self) -> Option<u32> {
        self.spim().map(|s| s.get_maximum_channel_count.expect("SPIMGetMaximumChannelCount")())
    }

    /// `GetMasterVolume`.
    pub fn master_volume(self) -> Option<f32> {
        self.spim().map(|s| s.get_volume.expect("SPIMGetVolume")())
    }

    /// `SetMasterVolume`, `SetLatency(ms)`, `MixAhead`: the mixer's failure as [`SoundError::Mixer`].
    pub fn set_master_volume(self, v: f32) -> Result<(), SoundError> {
        let s = self.spim().ok_or(SoundError::Invalid)?;
        SoundError::from_mixer(s.set_volume.expect("SPIMSetVolume")(v))
    }
    pub fn set_latency(self, milliseconds: u32) -> Result<(), SoundError> {
        let s = self.spim().ok_or(SoundError::Invalid)?;
        SoundError::from_mixer(s.set_latency.expect("SPIMSetLatency")(milliseconds))
    }
    pub fn mix_ahead(self) -> Result<(), SoundError> {
        let s = self.spim().ok_or(SoundError::Invalid)?;
        SoundError::from_mixer(s.mix_ahead.expect("SPIMMixAhead")())
    }
}

#[cfg(test)]
mod tests {
    use super::GamePace;

    #[test]
    fn the_game_clocked_scavenger_passes_once_a_game_second() {
        let mut p = GamePace::default();
        assert_eq!(p.advance_to(7000), 0, "the clock starts at the first advance");
        assert_eq!(p.advance_to(7999), 0);
        assert_eq!(p.advance_to(8000), 1);
        assert_eq!(p.advance_to(10500), 2);
        assert_eq!(p.advance_to(10999), 0);
        assert_eq!(p.advance_to(11000), 1);
        assert_eq!(p.advance_to(200), 0, "another game: the clock starts again there");
        assert_eq!(p.advance_to(1199), 0);
        assert_eq!(p.advance_to(1200), 1);
    }
}
