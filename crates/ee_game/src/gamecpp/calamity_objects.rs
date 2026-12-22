//! Calamity class media, camera and audio presentation, save restoration,
//! and diagnostic output. Simulation owns cast admission and active orders.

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

use ee_base::math::types::Ge3DPoint;
use ee_sim::tech::calamity_class::{self as cc, EeCalamityClassFields, EeCalamityClassMedia, EeCalamityData};
use ee_sim::tech::contagion_functor::{Cast, ContagionFunctor, EeContagionFunctorFields};

use super::P;
use crate::gamecpp::calamity_capture as cap;
use ee_sim::world::heads::CalamityHead;

// ---- the records

/// The functor's effect `i` (0: `mEffect`, 1: `mEffect2`, 2: `mEffect3`).
pub(crate) fn functor_effect(fu: P, i: usize) -> P {
    super::records::contagion_functor(fu).effects[i]
}

/// The calamity's sound node member (`mSecondarySound` or `mSound`).
fn sound_of(c: P, secondary: bool, sim_world: &ee_sim::World) -> P {
    let l = super::records::calamity(c, sim_world).links;
    if secondary {
        l.mSecondarySound
    } else {
        l.mSound
    }
}

/// Set the calamity's sound node member.
fn set_sound_of(c: P, secondary: bool, node: P, sim_world: &mut ee_sim::World) {
    let links = &mut sim_world.active_casts.head_mut(c).links;
    *(if secondary { &mut links.mSecondarySound } else { &mut links.mSound }) = node;
}

/// A copy of the calamity's class record.
fn class_of(c: P, sim_world: &ee_sim::World) -> EeCalamityClassFields {
    super::records::calamity_class(super::records::calamity(c, sim_world).links.mClass)
}

fn effects(kl: P) -> [P; 4] {
    [
        crate::gamecpp::records::calamity_class(kl).mGraphicEffect1 as P,
        crate::gamecpp::records::calamity_class(kl).mGraphicEffect2 as P,
        crate::gamecpp::records::calamity_class(kl).mGraphicEffect3 as P,
        crate::gamecpp::records::calamity_class(kl).mGraphicEffect4 as P,
    ]
}

/// A file's text (the out-of-sync dumps).
fn puts(file: ee_base::fs::FileHandle, text: &str, sim_world: &mut ee_sim::World) {
    crate::gamecpp::write_dump_text(file, text, sim_world);
}

// ---- EECalamity

fn stop_sounds(handle: P, sim_world: &mut ee_sim::World) {
    calamity_stop_sound(handle, false, sim_world);
    calamity_stop_sound(handle, true, sim_world);
}

fn release_sounds(handle: P, sim_world: &mut ee_sim::World) {
    calamity_release_sound(handle, false, sim_world);
    calamity_release_sound(handle, true, sim_world);
}

/// `StopSound` (`secondary` false) and `StopSecondarySound`: the sound stopped and released.
pub fn calamity_stop_sound(c: P, secondary: bool, sim_world: &mut ee_sim::World) {
    let node = sound_of(c, secondary, sim_world);
    if node != 0 {
        crate::gamecpp::gameops_direct::sound_stop(node);
        calamity_release_sound(c, secondary, sim_world);
    }
}

/// `ReleaseSound` and `ReleaseSecondarySound`: the sound released without stopping it.
fn calamity_release_sound(c: P, secondary: bool, sim_world: &mut ee_sim::World) {
    let node = sound_of(c, secondary, sim_world);
    if node != 0 {
        ee_audio::sound::objects::node_dereference(node);
    }
    set_sound_of(c, secondary, 0, sim_world);
}

/// The C `%6.6f` (width 6, precision 6).
fn f6(x: f32) -> String {
    format!("{:6.6}", x as f64)
}

/// `DumpOutOfSynch`: the calamity's state in the out-of-sync dump.
pub fn calamity_dump(c: P, file: ee_base::fs::FileHandle, sim_world: &mut ee_sim::World) {
    let class_enum = class_of(c, sim_world).mClassEnum;
    let text = calamity_text(super::records::calamity(c, sim_world), class_enum);
    puts(file, &text, sim_world);
}

fn calamity_text(head: &CalamityHead, class_enum: i32) -> String {
    let (f, at, tile) = (&head.fields, head.links.mTargetLocation, head.tail.mTilePlaceHolder1);
    let d = "OUT OF SYNCH DUMP:  Calamity";
    let b = |v: bool| (v == true) as i32;
    let mut s = format!("\n{d} Class is {class_enum}\n");
    s += &format!("{d} Target Location X: {}\n", f6(at.x));
    s += &format!("{d} Target Location Y: {}\n", f6(at.y));
    s += &format!("{d} Target Location Z: {}\n", f6(at.z));
    s += &format!("{d} Tile Int PlaceHolder1 X: {}\n", tile.mX as i32);
    s += &format!("{d} Tile Int PlaceHolder1 Y: {}\n", tile.mY as i32);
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
    s
}

/// `SetSound` (`secondary` false) and `SetSecondarySound`: the current one stopped, the new one kept referenced.
pub fn calamity_set_sound(c: P, node: P, secondary: bool, sim_world: &mut ee_sim::World) {
    calamity_stop_sound(c, secondary, sim_world);
    set_sound_of(c, secondary, node, sim_world);
    if node != 0 {
        ee_audio::sound::objects::node_reference(node);
    }
}

// ---- EECalamityManager

use ee_sim::tech::calamity_record::CalamityClasses;
use std::sync::Arc;

/// Unique owner of the registered class and its media. Simulation
/// reads use its ClassSnapshot rather than borrowing the native allocation.
#[derive(Debug)]
struct GameClass {
    handle: P,
    table: Arc<ee_sim::world::graphic_effects::GraphicEffects>,
}

impl GameClass {
    fn load(data: &EeCalamityData, table: Arc<ee_sim::world::graphic_effects::GraphicEffects>) -> Self {
        let handle = crate::gamecpp::global_objects::CLASSES.insert(Default::default());
        calamity_class_initialize(&table, handle, data);
        Self { handle, table }
    }
}

impl Drop for GameClass {
    fn drop(&mut self) {
        release_class_media(&self.table, self.handle);
        super::global_objects::CLASSES.remove(self.handle);
    }
}

/// `GetCalamityClass`: the class of the enum, NULL out of range.
pub fn ee_gamecpp_calamity_class_of(index: &CalamityClasses, class_enum: u32) -> usize {
    index.class(cc::ClassKey::Index(class_enum)).map_or(0, |row| row.handle as usize)
}

pub fn calamity_class_fields(index: &CalamityClasses, kl: u64) -> Option<EeCalamityClassFields> {
    let row = index.class(cc::ClassKey::Handle(kl))?;
    Some(crate::gamecpp::records::calamity_class(row.handle as P))
}

/// Stop every active order before releasing the unit references and media.
pub fn calamity_destroy_all(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    sim_world: &mut ee_sim::World,
) {
    env.calamities.destroy_orders(owner, sim_world);
}

/// `LoadCalamityClasses`: the class records read, each record's class (when its kind has one) created and
/// initialized; the record count's read result.
pub fn calamity_load_classes(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    file: ee_base::fs::FileHandle,
    sim_world: &mut ee_sim::World,
) -> i32 {
    assert!(std::ptr::eq(owner.shared().environment.as_ref(), env));
    if !sim_world.calamity_classes.loaded() {
        owner.calamity_classes.install(Vec::new(), sim_world);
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
        owner.calamity_classes.install(rows, sim_world);
    }
    let _ = super::db_text::file_close(file);
    result
}

/// The session owns the native allocations. Publish numeric descriptors under
/// the same lock used to retrieve their handles, then release retired classes
/// in database order without holding a lock across media callbacks.
#[derive(Default)]
pub(crate) struct ClassResources(std::sync::Mutex<Vec<Option<GameClass>>>);

#[cfg(test)]
pub(super) fn install_test_class(
    owner: &crate::sim_world::WorldCell,
    fields: EeCalamityClassFields,
) -> cc::ClassSnapshot {
    let shared = owner.shared();
    let env = &shared.environment;
    let handle = super::global_objects::CLASSES.insert(fields);
    let row = GameClass { handle, table: env.graphic_effects().clone() };
    owner.update(std::panic::Location::caller(), |world| owner.calamity_classes.install(vec![Some(row)], world));
    cc::ClassSnapshot::read(handle as u64, &super::records::calamity_class(handle))
}

impl ClassResources {
    fn install(&self, rows: Vec<Option<GameClass>>, sim_world: &mut ee_sim::World) {
        let snapshots = rows
            .iter()
            .map(|row| {
                row.as_ref().map(|class| {
                    cc::ClassSnapshot::read(class.handle as u64, &crate::gamecpp::records::calamity_class(class.handle))
                })
            })
            .collect();
        let old = {
            let mut resources = self.0.lock().unwrap();
            sim_world.calamity_classes.replace_classes(snapshots);
            std::mem::replace(&mut *resources, rows)
        };
        for class in old {
            drop(class);
        }
    }

    fn unload(&self, sim_world: &mut ee_sim::World) -> u32 {
        let old = {
            let mut resources = self.0.lock().unwrap();
            let n = sim_world.calamity_classes.unload();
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
pub(crate) fn present_order(
    owner: &crate::sim_world::WorldCell,
    request: ee_sim::tech::calamity_record::OrderMedia,
    sim_world: &mut ee_sim::World,
) {
    use ee_sim::tech::calamity_record::OrderMedia::*;
    match request {
        WarpSound { handle, departing } => {
            // Departure may fall back to the secondary sample, but always
            // keeps its node in the primary slot. Arrival uses slot two.
            let class = class_of(handle, sim_world);
            let primary = class.mSound as P;
            let sample = if departing && primary != 0 { primary } else { class.mSecondarySound as P };
            play_retained(handle, sample, [sample_volume(sample), 0., 1.], !departing, sim_world);
        }
        UpdateWarpSounds { handle } => {
            let sound = class_of(handle, sim_world).mSecondarySound as P;
            if sound != 0 {
                calamity_class_update_sound(owner, handle, sound, -1., true, sim_world);
                calamity_class_update_sound(owner, handle, sound, -1., false, sim_world);
            }
        }
        QuakeCamera { handle, volume, minimum, falloff, shake } => {
            super::calamity::quake_camera(owner, handle, volume, minimum, falloff, shake, sim_world);
        }
        QuakeSound { handle, volume } => {
            let sound = class_of(handle, sim_world).mSound as P;
            calamity_class_update_sound(owner, handle, sound, volume, true, sim_world);
        }
        PlayAtTarget { handle } => play_at_target(owner, handle, class_of(handle, sim_world).mSound as P, sim_world),
        StartSound { handle } => {
            let sound = class_of(handle, sim_world).mSound as P;
            play_primary(handle, sound, None, sim_world)
        }
        StartAt { handle, at } => {
            let sound = class_of(handle, sim_world).mSound as P;
            play_primary(handle, sound, Some((owner, at)), sim_world)
        }
        UpdateSound { handle, secondary } => {
            let class = class_of(handle, sim_world);
            let sound = (if secondary { class.mSecondarySound } else { class.mSound }) as P;
            if sound != 0 {
                // Morale uses the secondary sample's volume after the delay,
                // but both phases adjust the primary node.
                calamity_class_update_sound(owner, handle, sound, -1.0, true, sim_world);
            }
        }
        StartSecondary { handle } => {
            let sound = class_of(handle, sim_world).mSecondarySound as P;
            play_retained(handle, sound, [sample_volume(sound), 0.0, 1.0], true, sim_world);
        }
        UpdateSecondary { handle } => {
            let sound = class_of(handle, sim_world).mSecondarySound as P;
            if sound != 0 {
                calamity_class_update_sound(owner, handle, sound, -1.0, false, sim_world);
            }
        }
        PlaySecondary { handle } => {
            let sound = class_of(handle, sim_world).mSecondarySound as P;
            if sound != 0 {
                let volume = sample_volume(sound);
                super::gameops_direct::so_play(sound, [volume, 0.0, 1.0]);
            }
        }
        StopPrimary { handle } => calamity_stop_sound(handle, false, sim_world),
        StopSounds { handle } => stop_sounds(handle, sim_world),
        ReleaseSounds { handle } => release_sounds(handle, sim_world),
    }
}

/// `DumpOutOfSynch`: every active calamity in the out-of-sync dump.
pub fn calamity_dump_all(world: &ee_sim::World) -> String {
    let mut text = String::from(
        "OUT OF SYNCH DUMP:  ************************** CALAMITY MANAGER DUMP **************************\n\n",
    );
    let classes = &world.calamity_classes;
    for cast in world.active_casts.iter() {
        let class = classes.class(cc::ClassKey::Handle(cast.links.mClass as u64)).expect("active calamity class");
        text += &calamity_text(cast, class.kind);
    }
    text
}

/// `EECalamity::GetOutOfSynchChecksum` (ee_tech calamity_record.rs checksum).
pub fn ee_gamecpp_calamity_checksum(head: &CalamityHead) -> i32 {
    let (at, tile) = (head.links.mTargetLocation, head.tail.mTilePlaceHolder1);
    ee_sim::tech::calamity_record::checksum(&head.fields, [at.x, at.y, at.z], [tile.mX, tile.mY])
}

/// `DestroyCalamityClasses`: the active calamities destroyed, every class deleted (asserting that all were).
pub fn calamity_destroy_classes(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    sim_world: &mut ee_sim::World,
) {
    assert!(std::ptr::eq(owner.shared().environment.as_ref(), env));
    let n = sim_world.calamity_classes.class_count();
    calamity_destroy_all(owner, env, sim_world);
    let released = owner.calamity_classes.unload(sim_world);
    crate::gamecpp::gameops_direct::verify(released == n, 690);
}

// ---- EECalamityClass

/// `gUnitPicker.PickUnit(gMouse->mPosition, 0)`: the unit under the mouse, referenced (0 if none).
#[cfg(not(test))]
fn pick_unit_at_mouse(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) -> P {
    let position = crate::rts::mouse::position();
    super::picker::pick_default_at(owner, [position.x, position.y], 0, true, sim_world)
}

/// The tests have no C++ objects: a call is a bug of the test.
#[cfg(test)]
fn pick_unit_at_mouse(_: &crate::sim_world::WorldCell, _sim_world: &mut ee_sim::World) -> P {
    panic!("no C++ picker in the tests")
}

/// `GetDefaultTarget`: a unit class's: the id of the unit under the mouse, -1 if none; -1 for the others.
pub fn ee_gamecpp_calamity_class_default_target(
    session: &crate::sim_world::WorldCell,
    class: &EeCalamityClassFields,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let mut id: i32 = -1;
    if cc::ee_calamity_class_target_kind(class.mClassEnum) != cc::EE_CALAMITY_TARGET_UNIT {
        return id;
    }
    let u = pick_unit_at_mouse(session, sim_world);
    if u != 0 {
        id = super::records::with_unit_in(u, |unit| unit.rts.mUnitID as i32, sim_world);
        super::unit_dereference(session, u, sim_world);
    }
    id
}

fn release_class_media(table: &ee_sim::world::graphic_effects::GraphicEffects, kl: P) {
    for resource in cc::ClassSnapshot::read(kl as u64, &crate::gamecpp::records::calamity_class(kl)).releases() {
        match resource {
            cc::Release::Effect(effect) => {
                table.release(effect as P);
            }
            cc::Release::Sample(sound) => {
                crate::gamecpp::gameops_direct::sound_unload_sample(sound as P);
            }
            cc::Release::Functor => {
                functor_delete(table, crate::gamecpp::records::calamity_class(kl).mFunctor as P);
                {
                    let value = 0;
                    crate::gamecpp::records::edit_calamity_class(kl, |r| r.mFunctor = value)
                };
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
    if crate::gamecpp::records::calamity_class(kl).mSound as P != 0 {
        m.present |= cc::EE_CALAMITY_MEDIA_SOUND;
    }
    if crate::gamecpp::records::calamity_class(kl).mSecondarySound as P != 0 {
        m.present |= cc::EE_CALAMITY_MEDIA_SECONDARY_SOUND;
    }
    m
}

/// `Initialize`: the common fields, the class's effects and sounds fetched as it fetched them, its numbers, its
/// contagion functor (ee_tech calamity_class.rs).
fn calamity_class_initialize(table: &ee_sim::world::graphic_effects::GraphicEffects, kl: P, data: &EeCalamityData) {
    let d = *data;
    crate::gamecpp::records::edit_calamity_class(kl, |k| cc::initialize_base(k, &d));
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
            crate::gamecpp::records::edit_calamity_class(kl, |k| {
                *[&mut k.mGraphicEffect1, &mut k.mGraphicEffect2, &mut k.mGraphicEffect3, &mut k.mGraphicEffect4][i] = e
            });
            if e != 0 {
                table.retain(e);
            }
        } else if i == 4 {
            {
                let value = crate::gamecpp::gameops_direct::sound_object_get(id as u32);
                crate::gamecpp::records::edit_calamity_class(kl, |r| r.mSound = value)
            };
        } else {
            {
                let value = crate::gamecpp::gameops_direct::sound_object_get(id as u32);
                crate::gamecpp::records::edit_calamity_class(kl, |r| r.mSecondarySound = value)
            };
        }
    }
    let m = media(table, kl);
    crate::gamecpp::records::edit_calamity_class(kl, |k| cc::fill(k, &d, &m));
    let kind = cc::ee_calamity_class_functor_kind(d.mClassEnum);
    if kind != cc::EE_CALAMITY_FUNCTOR_NONE {
        {
            let value = functor_new(table, kl, kind);
            crate::gamecpp::records::edit_calamity_class(kl, |r| r.mFunctor = value)
        };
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

fn sample_volume(sound: P) -> f32 {
    if sound == 0 {
        0.0
    } else {
        super::gameops_direct::so_volume(sound)
    }
}

fn projected_sound(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    sound: P,
    at: Ge3DPoint,
    sim_world: &ee_sim::World,
) -> [f32; 3] {
    ee_sim::units::uu_ffi::compute_sound_in(sample_volume(sound), [at.x, at.y, at.z], sim_world)
}

/// Update a retained node at the order's target. The original projection
/// ignored class falloff and allowed an explicit volume override.
pub fn calamity_class_update_sound(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    c: P,
    sound: P,
    volume: f32,
    primary: bool,
    sim_world: &ee_sim::World,
) {
    let at = super::records::calamity(c, sim_world).links.mTargetLocation;
    let node = sound_of(c, !primary, sim_world);
    if node == 0 {
        return;
    }
    let [mut vol, pan, pitch] = projected_sound(owner, sound, at, sim_world);
    if volume != -1.0 {
        vol = if 1.0 < volume { 1.0 } else { wmax(0.0, volume) };
    }
    crate::gamecpp::gameops_direct::so_set_params(node, [vol, pan, pitch]);
}

/// Position a start sound before acquiring its node. Positional starts also
/// record the projected volume and pan when no sample can be played.
pub(super) fn play_primary(
    handle: P,
    sound: P,
    position: Option<(&crate::sim_world::WorldCell, Ge3DPoint)>,
    sim_world: &mut ee_sim::World,
) {
    let params = if let Some((owner, at)) = position {
        const CAL_C_START_SOUND: i32 = 2;
        let params = projected_sound(owner, sound, at, sim_world);
        cap::ee_gamecpp_capture_start_event(CAL_C_START_SOUND, 0, 0, params[0], params[1]);
        params
    } else {
        [sample_volume(sound), 0.0, 1.0]
    };
    play_retained(handle, sound, params, false, sim_world);
}

/// Keep teleport's arrival node independently of its departure node. Both
/// slots take their own reference before releasing the playback reference.
fn play_retained(handle: P, sound: P, params: [f32; 3], secondary: bool, sim_world: &mut ee_sim::World) {
    let node = if sound == 0 { 0 } else { super::gameops_direct::so_play_node(sound, params) };
    calamity_set_sound(handle, node, secondary, sim_world);
    let retained = sound_of(handle, secondary, sim_world);
    if retained != 0 {
        ee_audio::sound::objects::node_dereference(retained);
    }
}

/// Meteor audio is spatialized at the target and never owns a looping node.
fn play_at_target(owner: &dyn ee_sim::world::game_hooks::GameWorld, handle: P, sound: P, sim_world: &ee_sim::World) {
    if sound != 0 {
        let params =
            projected_sound(owner, sound, super::records::calamity(handle, sim_world).links.mTargetLocation, sim_world);
        crate::gamecpp::gameops_direct::so_play_once(sound, params);
    }
}

// ---- the contagion functors

/// `new EEContagionFunctor(class, kind)`: the numbers from the class's record (ee_tech contagion_functor.rs init), the
/// effects each kind kept.
fn functor_new(table: &ee_sim::world::graphic_effects::GraphicEffects, kl: P, kind: u32) -> P {
    let class = crate::gamecpp::records::calamity_class(kl);
    let functor = ContagionFunctor::from_fields(&class, EeContagionFunctorFields::new(&class, kind));
    if kind == cc::EE_CALAMITY_FUNCTOR_FIRE {
        table.retain(functor.effects[0]);
    }
    super::global_objects::FUNCTORS.insert(functor)
}

/// `delete functor` (none when NULL): the fire's burning effect released.
fn functor_delete(table: &ee_sim::world::graphic_effects::GraphicEffects, fu: P) {
    if fu == 0 {
        return;
    }
    if super::records::contagion_functor(fu).fields.mKind == cc::EE_CALAMITY_FUNCTOR_FIRE {
        table.release(functor_effect(fu, 0));
    }
    super::global_objects::FUNCTORS.remove(fu);
}

pub(super) fn cast(c: P, sim_world: &ee_sim::World) -> Cast {
    if c == 0 {
        return Cast::default();
    }
    let head = super::records::calamity(c, sim_world);
    Cast {
        caster: head.links.mCasterUnit as u64,
        player: head.fields.mPlayerNumber,
        target: head.links.mTargetLocation,
    }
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
        let handle = crate::gamecpp::global_objects::CLASSES.insert(*class);
        let row = GameClass { handle, table: env.graphic_effects().clone() };
        owner.update(std::panic::Location::caller(), |world| owner.calamity_classes.install(vec![Some(row)], world));
        let c = owner.update(std::panic::Location::caller(), |world| {
            let mut map = Box::new(ee_sim::world::Map::new(1.0));
            map.rts.mSize = 1;
            map.reserve_tiles(1);
            map.reset_grid(1);
            map.set_grid_slot(0, 0, Some(0));
            world.install_map(map);
            let order = CastOrder { class: 0, caster: u32::MAX, player: 4, target: CastTarget::Location(0, 0) };
            assert!(order.issue(world).accepted());
            assert_eq!(world.active_casts.active_count(), 1);
            assert!(!CastOrder { class: 1, ..order }.issue(world).accepted());
            assert!(world.take_outputs().is_none());
            assert!(calamity_dump_all(world).contains("Calamity Class is 26\n"));
            world.active_casts.active_handle(0).unwrap()
        });
        owner.inspect(std::panic::Location::caller(), |world| {
            let head = world.active_casts.head(c);
            assert_eq!((head.links.mClass, head.fields.mPlayerNumber), (handle, 4));
            assert_eq!(head.links.mTargetLocation.x, 0.5);
        });
        (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| db.destroy_orders(&owner, sim_world));
        assert_eq!(owner.inspect(std::panic::Location::caller(), |world| world.active_casts.active_count()), 0);
        assert_eq!(owner.update(std::panic::Location::caller(), |world| owner.calamity_classes.unload(world)), 1);
    }

    #[test]
    fn orders_without_samples_never_play_or_release_a_missing_node() {
        let sim_world = &mut ee_sim::World::new();
        use ee_sim::tech::calamity_record::OrderMedia::*;
        let owner = crate::sim_world::WorldCell::isolated();
        let class = install_test_class(&owner, EeCalamityClassFields { mClassEnum: 13, mID: 0, ..Default::default() });
        let mut record = Box::new(ee_sim::world::heads::CalamityHead::empty());
        record.links.mClass = class.handle as usize;
        let (handle, _) = sim_world.active_casts.activate_order(record, &class);
        for request in [
            WarpSound { handle, departing: true },
            WarpSound { handle, departing: false },
            UpdateWarpSounds { handle },
            StartSound { handle },
            PlayAtTarget { handle },
            QuakeSound { handle, volume: 0.5 },
            StartAt { handle, at: Ge3DPoint::new(4.0, 6.0, 2.0) },
            UpdateSound { handle, secondary: false },
            UpdateSound { handle, secondary: true },
            PlaySecondary { handle },
            StopSounds { handle },
            ReleaseSounds { handle },
        ] {
            present_order(&owner, request, sim_world);
            assert_eq!(sound_of(handle, false, sim_world), 0);
            assert_eq!(sound_of(handle, true, sim_world), 0);
        }
    }

    #[test]
    fn a_silent_teleport_arrival_preserves_the_departure_node() {
        let sim_world = &mut ee_sim::World::new();
        use ee_sim::tech::calamity_record::OrderMedia;
        let owner = crate::sim_world::WorldCell::isolated();
        let class = install_test_class(&owner, EeCalamityClassFields { mClassEnum: 15, mID: 0, ..Default::default() });
        let mut record = Box::new(ee_sim::world::heads::CalamityHead::empty());
        record.links.mClass = class.handle as usize;
        record.links.mSound = 42;
        let (handle, _) = sim_world.active_casts.activate_order(record, &class);
        for request in [OrderMedia::StartSecondary { handle }, OrderMedia::UpdateSecondary { handle }] {
            present_order(&owner, request, sim_world);
            assert_eq!(sim_world.active_casts.head(handle).links.mSound, 42);
            assert_eq!(sim_world.active_casts.head(handle).links.mSecondarySound, 0);
        }
    }

    #[test]
    fn cloak_stop_only_touches_the_primary_slot_before_retirement() {
        let sim_world = &mut ee_sim::World::new();
        use ee_sim::tech::calamity_record::OrderMedia;
        let owner = crate::sim_world::WorldCell::isolated();
        let class = install_test_class(&owner, EeCalamityClassFields { mClassEnum: 16, mID: 0, ..Default::default() });
        let mut record = Box::new(ee_sim::world::heads::CalamityHead::empty());
        record.links.mClass = class.handle as usize;
        record.links.mSecondarySound = 42;
        let (handle, _) = sim_world.active_casts.activate_order(record, &class);
        present_order(&owner, OrderMedia::StopPrimary { handle }, sim_world);
        assert_eq!(sim_world.active_casts.head(handle).links.mSecondarySound, 42);
    }

    #[test]
    fn restored_disasters_keep_their_keys_until_retirement() {
        let owner = crate::sim_world::WorldCell::isolated();
        let shared = owner.shared();
        let env = &shared.environment;
        let db = &env.calamities;
        let mut rows = Vec::new();
        let mut list = Vec::new();
        for kind in [3, 4, 9, 24] {
            let mut class = Box::<EeCalamityClassFields>::default();
            class.mClassEnum = kind;
            let handle = crate::gamecpp::global_objects::CLASSES.insert(*class);
            rows.push(Some(GameClass { handle, table: env.graphic_effects().clone() }));
            let mut record = ee_sim::world::heads::CalamityHead::empty();
            record.links.mClass = handle;
            list.push(Some(record));
        }
        owner.update(std::panic::Location::caller(), |world| owner.calamity_classes.install(rows, world));
        let mut list = (&owner as &dyn ee_sim::world::game_hooks::GameWorld)
            .update(|sim_world| ee_sim::tech::calamity_record::RepairedCasts::repair(&owner, list, sim_world));
        let expected: Vec<_> = list.handles().into_iter().map(|handle| handle as usize).collect();
        (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| list.install(&owner, db, sim_world));
        assert_eq!(list.handles(), [0; 4]);
        assert_eq!(
            owner.inspect(std::panic::Location::caller(), |world| world.active_casts.active_handles()),
            expected
        );
        (&owner as &dyn ee_sim::world::game_hooks::GameWorld)
            .update(|sim_world| calamity_destroy_all(&owner, env, sim_world));
        assert_eq!(owner.inspect(std::panic::Location::caller(), |world| world.active_casts.active_count()), 0);
        owner.inspect(std::panic::Location::caller(), |world| {
            assert!(expected.iter().all(|&handle| world.active_casts.get(handle).is_none()));
        });
        assert_eq!(owner.update(std::panic::Location::caller(), |world| owner.calamity_classes.unload(world)), 4);
    }

    #[test]
    fn restored_conscription_retires_without_gameplay_or_media_callbacks() {
        let owner = crate::sim_world::WorldCell::isolated();
        let shared = owner.shared();
        let env = &shared.environment;
        let db = &env.calamities;
        let mut class = Box::<EeCalamityClassFields>::default();
        class.mClassEnum = 20;
        let handle = crate::gamecpp::global_objects::CLASSES.insert(*class);
        owner.update(std::panic::Location::caller(), |world| {
            owner
                .calamity_classes
                .install(vec![Some(GameClass { handle, table: env.graphic_effects().clone() })], world)
        });
        let make = || {
            let mut record = ee_sim::world::heads::CalamityHead::empty();
            record.links.mClass = handle;
            Some(record)
        };
        let mut list = (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| {
            ee_sim::tech::calamity_record::RepairedCasts::repair(&owner, vec![make(), None, make()], sim_world)
        });
        let ids = list.handles();
        assert_eq!(ids[1], 0);
        let expected = [ids[0] as usize, ids[2] as usize];
        (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| list.install(&owner, db, sim_world));
        assert_eq!(list.handles(), [0; 3]);
        assert_eq!(
            owner.inspect(std::panic::Location::caller(), |world| world.active_casts.active_handles()),
            expected
        );
        let mut tick = ee_sim::tech::calamity_record::CalamityTick::begin(db, 10.);
        (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| tick.advance(&owner, sim_world));
        assert_eq!(owner.inspect(std::panic::Location::caller(), |world| world.active_casts.active_count()), 0);
        assert_eq!(owner.update(std::panic::Location::caller(), |world| owner.calamity_classes.unload(world)), 1);
    }

    #[test]
    fn isolated_owners_release_only_their_own_classes() {
        let first = crate::sim_world::WorldCell::isolated();
        let second = crate::sim_world::WorldCell::isolated();
        let install = |owner: &crate::sim_world::WorldCell| {
            let shared = owner.shared();
            let env = &shared.environment;
            let handle = crate::gamecpp::global_objects::CLASSES.insert(Default::default());
            let row = GameClass { handle, table: env.graphic_effects().clone() };
            owner.update(std::panic::Location::caller(), |world| {
                owner.calamity_classes.install(vec![None, Some(row)], world)
            });
            handle
        };
        let a = install(&first);
        let b = install(&second);
        assert_ne!(a, b);
        let caller = std::panic::Location::caller();
        let unload = |owner: &crate::sim_world::WorldCell, handle: usize| {
            owner.update(caller, |world| {
                assert_eq!(world.calamity_classes.class_index(handle as u64), Some(1));
                assert_eq!(owner.calamity_classes.unload(world), 2);
                assert!(!world.calamity_classes.loaded());
            })
        };
        unload(&first, a);
        unload(&second, b);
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
