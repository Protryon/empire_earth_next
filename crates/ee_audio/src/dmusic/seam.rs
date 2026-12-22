//! Typed handles between the Sound Engine's conductor and the DirectMusic engine (`dmusic`).

use std::num::NonZeroUsize;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use super::files::Segment;
use super::loader::{Loader, Resolve};
use super::perf::Performance;
use super::synth::Synth;

/// Why a music engine call failed (`DmResult`'s failures).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DmError {
    InvalidArgument,
    NotFound,
    FileCorrupt,
}

/// The conductor's timing of a transition: at the next measure (`DmTiming_MEASURE`).
pub const TIMING_MEASURE: i32 = 4;

macro_rules! handle {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub struct $name(NonZeroUsize);

        impl $name {
            /// The handle as a number (never 0), for an atomic slot.
            pub fn raw(self) -> usize {
                self.0.get()
            }
            /// The handle a [`Self::raw`] number was (none for 0).
            pub fn from_raw(raw: usize) -> Option<Self> {
                NonZeroUsize::new(raw).map(Self)
            }
            /// Its slot in a table of the kind (handles count from 1).
            pub fn index(self) -> usize {
                self.0.get() - 1
            }
            /// The handle of a table's slot `index`.
            pub fn of_index(index: usize) -> Self {
                Self(NonZeroUsize::MIN.saturating_add(index))
            }
        }
    };
}

handle!(
    /// A music file loader.
    LoaderId
);
handle!(
    /// A loaded segment (a score's music).
    SegmentId
);
handle!(
    /// A performance: what plays the segments into the mixer's music source.
    PerformanceId
);

type Perf = Mutex<Performance<Synth>>;

static LOADERS: Mutex<Vec<Option<Arc<Loader>>>> = Mutex::new(Vec::new());
static SEGMENTS: Mutex<Vec<Option<Arc<Segment>>>> = Mutex::new(Vec::new());
static PERFS: Mutex<Vec<Option<Arc<Perf>>>> = Mutex::new(Vec::new());

fn alloc<T>(table: &Mutex<Vec<Option<Arc<T>>>>, item: Arc<T>) -> usize {
    let mut t = table.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = t.iter().position(Option::is_none) {
        t[i] = Some(item);
        i
    } else {
        t.push(Some(item));
        t.len() - 1
    }
}

fn get<T>(table: &Mutex<Vec<Option<Arc<T>>>>, index: usize) -> Option<Arc<T>> {
    table.lock().unwrap_or_else(|e| e.into_inner()).get(index).and_then(|s| s.clone())
}

fn free<T>(table: &Mutex<Vec<Option<Arc<T>>>>, index: usize) {
    if let Some(slot) = table.lock().unwrap_or_else(|e| e.into_inner()).get_mut(index) {
        *slot = None;
    }
}

/// A loader (`options` as dmusic's, unused).
pub fn dm_loader_create(_options: i32) -> Result<LoaderId, DmError> {
    Ok(LoaderId::of_index(alloc(&LOADERS, Arc::new(Loader::default()))))
}

pub fn dm_loader_release(loader: Option<LoaderId>) {
    if let Some(l) = loader {
        free(&LOADERS, l.index());
    }
}

pub fn dm_loader_add_resolver(loader: LoaderId, resolve: Resolve) -> Result<(), DmError> {
    let l = get(&LOADERS, loader.index()).ok_or(DmError::InvalidArgument)?;
    l.add_resolver(resolve);
    Ok(())
}

pub fn dm_loader_get_segment(loader: LoaderId, name: &str) -> Result<SegmentId, DmError> {
    let l = get(&LOADERS, loader.index()).ok_or(DmError::InvalidArgument)?;
    match l.segment(name) {
        Ok(s) => Ok(SegmentId::of_index(alloc(&SEGMENTS, s))),
        Err(super::loader::Error::NotFound) => Err(DmError::NotFound),
        Err(super::loader::Error::FileCorrupt) => Err(DmError::FileCorrupt),
        Err(super::loader::Error::InvalidArgument) => Err(DmError::InvalidArgument),
    }
}

pub fn dm_segment_release(s: SegmentId) {
    free(&SEGMENTS, s.index());
}

pub fn dm_segment_get_repeats(s: SegmentId) -> u32 {
    get(&SEGMENTS, s.index()).map_or(0, |seg| seg.repeats())
}

pub fn dm_segment_set_repeats(s: SegmentId, repeats: u32) {
    if let Some(seg) = get(&SEGMENTS, s.index()) {
        seg.repeats.store(repeats, Ordering::SeqCst);
    }
}

/// A performance rendering at `rate` (0: 44.1 kHz).
pub fn dm_performance_create(rate: u32) -> Result<PerformanceId, DmError> {
    let rate = if rate == 0 { 44100 } else { rate };
    let p = Arc::new(Mutex::new(Performance::new(rate, Synth::new(rate))));
    Ok(PerformanceId::of_index(alloc(&PERFS, p)))
}

pub fn dm_performance_release(p: Option<PerformanceId>) {
    if let Some(p) = p {
        free(&PERFS, p.index());
    }
}

fn with_perf<R>(p: Option<PerformanceId>, f: impl FnOnce(&mut Performance<Synth>) -> R) -> Option<R> {
    let perf = get(&PERFS, p?.index())?;
    let mut guard = perf.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut guard))
}

/// Plays `s` (none: stops) at `timing`.
pub fn dm_performance_play_segment(p: Option<PerformanceId>, s: Option<SegmentId>, timing: i32) -> Result<(), DmError> {
    let seg = s.and_then(|s| get(&SEGMENTS, s.index()));
    match with_perf(p, |perf| perf.play_segment(seg, timing)) {
        Some(true) => Ok(()),
        _ => Err(DmError::InvalidArgument),
    }
}

pub fn dm_performance_play_transition(
    p: Option<PerformanceId>,
    s: Option<SegmentId>,
    embellishment: i32,
    timing: i32,
) -> Result<(), DmError> {
    let seg = s.and_then(|s| get(&SEGMENTS, s.index())).ok_or(DmError::InvalidArgument)?;
    match with_perf(p, |perf| perf.play_transition(seg, embellishment, timing)) {
        Some(true) => Ok(()),
        _ => Err(DmError::InvalidArgument),
    }
}

pub fn dm_performance_set_volume(p: Option<PerformanceId>, volume: f32) {
    with_perf(p, |perf| perf.set_volume(volume));
}

pub fn dm_performance_set_groove_level(p: Option<PerformanceId>, level: u8) {
    with_perf(p, |perf| perf.set_groove_level(level));
}

pub fn dm_performance_stop(p: Option<PerformanceId>, lookahead_ms: u32) {
    with_perf(p, |perf| perf.stop(lookahead_ms));
}

pub fn dm_performance_set_reverb(p: Option<PerformanceId>, enabled: bool, gain: f32, mix: f32, time: f32, hf: f32) {
    with_perf(p, |perf| perf.set_reverb(enabled, gain, mix, time, hf));
}

/// `out.len()` samples (2 a frame) of interleaved float stereo; odd counts are refused.
pub fn dm_performance_render_pcm(p: PerformanceId, out: &mut [f32]) -> Result<(), DmError> {
    if !out.len().is_multiple_of(2) {
        return Err(DmError::InvalidArgument);
    }
    with_perf(Some(p), |perf| perf.render(out)).ok_or(DmError::InvalidArgument)
}

/// The general MIDI set built into the program.
pub fn general_midi_set() -> &'static [u8] {
    super::GENERAL_MIDI
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_and_results() {
        let l = dm_loader_create(1).unwrap();
        assert_eq!(dm_loader_add_resolver(l, Box::new(|_| None)), Ok(()));
        assert_eq!(dm_loader_get_segment(l, "x.sgt"), Err(DmError::NotFound));
        let perf = dm_performance_create(48000).unwrap();
        let p = Some(perf);
        assert_eq!(dm_performance_play_segment(p, None, 4), Ok(()), "a stop at the next measure");
        assert_eq!(dm_performance_play_transition(p, None, 1, 4), Err(DmError::InvalidArgument));
        let mut buf = [1f32; 64];
        assert_eq!(dm_performance_render_pcm(perf, &mut buf), Ok(()));
        assert!(buf.iter().all(|&v| v == 0.0), "no instruments: silence");
        assert_eq!(dm_performance_render_pcm(perf, &mut buf[..63]), Err(DmError::InvalidArgument));
        dm_performance_set_reverb(p, true, 0.0, -10.0, 1000.0, 0.001);
        dm_performance_stop(p, 200);
        dm_performance_release(p);
        dm_loader_release(Some(l));
        let set = general_midi_set();
        assert_eq!(&set[..4], b"RIFF");
        assert_eq!(set.len(), crate::dmusic::GENERAL_MIDI.len());
    }
}
