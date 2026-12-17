//! The calamity objects' own bodies (game core lane, round 7): EECalamity (its construction, release, reset, sounds,
//! units and out-of-sync dump; EECalamity.cpp 0xacb75..0xadcd9), EECalamityManager (the classes' load, the casts'
//! creation, the active list's start, update and stop; EECalamityManager.cpp 0xadf97..0xaebb7), EECalamityClass
//! (media lists, initialization, run parameters, reset, audio and cast tests).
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
use ee_sim::tech::calamity_class::{self as cc, EeCalamityClassFields, EeCalamityClassMedia, EeCalamityData};
use ee_sim::tech::calamity_record::EeCalamityFields;
use ee_sim::tech::contagion_functor::{Cast, ContagionFunctor, EeContagionFunctorFields};

use super::P;
use crate::gamecpp::calamity_capture as cap;

// ---- the records

pub(super) fn cal<'a>(c: P) -> &'a mut EeCalamityFields {
    // SAFETY: a live calamity's record, used before the next C++ call
    crate::gamecpp::records::cal_mut(c)
}

fn klass<'a>(kl: P) -> &'a mut EeCalamityClassFields {
    // SAFETY: a live class's record, as cal
    super::records::kl_mut(kl)
}

pub(super) fn fobj<'a>(fu: P) -> &'a mut ContagionFunctor {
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

fn target(c: P) -> P {
    super::records::cal_links(c).mTargetUnit
}

fn caster(c: P) -> P {
    super::records::cal_links(c).mCasterUnit
}

/// The calamity's sound node member (`mSecondarySound` or `mSound`).
fn sound_slot<'a>(c: P, secondary: bool) -> &'a mut P {
    let l = super::records::cal_links(c);
    if secondary {
        &mut l.mSecondarySound
    } else {
        &mut l.mSound
    }
}

fn class_of(c: P) -> P {
    super::records::cal_links(c).mClass
}

fn target_location(c: P) -> Ge3DPoint {
    super::records::cal_links(c).mTargetLocation
}

fn effects(kl: P) -> [P; 4] {
    [
        klass(kl).mGraphicEffect1 as P,
        klass(kl).mGraphicEffect2 as P,
        klass(kl).mGraphicEffect3 as P,
        klass(kl).mGraphicEffect4 as P,
    ]
}

/// A file's text (the out-of-sync dumps).
fn puts(file: ee_base::fs::FileHandle, text: &str) {
    crate::gamecpp::write_dump_text(file, text);
}

// ---- EECalamity

/// Allocate a blank calamity for deserialization, without loading class assets.
pub fn blank_calamity() -> P {
    ee_sim::world::heads::CalamityHead::empty().publish()
}

/// `delete calamity`: the destructor's body, the object freed (Vecs dropped automatically).
pub fn calamity_delete(session: &dyn ee_sim::world::game_hooks::GameWorld, c: P) {
    if c == 0 {
        return;
    }
    use ee_sim::tech::calamity_record::{Destruction, Release};
    let mut destruction = Destruction::default();
    while let Some(step) = destruction.advance(cal(c), super::records::cal_links(c)) {
        match step {
            Release::StopSounds => stop_sounds(c),
            Release::Media { class, caster } => unload_cast_media(session, class, caster),
            Release::Unit(unit) => ee_sim::units::cu_fwd_view::release_unit_ref_in(session, unit),
            Release::ReleaseSounds => release_sounds(c),
        }
    }
    // Created by CalamityHead::publish or PreparedCast::publish, deleted once.
    drop(super::take_boxed::<ee_sim::world::heads::CalamityHead>(c));
}

fn stop_sounds(handle: P) {
    calamity_stop_sound(handle, false);
    calamity_stop_sound(handle, true);
}

fn release_sounds(handle: P) {
    calamity_release_sound(handle, false);
    calamity_release_sound(handle, true);
}

fn unload_cast_media(owner: &dyn ee_sim::world::game_hooks::GameWorld, class: P, caster: u64) {
    let player = owner.inspect(|world| ee_sim::tech::calamity_record::media_player(world, caster));
    unload_class_media(owner, class, player as P);
}

/// `StopSound` (`secondary` false) and `StopSecondarySound`: the sound stopped and released.
pub fn calamity_stop_sound(c: P, secondary: bool) {
    let node = *sound_slot(c, secondary);
    if node != 0 {
        crate::gamecpp::gameops_direct::sound_stop(node, &[0], &[]);
        calamity_release_sound(c, secondary);
    }
}

/// `ReleaseSound` and `ReleaseSecondarySound`: the sound released without stopping it.
fn calamity_release_sound(c: P, secondary: bool) {
    let node = *sound_slot(c, secondary);
    if node != 0 {
        crate::gamecpp::gameops_direct::node_dereference(node, &[], &[]);
    }
    *sound_slot(c, secondary) = 0;
}

/// The C `%6.6f` (width 6, precision 6).
fn f6(x: f32) -> String {
    format!("{:6.6}", x as f64)
}

/// `DumpOutOfSynch`: the calamity's state in the out-of-sync dump.
pub fn calamity_dump(c: P, file: ee_base::fs::FileHandle) {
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
pub fn calamity_play_sound(owner: &dyn ee_sim::world::game_hooks::GameWorld, c: P) {
    if class_of(c) != 0 {
        calamity_class_play_sound(owner, class_of(c), c);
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
    let old = *slot(c);
    if old != 0 {
        super::unit_dereference(session, old);
        if is_target {
            cal(c).mTargetUnitID = !0;
        } else {
            cal(c).mOriginatingUnitID = !0;
        }
    }
    *slot(c) = u;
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
    *sound_slot(c, secondary) = node;
    if node != 0 {
        crate::gamecpp::gameops_direct::node_reference(node, &[], &[]);
    }
}

// ---- the world's contagion manager

/// `CreateContagionHelper(functor, calamity, target)`: the new id.
pub fn contagion_create(owner: &dyn ee_sim::world::game_hooks::GameWorld, functor: P, c: P, target: P) -> i32 {
    ee_sim::tech::contagion_store::create(
        &mut crate::gamecpp::calamity_io::contagion(owner),
        ee_sim::tech::contagion_store::InfectionSource { functor: functor as u64, calamity: c as u64 },
        target as u64,
    )
}

// ---- EECalamityManager

use ee_sim::tech::calamity_record::{Calamities, CalamityStart};
use std::sync::Arc;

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

/// `DestroyCalamities`: every active calamity stopped (CALT) and deleted (asserting that all were).
pub fn calamity_destroy_all(owner: &crate::sim_world::WorldCell, env: &ee_sim::world::environment::Environment) {
    let index = &env.calamities;
    let n = index.active_count();
    for i in 0..n {
        if index.stop_order(owner, i) {
            continue;
        }
        let c = index.active_handle(i).expect("active calamity");
        cap::ee_gamecpp_capture_calamity_start(owner, env, class_of(c) as *mut c_void, c as *mut c_void, true);
        // CALT (TEST ONLY): Stop
    }
    // DeleteVectorContents: each deleted, the list emptied (its storage freed: a std::vector's clear kept it)
    let list = index.active_handles();
    for (slot, &c) in list.iter().enumerate() {
        if !index.release_order(owner, slot) {
            calamity_delete(owner, c);
        }
    }
    index.clear_active();
    if list.len() != n {
        crate::gamecpp::gameops_direct::verify(0, &[0, 77], &[]);
    }
}

/// `LoadCalamityClasses`: the class records read, each record's class (when its kind has one) created and
/// initialized; the record count's read result.
pub fn calamity_load_classes(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    file: ee_base::fs::FileHandle,
) -> i32 {
    assert!(std::ptr::eq(owner.shared().environment.as_ref(), env));
    if !env.calamities.loaded() {
        owner.calamity_classes.install(&env.calamities, Vec::new());
    }
    let mut count: u32 = 0;
    let _ = super::db_text::file_open_read(file);
    let mut result = crate::gamecpp::persistent::Pf(file).read_ulong(&mut count) as i32;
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
    let _ = super::db_text::file_close(file);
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

/// Native orders retain their class and record until each synchronous media
/// request returns. Only the game's presentation code owns the sound nodes.
pub(crate) fn present_order(owner: &crate::sim_world::WorldCell, request: ee_sim::tech::calamity_record::OrderMedia) {
    use ee_sim::tech::calamity_record::OrderMedia::*;
    match request {
        WarpSound { handle, departing } => {
            // Departure may fall back to the secondary sample, but always
            // keeps its node in the primary slot. Arrival uses slot two.
            let class = klass(class_of(handle));
            let primary = class.mSound as P;
            let sample = if departing && primary != 0 { primary } else { class.mSecondarySound as P };
            play_retained(handle, sample, [sample_volume(sample), 0., 1.], !departing);
        }
        UpdateWarpSounds { handle } => {
            let sound = klass(class_of(handle)).mSecondarySound as P;
            if sound != 0 {
                calamity_class_update_sound(owner, handle, sound, -1., true);
                calamity_class_update_sound(owner, handle, sound, -1., false);
            }
        }
        Load { class, player } => load_class_media(owner, class, player, true),
        PlayAtTarget { handle } => play_at_target(owner, handle, klass(class_of(handle)).mSound as P),
        StartSound { handle } => play_primary(handle, klass(class_of(handle)).mSound as P, None),
        StartAt { handle, at } => play_primary(handle, klass(class_of(handle)).mSound as P, Some((owner, at))),
        UpdateSound { handle, secondary } => {
            let class = klass(class_of(handle));
            let sound = (if secondary { class.mSecondarySound } else { class.mSound }) as P;
            if sound != 0 {
                // Morale uses the secondary sample's volume after the delay,
                // but both phases adjust the primary node.
                calamity_class_update_sound(owner, handle, sound, -1.0, true);
            }
        }
        StartSecondary { handle } => {
            let sound = klass(class_of(handle)).mSecondarySound as P;
            play_retained(handle, sound, [sample_volume(sound), 0.0, 1.0], true);
        }
        UpdateSecondary { handle } => {
            let sound = klass(class_of(handle)).mSecondarySound as P;
            if sound != 0 {
                calamity_class_update_sound(owner, handle, sound, -1.0, false);
            }
        }
        PlaySecondary { handle } => {
            let sound = klass(class_of(handle)).mSecondarySound as P;
            if sound != 0 {
                let volume = sample_volume(sound);
                super::gameops_direct::so_play(sound, &[], &[volume, 0.0, 1.0]);
            }
        }
        StopPrimary { handle } => calamity_stop_sound(handle, false),
        StopSounds { handle } => stop_sounds(handle),
        ReleaseSounds { handle } => release_sounds(handle),
        Unload { class, caster } => unload_cast_media(owner, class, caster),
    }
}

/// The output pins its class table through Start, including nested effects.
/// No arena or resource lock spans the game calls.
pub(crate) fn start_cast(owner: &crate::sim_world::WorldCell, start: CalamityStart) {
    let shared = owner.shared();
    let env = &shared.environment;
    if let Some(media) = owner.update(std::panic::Location::caller(), |w| start.begin(w)) {
        let class = owner.calamity_classes.0.lock().unwrap()[media.row as usize]
            .as_ref()
            .expect("leased calamity class")
            .handle;
        assert_eq!(class as u64, media.class);
        load_class_media(owner, class, media.player as P, true);
        let cast = owner.update(std::panic::Location::caller(), |w| media.bind_target(w)).publish();
        let c = cast.handle();
        let helper = cast.helper_target().map(|target| contagion_create(owner, klass(class).mFunctor as P, c, target));
        cast.initialize(cal(c), helper);
        let started = cap::ee_gamecpp_capture_calamity_start(owner, env, class as *mut c_void, c as *mut c_void, false);
        if let Some(slot) = cast.register(&env.calamities, cal(c), started) {
            cap::ee_gamecpp_capture_calamity_save(owner, &env.calamities, c, slot);
        } else {
            calamity_delete(owner, c);
        }
    }
    start.finish(&env.calamities);
}

/// `DumpOutOfSynch`: every active calamity in the out-of-sync dump.
pub fn calamity_dump_all(index: &Calamities, file: ee_base::fs::FileHandle) {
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

/// Install every repaired record. Rejected file slots were left empty
/// before the contagion manager resolved its links.
pub fn calamity_restore(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    list: &mut [P],
) {
    let index = &env.calamities;
    calamity_destroy_all(owner, env);
    for entry in list {
        let c = std::mem::take(entry);
        if c == 0 {
            continue;
        }
        let class = index.class(cc::ClassKey::Handle(class_of(c) as u64)).expect("repaired calamity class");
        if class.is_simulation_order() {
            // The repaired record already owns both references. Transfer the
            // box without moving the address used by restored links.
            index.activate_order(super::take_boxed(c), &class);
        } else {
            index.add_active(c, class.kind);
        }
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
pub fn calamity_update_all<'a>(
    owner: &crate::sim_world::WorldCell,
    mut tick: ee_sim::units::tick_driver::CalamityPhase<'a>,
) -> ee_sim::units::tick_driver::TickLog<'a> {
    // Camera shake is local presentation. Clear its per-viewer latch before
    // the first update can deliver a shake.
    let world = crate::gamecpp::gameops_direct::world_addr(0, &[], &[]) as usize;
    // SAFETY: the world's mNumPlayers
    let n = crate::gamecpp::records::world_rts(world).mNumPlayers;
    for i in 1..n {
        let pl = crate::gamecpp::records::world_player(world, i as usize);
        // SAFETY: the live player's record
        crate::gamecpp::records::pl_fields_mut(pl).mEarthquakeShaken = false;
    }
    while let Some((cast, env, elapsed)) = tick.current() {
        let index = &env.calamities;
        let c = cast.handle;
        let slot = cast.slot();
        let before = cal(c).mTimeAlive;
        let update =
            cap::ee_gamecpp_capture_calamity_update(owner, env, class_of(c) as *mut c_void, c as *mut c_void, elapsed);
        let lifetime = klass(class_of(c)).mLifeTime;
        let retire = cast.updated(before, cal(c), lifetime, update);
        cap::ee_gamecpp_capture_calamity_aged(owner, index, c, slot, before);
        if let Some(retire) = retire {
            let c = retire.handle();
            cap::ee_gamecpp_capture_calamity_start(owner, env, class_of(c) as *mut c_void, c as *mut c_void, true);
            calamity_delete(owner, c);
            retire.finish();
        }
    }
    tick.after_calamities()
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
    let position = crate::rts::mouse::position();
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

/// The Windows `max(a, b)`: `(a > b) ? a : b`.
fn wmax(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

fn sample_volume(sound: P) -> f32 {
    if sound == 0 {
        0.0
    } else {
        super::gameops_direct::so_volume_f(sound, &[], &[]) as f32
    }
}

fn projected_sound(owner: &dyn ee_sim::world::game_hooks::GameWorld, sound: P, at: Ge3DPoint) -> [f32; 3] {
    ee_sim::units::uu_ffi::compute_sound_in(owner, sample_volume(sound), [at.x, at.y, at.z])
}

/// Update a retained node at the order's target. The original projection
/// ignored class falloff and allowed an explicit volume override.
pub fn calamity_class_update_sound(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    c: P,
    sound: P,
    volume: f32,
    primary: bool,
) {
    let at = target_location(c);
    let node = *sound_slot(c, !primary);
    if node == 0 {
        return;
    }
    let [mut vol, pan, pitch] = projected_sound(owner, sound, at);
    if volume != -1.0 {
        vol = if 1.0 < volume { 1.0 } else { wmax(0.0, volume) };
    }
    crate::gamecpp::gameops_direct::so_set_params(node, &[], &[vol, pan, pitch]);
}

/// Position a start sound before acquiring its node. Positional starts also
/// record the projected volume and pan when no sample can be played.
pub(super) fn play_primary(handle: P, sound: P, position: Option<(&crate::sim_world::WorldCell, Ge3DPoint)>) {
    let params = if let Some((owner, at)) = position {
        const CAL_C_START_SOUND: i32 = 2;
        let params = projected_sound(owner, sound, at);
        cap::ee_gamecpp_capture_start_event(CAL_C_START_SOUND, 0, 0, params[0], params[1]);
        params
    } else {
        [sample_volume(sound), 0.0, 1.0]
    };
    play_retained(handle, sound, params, false);
}

/// Keep teleport's arrival node independently of its departure node. Both
/// slots take their own reference before releasing the playback reference.
fn play_retained(handle: P, sound: P, params: [f32; 3], secondary: bool) {
    let node = if sound == 0 { 0 } else { super::gameops_direct::so_play_node(sound, &[], &params) as P };
    calamity_set_sound(handle, node, secondary);
    let retained = *sound_slot(handle, secondary);
    if retained != 0 {
        super::gameops_direct::node_dereference(retained, &[], &[]);
    }
}

/// `PlaySound`: the earthquake's, hurricane's and volcano's looping main sound, the meteor storm's once at the
/// target (ee_tech calamity_class.rs sound_mode); nothing for the others.
pub fn calamity_class_play_sound(owner: &dyn ee_sim::world::game_hooks::GameWorld, kl: P, c: P) {
    let mode = cc::sound_mode(klass(kl).mClassEnum as i32);
    let sound = klass(kl).mSound as P;
    if mode == cc::Playback::Node {
        play_primary(c, sound, None);
    } else if mode == cc::Playback::AtTarget {
        play_at_target(owner, c, sound);
    }
}

/// Meteor audio is spatialized at the target and never owns a looping node.
fn play_at_target(owner: &dyn ee_sim::world::game_hooks::GameWorld, handle: P, sound: P) {
    if sound != 0 {
        let params = projected_sound(owner, sound, target_location(handle));
        crate::gamecpp::gameops_direct::so_play_once(sound, &[], &params);
    }
}

// ---- the contagion functors

/// `new EEContagionFunctor(class, kind)`: the numbers from the class's record (ee_tech contagion_functor.rs init), the
/// effects each kind kept.
fn functor_new(table: &ee_sim::world::graphic_effects::GraphicEffects, kl: P, kind: u32) -> P {
    let class = klass(kl);
    let functor = ContagionFunctor::from_fields(class, EeContagionFunctorFields::new(class, kind));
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

pub(super) fn cast(c: P) -> Cast {
    if c == 0 {
        return Cast::default();
    }
    Cast { caster: caster(c) as u64, player: cal(c).mPlayerNumber, target: target_location(c) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn special_location_is_active_without_an_output_consumer() {
        use ee_sim::tech::calamity_record::{CastOrder, CastTarget};
        let owner = crate::sim_world::WorldCell::isolated();
        let shared = owner.shared();
        let env = &shared.environment;
        let db = &env.calamities;
        let mut class = Box::<EeCalamityClassFields>::default();
        class.mClassEnum = 26;
        let handle = Box::into_raw(class).expose_provenance();
        let row = GameClass { handle, table: env.graphic_effects().clone() };
        owner.calamity_classes.install(db, vec![Some(row)]);
        owner.update(std::panic::Location::caller(), |world| {
            let mut map = Box::new(ee_sim::world::Map::new(1.0));
            map.rts.mSize = 1;
            map.reserve_tiles(1);
            map.reset_grid(1);
            map.set_grid_slot(0, 0, Some(0));
            world.install_map(map);
            let order = CastOrder { class: 0, caster: u32::MAX, player: 4, target: CastTarget::Location(0, 0) };
            assert!(order.issue(world).accepted());
            assert_eq!(db.active_count(), 1);
            assert!(!CastOrder { class: 1, ..order }.issue(world).accepted());
            assert!(world.take_outputs().is_none());
        });
        let c = db.active_handle(0).unwrap();
        assert_eq!(class_of(c), handle);
        assert_eq!(cal(c).mPlayerNumber, 4);
        assert_eq!(target_location(c).x, 0.5);
        db.destroy_orders(&owner);
        assert_eq!(db.active_count(), 0);
        assert_eq!(owner.calamity_classes.unload(db), 1);
    }

    #[test]
    fn orders_without_samples_never_play_or_release_a_missing_node() {
        use ee_sim::tech::calamity_record::OrderMedia::*;
        let owner = crate::sim_world::WorldCell::isolated();
        let mut fields = Box::<EeCalamityClassFields>::default();
        fields.mClassEnum = 13;
        let class = std::ptr::from_mut(fields.as_mut()).expose_provenance();
        let mut record = ee_sim::world::heads::CalamityHead::empty();
        record.links.mClass = class;
        let handle = std::ptr::from_mut(&mut record).expose_provenance();
        for request in [
            Load { class, player: 0 },
            WarpSound { handle, departing: true },
            WarpSound { handle, departing: false },
            UpdateWarpSounds { handle },
            StartSound { handle },
            PlayAtTarget { handle },
            StartAt { handle, at: Ge3DPoint::new(4.0, 6.0, 2.0) },
            UpdateSound { handle, secondary: false },
            UpdateSound { handle, secondary: true },
            PlaySecondary { handle },
            StopSounds { handle },
            Unload { class, caster: 0 },
            ReleaseSounds { handle },
        ] {
            present_order(&owner, request);
            assert_eq!(*sound_slot(handle, false), 0);
            assert_eq!(*sound_slot(handle, true), 0);
        }
    }

    #[test]
    fn a_silent_teleport_arrival_preserves_the_departure_node() {
        use ee_sim::tech::calamity_record::OrderMedia;
        let owner = crate::sim_world::WorldCell::isolated();
        let mut fields = Box::<EeCalamityClassFields>::default();
        fields.mClassEnum = 15;
        let mut record = ee_sim::world::heads::CalamityHead::empty();
        record.links.mClass = std::ptr::from_mut(fields.as_mut()).expose_provenance();
        record.links.mSound = 42;
        let handle = std::ptr::from_mut(&mut record).expose_provenance();
        for request in [OrderMedia::StartSecondary { handle }, OrderMedia::UpdateSecondary { handle }] {
            present_order(&owner, request);
            assert_eq!(record.links.mSound, 42);
            assert_eq!(record.links.mSecondarySound, 0);
        }
    }

    #[test]
    fn cloak_stop_only_touches_the_primary_slot_before_retirement() {
        use ee_sim::tech::calamity_record::OrderMedia;
        let owner = crate::sim_world::WorldCell::isolated();
        let mut record = ee_sim::world::heads::CalamityHead::empty();
        record.links.mSecondarySound = 42;
        let handle = std::ptr::from_mut(&mut record).expose_provenance();
        present_order(&owner, OrderMedia::StopPrimary { handle });
        assert_eq!(record.links.mSecondarySound, 42);
    }

    #[test]
    fn restored_conscription_retires_without_gameplay_or_media_callbacks() {
        let owner = crate::sim_world::WorldCell::isolated();
        let shared = owner.shared();
        let env = &shared.environment;
        let db = &env.calamities;
        let mut class = Box::<EeCalamityClassFields>::default();
        class.mClassEnum = 20;
        let handle = Box::into_raw(class).expose_provenance();
        owner.calamity_classes.install(db, vec![Some(GameClass { handle, table: env.graphic_effects().clone() })]);
        let make = || {
            let mut record = ee_sim::world::heads::CalamityHead::empty();
            record.links.mClass = handle;
            record.publish()
        };
        let mut list = [make(), 0, make()];
        let expected = [list[0], list[2]];
        calamity_restore(&owner, env, &mut list);
        assert_eq!(list, [0; 3]);
        assert_eq!(db.active_handles(), expected);
        let mut tick = ee_sim::tech::calamity_record::CalamityTick::begin(db, 10.);
        assert!(tick.advance(&owner).is_none());
        assert_eq!(db.active_count(), 0);
        assert_eq!(owner.calamity_classes.unload(db), 1);
    }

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
        assert_eq!(wmax(f32::NAN, 0.0), 0.0);
    }

    #[test]
    fn the_capture_tags_are_little_endian_fourccs() {
        assert_eq!(u32::from_le_bytes(*b"CALS"), 0x534c4143);
        assert_eq!(u32::from_le_bytes(*b"CONT"), 0x544e4f43);
    }
}
