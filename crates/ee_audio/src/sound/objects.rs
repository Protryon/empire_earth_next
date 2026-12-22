//! The Sound Engine's small objects whole in Rust: the instance node (`SESMInstanceNode`: pooled, reference counted,
//! held by units, unit classes and effects), the sample (`SESample`: a mixer's wave data with its playing state) and
//! the score (`SEScore`: a dmusic segment). They are [`Node`], [`Sample`] and [`Score`] handles (1-based, never 0);
//! the calls are methods on the handles, and a handle whose object is gone reads as `None` and changes nothing.
//! Nodes held by game records as raw values are reached through [`node_reference`] and [`node_dereference`].

use std::sync::{Arc, Mutex};

use crate::mixer::SampleData;
use crate::sound::conductor::Score;
use crate::sound::manager::{Node, NodeFields, Sample, NONE};
use crate::sound::mixerobj;
use crate::sound::sys;

/// An instance node: its reference count, free flag and fields.
struct NodeSlot {
    refs: u32,
    free: bool,
    fields: NodeFields,
}

/// A new node's fields (and a missing node's, for the manager's bookkeeping).
pub(crate) const CLEARED: NodeFields = NodeFields {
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
static POOL_LOCK: Mutex<Option<Arc<sys::Section>>> = Mutex::new(None);

fn nodes() -> std::sync::MutexGuard<'static, Vec<Option<NodeSlot>>> {
    NODES.lock().unwrap_or_else(|e| e.into_inner())
}

fn pool() -> std::sync::MutexGuard<'static, Vec<usize>> {
    POOL.lock().unwrap_or_else(|e| e.into_inner())
}

fn pool_lock() -> Option<Arc<sys::Section>> {
    POOL_LOCK.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// `f` under the pool's lock (when there is one).
fn with_pool_lock<R>(f: impl FnOnce() -> R) -> R {
    let lock = pool_lock();
    let _guard = lock.as_ref().map(|lock| lock.lock());
    f()
}

/// `CreateSoundPoolLock`: a new section (a previous one is dropped without its `DestroyCriticalSection`, as the
/// original left it).
pub(crate) fn create_pool_lock() {
    *POOL_LOCK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::default());
}

/// `GetNewSoundInstance`: a cleared node with one reference, taken under the pool's lock.
pub(crate) fn node_new() -> Node {
    Node(with_pool_lock(|| {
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
    }))
}

impl Node {
    /// The node's fields (None: no such node).
    pub fn fields(self) -> Option<NodeFields> {
        nodes().get(self.0.wrapping_sub(1)).and_then(|s| s.as_ref()).map(|s| s.fields)
    }

    pub(crate) fn set_fields(self, fields: NodeFields) {
        if let Some(Some(slot)) = nodes().get_mut(self.0.wrapping_sub(1)) {
            slot.fields = fields;
        }
    }

    /// `SESMInstanceNode::Reference`.
    pub fn reference(self) {
        if let Some(Some(slot)) = nodes().get_mut(self.0.wrapping_sub(1)) {
            slot.refs = slot.refs.wrapping_add(1);
        }
    }

    /// `SESMInstanceNode::Dereference`: the last reference returns the node to the pool (under the pool's lock).
    pub fn dereference(self) {
        let returned = {
            let mut tbl = nodes();
            let Some(Some(slot)) = tbl.get_mut(self.0.wrapping_sub(1)) else {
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
            with_pool_lock(|| pool().push(self.0));
        }
    }
}

/// [`Node::reference`] of a node a game record holds as a raw value (0: none, nothing).
pub fn node_reference(raw: usize) {
    if raw != 0 {
        Node(raw).reference();
    }
}

/// [`Node::dereference`] of a node a game record holds as a raw value (0: none, nothing).
pub fn node_dereference(raw: usize) {
    if raw != 0 {
        Node(raw).dereference();
    }
}

/// `SESoundManager::CleanupMemoryPoolAndDestroyCriticalSections`: once; frees the free nodes and the pool's lock.
pub fn pool_cleanup() {
    let Some(lock) = pool_lock() else {
        return;
    };
    {
        let _guard = lock.lock();
        let freed = std::mem::take(&mut *pool());
        let mut tbl = nodes();
        for h in freed {
            if let Some(slot) = tbl.get_mut(h.wrapping_sub(1)) {
                *slot = None;
            }
        }
    }
    #[cfg(test)]
    lock.record_destroy();
    *POOL_LOCK.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// A sample: the mixer it was made for, its wave data (the mixer's) and its playing state.
#[derive(Clone)]
struct SampleSlot {
    /// Without a terminating NUL.
    filename: Vec<u8>,
    /// The decoded wave, shared with the sample's duplicates.
    data: Option<Arc<SampleData>>,
    mixer: Option<mixerobj::MixerId>,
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

static SAMPLES: Mutex<Vec<Option<SampleSlot>>> = Mutex::new(Vec::new());

fn samples() -> std::sync::MutexGuard<'static, Vec<Option<SampleSlot>>> {
    SAMPLES.lock().unwrap_or_else(|e| e.into_inner())
}

fn sample_alloc(s: SampleSlot) -> Sample {
    let mut tbl = samples();
    Sample(if let Some(i) = tbl.iter().position(Option::is_none) {
        tbl[i] = Some(s);
        i + 1
    } else {
        tbl.push(Some(s));
        tbl.len()
    })
}

/// `new SESample`: full volume, centred, normal pitch, no channel, for the active mixer.
pub(crate) fn sample_new() -> Sample {
    sample_alloc(SampleSlot {
        filename: Vec::new(),
        data: None,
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

/// The sample's state as the wave loader fills it (`SPIMLoadWaveData`).
#[derive(Clone, Default)]
pub struct WaveMeta<'a> {
    pub filename: &'a [u8],
    pub data: Option<Arc<SampleData>>,
    pub length_in_bytes: u32,
    pub bits: u32,
    pub length_in_samples: u32,
    pub rate: u32,
}

impl Sample {
    fn with<R>(self, f: impl FnOnce(&SampleSlot) -> R) -> Option<R> {
        samples().get(self.0.wrapping_sub(1)).and_then(|o| o.as_ref()).map(f)
    }

    fn with_mut<R>(self, f: impl FnOnce(&mut SampleSlot) -> R) -> Option<R> {
        samples().get_mut(self.0.wrapping_sub(1)).and_then(|o| o.as_mut()).map(f)
    }

    /// `delete sample`: the mixer deletes its wave data first.
    pub(crate) fn delete(self) {
        let mixer = self.with(|o| o.mixer).flatten();
        mixerobj::delete_wave_data(mixer, self.0);
        if let Some(slot) = samples().get_mut(self.0.wrapping_sub(1)) {
            *slot = None;
        }
    }

    /// The copy constructor (`SPIMDuplicateSample`'s `new SESample(*inSample)`): the state without the wave data
    /// and the channel.
    pub fn duplicate(self) -> Option<Sample> {
        let copy = self.with(|o| SampleSlot { data: None, mixer_channel: NONE, ..o.clone() })?;
        Some(sample_alloc(copy))
    }

    /// The decoded wave (None: no such sample, or none loaded).
    pub fn data(self) -> Option<Arc<SampleData>> {
        self.with(|o| o.data.clone()).flatten()
    }
    pub fn is_looping(self) -> Option<bool> {
        self.with(|o| o.looping)
    }
    pub fn length_in_bytes(self) -> Option<u32> {
        self.with(|o| o.length_bytes)
    }
    pub fn length_in_samples(self) -> Option<u32> {
        self.with(|o| o.length_samples)
    }
    /// The mixer's channel (`NONE`: on none).
    pub fn mixer_channel(self) -> Option<u32> {
        self.with(|o| o.mixer_channel)
    }
    pub fn pan(self) -> Option<f32> {
        self.with(|o| o.pan)
    }
    pub fn pitch(self) -> Option<f32> {
        self.with(|o| o.pitch)
    }
    pub fn bits(self) -> Option<u32> {
        self.with(|o| o.bits)
    }
    pub fn rate(self) -> Option<u32> {
        self.with(|o| o.rate)
    }
    pub fn volume(self) -> Option<f32> {
        self.with(|o| o.volume)
    }
    /// The file name (without a terminating NUL).
    pub fn filename(self) -> Option<Vec<u8>> {
        self.with(|o| o.filename.clone())
    }
    /// The mixer the sample was made for.
    pub(crate) fn mixer(self) -> Option<mixerobj::MixerId> {
        self.with(|o| o.mixer).flatten()
    }

    // The state as stored (the plug-in's and the wave loader's side; the game's goes through the mixer below).
    pub fn store_data(self, v: Option<Arc<SampleData>>) {
        self.with_mut(|o| o.data = v);
    }
    pub fn store_mixer_channel(self, v: u32) {
        self.with_mut(|o| o.mixer_channel = v);
    }
    pub fn store_looping(self, v: bool) {
        self.with_mut(|o| o.looping = v);
    }
    pub fn store_pan(self, v: f32) {
        self.with_mut(|o| o.pan = v);
    }
    pub fn store_pitch(self, v: f32) {
        self.with_mut(|o| o.pitch = v);
    }
    pub fn store_volume(self, v: f32) {
        self.with_mut(|o| o.volume = v);
    }
    /// The loaded wave's file name, data and format.
    pub fn store_wave(self, wave: WaveMeta) {
        self.with_mut(|o| {
            o.filename = wave.filename.strip_suffix(b"\0").unwrap_or(wave.filename).to_vec();
            o.data = wave.data;
            o.length_bytes = wave.length_in_bytes;
            o.bits = wave.bits;
            o.length_samples = wave.length_in_samples;
            o.rate = wave.rate;
        });
    }

    /// `SetIsLooping` through the sample's mixer (`SPIMSetSampleLooping`).
    pub fn set_looping(self, looping: bool) {
        mixerobj::spim(self.mixer()).set_sample_looping.expect("SPIMSetSampleLooping")(self.0, looping)
    }
    /// `SetVolume` through the sample's mixer: the plug-in's code.
    pub fn set_volume(self, v: f32) -> i32 {
        mixerobj::spim(self.mixer()).set_sample_volume.expect("SPIMSetSampleVolume")(self.0, v)
    }
    /// `SetPan` through the sample's mixer: the plug-in's code.
    pub fn set_pan(self, v: f32) -> i32 {
        mixerobj::spim(self.mixer()).set_sample_pan.expect("SPIMSetSamplePan")(self.0, v)
    }
    /// `SetPitch` through the sample's mixer: the plug-in's code.
    pub fn set_pitch(self, v: f32) -> i32 {
        mixerobj::spim(self.mixer()).set_sample_pitch.expect("SPIMSetSamplePitch")(self.0, v)
    }
    /// `LoadWaveData(spec)` (`SPIMLoadWaveData`): the plug-in's code.
    pub fn load_wave_data(self, spec: &crate::sound::manager::FileSpec) -> i32 {
        mixerobj::spim(self.mixer()).load_wave_data.expect("SPIMLoadWaveData")(spec, self.0)
    }
}

// The plug-in's safe view of a sample (`mixer::real`'s `PlatHost`): raw sample handles, a missing sample's defaults.
#[cfg_attr(test, allow(dead_code))]
pub(crate) mod mixer_host {
    use super::*;

    pub fn mixer_channel(s: usize) -> u32 {
        Sample(s).mixer_channel().unwrap_or(NONE)
    }
    pub fn set_mixer_channel(s: usize, channel: u32) {
        Sample(s).store_mixer_channel(channel);
    }
    pub fn data(s: usize) -> Option<Arc<SampleData>> {
        Sample(s).data()
    }
    pub fn set_data(s: usize, data: Option<Arc<SampleData>>) {
        Sample(s).store_data(data);
    }
    pub fn is_looping(s: usize) -> bool {
        Sample(s).is_looping().unwrap_or(false)
    }
    pub fn pan(s: usize) -> f32 {
        Sample(s).pan().unwrap_or(0.0)
    }
    pub fn pitch(s: usize) -> f32 {
        Sample(s).pitch().unwrap_or(0.0)
    }
    pub fn volume(s: usize) -> f32 {
        Sample(s).volume().unwrap_or(0.0)
    }
    pub fn set_is_looping(s: usize, looping: bool) {
        Sample(s).store_looping(looping);
    }
    pub fn set_pan(s: usize, v: f32) {
        Sample(s).store_pan(v);
    }
    pub fn set_pitch(s: usize, v: f32) {
        Sample(s).store_pitch(v);
    }
    pub fn set_volume(s: usize, v: f32) {
        Sample(s).store_volume(v);
    }
    pub fn duplicate(s: usize) -> usize {
        Sample(s).duplicate().map_or(0, |d| d.0)
    }
    pub fn set_wave_meta(
        s: usize,
        filename: &[u8],
        data: Arc<SampleData>,
        length_in_bytes: u32,
        bits: u32,
        length_in_samples: u32,
        rate: u32,
    ) {
        Sample(s).store_wave(WaveMeta { filename, data: Some(data), length_in_bytes, bits, length_in_samples, rate });
    }
}

/// A score: one dmusic segment (one reference, released with the score).
struct ScoreSlot {
    segment: sys::SegmentId,
    secondary: bool,
}

static SCORES: Mutex<Vec<Option<ScoreSlot>>> = Mutex::new(Vec::new());

fn scores() -> std::sync::MutexGuard<'static, Vec<Option<ScoreSlot>>> {
    SCORES.lock().unwrap_or_else(|e| e.into_inner())
}

/// `new SEScore(segment)`.
pub(crate) fn score_new(segment: sys::SegmentId, secondary: bool) -> Score {
    let mut tbl = scores();
    let s = ScoreSlot { segment, secondary };
    Score(if let Some(i) = tbl.iter().position(Option::is_none) {
        tbl[i] = Some(s);
        i + 1
    } else {
        tbl.push(Some(s));
        tbl.len()
    })
}

impl Score {
    fn with<R>(self, f: impl FnOnce(&ScoreSlot) -> R) -> Option<R> {
        scores().get(self.0.wrapping_sub(1)).and_then(|o| o.as_ref()).map(f)
    }

    /// `delete score`: releases its segment.
    pub(crate) fn delete(self) {
        let seg = scores().get_mut(self.0.wrapping_sub(1)).and_then(Option::take).map(|o| o.segment);
        if let Some(seg) = seg {
            sys::dm_segment_release(seg);
        }
    }

    /// The dmusic segment (None: no such score).
    pub(crate) fn segment(self) -> Option<sys::SegmentId> {
        self.with(|o| o.segment)
    }

    /// `SEScore::GetIsSecondaryScore` (None: no such score).
    pub fn is_secondary(self) -> Option<bool> {
        self.with(|o| o.secondary)
    }

    /// `SEScore::GetRepeatCount` (None: no such score).
    pub fn repeat_count(self) -> Option<u32> {
        self.segment().map(sys::dm_segment_get_repeats)
    }

    /// `SEScore::SetRepeatCount` (the game loops a score with a large count; no such score: nothing).
    pub fn set_repeat_count(self, count: u32) {
        if let Some(segment) = self.segment() {
            sys::dm_segment_set_repeats(segment, count)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duplicate_keeps_the_state_but_not_the_wave_or_channel() {
        let s = sample_alloc(SampleSlot {
            filename: b"x.wav".to_vec(),
            data: Some(SampleData::tone(8, 1, 8000)),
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
        let d = s.duplicate().unwrap();
        assert!(d.data().is_none());
        assert_eq!(d.mixer_channel(), Some(NONE));
        assert_eq!(d.filename().as_deref(), Some(&b"x.wav"[..]));
        assert_eq!((d.pan(), d.pitch(), d.volume()), (Some(0.5), Some(2.0), Some(0.25)));
        assert_eq!(
            (d.length_in_bytes(), d.length_in_samples(), d.bits(), d.rate()),
            (Some(10), Some(5), Some(8), Some(22050))
        );
        assert_eq!(d.is_looping(), Some(true));
        let mut tbl = samples();
        tbl[d.0 - 1] = None;
        tbl[s.0 - 1] = None;
    }

    #[test]
    fn a_missing_object_reads_as_none() {
        // never made in this process: the tables cannot hold it
        let s = Sample(usize::MAX);
        assert_eq!(s.duplicate(), None);
        assert_eq!(s.volume(), None);
        assert_eq!(s.filename(), None);
        s.store_volume(0.5);
        assert_eq!(s.volume(), None);
        assert_eq!(mixer_host::mixer_channel(s.0), NONE);
        let score = Score(usize::MAX);
        assert_eq!(score.segment(), None);
        assert_eq!(score.is_secondary(), None);
        assert_eq!(score.repeat_count(), None);
        let node = Node(usize::MAX);
        assert_eq!(node.fields(), None);
        node.reference();
        node.dereference();
        node_reference(0);
        node_dereference(0);
    }
}
