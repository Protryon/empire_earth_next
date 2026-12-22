//! Channels and mixing, as the C++ `Mixer.cpp` (linear interpolation, per-side gains, loop by `fmod`, the master
//! volume over the effects, the music added after the effects' gain).

use std::sync::{Arc, Mutex};

/// A channel's "no sample" value of `SESample::GetMixerChannel` (`-1`).
pub const CHANNEL_NONE: u32 = u32::MAX;

/// A sample as the channel layer sees it (0 = none).
pub type SampleHandle = usize;

/// The audio source callbacks of the conductor: add interleaved stereo floats.
pub type SourceFn = fn(context: usize, frames: &mut [f32]);

/// The `SESample` accessors the mixer uses.
pub trait SampleHost: Send + Sync + 'static {
    fn mixer_channel(&self, sample: SampleHandle) -> u32;
    fn set_mixer_channel(&self, sample: SampleHandle, channel: u32);
    fn data(&self, sample: SampleHandle) -> Option<Arc<SampleData>>;
    fn is_looping(&self, sample: SampleHandle) -> bool;
    fn pan(&self, sample: SampleHandle) -> f32;
    fn pitch(&self, sample: SampleHandle) -> f32;
    fn volume(&self, sample: SampleHandle) -> f32;
    fn set_is_looping(&self, sample: SampleHandle, looping: bool);
    fn set_pan(&self, sample: SampleHandle, pan: f32);
    fn set_pitch(&self, sample: SampleHandle, pitch: f32);
    fn set_volume(&self, sample: SampleHandle, volume: f32);
}

/// Result codes of the SPIM entry points.
pub const OK: i32 = 0;
pub const NATIVE_ERROR: i32 = 1;
pub const CHANNEL_BUSY: i32 = 2;
pub const NO_SAMPLE: i32 = 3;
pub const CHANNEL_PLAYING: i32 = 5;
pub const CHANNEL_IDLE: i32 = 6;
pub const BAD_PARAMETER: i32 = 10;
pub const SAMPLE_ON_OTHER_CHANNEL: i32 = 13;

/// The most channels the game may create.
pub const MAXIMUM_CHANNELS: u32 = 32;

/// A loaded sample's decoded audio (reference counted across a sample and its duplicates).
pub struct SampleData {
    /// Interleaved, `channels` (1 or 2) per frame.
    pcm: Vec<f32>,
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
            pcm: kept,
        }))
    }

    /// The sample without its audio, for a mixer that only advances: its length still ends its channel.
    pub fn unheard(&self) -> Arc<SampleData> {
        Arc::new(SampleData { pcm: Vec::new(), ..*self })
    }

    #[cfg(test)]
    pub(crate) fn tone(frames: u32, channels: u32, rate: u32) -> Arc<SampleData> {
        let pcm = (0..frames * channels).map(|i| (i64::from(i) * 7 % 200 - 100) as f32 / 128.0).collect::<Vec<f32>>();
        Arc::new(SampleData { pcm, frames, channels, rate, frame_bytes: channels * 2 })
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
    sample: Option<usize>, // the SESample*, Copy across the device thread; never dereferenced here
    data: Option<Arc<SampleData>>,
    position: f64,
    step: f64,
    left: f32,
    right: f32,
    playing: bool,
    looping: bool,
}

fn gains(channel: &mut Channel, volume: f32, pan: f32) {
    let pan = pan.clamp(-1.0, 1.0);
    channel.left = volume * if pan > 0.0 { 1.0 - pan } else { 1.0 };
    channel.right = volume * if pan < 0.0 { 1.0 + pan } else { 1.0 };
}

fn step(channel: &mut Channel, pitch: f32, device_rate: u32) {
    channel.step = match &channel.data {
        Some(data) if device_rate != 0 => f64::from(data.rate) * f64::from(pitch) / f64::from(device_rate),
        _ => 0.0,
    };
}

struct State {
    channels: Vec<Channel>,
    volume: f32,
    master_volume: f32,
    muted: bool,
    maximum_channels: u32,
    device_rate: u32,
    active: bool,
    limiter: Limiter,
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
    music: Option<(SourceFn, usize)>,
    buffer: Vec<f32>,
}

/// The mixer: the channels and the volumes under one lock, the audio sources under their own (so that clearing a
/// source waits for the device thread to be out of it, while a source may call back into the mixer).
pub struct Mixer<H: SampleHost> {
    pub host: H,
    state: Mutex<State>,
    sources: Mutex<Sources>,
    stats: Mutex<MixStats>,
}

impl<H: SampleHost> Mixer<H> {
    pub fn new(host: H) -> Self {
        Mixer {
            host,
            state: Mutex::new(State {
                channels: Vec::new(),
                volume: 1.0,
                master_volume: 1.0,
                muted: false,
                maximum_channels: 0,
                device_rate: 0,
                active: false,
                limiter: Limiter::new(0),
            }),
            stats: Mutex::new(MixStats::default()),
            sources: Mutex::new(Sources { music: None, buffer: Vec::new() }),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().expect("no panics while locked")
    }

    /// The device opened at `rate`: the channel limit applies and the channels are created.
    pub fn activated(&self, rate: u32) {
        {
            let mut state = self.state();
            state.device_rate = rate;
            state.limiter = Limiter::new(rate);
            state.maximum_channels = MAXIMUM_CHANNELS;
            state.active = true;
        }
        self.create_channels(MAXIMUM_CHANNELS);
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

    pub fn output_rate(&self) -> u32 {
        let state = self.state();
        if state.active {
            state.device_rate
        } else {
            0
        }
    }

    pub fn create_channels(&self, count: u32) -> i32 {
        let mut state = self.state();
        if !state.channels.is_empty() {
            return CHANNEL_BUSY;
        }
        let count = count.min(state.maximum_channels);
        state.channels = vec![Channel::default(); count as usize];
        OK
    }

    pub fn destroy_channels(&self) -> i32 {
        let mut state = self.state();
        let channels = std::mem::take(&mut state.channels);
        drop(state);
        for channel in &channels {
            if let Some(sample) = channel.sample {
                self.host.set_mixer_channel(sample as SampleHandle, CHANNEL_NONE);
            }
        }
        OK
    }

    pub fn channel_count(&self) -> u32 {
        self.state().channels.len() as u32
    }

    pub fn maximum_channel_count(&self) -> u32 {
        self.state().maximum_channels
    }

    pub fn is_channel_busy_playing(&self, channel: u32) -> i32 {
        let state = self.state();
        let Some(c) = state.channels.get(channel as usize) else {
            return BAD_PARAMETER;
        };
        if c.sample.is_some() && c.playing {
            CHANNEL_PLAYING
        } else {
            CHANNEL_IDLE
        }
    }

    pub fn play_channel(&self, channel: u32) -> i32 {
        let mut state = self.state();
        let Some(c) = state.channels.get_mut(channel as usize) else {
            return BAD_PARAMETER;
        };
        if c.sample.is_none() {
            return NO_SAMPLE;
        }
        if c.playing {
            return CHANNEL_BUSY;
        }
        // from its beginning, whatever position was set before (as Miles' AIL_start_sample: the random offset
        // SESoundManager gives a looping sound never took effect in the original; main c48163f5e)
        c.position = 0.0;
        c.playing = true;
        OK
    }

    /// Stops the channel and detaches its sample; `CHANNEL_BUSY` when the channel is empty.
    pub fn stop_channel(&self, channel: u32) -> i32 {
        let mut state = self.state();
        let Some(c) = state.channels.get_mut(channel as usize) else {
            return BAD_PARAMETER;
        };
        let Some(sample) = c.sample.take() else {
            return CHANNEL_BUSY;
        };
        c.data = None;
        c.playing = false;
        self.host.set_mixer_channel(sample as SampleHandle, CHANNEL_NONE);
        OK
    }

    /// Stops every channel; returns the last channel's result.
    pub fn stop_all_channels(&self) -> i32 {
        let mut result = OK;
        for channel in 0..self.channel_count() {
            result = self.stop_channel(channel);
        }
        result
    }

    /// Puts a sample on an idle channel and applies its loop, pan, pitch and volume; a NULL sample stops the channel.
    pub fn set_channel_sample(&self, channel: u32, sample: SampleHandle) -> i32 {
        let busy = self.is_channel_busy_playing(channel);
        if busy != CHANNEL_IDLE {
            return busy;
        }
        if sample == 0 {
            self.stop_channel(channel);
            return OK;
        }
        let bound = self.host.mixer_channel(sample);
        if bound == channel {
            return OK;
        }
        if bound != CHANNEL_NONE {
            return SAMPLE_ON_OTHER_CHANNEL;
        }
        self.stop_channel(channel);
        {
            let mut state = self.state();
            let c = &mut state.channels[channel as usize];
            c.sample = Some(sample);
            c.data = self.host.data(sample);
            c.position = 0.0;
            c.playing = false;
        }
        self.host.set_mixer_channel(sample, channel);
        self.set_sample_looping(sample, self.host.is_looping(sample));
        self.set_sample_pan(sample, self.host.pan(sample));
        self.set_sample_pitch(sample, self.host.pitch(sample));
        self.set_sample_volume(sample, self.host.volume(sample));
        OK
    }

    fn channel_of<'a>(&self, state: &'a mut State, sample: SampleHandle) -> Option<&'a mut Channel> {
        let index = self.host.mixer_channel(sample);
        state.channels.get_mut(index as usize).filter(|c| c.sample == Some(sample))
    }

    pub fn set_sample_looping(&self, sample: SampleHandle, looping: bool) {
        self.host.set_is_looping(sample, looping);
        let mut state = self.state();
        if let Some(c) = self.channel_of(&mut state, sample) {
            c.looping = looping;
        }
    }

    pub fn set_sample_pan(&self, sample: SampleHandle, pan: f32) -> i32 {
        self.host.set_pan(sample, pan);
        let volume = self.host.volume(sample);
        let mut state = self.state();
        if let Some(c) = self.channel_of(&mut state, sample) {
            gains(c, volume, pan);
        }
        OK
    }

    pub fn set_sample_pitch(&self, sample: SampleHandle, pitch: f32) -> i32 {
        self.host.set_pitch(sample, pitch);
        let mut state = self.state();
        let device_rate = state.device_rate;
        if let Some(c) = self.channel_of(&mut state, sample) {
            step(c, pitch, device_rate);
        }
        OK
    }

    pub fn set_sample_volume(&self, sample: SampleHandle, volume: f32) -> i32 {
        self.host.set_volume(sample, volume);
        let pan = self.host.pan(sample);
        let mut state = self.state();
        if let Some(c) = self.channel_of(&mut state, sample) {
            gains(c, volume, pan);
        }
        OK
    }

    /// The playback position in bytes of the file's format (0 when it has no channel).
    pub fn sample_offset(&self, sample: SampleHandle) -> u32 {
        let mut state = self.state();
        match self.channel_of(&mut state, sample) {
            Some(c) if c.data.is_some() => {
                let data = c.data.as_ref().expect("checked just above");
                (c.position as u32).wrapping_mul(data.frame_bytes)
            }
            _ => 0,
        }
    }

    pub fn set_sample_offset(&self, sample: SampleHandle, offset: u32) -> i32 {
        let mut state = self.state();
        if let Some(c) = self.channel_of(&mut state, sample) {
            if let Some(data) = c.data.as_ref().filter(|d| d.frame_bytes != 0) {
                c.position = f64::from(offset / data.frame_bytes);
            }
        }
        OK
    }

    /// The sample's total and remaining play time in ms, `NATIVE_ERROR` and zeros when it has no channel.
    pub fn sample_play_back_time(&self, sample: SampleHandle) -> (i32, i32, i32) {
        let mut state = self.state();
        match self.channel_of(&mut state, sample) {
            Some(c) => match c.data.as_ref().filter(|d| d.rate != 0) {
                Some(data) => {
                    let rate = f64::from(data.rate);
                    let total = (f64::from(data.frames) * 1000.0 / rate) as i32;
                    let position = (c.position * 1000.0 / rate) as i32;
                    (OK, total, if position < total { total - position } else { 0 })
                }
                None => (NATIVE_ERROR, 0, 0),
            },
            None => (NATIVE_ERROR, 0, 0),
        }
    }

    pub fn volume(&self) -> f32 {
        self.state().volume
    }

    pub fn set_volume(&self, volume: f32) -> i32 {
        if !(0.0..=1.0).contains(&volume) {
            return BAD_PARAMETER;
        }
        self.state().volume = volume;
        OK
    }

    pub fn set_master_volume(&self, volume: f32) {
        self.state().master_volume = volume.clamp(0.0, 1.0);
    }

    pub fn set_muted(&self, muted: bool) {
        self.state().muted = muted;
    }

    pub fn set_music_source(&self, source: Option<SourceFn>, context: usize) {
        self.sources.lock().expect("no panics while locked").music = source.map(|s| (s, context));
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
                let Some(data) = channel.data.clone() else {
                    continue;
                };
                if !channel.playing || data.frames == 0 || channel.step <= 0.0 {
                    continue;
                }
                playing += 1;
                render_channel(channel, &data, out, frames);
            }
            volume = state.volume;
            master = if state.muted { 0.0 } else { state.master_volume };
        }
        let mut sources = self.sources.lock().expect("no panics while locked");
        let has_music = sources.music.is_some();
        if has_music {
            let sources = &mut *sources;
            if sources.buffer.len() < out.len() {
                sources.buffer.resize(out.len(), 0.0);
            }
            sources.buffer[..out.len()].fill(0.0);
            if let Some((source, context)) = sources.music {
                source(context, &mut sources.buffer[..out.len()]);
            }
        }
        let mut peak_in = 0.0f32;
        for (i, sample) in out.iter_mut().enumerate() {
            let music = if has_music { sources.buffer[i] } else { 0.0 };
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
        let mut stats = self.stats.lock().expect("no panics while locked");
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
        let mut sources = self.sources.lock().expect("no panics while locked");
        let sources = &mut *sources;
        if let Some((source, context)) = sources.music {
            sources.buffer.clear();
            sources.buffer.resize(2 * frames, 0.0);
            source(context, &mut sources.buffer);
        }
    }

    /// The levels since the last call, and a fresh count.
    pub fn take_stats(&self) -> MixStats {
        std::mem::take(&mut *self.stats.lock().expect("no panics while locked"))
    }
}

fn render_channel(channel: &mut Channel, data: &SampleData, out: &mut [f32], frames: usize) {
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
        let a = &data.pcm[index * width..];
        let b = &data.pcm[next * width..];
        let left = a[0] + (b[0] - a[0]) * fraction;
        let right = if width > 1 { a[1] + (b[1] - a[1]) * fraction } else { left };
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
    use std::collections::HashMap;
    use std::sync::Mutex as StdMutex;

    #[derive(Default)]
    struct SampleState {
        channel: u32,
        data: Option<Arc<SampleData>>,
        looping: bool,
        pan: f32,
        pitch: f32,
        volume: f32,
    }

    #[derive(Default)]
    struct Mock {
        samples: StdMutex<HashMap<usize, SampleState>>,
    }

    impl SampleHost for Mock {
        fn mixer_channel(&self, s: SampleHandle) -> u32 {
            self.samples.lock().unwrap()[&s].channel
        }
        fn set_mixer_channel(&self, s: SampleHandle, channel: u32) {
            self.samples.lock().unwrap().get_mut(&s).unwrap().channel = channel;
        }
        fn data(&self, s: SampleHandle) -> Option<Arc<SampleData>> {
            self.samples.lock().unwrap()[&s].data.clone()
        }
        fn is_looping(&self, s: SampleHandle) -> bool {
            self.samples.lock().unwrap()[&s].looping
        }
        fn pan(&self, s: SampleHandle) -> f32 {
            self.samples.lock().unwrap()[&s].pan
        }
        fn pitch(&self, s: SampleHandle) -> f32 {
            self.samples.lock().unwrap()[&s].pitch
        }
        fn volume(&self, s: SampleHandle) -> f32 {
            self.samples.lock().unwrap()[&s].volume
        }
        fn set_is_looping(&self, s: SampleHandle, looping: bool) {
            self.samples.lock().unwrap().get_mut(&s).unwrap().looping = looping;
        }
        fn set_pan(&self, s: SampleHandle, pan: f32) {
            self.samples.lock().unwrap().get_mut(&s).unwrap().pan = pan;
        }
        fn set_pitch(&self, s: SampleHandle, pitch: f32) {
            self.samples.lock().unwrap().get_mut(&s).unwrap().pitch = pitch;
        }
        fn set_volume(&self, s: SampleHandle, volume: f32) {
            self.samples.lock().unwrap().get_mut(&s).unwrap().volume = volume;
        }
    }

    fn mixer() -> Mixer<Mock> {
        let m = Mixer::new(Mock::default());
        m.activated(44100);
        m
    }

    fn sample(m: &Mixer<Mock>, id: usize, data: &Arc<SampleData>) -> SampleHandle {
        m.host.samples.lock().unwrap().insert(
            id,
            SampleState {
                channel: CHANNEL_NONE,
                data: Some(data.clone()),
                looping: false,
                pan: 0.0,
                pitch: 1.0,
                volume: 1.0,
            },
        );
        id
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

    fn check(m: &Mixer<Mock>, tag: &str) {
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

    fn bind(m: &Mixer<Mock>, c: usize, data: Arc<SampleData>, volume: f32, pan: f32, pitch: f32, looping: bool) {
        let mut state = m.state();
        let device_rate = state.device_rate;
        let channel = &mut state.channels[c];
        channel.sample = Some(1000 + c);
        channel.data = Some(data);
        channel.position = 0.0;
        channel.playing = true;
        channel.looping = looping;
        gains(channel, volume, pan);
        step(channel, pitch, device_rate);
    }

    fn golden_setup() -> Mixer<Mock> {
        let m = Mixer::new(Mock::default());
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
        m.set_volume(0.5);
        m.set_master_volume(0.8);
        check(&m, "volumes");

        let m = golden_setup();
        bind(&m, 0, SampleData::tone(1000, 1, 44100), 1.0, 0.0, 1.0, false);
        m.set_muted(true);
        check(&m, "muted");

        let m = golden_setup();
        bind(&m, 0, SampleData::tone(20, 1, 44100), 0.25, 0.0, 1.0, false);
        m.state().channels[0].position = 19.5;
        check(&m, "end-interp");
    }

    #[test]
    fn an_unheard_mix_leaves_every_channel_where_a_heard_one_does() {
        // each call's frames, for both mixers alike
        static HEARD: StdMutex<Vec<(usize, usize)>> = StdMutex::new(Vec::new());
        fn source(context: usize, frames: &mut [f32]) {
            assert!(frames.iter().all(|&v| v == 0.0), "a source adds to silence");
            frames.fill(0.5);
            HEARD.lock().unwrap().push((context, frames.len()));
        }
        let (mixed, advanced) = (mixer(), mixer());
        for (context, m) in [&mixed, &advanced].into_iter().enumerate() {
            m.set_music_source(Some(source), context);
            for c in 0..MAXIMUM_CHANNELS as usize {
                // rates and pitches with rounded steps, short loops (several turns a period) and one frame samples
                let rate = [11025, 22050, 44100, 48000][c % 4];
                let pitch = [1.0, 0.937, 1.063, 3.7, 0.01, 0.0, f32::NAN, 1000.0][c / 4];
                let frames = [1, 7, 480, 4800, 9001][c % 5];
                let tone = SampleData::tone(frames, 1 + c as u32 % 2, rate);
                let data = if context == 0 { tone } else { tone.unheard() };
                bind(m, c, data, 1.0, 0.0, pitch, c % 3 == 0);
            }
            m.state().channels[5].playing = false;
            m.state().channels[6].data = None;
        }
        let places =
            |m: &Mixer<Mock>| m.state().channels.iter().map(|c| (c.position.to_bits(), c.playing)).collect::<Vec<_>>();
        for period in 0..300 {
            let frames = [480, 1, 441][period % 3];
            mixed.mix(&mut vec![0.0; 2 * frames]);
            advanced.advance(frames);
            assert_eq!(places(&mixed), places(&advanced), "period {period}");
        }
        assert!(places(&mixed).iter().any(|c| !c.1) && places(&mixed).iter().any(|c| c.1));
        let heard = HEARD.lock().unwrap();
        let calls = |context| heard.iter().filter(|h| h.0 == context).map(|h| h.1).collect::<Vec<_>>();
        assert_eq!(calls(0), calls(1));
        assert_eq!(calls(0).len(), 300);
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
        let s = sample(&m, 1, &data);
        m.host.samples.lock().unwrap().get_mut(&1).unwrap().pitch = 2.0;
        assert_eq!(m.set_channel_sample(3, s), OK);
        assert_eq!(m.host.mixer_channel(s), 3);
        let state = m.state();
        let c = &state.channels[3];
        assert!(!c.playing);
        assert_eq!(c.step, f64::from(22050u32) * 2.0 / 44100.0);
        drop(state);
        assert_eq!(m.set_channel_sample(3, s), OK, "already on this channel");
        assert_eq!(m.set_channel_sample(4, s), SAMPLE_ON_OTHER_CHANNEL);
        assert_eq!(m.set_channel_sample(99, s), BAD_PARAMETER);
    }

    #[test]
    fn null_sample_stops_and_busy_channels_refuse() {
        let m = mixer();
        let data = SampleData::tone(100, 1, 44100);
        let s = sample(&m, 2, &data);
        assert_eq!(m.set_channel_sample(0, s), OK);
        assert_eq!(m.play_channel(0), OK);
        assert_eq!(m.set_channel_sample(0, s), CHANNEL_PLAYING);
        assert_eq!(m.stop_channel(0), OK);
        assert_eq!(m.stop_channel(0), CHANNEL_BUSY, "already empty");
        assert_eq!(m.host.mixer_channel(s), CHANNEL_NONE);
        assert_eq!(m.set_channel_sample(0, 0), OK);
    }

    #[test]
    fn play_channel_codes() {
        let m = mixer();
        assert_eq!(m.play_channel(99), BAD_PARAMETER);
        assert_eq!(m.play_channel(0), NO_SAMPLE);
        let data = SampleData::tone(10, 1, 44100);
        let s = sample(&m, 3, &data);
        m.set_channel_sample(0, s);
        assert_eq!(m.play_channel(0), OK);
        assert_eq!(m.play_channel(0), CHANNEL_BUSY);
        // a finished channel restarts from the start
        m.stop_channel(0);
        let m = mixer();
        let s = sample(&m, 3, &data);
        m.set_channel_sample(0, s);
        m.state().channels[0].position = 11.0;
        m.state().channels[0].playing = false;
        assert_eq!(m.play_channel(0), OK);
        assert_eq!(m.state().channels[0].position, 0.0);
    }

    #[test]
    fn busy_state_of_a_channel() {
        let m = mixer();
        assert_eq!(m.is_channel_busy_playing(99), BAD_PARAMETER);
        assert_eq!(m.is_channel_busy_playing(0), CHANNEL_IDLE);
        let data = SampleData::tone(10, 1, 44100);
        let s = sample(&m, 4, &data);
        m.set_channel_sample(0, s);
        assert_eq!(m.is_channel_busy_playing(0), CHANNEL_IDLE);
        m.play_channel(0);
        assert_eq!(m.is_channel_busy_playing(0), CHANNEL_PLAYING);
    }

    #[test]
    fn sample_setters_update_their_channel() {
        let m = mixer();
        let data = SampleData::tone(10, 1, 44100);
        let s = sample(&m, 5, &data);
        m.set_channel_sample(1, s);
        assert_eq!(m.set_sample_pan(s, 0.5), OK);
        assert_eq!(m.host.pan(s), 0.5);
        m.set_sample_volume(s, 0.5);
        let state = m.state();
        let c = &state.channels[1];
        assert_eq!((c.left, c.right), (0.25, 0.5));
        drop(state);
        m.set_sample_looping(s, true);
        assert!(m.host.is_looping(s) && m.state().channels[1].looping);
        m.set_sample_pitch(s, 0.5);
        assert_eq!(m.state().channels[1].step, 0.5);

        // a sample not on any channel only updates itself
        let s2 = sample(&m, 6, &data);
        m.set_sample_pan(s2, 0.1);
        assert_eq!(m.host.pan(s2), 0.1);
    }

    #[test]
    fn offsets_and_play_times() {
        let m = mixer();
        let data = SampleData::tone(44100, 1, 44100);
        let s = sample(&m, 7, &data);
        m.set_channel_sample(0, s);
        assert_eq!(m.set_sample_offset(s, 4 * 2 + 1), OK);
        assert_eq!(m.sample_offset(s), 4 * 2, "the offset is whole frames of the file's format");
        assert_eq!(m.sample_play_back_time(s), (OK, 1000, 1000)); // 4 frames at 44.1 kHz round to 0 ms
                                                                  // no channel: zeros and an error
        let s2 = sample(&m, 8, &data);
        assert_eq!(m.sample_offset(s2), 0);
        assert_eq!(m.sample_play_back_time(s2), (NATIVE_ERROR, 0, 0));
    }

    #[test]
    fn volumes_and_output_rate() {
        let m = Mixer::new(Mock::default());
        assert_eq!(m.output_rate(), 0);
        assert_eq!(m.create_channels(4), OK);
        assert_eq!(m.channel_count(), 0, "no maximum yet");
        let m = mixer();
        assert_eq!(m.output_rate(), 44100);
        assert_eq!(m.set_volume(1.5), BAD_PARAMETER);
        assert_eq!(m.set_volume(0.5), OK);
        assert_eq!(m.volume(), 0.5);
        m.set_master_volume(2.0);
        assert_eq!(m.state().master_volume, 1.0);
        m.set_master_volume(-1.0);
        assert_eq!(m.state().master_volume, 0.0);
    }

    #[test]
    fn create_destroy_and_stop_all() {
        let m = mixer();
        assert_eq!(m.channel_count(), MAXIMUM_CHANNELS);
        assert_eq!(m.create_channels(4), CHANNEL_BUSY);
        let data = SampleData::tone(10, 1, 44100);
        let s = sample(&m, 9, &data);
        m.set_channel_sample(0, s);
        assert_eq!(m.stop_all_channels(), CHANNEL_BUSY, "the last channel was empty");
        m.set_channel_sample(0, s);
        assert_eq!(m.destroy_channels(), OK);
        assert_eq!(m.host.mixer_channel(s), CHANNEL_NONE);
        assert_eq!(m.channel_count(), 0);
        assert_eq!(m.create_channels(100), OK);
        assert_eq!(m.channel_count(), MAXIMUM_CHANNELS, "capped");
        m.deactivated();
        assert_eq!(m.maximum_channel_count(), 0);
        assert!(!m.is_active());
    }

    #[test]
    fn sources_add_after_the_effects_volume() {
        fn tone(context: usize, frames: &mut [f32]) {
            let value = f32::from_bits(context as u32);
            for s in frames.iter_mut() {
                *s += value;
            }
        }
        let m = mixer();
        let music = 0.25f32;
        m.set_music_source(Some(tone), music.to_bits() as usize);
        m.set_volume(0.0); // the music is not subject to the effects volume
        let mut out = [0.0f32; 4];
        m.mix(&mut out);
        assert_eq!(out, [0.25; 4]);
        m.set_music_source(None, 0);
        m.mix(&mut out);
        assert_eq!(out, [0.0; 4]);
    }

    /// A constant full-scale sample (a worst case for summing: every voice in phase).
    fn loud(frames: u32) -> Arc<SampleData> {
        Arc::new(SampleData { pcm: vec![0.9; frames as usize], frames, channels: 1, rate: 44100, frame_bytes: 2 })
    }

    #[test]
    fn many_loud_voices_never_saturate_the_output() {
        let m = mixer();
        let data = loud(44100);
        for channel in 0..MAXIMUM_CHANNELS {
            let s = sample(&m, 100 + channel as usize, &data);
            assert_eq!(m.set_channel_sample(channel, s), OK);
            assert_eq!(m.play_channel(channel), OK);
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
        let s = sample(&m, 1, &data);
        m.set_sample_volume(s, 0.5);
        m.set_channel_sample(0, s);
        m.play_channel(0);
        let mut out = vec![0.0f32; 200];
        m.mix(&mut out);
        for (i, v) in out.as_chunks::<2>().0.iter().enumerate() {
            assert_eq!(v[0], data.pcm[i] * 0.5);
        }
        assert_eq!(m.take_stats().limited_frames, 0);
    }

    #[test]
    fn the_limiter_recovers_after_a_loud_burst() {
        let m = mixer();
        let data = loud(4410); // 0.1 s
        for channel in 0..8 {
            let s = sample(&m, 100 + channel as usize, &data);
            m.set_channel_sample(channel, s);
            m.play_channel(channel);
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
        assert_eq!(data.pcm, vec![0.0, 1.0, 3.0, 4.0, 6.0, 7.0]);
        assert!(SampleData::new(b"", &[], 2, 8000).is_none());
        assert!(SampleData::new(b"", &frames, 0, 8000).is_none());
    }
}
