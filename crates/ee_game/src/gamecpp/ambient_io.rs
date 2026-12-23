//! The ambient sounds: what the frames' render lists count, and the sounds that follow from it. The graphics worker owns
//! them ([`AmbientSounds`]) and plays them after filling its lists. The other threads ask for a change by a message
//! ([`Switch`]); the sounds' records are published with the database.
//!
//! The tour exercises them, no EE-SIM gate does.
#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use ee_sim::world::unit_class_fields::EeUnitsUnitClassFields;

use crate::app::ambient::{
    self, AmbientHost, EeAppAmbientCounts, EeAppAmbientFields, EeAppAmbientRecord, EeAppAmbientSoundFields,
};

use ee_audio::sound::managerobj::{Node, SampleId, SoundManagerId};
use ee_audio::sound::objects::node_dereference;
use ee_base::fs::{FileHandle, FsFile};
use ee_base::random::LcgRandom;
use ee_data::era::Era;

use super::P;
use ee_base::fs::ResultCode as _;
use ee_sim::world::unit_class_fields::SoundObjectHandle;

/// An ambient sound (was the C++ class `EEAmbientSound`, ee/EEAmbientSound.h; game core round 25): its record, the
/// sound object and its playing instance. A dropped sound unloads its sound object's media (the C++ destructor).
#[allow(non_snake_case)]
struct SoundM {
    fields: EeAppAmbientSoundFields,
    mSound: SoundObjectHandle,
    mInstance: usize,
}

impl SoundM {
    /// `EEAmbientSound()`: silent, no sound object, full probability, normal pitch.
    fn new() -> SoundM {
        SoundM { fields: EeAppAmbientSoundFields::default(), mSound: SoundObjectHandle::NONE, mInstance: 0 }
    }
}

impl Drop for SoundM {
    fn drop(&mut self) {
        if !self.mSound.is_null() {
            crate::preload_media::sound_unload_media(self.mSound);
        }
    }
}

fn sound_manager() -> Option<SoundManagerId> {
    ee_audio::sound::managerobj::current()
}

/// The manager and a playing instance's node (`None` without either).
fn instance(node: usize) -> Option<(SoundManagerId, Node)> {
    sound_manager().zip(Node::from_raw(node))
}

/// A sound object's `GetSampleID()`.
fn sample_id(object: SoundObjectHandle) -> Option<SampleId> {
    crate::preload_media::sound_sample_id(object)
}

// ee/EEUnitClassIDs.h, ee/EEUnitGoal.h, ee/EETechTreeTechID.h, ee/EEResourceType.h
const CATEGORY_LAND_CITIZEN: u32 = 6;
const TYPE_FARM: u32 = ee_data::known::unit::B_FARM as u32;
const TYPE_RES_GOAT: u32 = ee_data::known::unit::RES_GOAT as u32;
const TYPE_RES_EAGLE: u32 = ee_data::known::unit::RES_EAGLE as u32;
const FAMILY_BOMBER: u32 = 0x14;
const GOAL_ATTACK_UNIT: i64 = 2;
const RESOURCE_WOOD: i32 = 3;

/// `EEAmbientSoundRecord`'s size and its fields' offsets (ee/EEAmbientSound.h: 152 bytes on every target).
const RECORD_SIZE: usize = 152;
const RECORD_INDEX: usize = 0x68;

fn i32_at(r: &[u8; RECORD_SIZE], at: usize) -> i32 {
    i32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]])
}

fn f32_at(r: &[u8; RECORD_SIZE], at: usize) -> f32 {
    f32::from_bits(i32_at(r, at) as u32)
}

/// The fields `Init` copies from a database record: the sound, the volumes, the fades, the probability, the
/// interval.
pub fn record_of(r: &[u8; RECORD_SIZE]) -> EeAppAmbientRecord {
    EeAppAmbientRecord {
        sound_id: i32_at(r, 0x6c),
        maximum_volume: f32_at(r, 0x70),
        start_volume: f32_at(r, 0x74),
        fade_up: f32_at(r, 0x78),
        fade_down: f32_at(r, 0x7c),
        probability: f32_at(r, 0x80),
        interval_seconds: i32_at(r, 0x90),
    }
}

/// The sounds, with the terrain and the time of day an update reads.
struct AmbientIoHost<'a>(&'a mut Sounds, Option<&'a ee_sim::terrain::TerrainField>, f32);

impl AmbientHost for AmbientIoHost<'_> {
    fn sounds(&mut self) -> usize {
        self.0.sounds.len()
    }
    fn sound(&mut self, slot: usize) -> &mut EeAppAmbientSoundFields {
        &mut self.0.sounds[slot].fields
    }
    fn random(&mut self) -> f32 {
        super::urandom_generate(&mut self.0.random)
    }
    fn play(&mut self, slot: usize, volume: f32, pan: f32, pitch: f32) {
        let s = &mut self.0.sounds[slot];
        if let (Some(m), Some(id)) = (sound_manager(), sample_id(s.mSound)) {
            m.play(id, volume, pan, pitch, false);
        }
    }
    fn has_instance(&mut self, slot: usize) -> bool {
        self.0.sounds[slot].mInstance != 0
    }
    fn start(&mut self, slot: usize, volume: f32, pan: f32, pitch: f32, looping: bool) {
        let s = &mut self.0.sounds[slot];
        let node =
            sound_manager().zip(sample_id(s.mSound)).and_then(|(m, id)| m.play_node(id, volume, pan, pitch, looping));
        s.mInstance = node.map_or(0, |n| n.0);
    }
    fn set_parameters(&mut self, slot: usize, volume: f32, pan: f32, pitch: f32) {
        let s = &mut self.0.sounds[slot];
        if let Some((m, n)) = instance(s.mInstance) {
            let _ = m.node_set_parameters(n, volume, pan, pitch);
        }
    }
    fn stop_instance(&mut self, slot: usize) {
        let s = &mut self.0.sounds[slot];
        if let Some((m, n)) = instance(s.mInstance) {
            m.stop_node(n, true);
        }
        if s.mInstance != 0 {
            node_dereference(s.mInstance);
        }
        s.mInstance = 0;
    }
    fn load_sound(&mut self, slot: usize) -> (bool, Option<bool>) {
        let s = &mut self.0.sounds[slot];
        let mut loaded = !s.mSound.is_null();
        let mut looping = None;
        if !loaded {
            let index = s.fields.mSoundIndex as u32;
            s.mSound = crate::preload_media::sound_get(index);
            if !s.mSound.is_null() {
                loaded = true;
                let _ = crate::preload_media::sound_load_media(s.mSound);
                looping = Some(crate::preload_media::sound_fields(s.mSound).mLooping);
            }
        }
        (loaded, looping)
    }
    fn unload_sound(&mut self, slot: usize) {
        let s = &mut self.0.sounds[slot];
        if !s.mSound.is_null() {
            crate::preload_media::sound_unload_media(s.mSound);
        }
        s.mSound = SoundObjectHandle::NONE;
    }
    fn time_of_day(&mut self) -> f32 {
        self.2
    }
    fn time(&mut self) -> u32 {
        ee_base::time::current_time()
    }
    fn visible_tiles(&mut self) -> u32 {
        self.1.expect("terrain during ambient update").num_visible_tiles()
    }
    fn visible_water(&mut self) -> f32 {
        self.1.expect("terrain during ambient update").visible_water_percentage()
    }
    fn visible_space(&mut self) -> f32 {
        self.1.expect("terrain during ambient update").visible_space_percentage()
    }
}

/// The sound records of `file`, each in its slot (a slot can be unused; a negative one is left out) -> the last read's
/// status.
fn read_records(file: FileHandle) -> (i32, Vec<Option<EeAppAmbientRecord>>) {
    let mut count: u32 = 0;
    let mut record = [0u8; RECORD_SIZE];
    let mut records = Vec::new();
    let mut cf = file;
    let _ = cf.open(1);
    let mut result = cf.read_u32().store_in(&mut count) as i64;
    if result == 0 {
        records.resize(count as usize, None);
        for _ in 0..count {
            result = cf.read_bytes(&mut record).code() as i64;
            let slot = i32_at(&record, RECORD_INDEX);
            if let Some(slot) = usize::try_from(slot).ok().and_then(|slot| records.get_mut(slot)) {
                *slot = Some(record_of(&record));
            }
        }
    }
    let _ = cf.close();
    (result as i32, records)
}

/// Reads the sounds' records and publishes them for the next graphics worker -> the last read's status.
pub(crate) fn load_records(file: FileHandle) -> i32 {
    let (status, records) = read_records(file);
    super::database::set_ambient(records);
    status
}

/// What the analyzer counts of a visible unit's class: citizens, farms, goats, eagles.
pub fn count_class(c: &mut EeAppAmbientCounts, k: &EeUnitsUnitClassFields) {
    if k.mCategory == CATEGORY_LAND_CITIZEN {
        c.mNumCitizens += 1;
    }
    match k.mUnitType {
        TYPE_FARM => c.mNumFarms += 1,
        TYPE_RES_GOAT => c.mNumGoats += 1,
        TYPE_RES_EAGLE => c.mNumEagles += 1,
        _ => {}
    }
}

/// An attacker the ambient sounds hear: a man or horse of the stone to the industrial epoch attacking a unit.
pub fn is_attacker(goal_kind: Option<i64>, k: &EeUnitsUnitClassFields, era: Option<Era>) -> bool {
    goal_kind == Some(GOAL_ATTACK_UNIT)
        && (k.mIsHuman || k.mIsHorse)
        && era.is_some_and(|era| (Era::Stone..=Era::Industrial).contains(&era))
}

/// `EEAmbientWorldAnalyzer::CountUnit`: a visible unit counted (citizens, farms, goats, eagles, attackers), and an
/// enemy bomber over one of the local player's towns (from the atomic epochs on) as an air raider.
pub(super) fn count_unit(c: &mut EeAppAmbientCounts, u: P, sim_world: &ee_sim::World) {
    let k =
        crate::gamecpp::records::with_class(crate::gamecpp::records::unit_class(u, sim_world), |c| c.fields, sim_world);
    count_class(c, &k);
    let goal = crate::gamecpp::records::with_unit(u, |rec| rec.complex.mGoalState, sim_world);
    let goal_kind = goal.map(|goal| crate::gamecpp::goal_kind(goal, sim_world) as i64);
    if is_attacker(goal_kind, &k, sim_world.tech().era(k.mEpoch)) {
        c.mNumAttackers += 1;
    }
    if k.mFamily != FAMILY_BOMBER || k.mIsParatrooperBomber {
        return;
    }
    let local = crate::gamecpp::map::local_player(sim_world);
    let owner = crate::gamecpp::records::unit_player(u, sim_world);
    let id = super::records::player_id(owner, sim_world) as usize;
    let enemies = super::records::player_saved(local, sim_world).mEnemies;
    if owner == local || enemies[id] == 0 {
        return;
    }
    let epoch =
        crate::tech_tree::objects::current_epoch(crate::tech_tree::objects::player_tree(local, sim_world), sim_world);
    if sim_world.tech().era(epoch as i32) < Some(Era::AtomicWw1) {
        return;
    }
    if super::records::read_unit_in(
        super::records::UnitKey::Handle(u),
        |world, unit| {
            let point = ee_sim::astar::hull::EeHullPoint::new(unit.rts.mTileX, unit.rts.mTileY);
            Some(ee_sim::units::player_lists::town_contains_in(
                world,
                ee_sim::ids::PlayerHandle::from_raw(local)?,
                point,
            ))
        },
        sim_world,
    )
    .unwrap_or(false)
    {
        c.mNumAirRaiders += 1;
    }
}

/// `CountTree`: a visible wood resource counted as a tree.
pub(super) fn count_tree(c: &mut EeAppAmbientCounts, u: P, sim_world: &ee_sim::World) {
    super::records::read_unit_in(
        super::records::UnitKey::Handle(u),
        |world, unit| {
            let class = world.class(unit.unit.mUnitClass?)?;
            if class.fields.mResourceType == RESOURCE_WOOD {
                c.mNumTrees += 1;
                if c.mForestType == 0 {
                    let point = ee_sim::astar::continent_grid::TilePoint { x: unit.rts.mTileX, y: unit.rts.mTileY };
                    if let Some(forest) = ee_sim::astar::cm_queries::forest_at_in(world, point) {
                        c.mForestType = ee_sim::astar::cm_io::forest_resource_kind_in(world, forest);
                    }
                }
            }
            Some(())
        },
        sim_world,
    )
    .expect("a visible unit and its class");
}

struct Sounds {
    random: LcgRandom,
    sounds: Vec<SoundM>,
}

/// The ambient sounds and when their next update is due. The graphics worker's, and gone with it.
pub(crate) struct AmbientSounds {
    fields: EeAppAmbientFields,
    playing: Sounds,
}

/// What another thread can ask of the ambient sounds. The graphics worker does it between two frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Switch {
    /// Silenced and unloaded.
    Off,
    On,
    /// Every sound stopped; the next update may start it again.
    Stop,
    /// Every sound stopped, with no update until the restart.
    Pause,
    Restart,
}

impl Switch {
    const ALL: [Switch; 5] = [Switch::Off, Switch::On, Switch::Stop, Switch::Pause, Switch::Restart];
}

impl AmbientSounds {
    /// The sounds of these records, silent and off. The clock seeds their random numbers.
    pub(crate) fn new(records: &[Option<EeAppAmbientRecord>]) -> Self {
        let sounds = records.iter().map(|record| {
            let mut sound = SoundM::new();
            if let Some(record) = record {
                ambient::init(&mut sound.fields, record);
            }
            sound
        });
        let seed = ee_base::time::current_time();
        let random = LcgRandom { seed, multiplier: 0x343fd, modulus: 0x8000_0000, increment: 0x269ec3 };
        Self { fields: Default::default(), playing: Sounds { random, sounds: sounds.collect() } }
    }

    /// The change that a message's parameter names.
    pub(crate) fn change(&mut self, switch: usize) {
        let Some(switch) = Switch::ALL.get(switch) else { return };
        let (fields, host) = (&mut self.fields, &mut AmbientIoHost(&mut self.playing, None, 0.0));
        match switch {
            Switch::Off => ambient::set_enabled(fields, host, false),
            Switch::On => ambient::set_enabled(fields, host, true),
            Switch::Stop => ambient::stop_sounds(host),
            Switch::Pause => ambient::pause(fields, host),
            Switch::Restart => ambient::restart(fields),
        }
    }

    /// One more frame -> whether an update is due (the frame reached, enabled, not paused).
    pub(super) fn count_frame(&mut self) -> bool {
        let f = &mut self.fields;
        f.mFrameCount = f.mFrameCount.wrapping_add(1);
        f.mFrameCount >= f.mNextUpdateFrame && f.mIsEnabled && !f.mIsPaused
    }

    /// One update from what the frame counted.
    pub(super) fn update(&mut self, counts: &EeAppAmbientCounts, sim_world: &ee_sim::World) {
        let terrain = super::map::terrain_in(sim_world);
        let time_of_day = sim_world.world_record.mTimeOfDay;
        ambient::update(&mut self.fields, counts, &mut AmbientIoHost(&mut self.playing, Some(terrain), time_of_day));
    }
}

// ---- the other threads' side

/// The change asked of the graphics worker. It handles it before its next frame; nothing waits for that.
fn ask(switch: Switch) {
    crate::rts::render_objects::post(super::graphics::AMBIENT_SOUNDS, switch as usize);
}

pub(crate) fn set_enabled(enabled: bool) {
    ask(if enabled { Switch::On } else { Switch::Off });
}

/// On or off as the settings say.
pub(crate) fn set_enabled_by_preference() {
    set_enabled(super::global_objects::with_settings(|p| p.mAmbientSounds));
}

pub(crate) fn stop_sounds() {
    ask(Switch::Stop);
}

pub(crate) fn pause() {
    ask(Switch::Pause);
}

/// Unpaused, the next update straight away.
pub(crate) fn restart() {
    ask(Switch::Restart);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_s_fields_at_their_offsets() {
        let mut r = [0u8; RECORD_SIZE];
        r[RECORD_INDEX..RECORD_INDEX + 4].copy_from_slice(&7i32.to_le_bytes());
        r[0x6c..0x70].copy_from_slice(&42i32.to_le_bytes());
        r[0x70..0x74].copy_from_slice(&0.5f32.to_le_bytes());
        r[0x80..0x84].copy_from_slice(&0.25f32.to_le_bytes());
        r[0x90..0x94].copy_from_slice(&30i32.to_le_bytes());
        assert_eq!(i32_at(&r, RECORD_INDEX), 7);
        let a = record_of(&r);
        assert_eq!((a.sound_id, a.maximum_volume, a.probability, a.interval_seconds), (42, 0.5, 0.25, 30));
        assert_eq!((a.start_volume, a.fade_up, a.fade_down), (0.0, 0.0, 0.0));
    }

    fn sounds(count: usize) -> AmbientSounds {
        let record = EeAppAmbientRecord { sound_id: 3, maximum_volume: 1.0, start_volume: 0.5, ..Default::default() };
        AmbientSounds::new(&vec![Some(record); count])
    }

    #[test]
    fn a_record_starts_silent_in_its_own_slot() {
        let record = EeAppAmbientRecord { sound_id: 42, interval_seconds: 30, ..Default::default() };
        let s = AmbientSounds::new(&[None, Some(record)]);
        let fields: Vec<_> = s.playing.sounds.iter().map(|s| s.fields).collect();
        assert_eq!(fields[0], EeAppAmbientSoundFields::default());
        assert_eq!((fields[1].mSoundID, fields[1].mInterval, fields[1].mVolume), (42, 30_000, 0.0));
    }

    /// The sounds are updated only while they are on and not paused, and a restart does not wait for the next turn.
    #[test]
    fn the_messages_turn_the_updates_on_and_off() {
        let mut s = sounds(2);
        s.fields.mNextUpdateFrame = 10;
        assert!(!s.count_frame(), "off at the start");
        s.change(Switch::On as usize);
        assert!(!s.count_frame(), "on, and not due");
        s.change(Switch::Restart as usize);
        assert!(s.count_frame());
        s.playing.sounds[1].fields.mVolume = 0.5;
        s.change(Switch::Pause as usize);
        assert_eq!(s.playing.sounds[1].fields.mVolume, 0.0);
        assert!(!s.count_frame());
        s.change(Switch::Restart as usize);
        assert!(s.count_frame());
        s.playing.sounds[1].fields.mVolume = 0.5;
        s.change(Switch::Stop as usize);
        assert_eq!(s.playing.sounds[1].fields.mVolume, 0.0);
        assert!(s.count_frame(), "a stop leaves the updates on");
        s.change(Switch::Off as usize);
        assert!(!s.count_frame());
        s.change(Switch::ALL.len());
    }

    #[test]
    fn each_switch_keeps_its_number_in_a_message() {
        for (number, switch) in Switch::ALL.into_iter().enumerate() {
            assert_eq!(switch as usize, number);
        }
    }

    #[test]
    fn the_counted_classes_and_attackers() {
        let mut c = EeAppAmbientCounts::default();
        let mut k =
            EeUnitsUnitClassFields { mCategory: CATEGORY_LAND_CITIZEN, mUnitType: TYPE_FARM, ..Default::default() };
        count_class(&mut c, &k);
        assert_eq!((c.mNumCitizens, c.mNumFarms, c.mNumGoats), (1, 1, 0));
        k.mUnitType = TYPE_RES_EAGLE;
        count_class(&mut c, &k);
        assert_eq!((c.mNumCitizens, c.mNumEagles), (2, 1));
        k.mIsHuman = true;
        assert!(is_attacker(Some(GOAL_ATTACK_UNIT), &k, Some(Era::Industrial)));
        assert!(!is_attacker(None, &k, Some(Era::Industrial)));
        assert!(!is_attacker(Some(GOAL_ATTACK_UNIT), &k, Some(Era::AtomicWw1)));
        assert!(!is_attacker(Some(GOAL_ATTACK_UNIT), &k, None));
    }
}
