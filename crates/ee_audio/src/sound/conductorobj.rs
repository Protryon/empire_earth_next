//! `SEConductor`: music score playback on the music engine (`crate::dmusic`). Every mixer owns one. The game names it
//! by a [`ConductorId`]; mixer handles are not reused, so a destroyed conductor's handle names no conductor and its
//! calls answer `None` or [`ConductorError::Invalid`]. The performance renders into the mixer's output: the music
//! source the mixer's device thread calls holds the performance itself.

use std::sync::Arc;

use parking_lot::Mutex;

use crate::mixer::{MixerPlugin, MusicSource};
pub use crate::sound::conductor::{result_code, ConductorError, ConductorId};
use crate::sound::conductor::{Conductor, ConductorFields, Embellishment, Host, Timing};
use crate::sound::engine::engine;
use crate::sound::objects::Score;
use crate::sound::sys;

/// `MAX_PATH`: the resolver's path buffer.
const MAX_PATH: usize = 260;

/// The folder the score files are read from (without its trailing separator). The loader reads it at every load.
type Folder = Arc<Mutex<Vec<u8>>>;

/// One conductor.
pub(crate) struct SoundConductor {
    playback: sys::Lock<Playback>,
    /// The scalar members as the last call left them: read without waiting for a call that loads a score.
    fields: Mutex<ConductorFields>,
    folder: Folder,
}

struct Playback {
    table: Conductor<Score>,
    engine: MusicEngine,
}

/// The conductor's side of the decisions: the music engine and the mixer it plays into.
pub(super) struct MusicEngine {
    mixer: Arc<dyn MixerPlugin>,
    folder: Folder,
    /// None while stopped.
    running: Option<Running>,
}

struct Running {
    loader: sys::Loader,
    performance: sys::Performance,
}

impl Host for MusicEngine {
    type Score = Score;

    fn output_rate(&mut self) -> u32 {
        self.mixer.output_rate()
    }
    fn start(&mut self, rate: u32) -> bool {
        let folder = Arc::clone(&self.folder);
        let Some(loader) = sys::Loader::new(Box::new(move |file: &str| resolve(&folder, file))) else {
            return false;
        };
        let Some(performance) = sys::Performance::new(rate) else {
            loader.release();
            return false;
        };
        self.running = Some(Running { loader, performance });
        true
    }
    fn release(&mut self) {
        if let Some(running) = self.running.take() {
            running.performance.release();
            running.loader.release();
        }
    }
    fn set_music_source(&mut self, on: bool) {
        let performance = self.running.as_ref().filter(|_| on).map(|r| r.performance.clone());
        // the device's thread is out of the source before when this returns
        self.mixer.set_music_source(performance.map(|p| -> MusicSource { Box::new(move |frames| p.render(frames)) }));
    }
    fn load(&mut self, name: &[u8]) -> Option<Score> {
        self.running.as_ref()?.loader.segment(&String::from_utf8_lossy(name)).map(Score::new)
    }
    fn delete(&mut self, s: Score) {
        s.delete()
    }
    /// The game makes no secondary scores (stingers).
    fn is_secondary(&self, _: &Score) -> bool {
        false
    }
    fn play(&mut self, s: Option<&Score>, timing: Timing) -> bool {
        self.with_performance(|p| p.play_segment(s.map(Score::segment), timing as i32)).unwrap_or(false)
    }
    fn play_transition(&mut self, s: &Score, pattern: Embellishment) -> bool {
        self.with_performance(|p| p.play_transition(s.segment(), pattern as i32, sys::DM_TIMING_MEASURE))
            .unwrap_or(false)
    }
    fn set_performance_volume(&mut self, amplitude: f32) {
        self.with_performance(|p| p.set_volume(amplitude));
    }
    fn set_groove_level(&mut self, level: u8) {
        self.with_performance(|p| p.set_groove_level(level));
    }
    fn stop_all(&mut self, lookahead_ms: u32) {
        self.with_performance(|p| p.stop(lookahead_ms));
    }
    fn set_reverb(&mut self, enabled: bool, gain: f32, mix: f32, time: f32, hf_ratio: f32) {
        self.with_performance(|p| p.set_reverb(enabled, gain, mix, time, hf_ratio));
    }
}

impl MusicEngine {
    fn with_performance<R>(&self, f: impl FnOnce(&sys::Performance) -> R) -> Option<R> {
        self.running.as_ref().map(|r| f(&r.performance))
    }
}

impl SoundConductor {
    /// Volume 1, reverb on, stopped, no scores.
    pub(crate) fn new(mixer: Arc<dyn MixerPlugin>) -> Self {
        let folder = Folder::default();
        let engine = MusicEngine { mixer, folder: Arc::clone(&folder), running: None };
        SoundConductor {
            playback: sys::Lock::new(Playback { table: Conductor::default(), engine }),
            fields: Mutex::default(),
            folder,
        }
    }

    /// Runs `f` under the lock with the decisions' view.
    fn with<R>(&self, f: impl FnOnce(&mut Conductor<Score>, &mut MusicEngine, &mut ConductorFields) -> R) -> R {
        let mut playback = self.playback.lock();
        let Playback { table, engine } = &mut *playback;
        let mut fields = self.fields();
        let r = f(table, engine, &mut fields);
        *self.fields.lock() = fields;
        r
    }

    fn fields(&self) -> ConductorFields {
        *self.fields.lock()
    }

    /// `SetConductorState`: 0 stops, any other value that differs starts (see [`Conductor::set_state`]).
    pub(crate) fn set_state(&self, state: u32) -> Result<(), ConductorError> {
        self.with(|t, h, f| t.set_state(h, f, state))
    }

    /// The mixer goes: the music stops (a stopped conductor holds no score).
    pub(crate) fn shut_down(&self) {
        if self.fields().state == 1 {
            self.with(|t, h, f| t.uninitialize(h, f));
        }
        #[cfg(test)]
        self.playback.record_destroy();
    }
}

/// The music engine's loader: a score file from the music folder, or `GENERAL_MIDI` for a missing `gm.sf2`.
fn resolve(folder: &Mutex<Vec<u8>>, file: &str) -> Option<Vec<u8>> {
    let mut path = folder.lock().clone();
    if !path.is_empty() {
        path.push(b'\\');
    }
    path.extend_from_slice(file.as_bytes());
    path.truncate(MAX_PATH - 1);
    path.push(0);
    sys::read_plat_file(&path).or_else(|| file.eq_ignore_ascii_case("gm.sf2").then(|| sys::general_midi_set().to_vec()))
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
    fn get(self) -> Option<Arc<SoundConductor>> {
        engine().mixers.lock().conductor(self)
    }

    /// Runs a decision on the live conductor; `None` for a destroyed one.
    pub(super) fn run<R>(
        self,
        f: impl FnOnce(&mut Conductor<Score>, &mut MusicEngine, &mut ConductorFields) -> R,
    ) -> Option<R> {
        self.get().map(|c| c.with(f))
    }

    /// Runs a decision that answers a status on the live conductor; [`ConductorError::Invalid`] for a destroyed one.
    fn status(
        self,
        f: impl FnOnce(&mut Conductor<Score>, &mut MusicEngine, &mut ConductorFields) -> Result<(), ConductorError>,
    ) -> Result<(), ConductorError> {
        self.run(f).unwrap_or(Err(ConductorError::Invalid))
    }

    /// Runs a decision that cannot fail on the live conductor; [`ConductorError::Invalid`] for a destroyed one.
    fn apply(
        self,
        f: impl FnOnce(&mut Conductor<Score>, &mut MusicEngine, &mut ConductorFields),
    ) -> Result<(), ConductorError> {
        self.run(f).ok_or(ConductorError::Invalid)
    }

    /// `GetCurrentlyPlayingScore`: None when destroyed, stopped or playing nothing.
    pub fn playing(self) -> Option<i32> {
        self.run(|_, _, f| f.playing()).flatten()
    }

    /// `GetScore`: None when destroyed, or the id has no loaded score.
    pub fn score(self, id: i32) -> Option<Score> {
        self.run(|t, _, _| t.score(id).cloned()).flatten()
    }

    /// `LoadScore(name, outID)`: the score's id. A name already loaded counts one more load; while stopped only the
    /// name is kept (the start loads it).
    pub fn load_score(self, name: &[u8]) -> Result<i32, ConductorError> {
        self.run(|t, h, f| t.load_score(h, f, name)).unwrap_or(Err(ConductorError::Invalid))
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
        self.status(|_, _, f| f.set_channel_group_count(count))
    }

    /// `SetConductorState`: 0 stops, any other value that differs starts (see [`Conductor::set_state`]).
    pub fn set_state(self, state: u32) -> Result<(), ConductorError> {
        self.get().ok_or(ConductorError::Invalid)?.set_state(state)
    }

    /// `SetIntensity`.
    pub fn set_intensity(self, intensity: u32, immediate: bool) -> Result<(), ConductorError> {
        self.apply(|_, h, f| Conductor::set_intensity(h, f, intensity, immediate))
    }

    /// `SetMusicFolder`: the name without its last character (the trailing separator).
    pub fn set_music_folder(self, folder: &[u8]) -> Result<(), ConductorError> {
        let folder = without_last_character(folder);
        self.apply(|_, engine, _| *engine.folder.lock() = folder)
    }

    /// `GetMusicFolder` (without the trailing separator).
    pub fn music_folder(self) -> Option<Vec<u8>> {
        self.get().map(|c| c.folder.lock().clone())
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
        self.get().map(|c| c.fields())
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

    #[test]
    fn an_invalid_handle_answers_none_or_invalid() {
        // never made in this process: the global table cannot hold it
        let c = ConductorId::from_raw(usize::MAX).unwrap();
        assert_eq!(c.fields(), None);
        assert_eq!(c.music_folder(), None);
        assert_eq!(c.playing(), None);
        assert!(c.score(0).is_none());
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
