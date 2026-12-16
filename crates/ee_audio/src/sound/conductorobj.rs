//! `SEConductor` whole in Rust: music score playback on the music engine (`crate::dmusic`). A conductor is a
//! [`ConductorId`]; handles are not reused, so a destroyed conductor's handle names no conductor and its calls answer
//! `None` or [`ConductorError::Invalid`]. One [`Conductors`] owner holds them. The performance renders into the
//! mixer's output: the mixer's device thread calls [`render`], reading the performance atomically without locking.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

pub use crate::sound::conductor::{result_code, ConductorError, ConductorId};
use crate::sound::conductor::{Conductor, ConductorFields, Embellishment, Host, Score, Timing};
use crate::sound::mixerobj::MixerId;
use crate::sound::objects;
use crate::sound::sys;

/// `MAX_PATH`: the resolver's path buffer.
const MAX_PATH: usize = 260;

struct Inner {
    table: Conductor,
    fields: ConductorFields,
    mixer: Option<MixerId>,
    loader: usize,
}

/// One conductor's state.
struct SoundConductor {
    lock: usize,
    performance: AtomicUsize,
    /// The folder the score files are read from (without its trailing separator).
    folder: Mutex<Vec<u8>>,
    inner: Mutex<Inner>,
}

/// The conductors' owner: every conductor made and not yet destroyed.
pub(crate) struct Conductors {
    /// the last handle given out (handles are never reused)
    last: usize,
    entries: Vec<(ConductorId, Arc<SoundConductor>)>,
}

impl Conductors {
    const fn new() -> Self {
        Conductors { last: 0, entries: Vec::new() }
    }

    fn insert(&mut self, c: SoundConductor) -> ConductorId {
        self.last = self.last.checked_add(1).expect("ee_sound: conductor handles exhausted");
        let id = ConductorId::from_raw(self.last).expect("a handle past 0");
        self.entries.push((id, Arc::new(c)));
        id
    }

    fn get(&self, c: ConductorId) -> Option<Arc<SoundConductor>> {
        self.entries.iter().find(|e| e.0 == c).map(|e| Arc::clone(&e.1))
    }

    fn remove(&mut self, c: ConductorId) {
        self.entries.retain(|e| e.0 != c);
    }
}

static CONDUCTORS: Mutex<Conductors> = Mutex::new(Conductors::new());

/// The conductors, locked only for a lookup or an update: never across a call into a conductor.
fn conductors() -> MutexGuard<'static, Conductors> {
    CONDUCTORS.lock().unwrap_or_else(|e| e.into_inner())
}

fn lookup(c: ConductorId) -> Option<Arc<SoundConductor>> {
    conductors().get(c)
}

/// The conductor's side of the decisions: dmusic, the scores, the mixer.
struct Dm<'a> {
    id: ConductorId,
    c: &'a SoundConductor,
    mixer: Option<MixerId>,
    loader: usize,
}

impl Host for Dm<'_> {
    fn output_rate(&mut self) -> u32 {
        self.mixer.and_then(MixerId::output_rate).unwrap_or(0)
    }
    fn start(&mut self, rate: u32) -> bool {
        let mut loader = 0usize;
        let mut performance = 0usize;
        if sys::dm_loader_create(&mut loader, sys::DM_LOADER_DOWNLOAD) != sys::DM_SUCCESS {
            return false;
        }
        let me = self.id;
        let resolver = Box::new(move |file: &str| resolve(me, file));
        if sys::dm_loader_add_resolver(loader, resolver) == sys::DM_SUCCESS
            && sys::dm_performance_create(&mut performance, rate) == sys::DM_SUCCESS
        {
            self.loader = loader;
            self.c.performance.store(performance, Ordering::SeqCst);
            return true;
        }
        sys::dm_loader_release(loader);
        false
    }
    fn release(&mut self) {
        sys::dm_performance_release(self.c.performance.load(Ordering::SeqCst));
        sys::dm_loader_release(self.loader);
        self.c.performance.store(0, Ordering::SeqCst);
        self.loader = 0;
    }
    fn set_music_source(&mut self, on: bool) {
        let Some(mixer) = self.mixer else {
            return;
        };
        // A deleted mixer has no device thread left to feed: nothing to do.
        let _ = if on {
            mixer.set_music_source(Some(render), self.id.raw())
        } else {
            // the device thread no longer renders after this returns
            mixer.set_music_source(None, 0)
        };
    }
    fn load(&mut self, name: &[u8]) -> Option<Score> {
        let name = String::from_utf8_lossy(name);
        let mut segment = 0usize;
        let r = sys::dm_loader_get_segment(self.loader, &name, &mut segment);
        if r != sys::DM_SUCCESS || segment == 0 {
            return None;
        }
        Some(Score(objects::score_new(segment, false)))
    }
    fn delete(&mut self, s: Score) {
        objects::score_delete(s.0)
    }
    fn is_secondary(&self, s: Score) -> bool {
        objects::ee_sound_score_is_secondary(s.0)
    }
    fn play(&mut self, s: Option<Score>, timing: Timing) -> bool {
        let segment = s.map_or(0, |s| objects::score_segment(s.0));
        let p = self.c.performance.load(Ordering::SeqCst);
        sys::dm_performance_play_segment(p, segment, timing as i32) == sys::DM_SUCCESS
    }
    fn play_transition(&mut self, s: Score, pattern: Embellishment) -> bool {
        let segment = objects::score_segment(s.0);
        let p = self.c.performance.load(Ordering::SeqCst);
        sys::dm_performance_play_transition(p, segment, pattern as i32, sys::DM_TIMING_MEASURE) == sys::DM_SUCCESS
    }
    fn set_performance_volume(&mut self, amplitude: f32) {
        sys::dm_performance_set_volume(self.c.performance.load(Ordering::SeqCst), amplitude);
    }
    fn set_groove_level(&mut self, level: u8) {
        sys::dm_performance_set_groove_level(self.c.performance.load(Ordering::SeqCst), level);
    }
    fn stop_all(&mut self, lookahead_ms: u32) {
        sys::dm_performance_stop(self.c.performance.load(Ordering::SeqCst), lookahead_ms);
    }
    fn set_reverb(&mut self, enabled: bool, gain: f32, mix: f32, time: f32, hf_ratio: f32) {
        let p = self.c.performance.load(Ordering::SeqCst);
        sys::dm_performance_set_reverb(p, enabled, gain, mix, time, hf_ratio);
    }
}

impl SoundConductor {
    /// Runs `f` under the lock with the decisions' view.
    fn with<R>(&self, id: ConductorId, f: impl FnOnce(&mut Conductor, &mut Dm, &mut ConductorFields) -> R) -> R {
        sys::locked(self.lock, || {
            let (mut table, mut fields, mixer, loader) = {
                let mut i = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                (std::mem::take(&mut i.table), i.fields, i.mixer, i.loader)
            };
            let mut dm = Dm { id, c: self, mixer, loader };
            let r = f(&mut table, &mut dm, &mut fields);
            let mut i = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            i.table = table;
            i.fields = fields;
            i.loader = dm.loader;
            r
        })
    }

    fn fields(&self) -> ConductorFields {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).fields
    }
}

/// The constructor: its lock, volume 1, reverb on, stopped, no scores.
pub(crate) fn create() -> ConductorId {
    let lock = sys::ee_ts_section_new();
    conductors().insert(SoundConductor {
        lock,
        performance: AtomicUsize::new(0),
        folder: Mutex::new(Vec::new()),
        inner: Mutex::new(Inner { table: Conductor::new(), fields: ConductorFields::new(), mixer: None, loader: 0 }),
    })
}

pub(crate) fn set_mixer(c: ConductorId, m: MixerId) {
    if let Some(cond) = lookup(c) {
        cond.inner.lock().unwrap_or_else(|e| e.into_inner()).mixer = Some(m);
    }
}

/// The destructor: stopped first if running (a stopped conductor holds no score), then the lock.
pub(crate) fn destroy(c: ConductorId) {
    let Some(cond) = lookup(c) else {
        return;
    };
    if cond.fields().state == 1 {
        cond.with(c, |t, h, f| t.uninitialize(h, f));
    }
    sys::ee_ts_section_free(cond.lock);
    conductors().remove(c);
}

/// The mixer's device thread: the next stereo frames of music (interleaved float); `context` is the conductor's raw
/// handle.
fn render(context: usize, frames: &mut [f32]) {
    let Some(c) = ConductorId::from_raw(context).and_then(lookup) else {
        return;
    };
    let p = c.performance.load(Ordering::SeqCst);
    if p != 0 {
        sys::dm_performance_render_pcm(p, frames, sys::DM_RENDER_FLOAT_STEREO);
    }
}

/// The music engine's loader: a score file from the music folder, or `GENERAL_MIDI` for a missing `gm.sf2`.
fn resolve(conductor: ConductorId, file: &str) -> Option<Vec<u8>> {
    let c = lookup(conductor)?;
    let folder = c.folder.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let file_bytes = file.as_bytes();
    let mut path = Vec::with_capacity(MAX_PATH);
    if !folder.is_empty() {
        path.extend_from_slice(&folder);
        path.push(b'\\');
    }
    path.extend_from_slice(file_bytes);
    path.truncate(MAX_PATH - 1);
    path.push(0);
    if let Some(data) = sys::read_plat_file(&path) {
        return Some(data);
    }
    if file_bytes.eq_ignore_ascii_case(b"gm.sf2") {
        return Some(sys::general_midi_set().to_vec());
    }
    None
}

/// The name without its last character (the trailing separator; a whole UTF-8 character).
fn without_last_character(name: &[u8]) -> Vec<u8> {
    let mut v = name.to_vec();
    if let Some(mut k) = v.len().checked_sub(1) {
        while k > 0 && v[k] & 0xc0 == 0x80 {
            k -= 1;
        }
        v.truncate(k);
    }
    v
}

impl ConductorId {
    /// Runs a decision on the live conductor; `None` for a destroyed one.
    fn run<R>(self, f: impl FnOnce(&mut Conductor, &mut Dm, &mut ConductorFields) -> R) -> Option<R> {
        lookup(self).map(|c| c.with(self, f))
    }

    /// Runs a decision that answers a status on the live conductor; [`ConductorError::Invalid`] for a destroyed one.
    fn status(
        self,
        f: impl FnOnce(&mut Conductor, &mut Dm, &mut ConductorFields) -> Result<(), ConductorError>,
    ) -> Result<(), ConductorError> {
        self.run(f).unwrap_or(Err(ConductorError::Invalid))
    }

    /// Runs a decision that cannot fail on the live conductor; [`ConductorError::Invalid`] for a destroyed one.
    fn apply(self, f: impl FnOnce(&mut Conductor, &mut Dm, &mut ConductorFields)) -> Result<(), ConductorError> {
        self.run(f).ok_or(ConductorError::Invalid)
    }

    /// `GetCurrentlyPlayingScore`: None when destroyed, stopped or playing nothing.
    pub fn playing(self) -> Option<i32> {
        self.run(|_, _, f| Conductor::currently_playing(f)).flatten()
    }

    /// `GetScore`: None when destroyed, or the id has no loaded score.
    pub fn score(self, id: i32) -> Option<Score> {
        self.run(|t, _, _| t.score(id)).flatten()
    }

    /// `GetScoreID`: None when destroyed, or no entry holds the score.
    pub fn score_id(self, score: Score) -> Option<i32> {
        self.run(|t, _, _| t.score_id(score)).flatten()
    }

    /// `LoadScore(name, outID)`: the score's id. A name already loaded counts one more load; while stopped only the
    /// name is kept (the start loads it).
    pub fn load_score(self, name: &[u8]) -> Result<i32, ConductorError> {
        let id = self.run(|t, h, f| t.load_score(h, f, name, false)).unwrap_or(Err(ConductorError::Invalid))?;
        Ok(id.expect("a first load always names its id"))
    }

    /// `Play`: now.
    pub fn play(self, id: i32) -> Result<(), ConductorError> {
        self.status(|t, h, f| t.play(h, f, id))
    }

    /// `Queue`: at the next measure.
    pub fn queue(self, id: i32) -> Result<(), ConductorError> {
        self.status(|t, h, f| t.queue(h, f, id))
    }

    /// `SetChannelGroupCount`: [`ConductorError::Busy`] while running.
    pub fn set_channel_group_count(self, count: u32) -> Result<(), ConductorError> {
        self.status(|_, _, f| Conductor::set_channel_group_count(f, count))
    }

    /// `SetConductorState`: 0 stops, any other value that differs starts (see [`Conductor::set_state`]).
    pub fn set_state(self, state: u32) -> Result<(), ConductorError> {
        self.status(|t, h, f| t.set_state(h, f, state))
    }

    /// `SetIntensity`.
    pub fn set_intensity(self, intensity: u32, immediate: bool) -> Result<(), ConductorError> {
        self.apply(|_, h, f| Conductor::set_intensity(h, f, intensity, immediate))
    }

    /// `SetMusicFolder`: the name without its last character (the trailing separator).
    pub fn set_music_folder(self, folder: &[u8]) -> Result<(), ConductorError> {
        let cond = lookup(self).ok_or(ConductorError::Invalid)?;
        let v = without_last_character(folder);
        sys::locked(cond.lock, || *cond.folder.lock().unwrap_or_else(|e| e.into_inner()) = v);
        Ok(())
    }

    /// `GetMusicFolder` (without the trailing separator).
    pub fn music_folder(self) -> Option<Vec<u8>> {
        lookup(self).map(|c| c.folder.lock().unwrap_or_else(|e| e.into_inner()).clone())
    }

    /// `SetReverb`: on (1) or off, in the style last set; while stopped only the state is kept.
    pub fn set_reverb(self, reverb: u32) -> Result<(), ConductorError> {
        self.apply(|_, h, f| Conductor::set_reverb(h, f, reverb))
    }

    /// `SetReverbStyle(gain, hf_ratio, mix, time)`: kept and applied in the reverb's current state.
    pub fn set_reverb_style(self, gain: f32, hf_ratio: f32, mix: f32, time: f32) -> Result<(), ConductorError> {
        self.apply(|_, h, f| Conductor::set_reverb_style(h, f, gain, hf_ratio, mix, time))
    }

    /// `SetVolume`.
    pub fn set_volume(self, volume: f32) -> Result<(), ConductorError> {
        self.apply(|_, h, f| Conductor::set_volume(h, f, volume))
    }

    /// `Stop`.
    pub fn stop(self) -> Result<(), ConductorError> {
        self.apply(|_, h, f| Conductor::stop(h, f))
    }

    /// `TransitionTo(id, command, flags)` (the flags are not used by dmusic).
    pub fn transition_to(self, id: i32, command: u32) -> Result<(), ConductorError> {
        self.status(|t, h, f| t.transition_to(h, f, id, command))
    }

    /// `UnloadScore`: [`ConductorError::Busy`] while it plays (the caller may retry), [`ConductorError::NotFound`]
    /// for an id with no score.
    pub fn unload_score(self, id: i32) -> Result<(), ConductorError> {
        self.status(|t, h, f| t.unload_score(h, f, id))
    }

    /// The scalar members the game reads (no lock, as the original's inline getters); None when destroyed.
    pub fn fields(self) -> Option<ConductorFields> {
        lookup(self).map(|c| c.fields())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_loses_its_last_character() {
        assert_eq!(without_last_character(b"music\\"), b"music");
        assert_eq!(without_last_character(b""), b"");
        assert_eq!(without_last_character("m\u{e9}".as_bytes()), b"m");
        assert_eq!(without_last_character("\u{1f600}".as_bytes()), b"");
    }

    fn conductor() -> SoundConductor {
        SoundConductor {
            lock: 0,
            performance: AtomicUsize::new(0),
            folder: Mutex::new(b"x".to_vec()),
            inner: Mutex::new(Inner {
                table: Conductor::new(),
                fields: ConductorFields::new(),
                mixer: None,
                loader: 0,
            }),
        }
    }

    #[test]
    fn a_removed_conductor_is_gone_and_its_handle_is_not_reused() {
        let mut t = Conductors::new();
        let a = t.insert(conductor());
        let b = t.insert(conductor());
        assert!(t.get(a).is_some() && t.get(b).is_some());
        t.remove(a);
        assert!(t.get(a).is_none());
        assert_eq!(t.get(b).map(|c| c.fields().state), Some(0));
        let c = t.insert(conductor());
        assert_ne!(c, a);
        assert!(t.get(a).is_none());
        // removing again, or a conductor never made: nothing
        t.remove(a);
        t.remove(ConductorId::from_raw(99).unwrap());
        assert_eq!(t.entries.len(), 2);
    }

    #[test]
    fn an_invalid_handle_answers_none_or_invalid() {
        // never made in this process: the global table cannot hold it
        let c = ConductorId::from_raw(usize::MAX).unwrap();
        assert_eq!(c.fields(), None);
        assert_eq!(c.music_folder(), None);
        assert_eq!(c.playing(), None);
        assert_eq!(c.score(0), None);
        assert_eq!(c.score_id(Score(1)), None);
        assert_eq!(c.set_volume(0.5), Err(ConductorError::Invalid));
        assert_eq!(c.set_state(1), Err(ConductorError::Invalid));
        assert_eq!(c.set_music_folder(b"y\\"), Err(ConductorError::Invalid));
        assert_eq!(c.load_score(b"a.sgt"), Err(ConductorError::Invalid));
        assert_eq!(result_code(c.unload_score(0)), 9);
    }

    #[test]
    fn the_codes_stay_apart() {
        use ConductorError::*;
        let codes: Vec<i32> = [Music, NotFound, Busy, Secondary, Invalid].map(ConductorError::code).to_vec();
        assert_eq!(codes, [1, 3, 5, 9, 9]);
        assert_eq!(result_code(Ok::<(), ConductorError>(())), 0);
    }
}
