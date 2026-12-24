//! The music worker owns its playback state. Other threads only signal its
//! events, send it changes in intensity and read the last applied level
//! ([`MusicRequests`], a part of the `WorldCell`).

use crate::preload_media::{EeGameMusicObject, Playlist};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, OnceLock};

use ee_audio::sound::conductorobj::{ConductorError, ConductorId, Embellishment, ScoreId};
use ee_audio::sound::mixerobj::active_conductor;
use ee_audio::sound::music::{self, Host, Song, State, Wake};
use ee_audio::sound::objects::Score;
use ee_base::random::LcgRandom;
use ee_base::ts::{Event, MessageThread, SCHEDULER};

fn verify(ok: bool, line: u32, expression: &'static [u8]) {
    if !ok {
        let s = std::str::from_utf8(expression).unwrap_or("");
        ee_base::error::verify("C:\\EEX\\Empire Earth\\Empire Earth\\EEMusicManager.cpp", line, s);
    }
}

struct Signals {
    created: Event,
    done: Event,
    exit: Event,
    pause: Event,
    intensity: Event,
    start: Event,
    stop: Event,
    current: AtomicU32,
    requests: Sender<u32>,
}

impl Signals {
    fn new() -> (Arc<Self>, Receiver<u32>) {
        let (requests, received) = channel();
        let [created, done, exit, pause, intensity, start, stop] = std::array::from_fn(|_| Event::new(false));
        let signals = Self { created, done, exit, pause, intensity, start, stop, current: AtomicU32::new(0), requests };
        (Arc::new(signals), received)
    }

    /// Waits up to `ms` for one of the wake-ups; None when it timed out.
    fn wait(&self, ms: u32) -> Option<Wake> {
        let events = Wake::ALL.map(|wake| match wake {
            Wake::Exit => &self.exit,
            Wake::Pause => &self.pause,
            Wake::Intensity => &self.intensity,
            Wake::Start => &self.start,
            Wake::Stop => &self.stop,
        });
        Event::wait_any(&events, ms).map(|i| Wake::ALL[i])
    }

    fn request_intensity(&self, level: u32) {
        let _ = self.requests.send(level); // after the worker's end nobody asks
        self.intensity.set();
    }
}

struct MusicHost {
    owner: &'static crate::sim_world::WorldCell,
    signals: Arc<Signals>,
    requests: Receiver<u32>,
    conductor: Option<ConductorId>,
    random: LcgRandom,
    songs: Playlist,
    selected: Option<Song>,
    /// The selected song's score (None before the first, or when it did not load).
    score_id: Option<ScoreId>,
    state: State,
    intensity_delay: u32,
    requested_intensity: u32,
    time_to_next_song: u32,
    // A transition draws the next song before unloading the old one.
    tracks: Vec<Arc<EeGameMusicObject>>,
}

impl MusicHost {
    fn new(
        owner: &'static crate::sim_world::WorldCell,
        (signals, requests): (Arc<Signals>, Receiver<u32>),
        conductor: Option<ConductorId>,
        seed: u32,
    ) -> Self {
        Self {
            owner,
            signals,
            requests,
            conductor,
            random: LcgRandom { seed, multiplier: 0x343fd, modulus: 0x8000_0000, increment: 0x269ec3 },
            songs: Playlist::default(),
            selected: None,
            score_id: None,
            state: State::Stopped,
            intensity_delay: 0,
            requested_intensity: 0,
            time_to_next_song: 600_000,
            tracks: Vec::new(),
        }
    }

    fn track(&self, song: Song) -> &EeGameMusicObject {
        self.tracks.iter().find(|t| t.handle() == song.0).expect("song selected by this music thread")
    }

    fn step(&mut self, wake: Option<Wake>, elapsed: u32) -> bool {
        // Auto-reset events can coalesce. Apply every pending change in order
        // before the wake-up decrements the intensity delay.
        while let Ok(level) = self.requests.try_recv() {
            music::request_intensity(self, level);
        }
        let done = music::step(self, wake, elapsed);
        let selected = self.music();
        self.tracks.retain(|t| Some(Song(t.handle())) == selected);
        done
    }
}

impl Host for MusicHost {
    type Score = Score;

    fn music(&self) -> Option<Song> {
        self.selected
    }
    fn set_music(&mut self, s: Option<Song>) {
        self.selected = s;
    }
    fn score_id(&self) -> Option<ScoreId> {
        self.score_id
    }
    fn set_score_id(&mut self, id: Option<ScoreId>) {
        self.score_id = id;
    }
    fn state(&self) -> State {
        self.state
    }
    fn set_state(&mut self, s: State) {
        self.state = s;
    }
    fn intensity_delay(&self) -> u32 {
        self.intensity_delay
    }
    fn set_intensity_delay(&mut self, d: u32) {
        self.intensity_delay = d;
    }
    fn intensity(&self) -> u32 {
        self.signals.current.load(Ordering::Acquire)
    }
    fn set_intensity(&mut self, i: u32) {
        self.signals.current.store(i, Ordering::Release);
    }
    fn time_to_next_song(&self) -> u32 {
        self.time_to_next_song
    }
    fn set_time_to_next_song(&mut self, t: u32) {
        self.time_to_next_song = t;
    }
    fn requested_intensity(&self) -> u32 {
        self.requested_intensity
    }
    fn set_requested_intensity(&mut self, i: u32) {
        self.requested_intensity = i;
    }
    fn random(&mut self) -> f32 {
        self.random.generate()
    }
    fn request_stop(&mut self) {
        self.signals.stop.set();
    }
    fn current_epoch(&mut self) -> Option<i32> {
        if !crate::sim_world::try_read_lock() {
            return None;
        }
        struct Unlock;
        impl Drop for Unlock {
            fn drop(&mut self) {
                crate::sim_world::read_unlock();
            }
        }
        let _unlock = Unlock;
        self.owner.inspect(std::panic::Location::caller(), |sim_world| {
            let player = crate::gamecpp::map::local(sim_world);
            let tree = crate::tech_tree::objects::player_tree(player, sim_world);
            if tree == 0 {
                return None;
            }
            Some(crate::tech_tree::objects::current_epoch(tree, sim_world) as i32)
        })
    }
    fn music_volume(&self) -> f32 {
        super::records::with_settings(|s| s.mMusicVolume)
    }
    fn sleep(&mut self, ms: u32) {
        ee_base::plat_core::time::sleep(ms);
    }
    fn random_song(&mut self, epoch: i32) -> Option<Song> {
        let track = self.songs.next_song(epoch)?;
        let song = Song(track.handle());
        if !self.tracks.iter().any(|t| t.handle() == song.0) {
            self.tracks.push(track);
        }
        Some(song)
    }
    fn song_load(&mut self, s: Song) {
        // (`LoadScore`'s result is not looked at)
        let _ = self.track(s).load();
    }
    fn song_score_id(&self, s: Song) -> Option<ScoreId> {
        self.track(s).score_id()
    }
    fn song_unload(&mut self, s: Song) -> Result<(), ConductorError> {
        self.track(s).unload()
    }
    fn song_reverb(&self, s: Song) -> [f32; 4] {
        let f = &self.track(s).fields;
        [f.mReverbGain, f.mReverbHighFreqRTRatio, f.mReverbMix, f.mReverbTime]
    }
    fn volume(&self) -> f32 {
        self.conductor.and_then(ConductorId::fields).unwrap_or_default().volume
    }
    fn set_volume(&mut self, v: f32) {
        self.with_conductor(|c| c.set_volume(v));
    }
    fn stop(&mut self) {
        self.with_conductor(ConductorId::stop);
    }
    fn score(&mut self, id: Option<ScoreId>) -> Option<Score> {
        self.conductor?.score(id?)
    }
    fn set_repeat_count(&mut self, s: Score, count: u32) {
        s.set_repeat_count(count);
    }
    fn conductor_set_intensity(&mut self, intensity: u32, immediate: bool) {
        self.with_conductor(|c| c.set_intensity(intensity, immediate));
    }
    fn set_reverb_style(&mut self, reverb: [f32; 4]) {
        self.with_conductor(|c| c.set_reverb_style(reverb[0], reverb[1], reverb[2], reverb[3]));
    }
    fn play(&mut self, id: Option<ScoreId>) {
        if let Some(id) = id {
            self.with_conductor(|c| c.play(id));
        }
    }
    fn transition_to(&mut self, id: Option<ScoreId>, pattern: Embellishment) {
        self.with_conductor(|c| c.transition_to(id, pattern));
    }
    fn global_set_intensity(&mut self, intensity: u32, immediate: bool) {
        if let Some(c) = active_conductor() {
            // (the music manager does not look at the result)
            let _ = c.set_intensity(intensity, immediate);
        }
    }
}

impl MusicHost {
    /// A conductor call whose result the music manager does not look at (none without a conductor).
    fn with_conductor(&self, f: impl FnOnce(ConductorId) -> Result<(), ConductorError>) {
        if let Some(c) = self.conductor {
            let _ = f(c);
        }
    }
}

/// The music's thread, ended and waited for when this goes.
pub(crate) struct Manager {
    signals: Arc<Signals>,
    thread: Option<Arc<MessageThread>>,
}

impl Manager {
    fn spawn(
        owner: &'static crate::sim_world::WorldCell,
        conductor: Option<ConductorId>,
        priority: ee_base::ts::ThreadPriority,
    ) -> Self {
        let (signals, requests) = Signals::new();
        let seed = ee_base::time::current_time();
        let host = MusicHost::new(owner, (Arc::clone(&signals), requests), conductor, seed);
        let thread = SCHEDULER.spawn("music", 0, move || run(host)).ok();
        verify(
            thread.is_some(),
            133,
            b"TSScheduler::CreateThread(this->mThread, EEMusicManager::MusicManagerMain, (void*)this) == keseOK",
        );
        if let Some(thread) = &thread {
            thread.set_priority(priority);
            signals.created.wait();
        }
        if let Some(c) = conductor {
            let _ = c.set_intensity(0, true);
        }
        Self { signals, thread }
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            self.signals.exit.set();
            self.signals.done.wait();
            let _ = SCHEDULER.unregister(&thread);
        }
    }
}

fn run(mut host: MusicHost) {
    let mut last = ee_base::time::current_time();
    let signals = Arc::clone(&host.signals);
    signals.created.set();
    loop {
        ee_base::util::fp::round_to_nearest();
        let wake = signals.wait(host.time_to_next_song());
        let now = ee_base::time::current_time();
        let elapsed = now.wrapping_sub(last);
        last = now;
        if host.step(wake, elapsed) {
            break;
        }
    }
    drop(host);
    signals.done.set();
}

/// Starts the music's thread. `owner.music` reaches it from now on, also after its end, when a request is harmless.
pub(crate) fn create(owner: &'static crate::sim_world::WorldCell) -> Manager {
    let manager = Manager::spawn(owner, active_conductor(), ee_base::ts::ThreadPriority::Normal);
    let first = owner.music.0.set(Arc::clone(&manager.signals)).is_ok();
    debug_assert!(first, "one music thread a program");
    manager
}

/// What the other threads can ask of the music's thread. Before that thread starts, nothing.
#[derive(Default)]
pub(crate) struct MusicRequests(OnceLock<Arc<Signals>>);

impl MusicRequests {
    pub(crate) fn current_intensity(&self) -> u32 {
        self.0.get().map_or(0, |s| s.current.load(Ordering::Acquire))
    }

    pub(crate) fn intensity(&self, level: u32) {
        if let Some(s) = self.0.get() {
            s.request_intensity(level);
        }
    }

    #[cfg(not(test))]
    pub(crate) fn pause(&self) {
        if let Some(s) = self.0.get() {
            s.pause.set();
        }
    }

    #[cfg(not(test))]
    pub(crate) fn start(&self) {
        if let Some(s) = self.0.get() {
            s.start.set();
        }
    }

    pub(crate) fn stop(&self) {
        if let Some(s) = self.0.get() {
            s.stop.set();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_preserves_the_generator_and_initial_delay() {
        let mut host = MusicHost::new(crate::sim_world::cell(), Signals::new(), None, 1);
        assert_eq!(host.music(), None);
        assert_eq!(host.time_to_next_song(), 600_000);
        assert_eq!(host.random(), ee_base::random::URandom::new(1).generate());
    }

    #[test]
    fn coalesced_intensity_changes_apply_in_order_before_elapsed_time() {
        let (signals, requests) = Signals::new();
        let mut host = MusicHost::new(crate::sim_world::cell(), (Arc::clone(&signals), requests), None, 1);
        host.set_intensity(3);
        host.set_intensity_delay(1000);
        signals.request_intensity(4);
        signals.request_intensity(2);
        let wake = signals.wait(1000);
        assert_eq!(wake, Some(Wake::Intensity));
        assert!(!host.step(wake, 250));
        assert_eq!(host.requested_intensity(), 2);
        assert_eq!(host.intensity_delay(), 4750);
        assert_eq!(host.intensity(), 3);
    }

    #[test]
    fn music_thread_exits_before_the_last_signal_owner_releases_events() {
        let worker = Manager::spawn(crate::sim_world::cell(), None, ee_base::ts::ThreadPriority::Normal);
        let sender = Arc::clone(&worker.signals);
        let thread = Arc::clone(worker.thread.as_ref().unwrap());
        drop(worker);
        assert!(!SCHEDULER.is_registered(&thread));
        sender.request_intensity(2);
        sender.stop.set();
        assert_eq!(sender.wait(1000), Some(Wake::Intensity));
        assert_eq!(sender.wait(1000), Some(Wake::Stop));
    }

    #[test]
    fn a_request_without_a_music_thread_is_harmless() {
        let music = MusicRequests::default();
        music.intensity(3);
        music.stop();
        assert_eq!(music.current_intensity(), 0);
    }
}
