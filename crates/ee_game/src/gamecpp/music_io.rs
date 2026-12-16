//! The music worker owns its playback state. Other threads only signal its
//! events, enqueue changes in intensity and read the last applied level.

use crate::preload_media::EeGameMusicObject;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use ee_audio::sound::conductor::Score;
use ee_audio::sound::conductorobj::{ConductorError, ConductorId};
use ee_audio::sound::mixerobj::MixerId;
use ee_audio::sound::music::{self, Host, Song};
use ee_base::random::EeURandom;
use ee_base::ts::{safe, EeTsEvent, PlatHost, ScopedEvent, EE_TS_OK, EE_TS_WAIT_INFINITE};

const PRECISION_53: u32 = 0x10000;

fn verify(ok: bool, line: u32, expression: &'static [u8]) {
    if !ok {
        let s = std::str::from_utf8(expression).unwrap_or("");
        ee_base::error::verify("C:\\EEX\\Empire Earth\\Empire Earth\\EEMusicManager.cpp", line, s);
    }
}

/// The asserted expressions of the events' creation, by event (the constructor's lines 124..130).
const EVENT_EXPRESSIONS: [&[u8]; 7] = [
    b"TSScheduler::CreateEvent(this->mThreadCreated, false) == keseOK",
    b"TSScheduler::CreateEvent(this->mThreadDone, false) == keseOK",
    b"TSScheduler::CreateEvent(this->mExit, false) == keseOK",
    b"TSScheduler::CreateEvent(this->mPause, false) == keseOK",
    b"TSScheduler::CreateEvent(this->mSetIntensity, false) == keseOK",
    b"TSScheduler::CreateEvent(this->mStart, false) == keseOK",
    b"TSScheduler::CreateEvent(this->mStop, false) == keseOK",
];

struct Signals {
    created: ScopedEvent,
    done: ScopedEvent,
    exit: ScopedEvent,
    pause: ScopedEvent,
    intensity: ScopedEvent,
    start: ScopedEvent,
    stop: ScopedEvent,
    current: AtomicU32,
    requests: Mutex<Vec<u32>>,
}

impl Signals {
    fn new() -> Self {
        let [created, done, exit, pause, intensity, start, stop] = std::array::from_fn(|k| {
            let event = ScopedEvent::create(false);
            verify(event.is_ok(), 124 + k as u32, EVENT_EXPRESSIONS[k]);
            event.expect("music manager event")
        });
        Self {
            created,
            done,
            exit,
            pause,
            intensity,
            start,
            stop,
            current: AtomicU32::new(0),
            requests: Mutex::new(Vec::new()),
        }
    }

    /// These indices are the wait codes interpreted by music::step.
    fn wakeups(&self) -> [&EeTsEvent; 5] {
        [&self.exit, &self.pause, &self.intensity, &self.start, &self.stop]
    }

    fn request_intensity(&self, level: u32) {
        self.requests.lock().unwrap().push(level);
        self.intensity.set(&PlatHost);
    }
}

struct MusicHost {
    signals: Arc<Signals>,
    conductor: Option<ConductorId>,
    random: EeURandom,
    selected: Option<Song>,
    score_id: i32,
    state: i32,
    intensity_delay: u32,
    requested_intensity: u32,
    time_to_next_song: u32,
    // A transition draws the next song before unloading the old one.
    tracks: Vec<Arc<EeGameMusicObject>>,
}

impl MusicHost {
    fn new(signals: Arc<Signals>, conductor: Option<ConductorId>, seed: u32) -> Self {
        Self {
            signals,
            conductor,
            random: EeURandom { seed, multiplier: 0x343fd, modulus: 0x8000_0000, increment: 0x269ec3 },
            selected: None,
            score_id: 0,
            state: 0,
            intensity_delay: 0,
            requested_intensity: 0,
            time_to_next_song: 600_000,
            tracks: Vec::new(),
        }
    }

    fn track(&self, song: Song) -> &EeGameMusicObject {
        self.tracks.iter().find(|t| t.handle() == song.0).expect("song selected by this music thread")
    }

    fn step(&mut self, result: i32, elapsed: u32) -> bool {
        // Auto-reset events can coalesce. Apply every pending change in order
        // before the wake-up decrements the intensity delay.
        let requests = std::mem::take(&mut *self.signals.requests.lock().unwrap());
        for level in requests {
            music::request_intensity(self, level);
        }
        let done = music::step(self, result, elapsed);
        let selected = self.music();
        self.tracks.retain(|t| Some(Song(t.handle())) == selected);
        done
    }
}

impl Host for MusicHost {
    fn music(&self) -> Option<Song> {
        self.selected
    }
    fn set_music(&mut self, s: Option<Song>) {
        self.selected = s;
    }
    fn score_id(&self) -> i32 {
        self.score_id
    }
    fn set_score_id(&mut self, id: i32) {
        self.score_id = id;
    }
    fn state(&self) -> i32 {
        self.state
    }
    fn set_state(&mut self, s: i32) {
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
        self.signals.stop.set(&PlatHost);
    }
    fn last_error(&mut self) {
        let _ = ee_base::plat_sys::thread::last_error();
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
        let player = crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as usize;
        let tree = if player != 0 { crate::tech_tree::objects::player_tree(player) } else { 0 };
        if tree == 0 {
            return None;
        }
        Some(crate::tech_tree::objects::current_epoch(tree) as i32)
    }
    fn music_volume(&self) -> f32 {
        super::records::with_settings(|s| s.mMusicVolume)
    }
    fn sleep(&mut self, ms: u32) {
        ee_base::plat_core::time::PlatSleep(ms);
    }
    fn random_song(&mut self, epoch: i32) -> Option<Song> {
        let track = crate::preload_media::random_song(epoch)?;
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
    fn song_score_id(&self, s: Song) -> i32 {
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
    fn score(&mut self, id: i32) -> Option<Score> {
        self.conductor?.score(id)
    }
    fn set_repeat_count(&mut self, s: Score, count: u32) {
        ee_audio::sound::objects::ee_sound_score_set_repeat_count(s.0, count);
    }
    fn conductor_set_intensity(&mut self, intensity: u32, immediate: bool) {
        self.with_conductor(|c| c.set_intensity(intensity, immediate));
    }
    fn set_reverb_style(&mut self, reverb: [f32; 4]) {
        self.with_conductor(|c| c.set_reverb_style(reverb[0], reverb[1], reverb[2], reverb[3]));
    }
    fn play(&mut self, id: i32) {
        self.with_conductor(|c| c.play(id));
    }
    fn transition_to(&mut self, id: i32, command: u32, _flags: u32) {
        self.with_conductor(|c| c.transition_to(id, command));
    }
    fn global_set_intensity(&mut self, intensity: u32, immediate: bool) {
        if let Some(c) = global_conductor() {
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

/// `&gConductor->GetConductor()`.
fn global_conductor() -> Option<ConductorId> {
    MixerId::from_raw(super::globals::get!(gConductor) as usize).and_then(MixerId::conductor)
}

struct Manager {
    signals: Arc<Signals>,
    thread: usize,
}

impl Manager {
    fn spawn(conductor: Option<ConductorId>, priority: i32) -> Self {
        let signals = Arc::new(Signals::new());
        let host = MusicHost::new(Arc::clone(&signals), conductor, ee_base::time::ee_time_get());
        let thread = safe::thread_spawn(Box::new(move || run(host)), 0, false);
        verify(
            thread != 0,
            133,
            b"TSScheduler::CreateThread(this->mThread, EEMusicManager::MusicManagerMain, (void*)this) == keseOK",
        );
        let r = safe::thread_set_priority(thread, priority);
        verify(r == EE_TS_OK, 134, b"this->mThread->SetPriority(inThreadPriority) == keseOK");
        signals.created.wait(&PlatHost, EE_TS_WAIT_INFINITE);
        safe::thread_set_name(thread, "MusicManager");
        if let Some(c) = conductor {
            let _ = c.set_intensity(0, true);
        }
        Self { signals, thread }
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        self.signals.exit.set(&PlatHost);
        self.signals.done.wait(&PlatHost, EE_TS_WAIT_INFINITE);
        safe::thread_free(self.thread);
    }
}

fn run(mut host: MusicHost) {
    let mut last = ee_base::time::ee_time_get();
    let signals = Arc::clone(&host.signals);
    signals.created.set(&PlatHost);
    let events = signals.wakeups();
    ee_base::util::fp::ee_util_fp_set_precision(PRECISION_53);
    loop {
        if ee_base::util::fp::ee_util_fp_precision() != PRECISION_53 {
            ee_base::util::fp::ee_util_fp_set_precision(PRECISION_53);
        }
        if ee_base::util::fp::ee_util_fp_rounding() != 0 {
            ee_base::util::fp::ee_util_fp_set_rounding(0);
        }
        let result = EeTsEvent::wait_any(&PlatHost, &events, host.time_to_next_song());
        let now = ee_base::time::ee_time_get();
        let elapsed = now.wrapping_sub(last);
        last = now;
        if host.step(result, elapsed) {
            break;
        }
    }
    drop(host);
    signals.done.set(&PlatHost);
}

static MANAGER: Mutex<Option<Manager>> = Mutex::new(None);

pub(crate) fn create() {
    let manager = Manager::spawn(global_conductor(), 0);
    let previous = MANAGER.lock().unwrap().replace(manager);
    drop(previous);
}

pub(crate) fn shutdown() {
    // Remove the sender before waiting. Late UI or render calls are harmless.
    let manager = MANAGER.lock().unwrap().take();
    drop(manager);
}

fn signals() -> Option<Arc<Signals>> {
    MANAGER.lock().unwrap().as_ref().map(|manager| Arc::clone(&manager.signals))
}

pub(crate) fn current_intensity() -> u32 {
    signals().map_or(0, |s| s.current.load(Ordering::Acquire))
}

pub(crate) fn request_intensity(level: u32) {
    if let Some(s) = signals() {
        s.request_intensity(level);
    }
}

#[cfg(not(test))]
pub(crate) fn request_pause() {
    if let Some(s) = signals() {
        s.pause.set(&PlatHost);
    }
}

#[cfg(not(test))]
pub(crate) fn request_start() {
    if let Some(s) = signals() {
        s.start.set(&PlatHost);
    }
}

pub(crate) fn request_stop() {
    if let Some(s) = signals() {
        s.stop.set(&PlatHost);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_preserves_the_generator_and_initial_delay() {
        let mut host = MusicHost::new(Arc::new(Signals::new()), None, 1);
        assert_eq!(host.music(), None);
        assert_eq!(host.time_to_next_song(), 600_000);
        assert_eq!(host.random(), ee_base::random::URandom::new(1).generate());
    }

    #[test]
    fn coalesced_intensity_changes_apply_in_order_before_elapsed_time() {
        let signals = Arc::new(Signals::new());
        let mut host = MusicHost::new(Arc::clone(&signals), None, 1);
        host.set_intensity(3);
        host.set_intensity_delay(1000);
        signals.request_intensity(4);
        signals.request_intensity(2);
        let event = EeTsEvent::wait_any(&PlatHost, &signals.wakeups(), 1000);
        assert_eq!(event, 2);
        assert!(!host.step(event, 250));
        assert_eq!(host.requested_intensity(), 2);
        assert_eq!(host.intensity_delay(), 4750);
        assert_eq!(host.intensity(), 3);
    }

    #[test]
    fn music_thread_exits_before_the_last_signal_owner_releases_events() {
        let worker = Manager::spawn(None, 0);
        let sender = Arc::clone(&worker.signals);
        let thread = worker.thread;
        drop(worker);
        assert!(ee_base::ts::SCHEDULER.lookup(thread as *const _).is_none());
        assert_eq!(sender.stop.set(&PlatHost), EE_TS_OK);
        assert_eq!(EeTsEvent::wait_any(&PlatHost, &sender.wakeups(), 1000), 4);
    }
}
