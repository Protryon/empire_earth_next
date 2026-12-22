//! `SEMixer` whole in Rust: a loaded mixer plug-in (its `SPIM*` entry points) with the conductor that plays scores
//! through it; the mixers' owner ([`Mixers`]: every mixer, their registry and the active mixer, `sActiveMixer`);
//! `SEInitializeMixers` and `SEShutdown`'s mixers. The decisions are `mixers.rs`'s. A mixer is a [`MixerId`];
//! handles are not reused, so a deleted mixer's handle names no mixer and its calls answer `None` or
//! [`MixerError::Invalid`].

use std::sync::{Mutex, MutexGuard};

use crate::mixer::mixer::SourceFn;
use crate::sound::conductorobj::{self, ConductorId};
use crate::sound::mixers::{self, EngineHost, Host, ModuleStep, Registry};
pub use crate::sound::mixers::{MixerError, MixerId};
use crate::sound::sys;

/// A mixer's music source: interleaved stereo float frames added at the output rate.
pub type MusicSource = Option<SourceFn>;

type F0 = Option<fn() -> i32>;
type FU = Option<fn() -> u32>;
type FChan = Option<fn(u32) -> i32>;
type FSampleF = Option<fn(usize, f32) -> i32>;
type FSource = Option<fn(MusicSource, usize)>;

/// The plug-in's entry points (`SPIM*`), as safe Rust function pointers.
#[derive(Clone, Copy, Default)]
pub struct Spim {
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

/// The entry names, in `Spim`'s order.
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

/// A window message the mixer's plug-in may handle (`SPIMProcessMessage(message, wParam, lParam)`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowMessage {
    pub id: u32,
    pub wparam: usize,
    pub lparam: usize,
}

/// `SEMixerStart` (Sound Engine's `SEInitializeMixers`): the directory, the window and the module being walked.
#[derive(Clone, Copy, Default)]
pub struct MixerStart {
    pub directory: usize,
    pub window: usize,
    pub module: usize,
}

/// A mixer: its conductor handle, its plug-in module and the module's entry points.
struct Entry {
    id: MixerId,
    conductor: ConductorId,
    module: usize,
    spim: Spim,
}

/// The mixers' owner: every mixer made and not yet deleted, their registry (`SEMixer::sMixers`, creation order) and
/// the active mixer (`SEMixer::sActiveMixer`).
pub(crate) struct Mixers {
    /// the last handle given out (handles are never reused)
    last: usize,
    entries: Vec<Entry>,
    registry: Registry,
    active: Option<MixerId>,
}

impl Mixers {
    pub(crate) const fn new() -> Self {
        Mixers { last: 0, entries: Vec::new(), registry: Registry::new(), active: None }
    }

    /// The constructor's part: a new handle with the conductor and module, registered; no entry points yet.
    fn insert(&mut self, conductor: ConductorId, module: usize) -> MixerId {
        self.last = self.last.checked_add(1).expect("ee_sound: mixer handles exhausted");
        let id = MixerId::from_raw(self.last).expect("a handle past 0");
        self.entries.push(Entry { id, conductor, module, spim: Spim::default() });
        self.registry.register(id);
        id
    }

    fn entry(&self, m: MixerId) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == m)
    }

    fn entry_mut(&mut self, m: MixerId) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.id == m)
    }

    /// Whether the handle names a mixer (made and not deleted).
    fn contains(&self, m: MixerId) -> bool {
        self.entry(m).is_some()
    }

    /// The mixer's entry points (none for no mixer or a deleted one).
    fn spim(&self, m: Option<MixerId>) -> Spim {
        m.and_then(|m| self.entry(m)).map_or_else(Spim::default, |e| e.spim)
    }

    /// The mixer's last part: its entry gone (and no longer active).
    fn remove(&mut self, m: MixerId) {
        self.registry.unregister(m);
        self.entries.retain(|e| e.id != m);
        if self.active == Some(m) {
            self.active = None;
        }
    }
}

static MIXERS: Mutex<Mixers> = Mutex::new(Mixers::new());

/// The mixers, locked only for a lookup or an update: never across a call into a plug-in or a conductor.
fn mixers() -> MutexGuard<'static, Mixers> {
    MIXERS.lock().unwrap_or_else(|e| e.into_inner())
}

/// `SEMixer::sActiveMixer`.
pub fn active() -> Option<MixerId> {
    mixers().active
}

/// The active mixer's conductor.
pub fn active_conductor() -> Option<ConductorId> {
    active().and_then(MixerId::conductor)
}

/// The mixer's entry points (all `None` for no mixer or a deleted one).
pub(crate) fn spim(m: Option<MixerId>) -> Spim {
    mixers().spim(m)
}

/// `mixer->DeleteWaveData(sample)` (the sample's destructor).
pub(crate) fn delete_wave_data(m: Option<MixerId>, s: usize) {
    spim(m).delete_wave_data.expect("SPIMDeleteWaveData")(s)
}

/// `new SEMixer(module, window)`: the conductor first (its lock), then the registry, the entry points, the
/// plug-in's `SPIMInitializeMixer(window)` and the conductor's mixer.
pub(crate) fn create(module: usize, window: usize) -> MixerId {
    let conductor = conductorobj::create();
    let m = mixers().insert(conductor, module);
    let loaded = sys::load_spim(module);
    if let Some(entry) = mixers().entry_mut(m) {
        entry.spim = loaded;
    }
    loaded.initialize_mixer.expect("SPIMInitializeMixer")(window);
    conductorobj::set_mixer(conductor, m);
    m
}

/// `delete mixer`: the active one stops its music and deactivates, it leaves the registry, its module unloads;
/// then the conductor goes (stopping first if it runs), and last the mixer's entry points.
pub(crate) fn delete(m: MixerId) {
    mixers::on_destroy(&mut Objects, m);
    let parts = {
        let mut tbl = mixers();
        tbl.registry.unregister(m);
        tbl.entry(m).map(|e| (e.module, e.conductor))
    };
    let Some((module, conductor)) = parts else {
        return;
    };
    sys::module_unload(module);
    // the conductor may still turn the mixer's music source off: the entry stays until it is gone
    conductorobj::destroy(conductor);
    mixers().remove(m);
}

struct Objects;

impl Host for Objects {
    fn active(&self) -> Option<MixerId> {
        active()
    }
    fn set_active(&mut self, m: Option<MixerId>) {
        mixers().active = m;
    }
    fn stop_music(&mut self, m: MixerId) -> bool {
        m.conductor().is_some_and(|c| c.set_state(0).is_ok())
    }
    fn activate(&mut self, m: MixerId) -> bool {
        spim(Some(m)).activate_mixer.expect("SPIMActivateMixer")() == mixers::OK
    }
    fn deactivate(&mut self, m: MixerId) -> bool {
        spim(Some(m)).deactivate_mixer.expect("SPIMDeactivateMixer")() == mixers::OK
    }
}

/// The start's walk over the plug-in table.
struct Start<'a>(Option<&'a mut MixerStart>);

impl EngineHost for Start<'_> {
    fn first_module(&mut self) -> ModuleStep {
        ModuleStep::from_code(sys::first_module(self.0.as_deref_mut().expect("MixerStart")))
    }
    fn next_module(&mut self) -> ModuleStep {
        ModuleStep::from_code(sys::next_module(self.0.as_deref_mut().expect("MixerStart")))
    }
    fn create_mixer(&mut self) -> MixerId {
        let s = self.0.as_deref().expect("MixerStart");
        create(s.module, s.window)
    }
    fn is_valid(&mut self, m: MixerId) -> bool {
        let module = mixers().entry(m).map_or(0, |e| e.module);
        sys::module_is_valid(module)
    }
    fn delete_mixer(&mut self, m: MixerId) {
        delete(m)
    }
    fn count(&mut self) -> u32 {
        count()
    }
    fn first(&mut self) -> Option<MixerId> {
        get(0)
    }
}

/// `SEInitializeMixers`: a mixer for every valid sound plug-in; [`MixerError::NotFound`] when none is left.
pub fn initialize_mixers(start: &mut MixerStart) -> Result<(), MixerError> {
    mixers::initialize_mixers(&mut Start(Some(start)))
}

/// `SEInitialize`: [`shutdown`] registered with the engine's shutdown list (ee_util), then the mixers.
pub fn initialize(directory: usize, window: usize) -> Result<(), MixerError> {
    sys::ee_util_register_shutdown(shutdown);
    let mut start = MixerStart { directory, window, module: 0 };
    initialize_mixers(&mut start)
}

/// `SEShutdown` (a shutdown-list function): every mixer deleted.
pub fn shutdown(_forced: bool) {
    delete_all();
}

/// `SEShutdown`'s mixers: the first one deleted until none is left.
pub fn delete_all() {
    mixers::delete_mixers(&mut Start(None))
}

/// `SEMixer::GetCount`.
pub fn count() -> u32 {
    mixers().registry.count()
}

/// `SEMixer::GetMixer`: None past the last.
pub fn get(index: u32) -> Option<MixerId> {
    mixers().registry.get(index)
}

/// `SEMixer::UseMixer` (None: no mixer active). [`MixerError::Invalid`] for a handle that names no mixer (nothing
/// changes), [`MixerError::Failed`] when the switch failed.
pub fn use_mixer(m: Option<MixerId>) -> Result<(), MixerError> {
    if m.is_some_and(|m| !mixers().contains(m)) {
        return Err(MixerError::Invalid);
    }
    mixers::use_mixer(&mut Objects, m)
}

/// The calls on one mixer: `None` (or [`MixerError::Invalid`]) when the handle names no mixer.
impl MixerId {
    /// `SEMixer::GetConductor` (the conductor's handle).
    pub fn conductor(self) -> Option<ConductorId> {
        mixers().entry(self).map(|e| e.conductor)
    }

    fn entry_points(self) -> Option<Spim> {
        mixers().entry(self).map(|e| e.spim)
    }

    /// `GetCPUUsage`.
    pub fn cpu_usage(self) -> Option<f32> {
        self.entry_points().map(|s| s.get_cpu_usage.expect("SPIMGetCPUUsage")())
    }

    /// `GetDirectSoundInterface`.
    pub fn direct_sound(self) -> Option<usize> {
        self.entry_points().map(|s| s.get_direct_sound_interface.expect("SPIMGetDirectSoundInterface")())
    }

    /// `ProcessMessage`: whether the plug-in handled the message.
    pub fn process_message(self, message: WindowMessage) -> Option<bool> {
        self.entry_points()
            .map(|s| s.process_message.expect("SPIMProcessMessage")(message.id, message.wparam, message.lparam))
    }

    /// `GetOutputRate` (None also for a plug-in without it).
    pub fn output_rate(self) -> Option<u32> {
        self.entry_points().and_then(|s| s.get_output_rate).map(|f| f())
    }

    /// `SetMusicSource` (nothing for a plug-in without it).
    pub fn set_music_source(self, source: MusicSource, context: usize) -> Result<(), MixerError> {
        let spim = self.entry_points().ok_or(MixerError::Invalid)?;
        if let Some(f) = spim.set_music_source {
            f(source, context)
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_table_is_one_pointer_per_name() {
        assert_eq!(std::mem::size_of::<Spim>(), NAMES.len() * std::mem::size_of::<usize>());
        assert!(NAMES.iter().all(|n| n.ends_with(b"\0") && n.starts_with(b"SPIM")));
    }

    fn rate() -> u32 {
        44_100
    }

    fn cid(raw: usize) -> ConductorId {
        ConductorId::from_raw(raw).unwrap()
    }

    #[test]
    fn a_removed_mixer_is_gone_and_its_handle_is_not_reused() {
        let mut t = Mixers::new();
        let a = t.insert(cid(11), 1);
        let b = t.insert(cid(12), 2);
        t.entry_mut(a).unwrap().spim.get_output_rate = Some(rate);
        t.active = Some(a);
        assert!(t.contains(a) && t.contains(b));
        assert!(t.spim(Some(a)).get_output_rate.is_some());
        assert_eq!(t.registry.mixers, [a, b]);

        t.remove(a);
        assert!(!t.contains(a));
        assert!(t.entry(a).is_none());
        assert!(t.spim(Some(a)).get_output_rate.is_none());
        assert_eq!(t.active, None);
        assert_eq!(t.registry.mixers, [b]);
        assert_eq!(t.entry(b).map(|e| e.conductor), Some(cid(12)));

        let c = t.insert(cid(13), 3);
        assert_ne!(c, a);
        assert!(!t.contains(a));
        assert_eq!(t.registry.get(0), Some(b));
        assert_eq!(t.registry.get(1), Some(c));
        assert_eq!(t.registry.get(2), None);

        // removing again, or a mixer never made: nothing
        t.remove(a);
        t.remove(MixerId::from_raw(99).unwrap());
        assert_eq!(t.registry.count(), 2);
    }

    #[test]
    fn independent_owners_do_not_share_mixers() {
        let mut one = Mixers::new();
        let two = Mixers::new();
        let m = one.insert(cid(1), 1);
        assert!(one.contains(m));
        assert!(!two.contains(m));
        assert_eq!(two.registry.count(), 0);
        assert!(two.spim(None).activate_mixer.is_none());
    }

    #[test]
    fn an_invalid_handle_answers_none() {
        // never made in this process: the global table cannot hold it
        let m = MixerId::from_raw(usize::MAX).unwrap();
        assert_eq!(m.conductor(), None);
        assert_eq!(m.cpu_usage(), None);
        assert_eq!(m.direct_sound(), None);
        assert_eq!(m.process_message(WindowMessage::default()), None);
        assert_eq!(m.output_rate(), None);
        assert_eq!(m.set_music_source(None, 0), Err(MixerError::Invalid));
        assert_eq!(use_mixer(Some(m)), Err(MixerError::Invalid));
    }
}
