//! The calamity objects' own bodies (game core lane, round 7): EECalamity (its construction, release, reset, sounds,
//! units and out-of-sync dump; EECalamity.cpp 0xacb75..0xadcd9), EECalamityManager (the classes' load, the casts'
//! creation, the active list's start, update and stop; EECalamityManager.cpp 0xadf97..0xaebb7), EECalamityClass
//! (its media lists, Initialize, the run's parameters, Reset, the sound, the cast tests' entry, the volcano's random
//! location; EECalamityClass.cpp 0xadcd9..0xadf97) and the cast tests' host (EECalamityCast.cpp).
//! Contagion gameplay runs in ee_sim. This module owns class media and copies the
//! live cast inputs before the simulation can reenter the game.
//!
//! The capture records (CALT, CALW, CALS, CALU, CALK, CCAS, CONT) are written by the calls the C++ made, in its order.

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
// the C++'s own tests, kept as written
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::bool_comparison)]

use std::ffi::c_void;

use ee_base::math::types::Ge3DPoint;
use ee_sim::tech::calamity_class::{
    self as cc, EeCalamityClassFields, EeCalamityClassMedia, EeCalamityData, EeCalamityReset,
};
use ee_sim::tech::calamity_record::EeCalamityFields;
use ee_sim::tech::contagion_functor::{Cast, ContagionFunctor, EeContagionFunctorFields};
use ee_sim::world::unit_fields::{EeUnitsRtsUnitFields, EeUnitsUnitFields};

use super::{cptr, ptr, P};
use crate::gamecpp::calamity_capture as cap;

// ---- the records

fn cal<'a>(c: P) -> &'a mut EeCalamityFields {
    // SAFETY: a live calamity's record, used before the next C++ call
    crate::gamecpp::records::cal_mut(c)
}

fn klass<'a>(kl: P) -> &'a mut EeCalamityClassFields {
    // SAFETY: a live class's record, as cal
    super::records::kl_mut(kl)
}

fn rts<'a>(u: P) -> &'a mut EeUnitsRtsUnitFields {
    // SAFETY: a live unit's record, as cal
    crate::gamecpp::records::un_rts_mut(u)
}

fn uf<'a>(u: P) -> &'a mut EeUnitsUnitFields {
    // SAFETY: as rts
    crate::gamecpp::records::un(u)
}

fn fobj<'a>(fu: P) -> &'a mut ContagionFunctor {
    // SAFETY: a live functor (made by `functor_new`), used before the next C++ call
    super::records::at_head_mut(fu, 0)
}

pub(crate) fn functor<'a>(fu: P) -> &'a mut EeContagionFunctorFields {
    &mut fobj(fu).fields
}

/// The functor's effect `i` (0: `mEffect`, 1: `mEffect2`, 2: `mEffect3`).
pub(crate) fn functor_effect(fu: P, i: usize) -> P {
    fobj(fu).effects[i]
}

fn complex(u: P) -> P {
    crate::gamecpp::records::complex_of(u)
}

fn target(c: P) -> P {
    super::records::cal_links(c).mTargetUnit as P
}

fn caster(c: P) -> P {
    super::records::cal_links(c).mCasterUnit as P
}

/// The calamity's sound node member (`mSecondarySound` or `mSound`).
fn sound_slot<'a>(c: P, secondary: bool) -> &'a mut *mut ee_sim::world::unit_fields::EeCxxSoundInstance {
    let l = super::records::cal_links(c);
    if secondary {
        &mut l.mSecondarySound
    } else {
        &mut l.mSound
    }
}

fn class_of(c: P) -> P {
    super::records::cal_links(c).mClass as P
}

fn target_location(c: P) -> Ge3DPoint {
    super::records::cal_links(c).mTargetLocation
}

fn effect_handle<'a>(c: P) -> &'a mut u32 {
    &mut super::records::cal_links(c).mEffectHandle.mValue
}

fn effects(kl: P) -> [P; 4] {
    [
        klass(kl).mGraphicEffect1 as P,
        klass(kl).mGraphicEffect2 as P,
        klass(kl).mGraphicEffect3 as P,
        klass(kl).mGraphicEffect4 as P,
    ]
}

/// The calamity's player: its caster's, nature's without one.
fn caster_player(session: &dyn ee_sim::world::game_hooks::GameWorld, caster: P) -> P {
    session.inspect(|world| {
        let player = if caster == 0 {
            ee_sim::ids::PlayerId::new(0)
        } else {
            world.units().get_by_handle(caster as u64).and_then(|u| u.rts.mPlayer)
        };
        player.map_or(0, |id| world.player_handle(id) as P)
    })
}

fn is_none32(id: u32) -> bool {
    id as u32 == u32::MAX
}

/// A file's text (the out-of-sync dumps).
fn puts(file: P, text: &str) {
    crate::gamecpp::write_dump_text(file, text);
}

// ---- EECalamity

/// Before repair a saved calamity owns only its records, with no live
/// references to units, sounds or loaded class media.
pub(super) fn empty_calamity() -> ee_sim::world::heads::CalamityHead {
    use core::ptr::null_mut as null;
    use ee_sim::tech::calamity_record::{EeCalamityLinks, EeCalamityTail, EeCalamityTile};
    let mut fields = EeCalamityFields::default();
    ee_sim::tech::calamity_record::reset(&mut fields);
    ee_sim::world::heads::CalamityHead {
        fields,
        links: EeCalamityLinks {
            mTargetUnit: null(),
            mCasterUnit: null(),
            mClass: null(),
            mSound: null(),
            mSecondarySound: null(),
            mEffectHandle: Default::default(),
            mRectangle: Default::default(),
            mTargetLocation: Default::default(),
            mShakeLocation: Default::default(),
        },
        tail: EeCalamityTail { mEffectGeneration: vec![0; 6], mTilePlaceHolder1: EeCalamityTile::default() },
    }
}

/// Allocate a blank calamity for deserialization, without loading class assets.
pub fn blank_calamity() -> P {
    Box::into_raw(Box::new(empty_calamity())) as P
}

/// `delete calamity`: the destructor's body, the object freed (Vecs dropped automatically).
pub fn calamity_delete(session: &dyn ee_sim::world::game_hooks::GameWorld, c: P) {
    if c == 0 {
        return;
    }
    calamity_destruct(session, c);
    // SAFETY: made by `blank_calamity` (the head is the whole object), deleted once
    drop(super::take_boxed::<ee_sim::world::heads::CalamityHead>(c));
}

/// `~EECalamity`: the sounds stopped, the class's media unloaded unless it has a caster id but no caster unit, the
/// units released.
fn calamity_destruct(session: &dyn ee_sim::world::game_hooks::GameWorld, c: P) {
    calamity_stop_sound(c, false);
    calamity_stop_sound(c, true);
    if is_none32(cal(c).mOriginatingUnitID) || caster(c) != 0 {
        unload_class_media(session, class_of(c), caster_player(session, caster(c)));
    }
    calamity_reset(session, c);
}

/// `StopSound` (`secondary` false) and `StopSecondarySound`: the sound stopped and released.
pub fn calamity_stop_sound(c: P, secondary: bool) {
    let node = *sound_slot(c, secondary) as P;
    if node != 0 {
        crate::gamecpp::gameops_direct::sound_stop(node, &[0], &[]);
        calamity_release_sound(c, secondary);
    }
}

/// `ReleaseSound` and `ReleaseSecondarySound`: the sound released without stopping it.
fn calamity_release_sound(c: P, secondary: bool) {
    let node = *sound_slot(c, secondary) as P;
    if node != 0 {
        crate::gamecpp::gameops_direct::node_dereference(node, &[], &[]);
    }
    *sound_slot(c, secondary) = core::ptr::null_mut();
}

/// `Reset`: no class, target or caster (both released), the sounds released, the effect generations and handle
/// zeroed, the numbers a new calamity's (ee_tech calamity_record.rs reset).
fn calamity_reset(session: &dyn ee_sim::world::game_hooks::GameWorld, c: P) {
    super::records::cal_links(c).mClass = core::ptr::null_mut();
    if target(c) != 0 {
        super::unit_dereference(session, target(c));
        super::records::cal_links(c).mTargetUnit = core::ptr::null_mut();
    }
    if caster(c) != 0 {
        super::unit_dereference(session, caster(c));
        super::records::cal_links(c).mCasterUnit = core::ptr::null_mut();
    }
    for g in super::records::cal_tail(c).mEffectGeneration.iter_mut().take(6) {
        *g = 0;
    }
    calamity_release_sound(c, false);
    calamity_release_sound(c, true);
    *effect_handle(c) = 0;
    ee_sim::tech::calamity_record::reset(cal(c));
}

/// The C `%6.6f` (width 6, precision 6).
fn f6(x: f32) -> String {
    format!("{:6.6}", x as f64)
}

/// `DumpOutOfSynch`: the calamity's state in the out-of-sync dump.
pub fn calamity_dump(c: P, file: P) {
    let f = *cal(c);
    let at = target_location(c);
    let tile = super::records::cal_tile(c);
    let class_enum = klass(class_of(c)).mClassEnum;
    let d = "OUT OF SYNCH DUMP:  Calamity";
    let b = |v: bool| (v == true) as i32;
    let mut s = format!("\n{d} Class is {class_enum}\n");
    s += &format!("{d} Target Location X: {}\n", f6(at.x));
    s += &format!("{d} Target Location Y: {}\n", f6(at.y));
    s += &format!("{d} Target Location Z: {}\n", f6(at.z));
    s += &format!("{d} Tile Int PlaceHolder1 X: {}\n", tile[0] as i32);
    s += &format!("{d} Tile Int PlaceHolder1 Y: {}\n", tile[1] as i32);
    s += &format!("{d} Integer PlaceHolder1 {}\n", f.mIntPlaceHolder1);
    s += &format!("{d} Integer PlaceHolder2 {}\n", f.mIntPlaceHolder2);
    s += &format!("{d} Target Unit ID #{:08x}\n", f.mTargetUnitID);
    s += &format!("{d} Caster Unit ID #{:08x}\n", f.mOriginatingUnitID);
    s += &format!("{d} Player Number {}\n", f.mPlayerNumber as i32);
    s += &format!("{d} Bool PlaceHolder 1 has a value of {}\n", b(f.mBoolPlaceHolder1));
    s += &format!("{d} Bool PlaceHolder 2 has a value of {}\n", b(f.mBoolPlaceHolder2));
    s += &format!("{d} Bool Initialized has a value of {}\n", b(f.mInitialized));
    s += &format!("{d} Bool HasTargetLocation has a value of {}\n", b(f.mHasTargetLocation));
    s += &format!("{d} Bool HasTargetUnit has a value of {}\n", b(f.mHasTargetUnit));
    s += &format!("{d} Float PlaceHolder 1 is {}\n", f6(f.mFloatPlaceHolder1));
    s += &format!("{d} Float PlaceHolder 2 is {}\n", f6(f.mFloatPlaceHolder2));
    s += &format!("{d} Height is {}\n", f6(f.mHeight));
    s += &format!("{d} Discrete Update Time is {}\n", f6(f.mDiscreteUpdateTime));
    s += &format!("{d} Time Elapsed Since Last Update is {}\n", f6(f.mTimeElapsedSinceLastUpdate));
    puts(file, &s);
}

/// `PlaySound`: the class's.
pub fn calamity_play_sound(c: P) {
    if class_of(c) != 0 {
        calamity_class_play_sound(class_of(c), c);
    }
}

/// `SetCasterUnit` (`target` false) and `SetTargetUnit`: the reference and the unit's id moved to it (-1 when
/// cleared); a target also sets whether the calamity has one.
pub fn calamity_set_unit(session: &dyn ee_sim::world::game_hooks::GameWorld, c: P, u: P, is_target: bool) {
    let slot = |c: P| {
        let l = super::records::cal_links(c);
        if is_target {
            &mut l.mTargetUnit
        } else {
            &mut l.mCasterUnit
        }
    };
    let old = *slot(c) as P;
    if old != 0 {
        super::unit_dereference(session, old);
        if is_target {
            cal(c).mTargetUnitID = !0;
        } else {
            cal(c).mOriginatingUnitID = !0;
        }
    }
    *slot(c) = u as *mut _;
    if u != 0 {
        super::unit_reference(session, u);
        let id = session.inspect(|w| w.units().get_by_handle(u as u64).expect("referenced calamity unit").rts.mUnitID);
        if is_target {
            cal(c).mTargetUnitID = id;
        } else {
            cal(c).mOriginatingUnitID = id;
        }
    }
    if is_target {
        cal(c).mHasTargetUnit = target(c) != 0;
    }
}

/// `SetSound` (`secondary` false) and `SetSecondarySound`: the current one stopped, the new one kept referenced.
pub fn calamity_set_sound(c: P, node: P, secondary: bool) {
    calamity_stop_sound(c, secondary);
    *sound_slot(c, secondary) = node as *mut _;
    if node != 0 {
        crate::gamecpp::gameops_direct::node_reference(node, &[], &[]);
    }
}

// ---- the world's contagion manager

/// `CreateContagionHelper(functor, calamity, target)`: the new id.
pub fn contagion_create(owner: &dyn ee_sim::world::game_hooks::GameWorld, functor: P, c: P, target: P) -> i32 {
    ee_sim::tech::contagion_store::create(
        owner,
        &mut crate::gamecpp::calamity_io::GameContagion(owner),
        ee_sim::tech::contagion_store::InfectionSource { functor: functor as u64, calamity: c as u64 },
        target as u64,
    )
}

// ---- EECalamityManager

use ee_sim::tech::calamity_record::{Calamities, CalamityStart, Destination};
use std::sync::Arc;

fn active_push(index: &Calamities, c: P) {
    index.add_active(c, klass(class_of(c)).mClassEnum);
}

/// Unique owner of the boxed record at its stable legacy address. Simulation
/// reads use its ClassSnapshot rather than borrowing the native allocation.
#[derive(Debug)]
struct GameClass {
    handle: P,
    table: Arc<ee_sim::world::graphic_effects::GraphicEffects>,
}

impl GameClass {
    fn load(data: &EeCalamityData, table: Arc<ee_sim::world::graphic_effects::GraphicEffects>) -> Self {
        let handle = Box::into_raw(Box::<EeCalamityClassFields>::default()) as P;
        calamity_class_initialize(&table, handle, data);
        Self { handle, table }
    }
}

impl Drop for GameClass {
    fn drop(&mut self) {
        release_class_media(&self.table, self.handle);
        // SAFETY: GameClass::load allocates this record once. Only this owner frees it.
        drop(super::take_boxed::<EeCalamityClassFields>(self.handle));
    }
}

/// `GetCalamityClass`: the class of the enum, NULL out of range.
pub fn ee_gamecpp_calamity_class_of(index: &Calamities, class_enum: u32) -> *mut c_void {
    index.class(cc::ClassKey::Index(class_enum)).map_or(std::ptr::null_mut(), |row| row.handle as *mut c_void)
}

pub fn calamity_class_fields(index: &Calamities, kl: u64) -> Option<EeCalamityClassFields> {
    let row = index.class(cc::ClassKey::Handle(kl))?;
    Some(*klass(row.handle as P))
}

/// A new calamity of the class cast by the caster (referenced), at the location, Reset (the bases' CreateCalamity:
/// 0xae578, 0xb6f21, 0xb70cc).
fn new_calamity(
    owner: &crate::sim_world::WorldCell,
    kl: P,
    caster_unit: P,
    at: Option<Ge3DPoint>,
    target_unit: P,
) -> P {
    let c = blank_calamity();
    super::records::cal_links(c).mClass = kl as *mut _;
    calamity_set_unit(owner, c, caster_unit, false);
    let player = caster_player(owner, caster_unit);
    load_class_media(owner, class_of(c), player, true);
    if target_unit != 0 {
        calamity_set_unit(owner, c, target_unit, true);
        let (x, y) = super::records::with_unit_in(owner, target_unit, |unit| (unit.rts.mTileX, unit.rts.mTileY));
        super::records::cal_links(c).mTargetLocation = Ge3DPoint::new(x as f32, y as f32, 0.0);
    } else if let Some(at) = at {
        super::records::cal_links(c).mTargetLocation = at;
    }
    calamity_class_reset(owner, kl, c);
    c
}

/// `DestroyCalamities`: every active calamity stopped (CALT) and deleted (asserting that all were).
pub fn calamity_destroy_all(owner: &crate::sim_world::WorldCell, env: &ee_sim::world::environment::Environment) {
    let index = &env.calamities;
    let n = index.active_count();
    for i in 0..n {
        let c = index.active_handle(i).expect("active calamity");
        cap::ee_gamecpp_capture_calamity_start(owner, env, class_of(c) as *mut c_void, c as *mut c_void, true);
        // CALT (TEST ONLY): Stop
    }
    // DeleteVectorContents: each deleted, the list emptied (its storage freed: a std::vector's clear kept it)
    let list = index.active_handles();
    for &c in &list {
        calamity_delete(owner, c);
    }
    index.clear_active();
    crate::gamecpp::gameops_direct::verify(0, &[(list.len() == n) as i64, 77], &[]);
}

/// `LoadCalamityClasses`: the class records read, each record's class (when its kind has one) created and
/// initialized; the record count's read result.
pub fn calamity_load_classes(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    file: P,
) -> i32 {
    assert!(std::ptr::eq(owner.shared().environment.as_ref(), env));
    if !env.calamities.loaded() {
        owner.calamity_classes.install(&env.calamities, Vec::new());
    }
    let mut count: u32 = 0;
    crate::gamecpp::gameops_direct::file_open_read(file, &[], &[]);
    let mut result = crate::gamecpp::gameops_direct::file_read_u_long(file, &[ptr(&mut count)], &[]) as i32;
    if result == 0 {
        let mut rows = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let mut read: u32 = 0;
            let mut bytes = [0; std::mem::size_of::<EeCalamityData>()];
            result = super::db_text::file_read(file, &mut bytes, &mut read) as i32;
            let data = EeCalamityData::from_db_bytes(&bytes);
            // the class of the record's kind (none for kinds 1, 2, 5, 6, 11, 12, unknown ones or a negative id)
            let supported = data.mID >= 0 && cc::target_kind(data.mClassEnum) != cc::EE_CALAMITY_TARGET_NONE;
            rows.push(supported.then(|| GameClass::load(&data, Arc::clone(env.graphic_effects()))));
        }
        owner.calamity_classes.install(&env.calamities, rows);
    }
    crate::gamecpp::gameops_direct::file_close(file, &[], &[]);
    result
}

/// The session owns the native allocations. Publish numeric descriptors under
/// the same lock used to retrieve their handles, then release retired classes
/// in database order without holding a lock across media callbacks.
#[derive(Default)]
pub(crate) struct ClassResources(std::sync::Mutex<Vec<Option<GameClass>>>);

impl ClassResources {
    fn install(&self, db: &Calamities, rows: Vec<Option<GameClass>>) {
        let snapshots = rows
            .iter()
            .map(|row| row.as_ref().map(|class| cc::ClassSnapshot::read(class.handle as u64, klass(class.handle))))
            .collect();
        let old = {
            let mut resources = self.0.lock().unwrap();
            db.replace_classes(snapshots);
            std::mem::replace(&mut *resources, rows)
        };
        for class in old {
            drop(class);
        }
    }

    fn unload(&self, db: &Calamities) -> u32 {
        let old = {
            let mut resources = self.0.lock().unwrap();
            let n = db.unload();
            assert_eq!(n as usize, resources.len());
            std::mem::take(&mut *resources)
        };
        let count = old.len() as u32;
        for class in old {
            drop(class);
        }
        count
    }
}

/// The output pins its class table through Start, including nested effects.
/// No arena or resource lock spans the game calls.
pub(crate) fn start_cast(owner: &crate::sim_world::WorldCell, start: CalamityStart) {
    let shared = owner.shared();
    let env = &shared.environment;
    if let Some((row, handle, request)) = start.request(&env.calamities) {
        let class =
            owner.calamity_classes.0.lock().unwrap()[row as usize].as_ref().expect("leased calamity class").handle;
        assert_eq!(class as u64, handle);
        let (caster, at, target) = owner.inspect(std::panic::Location::caller(), |world| {
            let unit = |id| world.units().handle_of(id).expect("synchronous calamity unit") as P;
            let caster = request.caster.map_or(0, unit);
            let (at, target) = match request.target {
                Destination::Global => (None, 0),
                Destination::Location(point) => (Some(point), 0),
                Destination::Unit(id) => (None, unit(id)),
            };
            (caster, at, target)
        });
        let c = new_calamity(owner, class, caster, at, target);
        cal(c).mPlayerNumber = request.player;
        calamity_add(owner, env, c);
    }
    start.finish(&env.calamities);
}

/// `DumpOutOfSynch`: every active calamity in the out-of-sync dump.
pub fn calamity_dump_all(index: &Calamities, file: P) {
    puts(file, "OUT OF SYNCH DUMP:  ************************** CALAMITY MANAGER DUMP **************************\n\n");
    for handle in index.active_handles() {
        calamity_dump(handle, file);
    }
}

/// `GetOutOfSynchChecksum`: the sum of the active calamities' (a long, wrapping).
pub fn calamity_checksum_all(index: &Calamities) -> i32 {
    let mut sum: i32 = 0;
    for handle in index.active_handles() {
        sum = sum.wrapping_add(ee_gamecpp_calamity_checksum(handle as *mut c_void));
    }
    sum
}

/// `EECalamity::GetOutOfSynchChecksum` (ee_tech calamity_record.rs checksum).
pub fn ee_gamecpp_calamity_checksum(c: *mut c_void) -> i32 {
    let c = c as P;
    let at = target_location(c);
    let tile = super::records::cal_tile(c);
    ee_sim::tech::calamity_record::checksum(cal(c), [at.x, at.y, at.z], tile)
}

/// `Restore`: the loaded calamities (`list`, the calamity chunk's; nulls skipped) replace the active ones; saves
/// before 0.30 drop kinds 7, 8 and 10 (not deleted).
pub fn calamity_restore(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    major: u32,
    minor: u32,
    list: &[P],
) {
    let index = &env.calamities;
    calamity_destroy_all(owner, env);
    for &c in list {
        if c != 0 {
            let e = klass(class_of(c)).mClassEnum;
            if (e != 7 && e != 8 && e != 10) || major != 0 || minor >= 30 {
                active_push(index, c);
            }
        }
    }
}

/// `AddCalamity`: the calamity started (CALT, CALS) and kept active, or deleted when it does not start (CALK on
/// its start).
fn calamity_add(owner: &crate::sim_world::WorldCell, env: &ee_sim::world::environment::Environment, c: P) {
    let index = &env.calamities;
    let started =
        cap::ee_gamecpp_capture_calamity_start(owner, env, class_of(c) as *mut c_void, c as *mut c_void, false); // CALT (TEST ONLY): Start
    if index.recording.active() {
        // TEST ONLY (ee/EETechCapture.h)
        let mut r = cap::Record::default();
        r.i32(klass(class_of(c)).mClassEnum as i32);
        r.u32(cal(c).mPlayerNumber as u32);
        r.f32(cal(c).mTimeAlive);
        r.u32(started as u32);
        r.commit_to(&index.recording, u32::from_le_bytes(*b"CALS"));
    }
    if started {
        active_push(index, c);
        cap::ee_gamecpp_capture_calamity_save(owner, index, c as *mut c_void, (index.active_count() as i64 - 1) as u32);
    // CALK (TEST ONLY): each calamity at its start
    } else {
        calamity_delete(owner, c); // releases its caster/target references and the media its ctor loaded
    }
}

/// `DestroyCalamityClasses`: the active calamities destroyed, every class deleted (asserting that all were).
pub fn calamity_destroy_classes(owner: &crate::sim_world::WorldCell, env: &ee_sim::world::environment::Environment) {
    assert!(std::ptr::eq(owner.shared().environment.as_ref(), env));
    let index = &env.calamities;
    let n = index.class_count();
    calamity_destroy_all(owner, env);
    let released = owner.calamity_classes.unload(index);
    crate::gamecpp::gameops_direct::verify(0, &[(released == n) as i64, 690], &[]);
}

/// `Update`: every player's earthquake-shaken flag cleared, each active calamity updated (CALW, CALU, CALK) and the
/// ones that report 7 (done) stopped (CALT) and deleted.
pub fn calamity_update_all(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    elapsed: f32,
) {
    let index = &env.calamities;
    let world = crate::gamecpp::gameops_direct::world_addr(0, &[], &[]) as usize;
    // SAFETY: the world's mNumPlayers
    let n = crate::gamecpp::records::world_rts(world).mNumPlayers;
    for i in 1..n {
        let pl = crate::gamecpp::records::world_player(world, i as usize);
        // SAFETY: the live player's record
        crate::gamecpp::records::pl_fields_mut(pl).mEarthquakeShaken = false;
    }
    let mut i = 0;
    while let Some(c) = index.active_handle(i) {
        let before = cal(c).mTimeAlive;
        let update =
            cap::ee_gamecpp_capture_calamity_update(owner, env, class_of(c) as *mut c_void, c as *mut c_void, elapsed); // CALW (TEST ONLY)
        if index.recording.active() {
            // TEST ONLY (ee/EETechCapture.h)
            let mut r = cap::Record::default();
            r.i32(klass(class_of(c)).mClassEnum as i32);
            r.u32(cal(c).mPlayerNumber as u32);
            r.f32(before);
            r.f32(elapsed);
            r.f32(cal(c).mTimeAlive);
            r.f32(klass(class_of(c)).mLifeTime);
            r.i32(update as i32);
            r.commit_to(&index.recording, u32::from_le_bytes(*b"CALU"));
        }
        cap::ee_gamecpp_capture_calamity_aged(owner, index, c as *mut c_void, i as u32, before); // CALK (TEST ONLY)
        if update == 7 {
            let c = index.active_handle(i).expect("active calamity");
            cap::ee_gamecpp_capture_calamity_start(owner, env, class_of(c) as *mut c_void, c as *mut c_void, true); // CALT (TEST ONLY): Stop
            calamity_delete(owner, c);
            index.remove_active(i);
        } else {
            i += 1;
        }
    }
}

/// `EECreateCalamityUnit`: a unit of the class at the transformation for the player (-1: the calamity's); NULL if
/// the class does not exist.
/// (was the C++ function's body, called back through EEGameOps.cpp's `CalCreateUnit`)
pub(crate) fn create_unit(
    owner: &crate::sim_world::WorldCell,
    c: P,
    unit_class_index: i32,
    t: [[f32; 4]; 4],
    player: i32,
) -> P {
    let mut number = cal(c).mPlayerNumber as i32;
    if player != -1 {
        number = player;
    }
    let class = super::records::uc_at_in(owner, unit_class_index as usize);
    if class == 0 {
        return 0;
    }
    ee_sim::units::uck_dispatch::game::create_unit_at(owner, class as u64, 0, Some(t), number as i64, 0) as usize
}

// ---- EECalamityClass

/// `gUnitPicker.PickUnit(gMouse->mPosition, 0)`: the unit under the mouse, referenced (0 if none).
#[cfg(not(test))]
fn pick_unit_at_mouse(owner: &crate::sim_world::WorldCell) -> P {
    let position = ee_render::gfx::input_views::mouse_position().unwrap_or_default();
    super::picker::pick_default_at(owner, [position.x, position.y], 0, true)
}

/// The tests have no C++ objects: a call is a bug of the test.
#[cfg(test)]
fn pick_unit_at_mouse(_: &crate::sim_world::WorldCell) -> P {
    panic!("no C++ picker in the tests")
}

/// `GetDefaultTarget`: a unit class's: the id of the unit under the mouse, -1 if none; -1 for the others.
pub fn ee_gamecpp_calamity_class_default_target(session: &crate::sim_world::WorldCell, kl: *mut c_void) -> i32 {
    let kl = kl as P;
    let mut id: i32 = -1;
    if cc::ee_calamity_class_target_kind(klass(kl).mClassEnum as i32) != cc::EE_CALAMITY_TARGET_UNIT {
        return id;
    }
    let u = pick_unit_at_mouse(session);
    if u != 0 {
        id = super::records::with_unit_in(session, u, |unit| unit.rts.mUnitID as i32);
        super::unit_dereference(session, u);
    }
    id
}

pub fn load_class_media(owner: &dyn ee_sim::world::game_hooks::GameWorld, kl: P, player: P, on_demand: bool) {
    use cc::ClassAsset::*;
    for asset in cc::ClassSnapshot::read(kl as u64, klass(kl)).assets() {
        match asset {
            Effect(effect) => crate::preload_media::effect_load(effect as P, on_demand),
            Sound(sound) => {
                super::media_load(sound as P, true);
            }
            Unit(index) => {
                if on_demand {
                    owner.update(|world| {
                        ee_sim::units::player_rest::media_check(world, player as u64, index as i32, false)
                    });
                }
                crate::preload::set_unit_class_media(owner, player, i64::from(index));
            }
            Buttons(index) => {
                super::player_class_media(
                    owner,
                    player,
                    index,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS,
                );
            }
        }
    }
}

fn unload_class_media(owner: &dyn ee_sim::world::game_hooks::GameWorld, kl: P, player: P) {
    use cc::ClassAsset::*;
    for asset in cc::ClassSnapshot::read(kl as u64, klass(kl)).assets() {
        match asset {
            Effect(effect) => crate::preload_media::effect_unload(effect as P),
            Sound(sound) => {
                super::media_load(sound as P, false);
            }
            Unit(index) => {
                super::player_class_media(
                    owner,
                    player,
                    index,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                );
            }
            Buttons(index) => {
                super::player_class_media(
                    owner,
                    player,
                    index,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD_BUTTONS,
                );
            }
        }
    }
}

fn release_class_media(table: &ee_sim::world::graphic_effects::GraphicEffects, kl: P) {
    for resource in cc::ClassSnapshot::read(kl as u64, klass(kl)).releases() {
        match resource {
            cc::Release::Effect(effect) => {
                table.release(effect as P);
            }
            cc::Release::Sample(sound) => {
                crate::gamecpp::gameops_direct::sound_unload_sample(sound as P, &[], &[]);
            }
            cc::Release::Functor => {
                functor_delete(table, klass(kl).mFunctor as P);
                klass(kl).mFunctor = std::ptr::null_mut();
            }
        }
    }
}

/// `GetMedia`: the class's effects (whether set, duration, size, delay) and sounds for the Rust tables.
fn media(table: &ee_sim::world::graphic_effects::GraphicEffects, kl: P) -> EeCalamityClassMedia {
    let mut m = EeCalamityClassMedia::default();
    for (i, &e) in effects(kl).iter().enumerate() {
        if e == 0 {
            continue;
        }
        m.present |= cc::EE_CALAMITY_MEDIA_EFFECT1 << i;
        let fields = table.read(e, |r| r.fields).unwrap_or_default();
        m.duration[i] = fields.mDuration as u32;
        m.size[i] = fields.mSize;
        m.time1[i] = fields.mTime1 as u32;
    }
    if klass(kl).mSound as P != 0 {
        m.present |= cc::EE_CALAMITY_MEDIA_SOUND;
    }
    if klass(kl).mSecondarySound as P != 0 {
        m.present |= cc::EE_CALAMITY_MEDIA_SECONDARY_SOUND;
    }
    m
}

/// `Initialize`: the common fields, the class's effects and sounds fetched as it fetched them, its numbers, its
/// contagion functor (ee_tech calamity_class.rs).
fn calamity_class_initialize(table: &ee_sim::world::graphic_effects::GraphicEffects, kl: P, data: &EeCalamityData) {
    let d = *data;
    cc::initialize_base(klass(kl), &d);
    let ids = [
        d.mGraphicEffectID1,
        d.mGraphicEffectID2,
        d.mGraphicEffectID3,
        d.mGraphicEffectID4,
        d.mSoundID,
        d.mSecondarySoundID,
    ];
    for (i, &id) in ids.iter().enumerate() {
        if !cc::get_mode(d.mClassEnum, i).accepts(id) {
            continue;
        }
        if i < 4 {
            let e = table.get(id as u32);
            let k = klass(kl);
            *[&mut k.mGraphicEffect1, &mut k.mGraphicEffect2, &mut k.mGraphicEffect3, &mut k.mGraphicEffect4][i] =
                e as *mut _;
            if e != 0 {
                table.retain(e);
            }
        } else if i == 4 {
            klass(kl).mSound =
                crate::gamecpp::gameops_direct::sound_object_get(0, &[id as i64], &[]) as usize as *mut _;
        } else {
            klass(kl).mSecondarySound =
                crate::gamecpp::gameops_direct::sound_object_get(0, &[id as i64], &[]) as usize as *mut _;
        }
    }
    let m = media(table, kl);
    cc::fill(klass(kl), &d, &m);
    let kind = cc::ee_calamity_class_functor_kind(d.mClassEnum);
    if kind != cc::EE_CALAMITY_FUNCTOR_NONE {
        klass(kl).mFunctor = functor_new(table, kl, kind) as *mut _;
    }
}

/// Build the class parameters and sounds for this phase.
pub fn run_class(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    kl: P,
    c: P,
    phase: cc::Phase,
) -> i32 {
    let table = env.graphic_effects();
    let mut m = media(table, kl);
    if matches!(phase, cc::Phase::Update { .. }) {
        let variant = options_variant();
        m.quake_damage_factor = crate::gamecpp::gameops_direct::variant_quake_factor_f(0, &[variant], &[]) as f32;
    }
    let run = cc::run(klass(kl), &m, phase);
    if !run.runs {
        return 0;
    }
    let sound = if run.sounds & cc::EE_CALAMITY_RUN_SOUND != 0 { klass(kl).mSound as P } else { 0 };
    let secondary =
        if run.sounds & cc::EE_CALAMITY_RUN_SECONDARY_SOUND != 0 { klass(kl).mSecondarySound as P } else { 0 };
    super::calamity_io::class_run(owner, env, phase, kl, c, &run.params, [sound, secondary])
}

/// The world's game variant (`mGameOptions.mVariant`).
fn options_variant() -> i64 {
    let world = crate::gamecpp::gameops_direct::world_addr(0, &[], &[]) as usize;
    crate::gamecpp::records::world_options_mut(world).mVariant as i64
}

/// `Reset` of a new calamity: its placeholders (ee_tech calamity_class.rs reset), the time warp's target tile, the
/// fire's and the plague's contagion helper on the target.
fn calamity_class_reset(owner: &dyn ee_sim::world::game_hooks::GameWorld, kl: P, c: P) {
    let mut r = EeCalamityReset::default();
    let t = target(c);
    r.has_target = t != 0;
    if r.has_target && complex(t) != 0 {
        let cx = complex(t);
        r.target_tile_x = rts(cx).mTileX;
        r.target_tile_y = rts(cx).mTileY;
        r.target_hit_points = uf(cx).mHitPoints;
    }
    let f = *cal(c);
    r.bool1 = f.mBoolPlaceHolder1;
    r.bool2 = f.mBoolPlaceHolder2;
    r.float1 = f.mFloatPlaceHolder1;
    r.int1 = f.mIntPlaceHolder1;
    r.int2 = f.mIntPlaceHolder2;
    let tile = super::records::cal_tile(c);
    r.tile_x = tile[0] as i32;
    r.tile_y = tile[1] as i32;
    cc::reset(klass(kl).mClassEnum, &mut r);
    let f = cal(c);
    f.mBoolPlaceHolder1 = r.bool1;
    f.mBoolPlaceHolder2 = r.bool2;
    f.mFloatPlaceHolder1 = r.float1;
    f.mIntPlaceHolder1 = r.int1;
    f.mIntPlaceHolder2 = r.int2;
    super::records::cal_tail(c).mTilePlaceHolder1 =
        ee_sim::tech::calamity_record::EeCalamityTile { mX: r.tile_x as u32, mY: r.tile_y as u32 };
    if r.create_helper {
        let id = contagion_create(owner, klass(kl).mFunctor as P, c, t);
        cal(c).mIntPlaceHolder1 = id as i32;
    }
}

/// The Windows `max(a, b)`: `(a > b) ? a : b`.
fn wmax(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

/// `UpdateSound`: the calamity's main or secondary sound for its target location with the falloff; a volume other
/// than -1 replaces the computed one (clamped to 0..1).
pub fn calamity_class_update_sound(c: P, sound: P, volume: f32, _falloff: f32, primary: bool) {
    let at = target_location(c);
    let node = *sound_slot(c, !primary) as P;
    if node == 0 {
        return;
    }
    let base = crate::gamecpp::gameops_direct::so_volume_f(sound, &[], &[]) as f32;
    let out = super::compute_sound(base, [at.x, at.y, at.z]);
    let (mut vol, pan, pitch) = (out[0], out[1], out[2]);
    if volume != -1.0 {
        vol = if 1.0 < volume { 1.0 } else { wmax(0.0, volume) };
    }
    crate::gamecpp::gameops_direct::so_set_params(node, &[], &[vol, pan, pitch]);
}

/// `PlaySound`: the earthquake's, hurricane's and volcano's looping main sound, the meteor storm's once at the
/// target (ee_tech calamity_class.rs sound_mode); nothing for the others.
pub fn calamity_class_play_sound(kl: P, c: P) {
    let mode = cc::sound_mode(klass(kl).mClassEnum as i32);
    let sound = klass(kl).mSound as P;
    if mode == cc::Playback::Node {
        let node = crate::gamecpp::gameops_direct::so_play_node(
            sound,
            &[],
            &[crate::gamecpp::gameops_direct::so_volume_f(sound, &[], &[]) as f32, 0.0, 1.0],
        ) as P;
        calamity_set_sound(c, node, false);
        let n = super::records::cal_links(c).mSound as P;
        if n != 0 {
            crate::gamecpp::gameops_direct::node_dereference(n, &[], &[]);
        }
    } else if mode == cc::Playback::AtTarget {
        let at = target_location(c);
        let (mut vol, mut pan, mut pitch) = (0f32, 0f32, 0f32);
        crate::gamecpp::gameops_direct::so_calamity_params(
            0,
            &[cptr(&at), ptr(&mut vol), ptr(&mut pan), ptr(&mut pitch)],
            &[crate::gamecpp::gameops_direct::so_volume_f(sound, &[], &[]) as f32],
        );
        crate::gamecpp::gameops_direct::so_play_once(sound, &[], &[vol, pan, pitch]);
    }
}

/// `EEContagionFunctor::CanInfect(unit)` (every kind's `CanInfectType`, the ICF-shared 0xb6c4d): the unit's class's
/// type is in the functor's unit set.
pub(crate) fn functor_can_infect(owner: &dyn ee_sim::world::game_hooks::GameWorld, functor: P, unit: P) -> bool {
    fobj(functor).can_infect(owner, unit as u64)
}

// ---- the contagion functors

/// `new EEContagionFunctor(class, kind)`: the numbers from the class's record (ee_tech contagion_functor.rs init), the
/// effects each kind kept.
fn functor_new(table: &ee_sim::world::graphic_effects::GraphicEffects, kl: P, kind: u32) -> P {
    let functor = ContagionFunctor::new(klass(kl), kind);
    if kind == cc::EE_CALAMITY_FUNCTOR_FIRE {
        table.retain(functor.effects[0]);
    }
    Box::into_raw(Box::new(functor)) as P
}

/// `delete functor` (none when NULL): the fire's burning effect released.
fn functor_delete(table: &ee_sim::world::graphic_effects::GraphicEffects, fu: P) {
    if fu == 0 {
        return;
    }
    if functor(fu).mKind == cc::EE_CALAMITY_FUNCTOR_FIRE {
        table.release(functor_effect(fu, 0));
    }
    // SAFETY: made by `functor_new`, deleted once (the class's media list clears its pointer)
    drop(super::take_boxed::<ContagionFunctor>(fu));
}

/// `Update`: the whole discrete update periods elapsed on the calamity for this update's damage.
pub fn functor_update(fu: P, elapsed: f32, c: P) {
    fobj(fu).update(elapsed, cal(c));
}

fn cast(c: P) -> Cast {
    if c == 0 {
        return Cast::default();
    }
    Cast { caster: caster(c) as u64, player: cal(c).mPlayerNumber, target: target_location(c) }
}

pub fn functor_infect(owner: &dyn ee_sim::world::game_hooks::GameWorld, fu: P, u: P, c: P) {
    (*fobj(fu)).infect(owner, u as u64, cast(c));
}

pub fn functor_cure(owner: &dyn ee_sim::world::game_hooks::GameWorld, fu: P, u: P, _c: P) {
    (*fobj(fu)).cure(owner, u as u64);
}

pub fn functor_apply(owner: &dyn ee_sim::world::game_hooks::GameWorld, fu: P, u: P, _elapsed: f32, c: P) {
    (*fobj(fu)).apply(owner, u as u64, cast(c));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolated_owners_release_only_their_own_classes() {
        let first = crate::sim_world::WorldCell::isolated();
        let second = crate::sim_world::WorldCell::isolated();
        let install = |owner: &crate::sim_world::WorldCell| {
            let shared = owner.shared();
            let env = &shared.environment;
            let handle = Box::into_raw(Box::<EeCalamityClassFields>::default()) as P;
            let row = GameClass { handle, table: env.graphic_effects().clone() };
            owner.calamity_classes.install(&env.calamities, vec![None, Some(row)]);
            handle
        };
        let a = install(&first);
        let b = install(&second);
        assert_ne!(a, b);
        let first_db = first.shared().environment.calamities.clone();
        let second_db = second.shared().environment.calamities.clone();
        assert_eq!(first_db.class_index(a as u64), Some(1));
        assert_eq!(first.calamity_classes.unload(&first_db), 2);
        assert!(!first_db.loaded());
        assert_eq!(second_db.class_index(b as u64), Some(1));
        assert_eq!(second.calamity_classes.unload(&second_db), 2);
    }

    #[test]
    fn the_dump_formats_are_the_c_library_s() {
        assert_eq!(f6(1.5), "1.500000");
        assert_eq!(f6(-0.25), "-0.250000");
        assert_eq!(f6(12345.0), "12345.000000");
        assert_eq!(format!("{:08x}", 0x2a_u32), "0000002a");
        assert!(is_none32(!0));
        assert!(!is_none32(5));
        assert_eq!(wmax(f32::NAN, 0.0), 0.0);
    }

    #[test]
    fn the_capture_tags_are_little_endian_fourccs() {
        assert_eq!(u32::from_le_bytes(*b"CALS"), 0x534c4143);
        assert_eq!(u32::from_le_bytes(*b"CONT"), 0x544e4f43);
    }
}
