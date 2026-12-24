//! The sound mixer: the sample channels, the mixing arithmetic and the samples' and channels' bookkeeping
//! ([`mixer`]), the output device (cpal) and the decoder (symphonia) ([`device`]), and what the sound engine calls
//! ([`plugin`]: the trait, and [`OutputMixer`] behind it).

#[allow(clippy::module_inception)] // the module was the crate ee_mixer
pub mod mixer;

pub mod device;

pub mod plugin;

pub use mixer::{
    ChannelState, MixStats, Mixer, MixerRefusal, MusicSource, OutputSettings, Sample, SampleData, SampleState,
};
pub use plugin::{MixerPlugin, OutputMixer};
