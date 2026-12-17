//! Use production registration and queue transfers. The temporary creator
//! references are released before saving, leaving only roster and list holds.
use ee_sim::{
    app::{
        active::{update_active_units, StepList},
        active_ffi::{active_list_in, queue_unit_in, set_active_in},
    },
    ids::{ClassId, PlayerId, SavedUnitId},
    units::{
        kinds::EE_OBJECT_COMPLEX_UNIT,
        player::{refs_of, with_ref},
        tick_driver::offline::{Roster, Seat, UnitArchive},
    },
    world::{game_hooks::WorldStore, Unit, UnitClass},
    World,
};

const CLASS: ClassId = ClassId::new(4);
const A: u32 = 0x01000009;
const B: u32 = 0x01000002;

fn slot() -> PlayerId {
    PlayerId::new(1).unwrap()
}

fn empty() -> World {
    let mut w = World::new();
    Roster { seats: vec![Seat::human(slot())], teams: vec![] }.install(&mut w).unwrap();
    let mut class = UnitClass::new();
    class.fields.mIsComplex = 1;
    class.fields.mUnitType = 91;
    class.fields.mIsInactive = false;
    w.unit_classes_mut().insert(CLASS, class);
    w
}

fn registered() -> WorldStore {
    registered_pair(empty(), CLASS)
}

fn registered_pair(mut world: World, first_class: ClassId) -> WorldStore {
    let tree = world.tech_mut().new_tree();
    world.player_mut(slot()).unwrap().objects.mTechnologies = Some(tree);
    let epoch = world.tech_mut().prepare_epoch(tree, 0);
    let citizen = world.tech_mut().prepare_node(epoch);
    world.tech_mut().node_data_mut(citizen).unwrap().fields.mID =
        ee_sim::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32;
    world.tech_mut().index_database_node(epoch, 0, citizen);
    let owner = world.player_handle(slot());
    let actors = [A, B].map(|id| {
        let mut actor = Box::new(Unit::new(true));
        actor.rts.mPlayer = Some(slot());
        actor.rts.mTileX = 1;
        actor.rts.mTileY = 1;
        actor.rts.mIsValid = true;
        actor.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        actor.rts.mUnitID = id;
        actor.unit.mUnitClass = Some(if id == A { first_class } else { CLASS });
        actor.unit.mHitPoints = 100;
        let (key, handle) = world.units_mut().insert(actor, false);
        world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        (key, handle)
    });
    let store = WorldStore::new(world);
    let refs = refs_of(&store, owner).unwrap();
    for (key, handle) in actors {
        with_ref(&refs, |p| p.add_unit(&store, handle, true));
        store.update(|world| assert_eq!(world.units_mut().release_holder(key), Some(2)));
    }
    store
}

fn check(store: &WorldStore, lists: [Vec<u32>; 3], holders: [u32; 2]) {
    store.inspect(|w| {
        assert_eq!(StepList::SAVE_ORDER.map(|kind| active_list_in(w, kind)), lists);
        assert_eq!([A, B].map(|id| w.units().get_by_saved(SavedUnitId::new(id)).unwrap().reference_count), holders);
    });
}

fn queue(store: &WorldStore, id: u32, on: bool) {
    store.update(|world| {
        let handle = world.units().get_by_saved(SavedUnitId::new(id)).unwrap().as_handle();
        queue_unit_in(world, handle, on);
    });
}

fn save(store: &WorldStore) -> Vec<u8> {
    store.inspect(|w| UnitArchive::capture(w).unwrap().encode().unwrap())
}

#[test]
fn full_restore_and_install_resume_temporary_inactivity_in_order() {
    let source = registered();
    check(&source, [vec![], vec![A, B], vec![]], [2, 2]);
    update_active_units(&source);
    queue(&source, A, false);
    queue(&source, B, true);
    // A redundant activation still owns its queue reference until the tick.
    check(&source, [vec![A, B], vec![B], vec![A]], [4, 4]);
    let bytes = save(&source);
    assert!(bytes.starts_with(b"EEU5"));
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut new = empty();
    archive.install(&mut new).unwrap();
    let installed = WorldStore::new(new);
    let restored = registered();
    restored.update(|w| archive.restore(w)).unwrap();
    restored.update(|w| archive.restore(w)).unwrap();
    for store in [&source, &installed, &restored] {
        check(store, [vec![A, B], vec![B], vec![A]], [4, 4]);
        assert_eq!(save(store), bytes);
        update_active_units(store);
        check(store, [vec![B], vec![], vec![]], [1, 3]);
        queue(store, A, true);
    }
    let paused = save(&source);
    assert_eq!(save(&installed), paused);
    assert_eq!(save(&restored), paused);
    let pending = UnitArchive::decode(&paused).unwrap();
    for store in [&source, &installed, &restored] {
        update_active_units(store);
        check(store, [vec![B, A], vec![], vec![]], [3, 3]);
    }
    installed.update(|w| pending.restore(w)).unwrap();
    check(&installed, [vec![B], vec![A], vec![]], [2, 3]);
    update_active_units(&installed);
    assert_eq!(save(&source), save(&installed));
}

#[test]
fn reject_missing_references_unregistered_ids_and_invalid_queues() {
    let source = registered();
    update_active_units(&source);
    let bytes = save(&source);
    // The tail is Update count, two IDs, then two empty queue counts.
    for replacement in [A, 0x01000077] {
        let mut bad = bytes.clone();
        let last = bad.len() - 12;
        bad[last..last + 4].copy_from_slice(&replacement.to_le_bytes());
        assert!(UnitArchive::decode(&bad).is_err());
    }
    let mut partial = bytes;
    partial[8] = slot().raw();
    assert!(UnitArchive::decode(&partial).is_err());
    source.update(|w| {
        assert!(UnitArchive::capture_player(w, slot()).is_err());
        set_active_in(w, A, false);
        assert!(UnitArchive::capture(w).is_err());
        set_active_in(w, A, true);
        let key = w.units().id_by_saved(SavedUnitId::new(B)).unwrap();
        w.units_mut().release_holder(key);
        assert!(UnitArchive::capture(w).is_err());
    });
}

#[test]
fn inactive_archive_clears_previous_holders_and_keeps_the_old_format() {
    let source = registered();
    for id in [A, B] {
        queue(&source, id, false);
    }
    update_active_units(&source);
    check(&source, [vec![], vec![], vec![]], [1, 1]);
    let bytes = save(&source);
    assert!(bytes.starts_with(b"EEU2"));
    let dest = registered();
    update_active_units(&dest);
    let inactive = UnitArchive::decode(&bytes).unwrap();
    dest.update(|w| inactive.restore(w)).unwrap();
    check(&dest, [vec![], vec![], vec![]], [1, 1]);
    assert_eq!(save(&dest), bytes);
}

#[test]
fn live_boarding_restores_player_departure_and_pending_deactivation() {
    use ee_sim::{
        unit_ids::EEUnitCategory,
        units::{cu_body::game::Game, cu_cargo::load_cargo, group::EE_MOVEMENT_LAND, pm},
        world::unit_class_fields::PhysicsModelHandle,
    };
    const FORTRESS: ClassId = ClassId::new(8);
    fn configured() -> World {
        let mut world = empty();
        let worker = world.unit_classes_mut().get_mut(CLASS).unwrap();
        worker.fields.mCategory = EEUnitCategory::kUnitCategoryLandCitizen as u32;
        worker.fields.mWeight = 2;
        worker.fields.mDomains = EE_MOVEMENT_LAND;
        worker.links.mPhysicsModel = PhysicsModelHandle::from_ptr(pm::ee_units_pm_model(pm::Kind::Land as i32).cast());
        let mut carrier = UnitClass::new();
        carrier.fields.mIsComplex = 1;
        carrier.fields.mUnitType = 0x2a0;
        carrier.fields.mCategory = EEUnitCategory::kUnitCategoryFortress as u32;
        carrier.fields.mTransportCapacity = 5;
        world.unit_classes_mut().insert(FORTRESS, carrier);
        world
    }
    let source = registered_pair(configured(), FORTRESS);
    update_active_units(&source);
    let [fortress, worker] = source.update(|world| {
        let key = world.units().id_by_saved(SavedUnitId::new(A)).unwrap();
        world.units_mut().get_mut(key).unwrap().complex.mCargoRoom = 5;
        [A, B].map(|id| world.units().get_by_saved(SavedUnitId::new(id)).unwrap().as_handle())
    });
    assert_eq!(load_cargo(&mut Game::for_owner(&source), fortress, worker, false, false), 0);
    check(&source, [vec![A, B], vec![], vec![B]], [4, 6]);
    let bytes = save(&source);
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = configured();
    archive.install(&mut dest).unwrap();
    let restored = WorldStore::new(dest);
    for store in [&source, &restored] {
        assert_eq!(save(store), bytes);
        update_active_units(store);
        check(store, [vec![A], vec![], vec![]], [4, 3]);
        store.inspect(|world| {
            let carrier = world.units().id_by_saved(SavedUnitId::new(A)).unwrap();
            let passenger = world.units().id_by_saved(SavedUnitId::new(B)).unwrap();
            let hold = &world.units().get(carrier).unwrap().complex;
            assert_eq!(hold.mCargoRoom, 3);
            assert_eq!(hold.mCargo, [Some(passenger)]);
            let unit = world.units().get(passenger).unwrap();
            assert_eq!(unit.complex.mContainer, Some(carrier));
            let records = &world.player(slot()).unwrap().lists.as_ref().unwrap().off_map;
            assert_eq!(records.len(), 1);
            assert_eq!(records[0].mUnit.raw() as u64, unit.as_handle());
            assert_eq!(records[0].mLocation, [1, 1]);
            assert_eq!(records[0].mReason, 6);
        });
    }
    assert_eq!(save(&source), save(&restored));
}
