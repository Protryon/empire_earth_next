//! A checkpoint between creations must preserve which stale contact
//! position the next allocation inherits, even on an empty map.
use ee_sim::{units::tick_driver::offline::UnitArchive, world::Unit, World};

fn retired() -> World {
    let mut world = World::new();
    let units = world.units_mut();
    assert!(units.set_pool_size(2, 3));
    let [a, b, c, d] = [10., 20., 30., 40.].map(|x| {
        let (id, _) = units.insert(Box::new(Unit::new(true)), true);
        let p = &mut units.get_mut(id).unwrap().complex.mInitialContactLocation;
        p.x = x;
        p.y = -x;
        p.z = -0.;
        id
    });
    // Free two chunks, switch back to the first, then leave it current.
    for id in [d, c, a, b] {
        units.remove(id).unwrap();
    }
    world
}

fn next_contacts(world: &mut World) -> [[u32; 3]; 7] {
    std::array::from_fn(|_| {
        let units = world.units_mut();
        let (id, _) = units.insert(Box::new(Unit::new(true)), true);
        let p = units.get(id).unwrap().complex.mInitialContactLocation;
        [p.x, p.y, p.z].map(f32::to_bits)
    })
}

#[test]
fn contact_stacks_replay_across_chunk_growth_overflow_and_in_place_rewind() {
    let mut source = retired();
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEUB");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = World::new();
    archive.install(&mut dest).unwrap();
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    // Dirty a free slot and rewind with no live units.
    let (key, _) = dest.units_mut().insert(Box::new(Unit::new(true)), true);
    dest.units_mut().get_mut(key).unwrap().complex.mInitialContactLocation.x = 777.;
    dest.units_mut().remove(key).unwrap();
    archive.restore(&mut dest).unwrap();
    let expected = next_contacts(&mut source);
    // The original allocator skips the newest chunk when scanning. It
    // grows a third chunk before reusing c and d, then overflows.
    assert_eq!(expected.map(|p| f32::from_bits(p[0])), [20., 10., 0., 0., 30., 40., 0.]);
    assert_eq!(next_contacts(&mut dest), expected);
}

#[test]
fn malformed_pool_layouts_fail_before_installation() {
    let bytes = UnitArchive::capture(&retired()).unwrap().encode().unwrap();
    // EEUB + empty EEU1 roster (magic, scope, count) + allocation mode.
    let start = 4 + 4 + 1 + 4 + 1;
    // Header is size, limit, chunk count, current chunk. Chunk 0 starts
    // with a count and two (slot,x,y,z) tuples.
    for (offset, value) in [(0, u32::MAX), (4, 1), (12, 2), (16, 3), (20, 2), (36, 1)] {
        let mut invalid = bytes.clone();
        invalid[start + offset..start + offset + 4].copy_from_slice(&value.to_le_bytes());
        assert!(UnitArchive::decode(&invalid).is_err(), "{offset}");
    }
    assert!(UnitArchive::decode(&bytes[..bytes.len() - 1]).is_err());
}

#[test]
fn live_pool_slot_and_overflow_rebind_by_saved_identity_across_seats() {
    use ee_sim::{
        ids::{ClassId, PlayerId, SavedUnitId},
        units::{
            kinds::EE_OBJECT_COMPLEX_UNIT,
            player_objects::UnitPtrHandle,
            tick_driver::offline::{Roster, Seat},
        },
        world::UnitClass,
    };
    let seats = [1, 2].map(|n| PlayerId::new(n).unwrap());
    let ids = seats.map(|p| SavedUnitId::from_parts(p, 7));
    let class = ClassId::new(12);
    let ready = || {
        let mut world = World::new();
        Roster { seats: seats.map(Seat::human).into(), teams: vec![] }.install(&mut world).unwrap();
        let mut data = UnitClass::new();
        data.fields.mUnitType = 12;
        data.fields.mIsComplex = 1;
        world.unit_classes_mut().insert(class, data);
        world
    };
    let mut source = ready();
    assert!(source.units_mut().set_pool_size(1, 1));
    // The higher ID owns the only reusable slot. The lower ID overflows
    // and is allocated first during installation.
    for i in [1, 0] {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mPlayer = Some(seats[i]);
        unit.rts.mUnitID = ids[i].raw();
        unit.rts.mIsValid = true;
        unit.unit.mUnitClass = Some(class);
        unit.unit.mHitPoints = 40;
        let (key, handle) = source.units_mut().insert(unit, true);
        source.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        source.units_mut().register_saved_id(ids[i], key);
        let owner = source.player_mut(seats[i]).unwrap();
        owner.rts.mUnitCount = 1;
        owner.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
        owner.objects.mLastUnit = owner.objects.mFirstUnit;
        owner.buckets[7].first = handle as usize;
        owner.buckets[7].count = 1;
    }
    assert!(UnitArchive::capture_player(&source, seats[0]).is_err());
    let bytes = UnitArchive::capture_roster(&source).unwrap().encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    // Encoded owners are sorted, each followed by a flat slot number or
    // u32::MAX. Neither aliasing slot zero nor losing its owner is valid.
    for (back, slot) in [(12, 0u32), (4, u32::MAX)] {
        let mut bad = bytes.clone();
        let offset = bad.len() - back;
        bad[offset..offset + 4].copy_from_slice(&slot.to_le_bytes());
        assert!(UnitArchive::decode(&bad).is_err());
    }
    let mut dest = ready();
    archive.install(&mut dest).unwrap();
    assert_eq!(UnitArchive::capture_roster(&dest).unwrap().encode().unwrap(), bytes);
    for world in [&mut source, &mut dest] {
        let units = world.units_mut();
        assert_eq!(units.pooled_handles().len(), 2);
        for (id, x) in [(ids[1], 88.), (ids[0], 99.)] {
            let key = units.id_by_saved(id).unwrap();
            units.get_mut(key).unwrap().complex.mInitialContactLocation.x = x;
            units.remove(key).unwrap();
        }
        let (key, _) = units.insert(Box::new(Unit::new(true)), true);
        assert_eq!(units.get(key).unwrap().complex.mInitialContactLocation.x, 88.);
    }
}
