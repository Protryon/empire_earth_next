//! A completed path can resume without any live path manager or goal arena.
use ee_sim::{
    ids::{ClassId, PlayerId, SavedUnitId, UnitId},
    units::{
        goals::grow_unit_goal_queues, kinds::EE_OBJECT_COMPLEX_UNIT, player_objects::UnitPtrHandle,
        tick_driver::offline::UnitArchive, waypoints::EeUnitsWaypoint,
    },
    world::{Player, Unit, UnitClass},
    World,
};

fn owner() -> PlayerId {
    PlayerId::new(1).unwrap()
}
fn saved() -> SavedUnitId {
    SavedUnitId::from_parts(owner(), 3)
}

fn prepared() -> World {
    let mut world = World::new();
    let mut player = Box::new(Player::new());
    player.rts.mPlayerID = 1;
    world.set_player(owner(), player);
    let mut class = UnitClass::new();
    class.fields.mIsComplex = 1;
    class.fields.mUnitType = 18;
    world.unit_classes_mut().insert(ClassId::new(18), class);
    world
}

fn actor() -> (World, UnitId) {
    let mut world = prepared();
    let mut unit = Box::new(Unit::new(true));
    unit.rts.mPlayer = Some(owner());
    unit.rts.mUnitID = saved().raw();
    unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    unit.rts.mIsValid = true;
    unit.unit.mUnitClass = Some(ClassId::new(18));
    unit.unit.mHitPoints = 75;
    let (key, h) = world.units_mut().insert(unit, false);
    world.units_mut().register_saved_id(saved(), key);
    world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
    let player = world.player_mut(owner()).unwrap();
    player.rts.mUnitCount = 1;
    player.objects.mFirstUnit = UnitPtrHandle::from_raw(h as usize);
    player.objects.mLastUnit = player.objects.mFirstUnit;
    player.buckets[3].first = h as usize;
    player.buckets[3].count = 1;
    (world, key)
}

fn route(unit: &mut Unit) {
    grow_unit_goal_queues(unit, 2);
    unit.owned_goal_queue_mut(1).unwrap().add_time(30, u32::MAX - 4);
    let mut path = Box::<ee_sim::units::waypoints::EeUnitsWaypoints>::default();
    path.add([3., 4., 0.], [0.; 3]);
    path.add([6., 8., 0.], [0.; 3]);
    path.add([6., 8., 2.], [0.; 3]);
    path.pop_front();
    unit.waypoints = Some(path);
    unit.complex.mIsPathDone = true;
}

#[test]
fn completed_route_and_queue_clocks_rebind_on_install_and_restore() {
    let (mut source, key) = actor();
    route(source.units_mut().get_mut(key).unwrap());
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut world = prepared();
    archive.install(&mut world).unwrap();
    let key = world.units().id_by_saved(saved()).unwrap();
    let actor = world.units().get(key).unwrap();
    assert_ne!(actor.goal_queues(), source.units().get_by_saved(saved()).unwrap().goal_queues());
    let queue = actor.owned_goal_queue(1).unwrap();
    assert_eq!(queue.unit, actor.as_handle());
    assert_eq!(queue.time_left(7), 18);
    assert!(actor.complex.mIsPathDone);
    let path = actor.waypoints.as_ref().unwrap();
    assert_eq!(path.path_start(), Some(([6., 8., 0.], 7.)));
    assert_eq!(path.front().unwrap().start_distance, 5.);
    let handles = actor.goal_queues().to_vec();
    let actor = world.units_mut().get_mut(key).unwrap();
    actor.waypoints.as_mut().unwrap().pop_front();
    actor.owned_goal_queue_mut(1).unwrap().reset_timer();
    archive.restore(&mut world).unwrap();
    assert_eq!(world.units().get(key).unwrap().goal_queues(), handles);
    assert_eq!(UnitArchive::capture(&world).unwrap().encode().unwrap(), bytes);
}

#[test]
fn live_goals_and_external_queues_never_get_overwritten() {
    let (mut world, key) = actor();
    route(world.units_mut().get_mut(key).unwrap());
    let archive = UnitArchive::capture(&world).unwrap();
    let goal = world.goals_mut().alloc(4, true, 1);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.unit.mHitPoints = 4;
    unit.owned_goal_queue_mut(0).unwrap().goals.push(goal.to_raw());
    assert!(archive.restore(&mut world).is_err());
    assert_eq!(world.units().get(key).unwrap().unit.mHitPoints, 4);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.owned_goal_queue_mut(0).unwrap().goals.clear();
    unit.owned_goal_queue_mut(1).unwrap().unit = 0;
    assert!(UnitArchive::capture(&world).is_err());
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.owned_goal_queue_mut(1).unwrap().unit = unit.as_handle();
    unit.push_goal_queue(1);
    assert!(UnitArchive::capture(&world).is_err());
}

#[test]
fn reject_bad_waypoint_distances_and_truncated_timer_sections() {
    let (mut world, key) = actor();
    route(world.units_mut().get_mut(key).unwrap());
    let mut bytes = UnitArchive::capture(&world).unwrap().encode().unwrap();
    for end in 0..bytes.len() {
        assert!(UnitArchive::decode(&bytes[..end]).is_err());
    }
    *bytes.last_mut().unwrap() = 2;
    assert!(UnitArchive::decode(&bytes).is_err());
    let path = world.units_mut().get_mut(key).unwrap().waypoints.as_mut().unwrap();
    path.push_back(EeUnitsWaypoint { distance: 10., start_distance: 12., ..Default::default() });
    assert!(UnitArchive::capture(&world).is_err());
}
