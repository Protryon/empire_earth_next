//! What the sound engine asks of a mixer ([`MixerPlugin`], the original's sound plug-in entry points `SPIM*`), and the
//! game's one mixer behind it: [`OutputMixer`], a [`Mixer`] on an output device. The golden replay
//! (`sound/golden_objects.rs`) has another.

use std::sync::Arc;

use parking_lot::Mutex;

use crate::mixer::device::{Device, Output};
use crate::mixer::mixer::{
    ChannelState, MixStats, Mixer, MixerRefusal, MusicSource, OutputSettings, Sample, SampleData, SampleState,
};
use crate::sound::manager::FileSpec;
use crate::sound::sys;

/// A mixer call's failure: the plug-in's own code (never 0), which a few callers pass on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MixerCode(pub i32);

impl From<MixerRefusal> for MixerCode {
    fn from(refusal: MixerRefusal) -> Self {
        MixerCode(refusal.code())
    }
}

/// A mixer as its sound manager and conductor use it.
pub trait MixerPlugin: Send + Sync {
    /// Whether it can play at all (asked once, before it is used).
    fn is_valid(&self) -> bool;
    /// Opens the output, with every channel the mixer has.
    fn activate(&self) -> Result<(), MixerCode>;
    /// Closes the output; the channels go.
    fn deactivate(&self) -> Result<(), MixerCode>;
    /// The output's rate, while it is open.
    fn output_rate(&self) -> Option<u32>;
    /// See [`Mixer::set_music_source`].
    fn set_music_source(&self, source: Option<MusicSource>);

    fn channel_count(&self) -> u32;
    fn maximum_channel_count(&self) -> u32;
    fn create_channels(&self, count: u32) -> Result<(), MixerCode>;
    fn destroy_channels(&self);
    fn play_channel(&self, channel: u32) -> Result<(), MixerCode>;
    /// Nothing for an empty channel.
    fn stop_channel(&self, channel: u32);
    fn stop_all_channels(&self);
    fn set_channel_sample(&self, channel: u32, sample: Sample) -> Result<(), MixerCode>;

    /// A sample of the file's wave (silent when the file is no sound).
    fn load_sample(&self, file: &FileSpec) -> Sample;
    /// A copy sharing the wave (None: no such sample).
    fn duplicate_sample(&self, sample: Sample) -> Option<Sample>;
    fn delete_sample(&self, sample: Sample);
    fn sample(&self, sample: Sample) -> Option<SampleState>;
    /// Stops the channel the sample is on, if any.
    fn stop_sample(&self, sample: Sample);
    /// What the channel the sample is on does (missing: it is on none).
    fn playback_state(&self, sample: Sample) -> ChannelState;
    /// The sample's own mark of its channel gone, without a change to the channel.
    fn forget_sample_channel(&self, sample: Sample);
    fn set_sample_looping(&self, sample: Sample, looping: bool);
    fn set_sample_volume(&self, sample: Sample, volume: f32) -> Result<(), MixerCode>;
    fn set_sample_pan(&self, sample: Sample, pan: f32) -> Result<(), MixerCode>;
    fn set_sample_pitch(&self, sample: Sample, pitch: f32) -> Result<(), MixerCode>;
    fn set_sample_offset(&self, sample: Sample, offset: u32);
    /// The total and remaining play time in ms (0: on no channel).
    fn sample_play_time(&self, sample: Sample) -> (i32, i32);

    fn volume(&self) -> f32;
    fn set_volume(&self, volume: f32) -> Result<(), MixerCode>;
    fn set_latency(&self, milliseconds: u32) -> Result<(), MixerCode>;

    /// The game's clock reached `game_ms`: a mixer on that clock mixes up to it.
    fn advance_game_clock(&self, _game_ms: i64) {}
    /// The output's levels since the last call (`EE_SOUND_STATS`).
    fn take_levels(&self) -> Option<MixStats> {
        None
    }
}

/// The mixer on the player's output device, or on the game's clock.
pub struct OutputMixer {
    mixer: Arc<Mixer>,
    settings: Arc<OutputSettings>,
    output: Output,
    /// Whether nobody hears the output: its channels only have to end at the right time.
    unheard: bool,
    /// Open while active.
    device: Mutex<Option<Device>>,
}

impl OutputMixer {
    pub fn new(settings: Arc<OutputSettings>, output: Output, unheard: bool) -> Self {
        let mixer = Arc::new(Mixer::new(Arc::clone(&settings)));
        OutputMixer { mixer, settings, output, unheard, device: Mutex::new(None) }
    }
}

impl MixerPlugin for OutputMixer {
    fn is_valid(&self) -> bool {
        self.activate().is_ok() && self.deactivate().is_ok()
    }

    fn activate(&self) -> Result<(), MixerCode> {
        if self.device.lock().is_some() {
            return Ok(());
        }
        // (the start opens the device from one thread, so the lock is not held while the device's thread starts)
        let (mixer, unheard) = (Arc::clone(&self.mixer), self.unheard);
        let (opened, rate) = Device::open(&self.settings.device(), self.output, move |frames| {
            if unheard {
                mixer.advance(frames.len() / 2);
            } else {
                mixer.mix(frames);
            }
        });
        *self.device.lock() = Some(opened);
        self.mixer.activated(rate);
        Ok(())
    }

    fn deactivate(&self) -> Result<(), MixerCode> {
        let open = self.device.lock().take();
        if let Some(open) = open {
            self.mixer.destroy_channels();
            drop(open); // waits for the device's thread
            self.mixer.deactivated();
        }
        Ok(())
    }

    fn output_rate(&self) -> Option<u32> {
        self.mixer.output_rate()
    }
    fn set_music_source(&self, source: Option<MusicSource>) {
        self.mixer.set_music_source(source);
    }

    fn channel_count(&self) -> u32 {
        self.mixer.channel_count()
    }
    fn maximum_channel_count(&self) -> u32 {
        self.mixer.maximum_channel_count()
    }
    fn create_channels(&self, count: u32) -> Result<(), MixerCode> {
        Ok(self.mixer.create_channels(count)?)
    }
    fn destroy_channels(&self) {
        self.mixer.destroy_channels();
    }
    fn play_channel(&self, channel: u32) -> Result<(), MixerCode> {
        Ok(self.mixer.play_channel(channel)?)
    }
    fn stop_channel(&self, channel: u32) {
        // (the manager stops a channel without asking whether it is empty)
        let _ = self.mixer.stop_channel(channel);
    }
    fn stop_all_channels(&self) {
        self.mixer.stop_all_channels();
    }
    fn set_channel_sample(&self, channel: u32, sample: Sample) -> Result<(), MixerCode> {
        Ok(self.mixer.set_channel_sample(channel, sample)?)
    }

    fn load_sample(&self, file: &FileSpec) -> Sample {
        let data = sys::read_file(file).and_then(|bytes| SampleData::decode(&bytes));
        self.mixer.add_sample(if self.unheard { data.map(|data| data.unheard()) } else { data })
    }
    fn duplicate_sample(&self, sample: Sample) -> Option<Sample> {
        self.mixer.duplicate_sample(sample)
    }
    fn delete_sample(&self, sample: Sample) {
        self.mixer.delete_sample(sample);
    }
    fn sample(&self, sample: Sample) -> Option<SampleState> {
        self.mixer.sample(sample)
    }
    fn stop_sample(&self, sample: Sample) {
        if let Some(channel) = self.mixer.sample(sample).and_then(|s| s.channel) {
            self.stop_channel(channel);
        }
    }
    fn playback_state(&self, sample: Sample) -> ChannelState {
        let channel = self.mixer.sample(sample).and_then(|s| s.channel);
        channel.map_or(ChannelState::Missing, |channel| self.mixer.channel_state(channel))
    }
    fn forget_sample_channel(&self, sample: Sample) {
        self.mixer.mark_sample_channel(sample, None);
    }
    fn set_sample_looping(&self, sample: Sample, looping: bool) {
        self.mixer.set_sample_looping(sample, looping);
    }
    fn set_sample_volume(&self, sample: Sample, volume: f32) -> Result<(), MixerCode> {
        self.mixer.set_sample_volume(sample, volume);
        Ok(())
    }
    fn set_sample_pan(&self, sample: Sample, pan: f32) -> Result<(), MixerCode> {
        self.mixer.set_sample_pan(sample, pan);
        Ok(())
    }
    fn set_sample_pitch(&self, sample: Sample, pitch: f32) -> Result<(), MixerCode> {
        self.mixer.set_sample_pitch(sample, pitch);
        Ok(())
    }
    fn set_sample_offset(&self, sample: Sample, offset: u32) {
        self.mixer.set_sample_offset(sample, offset);
    }
    fn sample_play_time(&self, sample: Sample) -> (i32, i32) {
        self.mixer.sample_play_time(sample).unwrap_or((0, 0))
    }

    fn volume(&self) -> f32 {
        self.mixer.volume()
    }
    fn set_volume(&self, volume: f32) -> Result<(), MixerCode> {
        Ok(self.mixer.set_volume(volume)?)
    }
    /// The device keeps its own latency.
    fn set_latency(&self, _milliseconds: u32) -> Result<(), MixerCode> {
        Ok(())
    }

    fn advance_game_clock(&self, game_ms: i64) {
        if let Some(device) = self.device.lock().as_mut() {
            device.advance_game_clock(game_ms);
        }
    }
    fn take_levels(&self) -> Option<MixStats> {
        Some(self.mixer.take_stats())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_on_the_game_clock_ends_after_its_length_in_game_time() {
        let settings = Arc::new(OutputSettings::default());
        let m = OutputMixer::new(settings, Output::GameClock, true);
        assert!(m.is_valid());
        assert_eq!((m.output_rate(), m.channel_count()), (None, 0), "closed again after the check");
        m.activate().unwrap();
        m.activate().unwrap(); // already open: nothing
        assert_eq!((m.output_rate(), m.channel_count()), (Some(48000), 32));

        let s = m.mixer.add_sample(Some(SampleData::tone(4800, 1, 48000))); // 100 ms
        m.set_channel_sample(3, s).unwrap();
        m.play_channel(3).unwrap();
        m.advance_game_clock(1000); // the clock starts here
        m.advance_game_clock(1090);
        assert_eq!(m.playback_state(s), ChannelState::Playing);
        assert_eq!(m.sample_play_time(s), (100, 10));
        m.advance_game_clock(1110);
        assert_eq!(m.playback_state(s), ChannelState::Idle);

        m.deactivate().unwrap();
        assert_eq!(m.sample(s).map(|s| s.channel), Some(None));
        assert_eq!((m.output_rate(), m.playback_state(s)), (None, ChannelState::Missing));
        m.delete_sample(s);
        assert_eq!(m.sample(s), None);
    }
}
