//! The game retains ownership of native sample lifetimes. Simulation reads the
//! same rows during class construction and playback, even with the arena borrowed.
use crate::ids::SoundInstanceHandle;
use crate::world::game_hooks::GameWorld;
use ee_data::tables::EeDataSoundFields;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, RwLock, Weak};

#[derive(Debug)]
pub struct SoundRecord(Mutex<EeDataSoundFields>);

impl SoundRecord {
    pub fn new(fields: EeDataSoundFields) -> Self {
        Self(Mutex::new(fields))
    }
    pub fn set_volume(&self, volume: f32) {
        self.0.lock().unwrap().mVolume = volume;
    }
    pub fn snapshot(&self) -> EeDataSoundFields {
        *self.0.lock().unwrap()
    }
}

type Reply<T> = Arc<std::sync::OnceLock<T>>;

/// The game processes each request after releasing the arena. Load status and
/// voice IDs are available to the caller when that update returns. Headless
/// owners can leave the replies empty, as for an unavailable sound manager.
#[derive(Debug, PartialEq)]
pub enum Audio {
    Media { handle: usize, load: bool, reply: Reply<i32> },
    OneShot { handle: usize, params: [f32; 3] },
    Play { handle: usize, params: [f32; 3], looping: bool, voice: Option<SoundInstanceHandle> },
    Voice { id: SoundInstanceHandle, action: VoiceAction },
}

#[derive(Debug, PartialEq)]
pub enum VoiceAction {
    Release,
    Stop { unless_looping: bool },
    Parameters([f32; 3]),
}

/// A voice describes an animation's intent. A device can refuse playback,
/// exhaust channels or finish a sample without changing unit state.
#[derive(Debug, Clone, Copy)]
struct Voice {
    sample: u32,
    looping: bool,
    holders: usize,
}

#[derive(Debug, Default)]
pub(crate) struct Voices {
    last: usize,
    active: BTreeMap<SoundInstanceHandle, Voice>,
}

impl Voices {
    fn start(&mut self, sample: u32, looping: bool) -> SoundInstanceHandle {
        self.last = self.last.checked_add(1).expect("sound instance IDs exhausted");
        let id = SoundInstanceHandle::from_raw(self.last).unwrap();
        self.active.insert(id, Voice { sample, looping, holders: 1 });
        id
    }

    pub(crate) fn drain(&mut self) -> impl Iterator<Item = SoundInstanceHandle> + use<> {
        std::mem::take(&mut self.active).into_keys()
    }
}

pub(super) fn retain(owner: &dyn GameWorld, id: SoundInstanceHandle) {
    owner.update(|world| {
        if let Some(voice) = world.voices.active.get_mut(&id) {
            voice.holders += 1;
        }
    });
}

pub(super) fn release(owner: &dyn GameWorld, id: SoundInstanceHandle) {
    owner.update(|world| {
        let Some(voice) = world.voices.active.get_mut(&id) else { return };
        voice.holders -= 1;
        if voice.holders == 0 {
            world.voices.active.remove(&id);
            world.request_audio(Audio::Voice { id, action: VoiceAction::Release });
        }
    });
}

fn send(owner: &dyn GameWorld, request: Audio) {
    owner.update(|w| w.request_audio(request));
}

pub(super) fn voice(owner: &dyn GameWorld, id: SoundInstanceHandle, action: VoiceAction) {
    send(owner, Audio::Voice { id, action });
}

#[derive(Default, Debug)]
struct Index {
    handles: Vec<usize>,
    rows: BTreeMap<usize, (Weak<SoundRecord>, u32)>,
    next_sample: u32,
}

#[derive(Default, Debug)]
pub struct Sounds(RwLock<Index>);

impl Sounds {
    /// The sound manager groups samples by exact filename. Assign the
    /// equivalent keys in content order, independent of device load order.
    /// A new catalog receives fresh keys even if it reuses row addresses.
    pub fn replace<'a>(&self, rows: impl Iterator<Item = (usize, Weak<SoundRecord>, &'a [u8])>) {
        let mut next = Index::default();
        let mut samples = BTreeMap::new();
        for (key, row, name) in rows {
            let sample = *samples.entry(name).or_insert_with(|| {
                let id = next.next_sample;
                next.next_sample = id.checked_add(1).expect("sound sample IDs exhausted");
                id
            });
            next.handles.push(key);
            next.rows.insert(key, (row, sample));
        }
        // Finish the caller's iterator before locking. It may inspect the
        // outgoing catalog when constructing the replacement.
        let mut index = self.0.write().unwrap();
        next.next_sample = next.next_sample.checked_add(index.next_sample).expect("sound sample IDs exhausted");
        for (_, sample) in next.rows.values_mut() {
            *sample += index.next_sample;
        }
        *index = next;
    }

    fn lookup(&self, key: usize) -> Option<(Arc<SoundRecord>, u32)> {
        let index = self.0.read().unwrap();
        let (row, sample) = index.rows.get(&key)?;
        Some((row.upgrade()?, *sample))
    }

    pub(super) fn sample_id(&self, key: usize) -> Option<u32> {
        self.lookup(key).map(|(_, sample)| sample)
    }

    pub fn handle(&self, id: u32) -> usize {
        self.0.read().unwrap().handles.get(id as usize).copied().unwrap_or_default()
    }

    pub fn record(&self, key: usize) -> Option<Arc<SoundRecord>> {
        self.lookup(key).map(|(row, _)| row)
    }

    pub fn play(&self, owner: &dyn GameWorld, handle: usize, playback: Playback) {
        let Some(row) = self.record(handle) else { return };
        let (params, looping) = playback.resolve(row.snapshot());
        send(owner, Audio::Play { handle, params, looping, voice: None });
    }

    pub fn referenced(&self, owner: &dyn GameWorld, handle: usize, params: [f32; 3]) -> Option<SoundInstanceHandle> {
        let (row, sample) = self.lookup(handle)?;
        let looping = row.snapshot().mLooping;
        owner.update(|world| {
            if !std::ptr::eq(self, world.shared.sounds.as_ref()) {
                return None;
            }
            let id = world.voices.start(sample, looping);
            world.request_audio(Audio::Play { handle, params, looping, voice: Some(id) });
            Some(id)
        })
    }
}

/// A direct sample play can inherit its configured volume or loop flag.
/// One-shots use the separate load, play and register path.
pub enum Playback {
    DefaultVolume,
    Spatial([f32; 3]),
    Once([f32; 3]),
}

impl Playback {
    fn resolve(self, fields: EeDataSoundFields) -> ([f32; 3], bool) {
        match self {
            Self::DefaultVolume => ([fields.mVolume, 0.0, 1.0], false),
            Self::Spatial(params) => (params, fields.mLooping),
            Self::Once(params) => (params, false),
        }
    }
}

impl Sounds {
    pub fn try_load(&self, owner: &dyn GameWorld, handle: usize, load: bool) -> Option<i32> {
        self.record(handle)?;
        let reply = Reply::default();
        send(owner, Audio::Media { handle, load, reply: reply.clone() });
        reply.get().copied()
    }
    pub fn load_media(&self, owner: &dyn GameWorld, handle: usize, load: bool) -> i32 {
        self.try_load(owner, handle, load).unwrap_or(if load { 9 } else { 0 })
    }
    pub fn one_shot(&self, owner: &dyn GameWorld, handle: usize, params: [f32; 3]) {
        if self.record(handle).is_some() {
            send(owner, Audio::OneShot { handle, params });
        }
    }
    pub fn volume(&self, handle: u64) -> f32 {
        self.record(handle as usize).map_or_else(|| EeDataSoundFields::default().mVolume, |r| r.snapshot().mVolume)
    }
}

/// Keep the catalog that provided a link until playback. Only the handle
/// crosses class callbacks, not a pinned sample row.
pub struct Cue {
    pub handle: u64,
    pub(super) catalog: Arc<Sounds>,
}

impl Cue {
    pub(crate) fn new(world: &crate::World, handle: u64) -> Self {
        Self { handle, catalog: world.shared.sounds.clone() }
    }

    pub(crate) fn play(&self, owner: &dyn GameWorld, playback: Playback) {
        self.catalog.play(owner, self.handle as usize, playback);
    }
    pub(crate) fn one_shot(&self, owner: &dyn GameWorld, params: [f32; 3]) {
        self.catalog.one_shot(owner, self.handle as usize, params);
    }
    #[cfg(test)]
    pub(crate) fn mock(handle: u64) -> Self {
        Self { handle, catalog: Arc::default() }
    }
}

#[cfg(not(test))]
#[derive(Clone, Copy)]
pub(crate) enum UnitCue {
    Death,
    Creation,
}

#[cfg(not(test))]
impl crate::units::cu_records::RecordQuery for UnitCue {
    type Value = Cue;
    fn resolve(self, world: &crate::World, unit: u64) -> Cue {
        let stats = world
            .units()
            .get_by_handle(unit)
            .and_then(|u| world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)));
        Cue::new(
            world,
            stats.map_or(0, |upgrade| match self {
                Self::Death => upgrade.links.mDeathSound.raw() as u64,
                Self::Creation => upgrade.links.mCreationSound.raw() as u64,
            }),
        )
    }
}

/// A unit's animation voice and catalog from the same World borrow.
#[derive(Default)]
pub struct UnitAudio {
    pub catalog: Arc<Sounds>,
    pub current: Option<SoundInstanceHandle>,
    playing: Option<Voice>,
}

impl UnitAudio {
    pub(super) fn read(world: &crate::World, unit: u64) -> Self {
        let current = world.units().get_by_handle(unit).and_then(|u| u.complex.mSound);
        let playing = current.and_then(|id| world.voices.active.get(&id).copied());
        Self { catalog: world.shared.sounds.clone(), current, playing }
    }

    pub(super) fn sample(&self) -> Option<u32> {
        self.playing.map(|voice| voice.sample)
    }

    /// A repeated loop frame updates its existing native voice or retries a
    /// previously declined request. Periodic spatial refreshes never restart it.
    pub(super) fn repeat_loop(&self, owner: &dyn GameWorld, handle: usize, params: [f32; 3]) -> bool {
        let Some(id) = self.current else { return false };
        if !self.playing.is_some_and(|voice| voice.looping) {
            return false;
        }
        send(owner, Audio::Play { handle, params, looping: true, voice: Some(id) });
        true
    }
}

#[cfg(not(test))]
#[derive(Clone, Copy)]
pub(super) struct PlaybackSource;

#[cfg(not(test))]
impl crate::units::cu_records::RecordQuery for PlaybackSource {
    type Value = UnitAudio;
    fn resolve(self, world: &crate::World, unit: u64) -> UnitAudio {
        UnitAudio::read(world, unit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install(sounds: &Arc<Sounds>) -> Arc<SoundRecord> {
        let row = Arc::new(SoundRecord::new(EeDataSoundFields { mLooping: true, ..Default::default() }));
        sounds.replace([(7, Arc::downgrade(&row), b"loop.wav".as_slice())].into_iter());
        row
    }

    #[test]
    fn sound_rows_follow_the_owner_and_mirror_volume_changes() {
        let sounds = Arc::new(Sounds::default());
        let row = install(&sounds);
        assert_eq!(sounds.handle(0), 7);
        assert_eq!(sounds.handle(u32::MAX), 0);
        assert_eq!(Sounds::default().handle(0), 0);
        row.set_volume(0.75);
        let fields = sounds.record(7).unwrap().snapshot();
        assert_eq!(Playback::DefaultVolume.resolve(fields), ([0.75, 0.0, 1.0], false));
        let params = [0.5, -0.25, 2.0];
        assert_eq!(Playback::Spatial(params).resolve(fields), (params, true));
        assert_eq!(Playback::Once(params).resolve(fields), (params, false));
        drop(row);
        assert!(sounds.record(7).is_none());
    }

    #[test]
    fn logical_voices_survive_catalog_changes_and_release_only_the_last_reference() {
        use crate::world::game_hooks::WorldStore;
        use crate::world::outputs::Output;
        use crate::World;
        let first = WorldStore::default();
        let second = WorldStore::default();
        let sounds = first.shared().sounds.clone();
        let row = install(&sounds);
        let params = [0.25, -0.5, 1.5];
        assert_eq!(sounds.referenced(&second, 7, params), None);
        let id = sounds.referenced(&first, 7, params).unwrap();
        let bind = |host: &WorldStore| {
            host.update(|world| {
                let mut unit = Box::new(crate::world::Unit::new(true));
                unit.complex.mSound = Some(id);
                world.units_mut().insert(unit, false).1
            })
        };
        let a = bind(&first);
        let b = bind(&second);
        let snapshot = || first.inspect(|world| UnitAudio::read(world, a));
        assert_eq!(snapshot().sample(), Some(0));
        assert!(second.inspect(|world| UnitAudio::read(world, b).sample()).is_none());
        assert!(snapshot().repeat_loop(&first, 7, params));
        drop(row);
        let _next = install(&sounds);
        assert_ne!(snapshot().sample(), sounds.sample_id(7));
        retain(&first, id);
        release(&first, id);
        assert_eq!(snapshot().sample(), Some(0));
        release(&first, id);
        assert_eq!(snapshot().sample(), None);
        release(&first, id);
        let play = || Output::Audio(Audio::Play { handle: 7, params, looping: true, voice: Some(id) });
        assert_eq!(
            first.update(World::take_outputs).unwrap(),
            [play(), play(), Output::Audio(Audio::Voice { id, action: VoiceAction::Release })]
        );
        assert!(second.update(World::take_outputs).is_none());
    }

    #[test]
    fn playback_can_reenter_and_retire_the_catalog_before_returning() {
        use crate::world::game_hooks::{Access, OutputBatch, OutputSink, WorldStore};
        use crate::world::outputs::Output;
        use std::sync::atomic::AtomicBool;

        #[derive(Default)]
        struct Host {
            world: WorldStore,
            teams: AtomicBool,
        }
        impl GameWorld for Host {
            fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
                Access::Connected { store: &self.world, has_teams: &self.teams, sink: self }
            }
        }
        impl OutputSink for Host {
            fn deliver(&self, batch: OutputBatch<'_>) {
                let records = batch.into_records();
                let [Output::Audio(Audio::Play { voice: Some(id), .. })] = records.as_slice() else { panic!() };
                assert!(self.world.inspect(|w| w.voices.active.contains_key(id)));
                self.world.shared().sounds.replace(std::iter::empty());
            }
        }
        let host = Host::default();
        let sounds = host.world.shared().sounds.clone();
        let _row = install(&sounds);
        let id = sounds.referenced(&host, 7, [1., 0., 1.]).unwrap();
        assert_eq!(sounds.handle(0), 0);
        assert!(host.world.inspect(|w| w.voices.active[&id].looping));
    }

    #[test]
    fn sample_aliases_and_voice_ids_are_independent_of_the_device() {
        use crate::world::game_hooks::WorldStore;
        use crate::world::outputs::Output;
        use crate::World;
        let owner = WorldStore::default();
        let sounds = owner.shared().sounds.clone();
        let row = Arc::new(SoundRecord::new(Default::default()));
        sounds.replace(
            [(7, &b"a"[..]), (8, &b"b"[..]), (9, &b"a"[..])]
                .into_iter()
                .map(|(id, name)| (id, Arc::downgrade(&row), name)),
        );
        assert_eq!(sounds.sample_id(7), sounds.sample_id(9));
        assert_ne!(sounds.sample_id(7), sounds.sample_id(8));
        let play = || sounds.referenced(&owner, 7, [1., 0., 1.]).unwrap();
        let old = play();
        owner.update(World::take_outputs);
        owner.update(World::clear);
        assert_eq!(
            owner.update(World::take_outputs).unwrap(),
            [Output::Audio(Audio::Voice { id: old, action: VoiceAction::Release }),]
        );
        let new = play();
        assert_ne!(new, old);
        release(&owner, old);
        assert!(owner.inspect(|world| world.voices.active.contains_key(&new)));
    }
}
