//! The game retains ownership of native sample lifetimes. Simulation reads the
//! same rows during class construction and playback, even with the arena borrowed.
use ee_data::tables::EeDataSoundFields;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, RwLock};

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

#[derive(Default, Debug)]
struct Index {
    handles: Vec<usize>,
    rows: BTreeMap<usize, Arc<SoundRecord>>,
}

#[derive(Default, Debug)]
pub struct Sounds(RwLock<Index>);

impl Sounds {
    pub fn replace(&self, rows: impl Iterator<Item = (usize, Arc<SoundRecord>)>) {
        let mut next = Index::default();
        for (handle, record) in rows {
            next.handles.push(handle);
            next.rows.insert(handle, record);
        }
        *self.0.write().unwrap() = next;
    }

    pub fn handle(&self, id: u32) -> usize {
        self.0.read().unwrap().handles.get(id as usize).copied().unwrap_or_default()
    }

    /// Let the caller supply synchronous output. No catalog lock may cross the call.
    pub fn play(&self, handle: usize, playback: Playback, node: Option<&mut usize>, output: impl FnOnce(Command<'_>)) {
        let Some(row) = self.record(handle) else { return };
        let (fields, sample) = row.snapshot();
        let (params, looping) = playback.resolve(fields);
        output(Command::Sample { handle, row: &row, sample, params, looping, node })
    }

    pub fn record(&self, key: usize) -> Option<Arc<SoundRecord>> {
        self.0.read().unwrap().rows.get(&key).cloned()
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

pub enum Command<'a> {
    OneShot(usize, [f32; 3]),
    Sample {
        handle: usize,
        row: &'a SoundRecord,
        sample: u32,
        params: [f32; 3],
        looping: bool,
        node: Option<&'a mut usize>,
    },
    Retain(usize),
    Release(usize),
    Stop(usize),
    StopUnlessLooping(usize),
    Looping(usize, &'a mut bool),
    Instance(usize, &'a mut u32),
    SampleId(usize, &'a mut u32),
    Parameters(usize, [f32; 3]),
}

#[cfg(not(test))]
pub(crate) fn submit(command: Command<'_>) {
    (crate::host::game().ee_units_snd_play)(command)
}

#[cfg(not(test))]
pub(crate) fn volume(handle: u64) -> f32 {
    crate::world::game_hooks::shared()
        .sounds
        .record(handle as usize)
        .map_or_else(|| EeDataSoundFields::default().mVolume, |r| r.snapshot().0.mVolume)
}

#[cfg(not(test))]
pub(crate) fn play(handle: u64, playback: Playback, node: Option<&mut usize>) {
    crate::world::game_hooks::shared().sounds.play(handle as usize, playback, node, submit);
}

#[cfg(not(test))]
pub(crate) fn referenced(handle: u64, params: [f32; 3]) -> u64 {
    let mut node = 0;
    play(handle, Playback::Spatial(params), Some(&mut node));
    node as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_rows_follow_the_owner_and_mirror_load_and_volume_changes() {
        let a = crate::world::game_hooks::SharedWorld::default();
        let b = crate::world::game_hooks::SharedWorld::default();
        let row = Arc::new(SoundRecord::new(EeDataSoundFields { mLooping: true, ..Default::default() }));
        a.sounds.replace([(7, row.clone())].into_iter());
        assert_eq!(a.sounds.handle(0), 7);
        assert_eq!(a.sounds.handle(u32::MAX), 0);
        assert_eq!(b.sounds.handle(0), 0);
        row.set_sample(34);
        row.set_volume(0.75);
        let (fields, id) = a.sounds.record(7).unwrap().snapshot();
        assert_eq!(id, 34);
        assert_eq!(Playback::DefaultVolume.resolve(fields), ([0.75, 0.0, 1.0], false));
        let params = [0.5, -0.25, 2.0];
        assert_eq!(Playback::Spatial(params).resolve(fields), (params, true));
        assert_eq!(Playback::Once(params).resolve(fields), (params, false));
        a.sounds.replace(std::iter::empty());
        assert!(a.sounds.record(7).is_none());
        assert_eq!(a.sounds.handle(0), 0);
    }
    #[test]
    fn playback_can_unload_the_catalog_before_returning_its_node() {
        let sounds = Sounds::default();
        let record = Arc::new(SoundRecord::new(EeDataSoundFields { mLooping: true, ..Default::default() }));
        record.set_sample(8);
        sounds.replace([(4, record)].into_iter());
        let mut result = 0;
        let params = [0.25, -0.5, 1.5];
        sounds.play(4, Playback::Spatial(params), Some(&mut result), |command| {
            let Command::Sample { handle, row, sample, params: actual, looping, node: Some(out) } = command else {
                panic!("expected referenced sample")
            };
            sounds.replace(std::iter::empty());
            row.set_sample(0);
            assert_eq!((handle, sample, actual, looping), (4, 8, params, true));
            *out = 25;
        });
        assert_eq!(result, 25);
        sounds.play(4, Playback::DefaultVolume, None, |_| panic!("stale row played"));
    }
}
