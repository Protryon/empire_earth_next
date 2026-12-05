//! Safe handle-table seam between the Sound Engine's conductor and the DirectMusic engine (`dmusic`).

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use super::files::Segment;
use super::loader::{Loader, Resolve};
use super::perf::Performance;
use super::synth::Synth;

/// `DmResult` codes.
pub const SUCCESS: i32 = 0;
pub const INVALID_ARGUMENT: i32 = 1;
pub const NOT_FOUND: i32 = 2;
pub const FILE_CORRUPT: i32 = 3;

/// `DmRender_FLOAT | DmRender_STEREO`, the only format the conductor asks for.
pub const RENDER_FLOAT_STEREO: i32 = 2 | 4;

type Perf = Mutex<Performance<Synth>>;

static LOADERS: Mutex<Vec<Option<Arc<Loader>>>> = Mutex::new(Vec::new());
static SEGMENTS: Mutex<Vec<Option<Arc<Segment>>>> = Mutex::new(Vec::new());
static PERFS: Mutex<Vec<Option<Arc<Perf>>>> = Mutex::new(Vec::new());

fn alloc<T>(table: &Mutex<Vec<Option<Arc<T>>>>, item: Arc<T>) -> usize {
    let mut t = table.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = t.iter().position(Option::is_none) {
        t[i] = Some(item);
        i + 1
    } else {
        t.push(Some(item));
        t.len()
    }
}

fn get<T>(table: &Mutex<Vec<Option<Arc<T>>>>, handle: usize) -> Option<Arc<T>> {
    let idx = handle.checked_sub(1)?;
    table.lock().unwrap_or_else(|e| e.into_inner()).get(idx).and_then(|s| s.clone())
}

fn free<T>(table: &Mutex<Vec<Option<Arc<T>>>>, handle: usize) {
    if let Some(idx) = handle.checked_sub(1) {
        if let Some(slot) = table.lock().unwrap_or_else(|e| e.into_inner()).get_mut(idx) {
            *slot = None;
        }
    }
}

pub fn dm_loader_create(out: &mut usize, _options: i32) -> i32 {
    *out = alloc(&LOADERS, Arc::new(Loader::default()));
    SUCCESS
}

pub fn dm_loader_release(loader: usize) {
    free(&LOADERS, loader);
}

pub fn dm_loader_add_resolver(loader: usize, resolve: Resolve) -> i32 {
    let Some(l) = get(&LOADERS, loader) else {
        return INVALID_ARGUMENT;
    };
    l.add_resolver(resolve);
    SUCCESS
}

pub fn dm_loader_get_segment(loader: usize, name: &str, out: &mut usize) -> i32 {
    let Some(l) = get(&LOADERS, loader) else {
        return INVALID_ARGUMENT;
    };
    match l.segment(name) {
        Ok(s) => {
            *out = alloc(&SEGMENTS, s);
            SUCCESS
        }
        Err(super::loader::Error::NotFound) => NOT_FOUND,
        Err(super::loader::Error::FileCorrupt) => FILE_CORRUPT,
        Err(super::loader::Error::InvalidArgument) => INVALID_ARGUMENT,
    }
}

pub fn dm_segment_release(s: usize) {
    free(&SEGMENTS, s);
}

pub fn dm_segment_get_repeats(s: usize) -> u32 {
    get(&SEGMENTS, s).map_or(0, |seg| seg.repeats())
}

pub fn dm_segment_set_repeats(s: usize, repeats: u32) {
    if let Some(seg) = get(&SEGMENTS, s) {
        seg.repeats.store(repeats, Ordering::SeqCst);
    }
}

pub fn dm_performance_create(out: &mut usize, rate: u32) -> i32 {
    let rate = if rate == 0 { 44100 } else { rate };
    let p = Arc::new(Mutex::new(Performance::new(rate, Synth::new(rate))));
    *out = alloc(&PERFS, p);
    SUCCESS
}

pub fn dm_performance_release(p: usize) {
    free(&PERFS, p);
}

fn with_perf<R>(p: usize, f: impl FnOnce(&mut Performance<Synth>) -> R) -> Option<R> {
    let perf = get(&PERFS, p)?;
    let mut guard = perf.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut guard))
}

pub fn dm_performance_play_segment(p: usize, s: usize, timing: i32) -> i32 {
    let seg = get(&SEGMENTS, s);
    match with_perf(p, |perf| perf.play_segment(seg, timing)) {
        Some(true) => SUCCESS,
        _ => INVALID_ARGUMENT,
    }
}

pub fn dm_performance_play_transition(p: usize, s: usize, embellishment: i32, timing: i32) -> i32 {
    let Some(seg) = get(&SEGMENTS, s) else {
        return INVALID_ARGUMENT;
    };
    match with_perf(p, |perf| perf.play_transition(seg, embellishment, timing)) {
        Some(true) => SUCCESS,
        _ => INVALID_ARGUMENT,
    }
}

pub fn dm_performance_set_volume(p: usize, volume: f32) {
    with_perf(p, |perf| perf.set_volume(volume));
}

pub fn dm_performance_set_groove_level(p: usize, level: u8) {
    with_perf(p, |perf| perf.set_groove_level(level));
}

pub fn dm_performance_stop(p: usize, lookahead_ms: u32) {
    with_perf(p, |perf| perf.stop(lookahead_ms));
}

pub fn dm_performance_set_reverb(p: usize, enabled: bool, gain: f32, mix: f32, time: f32, hf: f32) {
    with_perf(p, |perf| perf.set_reverb(enabled, gain, mix, time, hf));
}

/// `out.len()` samples (2 a frame) of interleaved float stereo; odd counts are refused.
pub fn dm_performance_render_pcm(p: usize, out: &mut [f32], options: i32) -> i32 {
    if options != RENDER_FLOAT_STEREO || !out.len().is_multiple_of(2) {
        return INVALID_ARGUMENT;
    }
    match with_perf(p, |perf| perf.render(out)) {
        Some(()) => SUCCESS,
        None => INVALID_ARGUMENT,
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
    fn handles_and_results() {
        let mut l = 0;
        assert_eq!(dm_loader_create(&mut l, 1), SUCCESS);
        assert_eq!(dm_loader_add_resolver(l, Box::new(|_| None)), SUCCESS);
        let mut s = 0;
        assert_eq!(dm_loader_get_segment(l, "x.sgt", &mut s), NOT_FOUND);
        let mut p = 0;
        assert_eq!(dm_performance_create(&mut p, 48000), SUCCESS);
        assert_eq!(dm_performance_play_segment(p, 0, 4), SUCCESS, "a stop at the next measure");
        assert_eq!(dm_performance_play_transition(p, 0, 1, 4), INVALID_ARGUMENT);
        let mut buf = [1f32; 64];
        assert_eq!(dm_performance_render_pcm(p, &mut buf, RENDER_FLOAT_STEREO), SUCCESS);
        assert!(buf.iter().all(|&v| v == 0.0), "no instruments: silence");
        assert_eq!(dm_performance_render_pcm(p, &mut buf[..63], RENDER_FLOAT_STEREO), INVALID_ARGUMENT);
        dm_performance_set_reverb(p, true, 0.0, -10.0, 1000.0, 0.001);
        dm_performance_stop(p, 200);
        dm_performance_release(p);
        dm_loader_release(l);
        let set = general_midi_set();
        assert_eq!(&set[..4], b"RIFF");
        assert_eq!(set.len(), crate::dmusic::GENERAL_MIDI.len());
    }
}
