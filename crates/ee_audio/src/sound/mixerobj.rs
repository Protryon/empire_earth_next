//! `SEMixer`: a mixer plug-in with the conductor that plays scores through it; the mixers' owner ([`Mixers`]: every
//! mixer in creation order and the active one, `sActiveMixer`); `SEInitializeMixers` and `SEShutdown`'s mixers. The
//! decisions are `mixers.rs`'s. A mixer is a [`MixerId`]; handles are not reused, so a deleted mixer's handle names no
//! mixer and its calls answer `None` or [`MixerError::Invalid`].

use std::sync::Arc;

use crate::mixer::MixerPlugin;
use crate::sound::conductorobj::{ConductorId, SoundConductor};
use crate::sound::engine::engine;
use crate::sound::mixers::{self, EngineHost, Host, ModuleStep};
pub use crate::sound::mixers::{MixerError, MixerId};
use crate::sound::sys;

/// A mixer: its plug-in and its conductor.
struct Entry {
    id: MixerId,
    plugin: Arc<dyn MixerPlugin>,
    conductor: Arc<SoundConductor>,
}

/// The mixers' owner: every mixer made and not yet deleted (`SEMixer::sMixers`, creation order) and the active mixer
/// (`SEMixer::sActiveMixer`).
#[derive(Default)]
pub(crate) struct Mixers {
    /// the last handle given out (handles are never reused)
    last: usize,
    entries: Vec<Entry>,
    active: Option<MixerId>,
}

impl Mixers {
    /// The constructor's part: a new handle for the plug-in and its conductor.
    fn insert(&mut self, plugin: Arc<dyn MixerPlugin>, conductor: Arc<SoundConductor>) -> MixerId {
        self.last = self.last.checked_add(1).expect("ee_sound: mixer handles exhausted");
        let id = MixerId::from_raw(self.last).expect("a handle past 0");
        self.entries.push(Entry { id, plugin, conductor });
        id
    }

    fn entry(&self, m: MixerId) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == m)
    }

    fn plugin(&self, m: MixerId) -> Option<Arc<dyn MixerPlugin>> {
        self.entry(m).map(|e| Arc::clone(&e.plugin))
    }

    pub(crate) fn conductor(&self, c: ConductorId) -> Option<Arc<SoundConductor>> {
        self.entry(c.0).map(|e| Arc::clone(&e.conductor))
    }

    /// Every mixer's plug-in.
    fn plugins(&self) -> Vec<Arc<dyn MixerPlugin>> {
        self.entries.iter().map(|e| Arc::clone(&e.plugin)).collect()
    }

    /// The mixer out of the owner (and no longer active).
    fn remove(&mut self, m: MixerId) -> Option<Entry> {
        self.active.take_if(|active| *active == m);
        let index = self.entries.iter().position(|e| e.id == m)?;
        Some(self.entries.remove(index))
    }
}

/// `SEMixer::sActiveMixer`.
pub fn active() -> Option<MixerId> {
    engine().mixers.lock().active
}

/// The active mixer's conductor.
pub fn active_conductor() -> Option<ConductorId> {
    active().and_then(MixerId::conductor)
}

/// Every mixer on the game's clock mixes up to `game_ms`.
pub(crate) fn advance_game_clock(game_ms: i64) {
    let plugins = engine().mixers.lock().plugins();
    for plugin in plugins {
        plugin.advance_game_clock(game_ms);
    }
}

/// `new SEMixer(module)`: the plug-in and its conductor.
fn create() -> MixerId {
    let plugin = sys::load_plugin(&engine().output);
    let conductor = Arc::new(SoundConductor::new(Arc::clone(&plugin)));
    engine().mixers.lock().insert(plugin, conductor)
}

/// `delete mixer`: the active one stops its music and deactivates, it leaves the registry and the
/// conductor goes (stopping first if it runs).
fn delete(m: MixerId) {
    mixers::on_destroy(&mut Objects, m);
    let removed = engine().mixers.lock().remove(m);
    if let Some(entry) = removed {
        #[cfg(test)]
        sys::module_unload();
        entry.conductor.shut_down();
    }
}

struct Objects;

impl Host for Objects {
    fn active(&self) -> Option<MixerId> {
        active()
    }
    fn set_active(&mut self, m: Option<MixerId>) {
        engine().mixers.lock().active = m;
    }
    fn stop_music(&mut self, m: MixerId) -> bool {
        m.conductor().is_some_and(|c| c.set_running(false).is_ok())
    }
    fn activate(&mut self, m: MixerId) -> bool {
        m.plugin().is_some_and(|p| p.activate().is_ok())
    }
    fn deactivate(&mut self, m: MixerId) -> bool {
        m.plugin().is_some_and(|p| p.deactivate().is_ok())
    }
}

/// The start's walk over the sound plug-ins, and the shutdown's over the mixers.
struct Walk;

impl EngineHost for Walk {
    fn first_module(&mut self) -> ModuleStep {
        sys::first_module()
    }
    fn next_module(&mut self) -> ModuleStep {
        sys::next_module()
    }
    fn create_mixer(&mut self) -> MixerId {
        create()
    }
    fn is_valid(&mut self, m: MixerId) -> bool {
        m.plugin().is_some_and(|p| p.is_valid())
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
pub(crate) fn initialize_mixers() -> Result<(), MixerError> {
    mixers::initialize_mixers(&mut Walk)
}

/// `SEInitialize`: [`delete_all`] registered with the engine's shutdown list (ee_util), then the mixers.
pub fn initialize() -> Result<(), MixerError> {
    sys::ee_util_register_shutdown(|_forced| delete_all());
    initialize_mixers()
}

/// `SEShutdown`'s mixers: the first one deleted until none is left.
pub fn delete_all() {
    mixers::delete_mixers(&mut Walk)
}

/// `SEMixer::GetCount`.
pub fn count() -> u32 {
    engine().mixers.lock().entries.len() as u32
}

/// `SEMixer::GetMixer`: None past the last.
pub fn get(index: u32) -> Option<MixerId> {
    engine().mixers.lock().entries.get(index as usize).map(|e| e.id)
}

/// `SEMixer::UseMixer` (None: no mixer active). [`MixerError::Invalid`] for a handle that names no mixer (nothing
/// changes), [`MixerError::Failed`] when the switch failed.
pub fn use_mixer(m: Option<MixerId>) -> Result<(), MixerError> {
    if m.is_some_and(|m| m.plugin().is_none()) {
        return Err(MixerError::Invalid);
    }
    mixers::use_mixer(&mut Objects, m)
}

impl MixerId {
    /// `SEMixer::GetConductor` (None: the handle names no mixer).
    pub fn conductor(self) -> Option<ConductorId> {
        self.plugin().map(|_| ConductorId(self))
    }

    /// The mixer's plug-in (None: the handle names no mixer).
    pub(crate) fn plugin(self) -> Option<Arc<dyn MixerPlugin>> {
        engine().mixers.lock().plugin(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mixer::device::Output;
    use crate::mixer::OutputMixer;

    fn insert(mixers: &mut Mixers) -> MixerId {
        let plugin: Arc<dyn MixerPlugin> = Arc::new(OutputMixer::new(Arc::default(), Output::GameClock, true));
        let conductor = Arc::new(SoundConductor::new(Arc::clone(&plugin)));
        mixers.insert(plugin, conductor)
    }

    fn ids(mixers: &Mixers) -> Vec<MixerId> {
        mixers.entries.iter().map(|e| e.id).collect()
    }

    #[test]
    fn a_removed_mixer_and_its_conductor_are_gone_and_the_handle_is_not_reused() {
        let mut t = Mixers::default();
        let (a, b) = (insert(&mut t), insert(&mut t));
        t.active = Some(a);
        assert_eq!(ids(&t), [a, b], "in creation order");
        assert!(t.plugin(a).is_some() && t.conductor(ConductorId(a)).is_some());
        assert!(!Arc::ptr_eq(&t.conductor(ConductorId(a)).unwrap(), &t.conductor(ConductorId(b)).unwrap()));

        assert!(t.remove(a).is_some());
        assert!(t.plugin(a).is_none() && t.conductor(ConductorId(a)).is_none());
        assert_eq!(t.active, None);
        assert_eq!(ids(&t), [b]);

        t.active = Some(b);
        let c = insert(&mut t);
        assert_ne!(c, a);
        assert!(t.plugin(a).is_none());
        assert_eq!(ids(&t), [b, c]);

        // removing again, or a mixer never made: nothing
        assert!(t.remove(a).is_none());
        assert!(t.remove(MixerId::from_raw(99).unwrap()).is_none());
        assert_eq!((ids(&t), t.active), (vec![b, c], Some(b)));
    }

    #[test]
    fn independent_owners_do_not_share_mixers() {
        let mut one = Mixers::default();
        let two = Mixers::default();
        let m = insert(&mut one);
        assert!(one.plugin(m).is_some());
        assert!(two.plugin(m).is_none());
    }

    #[test]
    fn an_invalid_handle_answers_none() {
        // never made in this process: the engine cannot hold it
        let m = MixerId::from_raw(usize::MAX).unwrap();
        assert_eq!(m.conductor(), None);
        assert!(m.plugin().is_none());
        assert_eq!(use_mixer(Some(m)), Err(MixerError::Invalid));
    }
}
