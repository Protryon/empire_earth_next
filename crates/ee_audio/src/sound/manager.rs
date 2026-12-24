//! `SESoundManager`'s bookkeeping and decisions: the loaded sounds and their instance nodes, the categories (share of
//! the channels, priority, instance count), the channel table, the paused queue, the one-shot sounds and the random
//! start offsets of looping sounds.
//!
//! An instance node (`SESMInstanceNode`, pooled and reference counted, held by calamities, effects and the ambient sounds) and a
//! sample (the mixer's) are handles here, read and written through [`Host`], and the nodes' reference counts change
//! only through it. `managerobj.rs` holds the manager's lock around every call; nothing in [`Host`] reaches the manager.

use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use ee_base::random::{float_to_long, URandom};

use crate::mixer::{ChannelState, MixerCode, Sample};
use crate::sound::msvc_sort;

/// The priority of a category that was given none, and of no category: below every other.
const LOWEST_PRIORITY: u32 = u32::MAX;
pub(crate) const OK: i32 = 0;
pub(crate) const FAILED: i32 = 9;
/// `SetCategoryPriority`'s answer for a category that does not exist.
pub(crate) const NO_CATEGORY: i32 = -1;

/// Why a sound manager call failed. Each engine code a caller can see stays its own variant, and [`SoundError::code`]
/// gives it back where a caller passes it on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundError {
    /// The manager refused: `Unload` of a sample that is not loaded, `SetMaxChannels(0)` (`kErrorFailed`).
    Failed,
    /// `SetCategoryPriority` of a category that does not exist (-1).
    NoCategory,
    /// The mixer plug-in's own non-OK code (a sample's volume, pan or pitch, the channels, the master volume, the
    /// latency, the mix-ahead).
    Mixer(i32),
    /// The handle names no sound manager: never made, or destroyed (`kErrorFailed`, as the facade answered).
    Invalid,
}

impl SoundError {
    /// The engine's code.
    pub const fn code(self) -> i32 {
        match self {
            SoundError::Failed | SoundError::Invalid => FAILED,
            SoundError::NoCategory => NO_CATEGORY,
            SoundError::Mixer(code) => code,
        }
    }
}

impl From<MixerCode> for SoundError {
    fn from(MixerCode(code): MixerCode) -> Self {
        SoundError::Mixer(code)
    }
}

impl std::fmt::Display for SoundError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SoundError::Failed => f.write_str("the sound manager refused the call"),
            SoundError::NoCategory => f.write_str("no such sound category"),
            SoundError::Mixer(code) => write!(f, "the mixer failed ({code})"),
            SoundError::Invalid => f.write_str("no such sound manager"),
        }
    }
}

impl std::error::Error for SoundError {}

/// A result as the engine's code (`kErrorOK` for success).
pub fn result_code(r: Result<(), SoundError>) -> i32 {
    r.map_or_else(SoundError::code, |()| OK)
}

/// An `SESMInstanceNode`: a slot of the engine's node pool, counted from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Node(NonZeroUsize);

impl Node {
    /// The node a record outside the sound engine names by its number.
    pub const fn new(number: NonZeroUsize) -> Node {
        Node(number)
    }

    /// Its number, for a record that cannot name the type.
    pub const fn number(self) -> NonZeroUsize {
        self.0
    }

    /// The node in the pool's slot `index`.
    pub(crate) fn at(index: usize) -> Node {
        Node(NonZeroUsize::MIN.saturating_add(index))
    }

    pub(crate) fn index(self) -> usize {
        self.0.get() - 1
    }
}

/// A loaded sound (`mSampleID`): its place in the manager's list. The place is kept after an unload, for a sound of the
/// same name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SampleId(u32);

impl SampleId {
    /// The sound a raw number names (`u32::MAX`, the engine's -1: none).
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            u32::MAX => None,
            raw => Some(SampleId(raw)),
        }
    }

    pub const fn raw(self) -> u32 {
        self.0
    }

    fn index(self) -> usize {
        self.0 as usize
    }
}

/// A played sound (`mInstanceID`): the manager numbers them as they start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct InstanceId(u32);

impl InstanceId {
    /// The instance a raw number names (`u32::MAX`, the engine's -1: none).
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            u32::MAX => None,
            raw => Some(InstanceId(raw)),
        }
    }

    /// The one after it: 0 again where the number would read as none.
    fn next(self) -> Self {
        InstanceId(if self.0 == u32::MAX - 1 { 0 } else { self.0 + 1 })
    }

    pub const fn raw(self) -> u32 {
        self.0
    }
}

/// A sound category, by its number (`dbsounds.csv`'s `mCategory`; the game's are in [`super::categories`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CategoryId(pub u32);

impl CategoryId {
    fn index(self) -> usize {
        self.0 as usize
    }
}

/// The loader borrows the result only while filling its first sample.
#[cfg(not(test))]
pub use ee_base::fs::path_obj::FoundFile as FileSpec;

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileSpec(pub usize);

/// Where an instance is (`mChannel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Neither playing nor waiting.
    Off,
    /// On this channel.
    On(u32),
    /// In the paused queue.
    Paused,
}

/// The data fields of an `SESMInstanceNode`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeFields {
    /// None, as the two ids: a node that belongs to no sound.
    pub category: Option<CategoryId>,
    pub sample_id: Option<SampleId>,
    pub max_instances: u32,
    /// None: not played yet.
    pub instance_id: Option<InstanceId>,
    /// Its place in its sound's list; None: in no sound's list.
    pub instance_index: Option<usize>,
    pub place: Place,
    /// None: a paused instance without a sample.
    pub sample: Option<Sample>,
    pub volume: f32,
    pub pan: f32,
    pub pitch: f32,
}

/// How long a sound plays, in all or from now on. A looping one comes before every other, as the engine's -1 did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlayTime {
    Endless,
    Milliseconds(i32),
}

impl PlayTime {
    /// The engine's number (-1: endless).
    #[cfg(test)]
    pub(crate) fn raw(self) -> i32 {
        match self {
            PlayTime::Endless => -1,
            PlayTime::Milliseconds(time) => time,
        }
    }
}

/// What the manager asks of the engine: the nodes (pool, reference counts, fields), the samples, the mixer
/// plug-in and the sound path. No method calls back into the manager.
pub trait Host {
    /// `GetNewSoundInstance`: a cleared node from the pool with one reference.
    fn node_new(&mut self) -> Node;
    fn node_reference(&mut self, n: Node);
    /// `SESMInstanceNode::Dereference`: the last one returns the node to the pool.
    fn node_dereference(&mut self, n: Node);
    fn node(&self, n: Node) -> NodeFields;
    fn set_node(&mut self, n: Node, f: &NodeFields);

    fn sample_is_looping(&self, s: Sample) -> bool;
    /// Through the mixer (`SPIMSetSampleLooping`).
    fn sample_set_looping(&mut self, s: Sample, looping: bool);
    fn sample_volume(&self, s: Sample) -> f32;
    fn sample_pan(&self, s: Sample) -> f32;
    fn sample_pitch(&self, s: Sample) -> f32;
    /// Through the mixer.
    fn sample_set_volume(&mut self, s: Sample, v: f32) -> Result<(), MixerCode>;
    fn sample_set_pan(&mut self, s: Sample, v: f32) -> Result<(), MixerCode>;
    fn sample_set_pitch(&mut self, s: Sample, v: f32) -> Result<(), MixerCode>;
    /// The mixer channel the sample is on.
    fn sample_channel(&self, s: Sample) -> Option<u32>;
    /// `SESample::SetMixerChannel(-1)`: the sample's own mark, without a change to the channel.
    fn sample_forget_channel(&mut self, s: Sample);
    fn sample_length(&self, s: Sample) -> u32;
    fn sample_rate(&self, s: Sample) -> u32;
    /// `new SESample` + `LoadWaveData(file)`.
    fn sample_load(&mut self, file: &FileSpec) -> Sample;
    /// `SPIMDuplicateSample`; None when the mixer gave none.
    fn sample_duplicate(&mut self, s: Sample) -> Option<Sample>;
    fn sample_delete(&mut self, s: Sample);

    /// `mPath->FindFile(name, spec) == kErrorOK`.
    fn find_file(&mut self, name: &[u8]) -> Option<FileSpec>;
    fn file_delete(&mut self, f: FileSpec);

    fn stop_channel(&mut self, channel: u32);
    /// Stops the channel the sample is on, if any.
    fn stop_sample(&mut self, s: Sample);
    fn set_sample_offset(&mut self, s: Sample, offset: u32);
    /// `SPIMIsChannelBusyPlaying` of the channel the sample is on (missing: on none).
    fn playback_state(&mut self, s: Sample) -> ChannelState;
    /// `SPIMGetSamplePlayBackTime`: (total, remaining) milliseconds.
    fn playback_time(&mut self, s: Sample) -> (i32, i32);
    fn set_channel_sample(&mut self, channel: u32, s: Sample) -> Result<(), MixerCode>;
    fn play_channel(&mut self, channel: u32);
    fn stop_all_channels(&mut self);
    fn destroy_channels(&mut self);
    fn create_channels(&mut self, count: u32) -> Result<(), MixerCode>;
}

/// `SESMCategory`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Category {
    pub percentage: f32,
    pub max_instances: u32,
    pub number_of_instances: u32,
    /// A larger value is a lower priority.
    pub priority: u32,
}

impl Category {
    const EMPTY: Category =
        Category { percentage: 0.0, max_instances: 0, number_of_instances: 0, priority: LOWEST_PRIORITY };
}

/// `SESMSound`: a loaded sample and its instance nodes (one per channel it may use).
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub name: Vec<u8>,
    /// None: unloaded (the slot stays).
    pub instances: Option<Vec<Node>>,
    pub load_count: u32,
}

/// `SESMOneShotSound`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OneShot {
    pub sample: Sample,
    pub sample_id: SampleId,
    pub instance_id: InstanceId,
}

/// The manager's state (`SESoundManager`'s members, without the path, the mixer, the thread, the events and the lock).
pub struct SoundManager {
    pub random: URandom,
    pub one_shots: Vec<OneShot>,
    pub channels: Vec<Option<Node>>,
    pub paused: Vec<Node>,
    pub sounds: Vec<Sound>,
    pub categories: Vec<Option<Category>>,
    pub paused_instances: BTreeMap<InstanceId, Node>,
    pub category_count: u32,
    pub available_channels: u32,
    pub next_instance_id: InstanceId,
    /// What became of the plays since the last [`SoundManager::take_stats`] (`EE_SOUND_STATS`).
    pub stats: PlayStats,
    /// What became of each sample's plays, by its number, since the manager was made.
    pub counts: Vec<PlayCounts>,
}

/// What became of one sample's plays. A silent one is not asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayCounts {
    pub asked: u32,
    pub played: u32,
    /// Played in the place of another of the sample, or of its category, at their limit.
    pub replaced: u32,
    /// Looping, and waiting for a channel.
    pub paused: u32,
    pub dropped: u32,
}

/// The outcomes of [`SoundManager::play`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayStats {
    /// Started on a channel.
    pub started: u32,
    /// Of those, on a channel taken from a sound of lower or equal priority.
    pub took_channel: u32,
    /// Looping sounds that wait paused for a channel.
    pub queued: u32,
    /// One-shots that found no channel (or were over their instance limit) and did not play.
    pub dropped: u32,
}

fn sample_of(h: &impl Host, n: Node) -> Sample {
    h.node(n).sample.expect("ee_sound: an instance on a channel or in a sound has a sample")
}

fn update(h: &mut impl Host, n: Node, f: impl FnOnce(&mut NodeFields)) {
    let mut d = h.node(n);
    f(&mut d);
    h.set_node(n, &d);
}

impl SoundManager {
    /// The constructor's state: `category_count` categories, each allowed every one of `available_channels`
    /// channels (the C++ computes the count: the argument, else the mixer's).
    pub fn new(category_count: u32, available_channels: u32) -> Self {
        let mut m = SoundManager {
            random: URandom::new(0),
            one_shots: Vec::new(),
            channels: vec![None; available_channels as usize],
            paused: Vec::new(),
            sounds: Vec::new(),
            categories: vec![None; category_count as usize],
            paused_instances: BTreeMap::new(),
            category_count,
            available_channels,
            next_instance_id: InstanceId(0),
            stats: PlayStats::default(),
            counts: Vec::new(),
        };
        for i in 0..category_count {
            m.set_category_percentage(CategoryId(i), 1.0);
        }
        m
    }

    fn category(&self, category: Option<CategoryId>) -> Option<&Category> {
        self.categories.get(category?.index())?.as_ref()
    }

    fn category_mut(&mut self, category: Option<CategoryId>) -> Option<&mut Category> {
        self.categories.get_mut(category?.index())?.as_mut()
    }

    fn add_category_instances(&mut self, category: Option<CategoryId>, delta: i32) {
        if let Some(c) = self.category_mut(category) {
            c.number_of_instances = c.number_of_instances.wrapping_add(delta as u32);
        }
    }

    fn instances(&self, sample_id: SampleId) -> Option<&Vec<Node>> {
        self.sounds.get(sample_id.index())?.instances.as_ref()
    }

    /// The destructor's part after the thread and lock are gone: drops the paused queue's and map's references,
    /// deletes every loaded sample and drops its nodes, stops and destroys the mixer's channels.
    pub fn destroy(&mut self, h: &mut impl Host) {
        for n in std::mem::take(&mut self.paused) {
            h.node_dereference(n);
        }
        for (_, n) in std::mem::take(&mut self.paused_instances) {
            h.node_dereference(n);
        }
        for n in self.sounds.iter().filter_map(|s| s.instances.as_ref()).flatten().copied() {
            if let Some(s) = h.node(n).sample {
                h.sample_delete(s);
            }
            update(h, n, |d| d.sample = None);
            h.node_dereference(n);
        }
        h.stop_all_channels();
        h.destroy_channels();
    }

    /// `SetCategoryPercentage`: the category's share of the channels (at least one); creates the category.
    pub fn set_category_percentage(&mut self, category: CategoryId, percent: f32) -> u32 {
        let count = self.available_channels as f32 * percent;
        let mut max = float_to_long(count) as u32;
        if max == 0 {
            max = 1;
        }
        let Some(slot) = self.categories.get_mut(category.index()) else { return max };
        let c = slot.get_or_insert(Category::EMPTY);
        c.max_instances = max;
        c.percentage = percent;
        max
    }

    /// `SetCategoryPriority`: [`SoundError::NoCategory`] for a category that does not exist.
    pub fn set_category_priority(&mut self, category: CategoryId, priority: u32) -> Result<(), SoundError> {
        let c = self.category_mut(Some(category)).ok_or(SoundError::NoCategory)?;
        c.priority = priority;
        Ok(())
    }

    /// `GetCategoryPriority` (none: the lowest).
    pub fn category_priority(&self, category: Option<CategoryId>) -> u32 {
        self.category(category).map_or(LOWEST_PRIORITY, |c| c.priority)
    }

    fn category_of(&self, h: &impl Host, sample_id: SampleId) -> Option<CategoryId> {
        h.node(self.instances(sample_id)?[0]).category
    }

    fn max_instances(&self, sample_id: SampleId) -> u32 {
        self.instances(sample_id).map_or(0, |i| i.len() as u32)
    }

    fn max_category_instances(&self, h: &impl Host, sample_id: SampleId) -> u32 {
        self.category(self.category_of(h, sample_id)).map_or(0, |c| c.max_instances)
    }

    fn number_of_category_instances(&self, h: &impl Host, sample_id: SampleId) -> u32 {
        self.category(self.category_of(h, sample_id)).map_or(0, |c| c.number_of_instances)
    }

    /// Instances of the sample on a channel or paused (any `mChannel` but none), plus its sample-less paused ones.
    fn number_of_instances(&self, h: &impl Host, sample_id: SampleId) -> u32 {
        let Some(insts) = self.instances(sample_id) else { return 0 };
        let mut count = insts.iter().filter(|&&n| h.node(n).place != Place::Off).count() as u32;
        for &n in &self.paused {
            let d = h.node(n);
            if d.sample_id == Some(sample_id) && d.sample.is_none() {
                count += 1;
            }
        }
        count
    }

    fn free_channel(&self) -> Option<u32> {
        (0..self.available_channels).find(|&i| self.channels[i as usize].is_none())
    }

    fn playing_instance(&self, h: &impl Host, instance_id: InstanceId) -> Option<(Node, u32)> {
        (0..self.available_channels).find_map(|i| match self.channels[i as usize] {
            Some(n) if h.node(n).instance_id == Some(instance_id) => Some((n, i)),
            _ => None,
        })
    }

    fn paused_by_id(&self, instance_id: InstanceId) -> Option<Node> {
        self.paused_instances.get(&instance_id).copied()
    }

    fn paused_index(&self, h: &impl Host, instance_id: InstanceId) -> Option<(Node, usize)> {
        self.paused
            .iter()
            .enumerate()
            .find_map(|(i, &n)| (h.node(n).instance_id == Some(instance_id)).then_some((n, i)))
    }

    /// The playing instance with the id, else the paused one (through the instance map).
    pub fn find_instance(&self, h: &impl Host, instance_id: InstanceId) -> Option<Node> {
        self.playing_instance(h, instance_id).map(|p| p.0).or_else(|| self.paused_by_id(instance_id))
    }

    fn random_offset(&mut self, h: &impl Host, s: Sample) -> u32 {
        let r = self.random.generate() * h.sample_length(s) as f32;
        float_to_long(r) as u32
    }

    fn time_left(h: &mut impl Host, n: Node) -> PlayTime {
        let s = sample_of(h, n);
        if h.sample_is_looping(s) {
            PlayTime::Endless
        } else {
            PlayTime::Milliseconds(h.playback_time(s).1)
        }
    }

    fn total_play_time(h: &mut impl Host, n: Node) -> PlayTime {
        let s = sample_of(h, n);
        if h.sample_is_looping(s) {
            PlayTime::Endless
        } else {
            PlayTime::Milliseconds(h.playback_time(s).0)
        }
    }

    /// `GetVolume2(node)`: the sample's volume, else the node's.
    pub fn node_volume(h: &impl Host, n: Node) -> f32 {
        let d = h.node(n);
        d.sample.map_or(d.volume, |s| h.sample_volume(s))
    }

    /// `SetVolume2(node)`: on the sample, else on the node.
    pub fn node_set_volume(h: &mut impl Host, n: Node, v: f32) -> Result<(), SoundError> {
        match h.node(n).sample {
            Some(s) => Ok(h.sample_set_volume(s, v)?),
            None => {
                update(h, n, |d| d.volume = v);
                Ok(())
            }
        }
    }

    pub fn node_set_pan(h: &mut impl Host, n: Node, v: f32) -> Result<(), SoundError> {
        match h.node(n).sample {
            Some(s) => Ok(h.sample_set_pan(s, v)?),
            None => {
                update(h, n, |d| d.pan = v);
                Ok(())
            }
        }
    }

    pub fn node_set_pitch(h: &mut impl Host, n: Node, v: f32) -> Result<(), SoundError> {
        match h.node(n).sample {
            Some(s) => Ok(h.sample_set_pitch(s, v)?),
            None => {
                update(h, n, |d| d.pitch = v);
                Ok(())
            }
        }
    }

    fn release_channel(&mut self, h: &mut impl Host, channel: u32) {
        if let Some(old) = self.channels.get_mut(channel as usize).and_then(|c| c.take()) {
            h.node_dereference(old);
        }
    }

    fn occupy_channel(&mut self, h: &mut impl Host, channel: u32, n: Node) {
        self.release_channel(h, channel);
        self.channels[channel as usize] = Some(n);
        h.node_reference(n);
    }

    /// `DumpChannel`: stops the instance on the channel, rewinds its sample, frees the channel.
    fn dump_channel(&mut self, h: &mut impl Host, channel: u32) {
        let Some(&Some(n)) = self.channels.get(channel as usize) else { return };
        let s = sample_of(h, n);
        h.stop_sample(s);
        h.set_sample_offset(s, 0);
        self.add_category_instances(h.node(n).category, -1);
        update(h, n, |d| d.place = Place::Off);
        self.release_channel(h, channel);
    }

    /// `AddInstanceToPausedQueue`: off its channel (stopped) and onto the paused queue.
    fn add_instance_to_paused_queue(&mut self, h: &mut impl Host, n: Node) {
        let s = sample_of(h, n);
        h.stop_sample(s);
        if let Place::On(channel) = h.node(n).place {
            self.release_channel(h, channel);
        }
        update(h, n, |d| d.place = Place::Paused);
        self.add_prioritized_node_to_paused_queue(h, n);
    }

    /// Before the first node of no larger priority value; the queue and the map each take a reference.
    fn add_prioritized_node_to_paused_queue(&mut self, h: &mut impl Host, n: Node) {
        let priority = self.category_priority(h.node(n).category);
        h.node_reference(n);
        let at = self.paused.iter().position(|&p| self.category_priority(h.node(p).category) <= priority);
        match at {
            Some(i) => self.paused.insert(i, n),
            None => self.paused.push(n),
        }
        if let Some(id) = h.node(n).instance_id {
            h.node_reference(n);
            self.paused_instances.insert(id, n);
        }
    }

    fn forget_paused(&mut self, instance_id: Option<InstanceId>) {
        if let Some(id) = instance_id {
            self.paused_instances.remove(&id);
        }
    }

    /// The next instance's id.
    fn take_instance_id(&mut self) -> InstanceId {
        let next = self.next_instance_id.next();
        std::mem::replace(&mut self.next_instance_id, next)
    }

    /// `AddNewSampleToPausedQueue`: pauses a free instance of the sample as looping or, without one, queues a new
    /// sample-less instance; the node, referenced for the caller.
    fn add_new_sample_to_paused_queue(
        &mut self,
        h: &mut impl Host,
        sample_id: SampleId,
        volume: f32,
        pan: f32,
        pitch: f32,
    ) -> Option<Node> {
        let instances = self.instances(sample_id)?;
        let free = instances.iter().position(|&n| h.node(n).place == Place::Off);
        let node = instances[free.unwrap_or(instances.len() - 1)];
        if let Some(index) = free {
            h.sample_set_looping(sample_of(h, node), true);
            let id = self.take_instance_id();
            update(h, node, |d| {
                d.instance_id = Some(id);
                d.instance_index = Some(index);
            });
            self.add_instance_to_paused_queue(h, node);
            self.add_category_instances(h.node(node).category, 1);
            h.node_reference(node);
            let _ = Self::node_set_volume(h, node, volume);
            let _ = Self::node_set_pan(h, node, pan);
            let _ = Self::node_set_pitch(h, node, pitch);
            return Some(node);
        }
        let model = h.node(node);
        // its one reference is the caller's
        let fresh = h.node_new();
        let id = self.take_instance_id();
        update(h, fresh, |d| {
            d.category = model.category;
            d.instance_id = Some(id);
            d.sample = None;
            d.pan = pan;
            d.pitch = pitch;
            d.sample_id = Some(sample_id);
            d.place = Place::Paused;
            d.max_instances = model.max_instances;
            d.volume = volume;
        });
        self.add_category_instances(model.category, 1);
        self.add_prioritized_node_to_paused_queue(h, fresh);
        Some(fresh)
    }

    /// `DumpLowerPrioritySample`: frees a channel of lower priority (the one closest to its end; a looping one is
    /// paused), else an equal-priority one (a looping one is paused; a one-shot only if it ends before the new
    /// sample would). The channel, or none.
    fn dump_lower_priority_sample(&mut self, h: &mut impl Host, sample_id: SampleId, looping: bool) -> Option<u32> {
        let priority = self.category_priority(self.category_of(h, sample_id));
        // the channel and its time left
        let mut lower: Option<(u32, PlayTime)> = None;
        let mut equal: Option<(u32, PlayTime)> = None;
        for i in 0..self.available_channels {
            let Some(n) = self.channels[i as usize] else { continue };
            let p = self.category_priority(h.node(n).category);
            let slot = if p > priority {
                &mut lower
            } else if p == priority {
                &mut equal
            } else {
                continue;
            };
            // a looping one is only taken where nothing ends
            match (Self::time_left(h, n), *slot) {
                (PlayTime::Milliseconds(left), Some((_, PlayTime::Milliseconds(least)))) if left >= least => {}
                (PlayTime::Endless, Some(_)) => {}
                (left, _) => *slot = Some((i, left)),
            }
        }
        let (channel, left) = lower.or(equal)?;
        match left {
            PlayTime::Endless => {
                let n = self.channels[channel as usize].expect("ee_sound: the chosen channel is occupied");
                self.add_instance_to_paused_queue(h, n);
            }
            PlayTime::Milliseconds(_) if lower.is_some() => self.dump_channel(h, channel),
            left => {
                if looping {
                    return None;
                }
                let front = *self.instances(sample_id)?.first()?;
                if Self::total_play_time(h, front) <= left {
                    return None;
                }
                self.dump_channel(h, channel);
            }
        }
        Some(channel)
    }

    /// `DumpNonPlayingChannels`: frees the channels whose one-shot sample ended; the last one freed.
    fn dump_non_playing_channels(&mut self, h: &mut impl Host) -> Option<u32> {
        let mut channel = None;
        for i in 0..self.available_channels {
            let Some(n) = self.channels[i as usize] else { continue };
            let s = sample_of(h, n);
            if h.playback_state(s) == ChannelState::Idle && !h.sample_is_looping(s) {
                self.dump_channel(h, i);
                channel = Some(i);
            }
        }
        channel
    }

    /// `Load`: a sample from the sound path in a category with up to `max_instances` instances (at most one per
    /// channel; the extra ones duplicate the first). A name already loaded gains instances and a load. The sample's
    /// id (None: bad arguments, or no such file).
    pub fn load(
        &mut self,
        h: &mut impl Host,
        name: &[u8],
        category: CategoryId,
        max_instances: u32,
    ) -> Option<SampleId> {
        if category.0 >= self.category_count || max_instances == 0 {
            return None;
        }
        let file = h.find_file(name)?;
        let known = self.sounds.iter().position(|s| s.name == name);
        let sample_id = SampleId(known.unwrap_or(self.sounds.len()) as u32);
        let mut instances = known.and_then(|i| self.sounds[i].instances.take()).unwrap_or_default();
        let max = self.available_channels.min(max_instances);
        for _ in instances.len() as u32..max {
            let n = h.node_new();
            let sample = match instances.first() {
                Some(&first) => h.sample_duplicate(sample_of(h, first)),
                None => Some(h.sample_load(&file)),
            };
            update(h, n, |d| {
                d.category = Some(category);
                d.place = Place::Off;
                d.instance_id = None;
                d.sample_id = Some(sample_id);
                d.max_instances = max;
                d.sample = sample;
            });
            instances.push(n);
        }
        match known {
            None => self.sounds.push(Sound { name: name.to_vec(), instances: Some(instances), load_count: 1 }),
            Some(i) => {
                let s = &mut self.sounds[i];
                s.instances = Some(instances);
                s.load_count = s.load_count.wrapping_add(1);
            }
        }
        self.categories[category.index()].get_or_insert(Category::EMPTY);
        h.file_delete(file);
        Some(sample_id)
    }

    /// `PlayAndReturnReferencedNode`: a free channel, else one whose sample ended, else one of lower priority; at
    /// the instance limits an instance of the sample (or of its category) is replaced; a looping sound with no
    /// channel waits paused. The node with a reference for the caller, or None.
    pub fn play(
        &mut self,
        h: &mut impl Host,
        sample_id: SampleId,
        volume: f32,
        pan: f32,
        pitch: f32,
        looping: bool,
    ) -> Option<Node> {
        if self.instances(sample_id).is_none() || (volume == 0.0 && !looping) {
            return None;
        }
        let (mut node, mut replaces) = (None, false);
        if self.number_of_instances(h, sample_id) >= self.max_instances(sample_id)
            || self.number_of_category_instances(h, sample_id) >= self.max_category_instances(h, sample_id)
        {
            self.dump_non_playing_channels(h);
        }
        if self.number_of_instances(h, sample_id) < self.max_instances(sample_id)
            && self.number_of_category_instances(h, sample_id) < self.max_category_instances(h, sample_id)
        {
            let mut channel = self.free_channel().or_else(|| self.dump_non_playing_channels(h));
            if channel.is_none() {
                channel = self.dump_lower_priority_sample(h, sample_id, looping);
                self.stats.took_channel += u32::from(channel.is_some());
            }
            if let Some(channel) = channel {
                node = self.really_play_it(h, channel, sample_id, volume, pan, pitch, looping);
            } else if looping {
                node = self.add_new_sample_to_paused_queue(h, sample_id, volume, pan, pitch);
            }
        } else if looping {
            node = self.add_new_sample_to_paused_queue(h, sample_id, volume, pan, pitch);
        } else {
            let channel = if self.number_of_instances(h, sample_id) >= self.max_instances(sample_id) {
                self.replace_non_looping_instance(h, sample_id)
            } else {
                self.replace_category_instance(h, sample_id)
            };
            if let Some(channel) = channel {
                node = self.really_play_it(h, channel, sample_id, volume, pan, pitch, looping);
                replaces = true;
            }
        }
        let place = sample_id.index();
        if self.counts.len() <= place {
            self.counts.resize(place + 1, PlayCounts::default());
        }
        let counts = &mut self.counts[place];
        counts.asked += 1;
        match node {
            Some(n) if h.node(n).place == Place::Paused => {
                self.stats.queued += 1;
                counts.paused += 1;
            }
            Some(_) => {
                self.stats.started += 1;
                *(if replaces { &mut counts.replaced } else { &mut counts.played }) += 1;
            }
            None => {
                self.stats.dropped += 1;
                counts.dropped += 1;
            }
        }
        node
    }

    /// Each sample that was asked for with its counts.
    pub fn play_counts(&self) -> impl Iterator<Item = (SampleId, PlayCounts)> + '_ {
        let asked = self.counts.iter().enumerate().filter(|(_, counts)| counts.asked > 0);
        asked.map(|(place, counts)| (SampleId(place as u32), *counts))
    }

    /// The play outcomes since the last call, and a fresh count.
    pub fn take_stats(&mut self) -> PlayStats {
        std::mem::take(&mut self.stats)
    }

    /// The channels holding an instance.
    pub fn busy_channels(&self) -> u32 {
        self.channels.iter().filter(|c| c.is_some()).count() as u32
    }

    /// `ReallyPlayIt`: the sample's first instance not on a channel goes on `channel` and starts (a looping one
    /// at a random offset); the node, referenced for the caller.
    #[allow(clippy::too_many_arguments)]
    fn really_play_it(
        &mut self,
        h: &mut impl Host,
        channel: u32,
        sample_id: SampleId,
        volume: f32,
        pan: f32,
        pitch: f32,
        looping: bool,
    ) -> Option<Node> {
        let instances = self.instances(sample_id)?.clone();
        for (index, n) in instances.into_iter().enumerate() {
            if h.node(n).place != Place::Off {
                continue;
            }
            let s = sample_of(h, n);
            h.stop_channel(channel);
            h.stop_sample(s);
            h.sample_forget_channel(s);
            if h.set_channel_sample(channel, s).is_err() {
                continue;
            }
            let id = self.take_instance_id();
            h.sample_set_looping(s, looping);
            update(h, n, |d| {
                d.instance_id = Some(id);
                d.instance_index = Some(index);
            });
            h.node_reference(n);
            if looping {
                let offset = self.random_offset(h, s);
                h.set_sample_offset(s, offset);
            }
            let cat = self.category_of(h, sample_id);
            self.add_category_instances(cat, 1);
            update(h, n, |d| d.place = Place::On(channel));
            self.occupy_channel(h, channel, n);
            let _ = Self::node_set_volume(h, n, volume);
            let _ = Self::node_set_pan(h, n, pan);
            let _ = Self::node_set_pitch(h, n, pitch);
            h.play_channel(channel);
            return Some(n);
        }
        None
    }

    /// `RegisterOneShotSound`: remembers a playing or paused instance (with a sample) to unload once it stops.
    pub fn register_one_shot(&mut self, h: &impl Host, sample_id: SampleId, instance_id: InstanceId) {
        if let Some(n) = self.find_instance(h, instance_id) {
            if let Some(s) = h.node(n).sample {
                self.one_shots.push(OneShot { sample: s, sample_id, instance_id });
            }
        }
    }

    /// `ReplaceCategoryInstance`: frees the channel of the instance (of the sample, else of its category) closest
    /// to its end; that channel, or an empty channel seen on the way.
    fn replace_category_instance(&mut self, h: &mut impl Host, sample_id: SampleId) -> Option<u32> {
        let mut free = None;
        let category = self.category_of(h, sample_id);
        let mut candidate: Option<Node> = None;
        let mut found_sample = false;
        for i in 0..self.available_channels {
            match self.channels[i as usize] {
                Some(n) => {
                    let d = h.node(n);
                    if d.sample_id == Some(sample_id) {
                        found_sample = true;
                    } else if found_sample || d.category != category {
                        continue;
                    }
                    match candidate {
                        None => candidate = Some(n),
                        Some(c) => {
                            let left = Self::time_left(h, n);
                            if left < Self::time_left(h, c) {
                                candidate = Some(n);
                            }
                        }
                    }
                }
                None => free = Some(i),
            }
        }
        let Some(c) = candidate else { return free };
        let d = h.node(c);
        let Place::On(channel) = d.place else { return free };
        if !h.sample_is_looping(sample_of(h, c)) {
            self.dump_channel(h, channel);
        } else if d.sample_id == Some(sample_id) {
            return free;
        } else {
            self.add_instance_to_paused_queue(h, c);
        }
        Some(channel)
    }

    /// `ReplaceNonLoopingInstance`: frees the channel of the quietest one-shot instance of the sample quieter
    /// than 0.01.
    fn replace_non_looping_instance(&mut self, h: &mut impl Host, sample_id: SampleId) -> Option<u32> {
        let mut channel = None;
        let mut volume = 0.01f32;
        for i in 0..self.available_channels {
            let Some(n) = self.channels[i as usize] else { continue };
            if h.node(n).sample_id == Some(sample_id)
                && !h.sample_is_looping(sample_of(h, n))
                && Self::node_volume(h, n) < volume
            {
                channel = Some(i);
                volume = Self::node_volume(h, n);
            }
        }
        if let Some(channel) = channel {
            self.dump_channel(h, channel);
        }
        channel
    }

    /// One pass of the scavenger thread (the C++ thread waits a second between passes, holding the lock only
    /// here): retires ended or silent channels, detaches the samples of silent paused instances, and restarts the
    /// loudest paused instances (by category priority, then the node's volume) on the free channels.
    // `!(v < 0.01)` and `!(v > 0.01)` as the C++ wrote them: a NaN volume takes the same branch
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn scavenge(&mut self, h: &mut impl Host, muted: bool) {
        let count = self.available_channels;
        let mut free: Vec<u32> = Vec::with_capacity(count as usize);
        for i in 0..count {
            let Some(n) = self.channels[i as usize] else {
                free.push(i);
                continue;
            };
            let s = sample_of(h, n);
            if (Self::node_volume(h, n) < 0.01 || h.playback_state(s) == ChannelState::Idle) && !h.sample_is_looping(s)
            {
                self.dump_channel(h, i);
                free.push(i);
            } else if h.sample_is_looping(s)
                && h.node(n).place == Place::On(i)
                && (muted || Self::node_volume(h, n) < 0.01)
            {
                self.add_instance_to_paused_queue(h, n);
                free.push(i);
            }
        }
        let paused_count = if muted { 0 } else { self.paused.len() };
        for j in 0..paused_count {
            let n = self.paused[j];
            let d = h.node(n);
            let Some(s) = d.sample else { continue };
            if !(h.sample_volume(s) < 0.01) {
                continue;
            }
            update(h, n, |d| d.place = Place::Paused);
            h.sample_forget_channel(s);
            let _ = h.sample_set_volume(s, 0.0);
            let instances = d.sample_id.and_then(|id| self.sounds.get_mut(id.index())?.instances.as_mut());
            if let (Some(index), Some(instances)) = (d.instance_index, instances) {
                let fresh = h.node_new();
                instances[index] = fresh;
                update(h, fresh, |f| {
                    f.sample = Some(s);
                    f.sample_id = d.sample_id;
                    f.category = d.category;
                    f.max_instances = d.max_instances;
                });
                h.node_dereference(n);
            }
            update(h, n, |d| {
                d.instance_index = None;
                d.sample = None;
            });
        }
        let mut free_count = free.len();
        if muted || self.paused.is_empty() || free_count == 0 {
            return;
        }
        let paused_size = self.paused.len();
        let mut keyed: Vec<(Node, u32, f32)> = self
            .paused
            .iter()
            .map(|&n| {
                let d = h.node(n);
                (n, self.category_priority(d.category), d.volume)
            })
            .collect();
        msvc_sort::sort_by(&mut keyed, |a, b| a.1 > b.1 || (a.1 == b.1 && a.2 < b.2));
        self.paused = keyed.into_iter().map(|k| k.0).collect();
        let mut free_index = free_count.wrapping_sub(1);
        for j in (0..paused_size).rev() {
            if free_count == 0 {
                break;
            }
            let n = self.paused[j];
            let d = h.node(n);
            let volume = d.sample.map_or(d.volume, |s| h.sample_volume(s));
            if !(volume > 0.01) {
                continue;
            }
            let channel = free[free_index];
            if let Some(s) = d.sample {
                let offset = self.random_offset(h, s);
                h.set_sample_offset(s, offset);
                let _ = h.set_channel_sample(channel, s);
                h.play_channel(channel);
                update(h, n, |d| d.place = Place::On(channel));
                self.occupy_channel(h, channel, n);
                self.paused.remove(j);
                free_count -= 1;
                free_index = free_index.wrapping_sub(1);
                self.forget_paused(h.node(n).instance_id);
                h.node_dereference(n);
                h.node_dereference(n);
            } else {
                let Some(sample_id) = d.sample_id else { continue };
                let max = self.max_instances(sample_id);
                for k in 0..max as usize {
                    let other = self.sounds[sample_id.index()].instances.as_ref().unwrap()[k];
                    if h.node(other).place != Place::Off {
                        continue;
                    }
                    let Some(s) = h.node(other).sample else { continue };
                    update(h, n, |d| d.sample = Some(s));
                    update(h, other, |d| d.sample = None);
                    h.sample_set_looping(s, true);
                    update(h, n, |d| {
                        d.instance_index = Some(k);
                        d.place = Place::On(channel);
                    });
                    self.occupy_channel(h, channel, n);
                    let f = h.node(n);
                    let _ = Self::node_set_volume(h, n, f.volume);
                    let f = h.node(n);
                    let _ = Self::node_set_pan(h, n, f.pan);
                    let f = h.node(n);
                    let _ = Self::node_set_pitch(h, n, f.pitch);
                    let offset = self.random_offset(h, s);
                    h.set_sample_offset(s, offset);
                    let _ = h.set_channel_sample(channel, s);
                    h.play_channel(channel);
                    h.node_dereference(other);
                    self.sounds[sample_id.index()].instances.as_mut().unwrap()[k] = n;
                    h.node_reference(n);
                    h.node_dereference(n);
                    self.paused.remove(j);
                    free_count -= 1;
                    free_index = free_index.wrapping_sub(1);
                    self.forget_paused(h.node(n).instance_id);
                    h.node_dereference(n);
                    break;
                }
            }
        }
    }

    /// `SetMaxChannels`: pauses the looping instances and stops the others, recreates the mixer's channels and
    /// recomputes each category's instance limit.
    /// [`SoundError::Failed`] for no channels, [`SoundError::Mixer`] when the mixer could not make them.
    pub fn set_max_channels(&mut self, h: &mut impl Host, count: u32) -> Result<(), SoundError> {
        if count == 0 {
            return Err(SoundError::Failed);
        }
        if count == self.available_channels {
            return Ok(());
        }
        for i in 0..self.channels.len() {
            let Some(n) = self.channels[i] else { continue };
            if h.sample_is_looping(sample_of(h, n)) {
                self.add_instance_to_paused_queue(h, n);
            } else {
                self.dump_channel(h, i as u32);
            }
        }
        h.destroy_channels();
        let result = h.create_channels(count);
        self.available_channels = count;
        for n in std::mem::take(&mut self.channels).into_iter().flatten() {
            h.node_dereference(n);
        }
        self.channels = vec![None; count as usize];
        for i in 0..self.categories.len() {
            let percentage = self.categories[i].as_ref().map_or(1.0, |c| c.percentage);
            self.set_category_percentage(CategoryId(i as u32), percentage);
        }
        Ok(result?)
    }

    /// `Stop(instance)`: stops the playing or paused instance and frees its channel or queue slot, or with
    /// `let_finish` only ends its looping so that it plays out.
    pub fn stop(&mut self, h: &mut impl Host, instance_id: InstanceId, let_finish: bool) {
        if let Some((n, channel)) = self.playing_instance(h, instance_id) {
            let s = sample_of(h, n);
            if !let_finish {
                h.stop_sample(s);
                h.set_sample_offset(s, 0);
                update(h, n, |d| d.place = Place::Off);
                self.add_category_instances(h.node(n).category, -1);
                self.release_channel(h, channel);
            } else {
                h.sample_set_looping(s, false);
            }
        } else if let Some((n, index)) = self.paused_index(h, instance_id) {
            let d = h.node(n);
            match d.sample {
                Some(s) if let_finish => h.sample_set_looping(s, false),
                Some(s) => {
                    h.stop_sample(s);
                    h.set_sample_offset(s, 0);
                    update(h, n, |d| d.place = Place::Off);
                    self.add_category_instances(d.category, -1);
                    self.paused.remove(index);
                    self.paused_instances.remove(&instance_id);
                    h.node_dereference(n);
                    h.node_dereference(n);
                }
                None => {
                    self.add_category_instances(d.category, -1);
                    self.paused.remove(index);
                    self.paused_instances.remove(&instance_id);
                    h.node_dereference(n);
                    h.node_dereference(n);
                }
            }
        }
    }

    /// `StopAllOneShotSounds`: stops and unloads every remembered one-shot sound.
    pub fn stop_all_one_shots(&mut self, h: &mut impl Host) {
        while !self.one_shots.is_empty() {
            let o = self.one_shots[0];
            self.stop(h, o.instance_id, false);
            let _ = self.unload(h, o.sample_id);
            self.one_shots.remove(0);
        }
    }

    /// `Unload`: one load of the sample; the last drops its paused instances, frees its channels and deletes its
    /// instances and samples. Fails for an unknown or unloaded sample.
    pub fn unload(&mut self, h: &mut impl Host, sample_id: SampleId) -> Result<(), SoundError> {
        let sound = self.sounds.get_mut(sample_id.index()).filter(|s| s.instances.is_some());
        let sound = sound.ok_or(SoundError::Failed)?;
        if sound.load_count > 1 {
            sound.load_count -= 1;
            return Ok(());
        }
        sound.load_count = 0;
        let mut i = 0;
        while i < self.paused.len() {
            let n = self.paused[i];
            let d = h.node(n);
            if d.sample_id == Some(sample_id) {
                self.add_category_instances(d.category, -1);
                self.paused.remove(i);
                self.forget_paused(d.instance_id);
                h.node_dereference(n);
                h.node_dereference(n);
            } else {
                i += 1;
            }
        }
        for i in 0..self.available_channels {
            if let Some(n) = self.channels[i as usize] {
                if h.node(n).sample_id == Some(sample_id) {
                    self.dump_channel(h, i);
                }
            }
        }
        if let Some(insts) = self.sounds[sample_id.index()].instances.take() {
            for n in insts {
                if let Some(s) = h.node(n).sample {
                    h.sample_delete(s);
                }
                update(h, n, |d| d.sample = None);
                h.node_dereference(n);
            }
        }
        Ok(())
    }

    /// `UpdateOneShotSounds` (the scavenger, before each wait): unloads the one-shot sounds whose channel stopped.
    pub fn update_one_shots(&mut self, h: &mut impl Host) {
        let mut i = 0;
        while i < self.one_shots.len() {
            let o = self.one_shots[i];
            if h.playback_state(o.sample) == ChannelState::Playing {
                i += 1;
            } else {
                let _ = self.unload(h, o.sample_id);
                self.one_shots.remove(i);
            }
        }
    }

    // The public queries and setters by instance id (`find_instance`) or by node.

    /// `GetIsLooping(node)`: a node without a sample counts as looping.
    pub fn node_is_looping(h: &impl Host, n: Node) -> bool {
        h.node(n).sample.is_none_or(|s| h.sample_is_looping(s))
    }

    pub fn is_looping(&self, h: &impl Host, instance_id: InstanceId) -> bool {
        self.find_instance(h, instance_id).is_some_and(|n| Self::node_is_looping(h, n))
    }

    /// `GetIsPlaying(node)`: its sample is on a mixer channel. (The original did not count the first channel, 0: an
    /// alarm playing there did not keep the next one from playing over it.)
    pub fn node_is_playing(h: &impl Host, n: Node) -> bool {
        h.node(n).sample.is_some_and(|s| h.sample_channel(s).is_some())
    }

    pub fn is_playing(&self, h: &impl Host, instance_id: InstanceId) -> bool {
        self.find_instance(h, instance_id).is_some_and(|n| Self::node_is_playing(h, n))
    }

    pub fn node_pan(h: &impl Host, n: Node) -> f32 {
        let d = h.node(n);
        d.sample.map_or(d.pan, |s| h.sample_pan(s))
    }

    pub fn pan(&self, h: &impl Host, instance_id: InstanceId) -> f32 {
        self.find_instance(h, instance_id).map_or(0.0, |n| Self::node_pan(h, n))
    }

    pub fn node_pitch(h: &impl Host, n: Node) -> f32 {
        let d = h.node(n);
        d.sample.map_or(d.pitch, |s| h.sample_pitch(s))
    }

    /// `GetPitch(instance)`: 1 without such an instance (the node form gives 0 for a null node).
    pub fn pitch(&self, h: &impl Host, instance_id: InstanceId) -> f32 {
        self.find_instance(h, instance_id).map_or(1.0, |n| Self::node_pitch(h, n))
    }

    pub fn sample_id(&self, h: &impl Host, instance_id: InstanceId) -> Option<SampleId> {
        h.node(self.find_instance(h, instance_id)?).sample_id
    }

    /// `GetSampleRate(instance)`: a sample-less instance takes the rate of its sound's first instance.
    pub fn sample_rate(&self, h: &impl Host, instance_id: InstanceId) -> u32 {
        let Some(n) = self.find_instance(h, instance_id) else { return 0 };
        let d = h.node(n);
        match d.sample {
            Some(s) => h.sample_rate(s),
            None => {
                let first = d.sample_id.and_then(|id| h.node(self.instances(id)?[0]).sample);
                first.map_or(0, |s| h.sample_rate(s))
            }
        }
    }

    /// `GetTimeLeftInMilli(instance)`: 0 without such an instance (or without a sample, where the C++
    /// read through a null sample).
    pub fn time_left_of(&self, h: &mut impl Host, instance_id: InstanceId) -> PlayTime {
        match self.find_instance(h, instance_id) {
            Some(n) if h.node(n).sample.is_some() => Self::time_left(h, n),
            _ => PlayTime::Milliseconds(0),
        }
    }

    /// `GetTotalPlayTimeInMilli(sample)`: the length of the sample's first instance while one of its instances
    /// plays or waits (else 0).
    pub fn total_play_time_of(&self, h: &mut impl Host, sample_id: SampleId) -> PlayTime {
        if self.number_of_instances(h, sample_id) == 0 {
            return PlayTime::Milliseconds(0);
        }
        let n = self.instances(sample_id).unwrap()[0];
        if h.node(n).sample.is_none() {
            return PlayTime::Milliseconds(0);
        }
        Self::total_play_time(h, n)
    }

    /// `GetVolume2(instance)`: 1 without such an instance.
    pub fn volume(&self, h: &impl Host, instance_id: InstanceId) -> f32 {
        self.find_instance(h, instance_id).map_or(1.0, |n| Self::node_volume(h, n))
    }

    /// `SetVolume2(instance)`: on the sample and, unlike pan and pitch, on the node too.
    pub fn set_volume(&self, h: &mut impl Host, instance_id: InstanceId, v: f32) -> Result<(), SoundError> {
        let Some(n) = self.find_instance(h, instance_id) else { return Ok(()) };
        let r = match h.node(n).sample {
            Some(s) => Ok(h.sample_set_volume(s, v)?),
            None => Ok(()),
        };
        update(h, n, |d| d.volume = v);
        r
    }

    pub fn set_pan(&self, h: &mut impl Host, instance_id: InstanceId, v: f32) -> Result<(), SoundError> {
        self.find_instance(h, instance_id).map_or(Ok(()), |n| Self::node_set_pan(h, n, v))
    }

    pub fn set_pitch(&self, h: &mut impl Host, instance_id: InstanceId, v: f32) -> Result<(), SoundError> {
        self.find_instance(h, instance_id).map_or(Ok(()), |n| Self::node_set_pitch(h, n, v))
    }

    /// `SetSoundParameters(node)`: the node's volume, pitch and pan, then the sample's; the first sample error.
    pub fn node_set_parameters(
        h: &mut impl Host,
        n: Node,
        volume: f32,
        pan: f32,
        pitch: f32,
    ) -> Result<(), SoundError> {
        update(h, n, |d| {
            d.volume = volume;
            d.pitch = pitch;
            d.pan = pan;
        });
        let Some(s) = h.node(n).sample else { return Ok(()) };
        h.sample_set_volume(s, volume)?;
        h.sample_set_pitch(s, pitch)?;
        Ok(h.sample_set_pan(s, pan)?)
    }

    pub fn set_parameters(
        &self,
        h: &mut impl Host,
        instance_id: InstanceId,
        volume: f32,
        pan: f32,
        pitch: f32,
    ) -> Result<(), SoundError> {
        self.find_instance(h, instance_id).map_or(Ok(()), |n| Self::node_set_parameters(h, n, volume, pan, pitch))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::fake::Fake;

    fn loaded(h: &mut Fake, m: &mut SoundManager, name: &str, cat: u32, max: u32, len: u32) -> SampleId {
        h.add_file(name, len, 1000);
        m.load(h, name.as_bytes(), CategoryId(cat), max).expect("a file of the fake's")
    }

    #[test]
    fn new_gives_every_category_every_channel() {
        let m = SoundManager::new(3, 8);
        assert_eq!(m.channels.len(), 8);
        for c in &m.categories {
            let c = c.unwrap();
            assert_eq!(
                (c.max_instances, c.number_of_instances, c.priority, c.percentage),
                (8, 0, LOWEST_PRIORITY, 1.0)
            );
        }
    }

    #[test]
    fn category_percentage_rounds_half_even_and_keeps_one_channel() {
        let mut m = SoundManager::new(1, 5);
        assert_eq!(m.set_category_percentage(CategoryId(0), 0.5), 2); // 2.5 -> 2
        assert_eq!(m.set_category_percentage(CategoryId(0), 0.7), 4); // 3.5 -> 4
        assert_eq!(m.set_category_percentage(CategoryId(0), 0.0), 1);
        assert_eq!(m.set_category_priority(CategoryId(0), 3), Ok(()));
        assert_eq!(m.set_category_priority(CategoryId(7), 3), Err(SoundError::NoCategory));
        assert_eq!(SoundError::NoCategory.code(), -1);
        assert_eq!(m.category_priority(Some(CategoryId(0))), 3);
        assert_eq!(m.category_priority(Some(CategoryId(9))), LOWEST_PRIORITY);
    }

    #[test]
    fn load_refuses_bad_arguments_and_missing_files() {
        let mut h = Fake::default();
        let mut m = SoundManager::new(2, 4);
        assert_eq!(m.load(&mut h, b"none.wav", CategoryId(0), 1), None);
        h.add_file("a.wav", 100, 1000);
        assert_eq!(m.load(&mut h, b"a.wav", CategoryId(2), 1), None);
        assert_eq!(m.load(&mut h, b"a.wav", CategoryId(0), 0), None);
        assert_eq!(m.load(&mut h, b"a.wav", CategoryId(0), 9), Some(SampleId(0)));
        // at most one instance per channel; a reload adds a load, not a sound
        assert_eq!(m.sounds[0].instances.as_ref().unwrap().len(), 4);
        assert_eq!(m.load(&mut h, b"a.wav", CategoryId(0), 1), Some(SampleId(0)));
        assert_eq!(m.sounds[0].load_count, 2);
        assert_eq!(h.live_nodes(), 4);
    }

    #[test]
    fn a_sound_on_the_first_channel_is_playing() {
        let mut h = Fake::default();
        let mut m = SoundManager::new(1, 4);
        let s = loaded(&mut h, &mut m, "a.wav", 0, 1, 100);
        let n = m.play(&mut h, s, 0.5, 0.0, 1.0, false).unwrap();
        assert_eq!(h.node(n).place, Place::On(0));
        assert!(SoundManager::node_is_playing(&h, n));
        let id = h.node(n).instance_id.unwrap();
        m.stop(&mut h, id, false);
        assert!(!SoundManager::node_is_playing(&h, n));
    }

    #[test]
    fn play_takes_free_channels_then_replaces_the_quietest_one_shot() {
        let mut h = Fake::default();
        let mut m = SoundManager::new(1, 4);
        let s = loaded(&mut h, &mut m, "a.wav", 0, 2, 100);
        let a = m.play(&mut h, s, 0.005, 0.0, 1.0, false).unwrap();
        let b = m.play(&mut h, s, 0.002, 0.0, 1.0, false).unwrap();
        h.node_dereference(a);
        h.node_dereference(b);
        assert_eq!(m.channels.iter().flatten().count(), 2);
        // both instances in use: the quieter one (b, channel 1) is dumped and replayed
        let c = m.play(&mut h, s, 0.5, 0.0, 1.0, false).unwrap();
        assert_eq!(h.node(c).place, Place::On(1));
        assert_eq!(h.node(c).instance_id, Some(InstanceId(2)));
        h.node_dereference(c);
        // a silent one-shot is not played at all
        assert!(m.play(&mut h, s, 0.0, 0.0, 1.0, false).is_none());
        assert!(m.play(&mut h, SampleId(9), 1.0, 0.0, 1.0, false).is_none());
        let counts = PlayCounts { asked: 3, played: 2, replaced: 1, paused: 0, dropped: 0 };
        assert_eq!(m.play_counts().collect::<Vec<_>>(), [(s, counts)]);
    }

    #[test]
    fn looping_without_a_channel_waits_paused_and_the_scavenger_starts_it() {
        let mut h = Fake::default();
        let mut m = SoundManager::new(1, 1);
        let s = loaded(&mut h, &mut m, "a.wav", 0, 1, 100);
        let t = loaded(&mut h, &mut m, "b.wav", 0, 1, 100);
        let a = m.play(&mut h, s, 0.5, 0.0, 1.0, false).unwrap();
        let b = m.play(&mut h, t, 0.5, 0.0, 1.0, true).unwrap();
        assert_eq!(h.node(b).place, Place::Paused);
        assert!(h.node(b).sample.is_some());
        assert_eq!(m.paused, vec![b]);
        assert_eq!(m.paused_instances.get(&h.node(b).instance_id.unwrap()), Some(&b));
        let counts = PlayCounts { asked: 1, paused: 1, ..Default::default() };
        assert!(m.play_counts().any(|of| of == (t, counts)));
        // the one-shot ends: the scavenger frees its channel and starts the looping sound there
        h.set_state(h.channel_of(h.node(a).sample.unwrap()).unwrap(), ChannelState::Idle);
        m.scavenge(&mut h, false);
        assert_eq!(h.node(b).place, Place::On(0));
        assert!(m.paused.is_empty() && m.paused_instances.is_empty());
        assert_eq!(m.channels[0], Some(b));
        // muted: the looping sound goes back to the queue and stays there
        m.scavenge(&mut h, true);
        assert_eq!(m.paused, vec![b]);
        m.scavenge(&mut h, true);
        assert_eq!(m.paused, vec![b]);
        h.node_dereference(a);
        h.node_dereference(b);
    }

    #[test]
    fn stop_and_unload_release_every_reference() {
        let mut h = Fake::default();
        let mut m = SoundManager::new(1, 2);
        let s = loaded(&mut h, &mut m, "a.wav", 0, 2, 100);
        let a = m.play(&mut h, s, 0.5, 0.0, 1.0, true).unwrap();
        let id = h.node(a).instance_id.unwrap();
        assert!(m.is_looping(&h, id));
        m.stop(&mut h, id, false);
        assert!(m.channels.iter().all(|c| c.is_none()));
        assert_eq!(m.categories[0].unwrap().number_of_instances, 0);
        h.node_dereference(a);
        assert_eq!(m.unload(&mut h, s), Ok(()));
        assert_eq!(h.live_nodes(), 0);
        assert_eq!(h.live_samples(), 0);
        assert_eq!(m.unload(&mut h, s), Err(SoundError::Failed));
        assert_eq!(m.unload(&mut h, SampleId(5)), Err(SoundError::Failed));
        assert_eq!(SoundError::Failed.code(), FAILED);
    }

    #[test]
    fn queries_without_an_instance_give_the_defaults() {
        let mut h = Fake::default();
        let m = SoundManager::new(1, 2);
        let id = InstanceId(3);
        assert!(!m.is_looping(&h, id) && !m.is_playing(&h, id));
        assert_eq!((m.pan(&h, id), m.pitch(&h, id), m.volume(&h, id)), (0.0, 1.0, 1.0));
        assert_eq!((m.sample_id(&h, id), m.sample_rate(&h, id)), (None, 0));
        let nothing = PlayTime::Milliseconds(0);
        assert_eq!((m.time_left_of(&mut h, id), m.total_play_time_of(&mut h, SampleId(3))), (nothing, nothing));
        assert_eq!(m.set_volume(&mut h, id, 0.5), Ok(()));
    }

    #[test]
    fn the_engine_s_none_is_no_id() {
        assert_eq!((SampleId::from_raw(u32::MAX), InstanceId::from_raw(u32::MAX)), (None, None));
        assert_eq!(SampleId::from_raw(0).map(SampleId::raw), Some(0));
        assert_eq!(InstanceId::from_raw(7).map(InstanceId::raw), Some(7));
        let mut m = SoundManager::new(1, 1);
        m.next_instance_id = InstanceId(u32::MAX - 1);
        let ids: Vec<u32> = (0..3).map(|_| m.take_instance_id().raw()).collect();
        assert_eq!(ids, [u32::MAX - 1, 0, 1], "never the engine's none");
    }

    #[test]
    fn set_max_channels_rebuilds_the_channels() {
        let mut h = Fake::default();
        let mut m = SoundManager::new(2, 4);
        m.set_category_percentage(CategoryId(1), 0.5);
        assert_eq!(m.set_max_channels(&mut h, 0), Err(SoundError::Failed));
        assert_eq!(m.set_max_channels(&mut h, 4), Ok(()));
        assert_eq!(m.set_max_channels(&mut h, 10), Ok(()));
        assert_eq!(m.channels.len(), 10);
        assert_eq!(m.categories[0].unwrap().max_instances, 10);
        assert_eq!(m.categories[1].unwrap().max_instances, 5);
    }

    #[test]
    fn random_offsets_follow_the_manager_s_own_series() {
        // URandom(0) -> seed 1, the generator's first value times the length, rounded half to even
        let mut h = Fake::default();
        let mut m = SoundManager::new(1, 1);
        let s = loaded(&mut h, &mut m, "a.wav", 0, 1, 1000);
        let n = m.play(&mut h, s, 1.0, 0.0, 1.0, true).unwrap();
        let mut r = URandom::new(0);
        let want = float_to_long(r.generate() * 1000.0) as u32;
        assert_eq!(h.offset_of(h.node(n).sample.unwrap()), Some(want));
        h.node_dereference(n);
    }
}
