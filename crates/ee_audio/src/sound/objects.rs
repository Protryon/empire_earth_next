//! The Sound Engine's small objects whole in Rust: the instance node (`SESMInstanceNode`: pooled, reference counted,
//! held by units, unit classes and effects), the sample (`SESample`: a mixer's wave data with its playing state) and
//! the score (`SEScore`: a dmusic segment). All objects are addressed by safe 1-based `usize` handles (0 = none).

use std::sync::Mutex;

use crate::sound::manager::{NodeFields, NONE};
use crate::sound::mixerobj;
use crate::sound::sys;

/// An instance node: its reference count, free flag and fields.
struct NodeSlot {
    refs: u32,
    free: bool,
    fields: NodeFields,
}

const CLEARED: NodeFields = NodeFields {
    category: NONE,
    sample_id: NONE,
    max_instances: 0,
    instance_id: NONE,
    instance_index: NONE,
    channel: NONE,
    sample: 0,
    volume: 0.0,
    pan: 0.0,
    pitch: 0.0,
};

static NODES: Mutex<Vec<Option<NodeSlot>>> = Mutex::new(Vec::new());
/// The free node handles (the pool's free slots, LIFO).
static POOL: Mutex<Vec<usize>> = Mutex::new(Vec::new());
/// `sSoundNodePoolLock`.
static POOL_LOCK: Mutex<Option<sys::Section>> = Mutex::new(None);

fn nodes() -> std::sync::MutexGuard<'static, Vec<Option<NodeSlot>>> {
    NODES.lock().unwrap_or_else(|e| e.into_inner())
}

fn pool() -> std::sync::MutexGuard<'static, Vec<usize>> {
    POOL.lock().unwrap_or_else(|e| e.into_inner())
}

fn pool_lock() -> Option<sys::Section> {
    POOL_LOCK.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// `f` under the pool's lock (when there is one).
fn with_pool_lock<R>(f: impl FnOnce() -> R) -> R {
    match pool_lock() {
        Some(lock) => sys::locked(&lock, f),
        None => f(),
    }
}

/// `CreateSoundPoolLock`: a new section (a previous one is dropped without its `DestroyCriticalSection`, as the
/// original left it).
pub(crate) fn create_pool_lock() {
    *POOL_LOCK.lock().unwrap_or_else(|e| e.into_inner()) = Some(sys::section_new());
}

/// `GetNewSoundInstance`: a cleared node with one reference, taken under the pool's lock.
pub(crate) fn node_new() -> usize {
    with_pool_lock(|| {
        if let Some(h) = pool().pop() {
            let mut tbl = nodes();
            if let Some(Some(slot)) = tbl.get_mut(h - 1) {
                slot.fields = CLEARED;
                slot.free = false;
                slot.refs = 1;
                return h;
            }
        }
        let mut tbl = nodes();
        let slot = NodeSlot { refs: 1, free: false, fields: CLEARED };
        if let Some(i) = tbl.iter().position(Option::is_none) {
            tbl[i] = Some(slot);
            i + 1
        } else {
            tbl.push(Some(slot));
            tbl.len()
        }
    })
}

pub(crate) fn node_fields(n: usize) -> NodeFields {
    nodes().get(n.wrapping_sub(1)).and_then(|s| s.as_ref()).map_or(CLEARED, |s| s.fields)
}

pub(crate) fn node_set_fields(n: usize, fields: NodeFields) {
    if let Some(Some(slot)) = nodes().get_mut(n.wrapping_sub(1)) {
        slot.fields = fields;
    }
}

/// `SESMInstanceNode::Reference`.
pub fn ee_sound_node_reference(node: usize) {
    if let Some(Some(slot)) = nodes().get_mut(node.wrapping_sub(1)) {
        slot.refs = slot.refs.wrapping_add(1);
    }
}

/// `SESMInstanceNode::Dereference`: the last reference returns the node to the pool (under the pool's lock).
pub fn ee_sound_node_dereference(node: usize) {
    let returned = {
        let mut tbl = nodes();
        let Some(Some(slot)) = tbl.get_mut(node.wrapping_sub(1)) else {
            return;
        };
        if slot.refs > 1 {
            slot.refs -= 1;
            false
        } else {
            slot.refs = 0;
            slot.free = true;
            true
        }
    };
    if returned {
        with_pool_lock(|| pool().push(node));
    }
}

/// `SESoundManager::CleanupMemoryPoolAndDestroyCriticalSections`: once; frees the free nodes and the pool's lock.
pub fn ee_sound_pool_cleanup() {
    let Some(lock) = pool_lock() else {
        return;
    };
    sys::locked(&lock, || {
        let freed = std::mem::take(&mut *pool());
        let mut tbl = nodes();
        for h in freed {
            if let Some(slot) = tbl.get_mut(h.wrapping_sub(1)) {
                *slot = None;
            }
        }
    });
    sys::section_free(&lock);
    *POOL_LOCK.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// A sample: the mixer it was made for, its wave data (the mixer's) and its playing state.
#[derive(Clone)]
pub struct EeSoundSample {
    /// NUL-terminated.
    filename: Vec<u8>,
    data: usize,
    pub(crate) mixer: Option<mixerobj::MixerId>,
    pan: f32,
    pitch: f32,
    volume: f32,
    /// `NONE`: not on a channel.
    mixer_channel: u32,
    length_bytes: u32,
    length_samples: u32,
    bits: u32,
    rate: u32,
    looping: bool,
}

static SAMPLES: Mutex<Vec<Option<EeSoundSample>>> = Mutex::new(Vec::new());

fn samples() -> std::sync::MutexGuard<'static, Vec<Option<EeSoundSample>>> {
    SAMPLES.lock().unwrap_or_else(|e| e.into_inner())
}

fn sample_alloc(s: EeSoundSample) -> usize {
    let mut tbl = samples();
    if let Some(i) = tbl.iter().position(Option::is_none) {
        tbl[i] = Some(s);
        i + 1
    } else {
        tbl.push(Some(s));
        tbl.len()
    }
}

fn with_sample<R>(s: usize, default: R, f: impl FnOnce(&EeSoundSample) -> R) -> R {
    samples().get(s.wrapping_sub(1)).and_then(|o| o.as_ref()).map_or(default, f)
}

fn with_sample_mut<R>(s: usize, default: R, f: impl FnOnce(&mut EeSoundSample) -> R) -> R {
    samples().get_mut(s.wrapping_sub(1)).and_then(|o| o.as_mut()).map_or(default, f)
}

/// `new SESample`: full volume, centred, normal pitch, no channel, for the active mixer.
pub(crate) fn sample_new() -> usize {
    sample_alloc(EeSoundSample {
        filename: vec![0],
        data: 0,
        mixer: mixerobj::active(),
        pan: 0.0,
        pitch: 1.0,
        volume: 1.0,
        mixer_channel: NONE,
        length_bytes: 0,
        length_samples: 0,
        bits: 0,
        rate: 0,
        looping: false,
    })
}

/// `delete sample`: the mixer deletes its wave data first (0: nothing).
pub(crate) fn sample_delete(s: usize) {
    if s == 0 {
        return;
    }
    let mixer = with_sample(s, None, |obj| obj.mixer);
    mixerobj::delete_wave_data(mixer, s);
    if let Some(slot) = samples().get_mut(s.wrapping_sub(1)) {
        *slot = None;
    }
}

/// The copy constructor (`SPIMDuplicateSample`'s `new SESample(*inSample)`): the state without the wave data and
/// the channel.
pub fn ee_sound_sample_duplicate(s: usize) -> usize {
    let Some(copy) = with_sample(s, None, |obj| {
        Some(EeSoundSample {
            filename: obj.filename.clone(),
            data: 0,
            mixer: obj.mixer,
            pan: obj.pan,
            pitch: obj.pitch,
            volume: obj.volume,
            mixer_channel: NONE,
            length_bytes: obj.length_bytes,
            length_samples: obj.length_samples,
            bits: obj.bits,
            rate: obj.rate,
            looping: obj.looping,
        })
    }) else {
        return 0;
    };
    sample_alloc(copy)
}

pub fn ee_sound_sample_data(s: usize) -> usize {
    with_sample(s, 0, |o| o.data)
}
pub fn ee_sound_sample_is_looping(s: usize) -> bool {
    with_sample(s, false, |o| o.looping)
}
pub fn ee_sound_sample_length_in_bytes(s: usize) -> u32 {
    with_sample(s, 0, |o| o.length_bytes)
}
pub fn ee_sound_sample_length_in_samples(s: usize) -> u32 {
    with_sample(s, 0, |o| o.length_samples)
}
pub fn ee_sound_sample_mixer_channel(s: usize) -> u32 {
    with_sample(s, NONE, |o| o.mixer_channel)
}
pub fn ee_sound_sample_pan(s: usize) -> f32 {
    with_sample(s, 0.0, |o| o.pan)
}
pub fn ee_sound_sample_pitch(s: usize) -> f32 {
    with_sample(s, 0.0, |o| o.pitch)
}
pub fn ee_sound_sample_bits(s: usize) -> u32 {
    with_sample(s, 0, |o| o.bits)
}
pub fn ee_sound_sample_rate(s: usize) -> u32 {
    with_sample(s, 0, |o| o.rate)
}
pub fn ee_sound_sample_volume(s: usize) -> f32 {
    with_sample(s, 0.0, |o| o.volume)
}
pub fn ee_sound_sample_set_data(s: usize, v: usize) {
    with_sample_mut(s, (), |o| o.data = v);
}
pub fn ee_sound_sample_set_length_in_bytes(s: usize, v: u32) {
    with_sample_mut(s, (), |o| o.length_bytes = v);
}
pub fn ee_sound_sample_set_length_in_samples(s: usize, v: u32) {
    with_sample_mut(s, (), |o| o.length_samples = v);
}
pub fn ee_sound_sample_set_mixer_channel(s: usize, v: u32) {
    with_sample_mut(s, (), |o| o.mixer_channel = v);
}
pub fn ee_sound_sample_set_bits(s: usize, v: u32) {
    with_sample_mut(s, (), |o| o.bits = v);
}
pub fn ee_sound_sample_set_rate(s: usize, v: u32) {
    with_sample_mut(s, (), |o| o.rate = v);
}
pub fn ee_sound_sample_set_the_is_looping(s: usize, v: bool) {
    with_sample_mut(s, (), |o| o.looping = v);
}
pub fn ee_sound_sample_set_the_pan(s: usize, v: f32) {
    with_sample_mut(s, (), |o| o.pan = v);
}
pub fn ee_sound_sample_set_the_pitch(s: usize, v: f32) {
    with_sample_mut(s, (), |o| o.pitch = v);
}
pub fn ee_sound_sample_set_the_volume(s: usize, v: f32) {
    with_sample_mut(s, (), |o| o.volume = v);
}

pub fn ee_sound_sample_filename(s: usize) -> Vec<u8> {
    with_sample(s, vec![0], |o| o.filename.clone())
}

pub fn ee_sound_sample_set_filename(s: usize, name: &[u8]) {
    let mut v = name.to_vec();
    if v.last() != Some(&0) {
        v.push(0);
    }
    with_sample_mut(s, (), |o| o.filename = v);
}

pub(crate) fn sample_mixer(s: usize) -> Option<mixerobj::MixerId> {
    with_sample(s, None, |o| o.mixer)
}

/// Through the sample's mixer: `SetIsLooping` (`SPIMSetSampleLooping`).
pub fn ee_sound_sample_set_is_looping(s: usize, looping: bool) {
    mixerobj::spim(sample_mixer(s)).set_sample_looping.expect("SPIMSetSampleLooping")(s, looping)
}

/// `SetVolume`, `SetPan`, `SetPitch` through the sample's mixer: the mixer's result.
pub fn ee_sound_sample_set_volume(s: usize, v: f32) -> i32 {
    mixerobj::spim(sample_mixer(s)).set_sample_volume.expect("SPIMSetSampleVolume")(s, v)
}
pub fn ee_sound_sample_set_pan(s: usize, v: f32) -> i32 {
    mixerobj::spim(sample_mixer(s)).set_sample_pan.expect("SPIMSetSamplePan")(s, v)
}
pub fn ee_sound_sample_set_pitch(s: usize, v: f32) -> i32 {
    mixerobj::spim(sample_mixer(s)).set_sample_pitch.expect("SPIMSetSamplePitch")(s, v)
}
/// `LoadWaveData(spec)` (`SPIMLoadWaveData`).
pub fn ee_sound_sample_load_wave_data(s: usize, spec: &crate::sound::manager::FileSpec) -> i32 {
    mixerobj::spim(sample_mixer(s)).load_wave_data.expect("SPIMLoadWaveData")(spec, s)
}

// The plug-in's safe view of a sample (`mixer::ffi`'s `PlatHost`).
#[cfg_attr(test, allow(dead_code))]
pub(crate) mod mixer_host {
    use super::*;

    pub fn mixer_channel(s: usize) -> u32 {
        ee_sound_sample_mixer_channel(s)
    }
    pub fn set_mixer_channel(s: usize, channel: u32) {
        ee_sound_sample_set_mixer_channel(s, channel);
    }
    pub fn data(s: usize) -> usize {
        ee_sound_sample_data(s)
    }
    pub fn set_data(s: usize, data: usize) {
        ee_sound_sample_set_data(s, data);
    }
    pub fn is_looping(s: usize) -> bool {
        ee_sound_sample_is_looping(s)
    }
    pub fn pan(s: usize) -> f32 {
        ee_sound_sample_pan(s)
    }
    pub fn pitch(s: usize) -> f32 {
        ee_sound_sample_pitch(s)
    }
    pub fn volume(s: usize) -> f32 {
        ee_sound_sample_volume(s)
    }
    pub fn set_is_looping(s: usize, looping: bool) {
        ee_sound_sample_set_the_is_looping(s, looping);
    }
    pub fn set_pan(s: usize, v: f32) {
        ee_sound_sample_set_the_pan(s, v);
    }
    pub fn set_pitch(s: usize, v: f32) {
        ee_sound_sample_set_the_pitch(s, v);
    }
    pub fn set_volume(s: usize, v: f32) {
        ee_sound_sample_set_the_volume(s, v);
    }
    pub fn duplicate(s: usize) -> usize {
        ee_sound_sample_duplicate(s)
    }
    pub fn set_wave_meta(
        s: usize,
        filename: &[u8],
        data: usize,
        length_in_bytes: u32,
        bits: u32,
        length_in_samples: u32,
        rate: u32,
    ) {
        with_sample_mut(s, (), |obj| {
            obj.filename.clear();
            obj.filename.extend_from_slice(filename);
            obj.filename.push(0);
            obj.data = data;
            obj.length_bytes = length_in_bytes;
            obj.bits = bits;
            obj.length_samples = length_in_samples;
            obj.rate = rate;
        });
    }
}

/// A score: one dmusic segment (one reference, released with the score).
pub struct EeSoundScore {
    pub(crate) segment: usize,
    pub(crate) secondary: bool,
}

static SCORES: Mutex<Vec<Option<EeSoundScore>>> = Mutex::new(Vec::new());

fn scores() -> std::sync::MutexGuard<'static, Vec<Option<EeSoundScore>>> {
    SCORES.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn score_new(segment: usize, secondary: bool) -> usize {
    let mut tbl = scores();
    let s = EeSoundScore { segment, secondary };
    if let Some(i) = tbl.iter().position(Option::is_none) {
        tbl[i] = Some(s);
        i + 1
    } else {
        tbl.push(Some(s));
        tbl.len()
    }
}

/// `delete score`: releases its segment.
pub(crate) fn score_delete(s: usize) {
    let seg = scores().get_mut(s.wrapping_sub(1)).and_then(Option::take).map(|o| o.segment);
    if let Some(seg) = seg {
        sys::dm_segment_release(seg);
    }
}

pub(crate) fn score_segment(s: usize) -> usize {
    scores().get(s.wrapping_sub(1)).and_then(|o| o.as_ref()).map_or(0, |o| o.segment)
}

/// `SEScore::GetIsSecondaryScore`.
pub fn ee_sound_score_is_secondary(s: usize) -> bool {
    scores().get(s.wrapping_sub(1)).and_then(|o| o.as_ref()).is_some_and(|o| o.secondary)
}

/// `SEScore::GetRepeatCount`.
pub fn ee_sound_score_repeat_count(s: usize) -> u32 {
    sys::dm_segment_get_repeats(score_segment(s))
}

/// `SEScore::SetRepeatCount` (the game loops a score with a large count).
pub fn ee_sound_score_set_repeat_count(s: usize, count: u32) {
    sys::dm_segment_set_repeats(score_segment(s), count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duplicate_keeps_the_state_but_not_the_wave_or_channel() {
        let s = sample_alloc(EeSoundSample {
            filename: b"x.wav\0".to_vec(),
            data: 8,
            mixer: None,
            pan: 0.5,
            pitch: 2.0,
            volume: 0.25,
            mixer_channel: 3,
            length_bytes: 10,
            length_samples: 5,
            bits: 8,
            rate: 22050,
            looping: true,
        });
        let d = ee_sound_sample_duplicate(s);
        assert_eq!(ee_sound_sample_data(d), 0);
        assert_eq!(ee_sound_sample_mixer_channel(d), NONE);
        assert_eq!(ee_sound_sample_filename(d), b"x.wav\0");
        assert_eq!((ee_sound_sample_pan(d), ee_sound_sample_pitch(d), ee_sound_sample_volume(d)), (0.5, 2.0, 0.25));
        assert_eq!(
            (
                ee_sound_sample_length_in_bytes(d),
                ee_sound_sample_length_in_samples(d),
                ee_sound_sample_bits(d),
                ee_sound_sample_rate(d),
            ),
            (10, 5, 8, 22050)
        );
        assert!(ee_sound_sample_is_looping(d));
        let mut tbl = samples();
        tbl[d - 1] = None;
        tbl[s - 1] = None;
    }
}
