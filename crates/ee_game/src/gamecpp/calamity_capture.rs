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

use std::ffi::c_void;

use ee_base::fs::FileHandle;

use crate::gamecpp::calamity_io::contagion;
use ee_sim::tech::calamity_class as cc;
use ee_sim::tech::contagion_functor::EeContagionFunctorFields;
use ee_sim::tech::contagion_store::{ContagionSnapshot, EeContagionHelper, EeContagionManager};

use super::P;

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

fn effect(table: &ee_sim::world::graphic_effects::GraphicEffects, r: &mut Record, e: P) {
    if e == 0 {
        r.i32(-1);
        return;
    }
    r.i32(effect_index(table, e));
    let fields = table.read(e, |r| r.fields).unwrap_or_default();
    r.u32(fields.mDuration as u32);
    r.f32(fields.mSize);
    r.u32(fields.mTime1 as u32);
}

fn sound(r: &mut Record, s: P) {
    if s == 0 {
        r.i32(-1);
        return;
    }
    r.i32(crate::preload_media::sound_object_index(s) as i32);
}

fn effect_index(table: &ee_sim::world::graphic_effects::GraphicEffects, e: P) -> i32 {
    if e == 0 {
        -1
    } else {
        table.index_of(e) as i32
    }
}

/// The record each of the six functor classes wrote (its tag: 1 fire, 2 leprosy, 3 plague, 4 area, 5 extra damage,
/// 6 mind control).
fn functor(table: &ee_sim::world::graphic_effects::GraphicEffects, r: &mut Record, fu: P) {
    const TAGS: [u32; 7] = [7, 4, 5, 6, 1, 2, 3]; // by EE_CALAMITY_FUNCTOR_*
    if fu == 0 {
        r.u32(0);
        return;
    }
    let f: EeContagionFunctorFields = super::records::contagion_functor(fu).fields;
    r.u32(TAGS[f.mKind as usize]);
    match f.mKind {
        // the extra damage's and the mind control's own field, then the area effects' base (the C++ switch's break)
        cc::EE_CALAMITY_FUNCTOR_EXTRA_DAMAGE => r.u32(f.mFlag as u32),
        cc::EE_CALAMITY_FUNCTOR_MIND_CONTROL => {
            r.i32(effect_index(table, super::calamity_objects::functor_effect(fu, 0)))
        }
        _ => {}
    }
    match f.mKind {
        cc::EE_CALAMITY_FUNCTOR_FIRE => {
            r.i32(effect_index(table, super::calamity_objects::functor_effect(fu, 0)));
            r.f32(f.mRadius);
            r.f32(f.mChance);
            r.i32(f.mBurn as i32);
            r.i32(f.mDamage as i32);
            r.u32(f.mSpreadTime as u32);
            r.u32(f.mUnitSet as u32);
            r.i32(f.mMode as i32);
        }
        cc::EE_CALAMITY_FUNCTOR_LEPROSY => {
            r.i32(f.mDamage as i32);
            r.u32(f.mSpreadTime as u32);
            r.u32(f.mUnitSet as u32);
            r.i32(f.mMode as i32);
        }
        cc::EE_CALAMITY_FUNCTOR_PLAGUE => {
            r.f32(f.mRadius);
            r.f32(f.mChance);
            r.i32(f.mDamage as i32);
            r.u32(f.mSpreadTime as u32);
            r.u32(f.mUnitSet as u32);
            r.i32(f.mMode as i32);
        }
        _ => {
            // the area effects' base
            r.i32(effect_index(table, super::calamity_objects::functor_effect(fu, 1)));
            r.i32(effect_index(table, super::calamity_objects::functor_effect(fu, 2)));
            r.i32(f.mDamage as i32);
            r.i32(f.mSpreadTime as i32 as i32);
            r.u32(f.mUnitSet as u32);
            r.i32(f.mMode as i32);
        }
    }
}

/// The media slots in one order for every class: effects 1-4, the sound and the secondary sound (a class without
/// a slot: -1), then the functor. `slots`: which of effects 1-4, sound, secondary sound, functor the class has.
fn media(table: &ee_sim::world::graphic_effects::GraphicEffects, r: &mut Record, kl: P, slots: [bool; 7]) {
    let k = crate::gamecpp::records::calamity_class(kl);
    let effects = [k.mGraphicEffect1, k.mGraphicEffect2, k.mGraphicEffect3, k.mGraphicEffect4];
    for (i, e) in effects.iter().enumerate() {
        effect(table, r, if slots[i] { *e as P } else { 0 });
    }
    sound(r, if slots[4] { crate::gamecpp::records::calamity_class(kl).mSound as P } else { 0 });
    sound(r, if slots[5] { crate::gamecpp::records::calamity_class(kl).mSecondarySound as P } else { 0 });
    functor(table, r, if slots[6] { crate::gamecpp::records::calamity_class(kl).mFunctor as P } else { 0 });
}

const T: bool = true;
const F: bool = false;

/// Each class's own members (the base's, by the class's enum).
fn class_record(table: &ee_sim::world::graphic_effects::GraphicEffects, r: &mut Record, kl: P) {
    let p = crate::gamecpp::records::calamity_class(kl);
    match p.mClassEnum as i32 {
        3 => {
            // the earthquake
            media(table, r, kl, [T, T, F, F, T, F, F]);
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
        4 => {
            // the hurricane
            media(table, r, kl, [T, T, T, F, T, F, F]);
            r.i32(p.mDamage as i32);
            r.u32(p.mTickTime as u32);
            r.i32(p.mArea as i32);
            r.i32(p.mUnitClassIndex as i32);
            r.f32(p.mRadius);
            r.u32(p.mOverWater as u32);
        }
        7 => {
            // the plague
            media(table, r, kl, [T, F, F, F, T, T, T]);
            r.i32(p.mDamage as i32);
        }
        8 => {
            // the leprosy
            media(table, r, kl, [T, F, F, F, T, F, T]);
            r.i32(p.mDamage as i32);
            r.u32(p.mEffect1Duration as u32);
            r.u32(p.mRadiusTiles as u32);
        }
        9 => {
            // the volcano
            media(table, r, kl, [T, T, T, T, T, F, F]);
            r.i32(p.mL3C as i32);
            r.i32(p.mL40 as i32);
            r.i32(p.mUnitClassIndex as i32);
            r.i32(p.mL48 as i32);
            r.f32(p.mMaximumRadius);
            r.f32(p.mMinimumRadius);
        }
        10 => {
            // the fire
            media(table, r, kl, [T, T, F, F, T, F, T]);
            r.i32(p.mBurn as i32);
            r.i32(p.mDamage as i32);
            r.f32(p.mRadius);
            r.f32(p.mChance);
        }
        13 => {
            // the morale
            media(table, r, kl, [T, F, F, F, T, T, F]);
            r.i32(p.mEffectDuration as i32);
            r.u32(p.mPositive as u32);
        }
        14 => {
            // the time warp
            media(table, r, kl, [T, T, T, T, T, T, F]);
            r.i32(p.mPlacementRange as i32);
            r.i32(if crate::gamecpp::records::calamity_class(kl).mGraphicEffect1 as P != 0 {
                p.mDepartTime as i32
            } else {
                0
            }); // (not set without the first effect)
            r.i32(p.mAwayTime as i32);
        }
        15 => {
            // the teleport
            media(table, r, kl, [T, T, F, F, T, T, F]);
            r.f32(p.mDamageShare);
            r.i32(p.mPlacementRange as i32);
            r.i32(p.mHoldTime as i32);
        }
        16 | 17 | 19 => {
            // the area effects (the extra damage's and the mind control's second effect time)
            media(table, r, kl, [T, T, T, F, T, F, T]);
            r.i32(p.mDamageFactor as i32);
            r.u32(p.mEffect1Duration as u32);
            r.u32(p.mRadiusTiles as u32);
            r.i32(if p.mClassEnum as i32 == 16 { 0 } else { p.mEffect2Time as i32 });
        }
        21 => {
            // the logic bomb
            media(table, r, kl, [T, T, T, F, T, F, F]);
            r.u32(p.mEffectTime2 as u32);
            r.u32(p.mEffectTime3 as u32);
        }
        22 => {
            // the drop object
            media(table, r, kl, [T, T, T, F, T, F, F]);
            r.i32(p.mUnitClassIndex as i32);
        }
        23 => media(table, r, kl, [T, F, F, F, T, F, F]), // the cloaking
        24 => {
            // the meteor storm
            media(table, r, kl, [F, F, F, F, T, F, F]);
            r.f32(p.mMinimumInterval);
            r.f32(p.mMaximumInterval);
            r.f32(p.mRadius);
            r.i32(p.mUnitClassIndex as i32);
        }
        25 => {
            // the line of sight
            media(table, r, kl, [F; 7]);
            r.f32(p.mSightBonus);
        }
        _ => media(table, r, kl, [F; 7]), // special attack, conscription, location
    }
}

/// CALI: every calamity class's members (EECalamityCaptureClasses).
pub fn ee_gamecpp_capture_calamity_classes(env: &ee_sim::world::environment::Environment) {
    if !env.calamities.recording.active() {
        return;
    }
    let db = &env.calamities;
    if !db.loaded() {
        return;
    }
    let n = env.calamities.class_count();
    for i in 0..n {
        let kl = super::calamity_objects::ee_gamecpp_calamity_class_of(db, i) as P;
        let mut r = Record::default();
        r.u32(i as u32);
        r.u32((kl != 0) as u32);
        if kl != 0 {
            let c = crate::gamecpp::records::calamity_class(kl);
            r.f32(c.mLifeTime);
            r.i32(c.mClassEnum as i32);
            r.u32(c.mClassFlags as u32);
            r.u32(c.mUnitSet as u32);
            r.i32(c.mNameID as i32);
            r.i32(c.mID as i32);
            r.i32(c.mRange as i32);
            r.i32(c.mCost as i32);
            r.u32(c.mB24 as u32 | (c.mIsBlockedByImmunity as u32) << 1 | (c.mIsCastByAllSelected as u32) << 2);
            r.i32(cc::ee_calamity_class_target_kind(c.mClassEnum as i32) as i32);
            r.i32(crate::gamecpp::records::calamity_class(kl).mCost as i64 as i32);
            r.u32(crate::gamecpp::records::calamity_class(kl).mUnitSet as i64 as u32);
            r.u32((crate::gamecpp::records::calamity_class(kl).mFunctor as P != 0) as u32);
            class_record(env.graphic_effects(), &mut r, kl);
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

/// A calamity's numeric state as its Load leaves it (no pointers).
fn loaded_state(r: &mut Record, k: P) {
    let (rect, at, shake, f) = (
        crate::gamecpp::records::calamity_links(k).mRectangle,
        crate::gamecpp::records::calamity_links(k).mTargetLocation,
        crate::gamecpp::records::calamity_links(k).mShakeLocation,
        *super::records::at_head_mut::<ee_sim::records::EeCalamityFields>(
            crate::gamecpp::records::cal_fields(k) as P,
            0,
        ),
    );
    for v in [rect.left, rect.top, rect.right, rect.bottom, at.x, at.y, at.z, shake.x, shake.y, shake.z] {
        r.f32(v);
    }
    let generations = super::records::with_calamity(k, |h| h.tail.mEffectGeneration.clone());
    r.u32(generations.len() as u32);
    for g in generations {
        r.i32(g as i32);
    }
    r.u32(f.mTargetUnitID as u32);
    let kl = crate::gamecpp::records::calamity_links(k).mClass;
    r.i32(if kl != 0 { crate::gamecpp::records::calamity_class(kl).mClassEnum as i32 } else { -1 });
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
    let (tile, handle) = (super::records::cal_tile(k), crate::gamecpp::records::calamity_links(k).mEffectHandle.mValue);
    r.u32(tile[0] as u32);
    r.u32(tile[1] as u32);
    r.u32(handle);
    r.u32(
        f.mBoolPlaceHolder1 as u32
            | (f.mBoolPlaceHolder2 as u32) << 1
            | (f.mInitialized as u32) << 2
            | (f.mHasTargetLocation as u32) << 3
            | (f.mHasTargetUnit as u32) << 4,
    );
    let held = crate::gamecpp::records::calamity_links(k).mTargetUnit != 0
        || crate::gamecpp::records::calamity_links(k).mCasterUnit != 0
        || crate::gamecpp::records::calamity_links(k).mSound != 0
        || crate::gamecpp::records::calamity_links(k).mSecondarySound != 0;
    r.u32(held as u32);
}

/// CALK kind 0: a calamity's checksum, its save, a copy loaded from it and the copy's checksum
/// (EECalamityCaptureSave).
pub fn ee_gamecpp_capture_calamity_save(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    db: &ee_sim::tech::calamity_record::Calamities,
    k: P,
    index: u32,
    sim_world: &mut ee_sim::World,
) {
    if !db.recording.active() {
        return;
    }
    let mut r = Record::default();
    r.u32(0);
    r.u32(index as u32);
    r.i32(crate::gamecpp::records::calamity_class(super::records::calamity_links(k).mClass).mClassEnum as i32);
    r.u32(super::calamity_objects::ee_gamecpp_calamity_checksum(k as *mut c_void) as u32);
    let memory = super::persistent::MemFile::new_with(1000, true, 1);
    let file = memory.handle();
    // SAFETY: the live calamity and memory file
    r.i32(super::calamity_io_call(db, k, file, false, sim_world));
    file_bytes(&mut r, file);
    super::mem_file_rewind(file);
    let copy = super::calamity_objects::blank_calamity();
    // SAFETY: as above
    r.i32(super::calamity_io_call(db, copy, file, true, sim_world));
    loaded_state(&mut r, copy);
    r.u32(super::calamity_objects::ee_gamecpp_calamity_checksum(copy as *mut c_void) as u32);
    // SAFETY: the copy's record
    crate::gamecpp::records::edit_calamity(copy, |r| r.fields.mOriginatingUnitID = 0); // (no caster unit and an id: the destructor leaves the class's media alone)
    super::calamity_objects::calamity_delete(owner, copy, sim_world);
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
    r.u32(m.checksum(&mut io) as u32);
    r.u32(m.helpers().len() as u32);
    for helper in m.helpers() {
        r.u32(helper.checksum(&mut io) as u32);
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
    if !db.loaded() {
        return;
    }
    let list = sim_world.active_casts.active_handles();
    for (i, c) in list.into_iter().enumerate() {
        ee_gamecpp_capture_calamity_save(owner, db, c, i as u32, sim_world);
    }
    ee_gamecpp_capture_contagion_save(owner, db, sim_world);
}

/// CALK every five seconds of a calamity's life (its time alive crossing a multiple of 5000).
pub fn ee_gamecpp_capture_calamity_aged(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    db: &ee_sim::tech::calamity_record::Calamities,
    k: P,
    index: u32,
    before: f32,
    sim_world: &mut ee_sim::World,
) {
    // SAFETY: the live calamity's record
    let alive = crate::gamecpp::records::calamity_fields(k).mTimeAlive;
    if !db.recording.active() || (before / 5000.0) as i32 == (alive / 5000.0) as i32 {
        return;
    }
    ee_gamecpp_capture_calamity_save(owner, db, k, index, sim_world);
    ee_gamecpp_capture_contagion_save(owner, db, sim_world);
}

// ---- the calamity records of the runs (was EETechCapture.cpp's calamity part): CALW, CCAS, CALT, CONT

/// The event lists the hooks collect while a run's record is open (the physics thread's; a run inside a run's
/// collects into the outer one, as the C++'s file statics did).
#[derive(Default)]
struct Events {
    bytes: Vec<u8>,
    count: u32,
    collecting: i64,
}

impl Events {
    const fn new() -> Events {
        Events { bytes: Vec::new(), count: 0, collecting: 0 }
    }
    fn clear(&mut self) {
        self.bytes.clear();
        self.count = 0;
    }
    fn push(&mut self, op: i32, a: i32, b: i32, c: f32, d: f32) {
        for v in [op as i32, a as i32, b as i32] {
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

static UPDATE_EVENTS: std::sync::Mutex<Events> = std::sync::Mutex::new(Events::new());
static START_EVENTS: std::sync::Mutex<Events> = std::sync::Mutex::new(Events::new());

fn events(list: &std::sync::Mutex<Events>) -> std::sync::MutexGuard<'_, Events> {
    list.lock().unwrap_or_else(|e| e.into_inner())
}

fn unit_id(u: P, sim_world: &ee_sim::World) -> u32 {
    if u != 0 {
        // SAFETY: a live unit's record
        crate::gamecpp::records::with_unit(u, |rec| rec.rts.mUnitID, sim_world) as u32
    } else {
        0xffff_ffff
    }
}

/// The calamity's numeric state (no pointers: whether the units are set, and their ids).
fn calamity_state(r: &mut Record, k: P, sim_world: &ee_sim::World) {
    let (f, at, shake, tile, handle) = (
        *super::records::at_head_mut::<ee_sim::records::EeCalamityFields>(
            crate::gamecpp::records::cal_fields(k) as P,
            0,
        ),
        crate::gamecpp::records::calamity_links(k).mTargetLocation,
        crate::gamecpp::records::calamity_links(k).mShakeLocation,
        super::records::cal_tile(k),
        crate::gamecpp::records::calamity_links(k).mEffectHandle.mValue,
    );
    let (target, caster) = (
        crate::gamecpp::records::calamity_links(k).mTargetUnit,
        (crate::gamecpp::records::calamity_links(k).mCasterUnit),
    );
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
            | ((target != 0) as u32) << 5
            | ((caster != 0) as u32) << 6,
    );
    for v in [at.x, at.y, at.z, shake.x, shake.y, shake.z] {
        r.f32(v);
    }
    r.u32(handle);
    for v in [f.mEpicenterFactor, f.mHeight, f.mDiscreteUpdateTime, f.mTimeElapsedSinceLastUpdate] {
        r.f32(v);
    }
    r.i32(tile[0] as i32 as i32);
    r.i32(tile[1] as i32 as i32);
    r.u32(unit_id(target, sim_world));
    r.u32(unit_id(caster, sim_world));
    r.u32(f.mPlayerNumber as u32);
}

/// EECalamityCaptureEventHook: a world call of the update being recorded.
pub fn ee_gamecpp_capture_calamity_event(op: i32, a: i32, b: i32, c: f32, d: f32) {
    let mut e = events(&UPDATE_EVENTS);
    if e.collecting == 0 {
        return;
    }
    e.push(op, a, b, c, d);
}

fn begin_update(kl: P, k: P, elapsed: f32, sim_world: &ee_sim::World) -> Record {
    let mut r = Record::default();
    r.i32(crate::gamecpp::records::calamity_class(kl).mClassEnum as i32);
    calamity_state(&mut r, k, sim_world);
    r.f32(elapsed);
    {
        let mut e = events(&UPDATE_EVENTS);
        e.clear();
        e.collecting += 1;
    }
    r
}

fn finish_update(
    env: &ee_sim::world::environment::Environment,
    k: P,
    mut r: Record,
    result: i32,
    sim_world: &ee_sim::World,
) {
    events(&UPDATE_EVENTS).collecting -= 1;
    calamity_state(&mut r, k, sim_world);
    r.i32(result);
    events(&UPDATE_EVENTS).drain_into(&mut r);
    r.commit_to(&env.calamities.recording, u32::from_le_bytes(*b"CALW"));
}

/// What a start or stop changes on a unit (none: its id 0xffffffff).
fn unit_state(r: &mut Record, u: P, sim_world: &ee_sim::World) {
    r.u32(unit_id(u, sim_world));
    if u == 0 {
        return;
    }
    // SAFETY: a live unit's record
    r.i32(crate::gamecpp::records::with_unit(u, |rec| rec.unit.mHitPoints, sim_world) as i32);
    let cx = crate::gamecpp::records::complex_of(u, sim_world);
    r.u32((cx != 0) as u32);
    if cx == 0 {
        return;
    }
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

fn start_state(_owner: &dyn ee_sim::world::game_hooks::GameWorld, r: &mut Record, k: P, sim_world: &ee_sim::World) {
    calamity_state(r, k, sim_world);
    let rect = crate::gamecpp::records::calamity_links(k).mRectangle;
    for v in [rect.left, rect.top, rect.right, rect.bottom] {
        r.f32(v);
    }
    r.u32(
        (crate::gamecpp::records::calamity_links(k).mSound != 0) as u32
            | ((crate::gamecpp::records::calamity_links(k).mSecondarySound != 0) as u32) << 1,
    );
    unit_state(r, crate::gamecpp::records::calamity_links(k).mTargetUnit, sim_world);
    unit_state(r, crate::gamecpp::records::calamity_links(k).mCasterUnit, sim_world);
    let (count, next_id) = (sim_world.contagions.helpers().len(), sim_world.contagions.next_id);
    r.u32(count as u32);
    r.i32(next_id);
    let effects = super::fx_world::current(sim_world);
    r.u32(effects.map_or(0, |m| m.count(false)));
    r.u32(effects.map_or(0, |m| m.count(true)));
}

/// EECalamityCaptureStartEventHook: a world call of the start or stop being recorded.
pub fn ee_gamecpp_capture_start_event(op: i32, a: i32, b: i32, c: f32, d: f32) {
    let mut e = events(&START_EVENTS);
    if e.collecting == 0 {
        return;
    }
    e.push(op, a, b, c, d);
}

/// EECalamityCaptureStartPoint: an effect's location (z as the int's bits; kCalamityStartEffect).
pub fn ee_gamecpp_capture_start_point(which: i32, x: f32, y: f32, z: f32) {
    let mut e = events(&START_EVENTS);
    if e.collecting == 0 {
        return;
    }
    e.push(1, which, z.to_bits() as i32 as i32, x, y);
}

fn begin_start(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    kl: P,
    k: P,
    stop: bool,
    sim_world: &ee_sim::World,
) -> Option<Record> {
    if !env.calamities.recording.active() || events(&START_EVENTS).collecting != 0 {
        return None;
    }
    let mut r = Record::default();
    r.i32(stop as i32);
    r.i32(crate::gamecpp::records::calamity_class(kl).mClassEnum as i32);
    start_state(owner, &mut r, k, sim_world);
    {
        let mut e = events(&START_EVENTS);
        e.clear();
        e.collecting += 1;
    }
    Some(r)
}

fn finish_start(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    k: P,
    record: Option<Record>,
    result: bool,
    sim_world: &ee_sim::World,
) {
    let Some(mut r) = record else { return };
    events(&START_EVENTS).collecting -= 1;
    start_state(owner, &mut r, k, sim_world);
    r.i32(result as i32);
    events(&START_EVENTS).drain_into(&mut r);
    r.commit_to(&env.calamities.recording, u32::from_le_bytes(*b"CALT"));
}

#[derive(Debug, PartialEq, Eq)]
enum OrderPhase {
    Start(P),
    Update(P),
    Stop(P),
    Contagion(i32),
}

/// Pending prefixes for this session's synchronous observations. A nested
/// start or stop has no CALT of its own but still needs a matching stack entry.
#[derive(Default)]
pub(crate) struct OrderCapture {
    prefixes: std::sync::Mutex<Vec<(OrderPhase, Option<Record>)>>,
    contagion: std::sync::Mutex<Events>,
}

impl OrderCapture {
    fn begin(&self, phase: OrderPhase, record: Option<Record>) {
        self.prefixes.lock().unwrap_or_else(|e| e.into_inner()).push((phase, record));
    }

    fn finish(&self, phase: OrderPhase) -> Option<Record> {
        let (opened, record) =
            self.prefixes.lock().unwrap_or_else(|e| e.into_inner()).pop().expect("missing order observation");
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
    use ee_sim::tech::calamity_orders::Observation;
    use ee_sim::tech::calamity_record::OrderObservation::*;

    let shared = owner.shared();
    let env = &shared.environment;
    let db = &env.calamities;
    if !db.recording.active() {
        return;
    }
    let capture = &owner.order_capture;
    use super::calamity::cap;
    let warp_event = |event: i64| ee_gamecpp_capture_calamity_event(event as i32, 0, 0, 0., 0.);
    match observation {
        Begin { handle } => {
            let class = crate::gamecpp::records::calamity_links(handle).mClass;
            capture.begin(OrderPhase::Start(handle), begin_start(owner, env, class, handle, false, sim_world));
        }
        Started { handle, started } => {
            finish_start(owner, env, handle, capture.finish(OrderPhase::Start(handle)), started, sim_world);
        }
        Saved { handle, slot } => ee_gamecpp_capture_calamity_save(owner, db, handle, slot, sim_world),
        Updating { handle, elapsed } => {
            let class = crate::gamecpp::records::calamity_links(handle).mClass;
            capture.begin(OrderPhase::Update(handle), Some(begin_update(class, handle, elapsed, sim_world)));
        }
        StartPoint(at) => super::calamity::start_point(&at),
        TeleportHold => super::calamity::capture_teleport_hold(),
        TeleportJump => super::calamity::capture_teleport_jump(),
        BombMark => super::calamity::capture_bomb_mark(),
        BombDisable => super::calamity::capture_bomb_disable(),
        Morale => super::calamity::capture_morale(),
        DestroyEffect(effect) => super::calamity::capture_destroy(effect),
        CreateHelper(id) => ee_gamecpp_capture_calamity_event(cap::CAL_W_CREATE_HELPER as i32, id, 0, 0., 0.),
        ApplyEffect => ee_gamecpp_capture_calamity_event(cap::CAL_W_APPLY_EFFECT as i32, 0, 0, 0., 0.),
        PlacedEffect { effect, at } => {
            ee_gamecpp_capture_calamity_event(cap::CAL_W_PLACED_EFFECT as i32, effect as i32, 0, at.x, at.z);
        }
        HelperUpdate { id, present } => {
            ee_gamecpp_capture_calamity_event(cap::CAL_W_HELPER_UPDATE as i32, id, i32::from(present), 0., 0.);
        }
        ContagionBegin { helper, elapsed } => {
            capture.begin_contagion(helper.fields.mHelperID, || {
                let mut r = Record::default();
                let k = helper.calamity as P;
                r.i32(if k != 0 {
                    crate::gamecpp::records::calamity_class(super::records::calamity_links(k).mClass).mClassEnum as i32
                } else {
                    -1
                });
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
        CreateVolcano(result) => ee_gamecpp_capture_calamity_event(cap::CAL_W_CREATE_VOLCANO as i32, result, 0, 0., 0.),
        CreateStorm(created) => {
            ee_gamecpp_capture_calamity_event(cap::CAL_W_CREATE_STORM as i32, i32::from(created), 0, 0., 0.)
        }
        Strike(unit) => ee_gamecpp_capture_calamity_event(cap::CAL_W_STRIKE as i32, unit as i32, 0, 0., 0.),
        UnitsNear(count) => ee_gamecpp_capture_calamity_event(cap::CAL_W_UNITS_NEAR as i32, count as i32, 0, 0., 0.),
        Immune(unit) => ee_gamecpp_capture_calamity_event(cap::CAL_W_IMMUNE as i32, unit as i32, 0, 0., 0.),
        TakeHit { unit, damage, player, mode } => {
            ee_gamecpp_capture_calamity_event(
                cap::CAL_W_TAKE_HIT as i32,
                unit as i32,
                damage,
                player as f32,
                mode as f32,
            );
        }
        Cracks => ee_gamecpp_capture_calamity_event(cap::CAL_W_CRACKS as i32, 0, 0, 0., 0.),
        LaunchMeteor => ee_gamecpp_capture_calamity_event(cap::CAL_W_LAUNCH_METEOR as i32, 0, 0, 0., 0.),
        RandomGenerate(value) => ee_gamecpp_capture_calamity_event(cap::CAL_W_RANDOM as i32, 0, 0, value, 0.),
        RandomRange(value) => ee_gamecpp_capture_calamity_event(cap::CAL_W_RANDOM as i32, 1, 0, value, 0.),
        WarpTint => warp_event(cap::CAL_W_WARP_TINT),
        WarpDepart => warp_event(cap::CAL_W_WARP_DEPART),
        WarpReturn => warp_event(cap::CAL_W_WARP_RETURN),
        WarpBlink => warp_event(cap::CAL_W_WARP_BLINK),
        SpecialAttack(id) => super::calamity::capture_order(Observation::SpecialAttack(id)),
        SpecialLocation => super::calamity::capture_order(Observation::SpecialLocation),
        Updated { handle, result } => {
            let record = capture.finish(OrderPhase::Update(handle)).expect("missing CALW prefix");
            finish_update(env, handle, record, result, sim_world);
        }
        Aged { handle, slot, before } => ee_gamecpp_capture_calamity_aged(owner, db, handle, slot, before, sim_world),
        Stopping { handle } => {
            // CALT includes caster sight both before and after the bonus is removed.
            let class = crate::gamecpp::records::calamity_links(handle).mClass;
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
        let class = crate::gamecpp::records::calamity_links(k).mClass;
        let record = begin_start(owner, env, class, k, false, sim_world);
        finish_start(owner, env, k, record, true, sim_world);
        cast.record_start(db, &crate::gamecpp::records::calamity_fields(k));
        ee_gamecpp_capture_calamity_save(owner, db, k, slot, sim_world);
    }
    cast.finish(db);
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
    let k = helper.calamity as P;
    let fields = (k != 0).then(|| super::records::ref_of(super::records::cal_fields(k)));
    r.f32(fields.map_or(0., |f| f.mTimeElapsedSinceLastUpdate));
    r.f32(fields.map_or(0., |f| f.mDiscreteUpdateTime));
    r.u32(helper.units.len() as u32);
    ({
        let world = &*sim_world;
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
        let outer = events(&self.contagion).collecting == 0;
        let record = outer.then(prefix);
        if outer {
            events(&self.contagion).collecting = 1;
        }
        self.begin(OrderPhase::Contagion(id), record);
    }

    pub(crate) fn contagion_event(&self, op: i32, a: i32, b: i32, c: f32, d: f32) {
        let mut e = events(&self.contagion);
        if e.collecting != 0 {
            e.push(op, a, b, c, d);
        }
    }

    fn finish_contagion(&self, id: i32, suffix: impl FnOnce(&mut Record)) -> Option<Record> {
        let mut record = self.finish(OrderPhase::Contagion(id))?;
        events(&self.contagion).collecting = 0;
        suffix(&mut record);
        events(&self.contagion).drain_into(&mut record);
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
        ee_gamecpp_capture_calamity_classes(env); // CALI (ee/EECalamityCapture.h)
    }
    let db = &env.calamities;
    ee_gamecpp_capture_calamity_saves(owner, db, sim_world); // CALK
    if !db.loaded() {
        return;
    }
    let mut orders = ee_sim::tech::calamity_cast_world::CastSweep::new(call);
    while let Some(admission) = orders.advance(sim_world, db) {
        let _ = admission.finish(owner, sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_order_observations_preserve_outer_prefixes() {
        let capture = OrderCapture::default();
        capture.begin(OrderPhase::Update(7), Some(Record(vec![1])));
        capture.begin(OrderPhase::Start(8), Some(Record(vec![2])));
        capture.begin(OrderPhase::Start(9), None);
        assert!(capture.finish(OrderPhase::Start(9)).is_none());
        capture.begin(OrderPhase::Stop(9), None);
        assert!(capture.finish(OrderPhase::Stop(9)).is_none());
        assert_eq!(capture.finish(OrderPhase::Start(8)).unwrap().payload(), &[2]);
        assert_eq!(capture.finish(OrderPhase::Update(7)).unwrap().payload(), &[1]);
    }

    #[test]
    fn stop_keeps_its_prefix_across_nested_starts() {
        let capture = OrderCapture::default();
        capture.begin(OrderPhase::Stop(7), Some(Record(vec![3])));
        capture.begin(OrderPhase::Start(8), None);
        assert!(capture.finish(OrderPhase::Start(8)).is_none());
        assert_eq!(capture.finish(OrderPhase::Stop(7)).unwrap().payload(), &[3]);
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
        helper.units.extend([held, plain]);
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
    fn a_record_is_its_fields_little_endian() {
        let mut r = Record::default();
        r.u32(1);
        r.i32(-1);
        r.f32(1.0);
        assert_eq!(r.0, [1, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0, 0, 0x80, 0x3f]);
    }
}
