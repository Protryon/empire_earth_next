//! The sound engine's one owner: the mixers with their conductors, the sound managers, the instance nodes and the
//! player's output settings.
//!
//! The game reaches it through `Copy` handles ([`MixerId`](super::mixerobj::MixerId),
//! [`ConductorId`](super::conductorobj::ConductorId), [`SoundManagerId`](super::managerobj::SoundManagerId)) and through
//! the node numbers its records hold (a unit's or an effect's sound), from the UI, the physics and the music threads.
//! None of them has a borrow of the engine, so it is the crate's one process-wide object. Everything below it is owned:
//! a mixer owns its plug-in, samples, device and conductor, and a conductor its loader and performance.
//!
//! Each lock here is a leaf: it is held for a lookup or an update of the table behind it, never across a call into a
//! mixer, a conductor or a manager. The device's thread takes none of them.

use std::sync::{Arc, LazyLock};

use parking_lot::Mutex;

use crate::mixer::{device, OutputSettings};
use crate::sound::managerobj::Managers;
use crate::sound::mixerobj::Mixers;
use crate::sound::objects::NodePool;

#[derive(Default)]
pub(crate) struct Engine {
    pub(crate) mixers: Mutex<Mixers>,
    pub(crate) managers: Mutex<Managers>,
    pub(crate) nodes: Mutex<NodePool>,
    /// Set from the preferences before there is a mixer, and shared with the mixers made later.
    pub(crate) output: Arc<OutputSettings>,
}

static ENGINE: LazyLock<Engine> = LazyLock::new(Engine::default);

pub(crate) fn engine() -> &'static Engine {
    &ENGINE
}

/// The volume of everything heard, the music included (0 to 1).
pub fn set_output_volume(volume: f32) {
    engine().output.set_volume(volume);
}

/// Silences the output without stopping a sound (the game's window lost the focus).
pub fn set_output_muted(muted: bool) {
    engine().output.set_muted(muted);
}

/// The playback device the next start of the mixer opens (empty: the system's default).
pub fn set_output_device(name: &str) {
    engine().output.set_device(name);
}

/// The names of the system's playback devices.
pub fn output_devices() -> Vec<String> {
    device::output_devices()
}
