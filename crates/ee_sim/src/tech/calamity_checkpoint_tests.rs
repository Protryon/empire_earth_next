use super::*;
use crate::ids::CalamityClassHandle;
use crate::ids::CalamityId;
use crate::save_versions::SaveVersion;
use crate::tech::{calamity_class::ClassSnapshot, calamity_record::checksum};
use crate::world::{game_hooks::WorldStore, Unit};

fn insert(world: &mut World, id: u32) -> (UnitId, UnitHandle) {
    let mut unit = Box::new(Unit::new(true));
    unit.rts.unit_id = id;
    let (key, handle) = world.units_mut().insert(unit, false);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    (key, handle)
}

fn classes(base: u64) -> [ClassSnapshot; 2] {
    [
        ClassSnapshot {
            handle: CalamityClassHandle::from_u64(base),
            kind: Some(Calamity::kCalamityHurricane),
            ..Default::default()
        },
        ClassSnapshot {
            handle: CalamityClassHandle::from_u64(base + 1),
            kind: Some(Calamity::kCalamityLeprosy),
            functor: Some(Default::default()),
            functor_handle: CalamityClassHandle::from_u64(base + 2),
            class_flags: 8,
            ..Default::default()
        },
    ]
}

fn setup(base: u64) -> World {
    let mut world = World::new();
    world.skip_handles(base as u32);
    let [storm, infection] = classes(base);
    world.calamity_classes.replace_classes(vec![None, Some(storm), Some(infection)]);
    world
}

fn source() -> WorldStore {
    let mut world = setup(100);
    let [storm, infection] = classes(100);
    let (caster_key, caster) = insert(&mut world, 71);
    let (target_key, target) = insert(&mut world, u32::MAX);
    let mut head = Box::new(CalamityHead::empty());
    head.links.class = storm.handle;
    head.links.target_unit = Some(target);
    head.fields.has_target_unit = true;
    head.fields.time_alive = 900.;
    head.fields.int_place_holder1 = -55;
    head.links.sound = std::num::NonZeroUsize::new(777).map(crate::units::audio::SoundNode);
    head.links.secondary_sound = std::num::NonZeroUsize::new(888).map(crate::units::audio::SoundNode);
    head.links.effect_handle.value = 91;
    head.links.target_location = Ge3DPoint::new(3., 4., 5.);
    head.tail.tile_place_holder1 = EeCalamityTile { x: 7, y: 11 };
    head.tail.effect_generation.push(49);
    world.units_mut().add_holder(target_key).unwrap();
    world.active_casts.activate_order(head, &storm);
    assert_eq!(CalamityCheckpoint::capture(&world), Err(Error::UnregisteredUnit));
    world.units_mut().get_mut(target_key).unwrap().rts.unit_id = 82;
    let mut head = Box::new(CalamityHead::empty());
    head.links.class = infection.handle;
    head.fields.int_place_holder1 = 12;
    head.links.caster_unit = Some(caster);
    head.fields.originating_unit_id = 71;
    world.units_mut().add_holder(caster_key).unwrap();
    let (cast, _) = world.active_casts.activate_order(head, &infection);
    world.contagions.next_id = 17;
    let fields = EeContagionHelperFields { helper_id: 12, time_since_last_spread: 18., time_since_last_update: 67. };
    for key in [target_key, caster_key, target_key] {
        world.units_mut().add_holder(key).unwrap();
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.complex.calamity_flags = 8;
    }
    world.contagions.stage_helper(fields, &infection, cast, vec![target, caster, target]);
    WorldStore::new(world)
}

#[test]
fn delayed_id_and_contagion_membership_survive_a_change_of_arena() {
    let sim_world = &mut crate::World::new();
    let src = source();
    let checkpoint = src.inspect(CalamityCheckpoint::capture).unwrap();
    let checkpoint = CalamityCheckpoint::decode(&checkpoint.encode(sim_world).unwrap()).unwrap();
    let storm = &checkpoint.orders[0];
    assert_eq!(storm.fields.target_unit_id, u32::MAX);
    assert_eq!(storm.target, Some(SavedUnitId::new(82)));
    let mut dest = setup(500);
    let (target_key, target) = insert(&mut dest, 82);
    let (caster_key, caster) = insert(&mut dest, 71);
    dest.units_mut().mark_dying(target_key);
    let dst = WorldStore::new(dest);
    dst.update(|world| checkpoint.restore(world)).unwrap();
    assert_eq!(dst.inspect(CalamityCheckpoint::capture).unwrap(), checkpoint);
    let (_, _, before, old_links) = src.inspect(|w| w.active_casts.order(0).unwrap());
    dst.inspect(|world| {
        let db = &world.active_casts;
        let (_, _, fields, links) = db.order(0).unwrap();
        assert_eq!(links.class, Some(CalamityClassHandle::fixture(500)));
        assert_ne!(links.target_unit, old_links.target_unit);
        assert_eq!(links.target_unit, Some(target));
        assert_eq!((links.sound, links.secondary_sound, links.effect_handle.value), (None, None, 0));
        assert_eq!(checksum(&fields, [3., 4., 5.], [7, 11]), checksum(&before, [3., 4., 5.], [7, 11]));
        let (second, _, _, links) = db.order(1).unwrap();
        assert_eq!(links.class, Some(CalamityClassHandle::fixture(501)));
        assert_eq!(links.caster_unit, Some(caster));
        let helper = world.contagions.helper(12).unwrap();
        assert_eq!(helper.calamity, Some(second));
        assert_eq!(helper.functor, Some(CalamityClassHandle::fixture(502)));
        assert_eq!(helper.units, [target, caster, target]);
        assert_eq!(world.units().holders(caster_key), Some(3));
        assert_eq!(world.units().holders(target_key), Some(4));
        assert_eq!(world.units().get(target_key).unwrap().complex.calamity_flags, 8);
    });
    assert_eq!(dst.update(|w| checkpoint.restore(w)), Err(Error::DestinationOccupied));
    assert!(dst.update(World::take_outputs).is_none());
}

#[test]
fn failing_the_last_link_preserves_the_destination_and_every_holder() {
    let mut checkpoint = source().inspect(CalamityCheckpoint::capture).unwrap();
    let mut world = setup(500);
    world.contagions.next_id = 9;
    let (caster, _) = insert(&mut world, 71);
    let (target, _) = insert(&mut world, 82);
    let absent = SavedUnitId::new(83);
    checkpoint.helpers[0].units.push(absent);
    assert_eq!(checkpoint.restore(&mut world), Err(Error::MissingUnit(absent)));
    insert(&mut world, 83);
    insert(&mut world, 83);
    assert_eq!(checkpoint.restore(&mut world), Err(Error::AmbiguousUnit(absent)));
    checkpoint.helpers[0].units.pop();
    checkpoint.helpers[0].order = 0;
    assert_eq!(checkpoint.restore(&mut world), Err(Error::InvalidHelper(12)));
    checkpoint.helpers[0].order = 1;
    checkpoint.orders[1].calamity = CalamityId::new(0);
    assert_eq!(checkpoint.restore(&mut world), Err(Error::MissingClass));
    assert_eq!(world.contagions.next_id, 9);
    assert_eq!(world.contagions.helpers().len(), 0);
    assert_eq!(world.active_casts.active_count(), 0);
    for key in [target, caster] {
        assert_eq!(world.units().holders(key), Some(1));
        assert_eq!(world.units().get(key).unwrap().complex.calamity_flags, 0);
    }
}

#[test]
fn camera_projection_does_not_enter_an_earthquake_checkpoint() {
    let class = ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(101)),
        kind: Some(Calamity::kCalamityEarthquake),
        ..Default::default()
    };
    let session = |factor, at| {
        let mut world = World::new();
        let db = &world.shared.environment.calamities;
        world.calamity_classes.replace_classes(vec![Some(class)]);
        let mut head = Box::new(CalamityHead::empty());
        head.links.class = Some(CalamityClassHandle::fixture(101));
        head.fields.epicenter_factor = factor;
        head.links.shake_location = at;
        head.links.target_location = Ge3DPoint::new(2., 3., 0.);
        world.active_casts.activate_order(head, &class);
        world
    };
    let camera = Ge3DPoint::new(100., -14., 3.);
    let live = session(0.2, camera);
    let offline = session(1., Ge3DPoint::default());
    let saved = CalamityCheckpoint::capture(&live).unwrap();
    assert_eq!(saved, CalamityCheckpoint::capture(&offline).unwrap());
    let (_, _, fields, links) = live.active_casts.order(0).unwrap();
    assert_eq!(fields.epicenter_factor, 0.2);
    assert_eq!(links.shake_location, camera);
    let mut restored = World::new();
    restored.calamity_classes.replace_classes(vec![Some(class)]);
    saved.restore(&mut restored).unwrap();
    let (_, _, fields, links) = restored.active_casts.order(0).unwrap();
    assert_eq!(fields.epicenter_factor, 1.);
    assert_eq!(links.shake_location, Ge3DPoint::default());
    assert_eq!(links.target_location, Ge3DPoint::new(2., 3., 0.));
}

#[test]
fn portable_cast_stream_requires_complete_well_formed_records() {
    let sim_world = &mut crate::World::new();
    let checkpoint = source().inspect(CalamityCheckpoint::capture).unwrap();
    let bytes = checkpoint.encode(sim_world).unwrap();
    assert_eq!(CalamityCheckpoint::decode(&bytes).unwrap(), checkpoint);
    for len in 0..bytes.len() {
        assert!(CalamityCheckpoint::decode(&bytes[..len]).is_err(), "accepted prefix {len}");
    }
    let mut bad = bytes.clone();
    bad[4] = 2;
    assert_eq!(CalamityCheckpoint::decode(&bad), Err(Error::InvalidBytes));
    bad.clone_from(&bytes);
    bad[5..9].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(CalamityCheckpoint::decode(&bad), Err(Error::InvalidBytes));
    bad.clone_from(&bytes);
    bad.push(0);
    assert_eq!(CalamityCheckpoint::decode(&bad), Err(Error::InvalidBytes));

    let mut one = checkpoint;
    one.orders.truncate(1);
    one.helpers.clear();
    let mut bytes = one.encode(sim_world).unwrap();
    // Last order flag, followed by zero helpers and the next helper ID.
    let flag = bytes.len() - 9;
    bytes[flag] = 2;
    assert_eq!(CalamityCheckpoint::decode(&bytes), Err(Error::InvalidBytes));
    bytes[flag] = 0;
    assert_eq!(CalamityCheckpoint::decode(&bytes), Err(Error::InvalidOrder));
}

#[test]
fn native_spells_keep_helper_slots_through_missing_units_and_preserve_member_order() {
    fn words(out: &mut Vec<u8>, values: &[u32]) {
        out.extend(values.iter().flat_map(|n| n.to_le_bytes()));
    }
    let mut world = setup(100);
    let mut player = Box::new(crate::world::Player::new());
    for id in [71, 82] {
        let (_, handle) = insert(&mut world, id);
        player.buckets[id as usize].first = Some(handle);
        player.buckets[id as usize].count = 1;
    }
    world.set_player(crate::ids::PlayerId::new(0).unwrap(), player);
    let mut bytes = 3u32.to_le_bytes().to_vec();
    for (caster, helper) in [(71, 10), (73, 11), (82, 12)] {
        // Native rectangle, location and camera, then a generation vector.
        for v in 1..=10 {
            bytes.extend((v as f32).to_le_bytes());
        }
        words(&mut bytes, &[1, 42, u32::MAX, 2]);
        words(&mut bytes, &[1f32.to_bits(), 0, 0, 0, helper, 0, 23f32.to_bits(), caster, 0, 0, 0]);
        words(&mut bytes, &[13, 15, 104]);
        bytes.extend([0, 0, 1, 1, 0]);
    }
    words(&mut bytes, &[3]);
    for slot in [2, 1, 0] {
        words(&mut bytes, &[slot, 4, 82, 73, 71, 82, 10 + slot, 19f32.to_bits(), 31f32.to_bits()]);
    }
    words(&mut bytes, &[11]);
    let decode = |bytes: &[u8]| CalamityCheckpoint::from_native(&world, bytes, SaveVersion::minor(283));
    for end in 0..bytes.len() {
        assert!(decode(&bytes[..end]).is_err());
    }
    let archive = decode(&bytes).unwrap();
    bytes.push(0);
    assert!(decode(&bytes).is_err());
    assert_eq!(archive.next_helper_id, 12);
    assert_eq!(archive.orders.len(), 2);
    assert_eq!(archive.orders[0].fields.int_place_holder1, 10);
    assert_eq!(archive.orders[1].fields.int_place_holder1, 12);
    let order = &archive.orders[0];
    assert_eq!(order.rectangle, GeRectangle { left: 1., top: 2., right: 3., bottom: 4. });
    assert_eq!(order.location, Ge3DPoint::new(5., 6., 7.));
    assert_eq!(order.generations, [0, 0, 0, 0, 0, 0, 42]);
    assert_eq!(order.tile, EeCalamityTile { x: 13, y: 15 });
    assert_eq!(archive.helpers.len(), 2);
    assert_eq!(archive.helpers[0].order, 1);
    assert_eq!(archive.helpers[1].order, 0);
    assert_eq!(archive.helpers[0].units, [82, 71, 82].map(SavedUnitId::new));
    // The save's record of a dead caster keeps its cast.
    let ghost = crate::units::world_save::EeUnitsWorldGhost { id: 73, ..Default::default() };
    bytes.pop();
    crate::units::world_save::install_ghost_records(&mut world, vec![ghost]);
    let with_dead = CalamityCheckpoint::from_native(&world, &bytes, SaveVersion::minor(283)).unwrap();
    assert_eq!(with_dead.orders.len(), 3);
    assert_eq!(with_dead.held_units().collect::<Vec<_>>(), [71, 73, 82].map(SavedUnitId::new));
    archive.restore(&mut world).unwrap();
    assert_eq!(CalamityCheckpoint::capture(&world).unwrap(), archive);
    assert!(!world.has_outputs());
}
