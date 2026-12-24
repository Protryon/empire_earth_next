//! The mixers' registry and the Sound Engine's start and shutdown decisions (`SEMixer.cpp`, `Sound Engine.cpp`):
//! which plug-ins become mixers (every sound plug-in that says it is valid), which mixer is active and how a change of the active mixer stops, deactivates and activates, and the
//! order mixers are deleted at shutdown.
//!
//! The objects (a mixer's plug-in entry points and conductor, the plug-in module, the active mixer) are
//! [`super::mixerobj`]'s. The decisions reach them through [`Host`] and [`EngineHost`]; a mixer is a [`MixerId`].
//!
//! The mixing itself (volumes, pan, pitch, the channels) is the plug-in's ([`crate::mixer`]); the choice of channel
//! and the voice limits are the sound manager's ([`super::manager`]).

use std::fmt;
use std::num::NonZeroUsize;

/// `kErrorOK`.
#[cfg(test)]
pub(crate) const OK: i32 = 0;
/// `kErrorNotFound` and `kErrorFailed`: the engine's codes, for [`MixerError::code`].
pub(crate) const NOT_FOUND: i32 = 3;
/// `kErrorNoMoreFiles`: the end of the original's module walk.
#[cfg(test)]
pub(crate) const NO_MORE_FILES: i32 = 7;
pub(crate) const FAILED: i32 = 9;
/// `kErrorBeyondEnd`: `GetMixer` past the last mixer (here a `None`).
#[cfg(test)]
pub(crate) const BEYOND_END: i32 = 10;

/// A mixer (`SEMixer*`): a handle that is never 0, so `Option<MixerId>` stands for a nullable mixer pointer. Handles
/// are not reused after a mixer is deleted, so a stale handle names no mixer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MixerId(NonZeroUsize);

impl MixerId {
    /// The handle of the mixer made after `earlier` others.
    pub(crate) fn nth(earlier: usize) -> Self {
        MixerId(NonZeroUsize::MIN.checked_add(earlier).expect("mixer handles exhausted"))
    }
    /// The handle with this number (0: none).
    pub(crate) const fn from_raw(raw: usize) -> Option<Self> {
        match NonZeroUsize::new(raw) {
            Some(n) => Some(MixerId(n)),
            None => None,
        }
    }
    #[cfg(test)]
    pub(crate) const fn raw(self) -> usize {
        self.0.get()
    }
}

/// Why a mixer call failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixerError {
    /// The start found no valid sound plug-in (`kErrorNotFound`).
    NotFound,
    /// Stopping the active mixer's music, deactivating it or activating the new one failed (`kErrorFailed`).
    Failed,
    /// The handle names no mixer: never made, or deleted.
    Invalid,
    /// The plug-in table's walk failed with this engine code.
    ModuleWalk(i32),
}

impl MixerError {
    /// The engine's code: `kErrorNotFound`, `kErrorFailed` (also for an invalid handle) or the walk's own.
    pub const fn code(self) -> i32 {
        match self {
            MixerError::NotFound => NOT_FOUND,
            MixerError::Failed | MixerError::Invalid => FAILED,
            MixerError::ModuleWalk(code) => code,
        }
    }
}

impl fmt::Display for MixerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MixerError::NotFound => f.write_str("no valid sound plug-in"),
            MixerError::Failed => f.write_str("the active mixer could not be changed"),
            MixerError::Invalid => f.write_str("no such mixer"),
            MixerError::ModuleWalk(code) => write!(f, "the plug-in table's walk failed ({code})"),
        }
    }
}

impl std::error::Error for MixerError {}

/// A result as the engine's code (`kErrorOK` for success).
#[cfg(test)]
pub fn result_code(r: Result<(), MixerError>) -> i32 {
    r.map_or_else(MixerError::code, |()| OK)
}

/// One step of the plug-in table's walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleStep {
    /// A module of the sound type is current.
    Found,
    /// The table holds no more (`kErrorNoMoreFiles`).
    End,
    /// The walk failed with this engine code.
    Failed(i32),
}

impl ModuleStep {
    /// `PIMModule::GetFirstModule`'s or `GetNextModule`'s result, as the goldens' fake table answers.
    #[cfg(test)]
    pub const fn from_code(code: i32) -> Self {
        match code {
            OK => ModuleStep::Found,
            NO_MORE_FILES => ModuleStep::End,
            code => ModuleStep::Failed(code),
        }
    }
}

/// What the mixer decisions ask of the objects.
pub trait Host {
    /// `SEMixer::sActiveMixer`.
    fn active(&self) -> Option<MixerId>;
    fn set_active(&mut self, m: Option<MixerId>);
    /// `m->mConductor.SetConductorState(0)`: true when it succeeded.
    fn stop_music(&mut self, m: MixerId) -> bool;
    /// The plug-in's `SPIMActivateMixer` / `SPIMDeactivateMixer`: true when it succeeded.
    fn activate(&mut self, m: MixerId) -> bool;
    fn deactivate(&mut self, m: MixerId) -> bool;
}

/// `UseMixer`: the active mixer's music stopped and the mixer deactivated (either failing: [`MixerError::Failed`],
/// and it stays active), then the new one (None: none) activated.
pub fn use_mixer(h: &mut impl Host, m: Option<MixerId>) -> Result<(), MixerError> {
    if let Some(a) = h.active() {
        if !(h.stop_music(a) && h.deactivate(a)) {
            return Err(MixerError::Failed);
        }
        h.set_active(None);
    }
    let Some(m) = m else {
        return Ok(());
    };
    if !h.activate(m) {
        return Err(MixerError::Failed);
    }
    h.set_active(Some(m));
    Ok(())
}

/// The destructor's part before it leaves the registry: the active mixer stops its music and deactivates (their
/// results ignored) and nothing is active any more.
pub fn on_destroy(h: &mut impl Host, m: MixerId) {
    if h.active() == Some(m) {
        h.stop_music(m);
        h.deactivate(m);
        h.set_active(None);
    }
}

/// What the Sound Engine's start and shutdown ask of the objects: the plug-in table's walk and the mixers' life.
pub trait EngineHost {
    /// `PIMModule::GetFirstModule(directory, ' snd', module)`; the module is kept for the next calls.
    fn first_module(&mut self) -> ModuleStep;
    /// `PIMModule::GetNextModule(module)`.
    fn next_module(&mut self) -> ModuleStep;
    /// `new SEMixer(module, window)` (it registers itself).
    fn create_mixer(&mut self) -> MixerId;
    /// `mixer->IsValid()` (the plug-in's `PIMIsValid`).
    fn is_valid(&mut self, m: MixerId) -> bool;
    /// `delete mixer` (it leaves the registry and unloads its module).
    fn delete_mixer(&mut self, m: MixerId);
    /// How many mixers there are, and the first made.
    fn count(&mut self) -> u32;
    fn first(&mut self) -> Option<MixerId>;
}

/// `SEInitializeMixers`: a mixer for every module of the sound type, the invalid ones deleted at once;
/// [`MixerError::NotFound`] when none is left, [`MixerError::ModuleWalk`] when the walk failed.
pub fn initialize_mixers(h: &mut impl EngineHost) -> Result<(), MixerError> {
    let mut step = h.first_module();
    while step == ModuleStep::Found {
        let m = h.create_mixer();
        if !h.is_valid(m) {
            h.delete_mixer(m);
        }
        step = h.next_module();
    }
    match step {
        ModuleStep::Failed(code) => Err(MixerError::ModuleWalk(code)),
        _ if h.count() > 0 => Ok(()),
        _ => Err(MixerError::NotFound),
    }
}

/// `SEShutdown`'s mixers: the first one deleted until none is left.
pub fn delete_mixers(h: &mut impl EngineHost) {
    while h.count() > 0 {
        match h.first() {
            Some(m) => h.delete_mixer(m),
            None => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(i: usize) -> MixerId {
        MixerId::from_raw(i).unwrap()
    }

    #[test]
    fn a_handle_is_never_zero() {
        assert_eq!(MixerId::from_raw(0), None);
        assert_eq!(m(5).raw(), 5);
        assert_eq!(std::mem::size_of::<Option<MixerId>>(), std::mem::size_of::<usize>());
    }

    #[test]
    fn errors_keep_the_engine_codes() {
        assert_eq!(result_code(Ok(())), OK);
        assert_eq!(result_code(Err(MixerError::NotFound)), NOT_FOUND);
        assert_eq!(result_code(Err(MixerError::Failed)), FAILED);
        assert_eq!(result_code(Err(MixerError::ModuleWalk(4))), 4);
        assert_eq!(ModuleStep::from_code(OK), ModuleStep::Found);
        assert_eq!(ModuleStep::from_code(NO_MORE_FILES), ModuleStep::End);
        assert_eq!(ModuleStep::from_code(NOT_FOUND), ModuleStep::Failed(NOT_FOUND));
    }
}
