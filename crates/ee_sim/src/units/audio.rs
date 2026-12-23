//! The game retains ownership of native sample lifetimes. Simulation reads the
//! same rows during class construction and playback, even with the arena borrowed.
use super::step::UnitStep;
use crate::ids::{SoundInstanceHandle, SoundObjectHandle, UnitHandle};
use crate::world::appended::Appended;
use crate::world::game_hooks::GameWorld;
use crate::world::outputs::MediaRequest;
use ee_data::tables::EeDataSoundFields;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Weak};

/// A playing sound of the sound engine, by its number there. A calamity's or an effect's record holds a reference to
/// it for the game; the simulation never looks at it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundNode(pub std::num::NonZeroUsize);

/// Only the volume changes after loading: the debug sound page sets it.
#[derive(Debug)]
pub struct SoundRecord {
    fields: EeDataSoundFields,
    volume: AtomicU32,
}

impl SoundRecord {
    pub fn new(fields: EeDataSoundFields) -> Self {
        Self { volume: AtomicU32::new(fields.mVolume.to_bits()), fields }
    }
    pub fn set_volume(&self, volume: f32) {
        self.volume.store(volume.to_bits(), Ordering::Relaxed);
    }
    pub fn snapshot(&self) -> EeDataSoundFields {
        EeDataSoundFields { mVolume: f32::from_bits(self.volume.load(Ordering::Relaxed)), ..self.fields }
    }
}

/// Voice commands run after the World borrow ends. Media lifetime
/// requests travel separately so an upgrade can identify a failed load.
#[derive(Debug, PartialEq)]
pub enum Audio {
    OneShot { handle: SoundObjectHandle, params: [f32; 3] },
    Play { handle: SoundObjectHandle, params: [f32; 3], looping: bool, voice: Option<SoundInstanceHandle> },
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

impl UnitStep<'_> {
    /// Resolve the unit's current sound at the point its holder changes.
    fn sound(&self) -> Option<SoundInstanceHandle> {
        self.world.units().get(self.key?)?.complex.mSound
    }

    pub(super) fn retain_sound(self) {
        let Some(id) = self.sound() else { return };
        if let Some(voice) = self.world.voices.active.get_mut(&id) {
            voice.holders += 1;
        }
    }

    pub(super) fn adjust_sound(self, params: [f32; 3]) {
        if let Some(id) = self.sound() {
            self.world.request_audio(Audio::Voice { id, action: VoiceAction::Parameters(params) });
        }
    }

    #[cfg(not(test))]
    pub(super) fn stop_sound(&mut self, unless_looping: bool) {
        if let Some(id) = self.sound() {
            self.world.request_audio(Audio::Voice { id, action: VoiceAction::Stop { unless_looping } });
        }
    }
}

/// Returns true only when releasing this reference queues a native callback.
/// The old unit field must stay visible through that callback.
fn release_in(world: &mut crate::World, id: SoundInstanceHandle) -> bool {
    let Some(voice) = world.voices.active.get_mut(&id) else { return false };
    voice.holders -= 1;
    if voice.holders != 0 {
        return false;
    }
    world.voices.active.remove(&id);
    world.request_audio(Audio::Voice { id, action: VoiceAction::Release });
    true
}

/// Playback transfers the initial voice reference to the unit. A copy
/// instead retains the source voice after the previous one has been freed.
pub(super) enum VoiceChange<'a> {
    Invalidate,
    Frame(SoundObjectHandle),
    StopAndClear { unless_looping: bool },
    Repeat { id: SoundInstanceHandle, handle: SoundObjectHandle, params: [f32; 3] },
    Animation { catalog: &'a Sounds, handle: SoundObjectHandle, params: [f32; 3] },
    Copy(Option<UnitHandle>),
    Clear,
}

enum VoicePhase<'a> {
    Start(VoiceChange<'a>),
    Played(SoundInstanceHandle),
    Released { next: Option<SoundInstanceHandle>, retain: bool },
}

impl VoiceChange<'_> {
    pub(super) fn apply(self, _owner: &dyn GameWorld, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        let mut phase = Some(VoicePhase::Start(self));
        while let Some(current) = phase {
            // Only the observer can supply the next voice. Never retain a
            // unit record while the device handles a stop, play or release.
            phase = current.advance(UnitStep::for_tick(sim_world, unit));
            _owner.flush_outputs_in(sim_world);
        }
    }
}

impl VoicePhase<'_> {
    /// Playback may reenter before the old voice is read. Copy snapshots
    /// the source before releasing the destination, even for self copies.
    fn advance(self, step: UnitStep<'_>) -> Option<Self> {
        let (next, retain) = match self {
            Self::Start(VoiceChange::Invalidate) => {
                let mut step = step;
                step.drop_path();
                let stop = Self::Start(VoiceChange::StopAndClear { unless_looping: false });
                // A previous notification can change or even release the
                // attached voice while observing the already-cleared path.
                return if step.world.has_outputs() { Some(stop) } else { stop.advance(step) };
            }
            Self::Start(VoiceChange::StopAndClear { unless_looping }) => {
                let id = step.sound()?;
                step.world.request_audio(Audio::Voice { id, action: VoiceAction::Stop { unless_looping } });
                // A stop may change the attached voice. Clear the current link after delivery.
                return Some(Self::Start(VoiceChange::Clear));
            }
            Self::Start(VoiceChange::Repeat { id, handle, params }) => {
                step.world.request_audio(Audio::Play { handle, params, looping: true, voice: Some(id) });
                return None;
            }
            Self::Start(VoiceChange::Frame(sound)) => {
                let params = super::uck_dispatch::SpatialSound::read(
                    step.world,
                    step.handle,
                    super::unit_queries::DispatchClass::Own,
                )
                .parameters(step.world, sound);
                let catalog = step.world.shared.sounds.clone();
                if let Some(id) = catalog.start_in(step.world, sound, params) {
                    return Some(Self::Played(id));
                }
                (None, false)
            }
            Self::Start(VoiceChange::Animation { catalog, handle, params }) => {
                if let Some(id) = catalog.start_in(step.world, handle, params) {
                    return Some(Self::Played(id));
                }
                (None, false)
            }
            Self::Start(VoiceChange::Copy(source)) => {
                (step.world.units().get_by_handle(source).and_then(|u| u.complex.mSound), true)
            }
            Self::Start(VoiceChange::Clear) => (None, false),
            Self::Played(id) => (Some(id), false),
            Self::Released { next, retain } => {
                Self::attach(step, next, retain);
                return None;
            }
        };
        if step.sound().is_some_and(|id| release_in(step.world, id)) {
            return Some(Self::Released { next, retain });
        }
        Self::attach(step, next, retain);
        None
    }

    fn attach(step: UnitStep<'_>, next: Option<SoundInstanceHandle>, retain: bool) {
        if let Some(unit) = step.key.and_then(|key| step.world.units_mut().get_mut(key)) {
            unit.complex.mSound = next;
            if retain {
                step.retain_sound();
            }
        } else if let (false, Some(id)) = (retain, next) {
            release_in(step.world, id);
        }
    }
}

#[derive(Default, Debug)]
struct Index {
    handles: Vec<SoundObjectHandle>,
    rows: BTreeMap<SoundObjectHandle, (Weak<SoundRecord>, u32)>,
    next_sample: u32,
}

/// The db is loaded once. The shutdown adds an empty index.
#[derive(Default, Debug)]
pub struct Sounds {
    index: Appended<Index>,
    unheard: std::sync::atomic::AtomicBool,
}

impl Sounds {
    fn index(&self) -> Option<&Index> {
        self.index.iter().last()
    }

    /// Nobody hears this game: its voices are kept, but not moved along with their units.
    pub fn set_unheard(&self, unheard: bool) {
        self.unheard.store(unheard, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn unheard(&self) -> bool {
        self.unheard.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The sound manager groups samples by exact filename. Assign the
    /// equivalent keys in content order, independent of device load order.
    /// A new catalog receives fresh keys even if it reuses row addresses.
    pub fn replace<'a>(&self, rows: impl Iterator<Item = (SoundObjectHandle, Weak<SoundRecord>, &'a [u8])>) {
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
        let used = self.index().map_or(0, |index| index.next_sample);
        next.next_sample = next.next_sample.checked_add(used).expect("sound sample IDs exhausted");
        for (_, sample) in next.rows.values_mut() {
            *sample += used;
        }
        self.index.push(next);
    }

    fn lookup(&self, key: SoundObjectHandle) -> Option<(Arc<SoundRecord>, u32)> {
        let (row, sample) = self.index()?.rows.get(&key)?;
        Some((row.upgrade()?, *sample))
    }

    pub(super) fn sample_id(&self, key: SoundObjectHandle) -> Option<u32> {
        self.lookup(key).map(|(_, sample)| sample)
    }

    pub fn handle(&self, id: u32) -> Option<SoundObjectHandle> {
        self.index().and_then(|index| index.handles.get(id as usize)).copied()
    }

    pub fn record(&self, key: SoundObjectHandle) -> Option<Arc<SoundRecord>> {
        self.lookup(key).map(|(row, _)| row)
    }

    fn playback(&self, handle: SoundObjectHandle, playback: Playback) -> Option<Audio> {
        let row = self.record(handle)?;
        let (params, looping) = playback.resolve(row.snapshot());
        Some(Audio::Play { handle, params, looping, voice: None })
    }

    pub fn play(
        &self,
        owner: &dyn GameWorld,
        handle: SoundObjectHandle,
        playback: Playback,
        sim_world: &mut crate::World,
    ) {
        if let Some(request) = self.playback(handle, playback) {
            MediaRequest::audio(request).submit(owner, sim_world);
        }
    }

    fn start_in(
        &self,
        world: &mut crate::World,
        handle: SoundObjectHandle,
        params: [f32; 3],
    ) -> Option<SoundInstanceHandle> {
        if !std::ptr::eq(self, world.shared.sounds.as_ref()) {
            return None;
        }
        let (row, sample) = self.lookup(handle)?;
        let looping = row.snapshot().mLooping;
        let id = world.voices.start(sample, looping);
        world.request_audio(Audio::Play { handle, params, looping, voice: Some(id) });
        Some(id)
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
    pub fn one_shot(
        &self,
        owner: &dyn GameWorld,
        handle: SoundObjectHandle,
        params: [f32; 3],
        sim_world: &mut crate::World,
    ) {
        if self.record(handle).is_some() {
            MediaRequest::audio(Audio::OneShot { handle, params }).submit(owner, sim_world);
        }
    }
    pub fn volume(&self, handle: SoundObjectHandle) -> f32 {
        self.record(handle).map_or_else(|| EeDataSoundFields::default().mVolume, |r| r.snapshot().mVolume)
    }
}

/// Keep the catalog that provided a link until playback. Only the handle
/// crosses class callbacks, not a pinned sample row.
pub struct Cue {
    pub handle: SoundObjectHandle,
    pub(super) catalog: Arc<Sounds>,
}

impl Cue {
    pub(crate) fn new(world: &crate::World, handle: SoundObjectHandle) -> Self {
        Self { handle, catalog: world.shared.sounds.clone() }
    }

    /// Enqueue a resolved cue without re-entering the owner. Delivery
    /// starts only when the enclosing world edit has finished.
    pub(crate) fn queue(&self, world: &mut crate::World, playback: Playback) {
        if let Some(request) = self.catalog.playback(self.handle, playback) {
            world.request_audio(request);
        }
    }

    pub(crate) fn play(&self, owner: &dyn GameWorld, playback: Playback, sim_world: &mut crate::World) {
        self.catalog.play(owner, self.handle, playback, sim_world);
    }
    #[cfg(not(test))]
    pub(super) fn queue_once(&self, world: &mut crate::World, params: [f32; 3]) {
        let handle = self.handle;
        if self.catalog.record(handle).is_some() {
            world.request_audio(Audio::OneShot { handle, params });
        }
    }
    pub(crate) fn one_shot(&self, owner: &dyn GameWorld, params: [f32; 3], sim_world: &mut crate::World) {
        self.catalog.one_shot(owner, self.handle, params, sim_world);
    }
    #[cfg(test)]
    pub(crate) fn mock(handle: usize) -> Self {
        Self { handle: SoundObjectHandle::fixture(handle), catalog: Arc::default() }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum UnitCue {
    Death,
    #[cfg(not(test))]
    Creation,
}

impl UnitCue {
    pub(super) fn handle(self, world: &crate::World, unit: Option<UnitHandle>) -> Option<SoundObjectHandle> {
        let upgrade = world.upgrade(world.units().get_by_handle(unit)?.unit.mStats)?;
        match self {
            Self::Death => upgrade.links.mDeathSound,
            #[cfg(not(test))]
            Self::Creation => upgrade.links.mCreationSound,
        }
    }
}

#[cfg(not(test))]
impl crate::units::cu_records::RecordQuery for UnitCue {
    type Value = Option<Cue>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Option<Cue> {
        self.handle(world, unit).map(|sound| Cue::new(world, sound))
    }
}

/// A unit's animation voice and catalog from the same World borrow.
#[derive(Default)]
pub struct UnitAudio {
    pub catalog: Arc<Sounds>,
    pub current: Option<SoundInstanceHandle>,
    playing: Option<Voice>,
}

/// Return the camera position for a visible source. A spectator still needs a
/// valid tile. Project the result only after leaving the arena.
pub(super) fn sound_camera(world: &crate::World, source: Option<[f32; 3]>) -> Option<[f32; 3]> {
    let w = crate::world::WorldView::from_world(world)?;
    if let Some(at) = source {
        let tile = w.map()?.tile(i64::from(at[0].floor() as i32 as u32), i64::from(at[1].floor() as i32 as u32))?;
        let player = w.current_player()?;
        if !player.sees_all() && tile.visibility(player.id() as usize) <= 1 {
            return None;
        }
    }
    let m = w.rts().get().mTransformation.m;
    Some([m[0][3], m[1][3], m[2][3]])
}

pub(super) fn project_audio(
    view: &crate::world::camera_targets::CameraView,
    camera: Option<[f32; 3]>,
    volume: f32,
    at: [f32; 3],
) -> [f32; 3] {
    use super::uu_world;
    let view = uu_world::sound_view(camera, || uu_world::project_sound(view, at));
    uu_world::sound_parameters(&view, volume, at)
}

impl UnitAudio {
    pub(super) fn read(world: &crate::World, unit: impl Into<super::rec::UnitRef>) -> Self {
        Self::of_sound(world, unit.into().get_in(world.units()).and_then(|u| u.complex.mSound))
    }

    pub(super) fn of_sound(world: &crate::World, current: Option<SoundInstanceHandle>) -> Self {
        let playing = current.and_then(|id| world.voices.active.get(&id).copied());
        Self { catalog: world.shared.sounds.clone(), current, playing }
    }

    pub(super) fn sample(&self) -> Option<u32> {
        self.playing.map(|voice| voice.sample)
    }

    /// A repeated loop frame updates its existing native voice or retries a
    /// previously declined request. Periodic spatial refreshes never restart it.
    pub(super) fn animation(&self, same: bool, handle: SoundObjectHandle, params: [f32; 3]) -> VoiceChange<'_> {
        if same && self.playing.is_some_and(|voice| voice.looping) {
            if let Some(id) = self.current {
                return VoiceChange::Repeat { id, handle, params };
            }
        }
        VoiceChange::Animation { catalog: &self.catalog, handle, params }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const fn sound(tag: usize) -> SoundObjectHandle {
        SoundObjectHandle::fixture(tag)
    }

    fn install(sounds: &Arc<Sounds>) -> Arc<SoundRecord> {
        let row = Arc::new(SoundRecord::new(EeDataSoundFields { mLooping: true, ..Default::default() }));
        sounds.replace([(sound(7), Arc::downgrade(&row), b"loop.wav".as_slice())].into_iter());
        row
    }

    #[test]
    fn sound_rows_follow_the_owner_and_mirror_volume_changes() {
        let sounds = Arc::new(Sounds::default());
        let row = install(&sounds);
        assert_eq!(sounds.handle(0), Some(sound(7)));
        assert_eq!(sounds.handle(u32::MAX), None);
        assert_eq!(Sounds::default().handle(0), None);
        row.set_volume(0.75);
        let fields = sounds.record(sound(7)).unwrap().snapshot();
        assert_eq!(Playback::DefaultVolume.resolve(fields), ([0.75, 0.0, 1.0], false));
        let params = [0.5, -0.25, 2.0];
        assert_eq!(Playback::Spatial(params).resolve(fields), (params, true));
        assert_eq!(Playback::Once(params).resolve(fields), (params, false));
        drop(row);
        assert!(sounds.record(sound(7)).is_none());
    }

    #[test]
    fn queued_cues_capture_playback_before_catalog_changes() {
        use crate::world::outputs::Output;
        let mut world = crate::World::new();
        let catalog = world.shared.sounds.clone();
        let row = install(&catalog);
        row.set_volume(0.75);
        let cue = Cue { handle: sound(7), catalog };
        cue.queue(&mut world, Playback::DefaultVolume);
        row.set_volume(0.25);
        cue.queue(&mut world, Playback::Spatial([1., 0., 1.]));
        drop(row);
        cue.queue(&mut world, Playback::DefaultVolume);
        assert_eq!(
            world.take_outputs().unwrap(),
            [
                Output::Audio(Audio::Play { handle: sound(7), params: [0.75, 0., 1.], looping: false, voice: None }),
                Output::Audio(Audio::Play { handle: sound(7), params: [1., 0., 1.], looping: true, voice: None }),
            ]
        );
    }

    #[test]
    fn animation_and_invalidation_clear_the_voice_attached_after_stop_delivery() {
        for unless_looping in [true, false] {
            stop_then_replace(unless_looping);
        }
    }

    fn stop_then_replace(unless_looping: bool) {
        use crate::world::outputs::Output;
        let mut world = crate::World::new();
        let old = world.voices.start(1, true);
        let next = world.voices.start(2, false);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.complex.mSound = Some(old);
        let (key, unit) = world.units_mut().insert(unit, false);
        let change =
            if unless_looping { VoiceChange::StopAndClear { unless_looping } } else { VoiceChange::Invalidate };
        let clear = VoicePhase::Start(change).advance(UnitStep::for_tick(&mut world, unit)).unwrap();
        assert_eq!(
            world.take_outputs().unwrap(),
            [Output::Audio(Audio::Voice { id: old, action: VoiceAction::Stop { unless_looping } })]
        );
        world.units_mut().get_mut(key).unwrap().complex.mSound = Some(next);
        let detach = clear.advance(UnitStep::for_tick(&mut world, unit)).unwrap();
        assert_eq!(
            world.take_outputs().unwrap(),
            [Output::Audio(Audio::Voice { id: next, action: VoiceAction::Release })]
        );
        assert_eq!(UnitAudio::read(&world, unit).current, Some(next));
        assert!(detach.advance(UnitStep::for_tick(&mut world, unit)).is_none());
        assert_eq!(UnitAudio::read(&world, unit).current, None);
    }

    #[test]
    fn invalidation_drops_the_path_before_a_pending_output_replaces_the_voice() {
        use crate::world::outputs::Output;
        let mut world = crate::World::new();
        let next = world.voices.start(2, false);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.waypoints = Some(Box::default());
        let (key, handle) = world.units_mut().insert(unit, false);
        let mut step = UnitStep::for_tick(&mut world, handle);
        step.append_waypoint([1., 2., 0.], true);
        assert_eq!(step.world.units().get(key).unwrap().waypoints.as_ref().unwrap().len(), 1);
        step.world.announce_result(false, Vec::new());
        let stop = VoicePhase::Start(VoiceChange::Invalidate).advance(step).unwrap();
        assert!(world.units().get(key).unwrap().waypoints.as_ref().unwrap().is_empty());
        assert_eq!(world.take_outputs().unwrap().len(), 1);
        world.units_mut().get_mut(key).unwrap().complex.mSound = Some(next);
        assert!(stop.advance(UnitStep::for_tick(&mut world, handle)).is_some());
        assert_eq!(
            world.take_outputs().unwrap(),
            [Output::Audio(Audio::Voice { id: next, action: VoiceAction::Stop { unless_looping: false } })]
        );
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
        assert_eq!(second.update(|world| sounds.start_in(world, sound(7), params)), None);
        let id = first.update(|world| sounds.start_in(world, sound(7), params)).unwrap();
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
        first.update(|sim_world| {
            UnitAudio::read(sim_world, a).animation(true, sound(7), params).apply(
                &first,
                UnitHandle::from_u64(a),
                sim_world,
            )
        });
        drop(row);
        let _next = install(&sounds);
        assert_ne!(snapshot().sample(), sounds.sample_id(sound(7)));
        first.update(|world| super::super::step::UnitStep::for_tick(world, a).retain_sound());
        first.update(|world| release_in(world, id));
        assert_eq!(snapshot().sample(), Some(0));
        first.update(|world| release_in(world, id));
        assert_eq!(snapshot().sample(), None);
        first.update(|world| release_in(world, id));
        let play = || Output::Audio(Audio::Play { handle: sound(7), params, looping: true, voice: Some(id) });
        assert_eq!(
            first.update(World::take_outputs).unwrap(),
            [play(), play(), Output::Audio(Audio::Voice { id, action: VoiceAction::Release })]
        );
        assert!(second.update(World::take_outputs).is_none());
    }

    #[test]
    fn animation_replacement_delivers_play_then_release_before_installing_the_new_voice() {
        use crate::world::game_hooks::{Access, LocalHost, WorldStore};
        use crate::world::outputs::Output;
        struct Host {
            world: WorldStore,
            unit: UnitHandle,
            seen: Mutex<Vec<(Audio, Option<SoundInstanceHandle>)>>,
        }
        impl GameWorld for Host {
            fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
                Access::Connected(self)
            }
        }
        impl LocalHost for Host {
            fn store(&self) -> &WorldStore {
                &self.world
            }
            fn deliver_in(&self, batch: Vec<Output>, world: &mut crate::World) {
                let current = UnitAudio::read(world, self.unit).current;
                for record in batch {
                    let Output::Audio(request) = record else { panic!() };
                    self.seen.lock().unwrap().push((request, current));
                }
            }
        }
        let world = WorldStore::default();
        let unit =
            world.update(|world| world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false).1);
        let host = Host { world, unit, seen: Mutex::default() };
        let sounds = host.world.shared().sounds.clone();
        let _row = install(&sounds);
        let params = [0.25, 0., 1.];
        // Without a published viewer the first frame must play silently.
        let frame_params = [0., 0., 1.];
        host.world.update(|sim_world| VoiceChange::Frame(sound(7)).apply(&host, Some(unit), sim_world));
        let copy =
            host.world.update(|world| world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false).1);
        host.world.update(|sim_world| VoiceChange::Copy(Some(unit)).apply(&host, Some(copy), sim_world));
        let old = host.world.inspect(|world| {
            let old = UnitAudio::read(world, unit).current.unwrap();
            assert_eq!(UnitAudio::read(world, copy).current, Some(old));
            assert_eq!(world.voices.active[&old].holders, 2);
            old
        });
        host.world.update(|sim_world| VoiceChange::Clear.apply(&host, Some(copy), sim_world));
        host.world.inspect(|world| {
            assert!(UnitAudio::read(world, copy).current.is_none());
            assert_eq!(world.voices.active[&old].holders, 1);
        });
        host.world.update(|sim_world| {
            VoiceChange::Animation { catalog: &sounds, handle: sound(7), params }.apply(&host, Some(unit), sim_world)
        });
        let new = host.world.inspect(|world| {
            let id = UnitAudio::read(world, unit).current.unwrap();
            assert_eq!(world.voices.active[&id].holders, 1);
            assert!(!world.voices.active.contains_key(&old));
            id
        });
        let play = |id| Audio::Play { handle: sound(7), params, looping: true, voice: Some(id) };
        assert_eq!(
            *host.seen.lock().unwrap(),
            [
                (Audio::Play { handle: sound(7), params: frame_params, looping: true, voice: Some(old) }, None),
                (play(new), Some(old)),
                (Audio::Voice { id: old, action: VoiceAction::Release }, Some(old)),
            ]
        );
        host.world.update(|sim_world| {
            VoiceChange::Animation { catalog: &sounds, handle: sound(99), params }.apply(&host, Some(unit), sim_world)
        });
        assert!(host
            .world
            .inspect(|world| UnitAudio::read(world, unit).current.is_none() && world.voices.active.is_empty()));
        assert_eq!(
            host.seen.lock().unwrap().last(),
            Some(&(Audio::Voice { id: new, action: VoiceAction::Release }, Some(new)))
        );
    }

    #[test]
    fn playback_can_reenter_and_retire_the_catalog_before_returning() {
        use crate::world::game_hooks::{Access, LocalHost, WorldStore};
        use crate::world::outputs::Output;

        #[derive(Default)]
        struct Host {
            world: WorldStore,
        }
        impl GameWorld for Host {
            fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
                Access::Connected(self)
            }
        }
        impl LocalHost for Host {
            fn store(&self) -> &WorldStore {
                &self.world
            }
            fn deliver(&self, batch: Vec<Output>) {
                let records = batch;
                let [Output::Audio(Audio::Play { voice: Some(id), .. })] = records.as_slice() else { panic!() };
                assert!(self.world.inspect(|w| w.voices.active.contains_key(id)));
                self.world.shared().sounds.replace(std::iter::empty());
            }
        }
        let host = Host::default();
        let sounds = host.world.shared().sounds.clone();
        let _row = install(&sounds);
        let id = (&host as &dyn GameWorld).update(|world| sounds.start_in(world, sound(7), [1., 0., 1.])).unwrap();
        assert_eq!(sounds.handle(0), None);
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
                .map(|(id, name)| (sound(id), Arc::downgrade(&row), name)),
        );
        assert_eq!(sounds.sample_id(sound(7)), sounds.sample_id(sound(9)));
        assert_ne!(sounds.sample_id(sound(7)), sounds.sample_id(sound(8)));
        let play = || owner.update(|world| sounds.start_in(world, sound(7), [1., 0., 1.])).unwrap();
        let old = play();
        owner.update(World::take_outputs);
        owner.update(World::clear);
        assert_eq!(
            owner.update(World::take_outputs).unwrap(),
            [Output::Audio(Audio::Voice { id: old, action: VoiceAction::Release }),]
        );
        let new = play();
        assert_ne!(new, old);
        owner.update(|world| release_in(world, old));
        assert!(owner.inspect(|world| world.voices.active.contains_key(&new)));
    }
}
