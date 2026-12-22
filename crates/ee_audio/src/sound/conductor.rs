//! `SEConductor`'s decisions: the score table (names, ids, load counts, the loaded scores), starting and stopping
//! the conductor, which score plays, the transitions' patterns and the volume curve.
//!
//! The objects (`conductorobj.rs`) keep the music engine's loader and performance (`crate::dmusic`, a DirectMusic
//! performance on rustysynth, ported from dmusic), the `SEScore` objects (a segment each), the mixer's music source and
//! the conductor's lock. They are reached through [`Host`]; a score is an opaque handle. The scalar members the
//! game reads inline (`GetVolume`, `GetConductorState`, ...) stay C++ members, handed to every call as
//! [`ConductorFields`] and written back after it, under the lock the C++ held (every write the C++ made was under it).

use std::fmt;
use std::num::NonZeroUsize;

/// `kErrorOK` (`lle/LowLevelEngine.h`): [`result_code`]'s success.
pub const OK: i32 = 0;

/// A conductor (`SEConductor*`, a mixer's): a handle that is never 0, so `Option<ConductorId>` stands for a nullable
/// conductor pointer. Handles are not reused after a conductor is destroyed, so a stale handle names no conductor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ConductorId(NonZeroUsize);

impl ConductorId {
    /// The handle a raw value names (a view record holding a conductor; 0: none).
    pub const fn from_raw(raw: usize) -> Option<Self> {
        match NonZeroUsize::new(raw) {
            Some(n) => Some(ConductorId(n)),
            None => None,
        }
    }
    /// The raw value, for a record or a callback context holding a conductor (never 0).
    pub const fn raw(self) -> usize {
        self.0.get()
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

/// An `SEScore` handle (1-based; 0 = none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Score(pub usize);

/// The conductor's scalar members (the C++ object's, read and written around each call).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConductorFields {
    pub volume: f32,
    /// 0 stopped, 1 running.
    pub state: u32,
    pub reverb_state: u32,
    pub next_score_id: i32,
    pub playing_id: i32,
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
            state: 0,
            reverb_state: 1,
            next_score_id: 0,
            playing_id: -1,
            intensity: 0,
            channel_group_count: 1000,
            reverb_gain: 0.0,
            reverb_mix: -10.0,
            reverb_time: 1000.0,
            reverb_hf_ratio: 0.001,
        }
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

/// dmusic's transition pattern (`DmEmbellishmentType`'s values), from `TransitionTo`'s command.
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

/// What the conductor asks of the C++ side: dmusic, the scores and the mixer. Nothing here reaches the conductor.
pub trait Host {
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
    fn load(&mut self, name: &[u8]) -> Option<Score>;
    /// `delete score`.
    fn delete(&mut self, s: Score);
    /// `SEScore::mIsSecondaryScore`.
    fn is_secondary(&self, s: Score) -> bool;
    /// `DmPerformance_playSegment(score ? segment : NULL, timing)` succeeded.
    fn play(&mut self, s: Option<Score>, timing: Timing) -> bool;
    /// `DmPerformance_playTransition(segment, pattern, DmTiming_MEASURE)` succeeded.
    fn play_transition(&mut self, s: Score, pattern: Embellishment) -> bool;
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
pub struct Entry {
    /// The file name as given (UTF-8 bytes, compared byte for byte as `PlatMbsCmp` does).
    pub name: Vec<u8>,
    /// None while the conductor is stopped (only the name is kept) or when its load failed.
    pub score: Option<Score>,
    pub id: i32,
    pub load_count: u32,
}

/// The score table. Every method is called with the C++ lock held and the C++ object's fields in `f`.
#[derive(Debug, Default)]
pub struct Conductor {
    pub scores: Vec<Entry>,
}

impl Conductor {
    pub fn new() -> Self {
        Conductor { scores: Vec::new() }
    }

    /// `GetCurrentlyPlayingScore` (None: stopped, or nothing playing; -1 is never a score id).
    pub fn currently_playing(f: &ConductorFields) -> Option<i32> {
        (f.state == 1 && f.playing_id != -1).then_some(f.playing_id)
    }

    /// `GetScore`: the first entry with the id (None: none, or not loaded).
    pub fn score(&self, id: i32) -> Option<Score> {
        self.scores.iter().find(|e| e.id == id).and_then(|e| e.score)
    }

    /// `GetScoreID`: the first entry holding the score.
    pub fn score_id(&self, s: Score) -> Option<i32> {
        self.scores.iter().find(|e| e.score == Some(s)).map(|e| e.id)
    }

    fn next_id(f: &mut ConductorFields) -> i32 {
        let id = f.next_score_id;
        f.next_score_id = f.next_score_id.wrapping_add(1);
        if f.next_score_id == -1 {
            f.next_score_id = 0;
        }
        id
    }

    /// `LoadScore(name, outID, secondary)` -> outID if it was written. A name already in the table only
    /// counts one more load; while stopped only the name is remembered. `secondary` (the start's reload) loads the
    /// score of the name's entry.
    pub fn load_score(
        &mut self,
        h: &mut impl Host,
        f: &mut ConductorFields,
        name: &[u8],
        secondary: bool,
    ) -> Result<Option<i32>, ConductorError> {
        let found = self.scores.iter().position(|e| e.name == name);
        if let (Some(i), false) = (found, secondary) {
            self.scores[i].load_count = self.scores[i].load_count.wrapping_add(1);
            return Ok(Some(self.scores[i].id));
        }
        if f.state == 1 {
            let s = h.load(name).ok_or(ConductorError::Music)?;
            if secondary {
                // the C++ wrote entry i - 1 of its search, which is the found one; with no match it was the last
                // (never reached: the start reloads names taken from the table itself)
                match found.or(self.scores.len().checked_sub(1)) {
                    Some(i) => {
                        self.scores[i].score = Some(s);
                        Ok(Some(self.scores[i].id))
                    }
                    None => {
                        h.delete(s);
                        Ok(None)
                    }
                }
            } else {
                let id = Self::next_id(f);
                self.scores.push(Entry { name: name.to_vec(), score: Some(s), id, load_count: 1 });
                Ok(Some(id))
            }
        } else if !secondary {
            let id = Self::next_id(f);
            self.scores.push(Entry { name: name.to_vec(), score: None, id, load_count: 1 });
            Ok(Some(id))
        } else {
            Ok(None)
        }
    }

    /// `SetVolume`.
    pub fn set_volume(h: &mut impl Host, f: &mut ConductorFields, volume: f32) {
        f.volume = volume;
        if f.state == 1 {
            h.set_performance_volume(amplitude(volume));
        }
    }

    /// `SetIntensity`: kept while stopped; `immediate` reapplies an unchanged level.
    pub fn set_intensity(h: &mut impl Host, f: &mut ConductorFields, intensity: u32, immediate: bool) {
        if intensity != f.intensity || immediate {
            f.intensity = intensity;
            if f.state == 1 {
                h.set_groove_level(intensity as u8);
            }
        }
    }

    /// `SetReverb`: on (1) or off, in the style last set; while stopped only the state is kept (for the start).
    pub fn set_reverb(h: &mut impl Host, f: &mut ConductorFields, reverb: u32) {
        f.reverb_state = reverb;
        if f.state == 1 {
            h.set_reverb(reverb == 1, f.reverb_gain, f.reverb_mix, f.reverb_time, f.reverb_hf_ratio);
        }
    }

    /// `SetReverbStyle(gain, hf_ratio, mix, time)`: each song's own style, applied in the reverb's current state.
    pub fn set_reverb_style(h: &mut impl Host, f: &mut ConductorFields, gain: f32, hf_ratio: f32, mix: f32, time: f32) {
        f.reverb_gain = gain;
        f.reverb_hf_ratio = hf_ratio;
        f.reverb_mix = mix;
        f.reverb_time = time;
        let r = f.reverb_state;
        Self::set_reverb(h, f, r)
    }

    /// `InitializeConductor`: [`ConductorError::Music`] when it could not start; a failed reload stops the
    /// reloading (the conductor stays running, the later scores unloaded) and is the result.
    pub fn initialize(&mut self, h: &mut impl Host, f: &mut ConductorFields) -> Result<(), ConductorError> {
        let rate = h.output_rate();
        if rate == 0 || !h.start(rate) {
            return Err(ConductorError::Music);
        }
        f.state = 1;
        f.playing_id = -1;
        let v = f.volume;
        Self::set_volume(h, f, v);
        let i = f.intensity;
        Self::set_intensity(h, f, i, true);
        let r = f.reverb_state;
        Self::set_reverb(h, f, r);
        let mut result = Ok(());
        let mut k = 0;
        while k < self.scores.len() && result.is_ok() {
            let name = self.scores[k].name.clone();
            result = self.load_score(h, f, &name, true).map(|_| ());
            k += 1;
        }
        h.set_music_source(true);
        result
    }

    /// `UninitializeConductor`: off the mixer first, then every score deleted (the names kept), then dmusic.
    pub fn uninitialize(&mut self, h: &mut impl Host, f: &mut ConductorFields) {
        if f.state == 1 {
            h.set_music_source(false);
            for e in &mut self.scores {
                if let Some(s) = e.score.take() {
                    h.delete(s);
                }
            }
            h.release();
            f.playing_id = -1;
            f.state = 0;
        }
    }

    /// `SetConductorState`: starts (non-zero) or stops (0) when it differs. Any other non-zero state starts it again
    /// even while running, as the C++ did (2 while running restarts it).
    pub fn set_state(&mut self, h: &mut impl Host, f: &mut ConductorFields, state: u32) -> Result<(), ConductorError> {
        if state == f.state {
            Ok(())
        } else if state == 0 {
            self.uninitialize(h, f);
            Ok(())
        } else {
            self.initialize(h, f)
        }
    }

    /// `Play`: now.
    pub fn play(&self, h: &mut impl Host, f: &mut ConductorFields, id: i32) -> Result<(), ConductorError> {
        let s = self.score(id);
        match s {
            Some(s) if f.state == 1 => {
                if h.play(Some(s), Timing::Instant) {
                    f.playing_id = id;
                    Ok(())
                } else {
                    Err(ConductorError::Music)
                }
            }
            _ => Ok(()),
        }
    }

    /// `Queue`: at the next measure; a secondary score cannot be queued.
    pub fn queue(&self, h: &mut impl Host, f: &mut ConductorFields, id: i32) -> Result<(), ConductorError> {
        let s = self.score(id);
        match s {
            Some(s) if f.state == 1 => {
                if h.is_secondary(s) {
                    Err(ConductorError::Secondary)
                } else if h.play(Some(s), Timing::Measure) {
                    f.playing_id = id;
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
    pub fn stop(h: &mut impl Host, f: &mut ConductorFields) {
        if f.state == 1 {
            h.stop_all(100);
            f.playing_id = -1;
        }
    }

    /// `TransitionTo(id, command, flags)`: the command's pattern into the score at the next measure, or into
    /// silence when the id has no loaded score (`flags` is the original's composer flags, unused by dmusic).
    pub fn transition_to(
        &self,
        h: &mut impl Host,
        f: &mut ConductorFields,
        id: i32,
        command: u32,
    ) -> Result<(), ConductorError> {
        let s = self.score(id);
        if f.state != 1 {
            return Ok(());
        }
        let pattern = embellishment(command);
        let ok = match s {
            Some(s) => h.play_transition(s, pattern),
            None => h.play(None, Timing::Measure),
        };
        if ok {
            f.playing_id = if s.is_some() { id } else { -1 };
            Ok(())
        } else {
            Err(ConductorError::Music)
        }
    }

    /// `SetChannelGroupCount`: at most 1000, and only while stopped.
    pub fn set_channel_group_count(f: &mut ConductorFields, count: u32) -> Result<(), ConductorError> {
        if f.state == 0 {
            f.channel_group_count = count.min(1000);
            Ok(())
        } else {
            Err(ConductorError::Busy)
        }
    }

    /// `UnloadScore`: one load fewer, the entry and its score gone at the last; busy while it plays.
    pub fn unload_score(&mut self, h: &mut impl Host, f: &ConductorFields, id: i32) -> Result<(), ConductorError> {
        let Some(i) = self.scores.iter().position(|e| e.id == id) else {
            return Err(ConductorError::NotFound);
        };
        if id == -1 {
            Err(ConductorError::NotFound)
        } else if Self::currently_playing(f) == Some(id) {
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
        let mut f = ConductorFields { next_score_id: -2, ..ConductorFields::new() };
        assert_eq!(Conductor::next_id(&mut f), -2);
        assert_eq!(f.next_score_id, 0);
        f.next_score_id = i32::MAX;
        assert_eq!(Conductor::next_id(&mut f), i32::MAX);
        assert_eq!(f.next_score_id, i32::MIN);
    }
}
