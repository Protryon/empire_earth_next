//! `SEConductor` whole in Rust: music score playback on the music engine (`crate::dmusic`). Each conductor is
//! addressed by a safe 1-based `usize` handle (0 = none). The performance renders into the mixer's output: the
//! mixer's device thread calls [`render`], reading the performance atomically without locking.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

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

/// The conductor.
pub struct EeSoundConductor {
    lock: usize,
    performance: AtomicUsize,
    /// The folder the score files are read from, NUL-terminated.
    folder: Mutex<Vec<u8>>,
    inner: Mutex<Inner>,
}

static CONDUCTORS: Mutex<Vec<Option<Arc<EeSoundConductor>>>> = Mutex::new(Vec::new());

fn conductors() -> std::sync::MutexGuard<'static, Vec<Option<Arc<EeSoundConductor>>>> {
    CONDUCTORS.lock().unwrap_or_else(|e| e.into_inner())
}

fn get_conductor(c: usize) -> Option<Arc<EeSoundConductor>> {
    conductors().get(c.wrapping_sub(1)).and_then(|o| o.clone())
}

/// The conductor's side of the decisions: dmusic, the scores, the mixer.
struct Dm<'a> {
    id: usize,
    c: &'a EeSoundConductor,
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
            mixer.set_music_source(Some(render), self.id)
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

impl EeSoundConductor {
    /// Runs `f` under the lock with the decisions' view.
    fn with<R>(&self, id: usize, f: impl FnOnce(&mut Conductor, &mut Dm, &mut ConductorFields) -> R) -> R {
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
pub(crate) fn create() -> usize {
    let lock = sys::ee_ts_section_new();
    let c = Arc::new(EeSoundConductor {
        lock,
        performance: AtomicUsize::new(0),
        folder: Mutex::new(vec![0]),
        inner: Mutex::new(Inner { table: Conductor::new(), fields: ConductorFields::new(), mixer: None, loader: 0 }),
    });
    let mut tbl = conductors();
    if let Some(i) = tbl.iter().position(Option::is_none) {
        tbl[i] = Some(c);
        i + 1
    } else {
        tbl.push(Some(c));
        tbl.len()
    }
}

pub(crate) fn set_mixer(c: usize, m: MixerId) {
    if let Some(cond) = get_conductor(c) {
        cond.inner.lock().unwrap_or_else(|e| e.into_inner()).mixer = Some(m);
    }
}

/// The destructor: stopped first if running (a stopped conductor holds no score), then the lock.
pub(crate) fn destroy(c: usize) {
    let Some(cond) = get_conductor(c) else {
        return;
    };
    if cond.fields().state == 1 {
        cond.with(c, |t, h, f| t.uninitialize(h, f));
    }
    sys::ee_ts_section_free(cond.lock);
    if let Some(slot) = conductors().get_mut(c.wrapping_sub(1)) {
        *slot = None;
    }
}

/// The mixer's device thread: the next stereo frames of music (interleaved float).
fn render(conductor: usize, frames: &mut [f32]) {
    let Some(c) = get_conductor(conductor) else {
        return;
    };
    let p = c.performance.load(Ordering::SeqCst);
    if p != 0 {
        sys::dm_performance_render_pcm(p, frames, sys::DM_RENDER_FLOAT_STEREO);
    }
}

/// The music engine's loader: a score file from the music folder, or `GENERAL_MIDI` for a missing `gm.sf2`.
fn resolve(conductor: usize, file: &str) -> Option<Vec<u8>> {
    let c = get_conductor(conductor)?;
    let folder_buf = c.folder.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let folder = &folder_buf[..folder_buf.len().saturating_sub(1)];
    let file_bytes = file.as_bytes();
    let mut path = Vec::with_capacity(MAX_PATH);
    if !folder.is_empty() {
        path.extend_from_slice(folder);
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

/// `SEConductor::GetCurrentlyPlayingScore` (-1: none or not running).
pub fn ee_sound_conductor_playing(c: usize) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return -1;
    };
    cond.with(c, |_, _, f| Conductor::currently_playing(f))
}

/// `GetScore` (0: none or not loaded).
pub fn ee_sound_conductor_score(c: usize, id: i32) -> usize {
    let Some(cond) = get_conductor(c) else {
        return 0;
    };
    cond.with(c, |t, _, _| t.score(id).map_or(0, |s| s.0))
}

/// `GetScoreID` (-1: not found or 0).
pub fn ee_sound_conductor_score_id(c: usize, score: usize) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return -1;
    };
    cond.with(c, |t, _, _| t.score_id((score != 0).then_some(Score(score))))
}

/// `LoadScore(name, outID)`: `out_id` is written when the C++ wrote it.
pub fn ee_sound_conductor_load_score(c: usize, name: &[u8], out_id: &mut i32) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return 9;
    };
    let (r, id) = cond.with(c, |t, h, f| t.load_score(h, f, name, false));
    if let Some(id) = id {
        *out_id = id;
    }
    r
}

/// `Play`.
pub fn ee_sound_conductor_play(c: usize, id: i32) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return 9;
    };
    cond.with(c, |t, h, f| t.play(h, f, id))
}

/// `Queue`.
pub fn ee_sound_conductor_queue(c: usize, id: i32) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return 9;
    };
    cond.with(c, |t, h, f| t.queue(h, f, id))
}

/// `SetChannelGroupCount`.
pub fn ee_sound_conductor_set_channel_group_count(c: usize, count: u32) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return 9;
    };
    cond.with(c, |_, _, f| Conductor::set_channel_group_count(f, count))
}

/// `SetConductorState`.
pub fn ee_sound_conductor_set_state(c: usize, state: u32) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return 9;
    };
    cond.with(c, |t, h, f| t.set_state(h, f, state))
}

/// `SetIntensity`.
pub fn ee_sound_conductor_set_intensity(c: usize, intensity: u32, immediate: bool) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return 9;
    };
    cond.with(c, |_, h, f| Conductor::set_intensity(h, f, intensity, immediate))
}

/// `SetMusicFolder`: the name without its last character (the trailing separator).
pub fn ee_sound_conductor_set_music_folder(c: usize, folder: &[u8]) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return 0;
    };
    let mut v = folder.to_vec();
    // the last character: back over UTF-8 continuation bytes to its lead byte
    if let Some(mut k) = v.len().checked_sub(1) {
        while k > 0 && v[k] & 0xc0 == 0x80 {
            k -= 1;
        }
        v.truncate(k);
    }
    v.push(0);
    sys::locked(cond.lock, || *cond.folder.lock().unwrap_or_else(|e| e.into_inner()) = v);
    0
}

/// `GetMusicFolder`: NUL-terminated bytes.
pub fn ee_sound_conductor_music_folder(c: usize) -> Vec<u8> {
    let Some(cond) = get_conductor(c) else {
        return vec![0];
    };
    let folder = cond.folder.lock().unwrap_or_else(|e| e.into_inner()).clone();
    folder
}

/// `SetReverb`: on (1) or off, in the style last set; while stopped only the state is kept.
pub fn ee_sound_conductor_set_reverb(c: usize, reverb: u32) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return 9;
    };
    cond.with(c, |_, h, f| Conductor::set_reverb(h, f, reverb))
}

/// `SetReverbStyle(gain, hf_ratio, mix, time)`: kept and applied in the reverb's current state.
pub fn ee_sound_conductor_set_reverb_style(c: usize, gain: f32, hf_ratio: f32, mix: f32, time: f32) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return 9;
    };
    cond.with(c, |_, h, f| Conductor::set_reverb_style(h, f, gain, hf_ratio, mix, time))
}

/// `SetVolume`.
pub fn ee_sound_conductor_set_volume(c: usize, volume: f32) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return 9;
    };
    cond.with(c, |_, h, f| Conductor::set_volume(h, f, volume))
}

/// `Stop`.
pub fn ee_sound_conductor_stop(c: usize) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return 9;
    };
    cond.with(c, |_, h, f| Conductor::stop(h, f))
}

/// `TransitionTo(id, command, flags)` (the flags are not used by dmusic).
pub fn ee_sound_conductor_transition_to(c: usize, id: i32, command: u32) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return 9;
    };
    cond.with(c, |t, h, f| t.transition_to(h, f, id, command))
}

/// `UnloadScore`.
pub fn ee_sound_conductor_unload_score(c: usize, id: i32) -> i32 {
    let Some(cond) = get_conductor(c) else {
        return 9;
    };
    cond.with(c, |t, h, f| t.unload_score(h, f, id))
}

/// The scalar members the game reads (no lock, as the original's inline getters).
pub fn ee_sound_conductor_fields(c: usize) -> ConductorFields {
    let Some(cond) = get_conductor(c) else {
        return ConductorFields::new();
    };
    cond.fields()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_folder_loses_its_last_character() {
        fn cut(s: &[u8]) -> Vec<u8> {
            let mut v = s.to_vec();
            if let Some(mut k) = v.len().checked_sub(1) {
                while k > 0 && v[k] & 0xc0 == 0x80 {
                    k -= 1;
                }
                v.truncate(k);
            }
            v
        }
        assert_eq!(cut(b"music\\"), b"music");
        assert_eq!(cut(b""), b"");
        assert_eq!(cut("m\u{e9}".as_bytes()), b"m");
        assert_eq!(cut("\u{1f600}".as_bytes()), b"");
    }
}
