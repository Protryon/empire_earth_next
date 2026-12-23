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

use ee_audio::sound::managerobj::Node;
use ee_base::math::types::Ge3DPoint;
use ee_sim::ids::{CalamityClassHandle, CastHandle};
use ee_sim::tech::calamity_class::{
    self as cc, CalamityClassRecord, EeCalamityClassFields, EeCalamityClassMedia, EeCalamityData,
};
use ee_sim::tech::contagion_functor::{Cast, ContagionFunctor, EeContagionFunctorFields};

use ee_sim::units::audio::SoundNode;
use ee_sim::world::unit_class_fields::SoundObjectHandle;

use ee_sim::world::heads::CalamityHead;

// ---- the records

/// The start sound of the calamity's class, or its `secondary` one.
fn class_sound(c: CastHandle, secondary: bool, sim_world: &ee_sim::World) -> SoundObjectHandle {
    let class = class_of(c, sim_world);
    SoundObjectHandle::from_raw(if secondary { class.mSecondarySound } else { class.mSound })
}

/// The calamity's sound node member (`mSecondarySound` or `mSound`).
fn sound_of(c: CastHandle, secondary: bool, sim_world: &ee_sim::World) -> Option<Node> {
    let l = super::records::calamity(c, sim_world).links;
    let held = if secondary { l.mSecondarySound } else { l.mSound };
    held.map(|held| Node::new(held.0))
}

/// Set the calamity's sound node member.
fn set_sound_of(c: CastHandle, secondary: bool, node: Option<Node>, sim_world: &mut ee_sim::World) {
    let links = &mut sim_world.active_casts.head_mut(c).links;
    *(if secondary { &mut links.mSecondarySound } else { &mut links.mSound }) =
        node.map(|node| SoundNode(node.number()));
}

/// The calamity's class record.
fn class_of(c: CastHandle, sim_world: &ee_sim::World) -> &EeCalamityClassFields {
    super::records::calamity_class(super::records::calamity(c, sim_world).links.mClass, sim_world)
}

/// A file's text (the out-of-sync dumps).
fn puts(file: ee_base::fs::FileHandle, text: &str, sim_world: &mut ee_sim::World) {
    crate::gamecpp::write_dump_text(file, text, sim_world);
}

// ---- EECalamity

fn stop_sounds(handle: CastHandle, sim_world: &mut ee_sim::World) {
    calamity_stop_sound(handle, false, sim_world);
    calamity_stop_sound(handle, true, sim_world);
}

fn release_sounds(handle: CastHandle, sim_world: &mut ee_sim::World) {
    calamity_release_sound(handle, false, sim_world);
    calamity_release_sound(handle, true, sim_world);
}

/// `StopSound` (`secondary` false) and `StopSecondarySound`: the sound stopped and released.
pub fn calamity_stop_sound(c: CastHandle, secondary: bool, sim_world: &mut ee_sim::World) {
    if let Some(node) = sound_of(c, secondary, sim_world) {
        crate::gamecpp::gameops_direct::sound_stop(node);
        calamity_release_sound(c, secondary, sim_world);
    }
}

/// `ReleaseSound` and `ReleaseSecondarySound`: the sound released without stopping it.
fn calamity_release_sound(c: CastHandle, secondary: bool, sim_world: &mut ee_sim::World) {
    if let Some(node) = sound_of(c, secondary, sim_world) {
        node.dereference();
    }
    set_sound_of(c, secondary, None, sim_world);
}

/// The C `%6.6f` (width 6, precision 6).
fn f6(x: f32) -> String {
    format!("{:6.6}", x as f64)
}

/// `DumpOutOfSynch`: the calamity's state in the out-of-sync dump.
pub fn calamity_dump(c: CastHandle, file: ee_base::fs::FileHandle, sim_world: &mut ee_sim::World) {
    let class_enum = cc::kind_number(class_of(c, sim_world).mClassEnum);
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
fn calamity_set_sound(c: CastHandle, node: Option<Node>, secondary: bool, sim_world: &mut ee_sim::World) {
    calamity_stop_sound(c, secondary, sim_world);
    set_sound_of(c, secondary, node, sim_world);
    if let Some(node) = node {
        node.reference();
    }
}

// ---- EECalamityManager

use ee_sim::tech::calamity_record::CalamityClasses;

/// `GetCalamityClass`: the class of the enum, NULL out of range.
pub fn ee_gamecpp_calamity_class_of(index: &CalamityClasses, class_enum: u32) -> Option<CalamityClassHandle> {
    index.class(cc::ClassKey::Index(class_enum))?.handle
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
        install_classes(Vec::new(), sim_world);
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
            let supported = data.mID >= 0 && data.kind().is_some();
            rows.push(supported.then(|| load_class(env.graphic_effects(), &data)));
        }
        install_classes(rows, sim_world);
    }
    let _ = super::db_text::file_close(file);
    result
}

#[cfg(test)]
pub(super) fn install_test_class(fields: EeCalamityClassFields, world: &mut ee_sim::World) -> cc::ClassSnapshot {
    install_classes(vec![Some(CalamityClassRecord { fields, functor: None })], world);
    world.calamity_classes.class(cc::ClassKey::Index(0)).expect("the class just installed")
}

fn class_handles(sim_world: &ee_sim::World) -> Vec<CalamityClassHandle> {
    let classes = &sim_world.calamity_classes;
    let rows = (0..classes.class_count()).filter_map(|row| classes.class(cc::ClassKey::Index(row)));
    rows.filter_map(|class| class.handle).collect()
}

/// The world owns the classes. The ones before them go last, in database order: a sample that both have stays loaded.
fn install_classes(rows: Vec<Option<CalamityClassRecord>>, sim_world: &mut ee_sim::World) {
    let old = class_handles(sim_world);
    let mut install = |record: CalamityClassRecord| {
        let has_contagions = record.functor.is_some();
        let handle = sim_world.calamity_class_records.insert(record);
        let fields = &mut sim_world.calamity_class_records.get_mut(handle).expect("the class just stored").fields;
        // A class's contagions find their numbers under its own handle.
        fields.mFunctor = if has_contagions { handle.raw() } else { 0 };
        cc::ClassSnapshot::read(Some(handle), fields)
    };
    let snapshots = rows.into_iter().map(|row| row.map(&mut install)).collect();
    sim_world.calamity_classes.replace_classes(snapshots);
    release_classes(old, sim_world);
}

fn unload_classes(sim_world: &mut ee_sim::World) -> u32 {
    let old = class_handles(sim_world);
    let count = sim_world.calamity_classes.unload();
    release_classes(old, sim_world);
    count
}

fn release_classes(handles: Vec<CalamityClassHandle>, sim_world: &mut ee_sim::World) {
    for handle in handles {
        let Some(class) = sim_world.calamity_class_records.remove(handle) else { continue };
        if let Some(cc::Release::Sample(sound)) = cc::ClassSnapshot::read(Some(handle), &class.fields).releases() {
            crate::gamecpp::gameops_direct::sound_unload_sample(SoundObjectHandle::from_raw(sound as usize));
        }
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
            let primary = SoundObjectHandle::from_raw(class.mSound);
            let secondary = SoundObjectHandle::from_raw(class.mSecondarySound);
            let sample = if departing && !primary.is_null() { primary } else { secondary };
            play_retained(handle, sample, [sample_volume(sample), 0., 1.], !departing, sim_world);
        }
        UpdateWarpSounds { handle } => {
            let sound = class_sound(handle, true, sim_world);
            if !sound.is_null() {
                calamity_class_update_sound(owner, handle, sound, -1., true, sim_world);
                calamity_class_update_sound(owner, handle, sound, -1., false, sim_world);
            }
        }
        QuakeCamera { handle, volume, minimum, falloff, shake } => {
            super::calamity::quake_camera(owner, handle, volume, minimum, falloff, shake, sim_world);
        }
        QuakeSound { handle, volume } => {
            let sound = class_sound(handle, false, sim_world);
            calamity_class_update_sound(owner, handle, sound, volume, true, sim_world);
        }
        PlayAtTarget { handle } => play_at_target(owner, handle, class_sound(handle, false, sim_world), sim_world),
        StartSound { handle } => play_primary(handle, class_sound(handle, false, sim_world), None, sim_world),
        StartAt { handle, at } => {
            play_primary(handle, class_sound(handle, false, sim_world), Some((owner, at)), sim_world)
        }
        UpdateSound { handle, secondary } => {
            let sound = class_sound(handle, secondary, sim_world);
            if !sound.is_null() {
                // Morale uses the secondary sample's volume after the delay,
                // but both phases adjust the primary node.
                calamity_class_update_sound(owner, handle, sound, -1.0, true, sim_world);
            }
        }
        StartSecondary { handle } => {
            let sound = class_sound(handle, true, sim_world);
            play_retained(handle, sound, [sample_volume(sound), 0.0, 1.0], true, sim_world);
        }
        UpdateSecondary { handle } => {
            let sound = class_sound(handle, true, sim_world);
            if !sound.is_null() {
                calamity_class_update_sound(owner, handle, sound, -1.0, false, sim_world);
            }
        }
        PlaySecondary { handle } => {
            let sound = class_sound(handle, true, sim_world);
            if !sound.is_null() {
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
        let class = classes.class(cc::ClassKey::Handle(cast.links.mClass)).expect("active calamity class");
        text += &calamity_text(cast, cc::kind_number(class.kind));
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
    let released = unload_classes(sim_world);
    crate::gamecpp::gameops_direct::verify(released == n, 690);
}

// ---- EECalamityClass

/// `gUnitPicker.PickUnit(gMouse->mPosition, 0)`: the unit under the mouse, referenced.
#[cfg(not(test))]
fn pick_unit_at_mouse(
    owner: &crate::sim_world::WorldCell,
    sim_world: &mut ee_sim::World,
) -> Option<ee_sim::ids::UnitHandle> {
    let position = crate::rts::mouse::position();
    super::picker::pick_default_at(owner, [position.x, position.y], 0, true, sim_world)
}

/// The tests have no C++ objects: a call is a bug of the test.
#[cfg(test)]
fn pick_unit_at_mouse(
    _: &crate::sim_world::WorldCell,
    _sim_world: &mut ee_sim::World,
) -> Option<ee_sim::ids::UnitHandle> {
    panic!("no C++ picker in the tests")
}

/// `GetDefaultTarget`: a unit class's: the id of the unit under the mouse, -1 if none; -1 for the others.
pub fn ee_gamecpp_calamity_class_default_target(
    session: &crate::sim_world::WorldCell,
    class: &EeCalamityClassFields,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let mut id: i32 = -1;
    if class.mClassEnum.map(cc::target_kind) != Some(cc::TargetKind::Unit) {
        return id;
    }
    if let Some(u) = pick_unit_at_mouse(session, sim_world) {
        id = super::records::with_unit_in(u, |unit| unit.rts.mUnitID as i32, sim_world);
        super::unit_dereference(session, u, sim_world);
    }
    id
}

/// `GetMedia`: the class's effects (whether set, duration, size, delay) for the Rust tables.
fn media(
    table: &ee_sim::world::graphic_effects::GraphicEffects,
    class: &EeCalamityClassFields,
) -> EeCalamityClassMedia {
    let mut m = EeCalamityClassMedia::default();
    let effects = [class.mGraphicEffect1, class.mGraphicEffect2, class.mGraphicEffect3, class.mGraphicEffect4];
    for (i, &e) in effects.iter().enumerate() {
        if e == 0 {
            continue;
        }
        m.present[i] = true;
        let fields = table.read(e, |r| r.fields).unwrap_or_default();
        m.duration[i] = fields.mDuration as u32;
        m.size[i] = fields.mSize;
        m.time1[i] = fields.mTime1 as u32;
    }
    m
}

/// `Initialize`: the common fields, the class's effects and sounds fetched as it fetched them, its numbers, its
/// contagion functor (ee_tech calamity_class.rs).
fn load_class(table: &ee_sim::world::graphic_effects::GraphicEffects, data: &EeCalamityData) -> CalamityClassRecord {
    let mut k = EeCalamityClassFields::default();
    cc::initialize_base(&mut k, data);
    let ids = [
        data.mGraphicEffectID1,
        data.mGraphicEffectID2,
        data.mGraphicEffectID3,
        data.mGraphicEffectID4,
        data.mSoundID,
        data.mSecondarySoundID,
    ];
    for (i, &id) in ids.iter().enumerate() {
        if !data.kind().is_some_and(|kind| cc::get_mode(kind, i).accepts(id)) {
            continue;
        }
        let sound = || crate::gamecpp::gameops_direct::sound_object_get(id as u32).raw();
        match i {
            0 => k.mGraphicEffect1 = table.get(id as u32),
            1 => k.mGraphicEffect2 = table.get(id as u32),
            2 => k.mGraphicEffect3 = table.get(id as u32),
            3 => k.mGraphicEffect4 = table.get(id as u32),
            4 => k.mSound = sound(),
            _ => k.mSecondarySound = sound(),
        }
    }
    let media = media(table, &k);
    cc::fill(&mut k, data, &media);
    let functor = data
        .kind()
        .and_then(cc::functor_kind)
        .map(|kind| ContagionFunctor::from_fields(&k, EeContagionFunctorFields::new(&k, kind)));
    CalamityClassRecord { fields: k, functor }
}

/// The Windows `max(a, b)`: `(a > b) ? a : b`.
fn wmax(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

fn sample_volume(sound: SoundObjectHandle) -> f32 {
    if sound.is_null() {
        0.0
    } else {
        super::gameops_direct::so_volume(sound)
    }
}

fn projected_sound(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    sound: SoundObjectHandle,
    at: Ge3DPoint,
    sim_world: &ee_sim::World,
) -> [f32; 3] {
    ee_sim::units::uu_ffi::compute_sound_in(sample_volume(sound), [at.x, at.y, at.z], sim_world)
}

/// Update a retained node at the order's target. The original projection
/// ignored class falloff and allowed an explicit volume override.
pub fn calamity_class_update_sound(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    c: CastHandle,
    sound: SoundObjectHandle,
    volume: f32,
    primary: bool,
    sim_world: &ee_sim::World,
) {
    let at = super::records::calamity(c, sim_world).links.mTargetLocation;
    let Some(node) = sound_of(c, !primary, sim_world) else { return };
    let [mut vol, pan, pitch] = projected_sound(owner, sound, at, sim_world);
    if volume != -1.0 {
        vol = if 1.0 < volume { 1.0 } else { wmax(0.0, volume) };
    }
    crate::gamecpp::gameops_direct::so_set_params(node, [vol, pan, pitch]);
}

/// Position a start sound before acquiring its node. Positional starts also
/// record the projected volume and pan when no sample can be played.
pub(super) fn play_primary(
    handle: CastHandle,
    sound: SoundObjectHandle,
    position: Option<(&crate::sim_world::WorldCell, Ge3DPoint)>,
    sim_world: &mut ee_sim::World,
) {
    let params = if let Some((owner, at)) = position {
        const CAL_C_START_SOUND: i32 = 2;
        let params = projected_sound(owner, sound, at, sim_world);
        owner.order_capture.start_event(CAL_C_START_SOUND, 0, 0, params[0], params[1]);
        params
    } else {
        [sample_volume(sound), 0.0, 1.0]
    };
    play_retained(handle, sound, params, false, sim_world);
}

/// Keep teleport's arrival node independently of its departure node. Both
/// slots take their own reference before releasing the playback reference.
fn play_retained(
    handle: CastHandle,
    sound: SoundObjectHandle,
    params: [f32; 3],
    secondary: bool,
    sim_world: &mut ee_sim::World,
) {
    let node = if sound.is_null() { None } else { super::gameops_direct::so_play_node(sound, params) };
    calamity_set_sound(handle, node, secondary, sim_world);
    if let Some(retained) = sound_of(handle, secondary, sim_world) {
        retained.dereference();
    }
}

/// Meteor audio is spatialized at the target and never owns a looping node.
fn play_at_target(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    handle: CastHandle,
    sound: SoundObjectHandle,
    sim_world: &ee_sim::World,
) {
    if !sound.is_null() {
        let params =
            projected_sound(owner, sound, super::records::calamity(handle, sim_world).links.mTargetLocation, sim_world);
        crate::gamecpp::gameops_direct::so_play_once(sound, params);
    }
}

pub(super) fn cast(c: Option<CastHandle>, sim_world: &ee_sim::World) -> Cast {
    let Some(c) = c else { return Cast::default() };
    let head = super::records::calamity(c, sim_world);
    Cast { caster: head.links.mCasterUnit, player: head.fields.mPlayerNumber, target: head.links.mTargetLocation }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::game_ids::EECalamityEnum as Calamity;

    #[test]
    fn special_location_is_active_without_an_output_consumer() {
        use ee_sim::tech::calamity_record::{CastOrder, CastTarget};
        let owner = crate::sim_world::WorldCell::isolated();
        let shared = owner.shared();
        let env = &shared.environment;
        let db = &env.calamities;
        let fields =
            EeCalamityClassFields { mClassEnum: Some(Calamity::kCalamitySpecialLocation), ..Default::default() };
        let class = owner.update(std::panic::Location::caller(), |world| install_test_class(fields, world));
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
            assert_eq!((head.links.mClass, head.fields.mPlayerNumber), (class.handle, 4));
            assert_eq!(head.links.mTargetLocation.x, 0.5);
        });
        (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| db.destroy_orders(&owner, sim_world));
        assert_eq!(owner.inspect(std::panic::Location::caller(), |world| world.active_casts.active_count()), 0);
        assert_eq!(owner.update(std::panic::Location::caller(), unload_classes), 1);
    }

    #[test]
    fn orders_without_samples_never_play_or_release_a_missing_node() {
        let sim_world = &mut ee_sim::World::new();
        use ee_sim::tech::calamity_record::OrderMedia::*;
        let owner = crate::sim_world::WorldCell::isolated();
        let class = install_test_class(
            EeCalamityClassFields { mClassEnum: Some(Calamity::kCalamityMorale), mID: 0, ..Default::default() },
            sim_world,
        );
        let mut record = Box::new(ee_sim::world::heads::CalamityHead::empty());
        record.links.mClass = class.handle;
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
            assert_eq!(sound_of(handle, false, sim_world), None);
            assert_eq!(sound_of(handle, true, sim_world), None);
        }
    }

    #[test]
    fn a_silent_teleport_arrival_preserves_the_departure_node() {
        let sim_world = &mut ee_sim::World::new();
        use ee_sim::tech::calamity_record::OrderMedia;
        let owner = crate::sim_world::WorldCell::isolated();
        let class = install_test_class(
            EeCalamityClassFields { mClassEnum: Some(Calamity::kCalamityTeleport), mID: 0, ..Default::default() },
            sim_world,
        );
        let mut record = Box::new(ee_sim::world::heads::CalamityHead::empty());
        record.links.mClass = class.handle;
        let kept = std::num::NonZeroUsize::new(42).map(SoundNode);
        record.links.mSound = kept;
        let (handle, _) = sim_world.active_casts.activate_order(record, &class);
        for request in [OrderMedia::StartSecondary { handle }, OrderMedia::UpdateSecondary { handle }] {
            present_order(&owner, request, sim_world);
            assert_eq!(sim_world.active_casts.head(handle).links.mSound, kept);
            assert_eq!(sim_world.active_casts.head(handle).links.mSecondarySound, None);
        }
    }

    #[test]
    fn cloak_stop_only_touches_the_primary_slot_before_retirement() {
        let sim_world = &mut ee_sim::World::new();
        use ee_sim::tech::calamity_record::OrderMedia;
        let owner = crate::sim_world::WorldCell::isolated();
        let class = install_test_class(
            EeCalamityClassFields { mClassEnum: Some(Calamity::kCalamityAreaEffect), mID: 0, ..Default::default() },
            sim_world,
        );
        let mut record = Box::new(ee_sim::world::heads::CalamityHead::empty());
        record.links.mClass = class.handle;
        let kept = std::num::NonZeroUsize::new(42).map(SoundNode);
        record.links.mSecondarySound = kept;
        let (handle, _) = sim_world.active_casts.activate_order(record, &class);
        present_order(&owner, OrderMedia::StopPrimary { handle }, sim_world);
        assert_eq!(sim_world.active_casts.head(handle).links.mSecondarySound, kept);
    }

    #[test]
    fn restored_disasters_keep_their_keys_until_retirement() {
        let owner = crate::sim_world::WorldCell::isolated();
        let shared = owner.shared();
        let env = &shared.environment;
        let db = &env.calamities;
        let rows = [
            Calamity::kCalamityEarthquake,
            Calamity::kCalamityHurricane,
            Calamity::kCalamityVolcano,
            Calamity::kCalamityMeteorStorm,
        ]
        .map(|kind| {
            let fields = EeCalamityClassFields { mClassEnum: Some(kind), ..Default::default() };
            Some(CalamityClassRecord { fields, functor: None })
        });
        let handles = owner.update(std::panic::Location::caller(), |world| {
            install_classes(rows.into(), world);
            class_handles(world)
        });
        let mut list = Vec::new();
        for handle in handles {
            let mut record = ee_sim::world::heads::CalamityHead::empty();
            record.links.mClass = Some(handle);
            list.push(Some(record));
        }
        let mut list = (&owner as &dyn ee_sim::world::game_hooks::GameWorld)
            .update(|sim_world| ee_sim::tech::calamity_record::RepairedCasts::repair(&owner, list, sim_world));
        let expected: Vec<_> = list.handles().into_iter().flatten().collect();
        (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| list.install(&owner, db, sim_world));
        assert_eq!(list.handles(), [None; 4]);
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
        assert_eq!(owner.update(std::panic::Location::caller(), unload_classes), 4);
    }

    #[test]
    fn restored_conscription_retires_without_gameplay_or_media_callbacks() {
        let owner = crate::sim_world::WorldCell::isolated();
        let shared = owner.shared();
        let env = &shared.environment;
        let db = &env.calamities;
        let fields = EeCalamityClassFields { mClassEnum: Some(Calamity::kCalamityConscription), ..Default::default() };
        let class = owner.update(std::panic::Location::caller(), |world| install_test_class(fields, world));
        let handle = class.handle;
        let make = || {
            let mut record = ee_sim::world::heads::CalamityHead::empty();
            record.links.mClass = handle;
            Some(record)
        };
        let mut list = (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| {
            ee_sim::tech::calamity_record::RepairedCasts::repair(&owner, vec![make(), None, make()], sim_world)
        });
        let ids = list.handles();
        assert_eq!(ids[1], None);
        let expected = [ids[0].unwrap(), ids[2].unwrap()];
        (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| list.install(&owner, db, sim_world));
        assert_eq!(list.handles(), [None; 3]);
        assert_eq!(
            owner.inspect(std::panic::Location::caller(), |world| world.active_casts.active_handles()),
            expected
        );
        let mut tick = ee_sim::tech::calamity_record::CalamityTick::begin(db, 10.);
        (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| tick.advance(&owner, sim_world));
        assert_eq!(owner.inspect(std::panic::Location::caller(), |world| world.active_casts.active_count()), 0);
        assert_eq!(owner.update(std::panic::Location::caller(), unload_classes), 1);
    }

    #[test]
    fn a_class_and_its_contagions_go_with_the_world_that_loaded_them() {
        let (mut first, mut second) = (ee_sim::World::new(), ee_sim::World::new());
        // the plague
        let plague = CalamityClassRecord {
            fields: EeCalamityClassFields { mClassEnum: Some(Calamity::kCalamityPlague), ..Default::default() },
            functor: Some(ContagionFunctor::default()),
        };
        for world in [&mut first, &mut second] {
            install_classes(vec![None, Some(plague)], world);
        }
        let [handle] = class_handles(&first)[..] else { panic!("one class") };
        let row = first.calamity_classes.class(cc::ClassKey::Handle(Some(handle))).unwrap();
        assert_eq!(first.calamity_classes.class_index(row.handle), Some(1));
        assert_eq!(row.functor_handle.map(|functor| functor.raw()), Some(handle.raw()));
        // Another load of the same table: new handles, and nothing of the old one is left.
        install_classes(vec![None, Some(plague)], &mut first);
        assert!(first.calamity_class_records.get(handle).is_none());
        let [next] = class_handles(&first)[..] else { panic!("one class") };
        assert_eq!(unload_classes(&mut first), 2);
        assert!(!first.calamity_classes.loaded() && first.calamity_class_records.get(next).is_none());
        let [other] = class_handles(&second)[..] else { panic!("one class") };
        assert!(second.calamity_class_records.get(other).unwrap().functor.is_some());
        assert_eq!(unload_classes(&mut second), 2);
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
