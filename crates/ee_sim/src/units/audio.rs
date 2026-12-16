//! The game retains ownership of native sample lifetimes. Simulation reads the
//! same rows during class construction and playback, even with the arena borrowed.
use crate::ids::SoundInstanceHandle;
use crate::world::game_hooks::GameWorld;
use ee_data::tables::EeDataSoundFields;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, RwLock, Weak};

#[derive(Debug)]
pub struct SoundRecord(Mutex<(EeDataSoundFields, u32)>);

impl SoundRecord {
    pub fn new(fields: EeDataSoundFields) -> Self {
        Self(Mutex::new((fields, 0)))
    }
    pub fn set_volume(&self, volume: f32) {
        self.0.lock().unwrap().0.mVolume = volume;
    }
    pub fn set_sample(&self, sample: u32) {
        self.0.lock().unwrap().1 = sample;
    }
    pub fn snapshot(&self) -> (EeDataSoundFields, u32) {
        *self.0.lock().unwrap()
    }
}

type Reply<T> = Arc<std::sync::OnceLock<T>>;

/// The game processes each request after releasing the arena. Load status and
/// voice IDs are available to the caller when that update returns. Headless
/// owners can leave the replies empty, as for an unavailable sound manager.
#[derive(Debug, PartialEq)]
pub enum Audio {
    Media {
        handle: usize,
        load: bool,
        reply: Reply<i32>,
    },
    OneShot {
        handle: usize,
        params: [f32; 3],
    },
    Play {
        handle: usize,
        sample: u32,
        params: [f32; 3],
        looping: bool,
        reply: Option<Reply<Option<SoundInstanceHandle>>>,
    },
    Voice {
        id: SoundInstanceHandle,
        action: VoiceAction,
    },
}

#[derive(Debug, PartialEq)]
pub enum VoiceAction {
    Retain,
    Release,
    Stop { unless_looping: bool },
    Parameters([f32; 3]),
    Inspect(VoiceProperty, Reply<u32>),
}

#[derive(Debug, PartialEq)]
pub enum VoiceProperty {
    Instance,
    Sample,
    Looping,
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
    rows: BTreeMap<usize, Weak<SoundRecord>>,
}

#[derive(Default, Debug)]
pub struct Sounds(RwLock<Index>);

impl Sounds {
    pub fn replace(&self, rows: impl Iterator<Item = (usize, Weak<SoundRecord>)>) {
        let (handles, rows) = rows.map(|(key, row)| (key, (key, row))).unzip();
        let mut index = self.0.write().unwrap();
        index.handles = handles;
        index.rows = rows;
    }

    pub fn handle(&self, id: u32) -> usize {
        self.0.read().unwrap().handles.get(id as usize).copied().unwrap_or_default()
    }

    pub fn record(&self, key: usize) -> Option<Arc<SoundRecord>> {
        self.0.read().unwrap().rows.get(&key)?.upgrade()
    }

    pub fn play(&self, owner: &dyn GameWorld, handle: usize, playback: Playback) {
        let Some(row) = self.record(handle) else { return };
        let (fields, sample) = row.snapshot();
        let (params, looping) = playback.resolve(fields);
        send(owner, Audio::Play { handle, sample, params, looping, reply: None });
    }

    pub fn referenced(&self, owner: &dyn GameWorld, handle: usize, params: [f32; 3]) -> Option<SoundInstanceHandle> {
        let (fields, sample) = self.record(handle)?.snapshot();
        let reply = Reply::default();
        send(owner, Audio::Play { handle, sample, params, looping: fields.mLooping, reply: Some(reply.clone()) });
        reply.get().copied().flatten()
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
        self.record(handle as usize).map_or_else(|| EeDataSoundFields::default().mVolume, |r| r.snapshot().0.mVolume)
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

/// Sample metadata and a session-local node ID captured from one unit.
/// The game resolves the ID again at each step, after any playback callbacks.
#[derive(Default)]
pub struct UnitAudio {
    pub catalog: Arc<Sounds>,
    pub current: Option<SoundInstanceHandle>,
}

impl UnitAudio {
    fn read(world: &crate::World, unit: u64) -> Self {
        Self {
            catalog: world.shared.sounds.clone(),
            current: world.units().get_by_handle(unit).and_then(|u| u.complex.mSound),
        }
    }

    pub(super) fn property(&self, owner: &dyn GameWorld, property: VoiceProperty) -> Option<u32> {
        let id = self.current?;
        let reply = Reply::default();
        voice(owner, id, VoiceAction::Inspect(property, reply.clone()));
        reply.get().copied()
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
        sounds.replace([(7, Arc::downgrade(&row))].into_iter());
        row
    }

    #[test]
    fn sound_rows_follow_the_owner_and_mirror_load_and_volume_changes() {
        let sounds = Arc::new(Sounds::default());
        let row = install(&sounds);
        assert_eq!(sounds.handle(0), 7);
        assert_eq!(sounds.handle(u32::MAX), 0);
        assert_eq!(Sounds::default().handle(0), 0);
        row.set_sample(34);
        row.set_volume(0.75);
        let (fields, id) = sounds.record(7).unwrap().snapshot();
        assert_eq!(id, 34);
        assert_eq!(Playback::DefaultVolume.resolve(fields), ([0.75, 0.0, 1.0], false));
        let params = [0.5, -0.25, 2.0];
        assert_eq!(Playback::Spatial(params).resolve(fields), (params, true));
        assert_eq!(Playback::Once(params).resolve(fields), (params, false));
        drop(row);
        assert!(sounds.record(7).is_none());
    }

    #[derive(Default)]
    struct Host {
        world: Mutex<crate::World>,
        refs: Mutex<usize>,
    }

    impl GameWorld for Host {
        fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            f(&self.world.try_lock().unwrap());
        }
        fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            let mut world = self.world.try_lock().unwrap();
            f(&mut world);
            let sounds = world.shared.sounds.clone();
            let outputs = world.take_outputs().unwrap();
            drop(world);
            for output in outputs {
                let crate::world::outputs::Output::Audio(request) = output else { panic!() };
                let mut refs = self.refs.lock().unwrap();
                match request {
                    Audio::Media { handle, load, reply } => {
                        sounds.record(handle).unwrap().set_sample(if load { 8 } else { 0 });
                        reply.set(0).unwrap();
                    }
                    Audio::Play { handle: 7, sample: 8, params, looping: true, reply: Some(reply) } => {
                        assert_eq!(params, [0.25, -0.5, 1.5]);
                        sounds.replace(std::iter::empty());
                        *refs += 1;
                        reply.set(SoundInstanceHandle::from_raw(25)).unwrap();
                    }
                    Audio::Voice { id, action } => {
                        assert_eq!(id.raw(), 25);
                        match action {
                            VoiceAction::Retain => *refs += 1,
                            VoiceAction::Release => *refs -= 1,
                            VoiceAction::Inspect(VoiceProperty::Sample, reply) => {
                                if *refs > 0 {
                                    reply.set(8).unwrap();
                                }
                            }
                            _ => panic!(),
                        }
                    }
                    _ => panic!("unexpected playback"),
                }
            }
        }
    }

    #[test]
    fn playback_can_replace_the_catalog_before_returning_a_world_local_voice() {
        let first = Host::default();
        let second = Host::default();
        let cue = Cue::new(&first.world.lock().unwrap(), 7);
        let sounds = &cue.catalog;
        let _row = install(sounds);
        assert_eq!(sounds.load_media(&first, 7, true), 0);
        let id = sounds.referenced(&first, 7, [0.25, -0.5, 1.5]).unwrap();
        assert_eq!(id.raw(), 25);
        assert_eq!(sounds.handle(0), 0);
        cue.play(&first, Playback::DefaultVolume);
        let bind = |host: &Host| {
            let mut world = host.world.lock().unwrap();
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.complex.mSound = Some(id);
            let (_, handle) = world.units_mut().insert(unit, false);
            UnitAudio::read(&world, handle)
        };
        let a = bind(&first);
        let b = bind(&second);
        assert_eq!(a.property(&first, VoiceProperty::Sample), Some(8));
        assert_eq!(b.property(&second, VoiceProperty::Sample), None);
        voice(&first, id, VoiceAction::Retain);
        voice(&first, id, VoiceAction::Release);
        assert_eq!(a.property(&first, VoiceProperty::Sample), Some(8));
        voice(&first, id, VoiceAction::Release);
        assert_eq!(a.property(&first, VoiceProperty::Sample), None);
    }
}
