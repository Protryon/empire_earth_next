//! `SESoundManager`: the manager's objects (the sound path, the mixer, the scavenger thread, its two events and the
//! lock) around its bookkeeping and decisions (`manager.rs`), over the nodes (`objects.rs`) and the mixer's samples. A
//! manager is a [`SoundManagerId`]: never 0 and never reused, so a destroyed manager's handle names nothing. Its calls
//! are `SoundManagerId` methods: reads answer `None` for a missing manager, status calls `Err(SoundError::Invalid)`,
//! and the calls that always succeeded return nothing.
//!
//! The lock order is a manager's menu music, its state, then a leaf (its path, a node, the mixer's channels). A load
//! releases the state lock for decoding, then checks the manager again before installing the sample.

use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use parking_lot::{Condvar, Mutex};

use crate::mixer::{ChannelState, MixerPlugin, MixerRefusal, Sample, SampleState};
use crate::sound::engine::engine;
pub use crate::sound::manager::{CategoryId, InstanceId, Node, PlayTime, SampleId, SoundError};
use crate::sound::manager::{FileSpec, Host, NodeFields, PlayCounts, SoundManager};
use crate::sound::mixerobj::{self, MixerId};
use crate::sound::objects;
use crate::sound::sys;

/// What became of the plays of each sample that was asked for.
pub type SamplesPlayed = Vec<(SampleId, PlayCounts)>;

/// Where a sound's file is looked up by name (None: nowhere). A lookup can finish on the old path during
/// [`SoundManagerId::set_path`].
pub type SoundPath = Option<Arc<dyn Fn(&str) -> Option<FileSpec> + Send + Sync>>;

/// A sound manager (`SESoundManager*`): a handle that is never 0, so `Option<SoundManagerId>` stands for a nullable
/// manager pointer (the game's `gSoundManager`). Handles are not reused after a manager is destroyed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SoundManagerId(NonZeroUsize);

impl SoundManagerId {
    /// The handle with this number (0: none), for a replay's answers.
    pub const fn from_raw(raw: usize) -> Option<Self> {
        match NonZeroUsize::new(raw) {
            Some(n) => Some(SoundManagerId(n)),
            None => None,
        }
    }
}

/// The manager.
pub(crate) struct Manager {
    state: sys::Lock<SoundManager>,
    menu_music: Mutex<super::menu_music::State>,
    /// A track is wanted, or the manager goes ([`SoundManagerId::serve_music`]).
    music_wanted: Condvar,
    path: Mutex<SoundPath>,
    mixer: Arc<dyn MixerPlugin>,
    finished: sys::Event,
    exit: sys::Event,
    muted: AtomicBool,
    pace: Pace,
    /// Whether it logs its statistics ([`sound_stats`]).
    stats: bool,
}

/// What paces the scavenger's passes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pace {
    /// Its thread: a pass every second of real time (the game).
    RealTime,
    /// The game's clock: a pass every second of game time, run by [`advance_game_clock`] (the headless simulation,
    /// whose mixer is on the game's clock too).
    GameClock,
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

/// A live manager, and what only its start, its end and the game's clock touch.
struct Live {
    manager: Arc<Manager>,
    /// The scavenger thread, if it started.
    thread: Option<sys::Thread>,
    game_pace: GamePace,
}

/// The live managers by handle.
#[derive(Default)]
pub(crate) struct Managers {
    /// how many were made: a handle is never used again
    made: usize,
    live: BTreeMap<SoundManagerId, Live>,
    current: Option<SoundManagerId>,
}

impl Managers {
    /// A new handle for the manager, which becomes the current one.
    fn insert(&mut self, manager: Arc<Manager>, thread: Option<sys::Thread>) -> SoundManagerId {
        let id = SoundManagerId(NonZeroUsize::MIN.checked_add(self.made).expect("sound manager handles exhausted"));
        self.made += 1;
        self.live.insert(id, Live { manager, thread, game_pace: GamePace::default() });
        self.current = Some(id);
        id
    }
}

/// The manager the game plays through: the last one made, until its destruction starts.
pub fn current() -> Option<SoundManagerId> {
    engine().managers.lock().current
}

impl SoundManagerId {
    fn get(self) -> Option<Arc<Manager>> {
        engine().managers.lock().live.get(&self).map(|live| Arc::clone(&live.manager))
    }

    /// The manager's screen music, under its own mutex (nothing for a missing manager).
    pub(super) fn with_menu_music(self, f: impl FnOnce(&mut super::menu_music::State)) {
        if let Some(manager) = self.get() {
            let mut state = manager.menu_music.lock();
            f(&mut state);
            if state.wanted().is_some() {
                manager.music_wanted.notify_one();
            }
        }
    }
}

/// The objects as the decisions see them: the nodes, the manager's mixer with its samples, and its sound path.
struct Objects<'a> {
    mixer: &'a dyn MixerPlugin,
    path: &'a Mutex<SoundPath>,
    /// The file that is being loaded and its sample, when they were read before ([`Manager::decode`]).
    file: Option<FileSpec>,
    decoded: Option<Sample>,
}

impl Drop for Objects<'_> {
    fn drop(&mut self) {
        // A concurrent load may have won, the manager closed, or the screen switched tracks.
        if let Some(sample) = self.decoded.take() {
            self.mixer.delete_sample(sample);
        }
    }
}

impl<'a> Objects<'a> {
    fn of(manager: &'a Manager) -> Self {
        Self { mixer: &*manager.mixer, path: &manager.path, file: None, decoded: None }
    }

    /// Reads the sample (`missing` for a deleted one).
    fn sample<R>(&self, s: Sample, missing: R, read: impl FnOnce(SampleState) -> R) -> R {
        self.mixer.sample(s).map_or(missing, read)
    }
}

impl Host for Objects<'_> {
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
    fn sample_is_looping(&self, s: Sample) -> bool {
        self.sample(s, false, |s| s.looping)
    }
    fn sample_set_looping(&mut self, s: Sample, looping: bool) {
        self.mixer.set_sample_looping(s, looping)
    }
    fn sample_volume(&self, s: Sample) -> f32 {
        self.sample(s, 0.0, |s| s.volume)
    }
    fn sample_pan(&self, s: Sample) -> f32 {
        self.sample(s, 0.0, |s| s.pan)
    }
    fn sample_pitch(&self, s: Sample) -> f32 {
        self.sample(s, 0.0, |s| s.pitch)
    }
    fn sample_set_volume(&mut self, s: Sample, v: f32) -> Result<(), MixerRefusal> {
        self.mixer.set_sample_volume(s, v)
    }
    fn sample_set_pan(&mut self, s: Sample, v: f32) -> Result<(), MixerRefusal> {
        self.mixer.set_sample_pan(s, v)
    }
    fn sample_set_pitch(&mut self, s: Sample, v: f32) -> Result<(), MixerRefusal> {
        self.mixer.set_sample_pitch(s, v)
    }
    fn sample_channel(&self, s: Sample) -> Option<u32> {
        self.sample(s, None, |s| s.channel)
    }
    fn sample_forget_channel(&mut self, s: Sample) {
        self.mixer.forget_sample_channel(s)
    }
    fn sample_length(&self, s: Sample) -> u32 {
        self.sample(s, 0, |s| s.frames)
    }
    fn sample_rate(&self, s: Sample) -> u32 {
        self.sample(s, 0, |s| s.rate)
    }
    fn sample_load(&mut self, file: &FileSpec) -> Sample {
        self.decoded.take().unwrap_or_else(|| self.mixer.load_sample(file))
    }
    fn sample_duplicate(&mut self, s: Sample) -> Option<Sample> {
        self.mixer.duplicate_sample(s)
    }
    fn sample_delete(&mut self, s: Sample) {
        self.mixer.delete_sample(s)
    }
    fn find_file(&mut self, name: &[u8]) -> Option<FileSpec> {
        if let Some(file) = self.file.take() {
            return Some(file);
        }
        let name = std::str::from_utf8(name).ok()?;
        let find = self.path.lock().clone()?;
        find(name)
    }
    /// The file is done with (a member of an archive goes from memory).
    fn file_delete(&mut self, _file: FileSpec) {}
    fn stop_channel(&mut self, channel: u32) {
        self.mixer.stop_channel(channel)
    }
    fn stop_sample(&mut self, s: Sample) {
        self.mixer.stop_sample(s)
    }
    fn set_sample_offset(&mut self, s: Sample, offset: u32) {
        self.mixer.set_sample_offset(s, offset)
    }
    fn playback_state(&mut self, s: Sample) -> ChannelState {
        self.mixer.playback_state(s)
    }
    fn playback_time(&mut self, s: Sample) -> (i32, i32) {
        self.mixer.sample_play_time(s)
    }
    fn set_channel_sample(&mut self, channel: u32, s: Sample) -> Result<(), MixerRefusal> {
        self.mixer.set_channel_sample(channel, s)
    }
    fn play_channel(&mut self, channel: u32) {
        // (it was just given a sample; if that failed the sound stays silent)
        let _ = self.mixer.play_channel(channel);
    }
    fn stop_all_channels(&mut self) {
        self.mixer.stop_all_channels()
    }
    fn destroy_channels(&mut self) {
        self.mixer.destroy_channels()
    }
    fn create_channels(&mut self, count: u32) -> Result<(), MixerRefusal> {
        self.mixer.create_channels(count)
    }
}

impl Manager {
    /// The decisions under the manager's lock.
    fn locked<R>(&self, f: impl FnOnce(&mut SoundManager, &mut Objects) -> R) -> R {
        let mut state = self.state.lock();
        f(&mut state, &mut Objects::of(self))
    }

    /// Finds the file `name` and decodes it, without the manager's lock: whoever plays a sound meanwhile (the
    /// simulation, with the World in hand) does not wait for the disk.
    fn decode(&self, name: &[u8]) -> Objects<'_> {
        let mut objects = Objects::of(self);
        objects.file = objects.find_file(name);
        objects.decoded = objects.file.as_ref().map(|file| self.mixer.load_sample(file));
        objects
    }

    fn load(&self, name: &[u8], category: CategoryId, max_instances: u32) -> Option<SampleId> {
        let known = self.locked(|s, h| {
            (!s.needs_file(name, category, max_instances)).then(|| s.load(h, name, category, max_instances))
        });
        if let Some(loaded) = known {
            return loaded;
        }
        let mut objects = self.decode(name);
        objects.file.as_ref()?;
        self.locked(|s, _| s.load(&mut objects, name, category, max_instances))
    }

    /// The scavenger's pass, once a second: it retires finished or silent channels, detaches the samples of silent
    /// paused instances and restarts the loudest paused instances on free channels.
    fn scavenge(&self) {
        let muted = self.muted.load(Ordering::SeqCst);
        self.locked(|s, h| s.scavenge(h, muted));
        if self.stats {
            self.log_stats();
        }
    }

    /// Decodes and loads the track that a screen wants, if any. Nobody waits for the decoding: neither the music's
    /// mutex nor the manager's lock is held meanwhile.
    fn load_music(&self, me: SoundManagerId) {
        let Some(name) = self.menu_music.lock().wanted().map(<[u8]>::to_vec) else { return };
        let mut objects = self.decode(&name);
        super::menu_music::loaded(&mut self.menu_music.lock(), me, &name, || {
            objects.file.as_ref()?;
            self.locked(|s, _| s.load(&mut objects, &name, CategoryId(0), 1))
        });
    }

    fn update_one_shots(&self) {
        self.locked(|s, h| s.update_one_shots(h));
    }

    /// The channels, the plays and the output's levels since the last pass.
    fn log_stats(&self) {
        let (plays, busy, available, paused) =
            self.locked(|s, _| (s.take_stats(), s.busy_channels(), s.available_channels, s.paused.len()));
        eprintln!(
            "sound: {busy}/{available} channels busy, {paused} paused; plays: {} started ({} on a taken channel), {} \
             queued, {} dropped",
            plays.started, plays.took_channel, plays.queued, plays.dropped
        );
        if let Some(levels) = self.mixer.take_levels() {
            eprintln!(
                "mixer: {} playing at most, peak {:.2} -> {:.2}, {:.0}% of frames limited",
                levels.most_playing,
                levels.peak_in,
                levels.peak_out,
                100.0 * levels.limited_frames as f64 / levels.frames.max(1) as f64
            );
        }
    }
}

/// `SESoundManager::Create(path, mixer, categoryCount, channelCount)`: the channel count (None: the mixer's), the
/// manager's lock, its two events and the scavenger thread.
fn create(path: SoundPath, mixer: MixerId, category_count: u32, channel_count: Option<u32>) -> Option<SoundManagerId> {
    sys::verify(category_count > 0, "inCategoryCount > 0", 205);
    let mixer = mixer.plugin()?;
    let channels = channel_count.unwrap_or_else(|| mixer.channel_count());
    let state = sys::Lock::new(SoundManager::new(category_count, channels));
    let finished = sys::event_new(true);
    let exit = sys::event_new(true);
    let manager = Arc::new(Manager {
        state,
        menu_music: Mutex::default(),
        music_wanted: Condvar::new(),
        path: Mutex::new(path),
        mixer,
        finished,
        exit,
        muted: AtomicBool::new(false),
        pace: if ee_base::plat_core::sim::SIM_MODE.get() { Pace::GameClock } else { Pace::RealTime },
        stats: sound_stats(),
    });

    let scavenged = Arc::clone(&manager);
    let thread = sys::thread_spawn("SoundScavngr", Box::new(move || scavenger(&scavenged)), 0);
    sys::verify(
        thread.is_some(),
        "TSScheduler::CreateThread(this->mScavengerThread, SESoundManager::Scavenger, this) == keseOK",
        255,
    );
    Some(engine().managers.lock().insert(manager, thread))
}

/// `SESoundManager::Destroy` (the destructor): the scavenger stopped, the thread and events gone, every paused
/// instance dropped, every sample and category deleted, the mixer's channels stopped and destroyed.
fn destroy(m: SoundManagerId) {
    if let Some(me) = m.get() {
        me.menu_music.lock().close();
        me.music_wanted.notify_all();
    }
    // No new sound may find the manager while its music and samples go.
    engine().managers.lock().current.take_if(|current| *current == m);
    super::menu_music::release(m);
    let removed = engine().managers.lock().live.remove(&m);
    let Some(Live { manager: me, thread, .. }) = removed else {
        return;
    };
    sys::event_set(&me.exit);
    sys::event_wait(&me.finished, sys::WAIT_INFINITE);
    if let Some(thread) = thread {
        sys::thread_free(&thread);
    }
    sys::event_free(&me.finished);
    sys::event_free(&me.exit);
    #[cfg(test)]
    me.state.record_destroy();
    me.locked(|s, h| s.destroy(h));
}

/// `EE_SOUND_STATS` set: the scavenger logs the channels, the plays and the output levels once a second.
fn sound_stats() -> bool {
    std::env::var_os("EE_SOUND_STATS").is_some_and(|v| !v.is_empty() && v != "0")
}

/// Nobody hears the headless simulation's sounds. Only the statistics need them played.
pub fn unheard() -> bool {
    ee_base::plat_core::sim::SIM_MODE.get() && !sound_stats()
}

/// The scavenger thread: the one-shot sounds are updated every turn, and every second is a pass
/// ([`Manager::scavenge`]).
fn scavenger(m: &Manager) {
    let exit = &m.exit;
    if m.pace == Pace::GameClock {
        // the passes run on the game's clock (advance_game_clock): the thread only waits for the exit
        sys::event_wait(exit, sys::WAIT_INFINITE);
        sys::event_clear(exit);
        sys::event_set(&m.finished);
        return;
    }
    loop {
        sys::round_to_nearest();
        m.update_one_shots();
        match sys::event_wait_any(&[exit], 1000) {
            sys::WaitAny::Set(_) => {
                sys::event_clear(exit);
                break;
            }
            sys::WaitAny::TimedOut => {
                m.scavenge();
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
    mixerobj::advance_game_clock(game_ms);
    let due: Vec<(Arc<Manager>, i64)> = engine()
        .managers
        .lock()
        .live
        .values_mut()
        .filter(|live| live.manager.pace == Pace::GameClock)
        .map(|live| (Arc::clone(&live.manager), live.game_pace.advance_to(game_ms)))
        .collect();
    for (m, passes) in due {
        for _ in 0..passes {
            m.scavenge();
            m.update_one_shots();
        }
    }
}

impl SoundManagerId {
    /// `SESoundManager::Create(path, mixer, categoryCount, channelCount)`: a new manager on `mixer` with
    /// `category_count` categories and `channel_count` channels (None: the mixer's), and its scavenger thread.
    /// None: no such mixer.
    pub fn create(path: SoundPath, mixer: MixerId, category_count: u32, channel_count: Option<u32>) -> Option<Self> {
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

    /// Loads the screens' tracks on this thread until the manager goes. One thread does it: another one returns.
    pub fn serve_music(self) {
        let Some(me) = self.get() else { return };
        if !me.menu_music.lock().take_loader() {
            return;
        }
        loop {
            me.load_music(self);
            let mut state = me.menu_music.lock();
            while !state.closed() && state.wanted().is_none() {
                me.music_wanted.wait(&mut state);
            }
            if state.closed() {
                return;
            }
        }
    }

    /// Loads the track a screen wants now, if any.
    pub fn load_music(self) {
        if let Some(me) = self.get() {
            me.load_music(self);
        }
    }

    /// The instance's node, for a replay's own look: without a trace of the lock.
    #[cfg(test)]
    pub(super) fn find_untraced(self, id: InstanceId) -> Option<Node> {
        let me = self.get()?;
        let state = me.state.untraced();
        let objects = Objects::of(&me);
        state.find_instance(&objects, id)
    }

    /// The manager's mixer (`None`: no such manager).
    fn mixer(self) -> Option<Arc<dyn MixerPlugin>> {
        self.get().map(|me| Arc::clone(&me.mixer))
    }

    /// `GetAvailableChannels`.
    pub fn available_channels(self) -> Option<u32> {
        self.locked(|s, _| s.available_channels)
    }

    /// The channels, how many of them hold a sound, and what became of each sample's plays (`None`: no such manager).
    pub fn play_counts(self) -> Option<(u32, u32, SamplesPlayed)> {
        self.locked(|s, _| (s.available_channels, s.busy_channels(), s.play_counts().collect()))
    }

    /// `GetInstanceID(node)`, read under the lock (`None`: no manager, or the node is no instance).
    pub fn node_instance_id(self, node: Node) -> Option<InstanceId> {
        self.locked(|_, h| h.node(node).instance_id).flatten()
    }

    /// `GetSampleID(node)`, read under the lock (`None`: no manager, or the node has no sample).
    pub fn node_sample_id(self, node: Node) -> Option<SampleId> {
        self.locked(|_, h| h.node(node).sample_id).flatten()
    }

    /// `GetIsLooping(node)`.
    pub fn node_is_looping(self, node: Node) -> Option<bool> {
        self.locked(|_, h| SoundManager::node_is_looping(h, node))
    }

    /// `GetIsPlaying(node)`.
    pub fn node_is_playing(self, node: Node) -> Option<bool> {
        self.locked(|_, h| SoundManager::node_is_playing(h, node))
    }

    /// `GetPan(node)`.
    pub fn node_pan(self, node: Node) -> Option<f32> {
        self.locked(|_, h| SoundManager::node_pan(h, node))
    }

    /// `GetPitch(node)`.
    pub fn node_pitch(self, node: Node) -> Option<f32> {
        self.locked(|_, h| SoundManager::node_pitch(h, node))
    }

    /// `GetIsLooping(id)`, and the other reads by instance id, under the lock.
    pub fn is_looping(self, id: InstanceId) -> Option<bool> {
        self.locked(|s, h| s.is_looping(h, id))
    }

    pub fn is_playing(self, id: InstanceId) -> Option<bool> {
        self.locked(|s, h| s.is_playing(h, id))
    }
    pub fn pan(self, id: InstanceId) -> Option<f32> {
        self.locked(|s, h| s.pan(h, id))
    }
    pub fn pitch(self, id: InstanceId) -> Option<f32> {
        self.locked(|s, h| s.pitch(h, id))
    }
    pub fn volume(self, id: InstanceId) -> Option<f32> {
        self.locked(|s, h| s.volume(h, id))
    }
    /// `GetSampleID(id)` (`None`: no manager, or no such instance).
    pub fn sample_id(self, id: InstanceId) -> Option<SampleId> {
        self.locked(|s, h| s.sample_id(h, id)).flatten()
    }
    pub fn sample_rate(self, id: InstanceId) -> Option<u32> {
        self.locked(|s, h| s.sample_rate(h, id))
    }
    /// `GetTimeLeftInMilli(id)`.
    pub fn time_left(self, id: InstanceId) -> Option<PlayTime> {
        self.locked(|s, h| s.time_left_of(h, id))
    }
    /// `GetTotalPlayTimeInMilli(sampleId)`.
    pub fn total_play_time(self, sample_id: SampleId) -> Option<PlayTime> {
        self.locked(|s, h| s.total_play_time_of(h, sample_id))
    }

    /// `Unload(sampleId)`: [`SoundError::Failed`] for a sample that is not loaded.
    pub fn unload(self, sample_id: SampleId) -> Result<(), SoundError> {
        self.locked(|s, h| s.unload(h, sample_id)).unwrap_or(Err(SoundError::Invalid))
    }

    /// `GetAndReferenceSoundInstance(id)`: the instance's node with a new reference (`None`: no such instance).
    pub fn get_and_reference(self, id: InstanceId) -> Option<Node> {
        self.locked(|s, h| {
            let n = s.find_instance(h, id);
            if let Some(n) = n {
                h.node_reference(n);
            }
            n
        })
        .flatten()
    }

    /// Decode a sound at its natural rate without starting playback or allocating
    /// a channel. The manager's playback timer is zero until a voice is playing.
    pub fn file_duration_ms(self, name: &[u8]) -> Option<u32> {
        let manager = self.get()?;
        let decoded = manager.decode(name);
        let sample = manager.mixer.sample(decoded.decoded?)?;
        if sample.frames == 0 || sample.rate == 0 {
            return None;
        }
        // Round down, as the mixer's playback clock does.
        u32::try_from(u64::from(sample.frames) * 1000 / u64::from(sample.rate)).ok()
    }

    /// `Load(name, category, maxInstances)`: the sample id (`None`: not loaded).
    pub fn load(self, name: &[u8], category: CategoryId, max_instances: u32) -> Option<SampleId> {
        self.get()?.load(name, category, max_instances)
    }

    /// `PlayAndReturnReferencedNode`: the new instance's node, referenced for the caller (`None`: not played).
    pub fn play_node(self, sample_id: SampleId, volume: f32, pan: f32, pitch: f32, looping: bool) -> Option<Node> {
        self.locked(|s, h| s.play(h, sample_id, volume, pan, pitch, looping)).flatten()
    }

    /// `Play`: the new instance's id (`None`: not played).
    pub fn play(self, sample_id: SampleId, volume: f32, pan: f32, pitch: f32, looping: bool) -> Option<InstanceId> {
        let n = self.play_node(sample_id, volume, pan, pitch, looping)?;
        self.locked(|_, h| {
            let id = h.node(n).instance_id;
            h.node_dereference(n);
            id
        })
        .flatten()
    }

    /// `RegisterOneShotSound(sampleId, id)`: the sample is unloaded once the instance stops.
    pub fn register_one_shot(self, sample_id: SampleId, id: InstanceId) {
        self.locked(|s, h| s.register_one_shot(h, sample_id, id));
    }

    /// `SetCategoryPercentage`: the category's new instance limit.
    pub fn set_category_percentage(self, category: CategoryId, percent: f32) -> Option<u32> {
        let p = percent as f64;
        sys::verify((0.0..=1.0).contains(&p), "inPercent >= 0.0 && inPercent <= 1.0", 2936);
        self.locked(|s, _| s.set_category_percentage(category, percent))
    }

    /// `SetCategoryPriority`: [`SoundError::NoCategory`] for a category that does not exist.
    pub fn set_category_priority(self, category: CategoryId, priority: u32) -> Result<(), SoundError> {
        self.locked(|s, _| s.set_category_priority(category, priority)).unwrap_or(Err(SoundError::Invalid))
    }

    /// `SetMaxChannels`: [`SoundError::Failed`] for 0, [`SoundError::Mixer`] when the mixer could not make them.
    pub fn set_max_channels(self, count: u32) -> Result<(), SoundError> {
        self.locked(|s, h| s.set_max_channels(h, count)).unwrap_or(Err(SoundError::Invalid))
    }

    /// `SetPath`: the old path dropped, the new one kept.
    pub fn set_path(self, path: SoundPath) {
        if let Some(me) = self.get() {
            let old = std::mem::replace(&mut *me.path.lock(), path);
            drop(old);
        }
    }

    /// `GetPath`.
    #[cfg(test)]
    pub fn path(self) -> Option<SoundPath> {
        self.get().map(|me| me.path.lock().clone())
    }

    /// `SetVolume(id)`, `SetPan(id)`, `SetPitch(id)`, `SetSoundParameters(id)`: under the lock; the mixer's
    /// failure as [`SoundError::Mixer`]. An id that names no instance succeeds.
    pub fn set_volume(self, id: InstanceId, v: f32) -> Result<(), SoundError> {
        self.locked(|s, h| s.set_volume(h, id, v)).unwrap_or(Err(SoundError::Invalid))
    }
    pub fn set_pan(self, id: InstanceId, v: f32) -> Result<(), SoundError> {
        self.locked(|s, h| s.set_pan(h, id, v)).unwrap_or(Err(SoundError::Invalid))
    }
    pub fn set_pitch(self, id: InstanceId, v: f32) -> Result<(), SoundError> {
        self.locked(|s, h| s.set_pitch(h, id, v)).unwrap_or(Err(SoundError::Invalid))
    }
    pub fn set_parameters(self, id: InstanceId, volume: f32, pan: f32, pitch: f32) -> Result<(), SoundError> {
        self.locked(|s, h| s.set_parameters(h, id, volume, pan, pitch)).unwrap_or(Err(SoundError::Invalid))
    }

    /// The node forms of `SetVolume`, `SetPan`, `SetPitch`, under the lock.
    pub fn node_set_volume(self, node: Node, v: f32) -> Result<(), SoundError> {
        self.locked(|_, h| SoundManager::node_set_volume(h, node, v)).unwrap_or(Err(SoundError::Invalid))
    }
    pub fn node_set_pan(self, node: Node, v: f32) -> Result<(), SoundError> {
        self.locked(|_, h| SoundManager::node_set_pan(h, node, v)).unwrap_or(Err(SoundError::Invalid))
    }
    pub fn node_set_pitch(self, node: Node, v: f32) -> Result<(), SoundError> {
        self.locked(|_, h| SoundManager::node_set_pitch(h, node, v)).unwrap_or(Err(SoundError::Invalid))
    }

    /// `SetSoundParameters(node)`: the first of the mixer's failures.
    pub fn node_set_parameters(self, node: Node, volume: f32, pan: f32, pitch: f32) -> Result<(), SoundError> {
        self.locked(|_, h| SoundManager::node_set_parameters(h, node, volume, pan, pitch))
            .unwrap_or(Err(SoundError::Invalid))
    }

    /// `Stop(id, letFinish)`: stops the instance, or with `let_finish` lets it play out.
    pub fn stop(self, id: InstanceId, let_finish: bool) {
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

    /// `GetMaxChannels` (the mixer's).
    pub fn max_channels(self) -> Option<u32> {
        self.mixer().map(|m| m.maximum_channel_count())
    }

    /// `GetMasterVolume`.
    pub fn master_volume(self) -> Option<f32> {
        self.mixer().map(|m| m.volume())
    }

    /// `SetMasterVolume`, `SetLatency(ms)`: the mixer's failure as [`SoundError::Mixer`].
    pub fn set_master_volume(self, v: f32) -> Result<(), SoundError> {
        Ok(self.mixer().ok_or(SoundError::Invalid)?.set_volume(v)?)
    }
    pub fn set_latency(self, milliseconds: u32) -> Result<(), SoundError> {
        Ok(self.mixer().ok_or(SoundError::Invalid)?.set_latency(milliseconds)?)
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
