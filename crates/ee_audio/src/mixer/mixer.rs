//! Channels and mixing, as the C++ `Mixer.cpp` (linear interpolation, per-side gains, loop by `fmod`, the master
//! volume over the effects, the music added after the effects' gain), and the samples the channels play.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use parking_lot::{Mutex, MutexGuard};

use super::device::{s16_to_f32, u8_to_f32};

/// A sample of a mixer: its slot, counted from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample(pub usize);

/// The music added to the effects: called for the next interleaved stereo frames, silent on entry, on the device's
/// thread.
pub type MusicSource = Box<dyn FnMut(&mut [f32]) + Send>;

/// Why the mixer refused a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixerRefusal {
    /// The channel plays already, or the channels exist already.
    ChannelBusy,
    /// The channel holds no sample.
    NoSample,
    /// The channel plays another sample.
    ChannelPlaying,
    /// No such channel, or a volume outside 0 to 1.
    BadParameter,
    /// The sample is on another channel.
    SampleOnOtherChannel,
}

impl MixerRefusal {
    /// The plug-in's code of the original (`SPIM*`), which a few callers pass on.
    pub const fn code(self) -> i32 {
        match self {
            MixerRefusal::ChannelBusy => 2,
            MixerRefusal::NoSample => 3,
            MixerRefusal::ChannelPlaying => 5,
            MixerRefusal::BadParameter => 10,
            MixerRefusal::SampleOnOtherChannel => 13,
        }
    }
}

/// What a channel does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelState {
    Playing,
    /// Empty, or its sample ended.
    Idle,
    /// No such channel.
    Missing,
}

/// The most channels the game may create.
pub const MAXIMUM_CHANNELS: u32 = 32;

/// The player's settings of the whole output. They are set before the mixer starts and while it plays, and the
/// device's thread reads the volume without a lock.
#[derive(Debug)]
pub struct OutputSettings {
    /// The volume's bits.
    volume: AtomicU32,
    muted: AtomicBool,
    device: Mutex<String>,
}

impl Default for OutputSettings {
    fn default() -> Self {
        OutputSettings {
            volume: AtomicU32::new(1.0f32.to_bits()),
            muted: AtomicBool::new(false),
            device: Mutex::default(),
        }
    }
}

impl OutputSettings {
    pub fn set_volume(&self, volume: f32) {
        self.volume.store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }
    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }
    pub fn set_device(&self, name: &str) {
        *self.device.lock() = name.to_string();
    }
    /// The chosen device's name (empty: the system's default).
    pub fn device(&self) -> String {
        self.device.lock().clone()
    }
    fn volume(&self) -> f32 {
        f32::from_bits(self.volume.load(Ordering::Relaxed))
    }
    /// The gain over the mix: the volume, or silence.
    fn gain(&self) -> f32 {
        if self.muted.load(Ordering::Relaxed) {
            0.0
        } else {
            self.volume()
        }
    }
}

/// A wave's values in the narrowest form that gives every one of them back exactly. The sounds are nearly all 8 bit
/// and all stay loaded, so floats would take four times their files.
#[derive(Debug, PartialEq)]
enum Wave {
    Bytes(Vec<u8>),
    Words(Vec<i16>),
    Floats(Vec<f32>),
}

impl Wave {
    fn new(pcm: Vec<f32>) -> Wave {
        // The casts saturate; a value they change fails the comparison.
        fn narrow<T: Copy>(pcm: &[f32], to: impl Fn(f32) -> T, back: impl Fn(T) -> f32) -> Option<Vec<T>> {
            // Not collected into an `Option`: that Vec could keep twice the room it needs.
            let mut wave = Vec::with_capacity(pcm.len());
            for &v in pcm {
                wave.push(to(v));
                if back(to(v)).to_bits() != v.to_bits() {
                    return None;
                }
            }
            Some(wave)
        }
        if let Some(bytes) = narrow(&pcm, |v| ((v + 1.0) * 127.5).round() as u8, u8_to_f32) {
            return Wave::Bytes(bytes);
        }
        match narrow(&pcm, |v| (v * 32768.0) as i16, s16_to_f32) {
            Some(words) => Wave::Words(words),
            None => Wave::Floats(pcm),
        }
    }
}

/// A loaded sample's decoded audio (reference counted across a sample and its duplicates).
pub struct SampleData {
    /// Interleaved, `channels` (1 or 2) per frame.
    wave: Wave,
    pub frames: u32,
    pub channels: u32,
    pub rate: u32,
    /// Bytes per frame of the file's own format (offsets, granularity).
    pub frame_bytes: u32,
}

impl SampleData {
    /// Builds a sample from an interleaved decoded block of `file_channels` per frame, keeping the first two
    /// channels. `None` when there are no frames (the C++ `Decode`'s failure).
    pub fn new(file: &[u8], pcm: &[f32], file_channels: u32, rate: u32) -> Option<Arc<SampleData>> {
        let channels = file_channels.min(2);
        if channels == 0 {
            return None;
        }
        let frames = pcm.len() / file_channels as usize;
        let mut kept = Vec::with_capacity(frames * channels as usize);
        for frame in pcm.chunks_exact(file_channels as usize) {
            kept.extend_from_slice(&frame[..channels as usize]);
        }
        if kept.is_empty() {
            return None;
        }
        Some(Arc::new(SampleData {
            frames: frames as u32,
            channels,
            rate,
            frame_bytes: file_frame_bytes(file, file_channels),
            wave: Wave::new(kept),
        }))
    }

    /// A file's wave (None: no sound file, or an empty one).
    pub fn decode(file: &[u8]) -> Option<Arc<SampleData>> {
        let decoded = super::device::decode(file)?;
        SampleData::new(file, &decoded.pcm, decoded.channels, decoded.rate)
    }

    /// The sample without its audio, for a mixer that only advances: its length still ends its channel.
    pub fn unheard(&self) -> Arc<SampleData> {
        Arc::new(SampleData { wave: Wave::Bytes(Vec::new()), ..*self })
    }

    #[cfg(test)]
    fn tone_value(i: u32) -> f32 {
        (i64::from(i) * 7 % 200 - 100) as f32 / 128.0
    }

    #[cfg(test)]
    pub(crate) fn tone(frames: u32, channels: u32, rate: u32) -> Arc<SampleData> {
        let pcm = (0..frames * channels).map(SampleData::tone_value).collect();
        Arc::new(SampleData { wave: Wave::new(pcm), frames, channels, rate, frame_bytes: channels * 2 })
    }
}

/// Bytes per frame of the file's own format: a WAV's block alignment, 2 bytes per channel otherwise.
pub fn file_frame_bytes(data: &[u8], channels: u32) -> u32 {
    if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WAVE" {
        let mut i = 12usize;
        while i + 8 <= data.len() {
            let size = u32::from_le_bytes([data[i + 4], data[i + 5], data[i + 6], data[i + 7]]);
            if &data[i..i + 4] == b"fmt " && i + 22 <= data.len() {
                return u32::from(data[i + 20]) | u32::from(data[i + 21]) << 8;
            }
            i = i.saturating_add(8usize.saturating_add(size as usize).saturating_add(size as usize & 1));
        }
    }
    2 * channels
}

#[derive(Clone, Default)]
struct Channel {
    sample: Option<Sample>,
    data: Option<Arc<SampleData>>,
    position: f64,
    step: f64,
    left: f32,
    right: f32,
    playing: bool,
    looping: bool,
}

impl Channel {
    fn set_gains(&mut self, volume: f32, pan: f32) {
        let pan = pan.clamp(-1.0, 1.0);
        self.left = volume * if pan > 0.0 { 1.0 - pan } else { 1.0 };
        self.right = volume * if pan < 0.0 { 1.0 + pan } else { 1.0 };
    }

    fn set_step(&mut self, pitch: f32, device_rate: u32) {
        self.step = match &self.data {
            Some(data) if device_rate != 0 => f64::from(data.rate) * f64::from(pitch) / f64::from(device_rate),
            _ => 0.0,
        };
    }
}

/// A sample: its wave, shared with its duplicates, and its playing state.
#[derive(Clone)]
struct SampleSlot {
    /// None: its file could not be read or decoded.
    data: Option<Arc<SampleData>>,
    pan: f32,
    pitch: f32,
    volume: f32,
    looping: bool,
    channel: Option<u32>,
}

/// What a sample is and does, as [`Mixer::sample`] read it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleState {
    pub pan: f32,
    pub pitch: f32,
    pub volume: f32,
    pub looping: bool,
    pub channel: Option<u32>,
    /// The wave's frames and rate (0 without one).
    pub frames: u32,
    pub rate: u32,
}

/// The samples made and not deleted. A deleted sample's slot goes to the next one made.
#[derive(Default)]
struct Samples(Vec<Option<SampleSlot>>);

impl Samples {
    fn insert(&mut self, sample: SampleSlot) -> Sample {
        if let Some(i) = self.0.iter().position(Option::is_none) {
            self.0[i] = Some(sample);
            return Sample(i + 1);
        }
        self.0.push(Some(sample));
        Sample(self.0.len())
    }
    fn get(&self, s: Sample) -> Option<&SampleSlot> {
        self.0.get(s.0.checked_sub(1)?)?.as_ref()
    }
    fn get_mut(&mut self, s: Sample) -> Option<&mut SampleSlot> {
        self.0.get_mut(s.0.checked_sub(1)?)?.as_mut()
    }
    fn remove(&mut self, s: Sample) -> Option<SampleSlot> {
        self.0.get_mut(s.0.checked_sub(1)?)?.take()
    }
}

struct State {
    channels: Vec<Channel>,
    samples: Samples,
    volume: f32,
    maximum_channels: u32,
    device_rate: u32,
    active: bool,
    limiter: Limiter,
}

impl State {
    /// The sample's channel, when the channel holds it.
    fn channel_of(&mut self, sample: Sample) -> Option<&mut Channel> {
        let index = self.samples.get(sample)?.channel?;
        self.channels.get_mut(index as usize).filter(|c| c.sample == Some(sample))
    }

    /// Empties the channel; its wave, which may be the last reference to it, for the caller to drop unlocked.
    fn stop_channel(&mut self, channel: u32) -> Result<Option<Arc<SampleData>>, MixerRefusal> {
        let c = self.channels.get_mut(channel as usize).ok_or(MixerRefusal::BadParameter)?;
        let sample = c.sample.take().ok_or(MixerRefusal::ChannelBusy)?;
        c.playing = false;
        let data = c.data.take();
        if let Some(s) = self.samples.get_mut(sample) {
            s.channel = None;
        }
        Ok(data)
    }

    fn channel_state(&self, channel: u32) -> ChannelState {
        match self.channels.get(channel as usize) {
            None => ChannelState::Missing,
            Some(c) if c.sample.is_some() && c.playing => ChannelState::Playing,
            Some(_) => ChannelState::Idle,
        }
    }
}

/// Peak above which [`Limiter`] lowers the mix's gain (a little under full scale).
pub const LIMIT: f32 = 0.98;

/// How fast the limiter's gain recovers once the mix is quiet again (seconds to about 63 %).
const LIMITER_RELEASE_SECONDS: f64 = 0.15;

/// The output stage's limiter: instead of the hard clip a plain sum of many voices hit (thirty loud work sounds
/// summed to many times full scale, heard as distortion that buried the short interface sounds), the gain drops
/// at once to keep every frame's peak at [`LIMIT`], and comes back smoothly. A frame at or under the limit with
/// the gain recovered passes unchanged.
#[derive(Clone, Copy, Debug)]
struct Limiter {
    /// Off: the plain clamp of the C++ mixer (its goldens).
    enabled: bool,
    gain: f32,
    /// The per-frame share of the way back to unity gain.
    release: f32,
}

impl Limiter {
    fn new(rate: u32) -> Self {
        let release =
            if rate == 0 { 1.0 } else { 1.0 - (-1.0 / (LIMITER_RELEASE_SECONDS * f64::from(rate))).exp() as f32 };
        Limiter { enabled: true, gain: 1.0, release }
    }

    /// One stereo frame through the limiter.
    fn apply(&mut self, frame: &mut [f32; 2]) {
        let peak = frame.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let target = if peak > LIMIT && self.enabled { LIMIT / peak } else { 1.0 };
        if target <= self.gain {
            self.gain = target;
        } else {
            // Once a release step rounds away, finish it. Otherwise a single loud sample leaves
            // the gain just below unity and every later frame counts as limited, even silence.
            let next = self.gain + (target - self.gain) * self.release;
            self.gain = if next == self.gain { target } else { next };
        }
        for v in frame.iter_mut() {
            *v = (*v * self.gain).clamp(-1.0, 1.0);
        }
    }
}

/// The output stage's levels since the last [`Mixer::take_stats`] (`EE_SOUND_STATS`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MixStats {
    /// Mixed frames.
    pub frames: u64,
    /// Frames the limiter turned down.
    pub limited_frames: u64,
    /// The largest sample before the limiter, and after it.
    pub peak_in: f32,
    pub peak_out: f32,
    /// The most channels playing in one mix.
    pub most_playing: u32,
}

struct Sources {
    music: Option<MusicSource>,
    buffer: Vec<f32>,
}

/// The mixer: the channels, samples and effects' volume under one lock, the music source under its own (so that
/// changing the source waits for the device thread to be out of it, while the music renders without the channels'
/// lock). Both are held only for short work: a wave is decoded before it gets here and freed after the lock.
pub struct Mixer {
    output: Arc<OutputSettings>,
    state: Mutex<State>,
    sources: Mutex<Sources>,
    stats: Mutex<MixStats>,
}

impl Mixer {
    pub fn new(output: Arc<OutputSettings>) -> Self {
        Mixer {
            output,
            state: Mutex::new(State {
                channels: Vec::new(),
                samples: Samples::default(),
                volume: 1.0,
                maximum_channels: 0,
                device_rate: 0,
                active: false,
                limiter: Limiter::new(0),
            }),
            stats: Mutex::new(MixStats::default()),
            sources: Mutex::new(Sources { music: None, buffer: Vec::new() }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock()
    }

    /// The device opened at `rate`: the channel limit applies and the channels are created.
    pub fn activated(&self, rate: u32) {
        let mut state = self.state();
        state.device_rate = rate;
        state.limiter = Limiter::new(rate);
        state.maximum_channels = MAXIMUM_CHANNELS;
        state.active = true;
        if state.channels.is_empty() {
            state.channels = vec![Channel::default(); MAXIMUM_CHANNELS as usize];
        }
    }

    /// The device closed.
    pub fn deactivated(&self) {
        let mut state = self.state();
        state.maximum_channels = 0;
        state.active = false;
    }

    pub fn is_active(&self) -> bool {
        self.state().active
    }

    /// The device's rate, 0 while it is closed.
    pub fn output_rate(&self) -> u32 {
        let state = self.state();
        if state.active {
            state.device_rate
        } else {
            0
        }
    }

    /// `count` channels, or as many as there may be. [`MixerRefusal::ChannelBusy`] when there are some already.
    pub fn create_channels(&self, count: u32) -> Result<(), MixerRefusal> {
        let mut state = self.state();
        if !state.channels.is_empty() {
            return Err(MixerRefusal::ChannelBusy);
        }
        let count = count.min(state.maximum_channels);
        state.channels = vec![Channel::default(); count as usize];
        Ok(())
    }

    /// Every channel emptied and gone.
    pub fn destroy_channels(&self) {
        let mut state = self.state();
        let channels = std::mem::take(&mut state.channels);
        for sample in channels.iter().filter_map(|c| c.sample) {
            if let Some(s) = state.samples.get_mut(sample) {
                s.channel = None;
            }
        }
        drop(state);
        drop(channels);
    }

    pub fn channel_count(&self) -> u32 {
        self.state().channels.len() as u32
    }

    pub fn maximum_channel_count(&self) -> u32 {
        self.state().maximum_channels
    }

    pub fn channel_state(&self, channel: u32) -> ChannelState {
        self.state().channel_state(channel)
    }

    /// Starts the channel's sample from its beginning.
    pub fn play_channel(&self, channel: u32) -> Result<(), MixerRefusal> {
        let mut state = self.state();
        let c = state.channels.get_mut(channel as usize).ok_or(MixerRefusal::BadParameter)?;
        if c.sample.is_none() {
            return Err(MixerRefusal::NoSample);
        }
        if c.playing {
            return Err(MixerRefusal::ChannelBusy);
        }
        // from its beginning, whatever position was set before (as Miles' AIL_start_sample: the random offset
        // SESoundManager gives a looping sound never took effect in the original; main c48163f5e)
        c.position = 0.0;
        c.playing = true;
        Ok(())
    }

    /// Stops the channel and detaches its sample; [`MixerRefusal::ChannelBusy`] when the channel is empty.
    pub fn stop_channel(&self, channel: u32) -> Result<(), MixerRefusal> {
        let freed = self.state().stop_channel(channel)?;
        drop(freed);
        Ok(())
    }

    pub fn stop_all_channels(&self) {
        let mut state = self.state();
        let freed: Vec<_> = (0..state.channels.len() as u32).map(|c| state.stop_channel(c)).collect();
        drop(state);
        drop(freed);
    }

    /// Puts a sample on an idle channel and applies its loop, pan, pitch and volume.
    pub fn set_channel_sample(&self, channel: u32, sample: Sample) -> Result<(), MixerRefusal> {
        let mut state = self.state();
        match state.channel_state(channel) {
            ChannelState::Missing => return Err(MixerRefusal::BadParameter),
            ChannelState::Playing => return Err(MixerRefusal::ChannelPlaying),
            ChannelState::Idle => {}
        }
        match state.samples.get(sample).and_then(|s| s.channel) {
            Some(bound) if bound == channel => return Ok(()),
            Some(_) => return Err(MixerRefusal::SampleOnOtherChannel),
            None => {}
        }
        let freed = state.stop_channel(channel);
        let State { channels, samples, device_rate, .. } = &mut *state;
        let c = &mut channels[channel as usize];
        c.position = 0.0;
        c.playing = false;
        // (a deleted sample plays as one without a wave: silence)
        c.sample = Some(sample);
        if let Some(s) = samples.get_mut(sample) {
            s.channel = Some(channel);
            c.data = s.data.clone();
            c.looping = s.looping;
            c.set_gains(s.volume, s.pan);
            c.set_step(s.pitch, *device_rate);
        }
        drop(state);
        drop(freed);
        Ok(())
    }

    /// A new sample of a wave (None: it could not be loaded): full volume, centred, normal pitch, on no channel.
    pub fn add_sample(&self, data: Option<Arc<SampleData>>) -> Sample {
        let slot = SampleSlot { data, pan: 0.0, pitch: 1.0, volume: 1.0, looping: false, channel: None };
        self.state().samples.insert(slot)
    }

    /// A copy of the sample, on no channel; it shares the wave.
    pub fn duplicate_sample(&self, sample: Sample) -> Option<Sample> {
        let mut state = self.state();
        let copy = SampleSlot { channel: None, ..state.samples.get(sample)?.clone() };
        Some(state.samples.insert(copy))
    }

    /// The sample off its channel and gone.
    pub fn delete_sample(&self, sample: Sample) {
        let mut state = self.state();
        let Some(slot) = state.samples.get(sample) else {
            return;
        };
        let freed = slot.channel.map(|channel| state.stop_channel(channel));
        let slot = state.samples.remove(sample);
        drop(state);
        drop((freed, slot));
    }

    /// What the sample is and does (None: deleted).
    pub fn sample(&self, sample: Sample) -> Option<SampleState> {
        let state = self.state();
        let s = state.samples.get(sample)?;
        let (frames, rate) = s.data.as_ref().map_or((0, 0), |d| (d.frames, d.rate));
        Some(SampleState {
            pan: s.pan,
            pitch: s.pitch,
            volume: s.volume,
            looping: s.looping,
            channel: s.channel,
            frames,
            rate,
        })
    }

    /// The sample's own mark of its channel, without a change to the channel.
    pub fn mark_sample_channel(&self, sample: Sample, channel: Option<u32>) {
        if let Some(s) = self.state().samples.get_mut(sample) {
            s.channel = channel;
        }
    }

    pub fn set_sample_looping(&self, sample: Sample, looping: bool) {
        let mut state = self.state();
        if let Some(s) = state.samples.get_mut(sample) {
            s.looping = looping;
        }
        if let Some(c) = state.channel_of(sample) {
            c.looping = looping;
        }
    }

    /// A change of the sample's volume or pan, and so of its channel's gains.
    fn change_gains(&self, sample: Sample, change: impl FnOnce(&mut SampleSlot)) {
        let mut state = self.state();
        let Some(s) = state.samples.get_mut(sample) else {
            return;
        };
        change(s);
        let (volume, pan) = (s.volume, s.pan);
        if let Some(c) = state.channel_of(sample) {
            c.set_gains(volume, pan);
        }
    }

    pub fn set_sample_pan(&self, sample: Sample, pan: f32) {
        self.change_gains(sample, |s| s.pan = pan);
    }

    pub fn set_sample_volume(&self, sample: Sample, volume: f32) {
        self.change_gains(sample, |s| s.volume = volume);
    }

    pub fn set_sample_pitch(&self, sample: Sample, pitch: f32) {
        let mut state = self.state();
        if let Some(s) = state.samples.get_mut(sample) {
            s.pitch = pitch;
        }
        let device_rate = state.device_rate;
        if let Some(c) = state.channel_of(sample) {
            c.set_step(pitch, device_rate);
        }
    }

    /// Moves the playback to the frame at `offset` bytes of the file's format (nothing without a channel).
    pub fn set_sample_offset(&self, sample: Sample, offset: u32) {
        let mut state = self.state();
        if let Some(c) = state.channel_of(sample) {
            if let Some(data) = c.data.as_ref().filter(|d| d.frame_bytes != 0) {
                c.position = f64::from(offset / data.frame_bytes);
            }
        }
    }

    /// The sample's total and remaining play time in ms (None: it has no channel, or no wave).
    pub fn sample_play_time(&self, sample: Sample) -> Option<(i32, i32)> {
        let mut state = self.state();
        let c = state.channel_of(sample)?;
        let data = c.data.as_ref().filter(|d| d.rate != 0)?;
        let rate = f64::from(data.rate);
        let total = (f64::from(data.frames) * 1000.0 / rate) as i32;
        let position = (c.position * 1000.0 / rate) as i32;
        Some((total, if position < total { total - position } else { 0 }))
    }

    /// The effects' volume.
    pub fn volume(&self) -> f32 {
        self.state().volume
    }

    pub fn set_volume(&self, volume: f32) -> Result<(), MixerRefusal> {
        if !(0.0..=1.0).contains(&volume) {
            return Err(MixerRefusal::BadParameter);
        }
        self.state().volume = volume;
        Ok(())
    }

    /// The music from now on (None: none). When this returns, the device's thread is out of the source before.
    pub fn set_music_source(&self, source: Option<MusicSource>) {
        let before = std::mem::replace(&mut self.sources.lock().music, source);
        drop(before);
    }

    /// The device thread: mixes every playing channel (linear interpolation), then the music.
    pub fn mix(&self, out: &mut [f32]) {
        out.fill(0.0);
        let frames = out.len() / 2;
        let (volume, master);
        let mut playing = 0u32;
        {
            let mut state = self.state();
            for channel in state.channels.iter_mut() {
                let Some(data) = channel.data.take() else {
                    continue;
                };
                // (a NaN step plays on its first frame, as it always did)
                let stands = !channel.playing || data.frames == 0 || channel.step <= 0.0;
                if !stands {
                    playing += 1;
                    render_channel(channel, &data, out, frames);
                }
                channel.data = Some(data);
            }
            volume = state.volume;
            master = self.output.gain();
        }
        let mut sources = self.sources.lock();
        let Sources { music, buffer } = &mut *sources;
        let has_music = music.is_some();
        if let Some(source) = music {
            if buffer.len() < out.len() {
                buffer.resize(out.len(), 0.0);
            }
            buffer[..out.len()].fill(0.0);
            source(&mut buffer[..out.len()]);
        }
        let mut peak_in = 0.0f32;
        for (i, sample) in out.iter_mut().enumerate() {
            let music = if has_music { buffer[i] } else { 0.0 };
            *sample = (*sample * volume + music) * master;
            peak_in = peak_in.max(sample.abs());
        }
        drop(sources);
        let mut limited = 0u64;
        let mut peak_out = 0.0f32;
        {
            let mut state = self.state();
            for frame in out.as_chunks_mut::<2>().0 {
                state.limiter.apply(frame);
                if state.limiter.gain < 1.0 {
                    limited += 1;
                }
                peak_out = peak_out.max(frame[0].abs()).max(frame[1].abs());
            }
        }
        let mut stats = self.stats.lock();
        stats.frames += frames as u64;
        stats.limited_frames += limited;
        stats.peak_in = stats.peak_in.max(peak_in);
        stats.peak_out = stats.peak_out.max(peak_out);
        stats.most_playing = stats.most_playing.max(playing);
    }

    /// What [`Mixer::mix`] of `frames` leaves behind when nobody hears it: every playing channel at the same position
    /// to the bit, stopped at the same frame, and the music source called for the same frames. The levels
    /// ([`Mixer::take_stats`], the limiter's gain) don't move: only the output depends on them.
    pub fn advance(&self, frames: usize) {
        for channel in self.state().channels.iter_mut() {
            let Some(data_frames) = channel.data.as_ref().map(|d| d.frames) else {
                continue;
            };
            if !channel.playing || data_frames == 0 || channel.step <= 0.0 {
                continue;
            }
            advance_channel(channel, f64::from(data_frames), frames);
        }
        let Sources { music, buffer } = &mut *self.sources.lock();
        if let Some(source) = music {
            buffer.clear();
            buffer.resize(2 * frames, 0.0);
            source(buffer);
        }
    }

    /// The levels since the last call, and a fresh count.
    pub fn take_stats(&self) -> MixStats {
        std::mem::take(&mut *self.stats.lock())
    }
}

fn render_channel(channel: &mut Channel, data: &SampleData, out: &mut [f32], frames: usize) {
    match &data.wave {
        Wave::Bytes(wave) => render_wave(channel, data, wave, u8_to_f32, out, frames),
        Wave::Words(wave) => render_wave(channel, data, wave, s16_to_f32, out, frames),
        Wave::Floats(wave) => render_wave(channel, data, wave, |v| v, out, frames),
    }
}

fn render_wave<T: Copy>(
    channel: &mut Channel,
    data: &SampleData,
    wave: &[T],
    value: impl Fn(T) -> f32,
    out: &mut [f32],
    frames: usize,
) {
    let width = data.channels as usize;
    let total = f64::from(data.frames);
    for i in 0..frames {
        if channel.position >= total {
            if !channel.looping {
                channel.playing = false;
                break;
            }
            channel.position %= total;
        }
        let index = channel.position as usize;
        let fraction = (channel.position - index as f64) as f32;
        let next = if index + 1 < data.frames as usize {
            index + 1
        } else if channel.looping {
            0
        } else {
            index
        };
        let a = &wave[index * width..];
        let b = &wave[next * width..];
        let between = |side: usize| value(a[side]) + (value(b[side]) - value(a[side])) * fraction;
        let left = between(0);
        let right = if width > 1 { between(1) } else { left };
        out[2 * i] += left * channel.left;
        out[2 * i + 1] += right * channel.right;
        channel.position += channel.step;
    }
}

/// `position + step + step ...`, `times` over, with the rounding of each sum.
fn add_repeatedly(position: f64, step: f64, times: usize) -> f64 {
    // The floats between two powers of two are evenly spaced, so there every sum rounds the step to the same number
    // of spaces, and the multiple is exact. Not when the step ends halfway between two of them: those sums round to
    // the even one, so in turns.
    let moved = (position + step) - position;
    let end = position + moved * times as f64;
    let exponent = |v: f64| v.to_bits() >> 52;
    let half_space = (position.next_up() - position) / 2.0;
    if exponent(position) == exponent(end) && (step - moved).abs() != half_space {
        return end;
    }
    (0..times).fold(position, |position, _| position + step)
}

/// [`render_channel`] without the samples: the same additions to the position, whose rounding decides the frame the
/// sound ends on.
fn advance_channel(channel: &mut Channel, total: f64, frames: usize) {
    // The step is positive, so the position never falls: still inside the sample after the last frame, it was
    // inside at each one.
    let end = add_repeatedly(channel.position, channel.step, frames);
    if end < total {
        channel.position = end;
        return;
    }
    for _ in 0..frames {
        if channel.position >= total {
            if !channel.looping {
                channel.playing = false;
                break;
            }
            channel.position %= total;
        }
        channel.position += channel.step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mixer() -> Mixer {
        let m = Mixer::new(Arc::default());
        m.activated(44100);
        m
    }

    fn sample(m: &Mixer, data: &Arc<SampleData>) -> Sample {
        m.add_sample(Some(data.clone()))
    }

    fn state_of(m: &Mixer, s: Sample) -> SampleState {
        m.sample(s).expect("a live sample")
    }

    const GOLDEN: &str = include_str!("golden.txt");

    fn fnv(data: &[f32]) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        for value in data {
            for byte in value.to_le_bytes() {
                h = (h ^ u64::from(byte)).wrapping_mul(0x100000001b3);
            }
        }
        h
    }

    fn check(m: &Mixer, tag: &str) {
        let mut out = vec![0.0f32; 512];
        m.mix(&mut out);
        let t: Vec<&str> =
            GOLDEN.lines().find(|l| l.split('\t').next() == Some(tag)).unwrap().split('\t').collect::<Vec<&str>>();
        assert_eq!(format!("{:016x}", fnv(&out)), t[1], "{tag}");
        let state = m.state();
        for (c, field) in state.channels.iter().zip(&t[10..]) {
            let (position, playing) = field.split_once(',').unwrap();
            assert_eq!(format!("{:.6}", c.position), position, "{tag}");
            assert_eq!(c.playing, playing == "1", "{tag}");
        }
        for (i, field) in t[2..10].iter().enumerate() {
            assert_eq!(format!("{:08x}", out[i].to_bits()), *field, "{tag} sample {i}");
        }
    }

    fn bind(m: &Mixer, c: usize, data: Arc<SampleData>, volume: f32, pan: f32, pitch: f32, looping: bool) {
        let mut state = m.state();
        let device_rate = state.device_rate;
        let channel = &mut state.channels[c];
        channel.sample = Some(Sample(1000 + c));
        channel.data = Some(data);
        channel.position = 0.0;
        channel.playing = true;
        channel.looping = looping;
        channel.set_gains(volume, pan);
        channel.set_step(pitch, device_rate);
    }

    fn golden_setup() -> Mixer {
        let m = Mixer::new(Arc::default());
        m.activated(44100);
        // the tool mixes 4 channels; bind() replaces the first ones, the rest stay empty
        m.state().channels.truncate(4);
        // the C++ clamped the sum where the limiter now turns it down ("two-channels" goes over)
        m.state().limiter.enabled = false;
        m
    }

    #[test]
    fn mix_cases_match_the_cpp() {
        let m = golden_setup();
        bind(&m, 0, SampleData::tone(1000, 1, 22050), 1.0, 0.0, 1.0, false);
        check(&m, "mono-half-rate");

        let m = golden_setup();
        bind(&m, 0, SampleData::tone(1000, 2, 44100), 0.7, -0.5, 1.0, false);
        check(&m, "stereo-pan-left");

        let m = golden_setup();
        bind(&m, 0, SampleData::tone(50, 1, 44100), 1.0, 0.5, 1.25, true);
        check(&m, "mono-loop-short");

        let m = golden_setup();
        bind(&m, 0, SampleData::tone(50, 1, 44100), 1.0, 2.0, 1.0, false);
        check(&m, "mono-clamp-pan-ends-early");

        let m = golden_setup();
        bind(&m, 0, SampleData::tone(1000, 2, 48000), 1.0, -1.5, 0.5, true);
        bind(&m, 1, SampleData::tone(333, 1, 11025), 0.5, 0.0, 3.0, true);
        check(&m, "two-channels");

        let m = golden_setup();
        bind(&m, 0, SampleData::tone(1000, 1, 44100), 1.0, 0.0, 1.0, false);
        m.set_volume(0.5).unwrap();
        m.output.set_volume(0.8);
        check(&m, "volumes");

        let m = golden_setup();
        bind(&m, 0, SampleData::tone(1000, 1, 44100), 1.0, 0.0, 1.0, false);
        m.output.set_muted(true);
        check(&m, "muted");

        let m = golden_setup();
        bind(&m, 0, SampleData::tone(20, 1, 44100), 0.25, 0.0, 1.0, false);
        m.state().channels[0].position = 19.5;
        check(&m, "end-interp");
    }

    #[test]
    fn an_unheard_mix_leaves_every_channel_where_a_heard_one_does() {
        // each call's frames, for both mixers alike
        let (mixed, advanced) = (mixer(), mixer());
        let heard: [Arc<Mutex<Vec<usize>>>; 2] = Default::default();
        for ((m, heard), unheard) in [&mixed, &advanced].into_iter().zip(&heard).zip([false, true]) {
            let heard = Arc::clone(heard);
            m.set_music_source(Some(Box::new(move |frames| {
                assert!(frames.iter().all(|&v| v == 0.0), "a source adds to silence");
                frames.fill(0.5);
                heard.lock().push(frames.len());
            })));
            for c in 0..MAXIMUM_CHANNELS as usize {
                // rates and pitches with rounded steps, short loops (several turns a period) and one frame samples
                let rate = [11025, 22050, 44100, 48000][c % 4];
                let pitch = [1.0, 0.937, 1.063, 3.7, 0.01, 0.0, f32::NAN, 1000.0][c / 4];
                let frames = [1, 7, 480, 4800, 9001][c % 5];
                let tone = SampleData::tone(frames, 1 + c as u32 % 2, rate);
                let data = if unheard { tone.unheard() } else { tone };
                bind(m, c, data, 1.0, 0.0, pitch, c % 3 == 0);
            }
            m.state().channels[5].playing = false;
            m.state().channels[6].data = None;
        }
        let places =
            |m: &Mixer| m.state().channels.iter().map(|c| (c.position.to_bits(), c.playing)).collect::<Vec<_>>();
        for period in 0..300 {
            let frames = [480, 1, 441][period % 3];
            mixed.mix(&mut vec![0.0; 2 * frames]);
            advanced.advance(frames);
            assert_eq!(places(&mixed), places(&advanced), "period {period}");
        }
        assert!(places(&mixed).iter().any(|c| !c.1) && places(&mixed).iter().any(|c| c.1));
        assert_eq!(*heard[0].lock(), *heard[1].lock());
        assert_eq!(heard[0].lock().len(), 300);
    }

    #[test]
    fn repeated_sums_round_like_the_loop() {
        let (mut multiplied, mut seed) = (0, 1u64);
        let mut random = |below: f64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 11) as f64 / (1u64 << 53) as f64 * below
        };
        for case in 0..200_000 {
            let position = [0.0, random(4.0), random(100_000.0), random(100_000.0).floor(), 65_535.9][case % 5];
            let space = position.next_up() - position;
            // the game's steps, and steps of a few spaces: whole, halfway between two (a tie) and near one
            let step = match case / 5 % 5 {
                0 => 22050.0 * f64::from(random(2.0) as f32) / 48000.0,
                1 => space * (random(9.0).floor() + 0.5),
                2 => space * random(3.0),
                3 => (space * (random(9.0).floor() + 0.5)).next_up(),
                _ => random(1.0),
            };
            let times = random(481.0) as usize;
            let looped = (0..times).fold(position, |p, _| p + step);
            let sum = add_repeatedly(position, step, times);
            assert_eq!(sum.to_bits(), looped.to_bits(), "{position:?} + {times} x {step:?}");
            multiplied += usize::from((position.to_bits() ^ sum.to_bits()) >> 52 == 0);
        }
        assert!(multiplied > 100_000);
    }

    #[test]
    fn file_frame_bytes_matches_the_cpp() {
        let t: Vec<&str> = GOLDEN.lines().find(|l| l.starts_with("fileframebytes")).unwrap().split('\t').collect();
        let mut wav = [0u8; 44];
        wav[..4].copy_from_slice(b"RIFF");
        wav[8..12].copy_from_slice(b"WAVE");
        wav[12..16].copy_from_slice(b"fmt ");
        wav[16] = 16;
        wav[20] = 1;
        wav[22] = 2;
        wav[32] = 4;
        wav[34] = 16;
        wav[36..40].copy_from_slice(b"data");
        assert_eq!(file_frame_bytes(&wav, 7).to_string(), t[1]);
        wav[32] = 6;
        assert_eq!(file_frame_bytes(&wav, 7).to_string(), t[2]);
        assert_eq!(file_frame_bytes(&wav[..11], 7).to_string(), t[3]);
        assert_eq!(file_frame_bytes(b"OGGSsomething", 3).to_string(), t[4]);
        let mut wav2 = [0u8; 40];
        wav2[..4].copy_from_slice(b"RIFF");
        wav2[8..12].copy_from_slice(b"WAVE");
        wav2[12..16].copy_from_slice(b"junk");
        wav2[16] = 3;
        wav2[20..23].copy_from_slice(&[9, 9, 9]);
        wav2[24..28].copy_from_slice(b"fmt ");
        wav2[28] = 16;
        wav2[32] = 0;
        assert_eq!(file_frame_bytes(&wav2, 2).to_string(), t[5]);
    }

    #[test]
    fn set_channel_sample_binds_and_applies_the_sample_settings() {
        let m = mixer();
        let data = SampleData::tone(100, 1, 22050);
        let s = sample(&m, &data);
        m.set_sample_pitch(s, 2.0);
        assert_eq!(m.set_channel_sample(3, s), Ok(()));
        assert_eq!(state_of(&m, s).channel, Some(3));
        let state = m.state();
        let c = &state.channels[3];
        assert!(!c.playing);
        assert_eq!(c.step, f64::from(22050u32) * 2.0 / 44100.0);
        drop(state);
        assert_eq!(m.set_channel_sample(3, s), Ok(()), "already on this channel");
        assert_eq!(m.set_channel_sample(4, s), Err(MixerRefusal::SampleOnOtherChannel));
        assert_eq!(m.set_channel_sample(99, s), Err(MixerRefusal::BadParameter));
    }

    #[test]
    fn stopped_channels_let_the_sample_go_and_busy_ones_refuse() {
        let m = mixer();
        let data = SampleData::tone(100, 1, 44100);
        let s = sample(&m, &data);
        assert_eq!(m.set_channel_sample(0, s), Ok(()));
        assert_eq!(m.play_channel(0), Ok(()));
        assert_eq!(m.set_channel_sample(0, s), Err(MixerRefusal::ChannelPlaying));
        assert_eq!(m.stop_channel(0), Ok(()));
        assert_eq!(m.stop_channel(0), Err(MixerRefusal::ChannelBusy), "already empty");
        assert_eq!(state_of(&m, s).channel, None);
        assert_eq!(m.stop_channel(99), Err(MixerRefusal::BadParameter));
    }

    #[test]
    fn play_channel_refusals() {
        let m = mixer();
        assert_eq!(m.play_channel(99), Err(MixerRefusal::BadParameter));
        assert_eq!(m.play_channel(0), Err(MixerRefusal::NoSample));
        let data = SampleData::tone(10, 1, 44100);
        let s = sample(&m, &data);
        m.set_channel_sample(0, s).unwrap();
        assert_eq!(m.play_channel(0), Ok(()));
        assert_eq!(m.play_channel(0), Err(MixerRefusal::ChannelBusy));
        // a finished channel restarts from the start
        let m = mixer();
        let s = sample(&m, &data);
        m.set_channel_sample(0, s).unwrap();
        m.state().channels[0].position = 11.0;
        m.state().channels[0].playing = false;
        assert_eq!(m.play_channel(0), Ok(()));
        assert_eq!(m.state().channels[0].position, 0.0);
    }

    #[test]
    fn state_of_a_channel() {
        let m = mixer();
        assert_eq!(m.channel_state(99), ChannelState::Missing);
        assert_eq!(m.channel_state(0), ChannelState::Idle);
        let data = SampleData::tone(10, 1, 44100);
        let s = sample(&m, &data);
        m.set_channel_sample(0, s).unwrap();
        assert_eq!(m.channel_state(0), ChannelState::Idle);
        m.play_channel(0).unwrap();
        assert_eq!(m.channel_state(0), ChannelState::Playing);
    }

    #[test]
    fn sample_setters_update_their_channel() {
        let m = mixer();
        let data = SampleData::tone(10, 1, 44100);
        let s = sample(&m, &data);
        m.set_channel_sample(1, s).unwrap();
        m.set_sample_pan(s, 0.5);
        assert_eq!(state_of(&m, s).pan, 0.5);
        m.set_sample_volume(s, 0.5);
        let state = m.state();
        let c = &state.channels[1];
        assert_eq!((c.left, c.right), (0.25, 0.5));
        drop(state);
        m.set_sample_looping(s, true);
        assert!(state_of(&m, s).looping && m.state().channels[1].looping);
        m.set_sample_pitch(s, 0.5);
        assert_eq!(m.state().channels[1].step, 0.5);

        // a sample not on any channel only updates itself
        let s2 = sample(&m, &data);
        m.set_sample_pan(s2, 0.1);
        assert_eq!(state_of(&m, s2).pan, 0.1);
    }

    #[test]
    fn offsets_and_play_times() {
        let m = mixer();
        let data = SampleData::tone(44100, 1, 44100);
        let s = sample(&m, &data);
        m.set_channel_sample(0, s).unwrap();
        m.set_sample_offset(s, 4 * 2 + 1);
        assert_eq!(m.state().channels[0].position, 4.0, "the offset is whole frames of the file's format");
        assert_eq!(m.sample_play_time(s), Some((1000, 1000))); // 4 frames at 44.1 kHz round to 0 ms
        let s2 = sample(&m, &data);
        assert_eq!(m.sample_play_time(s2), None, "on no channel");
    }

    #[test]
    fn a_duplicate_keeps_the_state_and_shares_the_wave_but_not_the_channel() {
        let m = mixer();
        let data = SampleData::tone(8, 1, 8000);
        let s = sample(&m, &data);
        m.set_sample_pan(s, 0.5);
        m.set_sample_pitch(s, 2.0);
        m.set_sample_volume(s, 0.25);
        m.set_sample_looping(s, true);
        m.set_channel_sample(3, s).unwrap();
        let copy = m.duplicate_sample(s).unwrap();
        assert_eq!(m.sample(copy), Some(SampleState { channel: None, ..state_of(&m, s) }));
        assert_eq!(Arc::strong_count(&data), 4, "the test's, both samples' and the channel's");

        // deleting the first stops its channel; the copy keeps playing the wave
        m.delete_sample(s);
        assert_eq!(m.sample(s), None);
        assert!(m.state().channels[3].sample.is_none());
        assert_eq!(state_of(&m, copy).frames, 8);
        m.delete_sample(copy);
        assert_eq!(Arc::strong_count(&data), 1);
    }

    #[test]
    fn a_missing_sample_changes_nothing() {
        let m = mixer();
        for s in [Sample(0), Sample(7), Sample(usize::MAX)] {
            assert_eq!((m.sample(s), m.duplicate_sample(s), m.sample_play_time(s)), (None, None, None));
            m.set_sample_volume(s, 0.5);
            m.set_sample_pitch(s, 0.5);
            m.set_sample_looping(s, true);
            m.set_sample_offset(s, 8);
            m.mark_sample_channel(s, Some(0));
            m.delete_sample(s);
        }
        // a file that was no sound: a silent sample, which may still take a channel
        let silent = m.add_sample(None);
        assert_eq!(state_of(&m, silent).frames, 0);
        m.set_channel_sample(0, silent).unwrap();
        m.play_channel(0).unwrap();
        let mut out = [1.0; 8];
        m.mix(&mut out);
        assert_eq!(out, [0.0; 8]);
    }

    #[test]
    fn volumes_and_output_rate() {
        let m = Mixer::new(Arc::default());
        assert_eq!(m.output_rate(), 0);
        assert_eq!(m.create_channels(4), Ok(()));
        assert_eq!(m.channel_count(), 0, "no maximum yet");
        let m = mixer();
        assert_eq!(m.output_rate(), 44100);
        assert_eq!(m.set_volume(1.5), Err(MixerRefusal::BadParameter));
        assert_eq!(m.set_volume(0.5), Ok(()));
        assert_eq!(m.volume(), 0.5);
        m.output.set_volume(2.0);
        assert_eq!(m.output.volume(), 1.0);
        m.output.set_volume(-1.0);
        assert_eq!(m.output.volume(), 0.0);
    }

    #[test]
    fn create_destroy_and_stop_all() {
        let m = mixer();
        assert_eq!(m.channel_count(), MAXIMUM_CHANNELS);
        assert_eq!(m.create_channels(4), Err(MixerRefusal::ChannelBusy));
        let data = SampleData::tone(10, 1, 44100);
        let s = sample(&m, &data);
        m.set_channel_sample(0, s).unwrap();
        m.stop_all_channels();
        assert_eq!(state_of(&m, s).channel, None);
        m.set_channel_sample(0, s).unwrap();
        m.destroy_channels();
        assert_eq!(state_of(&m, s).channel, None);
        assert_eq!(m.channel_count(), 0);
        assert_eq!(m.create_channels(100), Ok(()));
        assert_eq!(m.channel_count(), MAXIMUM_CHANNELS, "capped");
        m.deactivated();
        assert_eq!(m.maximum_channel_count(), 0);
        assert!(!m.is_active());
    }

    #[test]
    fn sources_add_after_the_effects_volume() {
        let m = mixer();
        m.set_music_source(Some(Box::new(|frames| frames.iter_mut().for_each(|s| *s += 0.25))));
        m.set_volume(0.0).unwrap(); // the music is not subject to the effects volume
        let mut out = [0.0f32; 4];
        m.mix(&mut out);
        assert_eq!(out, [0.25; 4]);
        m.set_music_source(None);
        m.mix(&mut out);
        assert_eq!(out, [0.0; 4]);
    }

    /// A constant full-scale sample (a worst case for summing: every voice in phase).
    fn loud(frames: u32) -> Arc<SampleData> {
        Arc::new(SampleData {
            wave: Wave::new(vec![0.9; frames as usize]),
            frames,
            channels: 1,
            rate: 44100,
            frame_bytes: 2,
        })
    }

    #[test]
    fn many_loud_voices_never_saturate_the_output() {
        let m = mixer();
        let data = loud(44100);
        for channel in 0..MAXIMUM_CHANNELS {
            let s = sample(&m, &data);
            assert_eq!(m.set_channel_sample(channel, s), Ok(()));
            assert_eq!(m.play_channel(channel), Ok(()));
        }
        let mut out = vec![0.0f32; 1024];
        m.mix(&mut out);
        // 32 voices at 0.9 sum to 28.8: a plain clamp would hold every sample at exactly 1.0
        assert!(out.iter().all(|v| v.abs() <= LIMIT + 1e-6), "peak {:?}", out.iter().fold(0.0f32, |a, v| a.max(*v)));
        assert!(out.iter().all(|v| *v > 0.5), "the limiter keeps the level, it does not mute");
        let stats = m.take_stats();
        assert_eq!(stats.most_playing, MAXIMUM_CHANNELS);
        assert!(stats.peak_in > 28.0 && stats.peak_out <= LIMIT + 1e-6, "{stats:?}");
        assert_eq!(stats.limited_frames, 512);
        assert_eq!(m.take_stats(), MixStats::default(), "taking the stats resets them");
    }

    #[test]
    fn a_mix_under_the_limit_passes_unchanged() {
        let m = mixer();
        let data = SampleData::tone(1000, 1, 44100);
        let s = sample(&m, &data);
        m.set_sample_volume(s, 0.5);
        m.set_channel_sample(0, s).unwrap();
        m.play_channel(0).unwrap();
        let mut out = vec![0.0f32; 200];
        m.mix(&mut out);
        for (i, v) in out.as_chunks::<2>().0.iter().enumerate() {
            assert_eq!(v[0], SampleData::tone_value(i as u32) * 0.5);
        }
        assert_eq!(m.take_stats().limited_frames, 0);
    }

    #[test]
    fn the_limiter_recovers_after_a_loud_burst() {
        let m = mixer();
        let data = loud(4410); // 0.1 s
        for channel in 0..8 {
            let s = sample(&m, &data);
            m.set_channel_sample(channel, s).unwrap();
            m.play_channel(channel).unwrap();
        }
        let mut out = vec![0.0f32; 2 * 4410];
        m.mix(&mut out);
        assert!(m.state().limiter.gain < 0.2);
        let mut quiet = vec![0.0f32; 2 * 44100];
        m.mix(&mut quiet);
        assert!(m.state().limiter.gain > 0.99, "{}", m.state().limiter.gain);
        m.mix(&mut quiet);
        assert_eq!(m.state().limiter.gain, 1.0);
        m.take_stats();
        m.mix(&mut quiet);
        assert_eq!(m.take_stats().limited_frames, 0);
    }

    #[test]
    fn sample_data_keeps_two_channels_and_refuses_empty_audio() {
        let frames: Vec<f32> = (0..9).map(|i| i as f32).collect();
        let data = SampleData::new(b"", &frames, 3, 8000).unwrap();
        assert_eq!((data.frames, data.channels, data.rate), (3, 2, 8000));
        assert_eq!(data.wave, Wave::Floats(vec![0.0, 1.0, 3.0, 4.0, 6.0, 7.0]));
        assert!(SampleData::new(b"", &[], 2, 8000).is_none());
        assert!(SampleData::new(b"", &frames, 0, 8000).is_none());
    }

    /// Every value of an 8 or 16 bit file comes back with its bits, from as many bytes as the file has.
    #[test]
    fn a_wave_keeps_the_width_of_its_file() {
        let bytes: Vec<u8> = (0..=u8::MAX).collect();
        assert_eq!(Wave::new(bytes.iter().map(|&b| u8_to_f32(b)).collect()), Wave::Bytes(bytes));
        let words: Vec<i16> = (i16::MIN..=i16::MAX).collect();
        assert_eq!(Wave::new(words.iter().map(|&w| s16_to_f32(w)).collect()), Wave::Words(words));
        for odd in [0.1, 1.5, -0.0, f32::INFINITY] {
            assert_eq!(Wave::new(vec![0.5, odd]), Wave::Floats(vec![0.5, odd]));
        }
    }

    /// Overlapping sounds with volume, pan and pitch, ending and looping: the narrow waves mix to the bits that the
    /// floats gave.
    #[test]
    fn every_width_mixes_to_the_same_bits() {
        let bytes: Vec<f32> = (0..3000u32).map(|i| u8_to_f32((i * i / 7 + i * 31) as u8)).collect();
        let words: Vec<f32> = (0..3000u32).map(|i| s16_to_f32((i * i * 13 + i * 977) as i16)).collect();
        let mixed = |wave: fn(Vec<f32>) -> Wave| {
            let m = mixer();
            let data = |pcm: &Vec<f32>, channels, rate| {
                let frames = pcm.len() as u32 / channels;
                Arc::new(SampleData { wave: wave(pcm.clone()), frames, channels, rate, frame_bytes: channels })
            };
            bind(&m, 0, data(&bytes, 1, 22050), 0.37, -0.6, 1.0, false);
            bind(&m, 1, data(&bytes, 2, 22050), 0.81, 0.25, 1.13, true);
            bind(&m, 2, data(&words, 1, 44100), 0.55, 0.9, 0.71, true);
            bind(&m, 3, data(&words, 2, 48000), 0.93, -0.1, 1.0, false);
            let mut out = vec![0.0f32; 2 * 12000];
            for block in out.chunks_mut(2 * 441) {
                m.mix(block);
            }
            out.iter().map(|v| v.to_bits()).collect::<Vec<u32>>()
        };
        assert!(mixed(Wave::new) == mixed(Wave::Floats));
        assert!(matches!((Wave::new(bytes), Wave::new(words)), (Wave::Bytes(_), Wave::Words(_))));
    }
}
