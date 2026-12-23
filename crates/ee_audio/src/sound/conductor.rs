//! `SEConductor`'s decisions: the score table (names, ids, load counts, the loaded scores), starting and stopping
//! the conductor, which score plays, the transitions' patterns and the volume curve.
//!
//! `conductorobj.rs` owns the music engine's loader and performance (`crate::dmusic`, a DirectMusic performance on
//! rustysynth, ported from dmusic), the mixer's music source and the conductor's lock. They are reached through
//! [`Host`], whose score type (a segment) this only keeps and hands back. The scalar members the game reads inline
//! (`GetVolume`, `GetConductorState`, ...) are [`ConductorFields`], handed to every call and written back after it.

use std::fmt;

use crate::sound::mixers::MixerId;

/// `kErrorOK` (`lle/LowLevelEngine.h`): [`result_code`]'s success.
pub const OK: i32 = 0;

/// A mixer's conductor (`SEConductor*`), by its mixer: a handle that is never 0, so `Option<ConductorId>` stands for a
/// nullable conductor pointer. Mixer handles are not reused, so a stale handle names no conductor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ConductorId(pub(crate) MixerId);

impl ConductorId {
    /// The handle with this number (0: none), for a replay's answers.
    pub const fn from_raw(raw: usize) -> Option<Self> {
        match MixerId::from_raw(raw) {
            Some(mixer) => Some(ConductorId(mixer)),
            None => None,
        }
    }
    #[cfg(test)]
    pub(crate) const fn raw(self) -> usize {
        self.0.raw()
    }
}

/// A score the conductor was given to load, while it is stopped too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScoreId(pub(super) i32);

impl ScoreId {
    /// The score a raw number names (the engine's -1: none).
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            -1 => None,
            raw => Some(ScoreId(raw)),
        }
    }

    pub const fn raw(self) -> i32 {
        self.0
    }

    /// The id after this one, never the engine's -1.
    fn next(self) -> Self {
        ScoreId::from_raw(self.0.wrapping_add(1)).unwrap_or(ScoreId(0))
    }
}

/// Why a conductor call failed. Each variant is one of the engine's distinct results and callers tell them apart
/// (a busy unload is retried, the others are not), so they are kept apart here too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConductorError {
    /// The music engine said no: the loader or performance could not start, a score did not load, a segment or
    /// transition did not play (code 1, the conductor's own).
    Music,
    /// `UnloadScore` of an id with no score (`kErrorNotFound`).
    NotFound,
    /// `UnloadScore` of the playing score, or `SetChannelGroupCount` while running (`kErrorBusy`).
    Busy,
    /// `Queue` of a secondary score (`kErrorFailed`).
    Secondary,
    /// The handle names no conductor: never made, or destroyed (`kErrorFailed`).
    Invalid,
}

impl ConductorError {
    /// The engine's code: 1, `kErrorNotFound` (3), `kErrorBusy` (5) or `kErrorFailed` (9).
    pub const fn code(self) -> i32 {
        match self {
            ConductorError::Music => 1,
            ConductorError::NotFound => 3,
            ConductorError::Busy => 5,
            ConductorError::Secondary | ConductorError::Invalid => 9,
        }
    }
}

impl fmt::Display for ConductorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ConductorError::Music => "the music engine failed",
            ConductorError::NotFound => "no score of the id",
            ConductorError::Busy => "the conductor is busy",
            ConductorError::Secondary => "a secondary score cannot be queued",
            ConductorError::Invalid => "no such conductor",
        })
    }
}

impl std::error::Error for ConductorError {}

/// A result as the engine's code (`kErrorOK` for success).
pub fn result_code<T>(r: Result<T, ConductorError>) -> i32 {
    r.map_or_else(ConductorError::code, |_| OK)
}

/// The conductor's scalar members, read and written around each call.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConductorFields {
    pub volume: f32,
    pub running: bool,
    /// Whether the reverb sounds (kept while stopped, for the start).
    pub reverb: bool,
    pub next_score_id: ScoreId,
    /// The score playing, if one is.
    pub playing: Option<ScoreId>,
    pub intensity: u32,
    pub channel_group_count: u32,
    /// The reverb's style (`SetReverbStyle`; main 32b4344f4/d0ab75f5d): input gain and mix in dB, decay time in ms,
    /// high-frequency decay ratio.
    pub reverb_gain: f32,
    pub reverb_mix: f32,
    pub reverb_time: f32,
    pub reverb_hf_ratio: f32,
}

impl ConductorFields {
    /// The constructor's values.
    pub fn new() -> Self {
        ConductorFields {
            volume: 1.0,
            running: false,
            reverb: true,
            next_score_id: ScoreId(0),
            playing: None,
            intensity: 0,
            channel_group_count: 1000,
            reverb_gain: 0.0,
            reverb_mix: -10.0,
            reverb_time: 1000.0,
            reverb_hf_ratio: 0.001,
        }
    }
}

impl ConductorFields {
    /// `SetChannelGroupCount`: at most 1000, and only while stopped.
    pub fn set_channel_group_count(&mut self, count: u32) -> Result<(), ConductorError> {
        if self.running {
            return Err(ConductorError::Busy);
        }
        self.channel_group_count = count.min(1000);
        Ok(())
    }

    /// The next score's id.
    fn take_score_id(&mut self) -> ScoreId {
        let next = self.next_score_id.next();
        std::mem::replace(&mut self.next_score_id, next)
    }
}

impl Default for ConductorFields {
    fn default() -> Self {
        Self::new()
    }
}

/// dmusic's timing of a segment change (`DmTiming`'s values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Timing {
    Instant = 1,
    Measure = 4,
}

/// dmusic's transition pattern (`DmEmbellishmentType`'s values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Embellishment {
    Groove = 1,
    Fill = 2,
    Intro = 3,
    Break = 4,
    End = 5,
}

/// `SETransitionCommand` -> the pattern (end-and-intro plays the end only; anything else is the groove).
#[cfg(test)]
pub fn embellishment(command: u32) -> Embellishment {
    match command {
        1 => Embellishment::Fill,
        2 => Embellishment::Break,
        3 => Embellishment::Intro,
        4 | 5 => Embellishment::End,
        _ => Embellishment::Groove,
    }
}

/// The performance's volume for a music volume: silent at 0.01 and below, else `volume^1.1512925` in double
/// precision (the original's port volume of 1000 * ln(volume) hundredths of a dB is that amplitude).
pub fn amplitude(volume: f32) -> f32 {
    if volume > 0.01f32 {
        (volume as f64).powf(1.1512925) as f32
    } else {
        0.0
    }
}

/// What the conductor asks of the music engine and the mixer. Nothing here reaches the conductor.
pub trait Host {
    /// A loaded score (`SEScore`).
    type Score: Clone;
    /// `mMixer ? mMixer->GetOutputRate() : 0`.
    fn output_rate(&mut self) -> u32;
    /// Creates the loader (with the music folder's resolver) and the performance at the rate; on success the C++
    /// keeps both, on failure it has released what it made.
    fn start(&mut self, rate: u32) -> bool;
    /// Releases the performance and the loader.
    fn release(&mut self);
    /// `mMixer->SetMusicSource(Render, this)` (true) or `(NULL, NULL)` (false; only with a mixer).
    fn set_music_source(&mut self, on: bool);
    /// `DmLoader_getSegment(name)` and `new SEScore(segment)`; None on a dmusic failure or no segment.
    fn load(&mut self, name: &[u8]) -> Option<Self::Score>;
    /// `delete score`.
    fn delete(&mut self, s: Self::Score);
    /// `SEScore::mIsSecondaryScore`.
    fn is_secondary(&self, s: &Self::Score) -> bool;
    /// `DmPerformance_playSegment(score ? segment : NULL, timing)` succeeded.
    fn play(&mut self, s: Option<&Self::Score>, timing: Timing) -> bool;
    /// `DmPerformance_playTransition(segment, pattern, DmTiming_MEASURE)` succeeded.
    fn play_transition(&mut self, s: &Self::Score, pattern: Embellishment) -> bool;
    /// `DmPerformance_setVolume`.
    fn set_performance_volume(&mut self, amplitude: f32);
    /// `DmPerformance_setGrooveLevel`.
    fn set_groove_level(&mut self, level: u8);
    /// `DmPerformance_stop(lookahead_ms)`: what is due within the look-ahead still sounds, then every note is released.
    fn stop_all(&mut self, lookahead_ms: u32);
    /// `DmPerformance_setReverb(enabled, gain, mix, time, hf_ratio)`.
    fn set_reverb(&mut self, enabled: bool, gain: f32, mix: f32, time: f32, hf_ratio: f32);
}

/// One entry of the score table (`SEConductorScore`).
#[derive(Clone, Debug, PartialEq)]
pub struct Entry<S> {
    /// The file name as given (UTF-8 bytes, compared byte for byte as `PlatMbsCmp` does).
    pub name: Vec<u8>,
    /// None while the conductor is stopped (only the name is kept) or when its load failed.
    pub score: Option<S>,
    pub id: ScoreId,
    pub load_count: u32,
}

/// The score table. Every method is called with the conductor's lock held and its fields in `f`.
#[derive(Debug)]
pub struct Conductor<S> {
    pub scores: Vec<Entry<S>>,
}

impl<S> Default for Conductor<S> {
    fn default() -> Self {
        Conductor { scores: Vec::new() }
    }
}

impl<S: Clone> Conductor<S> {
    /// `GetScore`: the first entry with the id (None: none, or not loaded).
    pub fn score(&self, id: ScoreId) -> Option<&S> {
        self.scores.iter().find(|e| e.id == id).and_then(|e| e.score.as_ref())
    }

    /// `GetScoreID`: the first entry holding the score (the game never asks; the goldens do).
    #[cfg(test)]
    pub fn score_id(&self, s: &S) -> Option<ScoreId>
    where
        S: PartialEq,
    {
        self.scores.iter().find(|e| e.score.as_ref() == Some(s)).map(|e| e.id)
    }

    /// `LoadScore(name, outID)`: the score's id. A name already in the table only counts one more load; while
    /// stopped only the name is remembered.
    pub fn load_score(
        &mut self,
        h: &mut impl Host<Score = S>,
        f: &mut ConductorFields,
        name: &[u8],
    ) -> Result<ScoreId, ConductorError> {
        if let Some(e) = self.scores.iter_mut().find(|e| e.name == name) {
            e.load_count = e.load_count.wrapping_add(1);
            return Ok(e.id);
        }
        let score = if f.running { Some(h.load(name).ok_or(ConductorError::Music)?) } else { None };
        let id = f.take_score_id();
        self.scores.push(Entry { name: name.to_vec(), score, id, load_count: 1 });
        Ok(id)
    }

    /// The start's load of the names kept while stopped, up to the first that fails.
    fn load_kept_scores(&mut self, h: &mut impl Host<Score = S>) -> Result<(), ConductorError> {
        for e in &mut self.scores {
            e.score = Some(h.load(&e.name).ok_or(ConductorError::Music)?);
        }
        Ok(())
    }

    /// `SetVolume`.
    pub fn set_volume(h: &mut impl Host<Score = S>, f: &mut ConductorFields, volume: f32) {
        f.volume = volume;
        if f.running {
            h.set_performance_volume(amplitude(volume));
        }
    }

    /// `SetIntensity`: kept while stopped; `immediate` reapplies an unchanged level.
    pub fn set_intensity(h: &mut impl Host<Score = S>, f: &mut ConductorFields, intensity: u32, immediate: bool) {
        if intensity != f.intensity || immediate {
            f.intensity = intensity;
            if f.running {
                h.set_groove_level(intensity as u8);
            }
        }
    }

    /// `SetReverb`: on or off, in the style last set; while stopped only the state is kept (for the start).
    pub fn set_reverb(h: &mut impl Host<Score = S>, f: &mut ConductorFields, reverb: bool) {
        f.reverb = reverb;
        if f.running {
            h.set_reverb(reverb, f.reverb_gain, f.reverb_mix, f.reverb_time, f.reverb_hf_ratio);
        }
    }

    /// `SetReverbStyle(gain, hf_ratio, mix, time)`: each song's own style, applied in the reverb's current state.
    pub fn set_reverb_style(
        h: &mut impl Host<Score = S>,
        f: &mut ConductorFields,
        gain: f32,
        hf_ratio: f32,
        mix: f32,
        time: f32,
    ) {
        f.reverb_gain = gain;
        f.reverb_hf_ratio = hf_ratio;
        f.reverb_mix = mix;
        f.reverb_time = time;
        let r = f.reverb;
        Self::set_reverb(h, f, r)
    }

    /// `InitializeConductor`: [`ConductorError::Music`] when it could not start; a failed reload stops the
    /// reloading (the conductor stays running, the later scores unloaded) and is the result.
    pub fn initialize(&mut self, h: &mut impl Host<Score = S>, f: &mut ConductorFields) -> Result<(), ConductorError> {
        let rate = h.output_rate();
        if rate == 0 || !h.start(rate) {
            return Err(ConductorError::Music);
        }
        f.running = true;
        f.playing = None;
        let v = f.volume;
        Self::set_volume(h, f, v);
        let i = f.intensity;
        Self::set_intensity(h, f, i, true);
        let r = f.reverb;
        Self::set_reverb(h, f, r);
        let result = self.load_kept_scores(h);
        h.set_music_source(true);
        result
    }

    /// `UninitializeConductor`: off the mixer first, then every score deleted (the names kept), then dmusic.
    pub fn uninitialize(&mut self, h: &mut impl Host<Score = S>, f: &mut ConductorFields) {
        if f.running {
            h.set_music_source(false);
            for e in &mut self.scores {
                if let Some(s) = e.score.take() {
                    h.delete(s);
                }
            }
            h.release();
            f.playing = None;
            f.running = false;
        }
    }

    /// `SetConductorState`: starts or stops it when that changes something.
    pub fn set_running(
        &mut self,
        h: &mut impl Host<Score = S>,
        f: &mut ConductorFields,
        running: bool,
    ) -> Result<(), ConductorError> {
        match (f.running, running) {
            (false, true) => self.initialize(h, f),
            (true, false) => {
                self.uninitialize(h, f);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// `Play`: now.
    pub fn play(
        &self,
        h: &mut impl Host<Score = S>,
        f: &mut ConductorFields,
        id: ScoreId,
    ) -> Result<(), ConductorError> {
        let s = self.score(id);
        match s {
            Some(s) if f.running => {
                if h.play(Some(s), Timing::Instant) {
                    f.playing = Some(id);
                    Ok(())
                } else {
                    Err(ConductorError::Music)
                }
            }
            _ => Ok(()),
        }
    }

    /// `Queue`: at the next measure; a secondary score cannot be queued.
    pub fn queue(
        &self,
        h: &mut impl Host<Score = S>,
        f: &mut ConductorFields,
        id: ScoreId,
    ) -> Result<(), ConductorError> {
        let s = self.score(id);
        match s {
            Some(s) if f.running => {
                if h.is_secondary(s) {
                    Err(ConductorError::Secondary)
                } else if h.play(Some(s), Timing::Measure) {
                    f.playing = Some(id);
                    Ok(())
                } else {
                    Err(ConductorError::Music)
                }
            }
            _ => Ok(()),
        }
    }

    /// `Stop`: while running, what is due within the next 100 ms still sounds (a score started just before plays
    /// its first notes), then every note is released (main d0ab75f5d).
    pub fn stop(h: &mut impl Host<Score = S>, f: &mut ConductorFields) {
        if f.running {
            h.stop_all(100);
            f.playing = None;
        }
    }

    /// `TransitionTo`: the pattern into the score at the next measure, or into silence without a loaded score of
    /// the id.
    pub fn transition_to(
        &self,
        h: &mut impl Host<Score = S>,
        f: &mut ConductorFields,
        id: Option<ScoreId>,
        pattern: Embellishment,
    ) -> Result<(), ConductorError> {
        let s = id.and_then(|id| self.score(id));
        if !f.running {
            return Ok(());
        }
        let ok = match s {
            Some(s) => h.play_transition(s, pattern),
            None => h.play(None, Timing::Measure),
        };
        if ok {
            f.playing = id.filter(|_| s.is_some());
            Ok(())
        } else {
            Err(ConductorError::Music)
        }
    }

    /// `UnloadScore`: one load fewer, the entry and its score gone at the last; busy while it plays.
    pub fn unload_score(
        &mut self,
        h: &mut impl Host<Score = S>,
        f: &ConductorFields,
        id: ScoreId,
    ) -> Result<(), ConductorError> {
        let Some(i) = self.scores.iter().position(|e| e.id == id) else {
            return Err(ConductorError::NotFound);
        };
        if f.playing == Some(id) {
            Err(ConductorError::Busy)
        } else if self.scores[i].load_count == 1 {
            let e = self.scores.remove(i);
            if let Some(s) = e.score {
                h.delete(s);
            }
            Ok(())
        } else {
            self.scores[i].load_count -= 1;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amplitude_curve() {
        assert_eq!(amplitude(0.0), 0.0);
        assert_eq!(amplitude(0.01), 0.0);
        assert_eq!(amplitude(1.0), 1.0);
        assert_eq!(amplitude(0.5).to_bits(), (0.5f64.powf(1.1512925) as f32).to_bits());
    }

    #[test]
    fn patterns() {
        let p: Vec<_> = (0..8).map(embellishment).collect();
        use Embellishment::*;
        assert_eq!(p, [Groove, Fill, Break, Intro, End, End, Groove, Groove]);
    }

    #[test]
    fn ids_wrap_past_minus_one() {
        let mut f = ConductorFields { next_score_id: ScoreId(-2), ..ConductorFields::new() };
        assert_eq!(f.take_score_id(), ScoreId(-2));
        assert_eq!(f.next_score_id, ScoreId(0));
        f.next_score_id = ScoreId(i32::MAX);
        assert_eq!(f.take_score_id(), ScoreId(i32::MAX));
        assert_eq!(f.next_score_id, ScoreId(i32::MIN));
    }
}
