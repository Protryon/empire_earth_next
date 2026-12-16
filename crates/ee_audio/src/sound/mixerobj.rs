//! `SEMixer` whole in Rust: a loaded mixer plug-in (its `SPIM*` entry points) with the conductor that plays scores
//! through it; the registry of mixers and the active mixer (`sActiveMixer`); `SEInitializeMixers` and `SEShutdown`'s
//! mixers. The decisions are `mixers.rs`'s. Mixers are addressed by safe 1-based `usize` handles (0 = none).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::mixer::mixer::SourceFn;
use crate::sound::conductorobj;
use crate::sound::mixers::{self, EngineHost, Host, Mixer, Registry};
use crate::sound::sys;

/// A mixer's music source: interleaved stereo float frames added at the output rate.
pub type EeSoundSource = Option<SourceFn>;

type F0 = Option<fn() -> i32>;
type FU = Option<fn() -> u32>;
type FChan = Option<fn(u32) -> i32>;
type FSampleF = Option<fn(usize, f32) -> i32>;
type FSource = Option<fn(EeSoundSource, usize)>;

/// The plug-in's entry points (`SPIM*`), as safe Rust function pointers.
#[derive(Clone, Copy, Default)]
pub struct EeSoundSpim {
    pub activate_mixer: F0,
    pub create_channels: Option<fn(u32, usize) -> i32>,
    pub deactivate_mixer: F0,
    pub delete_wave_data: Option<fn(usize)>,
    pub destroy_channels: F0,
    pub duplicate_sample: Option<fn(usize, &mut usize) -> i32>,
    pub get_channel_count: FU,
    pub get_cpu_usage: Option<fn() -> f32>,
    pub get_direct_sound_interface: Option<fn() -> usize>,
    pub get_highest_timer_delay: FU,
    pub get_maximum_channel_count: FU,
    pub get_sample_playback_time: Option<fn(usize, &mut i32, &mut i32) -> i32>,
    pub get_sample_offset: Option<fn(usize) -> u32>,
    pub get_volume: Option<fn() -> f32>,
    pub initialize_mixer: Option<fn(usize)>,
    pub is_channel_busy_playing: FChan,
    pub load_wave_data: Option<fn(&crate::sound::manager::FileSpec, usize) -> i32>,
    pub play_channel: FChan,
    pub process_message: Option<fn(u32, usize, usize) -> bool>,
    pub set_channel_sample: Option<fn(u32, usize) -> i32>,
    pub mix_ahead: F0,
    pub set_latency: FChan,
    pub set_sample_offset: Option<fn(usize, u32) -> i32>,
    pub set_sample_looping: Option<fn(usize, bool)>,
    pub set_sample_pan: FSampleF,
    pub set_sample_pitch: FSampleF,
    pub set_sample_volume: FSampleF,
    pub set_volume: Option<fn(f32) -> i32>,
    pub stop_all_channels: F0,
    pub stop_channel: FChan,
    /// This port's additions (optional).
    pub get_output_rate: FU,
    pub set_music_source: FSource,
}

/// The entry names, in `EeSoundSpim`'s order.
const NAMES: [&[u8]; 32] = [
    b"SPIMActivateMixer\0",
    b"SPIMCreateChannels\0",
    b"SPIMDeactivateMixer\0",
    b"SPIMDeleteWaveData\0",
    b"SPIMDestroyChannels\0",
    b"SPIMDuplicateSample\0",
    b"SPIMGetChannelCount\0",
    b"SPIMGetCPUUsage\0",
    b"SPIMGetDirectSoundInterface\0",
    b"SPIMGetHighestTimerDelay\0",
    b"SPIMGetMaximumChannelCount\0",
    b"SPIMGetSamplePlayBackTime\0",
    b"SPIMGetSampleOffset\0",
    b"SPIMGetVolume\0",
    b"SPIMInitializeMixer\0",
    b"SPIMIsChannelBusyPlaying\0",
    b"SPIMLoadWaveData\0",
    b"SPIMPlayChannel\0",
    b"SPIMProcessMessage\0",
    b"SPIMSetChannelSample\0",
    b"SPIMMixAhead\0",
    b"SPIMSetLatency\0",
    b"SPIMSetSampleOffset\0",
    b"SPIMSetSampleLooping\0",
    b"SPIMSetSamplePan\0",
    b"SPIMSetSamplePitch\0",
    b"SPIMSetSampleVolume\0",
    b"SPIMSetVolume\0",
    b"SPIMStopAllChannels\0",
    b"SPIMStopChannel\0",
    b"SPIMGetOutputRate\0",
    b"SPIMSetMusicSource\0",
];

/// The entry names the mixer asks for, without their NULs.
pub fn entry_names() -> impl Iterator<Item = &'static [u8]> {
    NAMES.iter().map(|n| &n[..n.len() - 1])
}

/// A mixer: its conductor handle, its plug-in module and the module's entry points.
pub struct EeSoundMixer {
    pub(crate) conductor: usize,
    module: usize,
    pub(crate) spim: EeSoundSpim,
}

/// `SEMixerStart` (Sound Engine's `SEInitializeMixers`): the directory, the window and the module being walked.
#[derive(Clone, Copy, Default)]
pub struct EeSoundMixerStart {
    pub directory: usize,
    pub window: usize,
    pub module: usize,
}

static MIXERS: Mutex<Vec<Option<EeSoundMixer>>> = Mutex::new(Vec::new());
/// `sActiveMixer` (1-based mixer handle, 0 = none).
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
static REGISTRY: Mutex<Registry> = Mutex::new(Registry::new());

fn mixers_tbl() -> std::sync::MutexGuard<'static, Vec<Option<EeSoundMixer>>> {
    MIXERS.lock().unwrap_or_else(|e| e.into_inner())
}

fn registry() -> std::sync::MutexGuard<'static, Registry> {
    REGISTRY.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn active() -> usize {
    ACTIVE.load(Ordering::SeqCst)
}

pub(crate) fn spim(m: usize) -> EeSoundSpim {
    mixers_tbl().get(m.wrapping_sub(1)).and_then(|o| o.as_ref()).map_or_else(EeSoundSpim::default, |o| o.spim)
}

/// `mixer->DeleteWaveData(sample)` (the sample's destructor).
pub(crate) fn delete_wave_data(m: usize, s: usize) {
    spim(m).delete_wave_data.expect("SPIMDeleteWaveData")(s)
}

/// `new SEMixer(module, window)`: the conductor first (its lock), then the registry, the entry points, the
/// plug-in's `SPIMInitializeMixer(window)` and the conductor's mixer.
pub(crate) fn create(module: usize, window: usize) -> usize {
    let conductor = conductorobj::create();
    let m = {
        let mut tbl = mixers_tbl();
        let entry = EeSoundMixer { conductor, module, spim: EeSoundSpim::default() };
        if let Some(i) = tbl.iter().position(Option::is_none) {
            tbl[i] = Some(entry);
            i + 1
        } else {
            tbl.push(Some(entry));
            tbl.len()
        }
    };
    registry().register(Mixer(m));
    let loaded = sys::load_spim(module);
    if let Some(Some(entry)) = mixers_tbl().get_mut(m - 1) {
        entry.spim = loaded;
    }
    loaded.initialize_mixer.expect("SPIMInitializeMixer")(window);
    conductorobj::set_mixer(conductor, m);
    m
}

/// `delete mixer`: the active one stops its music and deactivates, it leaves the registry, its module unloads;
/// then the conductor goes (stopping first if it runs).
pub(crate) fn delete(m: usize) {
    mixers::on_destroy(&mut Objects, Mixer(m));
    registry().unregister(Mixer(m));
    let Some((module, conductor)) =
        mixers_tbl().get(m.wrapping_sub(1)).and_then(|o| o.as_ref()).map(|o| (o.module, o.conductor))
    else {
        return;
    };
    sys::module_unload(module);
    conductorobj::destroy(conductor);
    if let Some(slot) = mixers_tbl().get_mut(m.wrapping_sub(1)) {
        *slot = None;
    }
}

struct Objects;

impl Host for Objects {
    fn active(&self) -> Option<Mixer> {
        let a = active();
        (a != 0).then_some(Mixer(a))
    }
    fn set_active(&mut self, m: Option<Mixer>) {
        ACTIVE.store(m.map_or(0, |m| m.0), Ordering::SeqCst)
    }
    fn stop_music(&mut self, m: Mixer) -> i32 {
        let c = ee_sound_mixer_conductor(m.0);
        conductorobj::ee_sound_conductor_set_state(c, 0)
    }
    fn activate(&mut self, m: Mixer) -> i32 {
        spim(m.0).activate_mixer.expect("SPIMActivateMixer")()
    }
    fn deactivate(&mut self, m: Mixer) -> i32 {
        spim(m.0).deactivate_mixer.expect("SPIMDeactivateMixer")()
    }
}

/// The start's walk over the plug-in table.
struct Start<'a>(Option<&'a mut EeSoundMixerStart>);

impl EngineHost for Start<'_> {
    fn first_module(&mut self) -> i32 {
        sys::first_module(self.0.as_deref_mut().expect("EeSoundMixerStart"))
    }
    fn next_module(&mut self) -> i32 {
        sys::next_module(self.0.as_deref_mut().expect("EeSoundMixerStart"))
    }
    fn create_mixer(&mut self) -> Mixer {
        let s = self.0.as_deref().expect("EeSoundMixerStart");
        Mixer(create(s.module, s.window))
    }
    fn is_valid(&mut self, m: Mixer) -> bool {
        let module = mixers_tbl().get(m.0.wrapping_sub(1)).and_then(|o| o.as_ref()).map_or(0, |o| o.module);
        sys::module_is_valid(module)
    }
    fn delete_mixer(&mut self, m: Mixer) {
        delete(m.0)
    }
    fn count(&mut self) -> u32 {
        registry().count()
    }
    fn first(&mut self) -> Option<Mixer> {
        registry().get(0).ok()
    }
}

/// `SEInitializeMixers`: a mixer for every valid sound plug-in; `kErrorNotFound` when none is left.
pub fn ee_sound_mixers_initialize(start: &mut EeSoundMixerStart) -> i32 {
    mixers::initialize_mixers(&mut Start(Some(start)))
}

/// `SEInitialize`: [`ee_sound_shutdown`] registered with the engine's shutdown list (ee_util), then the mixers.
pub fn ee_sound_initialize(directory: usize, window: usize) -> i32 {
    sys::ee_util_register_shutdown(ee_sound_shutdown);
    let mut start = EeSoundMixerStart { directory, window, module: 0 };
    ee_sound_mixers_initialize(&mut start)
}

/// `SEShutdown` (a shutdown-list function): every mixer deleted.
pub fn ee_sound_shutdown(_forced: bool) {
    ee_sound_mixers_delete_all();
}

/// `SEShutdown`'s mixers: the first one deleted until none is left.
pub fn ee_sound_mixers_delete_all() {
    mixers::delete_mixers(&mut Start(None))
}

/// `SEMixer::GetActiveMixer`.
pub fn ee_sound_mixer_active() -> usize {
    active()
}

/// `SEMixer::GetCount`.
pub fn ee_sound_mixer_count() -> u32 {
    registry().count()
}

/// `SEMixer::GetMixer`: `kErrorBeyondEnd` past the last (`out` untouched).
pub fn ee_sound_mixer_get(index: u32, out: &mut usize) -> i32 {
    match registry().get(index) {
        Ok(m) => {
            *out = m.0;
            mixers::OK
        }
        Err(e) => e,
    }
}

/// `SEMixer::UseMixer` (0: none).
pub fn ee_sound_mixer_use(m: usize) -> i32 {
    mixers::use_mixer(&mut Objects, (m != 0).then_some(Mixer(m)))
}

/// `SEMixer::GetConductor`.
pub fn ee_sound_mixer_conductor(m: usize) -> usize {
    mixers_tbl().get(m.wrapping_sub(1)).and_then(|o| o.as_ref()).map_or(0, |o| o.conductor)
}

/// `GetCPUUsage`.
pub fn ee_sound_mixer_cpu_usage(m: usize) -> f32 {
    spim(m).get_cpu_usage.expect("SPIMGetCPUUsage")()
}

/// `GetDirectSoundInterface`.
pub fn ee_sound_mixer_direct_sound(m: usize) -> usize {
    spim(m).get_direct_sound_interface.expect("SPIMGetDirectSoundInterface")()
}

/// `ProcessMessage`.
pub fn ee_sound_mixer_process_message(m: usize, message: u32, p1: usize, p2: usize) -> bool {
    spim(m).process_message.expect("SPIMProcessMessage")(message, p1, p2)
}

/// `GetOutputRate` (0 for a plug-in without it).
pub fn ee_sound_mixer_output_rate(m: usize) -> u32 {
    spim(m).get_output_rate.map_or(0, |f| f())
}

/// `SetMusicSource` (nothing for a plug-in without it).
pub fn ee_sound_mixer_set_music_source(m: usize, source: EeSoundSource, context: usize) {
    if let Some(f) = spim(m).set_music_source {
        f(source, context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_table_is_one_pointer_per_name() {
        assert_eq!(std::mem::size_of::<EeSoundSpim>(), NAMES.len() * std::mem::size_of::<usize>());
        assert!(NAMES.iter().all(|n| n.ends_with(b"\0") && n.starts_with(b"SPIM")));
    }
}
