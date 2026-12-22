//! Screen music belongs to the sound manager. A separate mutex serializes track changes
//! and the deferred stop/start pair without holding the mixer lock between calls.
//! The toolkit replay uses the same decisions with a recording host.

use super::managerobj::{Node, SoundManagerId};

/// `StartMusic`'s default track when the volume comes up with no track chosen yet.
pub const INTRO: &[u8] = b"sounds\\eeintro.mp3";

/// The manager's music members and the sound manager as the bookkeeping asks about them.
pub trait MusicHost {
    /// `mSoundManager != NULL`.
    fn has_sound_manager(&self) -> bool;
    /// `mMusicVolume`.
    fn volume(&self) -> f32;
    fn set_volume(&mut self, v: f32);
    /// `mMusicFileName` (bytes).
    fn file_name(&self) -> Vec<u8>;
    fn set_file_name(&mut self, name: &[u8]);
    /// `PlatMbsLwr` of a copy of the name.
    fn lower(&self, name: &[u8]) -> Vec<u8>;
    /// `mMusicID` (`None`: no track loaded; the original's -1).
    fn music_id(&self) -> Option<u32>;
    fn set_music_id(&mut self, id: Option<u32>);
    /// `mStartMusic`, `mStopMusic`.
    fn start_flag(&self) -> bool;
    fn set_start_flag(&mut self, v: bool);
    fn stop_flag(&self) -> bool;
    fn set_stop_flag(&mut self, v: bool);
    /// `mMusicInstance` (`None`: nothing plays).
    fn instance(&self) -> Option<Node>;
    fn set_instance_field(&mut self, i: Option<Node>);
    /// The instance's `Reference()` / `Dereference()`.
    fn reference(&mut self, i: Node);
    fn dereference(&mut self, i: Node);
    /// The sound manager's `Stop(i, false)`, `Unload(id)`, `Load(name, 0, 1)` (`None`: failed),
    /// `PlayAndReturnReferencedNode(id, volume, 0, 1, true, NULL)` (`None`: no node),
    /// `SetSoundParameters(i, volume, 0, 1)`.
    fn stop(&mut self, i: Node);
    fn unload(&mut self, id: u32);
    fn load(&mut self, name: &[u8]) -> Option<u32>;
    fn play(&mut self, id: u32, volume: f32) -> Option<Node>;
    fn set_parameters(&mut self, i: Node, volume: f32);
    /// `mCriticalSection->Enter()` / `Leave()`.
    fn lock(&mut self);
    fn unlock(&mut self);
}

/// `RemoveSoundInstance`: drops the manager's reference to the playing instance.
pub fn remove_sound_instance(h: &mut impl MusicHost) {
    if let Some(i) = h.instance() {
        h.dereference(i);
    }
    h.set_instance_field(None);
}

/// `RemoveAndStopSoundInstance`: stops the playing instance and drops it.
pub fn remove_and_stop_sound_instance(h: &mut impl MusicHost) {
    if let Some(i) = h.instance() {
        h.stop(i);
        remove_sound_instance(h);
    }
}

/// `SetSoundInstance`: the reference moves to the new instance (nothing for the current one).
pub fn set_sound_instance(h: &mut impl MusicHost, i: Option<Node>) {
    if i == h.instance() {
        return;
    }
    remove_sound_instance(h);
    h.set_instance_field(i);
    if let Some(i) = i {
        h.reference(i);
    }
}

/// Plays the loaded track when nothing plays (the node comes referenced: the manager keeps one reference).
/// With no track loaded it plays the engine's none id, as the original did with -1.
fn play_if_silent(h: &mut impl MusicHost) {
    if h.instance().is_none() {
        let (id, v) = (h.music_id().unwrap_or(u32::MAX), h.volume());
        let node = h.play(id, v);
        set_sound_instance(h, node);
        if let Some(i) = h.instance() {
            h.dereference(i);
        }
    }
}

/// `StartMusic`: loads and starts a track unless it is the current one (the names compared lower-cased; the lower-
/// cased name is kept, the file is loaded by the name as given).
pub fn start_music(h: &mut impl MusicHost, name: &[u8]) {
    if !h.has_sound_manager() {
        return;
    }
    let lower = h.lower(name);
    if h.file_name() == lower {
        return;
    }
    h.set_stop_flag(true);
    if let Some(id) = h.music_id() {
        remove_and_stop_sound_instance(h);
        h.unload(id);
    }
    let id = h.load(name);
    h.set_music_id(id);
    if id.is_some() {
        h.set_file_name(&lower);
        h.set_start_flag(true);
        h.lock();
        play_if_silent(h);
        h.unlock();
    }
}

/// `StopMusic`: stops the music and unloads the track.
pub fn stop_music(h: &mut impl MusicHost) {
    remove_and_stop_sound_instance(h);
    let Some(id) = h.music_id() else {
        return;
    };
    h.unload(id);
    h.set_music_id(None);
    h.set_file_name(b"");
    h.set_stop_flag(true);
}

/// `SetMusicVolume`: down to 0 stops the music; up from 0 restarts the last track (or the intro); the playing
/// instance takes the new volume.
pub fn set_music_volume(h: &mut impl MusicHost, v: f32) {
    if h.volume() > 0.0 && v <= 0.0 {
        stop_music(h);
    } else if h.volume() <= 0.0 && v > 0.0 {
        let name = h.file_name();
        if name.is_empty() {
            start_music(h, INTRO);
        } else {
            h.set_file_name(b"");
            start_music(h, &name);
        }
    }
    h.set_volume(v);
    if let Some(i) = h.instance() {
        h.set_parameters(i, v);
    }
}

/// `UpdateUI`'s music step (inside the lock): a pending stop, then a pending start.
pub fn update_music(h: &mut impl MusicHost) {
    if h.stop_flag() {
        remove_and_stop_sound_instance(h);
        h.set_stop_flag(false);
    }
    if h.start_flag() {
        play_if_silent(h);
        h.set_start_flag(false);
    }
}

pub(super) struct State {
    name: Vec<u8>,
    id: Option<u32>,
    volume: f32,
    start: bool,
    stop: bool,
    instance: Option<Node>,
}

impl Default for State {
    fn default() -> Self {
        Self { name: Vec::new(), id: None, volume: 1.0, start: false, stop: false, instance: None }
    }
}

struct Playback<'a> {
    manager: SoundManagerId,
    state: &'a mut State,
}

impl MusicHost for Playback<'_> {
    fn has_sound_manager(&self) -> bool {
        true
    }
    fn volume(&self) -> f32 {
        self.state.volume
    }
    fn set_volume(&mut self, v: f32) {
        self.state.volume = v
    }
    fn file_name(&self) -> Vec<u8> {
        self.state.name.clone()
    }
    fn set_file_name(&mut self, name: &[u8]) {
        self.state.name = name.to_vec()
    }
    fn lower(&self, name: &[u8]) -> Vec<u8> {
        let mut name = name.to_vec();
        ee_base::plat_core::utf8::map_in_place(&mut name, ee_base::plat_core::utf8::fold);
        name
    }
    fn music_id(&self) -> Option<u32> {
        self.state.id
    }
    fn set_music_id(&mut self, id: Option<u32>) {
        self.state.id = id
    }
    fn start_flag(&self) -> bool {
        self.state.start
    }
    fn set_start_flag(&mut self, v: bool) {
        self.state.start = v
    }
    fn stop_flag(&self) -> bool {
        self.state.stop
    }
    fn set_stop_flag(&mut self, v: bool) {
        self.state.stop = v
    }
    fn instance(&self) -> Option<Node> {
        self.state.instance
    }
    fn set_instance_field(&mut self, i: Option<Node>) {
        self.state.instance = i
    }
    fn reference(&mut self, i: Node) {
        i.reference()
    }
    fn dereference(&mut self, i: Node) {
        i.dereference()
    }
    fn stop(&mut self, i: Node) {
        self.manager.stop_node(i, false);
    }
    fn unload(&mut self, id: u32) {
        let _ = self.manager.unload(id);
    }
    fn load(&mut self, name: &[u8]) -> Option<u32> {
        self.manager.load(name, 0, 1)
    }
    fn play(&mut self, id: u32, volume: f32) -> Option<Node> {
        self.manager.play_node(id, volume, 0.0, 1.0, true)
    }
    fn set_parameters(&mut self, i: Node, volume: f32) {
        let _ = self.manager.node_set_parameters(i, volume, 0.0, 1.0);
    }
    // The manager already holds the music mutex for the entire operation.
    fn lock(&mut self) {}
    fn unlock(&mut self) {}
}

fn with_playback(manager: SoundManagerId, f: impl FnOnce(&mut Playback<'_>)) {
    manager.with_menu_music(|state| f(&mut Playback { manager, state }));
}

/// Empty names leave playback alone. The database value `none` requests silence.
pub fn select(manager: SoundManagerId, name: &[u8]) {
    match name {
        b"" => {}
        b"none" => with_playback(manager, |h| stop_music(h)),
        _ if !name.contains(&0) => with_playback(manager, |h| start_music(h, name)),
        _ => {}
    }
}

pub fn set_volume(manager: SoundManagerId, volume: f32) {
    with_playback(manager, |h| set_music_volume(h, volume));
}

/// Apply the queued changes after screen events complete.
pub fn update(manager: SoundManagerId) {
    with_playback(manager, |h| update_music(h));
}

/// End a UI session before the sound manager tears down its samples.
pub fn release(manager: SoundManagerId) {
    with_playback(manager, |h| {
        remove_and_stop_sound_instance(h);
        *h.state = State::default();
    });
}

#[cfg(test)]
mod tests;
