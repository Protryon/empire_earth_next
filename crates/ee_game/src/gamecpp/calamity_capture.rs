//! TEST ONLY: the calamity lane's capture records (was EECalamityCapture.cpp; ee/EECalamityCapture.h;
//! tools/sim_capture.py --profile calamity): CALI, each calamity class's members; CALK, a calamity's and the
//! contagion manager's save, load and checksums. Reads the world (through EEGameOps.cpp's cases); writes nothing to
//! it but the copies it loads and deletes.

// the C++'s own casts (`long` and `unsigned long` are 32-bit here, 64-bit on LP64), literals, products and
// loops, kept as written
#![allow(
    clippy::unnecessary_cast,
    clippy::excessive_precision,
    clippy::approx_constant,
    clippy::neg_multiply,
    clippy::assign_op_pattern,
    clippy::needless_range_loop,
    clippy::too_many_arguments
)]

use ee_base::fs::FileHandle;
use ee_sim::game_ids::EECalamityEnum as Calamity;

use crate::gamecpp::calamity_io::contagion;
use ee_sim::ids::{CalamityClassHandle, CastHandle, UnitHandle};
use ee_sim::tech::calamity_class::{self as cc, CalamityClassRecord};
use ee_sim::tech::contagion_functor::ContagionFunctor;
use ee_sim::tech::contagion_store::{ContagionSnapshot, EeContagionHelper, EeContagionManager};
use ee_sim::world::graphic_effects::{GraphicEffectId, GraphicEffects};
use ee_sim::world::heads::CalamityHead;

/// A record (EESimCaptureRecord): the payload's bytes, committed whole.
#[derive(Default)]
pub(crate) struct Record(Vec<u8>);

impl Record {
    pub(crate) fn i32(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(crate) fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(crate) fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    /// The payload so far.
    #[cfg(test)]
    pub(crate) fn payload(&self) -> &[u8] {
        &self.0
    }
    pub(crate) fn bytes(&mut self, b: &[u8]) {
        self.0.extend_from_slice(b);
    }
    pub(crate) fn commit_to(self, recording: &ee_sim::app::capture::Recording, tag: u32) {
        recording.commit(tag, &self.0);
    }
}

fn effect(table: &GraphicEffects, r: &mut Record, e: Option<GraphicEffectId>) {
    r.i32(effect_index(table, e));
    if e.is_none() {
        return;
    }
    let fields = table.read(e, |r| r.fields).unwrap_or_default();
    r.u32(fields.mDuration as u32);
    r.f32(fields.mSize);
    r.u32(fields.mTime1 as u32);
}

fn sound(r: &mut Record, s: Option<ee_sim::ids::SoundObjectHandle>) {
    r.i32(s.map_or(-1, |s| crate::preload_media::sound_object_index(s) as i32));
}

fn effect_index(table: &GraphicEffects, e: Option<GraphicEffectId>) -> i32 {
    e.map_or(-1, |e| table.index_of(e) as i32)
}

/// The record each of the six functor classes wrote (its tag: the kind).
fn functor(table: &GraphicEffects, r: &mut Record, functor: Option<&ContagionFunctor>) {
    let Some(&ContagionFunctor { fields: f, effects }) = functor else {
        r.u32(0);
        return;
    };
    r.u32(f.mKind as u32);
    match f.mKind {
        // the extra damage's and the mind control's own field, then the area effects' base (the C++ switch's break)
        cc::FunctorKind::ExtraDamage => r.u32(f.mFlag as u32),
        cc::FunctorKind::MindControl => r.i32(effect_index(table, effects[0])),
        _ => {}
    }
    match f.mKind {
        cc::FunctorKind::Fire => {
            r.i32(effect_index(table, effects[0]));
            r.f32(f.mRadius);
            r.f32(f.mChance);
            r.i32(f.mBurn as i32);
            r.i32(f.mDamage as i32);
            r.u32(f.mSpreadTime as u32);
            r.u32(f.mUnitSet as u32);
            r.i32(f.mMode as i32);
        }
        cc::FunctorKind::Leprosy => {
            r.i32(f.mDamage as i32);
            r.u32(f.mSpreadTime as u32);
            r.u32(f.mUnitSet as u32);
            r.i32(f.mMode as i32);
        }
        cc::FunctorKind::Plague => {
            r.f32(f.mRadius);
            r.f32(f.mChance);
            r.i32(f.mDamage as i32);
            r.u32(f.mSpreadTime as u32);
            r.u32(f.mUnitSet as u32);
            r.i32(f.mMode as i32);
        }
        _ => {
            // the area effects' base
            r.i32(effect_index(table, effects[1]));
            r.i32(effect_index(table, effects[2]));
            r.i32(f.mDamage as i32);
            r.i32(f.mSpreadTime as i32 as i32);
            r.u32(f.mUnitSet as u32);
            r.i32(f.mMode as i32);
        }
    }
}

/// The media slots in one order for every class: effects 1-4, the sound and the secondary sound (a class without
/// a slot: -1), then the functor. `slots`: which of effects 1-4, sound, secondary sound, functor the class has.
fn media(table: &GraphicEffects, r: &mut Record, class: &CalamityClassRecord, slots: [bool; 7]) {
    let k = &class.fields;
    let effects = [k.mGraphicEffect1, k.mGraphicEffect2, k.mGraphicEffect3, k.mGraphicEffect4];
    for (e, has) in effects.into_iter().zip(slots) {
        effect(table, r, e.filter(|_| has));
    }
    sound(r, k.mSound.filter(|_| slots[4]));
    sound(r, k.mSecondarySound.filter(|_| slots[5]));
    functor(table, r, class.functor.as_ref().filter(|_| slots[6]));
}

const T: bool = true;
const F: bool = false;

/// Each class's own members (the base's, by the class's enum).
fn class_record(table: &GraphicEffects, r: &mut Record, class: &CalamityClassRecord) {
    let p = &class.fields;
    match p.mClassEnum {
        Some(Calamity::kCalamityEarthquake) => {
            // the earthquake
            media(table, r, class, [T, T, F, F, T, F, F]);
            r.i32(p.mDamage as i32);
            r.i32(p.mTickTime as i32);
            r.i32(p.mShake as i32);
            r.i32(p.mCrackCount as i32);
            for v in [p.mDuration, p.mRadius, p.mShakeInterval, p.mVolume, p.mQuakeVolume] {
                r.f32(v);
            }
            for v in [p.mMinimumFactor, p.mQuakeMinimumFactor, p.mSpeed, p.mSourceSpeed, p.mFalloff] {
                r.f32(v);
            }
        }
        Some(Calamity::kCalamityHurricane) => {
            // the hurricane
            media(table, r, class, [T, T, T, F, T, F, F]);
            r.i32(p.mDamage as i32);
            r.u32(p.mTickTime as u32);
            r.i32(p.mArea as i32);
            r.i32(p.mUnitClassIndex as i32);
            r.f32(p.mRadius);
            r.u32(p.mOverWater as u32);
        }
        Some(Calamity::kCalamityPlague) => {
            // the plague
            media(table, r, class, [T, F, F, F, T, T, T]);
            r.i32(p.mDamage as i32);
        }
        Some(Calamity::kCalamityLeprosy) => {
            // the leprosy
            media(table, r, class, [T, F, F, F, T, F, T]);
            r.i32(p.mDamage as i32);
            r.u32(p.mEffect1Duration as u32);
            r.u32(p.mRadiusTiles as u32);
        }
        Some(Calamity::kCalamityVolcano) => {
            // the volcano
            media(table, r, class, [T, T, T, T, T, F, F]);
            r.i32(p.mL3C as i32);
            r.i32(p.mL40 as i32);
            r.i32(p.mUnitClassIndex as i32);
            r.i32(p.mL48 as i32);
            r.f32(p.mMaximumRadius);
            r.f32(p.mMinimumRadius);
        }
        Some(Calamity::kCalamityFire) => {
            // the fire
            media(table, r, class, [T, T, F, F, T, F, T]);
            r.i32(p.mBurn as i32);
            r.i32(p.mDamage as i32);
            r.f32(p.mRadius);
            r.f32(p.mChance);
        }
        Some(Calamity::kCalamityMorale) => {
            // the morale
            media(table, r, class, [T, F, F, F, T, T, F]);
            r.i32(p.mEffectDuration as i32);
            r.u32(p.mPositive as u32);
        }
        Some(Calamity::kCalamityTimeWarp) => {
            // the time warp
            media(table, r, class, [T, T, T, T, T, T, F]);
            r.i32(p.mPlacementRange as i32);
            r.i32(if p.mGraphicEffect1.is_some() { p.mDepartTime as i32 } else { 0 }); // (not set without the first effect)
            r.i32(p.mAwayTime as i32);
        }
        Some(Calamity::kCalamityTeleport) => {
            // the teleport
            media(table, r, class, [T, T, F, F, T, T, F]);
            r.f32(p.mDamageShare);
            r.i32(p.mPlacementRange as i32);
            r.i32(p.mHoldTime as i32);
        }
        Some(Calamity::kCalamityAreaEffect | Calamity::kCalamityAEExtraDamage | Calamity::kCalamityAEMindControl) => {
            // the area effects (the extra damage's and the mind control's second effect time)
            media(table, r, class, [T, T, T, F, T, F, T]);
            r.i32(p.mDamageFactor as i32);
            r.u32(p.mEffect1Duration as u32);
            r.u32(p.mRadiusTiles as u32);
            r.i32(if p.mClassEnum == Some(Calamity::kCalamityAreaEffect) { 0 } else { p.mEffect2Time as i32 });
        }
        Some(Calamity::kCalamityLogicBomb) => {
            // the logic bomb
            media(table, r, class, [T, T, T, F, T, F, F]);
            r.u32(p.mEffectTime2 as u32);
            r.u32(p.mEffectTime3 as u32);
        }
        Some(Calamity::kCalamityDropObject) => {
            // the drop object
            media(table, r, class, [T, T, T, F, T, F, F]);
            r.i32(p.mUnitClassIndex as i32);
        }
        Some(Calamity::kCalamityCloaking) => media(table, r, class, [T, F, F, F, T, F, F]), // the cloaking
        Some(Calamity::kCalamityMeteorStorm) => {
            // the meteor storm
            media(table, r, class, [F, F, F, F, T, F, F]);
            r.f32(p.mMinimumInterval);
            r.f32(p.mMaximumInterval);
            r.f32(p.mRadius);
            r.i32(p.mUnitClassIndex as i32);
        }
        Some(Calamity::kCalamityLineOfSight) => {
            // the line of sight
            media(table, r, class, [F; 7]);
            r.f32(p.mSightBonus);
        }
        _ => media(table, r, class, [F; 7]), // special attack, conscription, location
    }
}

/// CALI: every calamity class's members (EECalamityCaptureClasses).
pub fn ee_gamecpp_capture_calamity_classes(env: &ee_sim::world::environment::Environment, sim_world: &ee_sim::World) {
    if !env.calamities.recording.active() {
        return;
    }
    let db = &sim_world.calamity_classes;
    if !db.loaded() {
        return;
    }
    let n = db.class_count();
    for i in 0..n {
        let kl = super::calamity_objects::ee_gamecpp_calamity_class_of(db, i);
        let mut r = Record::default();
        r.u32(i as u32);
        r.u32(kl.is_some() as u32);
        if let Some(class) = kl.and_then(|kl| sim_world.calamity_class_records.get(kl)) {
            let c = &class.fields;
            r.f32(c.mLifeTime);
            r.i32(cc::kind_number(c.mClassEnum));
            r.u32(c.mClassFlags as u32);
            r.u32(c.mUnitSet as u32);
            r.i32(c.mNameID as i32);
            r.i32(c.mID as i32);
            r.i32(c.mRange as i32);
            r.i32(c.mCost as i32);
            r.u32(c.mB24 as u32 | (c.mIsBlockedByImmunity as u32) << 1 | (c.mIsCastByAllSelected as u32) << 2);
            r.i32(c.mClassEnum.map_or(0, |kind| cc::target_kind(kind) as i32));
            r.i32(c.mCost);
            r.u32(c.mUnitSet);
            r.u32(u32::from(class.functor.is_some()));
            class_record(env.graphic_effects(), &mut r, class);
        }
        r.commit_to(&env.calamities.recording, u32::from_le_bytes(*b"CALI"));
    }
}

/// The file's bytes so far: their length and the bytes.
fn file_bytes(r: &mut Record, file: FileHandle) {
    let length = file.position().unwrap_or(0);
    super::with_mem_bytes(file, |bytes| {
        let end = (length.max(0) as usize).min(bytes.len());
        r.u32(end as u32);
        r.0.extend_from_slice(&bytes[..end]);
    });
}

/// A class's enum.
fn class_enum(class: Option<CalamityClassHandle>, sim_world: &ee_sim::World) -> i32 {
    cc::kind_number(super::records::calamity_class(class, sim_world).mClassEnum)
}

/// The class enum of a live calamity.
fn class_kind(k: CastHandle, sim_world: &ee_sim::World) -> i32 {
    class_enum(super::records::calamity(k, sim_world).links.mClass, sim_world)
}

/// A calamity's numeric state as its Load leaves it (no pointers).
fn loaded_state(r: &mut Record, head: &CalamityHead, sim_world: &ee_sim::World) {
    let (links, f) = (&head.links, &head.fields);
    let (rect, at, shake) = (links.mRectangle, links.mTargetLocation, links.mShakeLocation);
    for v in [rect.left, rect.top, rect.right, rect.bottom, at.x, at.y, at.z, shake.x, shake.y, shake.z] {
        r.f32(v);
    }
    let generations = &head.tail.mEffectGeneration;
    r.u32(generations.len() as u32);
    for &g in generations {
        r.i32(g as i32);
    }
    r.u32(f.mTargetUnitID as u32);
    r.i32(links.mClass.map_or(-1, |class| class_enum(Some(class), sim_world)));
    for v in [f.mEpicenterFactor, f.mFloatPlaceHolder1, f.mFloatPlaceHolder2, f.mHeight] {
        r.f32(v);
    }
    r.i32(f.mIntPlaceHolder1 as i32);
    r.i32(f.mIntPlaceHolder2 as i32);
    r.f32(f.mTimeAlive);
    r.u32(f.mOriginatingUnitID as u32);
    r.u32(f.mPlayerNumber as u32);
    r.f32(f.mDiscreteUpdateTime);
    r.f32(f.mTimeElapsedSinceLastUpdate);
    let (tile, handle) = (head.tail.mTilePlaceHolder1, links.mEffectHandle.mValue);
    r.u32(tile.mX);
    r.u32(tile.mY);
    r.u32(handle);
    r.u32(
        f.mBoolPlaceHolder1 as u32
            | (f.mBoolPlaceHolder2 as u32) << 1
            | (f.mInitialized as u32) << 2
            | (f.mHasTargetLocation as u32) << 3
            | (f.mHasTargetUnit as u32) << 4,
    );
    let held = links.mTargetUnit.is_some()
        || links.mCasterUnit.is_some()
        || links.mSound.is_some()
        || links.mSecondarySound.is_some();
    r.u32(held as u32);
}

/// CALK kind 0: a calamity's checksum, its save, a copy loaded from it and the copy's checksum
/// (EECalamityCaptureSave).
pub fn ee_gamecpp_capture_calamity_save(
    db: &ee_sim::tech::calamity_record::Calamities,
    k: CastHandle,
    index: u32,
    sim_world: &mut ee_sim::World,
) {
    if !db.recording.active() {
        return;
    }
    let mut r = Record::default();
    r.u32(0);
    r.u32(index as u32);
    r.i32(class_kind(k, sim_world));
    r.u32(super::calamity_objects::ee_gamecpp_calamity_checksum(super::records::calamity(k, sim_world)) as u32);
    let memory = super::persistent::MemFile::new_with(1000, true, 1);
    let file = memory.handle();
    r.i32(super::calamity_save(k, file, sim_world));
    file_bytes(&mut r, file);
    super::mem_file_rewind(file);
    // The copy never joins the world: its load takes neither units nor media, so there is nothing to release.
    let mut copy = CalamityHead::empty();
    r.i32(super::calamity_io::ee_gamecpp_calamity_io(&mut copy, file, true, sim_world));
    loaded_state(&mut r, &copy, sim_world);
    r.u32(super::calamity_objects::ee_gamecpp_calamity_checksum(&copy) as u32);
    r.commit_to(&db.recording, u32::from_le_bytes(*b"CALK"));
}

/// CALK kind 1: the contagion manager's checksums, its save and a copy loaded from it (EECalamityCaptureContagionSave).
pub fn ee_gamecpp_capture_contagion_save(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    db: &ee_sim::tech::calamity_record::Calamities,
    sim_world: &mut ee_sim::World,
) {
    if !db.recording.active() {
        return;
    }
    let minor = super::global_objects::kSaveGameMinorVersion;
    let (m, casts) = (sim_world.contagions.archive(sim_world.units()), sim_world.active_casts.active_handles());
    let mut io = super::calamity_io::GameContagion;
    let mut r = Record::default();
    r.u32(1);
    r.u32(m.checksum(&mut io, sim_world) as u32);
    r.u32(m.helpers().len() as u32);
    for helper in m.helpers() {
        r.u32(helper.checksum(&mut io, sim_world) as u32);
    }
    let memory = super::persistent::MemFile::new_with(1000, true, 1);
    let file = memory.handle();
    r.i32(m.save(&mut io, file, true, &casts) as i32);
    file_bytes(&mut r, file);
    super::mem_file_rewind(file);
    let mut copy = EeContagionManager::default();
    r.i32(copy.load(&mut contagion(owner), file, 0, minor, true, sim_world) as i32);
    r.i32(copy.next_id as i32);
    r.u32(copy.helpers().len() as u32);
    for (helper, &index) in copy.helpers().zip(&copy.calamity_indexes) {
        let f = helper.fields;
        r.u32(index as u32);
        r.i32(f.mHelperID as i32);
        r.f32(f.mTimeSinceLastSpread);
        r.f32(f.mTimeSinceLastUpdate);
        r.u32(helper.unit_ids.len() as u32);
        for &id in &helper.unit_ids {
            r.u32(id as u32);
        }
        r.u32(helper.units.len() as u32);
    }
    // a helper loaded at the oldest version's layout (no update timer) from the first helper's bytes
    if let Some(first) = m.helpers().next() {
        let helper_memory = super::persistent::MemFile::new_with(1000, true, 1);
        let helper_file = helper_memory.handle();
        r.i32(first.save(&mut io, helper_file) as i32);
        super::mem_file_rewind(helper_file);
        let mut old = EeContagionHelper::default();
        r.i32(old.load(&mut contagion(owner), helper_file, 0, 0xe6) as i32);
        r.i32(old.fields.mHelperID as i32);
        r.f32(old.fields.mTimeSinceLastSpread);
        r.f32(old.fields.mTimeSinceLastUpdate);
        r.u32(old.unit_ids.len() as u32);
    }
    copy.delete_helpers(&mut contagion(owner), sim_world);
    r.commit_to(&db.recording, u32::from_le_bytes(*b"CALK"));
}

/// CALK of every active calamity, then the contagion manager's (EECalamityCaptureSaves).
pub fn ee_gamecpp_capture_calamity_saves(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    db: &ee_sim::tech::calamity_record::Calamities,
    sim_world: &mut ee_sim::World,
) {
    if !db.recording.active() {
        return;
    }
    if !sim_world.calamity_classes.loaded() {
        return;
    }
    let list = sim_world.active_casts.active_handles();
    for (i, c) in list.into_iter().enumerate() {
        ee_gamecpp_capture_calamity_save(db, c, i as u32, sim_world);
    }
    ee_gamecpp_capture_contagion_save(owner, db, sim_world);
}

/// CALK every five seconds of a calamity's life (its time alive crossing a multiple of 5000).
pub fn ee_gamecpp_capture_calamity_aged(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    db: &ee_sim::tech::calamity_record::Calamities,
    k: CastHandle,
    index: u32,
    before: f32,
    sim_world: &mut ee_sim::World,
) {
    let alive = super::records::calamity(k, sim_world).fields.mTimeAlive;
    if !db.recording.active() || (before / 5000.0) as i32 == (alive / 5000.0) as i32 {
        return;
    }
    ee_gamecpp_capture_calamity_save(db, k, index, sim_world);
    ee_gamecpp_capture_contagion_save(owner, db, sim_world);
}

// ---- the calamity records of the runs (was EETechCapture.cpp's calamity part): CALW, CCAS, CALT, CONT

/// The event lists the hooks collect while a run's record is open (a run inside a run's collects into
/// the outer one).
#[derive(Default)]
struct Events {
    bytes: Vec<u8>,
    count: u32,
    collecting: i64,
}

impl Events {
    fn clear(&mut self) {
        self.bytes.clear();
        self.count = 0;
    }
    fn begin(&mut self) {
        self.clear();
        self.collecting += 1;
    }
    /// An event, kept while a record is open.
    fn push(&mut self, op: i32, a: i32, b: i32, c: f32, d: f32) {
        if self.collecting == 0 {
            return;
        }
        for v in [op, a, b] {
            self.bytes.extend_from_slice(&v.to_le_bytes());
        }
        self.bytes.extend_from_slice(&c.to_le_bytes());
        self.bytes.extend_from_slice(&d.to_le_bytes());
        self.count += 1;
    }
    /// The record's tail: the event count and the events; the list cleared.
    fn drain_into(&mut self, r: &mut Record) {
        r.u32(self.count);
        r.0.extend_from_slice(&self.bytes);
        self.clear();
    }
}

fn unit_id(unit: Option<UnitHandle>, sim_world: &ee_sim::World) -> u32 {
    unit.map_or(u32::MAX, |unit| crate::gamecpp::records::with_unit(unit, |rec| rec.rts.mUnitID, sim_world))
}

/// The calamity's numeric state (no pointers: whether the units are set, and their ids).
fn calamity_state(r: &mut Record, k: CastHandle, sim_world: &ee_sim::World) {
    let head = super::records::calamity(k, sim_world);
    let (f, links, tile) = (&head.fields, &head.links, head.tail.mTilePlaceHolder1);
    let (at, shake, handle) = (links.mTargetLocation, links.mShakeLocation, links.mEffectHandle.mValue);
    let (target, caster) = (links.mTargetUnit, links.mCasterUnit);
    r.f32(f.mTimeAlive);
    r.f32(f.mFloatPlaceHolder1);
    r.f32(f.mFloatPlaceHolder2);
    r.i32(f.mIntPlaceHolder1 as i32);
    r.i32(f.mIntPlaceHolder2 as i32);
    r.u32(
        f.mBoolPlaceHolder1 as u32
            | (f.mBoolPlaceHolder2 as u32) << 1
            | (f.mInitialized as u32) << 2
            | (f.mHasTargetLocation as u32) << 3
            | (f.mHasTargetUnit as u32) << 4
            | (target.is_some() as u32) << 5
            | (caster.is_some() as u32) << 6,
    );
    for v in [at.x, at.y, at.z, shake.x, shake.y, shake.z] {
        r.f32(v);
    }
    r.u32(handle);
    for v in [f.mEpicenterFactor, f.mHeight, f.mDiscreteUpdateTime, f.mTimeElapsedSinceLastUpdate] {
        r.f32(v);
    }
    r.i32(tile.mX as i32);
    r.i32(tile.mY as i32);
    r.u32(unit_id(target, sim_world));
    r.u32(unit_id(caster, sim_world));
    r.u32(f.mPlayerNumber as u32);
}

fn begin_update(
    capture: &OrderCapture,
    class: Option<CalamityClassHandle>,
    k: CastHandle,
    elapsed: f32,
    sim_world: &ee_sim::World,
) -> Record {
    let mut r = Record::default();
    r.i32(class_enum(class, sim_world));
    calamity_state(&mut r, k, sim_world);
    r.f32(elapsed);
    capture.open().update.begin();
    r
}

fn finish_update(
    capture: &OrderCapture,
    env: &ee_sim::world::environment::Environment,
    k: CastHandle,
    mut r: Record,
    result: i32,
    sim_world: &ee_sim::World,
) {
    capture.open().update.collecting -= 1;
    calamity_state(&mut r, k, sim_world);
    r.i32(result);
    capture.open().update.drain_into(&mut r);
    r.commit_to(&env.calamities.recording, u32::from_le_bytes(*b"CALW"));
}

/// What a start or stop changes on a unit (none: its id 0xffffffff).
fn unit_state(r: &mut Record, unit: Option<UnitHandle>, sim_world: &ee_sim::World) {
    r.u32(unit_id(unit, sim_world));
    let Some(unit) = unit else { return };
    r.i32(crate::gamecpp::records::with_unit(unit, |rec| rec.unit.mHitPoints, sim_world) as i32);
    let cx = crate::gamecpp::records::complex_unit(unit, sim_world);
    r.u32(cx.is_some() as u32);
    let Some(cx) = cx else { return };
    let f = crate::gamecpp::records::with_unit(cx, |rec| rec.complex.clone(), sim_world);
    r.u32(f.mIsDisabled as u32 | (f.mIsTinted as u32) << 1 | (f.mIsDeletable as u32) << 2);
    r.u32(f.mDisabledReason as u32);
    r.f32(f.mSight);
    r.i32(f.mPositiveMorale as i32);
    r.i32(f.mNegativeMorale as i32);
    r.u32(f.mCloaked as u32);
    r.u32(f.mCalamityFlags as u32);
    r.u32(f.mFireEffect.mValue);
    r.u32(f.mNumAreaEffects as u32);
}

fn start_state(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    r: &mut Record,
    k: CastHandle,
    sim_world: &ee_sim::World,
) {
    calamity_state(r, k, sim_world);
    let links = super::records::calamity(k, sim_world).links;
    let rect = links.mRectangle;
    for v in [rect.left, rect.top, rect.right, rect.bottom] {
        r.f32(v);
    }
    r.u32(links.mSound.is_some() as u32 | (links.mSecondarySound.is_some() as u32) << 1);
    unit_state(r, links.mTargetUnit, sim_world);
    unit_state(r, links.mCasterUnit, sim_world);
    let (count, next_id) = (sim_world.contagions.helpers().len(), sim_world.contagions.next_id);
    r.u32(count as u32);
    r.i32(next_id);
    let effects = super::fx_world::current(sim_world);
    r.u32(effects.as_ref().map_or(0, |m| m.count(false)));
    r.u32(effects.map_or(0, |m| m.count(true)));
}

fn begin_start(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    class: Option<CalamityClassHandle>,
    k: CastHandle,
    stop: bool,
    sim_world: &ee_sim::World,
) -> Option<Record> {
    if !env.calamities.recording.active() || owner.order_capture.open().start.collecting != 0 {
        return None;
    }
    let mut r = Record::default();
    r.i32(stop as i32);
    r.i32(class_enum(class, sim_world));
    start_state(owner, &mut r, k, sim_world);
    owner.order_capture.open().start.begin();
    Some(r)
}

fn finish_start(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    k: CastHandle,
    record: Option<Record>,
    result: bool,
    sim_world: &ee_sim::World,
) {
    let Some(mut r) = record else { return };
    owner.order_capture.open().start.collecting -= 1;
    start_state(owner, &mut r, k, sim_world);
    r.i32(result as i32);
    owner.order_capture.open().start.drain_into(&mut r);
    r.commit_to(&env.calamities.recording, u32::from_le_bytes(*b"CALT"));
}

#[derive(Debug, PartialEq, Eq)]
enum OrderPhase {
    Start(CastHandle),
    Update(CastHandle),
    Stop(CastHandle),
    Contagion(i32),
}

/// A world call of an update, by its number in the CALW record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UpdateEvent {
    HelperUpdate = 1,
    UnitsNear = 2,
    TakeHit = 3,
    Immune = 4,
    Strike = 5,
    Cracks = 6,
    Random = 7,
    Shake = 8,
    CreateStorm = 9,
    LaunchMeteor = 10,
    CreateVolcano = 11,
    WarpTint = 12,
    WarpDepart = 13,
    WarpReturn = 14,
    WarpBlink = 15,
    Hold = 16,
    Teleport = 17,
    LogicBombMark = 18,
    LogicBombDisable = 19,
    CreateHelper = 20,
    ApplyEffect = 21,
    PlacedEffect = 22,
    Morale = 23,
    SpecialAttack = 24,
    SpecialLocation = 25,
    DestroyEffect = 26,
}

/// A world call of a start or stop, by its number in the CALT record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StartEvent {
    EffectLocation = 1,
    Sound = 2,
}

/// This session's open records. The lock is held for one step of one record, never across gameplay.
#[derive(Default)]
pub(crate) struct OrderCapture(std::sync::Mutex<Open>);

#[derive(Default)]
struct Open {
    /// Pending prefixes of the synchronous observations. A nested start or stop has no CALT of its own but still needs
    /// a matching stack entry.
    prefixes: Vec<(OrderPhase, Option<Record>)>,
    contagion: Events,
    update: Events,
    start: Events,
}

impl OrderCapture {
    fn open(&self) -> std::sync::MutexGuard<'_, Open> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A world call of the update being recorded.
    pub(super) fn update_event(&self, op: UpdateEvent, a: i32, b: i32, c: f32, d: f32) {
        self.open().update.push(op as i32, a, b, c, d);
    }

    /// A world call of the start or stop being recorded.
    pub(super) fn start_event(&self, op: StartEvent, a: i32, b: i32, c: f32, d: f32) {
        self.open().start.push(op as i32, a, b, c, d);
    }

    /// An effect's location in the start being recorded (z as an int's bits).
    fn start_point(&self, at: &ee_base::math::types::Ge3DPoint) {
        self.start_event(StartEvent::EffectLocation, 1, at.z.to_bits() as i32, at.x, at.y);
    }

    fn begin(&self, phase: OrderPhase, record: Option<Record>) {
        self.open().prefixes.push((phase, record));
    }

    fn finish(&self, phase: OrderPhase) -> Option<Record> {
        let (opened, record) = self.open().prefixes.pop().expect("missing order observation");
        assert_eq!(opened, phase);
        record
    }
}

/// Each handle is live for this output only. No borrow of the order, its
/// class or the capture stack crosses a simulation action.
pub(crate) fn observe_order(
    owner: &crate::sim_world::WorldCell,
    observation: ee_sim::tech::calamity_record::OrderObservation,
    sim_world: &mut ee_sim::World,
) {
    use ee_sim::tech::calamity_record::OrderObservation::*;

    let shared = owner.shared();
    let env = &shared.environment;
    let db = &env.calamities;
    if !db.recording.active() {
        return;
    }
    let capture = &owner.order_capture;
    let event = |op: UpdateEvent, a: i32, b: i32, c: f32, d: f32| capture.update_event(op, a, b, c, d);
    let mark = |op: UpdateEvent| capture.update_event(op, 0, 0, 0., 0.);
    match observation {
        Begin { handle } => {
            let class = super::records::calamity(handle, sim_world).links.mClass;
            capture.begin(OrderPhase::Start(handle), begin_start(owner, env, class, handle, false, sim_world));
        }
        Started { handle, started } => {
            finish_start(owner, env, handle, capture.finish(OrderPhase::Start(handle)), started, sim_world);
        }
        Saved { handle, slot } => ee_gamecpp_capture_calamity_save(db, handle, slot, sim_world),
        Updating { handle, elapsed } => {
            let class = super::records::calamity(handle, sim_world).links.mClass;
            capture.begin(OrderPhase::Update(handle), Some(begin_update(capture, class, handle, elapsed, sim_world)));
        }
        StartPoint(at) => capture.start_point(&at),
        TeleportHold => mark(UpdateEvent::Hold),
        TeleportJump => mark(UpdateEvent::Teleport),
        BombMark => mark(UpdateEvent::LogicBombMark),
        BombDisable => mark(UpdateEvent::LogicBombDisable),
        Morale => mark(UpdateEvent::Morale),
        DestroyEffect(effect) => event(UpdateEvent::DestroyEffect, effect as i32, 0, 0., 0.),
        CreateHelper(id) => event(UpdateEvent::CreateHelper, id, 0, 0., 0.),
        ApplyEffect => mark(UpdateEvent::ApplyEffect),
        PlacedEffect { effect, at } => {
            event(UpdateEvent::PlacedEffect, effect as i32, 0, at.x, at.z);
        }
        HelperUpdate { id, present } => {
            event(UpdateEvent::HelperUpdate, id, i32::from(present), 0., 0.);
        }
        ContagionBegin { helper, elapsed } => {
            capture.begin_contagion(helper.fields.mHelperID, || {
                let mut r = Record::default();
                r.i32(helper.calamity.map_or(-1, |k| class_kind(k, sim_world)));
                helper_state(owner, &mut r, &helper, sim_world);
                r.f32(elapsed);
                r
            });
        }
        ContagionEnd(helper) => {
            if let Some(r) =
                capture.finish_contagion(helper.fields.mHelperID, |r| helper_state(owner, r, &helper, sim_world))
            {
                r.commit_to(&db.recording, u32::from_le_bytes(*b"CONT"));
            }
        }
        CreateVolcano(result) => event(UpdateEvent::CreateVolcano, result, 0, 0., 0.),
        CreateStorm(created) => event(UpdateEvent::CreateStorm, i32::from(created), 0, 0., 0.),
        Strike(unit) => event(UpdateEvent::Strike, unit as i32, 0, 0., 0.),
        UnitsNear(count) => event(UpdateEvent::UnitsNear, count as i32, 0, 0., 0.),
        Immune(unit) => event(UpdateEvent::Immune, unit as i32, 0, 0., 0.),
        TakeHit { unit, damage, player, mode } => {
            event(UpdateEvent::TakeHit, unit as i32, damage, player as f32, mode as f32);
        }
        Cracks => mark(UpdateEvent::Cracks),
        LaunchMeteor => mark(UpdateEvent::LaunchMeteor),
        RandomGenerate(value) => event(UpdateEvent::Random, 0, 0, value, 0.),
        RandomRange(value) => event(UpdateEvent::Random, 1, 0, value, 0.),
        WarpTint => mark(UpdateEvent::WarpTint),
        WarpDepart => mark(UpdateEvent::WarpDepart),
        WarpReturn => mark(UpdateEvent::WarpReturn),
        WarpBlink => mark(UpdateEvent::WarpBlink),
        SpecialAttack(id) => event(UpdateEvent::SpecialAttack, id as i32, 0, 0., 0.),
        SpecialLocation => mark(UpdateEvent::SpecialLocation),
        Updated { handle, result } => {
            let record = capture.finish(OrderPhase::Update(handle)).expect("missing CALW prefix");
            finish_update(capture, env, handle, record, result, sim_world);
        }
        Aged { handle, slot, before } => ee_gamecpp_capture_calamity_aged(owner, db, handle, slot, before, sim_world),
        Stopping { handle } => {
            // CALT includes caster sight both before and after the bonus is removed.
            let class = super::records::calamity(handle, sim_world).links.mClass;
            capture.begin(OrderPhase::Stop(handle), begin_start(owner, env, class, handle, true, sim_world));
        }
        Stopped { handle } => {
            finish_start(owner, env, handle, capture.finish(OrderPhase::Stop(handle)), false, sim_world);
        }
    }
}

/// Special orders have identical before/after state at Start. No gameplay
/// runs during this observation, even when invoked inside another CALT.
pub(crate) fn observe_cast(
    owner: &crate::sim_world::WorldCell,
    cast: ee_sim::tech::calamity_record::CastObservation,
    sim_world: &mut ee_sim::World,
) {
    let shared = owner.shared();
    let env = &shared.environment;
    let db = &env.calamities;
    if let Some((k, slot)) = {
        let world = &*sim_world;
        cast.active(world)
    } {
        let class = super::records::calamity(k, sim_world).links.mClass;
        let record = begin_start(owner, env, class, k, false, sim_world);
        finish_start(owner, env, k, record, true, sim_world);
        cast.record_start(sim_world, &super::records::calamity(k, sim_world).fields);
        ee_gamecpp_capture_calamity_save(db, k, slot, sim_world);
    }
    cast.finish(sim_world);
}

/// The helper is detached during the update. Read its ordered unit handles
/// through the emitting session, including dying units held by reference.
fn helper_state(
    _owner: &crate::sim_world::WorldCell,
    r: &mut Record,
    helper: &ContagionSnapshot,
    sim_world: &ee_sim::World,
) {
    let f = helper.fields;
    r.i32(f.mHelperID);
    r.f32(f.mTimeSinceLastSpread);
    r.f32(f.mTimeSinceLastUpdate);
    let fields = helper.calamity.map(|k| &super::records::calamity(k, sim_world).fields);
    r.f32(fields.map_or(0., |f| f.mTimeElapsedSinceLastUpdate));
    r.f32(fields.map_or(0., |f| f.mDiscreteUpdateTime));
    r.u32(helper.units.len() as u32);
    ({
        let world = sim_world;
        let units = world.units();
        for &handle in &helper.units {
            let unit = units.get_by_handle(handle).expect("a contagion helper holds its units");
            r.u32(unit.rts.mUnitID);
            r.i32(unit.unit.mHitPoints);
            let complex = unit.unit.mComplexUnit.and_then(|id| units.get(id));
            r.u32(complex.map_or(u32::MAX, |cx| cx.complex.mCalamityFlags));
        }
    });
}

impl OrderCapture {
    /// A nested helper contributes its events to the outer CONT, without
    /// serializing a second prefix or taking a lock across gameplay.
    fn begin_contagion(&self, id: i32, prefix: impl FnOnce() -> Record) {
        let outer = self.open().contagion.collecting == 0;
        let record = outer.then(prefix);
        if outer {
            self.open().contagion.collecting = 1;
        }
        self.begin(OrderPhase::Contagion(id), record);
    }

    pub(crate) fn contagion_event(&self, op: i32, a: i32, b: i32, c: f32, d: f32) {
        self.open().contagion.push(op, a, b, c, d);
    }

    fn finish_contagion(&self, id: i32, suffix: impl FnOnce(&mut Record)) -> Option<Record> {
        let mut record = self.finish(OrderPhase::Contagion(id))?;
        self.open().contagion.collecting = 0;
        suffix(&mut record);
        self.open().contagion.drain_into(&mut record);
        Some(record)
    }
}

/// EETechCaptureCastCalamities (EE-SIM --calamities): at the k-th call, every class whose row is k modulo 8 cast by
/// each computer player's first living unit on (or at, or for) the next player's (CALI first, CALK each time).
pub fn ee_gamecpp_capture_cast_calamities(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    env: &ee_sim::world::environment::Environment,
    call: i32,
    sim_world: &mut ee_sim::World,
) {
    if call == 0 {
        ee_gamecpp_capture_calamity_classes(env, sim_world); // CALI (ee/EECalamityCapture.h)
    }
    let db = &env.calamities;
    ee_gamecpp_capture_calamity_saves(owner, db, sim_world); // CALK
    if !sim_world.calamity_classes.loaded() {
        return;
    }
    let mut orders = ee_sim::tech::calamity_cast_world::CastSweep::new(call);
    while let Some(admission) = owner.update_in(sim_world, |world| orders.advance(world)) {
        let _ = admission.finish(owner, sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cast(tag: usize) -> CastHandle {
        CastHandle::from_raw(tag).unwrap()
    }

    #[test]
    fn nested_order_observations_preserve_outer_prefixes() {
        let capture = OrderCapture::default();
        capture.begin(OrderPhase::Update(cast(7)), Some(Record(vec![1])));
        capture.begin(OrderPhase::Start(cast(8)), Some(Record(vec![2])));
        capture.begin(OrderPhase::Start(cast(9)), None);
        assert!(capture.finish(OrderPhase::Start(cast(9))).is_none());
        capture.begin(OrderPhase::Stop(cast(9)), None);
        assert!(capture.finish(OrderPhase::Stop(cast(9))).is_none());
        assert_eq!(capture.finish(OrderPhase::Start(cast(8))).unwrap().payload(), &[2]);
        assert_eq!(capture.finish(OrderPhase::Update(cast(7))).unwrap().payload(), &[1]);
    }

    #[test]
    fn stop_keeps_its_prefix_across_nested_starts() {
        let capture = OrderCapture::default();
        capture.begin(OrderPhase::Stop(cast(7)), Some(Record(vec![3])));
        capture.begin(OrderPhase::Start(cast(8)), None);
        assert!(capture.finish(OrderPhase::Start(cast(8))).is_none());
        assert_eq!(capture.finish(OrderPhase::Stop(cast(7))).unwrap().payload(), &[3]);
    }

    #[test]
    fn detached_helper_preserves_order_and_reads_live_unit_state_at_each_boundary() {
        use ee_sim::world::unit::Unit;
        let owner = crate::sim_world::WorldCell::isolated();
        let (id, held, plain) = owner.update(std::panic::Location::caller(), |world| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mUnitID = 71;
            unit.unit.mHitPoints = 25;
            unit.complex.mCalamityFlags = 6;
            let (id, held) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            let mut other = Box::new(Unit::new(false));
            other.rts.mUnitID = 77;
            other.unit.mHitPoints = -1;
            other.unit.mComplexUnit = None;
            let (_, plain) = world.units_mut().insert(other, false);
            (id, held, plain)
        });
        let mut helper = EeContagionHelper::default();
        helper.fields.mHelperID = 4;
        helper.units = UnitHandle::list(vec![held, plain]);
        let before = ContagionSnapshot::from(&helper);
        helper.units.pop();
        let mut record = Record::default();
        (&owner as &dyn ee_sim::world::game_hooks::GameWorld)
            .update(|sim_world| helper_state(&owner, &mut record, &before, sim_world));
        owner.update(std::panic::Location::caller(), |world| {
            world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 17;
        });
        (&owner as &dyn ee_sim::world::game_hooks::GameWorld)
            .update(|sim_world| helper_state(&owner, &mut record, &ContagionSnapshot::from(&helper), sim_world));
        let words = [4_i32, 0, 0, 0, 0, 2, 71, 25, 6, 77, -1, -1, 4, 0, 0, 0, 0, 1, 71, 17, 6];
        assert_eq!(record.payload(), words.into_iter().flat_map(i32::to_le_bytes).collect::<Vec<_>>());
    }

    #[test]
    fn nested_helpers_share_only_the_outer_sessions_cont_record() {
        let capture = OrderCapture::default();
        let other = OrderCapture::default();
        capture.begin_contagion(3, || Record(vec![1]));
        other.begin_contagion(3, Record::default);
        capture.contagion_event(1, 2, 3, 4., 5.);
        capture.begin_contagion(8, || panic!("nested helper wrote a prefix"));
        capture.contagion_event(7, 8, -9, 0., 0.);
        assert!(capture.finish_contagion(8, |_| panic!("nested helper wrote a suffix")).is_none());
        assert_eq!(other.finish_contagion(3, |_| {}).unwrap().payload(), &[0; 4]);
        let record = capture.finish_contagion(3, |r| r.0.push(2)).unwrap();
        let mut expected = vec![1, 2];
        for word in [2_i32, 1, 2, 3, 4_f32.to_bits() as i32, 5_f32.to_bits() as i32, 7, 8, -9, 0, 0] {
            expected.extend(word.to_le_bytes());
        }
        assert_eq!(record.payload(), expected);
        capture.contagion_event(10, 0, 0, 0., 0.);
        capture.begin_contagion(3, Record::default);
        assert_eq!(capture.finish_contagion(3, |_| {}).unwrap().payload(), &[0; 4]);
    }

    #[test]
    fn the_events_keep_the_numbers_of_the_capture() {
        use UpdateEvent::*;
        let events = [
            HelperUpdate,
            UnitsNear,
            TakeHit,
            Immune,
            Strike,
            Cracks,
            Random,
            Shake,
            CreateStorm,
            LaunchMeteor,
            CreateVolcano,
            WarpTint,
            WarpDepart,
            WarpReturn,
            WarpBlink,
            Hold,
            Teleport,
            LogicBombMark,
            LogicBombDisable,
            CreateHelper,
            ApplyEffect,
            PlacedEffect,
            Morale,
            SpecialAttack,
            SpecialLocation,
            DestroyEffect,
        ];
        assert_eq!(events.map(|event| event as i32).to_vec(), (1..=26).collect::<Vec<_>>());
        assert_eq!((StartEvent::EffectLocation as i32, StartEvent::Sound as i32), (1, 2));
    }

    #[test]
    fn events_go_to_their_own_sessions_open_record_and_nowhere_without_one() {
        let (capture, other) = (OrderCapture::default(), OrderCapture::default());
        capture.update_event(UpdateEvent::HelperUpdate, 2, 3, 0., 0.);
        capture.open().update.begin();
        other.open().start.begin();
        capture.update_event(UpdateEvent::Immune, 5, 6, 0., 0.);
        capture.start_event(StartEvent::Sound, 8, 9, 0., 0.);
        other.update_event(UpdateEvent::HelperUpdate, 2, 3, 0., 0.);
        other.start_point(&ee_base::math::types::Ge3DPoint::new(1., 2., 3.));
        let words = |events: &mut Events| {
            let mut r = Record::default();
            events.drain_into(&mut r);
            r.0.as_chunks::<4>().0.iter().map(|&b| i32::from_le_bytes(b)).collect::<Vec<_>>()
        };
        assert_eq!(words(&mut capture.open().update), [1, 4, 5, 6, 0, 0]);
        assert_eq!(words(&mut capture.open().start), [0]);
        assert_eq!(words(&mut other.open().update), [0]);
        let [x, y, z] = [1_f32, 2., 3.].map(|v| v.to_bits() as i32);
        assert_eq!(words(&mut other.open().start), [1, 1, 1, z, x, y]);
    }

    #[test]
    fn a_record_is_its_fields_little_endian() {
        let mut r = Record::default();
        r.u32(1);
        r.i32(-1);
        r.f32(1.0);
        assert_eq!(r.0, [1, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0, 0, 0x80, 0x3f]);
    }
}
