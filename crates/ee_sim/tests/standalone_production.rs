//! Paid research survives rebuilding both the seat and the producing unit.
use ee_sim::{
    ids::{ClassId, PlayerId, SavedUnitId, TechNodeId},
    unit_ids::EEUnitCategory,
    units::{
        cu_body::{game::Game, start_production},
        cu_cargo::{queue_research, remove_research},
        kinds::EE_OBJECT_COMPLEX_UNIT,
        player_objects::UnitPtrHandle,
        tick_driver::offline::{Roster, Seat, UnitArchive},
    },
    world::{game_hooks::WorldStore, Unit, UnitClass},
    World,
};

fn definitions(roster: &Roster) -> (World, [TechNodeId; 3]) {
    let mut world = World::new();
    roster.install(&mut world).unwrap();
    let class = ClassId::new(52);
    let mut data = UnitClass::new();
    data.fields.mUnitType = 52;
    data.fields.mCategory = EEUnitCategory::kUnitCategoryBuilding as u32;
    data.fields.mIsComplex = 1;
    data.fields.mIsLandBuildingClass = true;
    world.unit_classes_mut().insert(class, data);
    let tree = world.tech_mut().new_tree();
    let epoch = world.tech_mut().prepare_epoch(tree, 0);
    let nodes = [(1130, 7), (1131, 5), (1132, 3)].map(|(technology, price)| {
        let node = world.tech_mut().prepare_node(epoch);
        let fields = &mut world.tech_mut().node_data_mut(node).unwrap().fields;
        fields.mID = technology;
        fields.mUnitClass = -1;
        fields.mBuildTime = 1200;
        fields.mCosts[3] = price;
        world.tech_mut().node_data_mut(node).unwrap().classes.classes.push(52);
        world.tech_mut().fields_mut(node).mIsAvailable = true;
        world.tech_mut().fields_mut(node).mIsAllowed = true;
        world.tech_mut().index_database_node(epoch, 0, node);
        node
    });
    world.tech_mut().finish_database(tree, 1);
    world.player_mut(PlayerId::new(1).unwrap()).unwrap().objects.mTechnologies = Some(tree);
    (world, nodes)
}

#[test]
fn paid_research_resumes_in_order_and_refunds_each_reservation_once() {
    let slot = PlayerId::new(1).unwrap();
    let id = SavedUnitId::from_parts(slot, 7);
    let (mut source, nodes) = definitions(&Roster { seats: vec![Seat::human(slot)], teams: vec![] });
    let mut unit = Box::new(Unit::new(true));
    unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    unit.rts.mPlayer = Some(slot);
    unit.rts.mUnitID = id.raw();
    unit.rts.mIsValid = true;
    unit.unit.mUnitClass = Some(ClassId::new(52));
    unit.unit.mHitPoints = 40;
    unit.complex.mIsBuilt = true;
    unit.complex.mIsCommandable = true;
    unit.complex.mIsDetachedFromAI = true;
    unit.complex.mAIState = 290008;
    unit.complex.mIsAnimationPaused = true;
    unit.complex.mCurrentResearch = 100000;
    let (key, handle) = source.units_mut().insert(unit, false);
    source.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
    source.units_mut().register_saved_id(id, key);
    let owner = source.player_mut(slot).unwrap();
    owner.saved.mResourceCaps[3] = 20;
    owner.rts.mUnitCount = 1;
    owner.rts.mNextUniqueID = 8;
    owner.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
    owner.objects.mLastUnit = owner.objects.mFirstUnit;
    owner.buckets[7].first = handle as usize;
    owner.buckets[7].count = 1;
    let store = WorldStore::new(source);
    let mut host = Game::for_owner(&store);
    queue_research(&mut host, handle, 1130, false);
    start_production(&mut host, handle);
    queue_research(&mut host, handle, 1131, false);
    queue_research(&mut host, handle, 1132, true);
    let (stock, bytes) = store.update(|world| {
        let cx = &mut world.units_mut().get_mut(key).unwrap().complex;
        assert_eq!(cx.mCurrentResearch, 1130);
        cx.mProductionTime = 613;
        assert_eq!(cx.mBuildQueue.len(), 2);
        cx.mBuildQueue[0].mFlag = 1;
        assert_eq!(world.player(slot).unwrap().saved.mResourceCaps[3], 5);
        assert!(nodes.iter().all(|&n| !world.tech().fields(n).mIsAllowed));
        (Roster::capture(world).unwrap().encode().unwrap(), UnitArchive::capture(world).unwrap().encode().unwrap())
    });
    store.update(|world| {
        let queue = &mut world.units_mut().get_mut(key).unwrap().complex.mBuildQueue;
        queue.push(queue[0]);
        assert_eq!(UnitArchive::capture(world), Err("duplicate exclusive research"));
    });
    let roster = Roster::decode(&stock).unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut dest, nodes) = definitions(&roster);
    dest.player_mut(slot).unwrap().saved.mResourceCaps[3] = 20;
    assert_eq!(archive.install(&mut dest), Err("production ledger mismatch"));
    dest.player_mut(slot).unwrap().saved.mResourceCaps[3] = 5;
    dest.tech_mut().node_data_mut(nodes[1]).unwrap().fields.mCosts[3] += 1;
    assert_eq!(archive.install(&mut dest), Err("production definition mismatch"));
    assert!(dest.units().id_by_saved(id).is_none());
    assert!(nodes.iter().all(|&n| dest.tech().fields(n).mIsAllowed));
    dest.tech_mut().node_data_mut(nodes[1]).unwrap().fields.mCosts[3] -= 1;
    archive.install(&mut dest).unwrap();
    let key = dest.units().id_by_saved(id).unwrap();
    dest.units_mut().get_mut(key).unwrap().complex.mProductionTime = 17;
    archive.restore(&mut dest).unwrap();
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    let cx = &dest.units().get(key).unwrap().complex;
    assert_eq!(cx.mProductionTime, 613);
    assert!(cx.mIsDetachedFromAI);
    assert_eq!(cx.mAIState, 290008);
    assert!(cx.mIsAnimationPaused);
    assert_eq!(cx.mCurrentResearch, 1130);
    assert_eq!(cx.mBuildQueue[0].mTechnology, 1132);
    assert_eq!(cx.mBuildQueue[0].mFlag, 1);
    assert_eq!(cx.mBuildQueue[1].mTechnology, 1131);
    assert!(nodes.iter().all(|&n| !dest.tech().fields(n).mIsAllowed));
    let handle = dest.units().handle_of(key).unwrap();
    let restored = WorldStore::new(dest);
    let mut host = Game::for_owner(&restored);
    for (tech, balance) in [(1131, 10), (1130, 17), (1132, 20), (1132, 20)] {
        remove_research(&mut host, handle, tech, 0);
        restored.inspect(|world| assert_eq!(world.player(slot).unwrap().saved.mResourceCaps[3], balance));
    }
    restored.inspect(|world| {
        let cx = &world.units().get(key).unwrap().complex;
        assert_eq!(cx.mCurrentResearch, 100000);
        assert_eq!(cx.mProductionTime, 0);
        assert!(cx.mBuildQueue.is_empty());
        assert!(nodes.iter().all(|&n| world.tech().fields(n).mIsAllowed));
    });
}
