//! The active area archive contains saved unit IDs and indices only. A
//! receiving world regenerates templates and owners before its first tick.
use ee_base::fs::{field_io::FileFieldIo, spec::MemoryFile, FileHandle, MemoryBuffer};
use ee_sim::{
    ids::{AreaEffectHandle, PlayerId, UnitId},
    tech::{
        area_effect::{EeAreaEffectData, EE_AREA_EFFECT_HEALING, EE_AREA_EFFECT_MORALE_FROM_BUILDINGS},
        area_effect_save::{EeAreaEffectRunning, EeAreaEffectSavedRef},
        area_records::AreaVariant,
    },
    units::{kinds::EE_OBJECT_COMPLEX_UNIT, player_objects::UnitPtrHandle},
    world::{game_hooks::WorldStore, Player, Unit},
    World,
};

const ID: u32 = 0x0200_0007;

fn session() -> (WorldStore, UnitId, [AreaEffectHandle; 2]) {
    let mut world = World::new();
    let mut data = ee_data::tables::SimulationData::default();
    data.variants.push(Default::default());
    world.install_data(data.into());
    let player = PlayerId::new(2).unwrap();
    let mut u = Box::new(Unit::new(true));
    u.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    u.rts.mUnitID = ID;
    u.rts.mPlayer = Some(player);
    let (key, handle) = world.units_mut().insert(u, false);
    world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
    let mut p = Box::new(Player::new());
    p.rts.mPlayerID = 2;
    p.rts.mUnitCount = 1;
    p.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
    p.objects.mLastUnit = p.objects.mFirstUnit;
    p.buckets[7].first = handle as usize;
    p.buckets[7].count = 1;
    world.set_player(player, p);
    let store = WorldStore::new(world);
    let areas = &store.shared().areas;
    let effects = [EE_AREA_EFFECT_MORALE_FROM_BUILDINGS, EE_AREA_EFFECT_HEALING].map(|kind| {
        let index = areas.manager.lock().unwrap().mTemplates.len() as u32;
        areas.append_template(&EeAreaEffectData { mID: 1, mKind: kind, ..Default::default() }, None);
        let variant = store.inspect(|world| AreaVariant::capture(world, 0));
        areas.install_generated(&store, index, handle, variant).unwrap()
    });
    // A repeated generated effect must resolve to its last index.
    areas.effects.retain(effects[1].raw());
    store.update(|world| world.units_mut().get_mut(key).unwrap().complex.mAreaEffects.items.push(effects[1]));
    (store, key, effects)
}

fn encode(store: &WorldStore) -> MemoryFile {
    let state = store.inspect(|world| world.shared.areas.running(world));
    let mut file = MemoryFile::new(MemoryBuffer::new(64, true, 1));
    FileHandle::lend_memory(&mut file, |handle| state.save_to(&mut FileFieldIo(handle)));
    file
}

#[test]
fn saved_active_and_affecting_links_rebind_in_order_and_release_the_new_owner_once() {
    let (source, key, [morale, heal]) = session();
    source.update(|world| {
        let areas = &world.shared.areas;
        areas.effects.update(morale.raw(), |effect| {
            effect.fields.mDirty = true;
            effect.fields.mCount = 4;
            effect.fields.mLocation.x = 1.5;
            effect.fields.mLocation.y = -2.;
        });
        for effect in [morale, heal, morale, heal, morale] {
            areas.effects.retain(effect.raw());
        }
        areas.manager.lock().unwrap().mEffects.items.extend([morale, heal, morale]);
        world.units_mut().get_mut(key).unwrap().complex.mAffectingAreaEffects.items.extend([heal, morale]);
        let saved = world.shared.areas.running(world);
        assert_eq!(saved.units.len(), 1);
        assert_eq!(saved.units[0].affecting[0], EeAreaEffectSavedRef { mOwner: ID, mIndex: 2 });
    });
    let mut file = encode(&source);
    let (target, key, [new_morale, new_heal]) = session();
    assert_ne!(morale, new_morale);
    drop(source);

    let shared = target.shared();
    let areas = &shared.areas;
    let bytes = file.state().contents();
    let short = MemoryBuffer::over((&bytes[..bytes.len() - 1]).into(), 64, true);
    assert_ne!(EeAreaEffectRunning::load_queued(&mut FileFieldIo(short), &shared.fixups), 0);
    assert!(shared.fixups.is_empty());

    for _ in 0..2 {
        file.state_mut().rewind();
        let status = FileHandle::lend_memory(&mut file, |handle| {
            EeAreaEffectRunning::load_queued(&mut FileFieldIo(handle), &shared.fixups)
        });
        assert_eq!(status, 0);
        assert!(shared.fixups.records_for(&target).next().is_none());
        assert_eq!(encode(&target).state().contents(), file.state().contents());
        let record = areas.fields(new_morale.raw());
        assert_eq!((record.mDirty, record.mCount, record.mLocation.x, record.mLocation.y), (true, 4, 1.5, -2.));
        assert_eq!(areas.manager.lock().unwrap().mEffects.items, [new_morale, new_heal, new_morale]);
        for effect in [new_morale, new_heal] {
            assert_eq!(areas.effects.read(effect.raw(), |e| e.count.mReferenceCount), 4);
        }
    }

    // Remove the generated references first. The last affecting and active
    // releases must then dereference the owner outside the queue's world edit.
    let owned = target.update(|world| {
        assert_eq!(world.units().holders(key), Some(3));
        std::mem::take(&mut world.units_mut().get_mut(key).unwrap().complex.mAreaEffects.items)
    });
    for effect in owned {
        areas.release(&target, effect);
    }
    let mut empty = EeAreaEffectRunning::default();
    empty.add_unit(ID);
    shared.fixups.restore_areas(empty);
    assert!(shared.fixups.records_for(&target).next().is_none());
    target.inspect(|world| {
        assert_eq!(world.units().holders(key), Some(1));
        assert_eq!(areas.running(world), EeAreaEffectRunning::default());
    });
}
