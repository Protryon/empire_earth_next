//! The music engine as the Sound Engine's conductor holds it: a [`Loader`] of the music folder's files, the
//! [`ScoreSegment`]s it loads and the [`Performance`] that plays them. Each is owned by its holder and goes with it.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use parking_lot::Mutex;

use super::files::Segment;
use super::loader::{self, Resolve};
use super::perf;
use super::synth::Synth;

/// The conductor's timing of a transition: at the next measure (`DmTiming_MEASURE`).
pub const TIMING_MEASURE: i32 = perf::TIMING_MEASURE;

/// A music file loader: the segments, with their styles and instrument collections.
pub struct Loader(loader::Loader);

impl Loader {
    /// A loader reading through `resolve` (always one here: only the golden's fake refuses).
    pub fn new(resolve: Resolve) -> Option<Loader> {
        let loader = loader::Loader::default();
        loader.add_resolver(resolve);
        Some(Loader(loader))
    }

    /// The segment file `name` (None: missing or corrupt).
    pub fn segment(&self, name: &str) -> Option<ScoreSegment> {
        self.0.segment(name).ok().map(ScoreSegment)
    }

    pub fn release(self) {}
}

/// A loaded segment: a score's music.
#[derive(Clone, Debug)]
pub struct ScoreSegment(Arc<Segment>);

impl PartialEq for ScoreSegment {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl ScoreSegment {
    pub fn repeats(&self) -> u32 {
        self.0.repeats()
    }

    pub fn set_repeats(&self, repeats: u32) {
        self.0.repeats.store(repeats, Ordering::SeqCst);
    }

    /// The score is gone. The music goes once nothing plays it.
    pub fn release(self) {}
}

/// A performance: what plays the segments into the mixer's music source. Its clones are the same performance: the
/// conductor's, and the one the device's thread renders.
#[derive(Clone)]
pub struct Performance(Arc<Mutex<perf::Performance<Synth>>>);

impl Performance {
    /// A performance rendering at `rate` (0: 44.1 kHz; always one here: only the golden's fake refuses).
    pub fn new(rate: u32) -> Option<Performance> {
        let rate = if rate == 0 { 44100 } else { rate };
        Some(Performance(Arc::new(Mutex::new(perf::Performance::new(rate, Synth::new(rate))))))
    }

    pub fn release(self) {}

    /// Plays `segment` (none: stops) at `timing`: whether it will.
    pub fn play_segment(&self, segment: Option<&ScoreSegment>, timing: i32) -> bool {
        self.0.lock().play_segment(segment.map(|s| Arc::clone(&s.0)), timing)
    }

    /// Plays the embellishment's pattern into `segment`: whether it will.
    pub fn play_transition(&self, segment: &ScoreSegment, embellishment: i32, timing: i32) -> bool {
        self.0.lock().play_transition(Arc::clone(&segment.0), embellishment, timing)
    }

    pub fn set_volume(&self, volume: f32) {
        self.0.lock().set_volume(volume);
    }

    pub fn set_groove_level(&self, level: u8) {
        self.0.lock().set_groove_level(level);
    }

    pub fn stop(&self, lookahead_ms: u32) {
        self.0.lock().stop(lookahead_ms);
    }

    pub fn set_reverb(&self, enabled: bool, gain: f32, mix: f32, time: f32, hf_ratio: f32) {
        self.0.lock().set_reverb(enabled, gain, mix, time, hf_ratio);
    }

    /// The next interleaved stereo frames.
    pub fn render(&self, frames: &mut [f32]) {
        self.0.lock().render(frames);
    }
}

/// The general MIDI set built into the program.
pub fn general_midi_set() -> &'static [u8] {
    super::GENERAL_MIDI
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_performance_without_instruments_is_silent() {
        let loader = Loader::new(Box::new(|_| None)).unwrap();
        assert!(loader.segment("x.sgt").is_none());
        let performance = Performance::new(48000).unwrap();
        assert!(performance.play_segment(None, TIMING_MEASURE), "a stop at the next measure");
        performance.set_reverb(true, 0.0, -10.0, 1000.0, 0.001);
        performance.stop(200);
        let mut frames = [1f32; 64];
        performance.clone().render(&mut frames);
        assert!(frames.iter().all(|&v| v == 0.0), "no instruments: silence");
        performance.release();
        loader.release();
        let set = general_midi_set();
        assert_eq!(&set[..4], b"RIFF");
        assert_eq!(set.len(), crate::dmusic::GENERAL_MIDI.len());
    }

    #[test]
    fn a_segment_is_equal_to_its_clones_only() {
        let (a, b) = (ScoreSegment(Arc::default()), ScoreSegment(Arc::default()));
        assert!(a == a.clone() && a != b);
        a.set_repeats(7);
        assert_eq!((a.clone().repeats(), b.repeats()), (7, 0));
    }
}
