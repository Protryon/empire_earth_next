//! The real mixer: the safe function table over [`Mixer`] and the output device (it replaced the old `SPIM*` C-ABI
//! plug-in shim). Compiled out of `cargo test`.

use std::sync::{Arc, Mutex, OnceLock};

use crate::mixer::mixer::{Mixer, SampleData, SampleHandle, SampleHost, SourceFn, CHANNEL_NONE};
use crate::mixer::plugin;
use crate::sound::objects::mixer_host;

struct PlatHost;

impl SampleHost for PlatHost {
    fn mixer_channel(&self, s: SampleHandle) -> u32 {
        mixer_host::mixer_channel(s)
    }
    fn set_mixer_channel(&self, s: SampleHandle, channel: u32) {
        mixer_host::set_mixer_channel(s, channel)
    }
    fn data(&self, s: SampleHandle) -> Option<Arc<SampleData>> {
        mixer_host::data(s)
    }
    fn is_looping(&self, s: SampleHandle) -> bool {
        mixer_host::is_looping(s)
    }
    fn pan(&self, s: SampleHandle) -> f32 {
        mixer_host::pan(s)
    }
    fn pitch(&self, s: SampleHandle) -> f32 {
        mixer_host::pitch(s)
    }
    fn volume(&self, s: SampleHandle) -> f32 {
        mixer_host::volume(s)
    }
    fn set_is_looping(&self, s: SampleHandle, looping: bool) {
        mixer_host::set_is_looping(s, looping)
    }
    fn set_pan(&self, s: SampleHandle, pan: f32) {
        mixer_host::set_pan(s, pan)
    }
    fn set_pitch(&self, s: SampleHandle, pitch: f32) {
        mixer_host::set_pitch(s, pitch)
    }
    fn set_volume(&self, s: SampleHandle, volume: f32) {
        mixer_host::set_volume(s, volume)
    }
}

static MIXER: OnceLock<Mixer<PlatHost>> = OnceLock::new();

fn mixer() -> &'static Mixer<PlatHost> {
    MIXER.get_or_init(|| Mixer::new(PlatHost))
}

/// The output device `SPIMSetOutputDevice` chose (empty: the system's default).
static OUTPUT_DEVICE: Mutex<String> = Mutex::new(String::new());

#[allow(non_snake_case)]
pub fn SPIMSetMasterVolume(volume: f32) {
    mixer().set_master_volume(volume);
}

#[allow(non_snake_case)]
pub fn SPIMSetMuted(muted: bool) {
    mixer().set_muted(muted);
}

#[allow(non_snake_case)]
pub fn SPIMSetOutputDevice(name: &str) {
    *OUTPUT_DEVICE.lock().unwrap_or_else(|e| e.into_inner()) = name.to_string();
}

#[allow(non_snake_case)]
pub fn SPIMGetOutputDevices() -> Vec<String> {
    crate::mixer::device::output_devices()
}

pub fn activate_mixer() -> i32 {
    if mixer().is_active() {
        return plugin::SPIM_OK;
    }
    let name = OUTPUT_DEVICE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    // the headless simulation mixes on the game's clock, so its sounds end at the same game time in every run
    let output = if ee_base::plat_core::sim::SIM_MODE.get() != 0 {
        crate::mixer::device::Output::GameClock
    } else {
        crate::mixer::device::Output::Device
    };
    let stats = crate::sound::managerobj::sound_stats();
    // Unheard channels only have to end at the right game time. The statistics are of the levels, so they need the mix.
    let unheard = crate::sound::managerobj::unheard();
    let mut frames = 0usize;
    let rate = crate::mixer::device::open(&name, output, move |buf| {
        if unheard {
            return mixer().advance(buf.len() / 2);
        }
        mixer().mix(buf);
        if stats {
            frames += buf.len() / 2;
            if frames >= mixer().output_rate().max(1) as usize {
                frames = 0;
                let s = mixer().take_stats();
                eprintln!(
                    "mixer: {} playing at most, peak {:.2} -> {:.2}, {:.0}% of frames limited",
                    s.most_playing,
                    s.peak_in,
                    s.peak_out,
                    100.0 * s.limited_frames as f64 / s.frames.max(1) as f64
                );
            }
        }
    });
    mixer().activated(rate);
    plugin::SPIM_OK
}

pub fn deactivate_mixer() -> i32 {
    if !mixer().is_active() {
        return plugin::SPIM_OK;
    }
    mixer().destroy_channels();
    crate::mixer::device::close();
    mixer().deactivated();
    plugin::SPIM_OK
}

pub fn plugin_is_valid() -> bool {
    if activate_mixer() != plugin::SPIM_OK {
        return false;
    }
    deactivate_mixer();
    true
}

pub fn create_channels(count: u32, _info: usize) -> i32 {
    mixer().create_channels(count)
}
pub fn destroy_channels() -> i32 {
    mixer().destroy_channels()
}
pub fn get_channel_count() -> u32 {
    mixer().channel_count()
}
pub fn get_maximum_channel_count() -> u32 {
    mixer().maximum_channel_count()
}
pub fn get_output_rate() -> u32 {
    mixer().output_rate()
}
pub fn is_channel_busy_playing(channel: u32) -> i32 {
    mixer().is_channel_busy_playing(channel)
}
pub fn play_channel(channel: u32) -> i32 {
    mixer().play_channel(channel)
}
pub fn stop_channel(channel: u32) -> i32 {
    mixer().stop_channel(channel)
}
pub fn stop_all_channels() -> i32 {
    mixer().stop_all_channels()
}
pub fn set_channel_sample(channel: u32, sample: usize) -> i32 {
    mixer().set_channel_sample(channel, sample)
}
pub fn set_sample_looping(sample: usize, looping: bool) {
    mixer().set_sample_looping(sample, looping);
}
pub fn set_sample_pan(sample: usize, pan: f32) -> i32 {
    mixer().set_sample_pan(sample, pan)
}
pub fn set_sample_pitch(sample: usize, pitch: f32) -> i32 {
    mixer().set_sample_pitch(sample, pitch)
}
pub fn set_sample_volume(sample: usize, volume: f32) -> i32 {
    mixer().set_sample_volume(sample, volume)
}
pub fn get_sample_offset(sample: usize) -> u32 {
    mixer().sample_offset(sample)
}
pub fn set_sample_offset(sample: usize, offset: u32) -> i32 {
    mixer().set_sample_offset(sample, offset)
}
pub fn get_sample_playback_time(sample: usize, total: &mut i32, remaining: &mut i32) -> i32 {
    let (code, t, r) = mixer().sample_play_back_time(sample);
    *total = t;
    *remaining = r;
    code
}
pub fn delete_wave_data(sample: usize) {
    let channel = mixer_host::mixer_channel(sample);
    if channel != CHANNEL_NONE {
        mixer().stop_channel(channel);
    }
    if mixer_host::data(sample).is_some() {
        mixer_host::set_data(sample, None);
    }
}
pub fn get_volume() -> f32 {
    mixer().volume()
}
pub fn set_volume(volume: f32) -> i32 {
    mixer().set_volume(volume)
}
pub fn set_music_source(source: Option<SourceFn>, context: usize) {
    mixer().set_music_source(source, context);
}
pub fn get_cpu_usage() -> f32 {
    0.0
}
pub fn get_direct_sound_interface() -> usize {
    0
}
pub fn get_highest_timer_delay() -> u32 {
    0
}
pub fn initialize_mixer(_window: usize) {}
pub fn mix_ahead() -> i32 {
    0
}
pub fn process_message(_msg: u32, _w: usize, _l: usize) -> bool {
    true
}
pub fn set_latency(_milliseconds: u32) -> i32 {
    0
}

pub fn duplicate_sample(sample: usize, out: &mut usize) -> i32 {
    let data = mixer_host::data(sample);
    let copy = mixer_host::duplicate(sample);
    mixer_host::set_data(copy, data);
    *out = copy;
    plugin::SPIM_OK
}

pub fn load_wave_data(file: &ee_base::fs::path_obj::FoundFile, sample: usize) -> i32 {
    let Some((name, bytes)) = ee_base::fs::spec::read_spec_bytes(file.as_file().as_spec()) else {
        return plugin::SPIM_NATIVE_ERROR;
    };
    let Some(d) = crate::mixer::device::decode(&bytes) else {
        return plugin::SPIM_FAILED;
    };
    let Some(mut data) = SampleData::new(&bytes, &d.pcm, d.channels, d.rate) else {
        return plugin::SPIM_FAILED;
    };
    if crate::sound::managerobj::unheard() {
        data = data.unheard();
    }
    let (frames, rate, frame_bytes) = (data.frames, data.rate, data.frame_bytes);
    mixer_host::set_wave_meta(sample, &name, data, bytes.len() as u32, frame_bytes, frames, rate);
    plugin::SPIM_OK
}

/// The real mixer's safe function table.
pub fn real_spim() -> crate::sound::mixerobj::Spim {
    crate::sound::mixerobj::Spim {
        activate_mixer: Some(activate_mixer),
        create_channels: Some(create_channels),
        deactivate_mixer: Some(deactivate_mixer),
        delete_wave_data: Some(delete_wave_data),
        destroy_channels: Some(destroy_channels),
        duplicate_sample: Some(duplicate_sample),
        get_channel_count: Some(get_channel_count),
        get_cpu_usage: Some(get_cpu_usage),
        get_direct_sound_interface: Some(get_direct_sound_interface),
        get_highest_timer_delay: Some(get_highest_timer_delay),
        get_maximum_channel_count: Some(get_maximum_channel_count),
        get_sample_playback_time: Some(get_sample_playback_time),
        get_sample_offset: Some(get_sample_offset),
        get_volume: Some(get_volume),
        initialize_mixer: Some(initialize_mixer),
        is_channel_busy_playing: Some(is_channel_busy_playing),
        load_wave_data: Some(load_wave_data),
        play_channel: Some(play_channel),
        process_message: Some(process_message),
        set_channel_sample: Some(set_channel_sample),
        mix_ahead: Some(mix_ahead),
        set_latency: Some(set_latency),
        set_sample_offset: Some(set_sample_offset),
        set_sample_looping: Some(set_sample_looping),
        set_sample_pan: Some(set_sample_pan),
        set_sample_pitch: Some(set_sample_pitch),
        set_sample_volume: Some(set_sample_volume),
        set_volume: Some(set_volume),
        stop_all_channels: Some(stop_all_channels),
        stop_channel: Some(stop_channel),
        get_output_rate: Some(get_output_rate),
        set_music_source: Some(set_music_source),
    }
}
