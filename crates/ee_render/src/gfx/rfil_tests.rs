use super::*;
use crate::renderer::textures::AnimatedTextureId;

#[test]
fn fnv_and_names() {
    // FNV-1a's published values
    assert_eq!(fnv(b"", FNV_BASIS), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv(b"a", FNV_BASIS), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(text32(None), 0);
    assert_eq!(text32(Some(b"a")), 0x8601_ec8c);
}

#[test]
fn pointers_are_named_by_first_use_in_the_record() {
    let mut w = Writer::default();
    assert_eq!((w.order(0x50), w.order(0x40), w.order(0x50), w.order(0)), (1, 2, 1, 0));
    let mut d = Digest::new(&mut w);
    d.pointer(0x40, 7);
    d.pointer(0, 7);
    let mut expect = FNV_BASIS;
    for v in [2u32, 7, 0, 0] {
        expect = fnv(&v.to_le_bytes(), expect);
    }
    assert_eq!(d.hash, expect);
}

#[test]
fn frame_class_names_keep_live_types_and_zero_retired_handles() {
    let mut world = ee_sim::World::new();
    let slot = ee_sim::ids::ClassId::new(6);
    let retired = world.unit_classes_mut().insert(slot, ee_sim::world::UnitClass::new());
    let mut class = ee_sim::world::UnitClass::new();
    class.fields.mUnitType = 77;
    let live = world.unit_classes_mut().insert(slot, class);
    let names = ClassNames::capture(&world, [retired, live, live]);
    drop(world);
    assert_eq!(names.name(Some(retired)), 0);
    assert_eq!(names.name(None), 0);
    assert_eq!(names.name(Some(live)), 77);
}

#[test]
fn pool_indices() {
    assert_eq!(pool_index(None::<UnitSlot>, 4), -1);
    assert_eq!(pool_index(Some(UnitSlot(0)), 4), 0);
    assert_eq!(pool_index(Some(ObjectSlot(3)), 4), 3);
    assert_eq!(pool_index(Some(ObjectSlot(4)), 4), -2);
}

#[test]
fn texture_maps_name_keys_by_their_lowest_entry() {
    // key 0x9 (entries 3, 1) and key 0x5 (entry 2), in the map's (id) order: 0x5 first
    let entry = |key, slot| EeGfxRfilPair { texture: AnimatedTextureId::from_raw(key), slot: UnitSlot(slot) };
    let entries = [entry(0x5, 2), entry(0x9, 3), entry(0x9, 1)];
    let mut w = Writer::default();
    texture_map(&mut w, &entries, 4);
    let words: Vec<i32> = w.data.chunks(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect();
    // key 0x9 is named 1 and goes first, its entries in the map's order; then key 0x5 (named 2)
    assert_eq!(words, vec![3, 1, 3, 1, 1, 2, 2]);
}

#[test]
fn a_frame_of_objects_writes_its_keys_pools_and_lists() {
    let shadow = EeGfxFillObject {
        location: [1.0, 2.0, 3.0],
        object: ee_sim::world::unit_class_fields::GraphicObjectHandle::NONE,
        model_scale: 1.0,
        selection_size: 0.0,
        scale: 0.5,
        f1c: 0.0,
        health: 1.0,
        opacity: 0.25,
        fraction: 0.75,
        model_index: 2,
        current_frame: 3,
        next_frame: 4,
        is_fogged: true,
        gap: [0; 3],
    };
    let shadows = [shadow];
    let map = [EeGfxRfilPair { texture: AnimatedTextureId::from_raw(0x77), slot: ObjectSlot(0) }];
    let selected = [ObjectSlot(0)];
    let ids: [u32; 2] = [5, 9];
    let mut object_maps: [EeGfxRfilPairs<ObjectSlot>; 3] = Default::default();
    object_maps[2] = std::sync::Arc::new(map.to_vec());
    let frame = EeGfxRfilFrame {
        frame: 11,
        ticks: 22,
        sway: 33,
        yaw: 1.5,
        world_transformation: GeTransformation::IDENTITY,
        flags: 5,
        picked: -1,
        world_key: 0x1234,
        fighting: 2.0,
        unit_count: 3.0,
        units: &[],
        shadows: &shadows,
        unit_maps: Default::default(),
        object_maps,
        selected_units: &[],
        selected_objects: &selected,
        selected_unit: None,
        selected_object: Some(ObjectSlot(0)),
        label_unit: None,
        label_name: &[],
        picked_ids: &ids,
        ghosts: &[],
        lines: &[],
        graphics: None,
    };
    let data = record(&Default::default(), &ClassNames::default(), &frame);
    assert!(std::ptr::eq(frame.object(selected[0]).unwrap(), &shadows[0]));
    assert!(frame.object(ObjectSlot(1)).is_none() && frame.unit(UnitSlot(0)).is_none());
    let mut w = Writer::default();
    for v in [11u32, 22, 33] {
        w.u32(v);
    }
    w.f32(1.5);
    w.u64(fnv(&transformation_bytes(&GeTransformation::IDENTITY), FNV_BASIS));
    w.u32(5);
    w.i32(-1);
    w.u64(0x1234);
    w.f32(2.0);
    w.f32(3.0);
    w.u32(0);
    w.u32(1);
    w.f32(0.25);
    w.f32(0.75);
    let mut expect = Writer::default();
    let digest = shadow_digest(None, &mut expect, &shadow);
    w.u64(digest);
    for _ in 0..5 {
        w.u32(0);
    }
    for v in [1, 0, 0] {
        w.i32(v);
    }
    w.u32(0);
    w.u32(1);
    w.i32(0);
    for v in [-1, 0, -1] {
        w.i32(v);
    }
    w.u32(0);
    for v in [2u32, 5, 9, 0, 0] {
        w.u32(v);
    }
    assert_eq!(data, w.data);
}
