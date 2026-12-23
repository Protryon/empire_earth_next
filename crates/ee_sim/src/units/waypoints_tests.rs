use super::*;
use crate::ids::UnitHandle;

fn w(x: f32, y: f32, z: f32, distance: f32, start_distance: f32) -> EeUnitsWaypoint {
    EeUnitsWaypoint { location: [x, y, z], distance, start_distance }
}

#[test]
fn the_waypoint_is_the_cpp_element() {
    assert_eq!(std::mem::size_of::<EeUnitsWaypoint>(), 20);
    assert_eq!(std::mem::offset_of!(EeUnitsWaypoint, distance), 12);
    assert_eq!(std::mem::offset_of!(EeUnitsWaypoint, start_distance), 16);
}

#[test]
fn add_sums_the_steps_from_the_unit_then_the_last_waypoint() {
    let mut l = EeUnitsWaypoints::default();
    l.add([3.0, 4.0, 0.0], [0.0, 0.0, 0.0]);
    assert_eq!(l.get(0), Some(&w(3.0, 4.0, 0.0, 5.0, 0.0)));
    // the second step starts from the first waypoint, not the unit
    l.add([3.0, 4.0, 12.0], [100.0, 100.0, 100.0]);
    assert_eq!(l.get(1), Some(&w(3.0, 4.0, 12.0, 17.0, 5.0)));
    // the float sum in the original's order: ((dx * dx + dy * dy) + dz * dz)
    let mut m = EeUnitsWaypoints::default();
    let (a, b) = ([0.1f32, 0.2, 0.3], [1.7f32, -2.9, 0.05]);
    m.add(b, a);
    let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    assert_eq!(m.get(0).unwrap().distance.to_bits(), ((dx * dx + dy * dy) + dz * dz).sqrt().to_bits());
}

#[test]
fn path_start_and_second() {
    let mut l = EeUnitsWaypoints::default();
    assert_eq!(l.path_start(), None);
    assert_eq!(l.second(), None);
    l.push_back(w(1.0, 1.0, 0.0, 4.0, 2.5));
    assert_eq!(l.path_start(), Some(([1.0, 1.0, 0.0], 1.5)));
    assert_eq!(l.second(), None);
    l.push_back(w(2.0, 1.0, 0.0, 9.0, 4.0));
    assert_eq!(l.path_start(), Some(([1.0, 1.0, 0.0], 6.5)));
    assert_eq!(l.second(), Some([2.0, 1.0, 0.0]));
    l.pop_front();
    assert_eq!(l.path_start(), Some(([2.0, 1.0, 0.0], 5.0)));
}

#[test]
fn the_snapping_goal_kinds() {
    // location, attack unit, build/repair, 6, load transport, load garrison (SnapLastWaypoint's test)
    let kinds: Vec<u8> = (0..=255u8).filter(|&k| snaps_to_goal(k)).collect();
    assert_eq!(kinds, vec![1, 2, 4, 6, 7, 12]);
}

#[test]
fn take_path_skips_the_units_own_tile() {
    let p = [[5.5, 5.5, 0.0], [4.5, 5.5, 0.0], [3.2, 2.9, 0.0]];
    assert_eq!(take_path_skip((3, 2), &p), 2);
    assert_eq!(take_path_skip((3, 3), &p), 1);
    // a one-point path never skips two
    assert_eq!(take_path_skip((3, 2), &p[2..]), 1);
    assert_eq!(take_path_skip((3, 2), &[]), 1);
    // UMFloor of a negative coordinate
    assert_eq!(take_path_skip((-1, 0), &[[0.0, 0.0, 0.0], [-0.5, 0.5, 0.0]]), 2);
}

#[test]
fn thin_path_keeps_both_ends_and_every_step() {
    let p: Vec<[f32; 3]> = (0..10).map(|i| [i as f32, 0.0, 0.0]).collect();
    let xs = |v: Vec<[f32; 3]>| v.iter().map(|p| p[0] as i32).collect::<Vec<_>>();
    assert_eq!(xs(thin_path(&p, 3)), vec![0, 3, 6, 9]);
    assert_eq!(xs(thin_path(&p, 4)), vec![0, 4, 8, 9]);
    assert_eq!(xs(thin_path(&p, 1)), (0..10).collect::<Vec<_>>());
    // a negative step (the priest ship's sphere rounds below 0): C++'s remainder, the dividend's sign
    assert_eq!(xs(thin_path(&p, -3)), vec![0, 3, 6, 9]);
    assert!(thin_path(&[], 2).is_empty());
}

#[test]
fn merge_appends_the_waypoints_after_the_one_on_the_path() {
    let mut path = vec![[0.5, 0.5, 0.0], [1.5, 0.5, 0.0], [2.5, 0.5, 0.0]];
    let wps = [[9.5, 9.5, 0.0], [2.2, 0.7, 0.0], [3.5, 0.5, 0.0], [4.5, 0.5, 0.0]];
    merge(&mut path, &wps);
    assert_eq!(path.len(), 5);
    assert_eq!(path[3], [3.5, 0.5, 0.0]);
    assert_eq!(path[4], [4.5, 0.5, 0.0]);
    let mut other = vec![[0.5, 0.5, 0.0]];
    merge(&mut other, &[[7.5, 7.5, 0.0]]);
    assert_eq!(other.len(), 1);
}

#[test]
fn the_list_members() {
    let mut l = EeUnitsWaypoints::default();
    assert_eq!(l.len(), 0);
    assert!(l.get(0).is_none());
    assert_eq!(l.path_start(), None);
    l.push_back(w(1.0, 2.0, 3.0, 4.0, 1.0));
    l.push_back(w(5.0, 6.0, 7.0, 8.0, 4.0));
    assert_eq!(l.len(), 2);
    assert_eq!(l.get(1), Some(&w(5.0, 6.0, 7.0, 8.0, 4.0)));
    assert_eq!(l.path_start(), Some(([1.0, 2.0, 3.0], 7.0)));
    assert_eq!(l.second(), Some([5.0, 6.0, 7.0]));
    let mut m = EeUnitsWaypoints::default();
    m.clone_from(&l);
    assert_eq!(m.len(), 2);
    l.clear();
    assert_eq!(l.len(), 0);
    assert_eq!(m.len(), 2);
    assert_eq!(l.second(), None);
}

#[test]
fn taking_waypoints_resets_collisions_even_without_a_list() {
    let mut unit = crate::world::Unit::new(true);
    unit.waypoints = None;
    unit.complex.mCollisionResolutionCount = 3.5;
    assert!(!take_waypoints(&mut unit, PathRemoval::Next));
    assert_eq!(unit.complex.mCollisionResolutionCount, 0.0);
    let mut list = EeUnitsWaypoints::default();
    list.add([1.0, 0.0, 0.0], [0.0; 3]);
    list.add([2.0, 0.0, 0.0], [0.0; 3]);
    unit.waypoints = Some(Box::new(list));
    assert!(take_waypoints(&mut unit, PathRemoval::Next));
    assert_eq!(unit.waypoints.as_deref().unwrap().len(), 1);
    unit.complex.mCollisionResolutionCount = 3.5;
    take_waypoints(&mut unit, PathRemoval::All);
    assert_eq!(unit.complex.mCollisionResolutionCount, 0.0);
    assert!(unit.waypoints.as_deref().unwrap().is_empty());
}

#[test]
fn escape_skips_the_current_point_and_inclusive_edges_but_keeps_the_first_outside_point() {
    let mut unit = crate::world::Unit::new(true);
    unit.waypoints = Some(Box::default());
    let area = [1., 2., 4., 6.];
    unit.complex.mCollisionResolutionCount = 3.;
    assert_eq!(advance_outside(&mut unit, area), None);
    assert_eq!(unit.complex.mCollisionResolutionCount, 3.);
    let path = unit.waypoints.as_deref_mut().unwrap();
    for [x, y] in [[0., 0.], [1., 2.], [4., 6.], [4.5, 6.], [2., 3.]] {
        path.push_back(w(x, y, 3., 1., 0.));
    }
    assert_eq!(advance_outside(&mut unit, area), Some([4.5, 6., 3.]));
    assert_eq!(unit.complex.mCollisionResolutionCount, 0.);
    assert_eq!(unit.waypoints.as_deref().unwrap().locations(), [[4.5, 6., 3.], [2., 3., 3.]]);
    assert_eq!(advance_outside(&mut unit, area), None);
    assert!(unit.waypoints.as_deref().unwrap().is_empty());
}

#[test]
fn off_map_waypoint_uses_the_borrowed_world_terrain() {
    let mut world = crate::World::new();
    let mut map = crate::world::Map::new(1.0);
    map.terrain.create_flat_mesh(8, 8);
    let point = ee_base::math::types::Ge3DPoint::new(-12.0, 2.5, 0.0);
    let (x, y) = map.terrain.closest_tile_to_point(point);
    world.install_map(Box::new(map));
    let waypoint = w(point.x, point.y, point.z, 1.0, 0.0);
    let mut unit = crate::world::Unit::new(true);
    let mut list = EeUnitsWaypoints::default();
    list.push_back(waypoint);
    unit.waypoints = Some(Box::new(list));
    let (uid, _) = world.units_mut().insert(Box::new(unit), false);
    assert_eq!(waypoint_at_tile_in(&world, uid, x, y), Some(waypoint));
    assert_eq!(waypoint_at_tile_in(&world, uid, x + 1, y), None);
}

#[test]
fn reversed_path_uses_one_origin_and_filters_edges_before_summing() {
    let mut unit = crate::world::Unit::new(true);
    unit.physical_model.location.m[0][3] = 1.;
    unit.waypoints = Some(Box::default());
    let points = [[4., 4., 12.], [6., 0., 1.], [4., 4., 0.]];
    let border = Some((6, 10, 8));
    PathEdit::AppendReversed(&points).apply(&mut unit, border);
    assert_eq!(unit.waypoints.as_ref().unwrap().path_start(), Some(([4., 4., 0.], 17.)));
    let edge = [6.1, 0.1, 0.];
    PathEdit::Add { at: edge, snap: true }.apply(&mut unit, border);
    assert_eq!(unit.waypoints.as_ref().unwrap().len(), 3);
    PathEdit::SnapLast([6.8, 0.5, 1.]).apply(&mut unit, border);
    assert_eq!(unit.waypoints.as_ref().unwrap().len(), 2);
    PathEdit::SnapLast([4., 4., 1.]).apply(&mut unit, border);
    assert_eq!(unit.waypoints.as_ref().unwrap().path_start(), Some(([4., 4., 0.], 6.)));
}

#[test]
fn arrival_and_path_removal_reset_different_collision_fields() {
    let mut unit = crate::world::Unit::new(true);
    unit.complex.mCollisionState = 2;
    unit.complex.mCollisionResolutionCount = 3.;
    assert!(!PathEdit::ClearCollision(CollisionReset::Arrived).apply(&mut unit, None));
    assert_eq!(unit.complex.mCollisionState, 2);
    assert!(!PathEdit::Remove(PathRemoval::Next).apply(&mut unit, None));
    assert_eq!(unit.complex.mCollisionResolutionCount, 0.);
    assert_eq!(unit.complex.mCollisionState, 2);
    unit.complex.mHasArrived = true;
    assert!(PathEdit::ClearCollision(CollisionReset::Arrived).apply(&mut unit, None));
    assert_eq!(unit.complex.mCollisionState, 0);
}

#[test]
fn refreshed_path_delays_collision_reset_until_the_last_waypoint_leaves() {
    let mut unit = crate::world::Unit::new(true);
    unit.complex.mCollisionState = 2;
    let mut path = Box::<EeUnitsWaypoints>::default();
    path.add([1., 1., 0.], [0.; 3]);
    unit.waypoints = Some(path);
    let check = || PathEdit::ClearCollision(CollisionReset::Empty { refreshed: true });
    assert!(!check().apply(&mut unit, None));
    assert_eq!(unit.complex.mCollisionState, 2);
    assert!(take_waypoints(&mut unit, PathRemoval::Next));
    assert!(check().apply(&mut unit, None));
    assert_eq!(unit.complex.mCollisionState, 0);
}

#[test]
fn waypoint_flags_follow_the_live_goal_and_the_original_move_generation() {
    use crate::units::location::{EeUnitsLocationGoal, GOAL_LOCATION};
    let mut world = crate::World::new();
    let original = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
    let current = world.goals_mut().alloc(GOAL_LOCATION, true, 0);
    world.goals_mut().set_kind_state(
        original,
        crate::world::goal::GoalKind::Location(EeUnitsLocationGoal { forced_move: true, ..Default::default() }),
    );
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.mGoalState = Some(current);
    let (_, handle) = world.units_mut().insert(unit, false);
    assert_eq!(waypoint_flags(&world, handle, WaypointSource::Group(Some(original))), (true, true));
    world.goals_mut().remove(original);
    assert_eq!(waypoint_flags(&world, handle, WaypointSource::Group(Some(original))), (true, false));
    assert_eq!(waypoint_flags(&world, handle, WaypointSource::Individual { forced: true }), (true, true));
    world.goals_mut().remove(current);
    assert_eq!(waypoint_flags(&world, handle, WaypointSource::Group(None)), (false, false));
}

#[test]
fn group_route_plans_against_old_order_and_resumes_at_callback_replacement() {
    use crate::units::dop_records::RecordUpdate;
    use crate::units::goals::EeUnitsGoalQueue;
    use crate::units::location::{EeUnitsLocationGoal, GOAL_LOCATION};
    use crate::world::GoalKind;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::map::Map::new(1.0));
    map.rts.mSize = 1;
    map.rts.mU19561C = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (index, _) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(0, 0, Some(index));
    world.install_map(map);
    let first = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
    let replacement = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
    for id in [first, replacement] {
        world.goals_mut().set_kind_state(
            id,
            GoalKind::Location(EeUnitsLocationGoal { location: [5.2, 6.0, 0.0], ..Default::default() }),
        );
    }
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.mGoalState = Some(first);
    unit.unit.mHitPoints = 10;
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.rts.mTile = Some(crate::ids::TilePos::new(0, 0));
    unit.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { goals: vec![Some(first)], ..Default::default() }));
    let (key, handle) = world.units_mut().insert(unit, false);
    let points = [[0.; 3], [1.; 3], [2.; 3], [3.; 3]];
    let mut delivery = GroupDelivery::Start(&points);
    assert!(matches!(delivery.apply(&mut world, handle), Delivery::Goal { keep_attack: false, .. }));
    assert_eq!(delivery.apply(&mut world, handle), Delivery::Move);
    let route = GroupPath { path: &points }.apply(&mut world, handle).unwrap();
    assert_eq!(route.original, Some(first));
    assert!(!route.keep_attack);
    assert_eq!(route.points, &points[3..]);
    world.units_mut().get_mut(key).unwrap().owned_goal_queue_mut(0).unwrap().goals[0] = Some(replacement);
    assert!(ResumeRoute { replaced: false }.apply(&mut world, handle));
    assert_eq!(world.units().get(key).unwrap().complex.mGoalState, Some(replacement));
    for (id, state) in [(first, 3), (replacement, 4)] {
        let Some(GoalKind::Location(l)) = world.goals().kind_state(id) else { panic!() };
        assert_eq!(l.group_path_state, state);
    }
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.rts.mTileX = 5;
    unit.rts.mTileY = 6;
    assert!(!ResumeRoute { replaced: false }.apply(&mut world, handle));
}

#[test]
fn a_location_order_snaps_during_delivery_and_only_notifies_for_a_taken_route() {
    use crate::astar::path_splice::EePathPoint;
    use crate::units::location::{EeUnitsLocationGoal, GOAL_LOCATION};
    use crate::units::pm::{MotionAim, MotionGoal};
    use crate::units::unit_queries::UnitQueries;
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
    let at = [5.5, 3.5, 2.];
    world.goals_mut().set_kind_state(
        goal,
        crate::world::GoalKind::Location(EeUnitsLocationGoal { location: at, ..Default::default() }),
    );
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.complex.mGoalState = Some(goal);
    unit.waypoints = Some(Box::default());
    let (id, handle) = world.units_mut().insert(unit, false);
    let initial = [EePathPoint { x: 5., y: 3., z: 0. }];
    assert!(matches!(
        UnitStep::for_tick(&mut world, handle).publish_path(PathDelivery::Found(&initial)),
        Snap::Ready(None)
    ));
    assert_eq!(world.units().get(id).unwrap().waypoints.as_ref().unwrap().locations(), [at]);
    assert!(matches!(
        UnitStep::for_tick(&mut world, handle).publish_path(PathDelivery::AfterReset),
        Snap::Ready(Some(_))
    ));
    let target = UnitQueries { unit: handle, class: None }.resolve(&world);
    let (sample, call) = MotionGoal::read(target, MotionAim::Turn { with_tile: true, calamity: false });
    assert!(call.is_none());
    assert_eq!([sample.location.x, sample.location.y, sample.location.z], at);
}

#[test]
fn snapping_rechecks_the_current_goal_after_the_location_callback() {
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(crate::units::location::GOAL_LOCATION, false, 0);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.mGoalState = Some(goal);
    unit.waypoints = Some(Box::default());
    let (id, handle) = world.units_mut().insert(unit, false);
    assert!(matches!(Snap::prepare(UnitStep::for_tick(&mut world, handle), true), Snap::Ready(Some(_))));
    assert!(matches!(Snap::prepare(UnitStep::for_tick(&mut world, handle), false), Snap::Ready(None)));
    let mut step = UnitStep::new(&mut world, handle, false);
    assert!(step.edit_path(PathEdit::Add { at: [4.1, 2., 0.], snap: true }));
    assert!(matches!(Snap::prepare(UnitStep::for_tick(&mut world, handle), true), Snap::Location(_call)));
    // Resolving the location cleared the goal. The final waypoint still
    // snaps, but there is no goal left to receive PathTaken.
    world.units_mut().get_mut(id).unwrap().complex.mGoalState = None;
    let at = [4.5, 2.5, 1.];
    assert!(UnitStep::new(&mut world, handle, false).finish_snap(at, true).is_none());
    assert_eq!(world.units().get(id).unwrap().waypoints.as_deref().unwrap().back().unwrap().location, at);
}

#[test]
fn receiving_a_ground_route_appends_in_reverse_without_the_starting_tile() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.rts.mTileX = 3;
    unit.rts.mTileY = 2;
    unit.waypoints = Some(Box::default());
    let (id, handle) = world.units_mut().insert(unit, false);
    let mut path = vec![[5.5, 3.5, 0.], [4.5, 3.5, 0.], [3.1, 2.5, 0.]];
    assert!(UnitStep::for_tick(&mut world, handle).take_route(&mut path, false).is_none());
    let list = world.units().get(id).unwrap().waypoints.as_deref().unwrap();
    assert_eq!(list.locations(), vec![path[1], path[0]]);
}

#[test]
fn group_delivery_resolves_the_live_goal_again_after_each_insertion() {
    use crate::units::dop_records::RecordUpdate;
    use crate::units::location::{EeUnitsLocationGoal, GOAL_LOCATION};
    use crate::world::GoalKind;
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let original = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
    world
        .goals_mut()
        .set_kind_state(original, GoalKind::Location(EeUnitsLocationGoal { forced_move: true, ..Default::default() }));
    let replacement = world.goals_mut().alloc(GOAL_LOCATION, true, 0);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.mGoalState = Some(original);
    let (id, handle) = world.units_mut().insert(unit, false);
    let mut delivery = GroupDelivery::Following {
        route: Route { original: Some(original), keep_attack: false, points: vec![[1.; 3], [2.; 3]] },
        replaced: true,
    };
    for (point, flag) in [(2., false), (1., true)] {
        let Delivery::Goal { goal, keep_attack: false } = delivery.apply(&mut world, handle) else { panic!() };
        assert_eq!(world.goals().get(goal).unwrap().b1c, flag);
        let Some(GoalKind::Location(move_to)) = world.goals().kind_state(goal) else { panic!() };
        assert_eq!(move_to.location, [point; 3]);
        assert!(move_to.auto_waypoint);
        assert_eq!(move_to.forced_move, !flag);
        if !flag {
            world.units_mut().get_mut(id).unwrap().complex.mGoalState = Some(replacement);
            world.goals_mut().remove(original);
        }
    }
}

#[test]
fn advancing_flight_clears_collision_state_before_the_next_probe() {
    let mut world = crate::World::new();
    let mut aircraft = Box::new(crate::world::Unit::new(true));
    aircraft.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    aircraft.complex.mCollisionResolutionCount = 4.;
    let mut path = Box::<EeUnitsWaypoints>::default();
    path.add([1., 2., 3.], [0.; 3]);
    path.add([4., 5., 6.], [0.; 3]);
    aircraft.waypoints = Some(path);
    let (key, unit) = world.units_mut().insert(aircraft, false);
    let mut step = UnitStep::for_tick(&mut world, unit);
    step.next_flight_waypoint();
    assert_eq!(step.flight_target(), Some([4., 5., 6.]));
    assert_eq!(step.world.units().get(key).unwrap().complex.mCollisionResolutionCount, 0.);
    step.next_flight_waypoint();
    assert_eq!(step.flight_target(), None);
}

#[test]
fn empty_paratrooper_bomber_skips_the_flight_target_until_loaded() {
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(4);
    let mut class = crate::world::UnitClass::new();
    class.fields.mIsParatrooperBomber = true;
    world.unit_classes_mut().insert(id, class);
    let mut aircraft = Box::new(crate::world::Unit::new(true));
    aircraft.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    aircraft.unit.mUnitClass = Some(id);
    let at = [2.5, 3.5, 1.];
    let mut path = Box::<EeUnitsWaypoints>::default();
    path.add(at, [0.; 3]);
    aircraft.waypoints = Some(path);
    let (key, unit) = world.units_mut().insert(aircraft, false);
    assert_eq!(UnitStep::for_tick(&mut world, unit).flight_target(), None);
    let (passenger, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.units_mut().get_mut(key).unwrap().complex.mCargo.push(Some(passenger));
    assert_eq!(UnitStep::for_tick(&mut world, unit).flight_target(), Some(at));
}

#[test]
fn dolphin_path_releases_each_observed_draw_before_publishing_once() {
    use crate::astar::path_splice::EePathPoint;
    use std::sync::{Arc, Mutex};
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.terrain.create_flat_mesh(8, 8);
    // The diamond's middle row spans the entire route.
    let path = [5., 4., 3.].map(|x| EePathPoint { x, y: 7., z: 0. });
    for point in &path {
        assert!(map.terrain.is_valid_tile(point.x as u32, point.y as u32));
    }
    for x in 3..=6 {
        for y in 7..=8 {
            map.terrain.set_z(x, y, -4.);
        }
    }
    world.install_map(map);
    world.set_standalone_rate(2, 1.);
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = 0x1b;
    class.fields.mUnitType = 0x295;
    let id = crate::ids::ClassId::new(27);
    world.unit_classes_mut().insert(id, class);
    let mut dolphin = Box::new(crate::world::Unit::new(true));
    dolphin.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    dolphin.unit.mUnitClass = Some(id);
    dolphin.waypoints = Some(Box::default());
    dolphin.complex.mIsPathDone = false;
    let (key, unit) = world.units_mut().insert(dolphin, false);
    world.restore_gameplay_seed(35);
    world.observe_draws(move |_, world| {
        let unit = world.units().get(key).unwrap();
        assert!(!unit.complex.mIsPathDone);
        assert!(unit.waypoints.as_ref().unwrap().is_empty());
    });
    let owner = Arc::new(crate::world::game_hooks::TestOwner(Mutex::new(world)));
    let delivery = PathDelivery::Found(&path);
    let mut expected = ee_base::random::URandom::new(35);
    for _ in 0..7 {
        expected.generate();
    }
    assert!((owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| publish_route(owner.as_ref(), unit, delivery, sim_world))
        .is_none());
    let mut world = owner.0.lock().unwrap();
    let dolphin = world.units().get(key).unwrap();
    assert!(dolphin.complex.mIsPathDone);
    assert_eq!(dolphin.waypoints.as_ref().unwrap().locations().len(), 3);
    assert_eq!(world.gameplay_seed(), expected.seed);

    // The replacement's matching key must not receive the pending path,
    // consume another draw, or have its outputs drained.
    world.observe_draws(move |_, world| {
        let mut replacement = crate::World::new();
        let mut dolphin = Box::new(crate::world::Unit::new(true));
        dolphin.waypoints = Some(Box::default());
        dolphin.complex.mIsPathDone = false;
        assert_eq!(replacement.units_mut().insert(dolphin, false).0, key);
        replacement.restore_gameplay_seed(93);
        replacement.request_replant(7);
        *world = replacement;
    });
    drop(world);
    assert!((owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| publish_route(owner.as_ref(), unit, delivery, sim_world))
        .is_none());
    let world = owner.0.lock().unwrap();
    let dolphin = world.units().get(key).unwrap();
    assert!(!dolphin.complex.mIsPathDone);
    assert!(dolphin.waypoints.as_ref().unwrap().is_empty());
    assert_eq!(world.gameplay_seed(), 93);
    assert!(world.has_outputs());
}

#[test]
fn naval_adjustment_and_route_installation_share_the_waypoint_edit() {
    for smooth in [false, true] {
        let mut world = crate::World::new();
        let mut class = crate::world::UnitClass::new();
        class.fields.mCategory = 4;
        let id = crate::ids::ClassId::new(4);
        world.unit_classes_mut().insert(id, class);
        let mut ship = Box::new(crate::world::Unit::new(true));
        ship.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        ship.rts.mTileX = 3;
        ship.rts.mTileY = 2;
        ship.unit.mUnitClass = Some(id);
        ship.waypoints = Some(Box::default());
        let (key, unit) = world.units_mut().insert(ship, false);
        let mut path = vec![[7.5, 4.5, 0.], [4.5, 3.5, 0.], [3.5, 2.5, 0.]];
        assert!(UnitStep::for_tick(&mut world, unit).take_route(&mut path, smooth).is_none());
        let list = world.units().get(key).unwrap().waypoints.as_deref().unwrap();
        assert_eq!(list.locations(), [path[1], path[0]]);
    }
}

#[test]
fn uncaptured_waypoint_checks_only_yield_for_real_completions() {
    use crate::units::cls_condition::WaypointCheck;
    use WaypointResult::{Answer, Last, Wait};
    let mut world = crate::World::new();
    crate::astar::pm::install(&mut world);
    let mut member = Box::new(crate::world::Unit::new(true));
    member.rts.mUnitID = 13;
    member.waypoints = Some(Box::default());
    let (key, unit) = world.units_mut().insert(member, false);
    assert_eq!(
        UnitStep::for_tick(&mut world, unit).check_waypoints(WaypointCheck::Empty),
        Wait(PathCall::CompletePath { unit: crate::ids::UnitHandle::from_u64(unit) }, AfterPath::Unit(Refresh::Empty))
    );
    let route = world.units_mut().get_mut(key).unwrap().waypoints.as_deref_mut().unwrap();
    route.add([1., 2., 0.], [0.; 3]);
    assert_eq!(UnitStep::for_tick(&mut world, unit).check_waypoints(WaypointCheck::Last), Answer(true));
    assert_eq!(WaypointProbe::Advance.check(&mut UnitStep::for_tick(&mut world, unit)), Some(true));

    world.shared.recording.attach(std::io::sink(), &[]).unwrap();
    assert_eq!(UnitStep::for_tick(&mut world, unit).check_waypoints(WaypointCheck::Last), Last);
    assert_eq!(WaypointProbe::Advance.check(&mut UnitStep::for_tick(&mut world, unit)), None);
    UnitStep::for_tick(&mut world, unit).drop_path();
    assert_eq!(
        UnitStep::for_tick(&mut world, unit).check_waypoints(WaypointCheck::Empty),
        Wait(PathCall::HasAutoPath { unit: crate::ids::UnitHandle::from_u64(unit) }, AfterPath::Auto)
    );
}

#[test]
fn group_completion_rechecks_route_length_before_unit_completion() {
    use crate::units::{cls_condition::WaypointCheck, group_obj::PathRequest};
    use WaypointResult::{Answer, Wait};
    let mut world = crate::World::new();
    let request = crate::astar::request::from_record_in(&mut world, Default::default());
    let mut group = crate::world::group::Group::default();
    group.requests.insert(1, PathRequest { path: request, unit_ids: vec![8], ..Default::default() });
    let group = world.groups_mut().alloc(group);
    let mut member = Box::new(crate::world::Unit::new(true));
    member.rts.mUnitID = 8;
    member.complex.mActiveGroup = Some(group);
    member.complex.mCollisionState = 2;
    member.waypoints = Some(Box::default());
    let (id, unit) = world.units_mut().insert(member, false);
    assert_eq!(
        UnitStep::for_tick(&mut world, unit).check_waypoints(WaypointCheck::Empty),
        Wait(PathCall::HasAutoPath { unit: crate::ids::UnitHandle::from_u64(unit) }, AfterPath::Auto)
    );
    assert_eq!(
        AfterPath::Auto.resume(UnitStep::for_tick(&mut world, unit), true),
        Wait(PathCall::IsPathDone { unit: crate::ids::UnitHandle::from_u64(unit) }, AfterPath::Done)
    );
    assert_eq!(
        AfterPath::Done.resume(UnitStep::for_tick(&mut world, unit), false),
        Wait(PathCall::CompleteAutoPath { request }, AfterPath::Group(Refresh::Empty))
    );
    let route = world.units_mut().get_mut(id).unwrap().waypoints.as_deref_mut().unwrap();
    for x in [1., 2., 3.] {
        route.add([x, 1., 0.], [0.; 3]);
    }
    assert_eq!(AfterPath::Group(Refresh::Empty).resume(UnitStep::for_tick(&mut world, unit), false), Answer(false));
    assert_eq!(world.units().get(id).unwrap().complex.mCollisionState, 2);
    world.units_mut().get_mut(id).unwrap().waypoints.as_deref_mut().unwrap().pop_front();
    assert_eq!(
        AfterPath::Group(Refresh::Empty).resume(UnitStep::for_tick(&mut world, unit), false),
        Wait(PathCall::CompletePath { unit: crate::ids::UnitHandle::from_u64(unit) }, AfterPath::Unit(Refresh::Empty))
    );
    UnitStep::for_tick(&mut world, unit).drop_path();
    assert_eq!(AfterPath::Unit(Refresh::Empty).resume(UnitStep::for_tick(&mut world, unit), false), Answer(true));
    assert_eq!(world.units().get(id).unwrap().complex.mCollisionState, 0);
}

#[test]
fn retrieving_the_next_point_keeps_original_presence_across_completion() {
    use crate::units::cls_condition::WaypointCheck;
    use WaypointResult::{Answer, Wait};
    let mut world = crate::World::new();
    let mut member = Box::new(crate::world::Unit::new(true));
    let mut route = Box::<EeUnitsWaypoints>::default();
    route.add([1., 1., 0.], [0.; 3]);
    member.waypoints = Some(route);
    let (_, unit) = world.units_mut().insert(member, false);
    let after = AfterPath::Unit(Refresh::Next { had_point: true });
    assert_eq!(
        UnitStep::for_tick(&mut world, unit).check_waypoints(WaypointCheck::Next),
        Wait(
            PathCall::CompletePath { unit: crate::ids::UnitHandle::from_u64(unit) },
            AfterPath::Unit(Refresh::Next { had_point: true })
        )
    );
    UnitStep::for_tick(&mut world, unit).drop_path();
    assert_eq!(after.resume(UnitStep::for_tick(&mut world, unit), false), Answer(true));
    assert_eq!(
        AfterPath::Unit(Refresh::Next { had_point: false }).resume(UnitStep::for_tick(&mut world, unit), false),
        Answer(false)
    );
}

#[test]
fn found_path_finishes_before_the_location_callback_and_detours_wait_for_reset() {
    use crate::astar::path_splice::EePathPoint;
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(crate::units::location::GOAL_LOCATION, false, 0);
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    actor.complex.mGoalState = Some(goal);
    actor.complex.mIsPathDone = false;
    actor.waypoints = Some(Box::default());
    let (id, unit) = world.units_mut().insert(actor, false);
    let initial = [EePathPoint { x: 5., y: 3., z: 0. }];
    assert!(matches!(
        UnitStep::for_tick(&mut world, unit).publish_path(PathDelivery::Found(&initial)),
        Snap::Location(_)
    ));
    assert!(world.units().get(id).unwrap().complex.mIsPathDone);
    let detour = [EePathPoint { x: 6., y: 4., z: 0. }];
    assert!(matches!(
        UnitStep::for_tick(&mut world, unit).publish_path(PathDelivery::Detour { points: &detour, replace: true }),
        Snap::Ready(None)
    ));
    assert_eq!(world.units().get(id).unwrap().waypoints.as_ref().unwrap().locations(), [[6., 4., 0.]]);
    world.units_mut().get_mut(id).unwrap().complex.mGoalState = None;
    assert!(matches!(UnitStep::for_tick(&mut world, unit).publish_path(PathDelivery::AfterReset), Snap::Ready(None)));
    world.units_mut().get_mut(id).unwrap().complex.mGoalState = Some(goal);
    UnitStep::for_tick(&mut world, unit).drop_path();
    assert!(matches!(
        UnitStep::for_tick(&mut world, unit).publish_path(PathDelivery::Failed(&[])),
        Snap::Ready(Some(_))
    ));
}

#[test]
fn standalone_path_delivery_filters_the_installed_maps_edge() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.mL195608 = 6;
    map.rts.mL19560C = 10;
    map.rts.mL195610 = 8;
    world.install_map(map);
    world.set_standalone_rate(2, 1.);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.waypoints = Some(Box::default());
    let (id, handle) = world.units_mut().insert(unit, false);
    let mut step = UnitStep::for_tick(&mut world, handle);
    step.edit_path(PathEdit::AppendReversed(&[[4., 4., 0.], [6., 0., 0.]]));
    let list = world.units().get(id).unwrap().waypoints.as_ref().unwrap();
    assert_eq!(list.locations(), [[4., 4., 0.]]);
}

#[test]
fn advancing_an_auto_goal_observes_the_route_after_the_last_recorded_probe() {
    use crate::units::{
        cls_condition::WaypointCheck,
        goals::EeUnitsGoalQueue,
        location::{EeUnitsLocationGoal, GOAL_LOCATION},
    };
    use WaypointResult::{Answer, Wait};

    let mut world = crate::World::new();
    crate::astar::pm::install(&mut world);
    let current = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
    let next = world.goals_mut().alloc(GOAL_LOCATION, false, 1);
    let location = EeUnitsLocationGoal { auto_waypoint: true, ..Default::default() };
    world.goals_mut().set_kind_state(current, crate::world::GoalKind::Location(location));
    let mut member = Box::new(crate::world::Unit::new(true));
    member.rts.mUnitID = 13;
    member.waypoints = Some(Box::default());
    member.complex.mGoalState = Some(current);
    member.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { goals: vec![Some(current)], ..Default::default() }));
    let (key, unit) = world.units_mut().insert(member, false);
    let check = |world: &mut crate::World| UnitStep::for_tick(world, unit).check_waypoints(WaypointCheck::Advance);
    assert_eq!(check(&mut world), Answer(false));
    world.units_mut().get_mut(key).unwrap().owned_goal_queue_mut(0).unwrap().goals.push(Some(next));
    assert_eq!(check(&mut world), Answer(true));

    world.shared.recording.attach(std::io::sink(), &[]).unwrap();
    assert_eq!(
        check(&mut world),
        Wait(PathCall::IsPathDone { unit: crate::ids::UnitHandle::from_u64(unit) }, AfterPath::CheckAuto)
    );
    assert_eq!(AfterPath::CheckAuto.resume(UnitStep::for_tick(&mut world, unit), false), Answer(false));
    assert_eq!(
        AfterPath::CheckAuto.resume(UnitStep::for_tick(&mut world, unit), true),
        Wait(PathCall::HasAutoPath { unit: crate::ids::UnitHandle::from_u64(unit) }, AfterPath::CheckRoute)
    );
    assert_eq!(AfterPath::CheckRoute.resume(UnitStep::for_tick(&mut world, unit), true), Answer(false));
    assert_eq!(AfterPath::CheckRoute.resume(UnitStep::for_tick(&mut world, unit), false), Answer(true));
    world.units_mut().get_mut(key).unwrap().waypoints = None;
    assert_eq!(AfterPath::CheckRoute.resume(UnitStep::for_tick(&mut world, unit), false), Answer(false));
}

#[test]
fn routing_group_members_keep_the_same_turn_out_of_a_choke() {
    let path = [[1., 1., 0.], [2., 1., 0.], [2., 2., 0.], [2., 3., 0.]];
    for nearby in 1..=3 {
        let route = skip_near_start(&path, &mut |i| i < nearby);
        assert_eq!(route, path[1..], "nearby sectors: {nearby}");
    }
    assert_eq!(skip_near_start(&path[1..], &mut |_| true), Vec::<[f32; 3]>::new());
}

#[test]
fn routing_naval_thinning_keeps_channel_bends_and_reversals() {
    let path = [[1., 1., 0.], [2., 1., 0.], [2., 2., 0.], [2., 1., 0.]];
    assert_eq!(thin_path(&path, 3), path);
}

#[test]
fn near_fleet_waypoint_requires_a_clear_short_leg() {
    assert!(clear_leg((3, 4), (5, 6), |_| true));
    assert!(!clear_leg((3, 4), (5, 6), |pt| pt != [4, 5]));
    assert!(!clear_leg((5, 6), (3, 4), |pt| pt != [4, 6]));
    assert!(!clear_leg((3, 4), (12, 4), |_| true));
}

#[test]
fn fleet_edge_escape_only_publishes_a_connected_route() {
    let route = edge_route([6, 52], [41, 28], 0, |[x, y]| x + y > 57).unwrap();
    let mut prev = [6, 52];
    for p in route {
        assert!(p[0] + p[1] > 57);
        assert_eq!(p[0].abs_diff(prev[0]) + p[1].abs_diff(prev[1]), 1);
        prev = p;
    }
    assert_eq!(prev, [41, 28]);
    assert_eq!(edge_route([1, 58], [14, 50], 0, |[x, _]| x != 4), None);
    assert_eq!(edge_route([1, 58], [14, 50], 1, |[x, _]| x != 4), None);
}

fn fleet_berth_fixture(domain: u8, terrain: i32) -> (crate::World, u64, [f32; 3]) {
    use crate::units::location::{EeUnitsLocationGoal, GOAL_LOCATION};
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.mSize = 32;
    map.rts.mL195610 = 32;
    map.reserve_tiles(1024);
    map.reset_grid(1024);
    for x in 0..32 {
        for y in 0..32 {
            let (slot, _) = map.take_next_tile(0.0).unwrap();
            map.set_grid_slot(x, y, Some(slot));
            map.tile_mut(x as i64, y as i64).unwrap().set_terrain_type(terrain);
        }
    }
    world.install_map(map);
    let class_id = crate::ids::ClassId::new(4);
    let mut class = crate::world::UnitClass::new();
    class.fields.mDomains = domain;
    class.fields.mTerrainTypes[terrain as usize] = true;
    world.unit_classes_mut().insert(class_id, class);
    let goal = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
    let location = [5.5, 6.5, 0.];
    world.goals_mut().set_kind_state(
        goal,
        crate::world::goal::GoalKind::Location(EeUnitsLocationGoal { location, ..Default::default() }),
    );
    let mut ship = Box::new(crate::world::Unit::new(true));
    ship.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    ship.unit.mUnitClass = Some(class_id);
    ship.rts.mTileX = 3;
    ship.rts.mTileY = 4;
    ship.complex.mGoalState = Some(goal);
    ship.complex.mActiveGroup = Some(world.groups_mut().alloc(Default::default()));
    let mut path = Box::<EeUnitsWaypoints>::default();
    path.add([3.5, 6.5, 0.], [3.5, 4.5, 0.]);
    ship.waypoints = Some(path);
    let (_, handle) = world.units_mut().insert(ship, true);
    (world, handle, location)
}

#[test]
fn a_failed_search_at_the_start_tile_can_leave_a_crowded_fleet() {
    use crate::astar::path_splice::EePathPoint;
    use crate::units::group::{EE_MOVEMENT_SEA, EE_MOVEMENT_SPACE};
    use crate::units::location::EeUnitsLocationGoal;
    for (domain, terrain) in [(EE_MOVEMENT_SEA, 1), (EE_MOVEMENT_SPACE, 12)] {
        let (mut world, handle, _) = fleet_berth_fixture(domain, terrain);
        let ship = world.units_mut().get_by_handle_mut(handle).unwrap();
        ship.rts.mPlayer = crate::ids::PlayerId::new(1);
        ship.physical_model.location.m[0][3] = 3.9;
        ship.physical_model.location.m[1][3] = 4.1;
        ship.complex.mHasArrived = true;
        ship.complex.mIsPathDone = true;
        let goal = ship.complex.mGoalState.unwrap();
        let mut peer = Box::new(crate::world::Unit::new(true));
        peer.rts.mPlayer = ship.rts.mPlayer;
        peer.unit.mUnitClass = ship.unit.mUnitClass;
        peer.complex.mIsCollidable = 1;
        peer.rts.mTileX = 4;
        peer.rts.mTileY = 4;
        let (_, other) = world.units_mut().insert(peer, true);
        world.map_mut().unwrap().tile_mut(4, 4).unwrap().add_unit_raw(UnitHandle::from_u64(other).unwrap());
        world.units_mut().get_by_handle_mut(handle).unwrap().add_contact_head(other);
        let location = [15.5, 4.5, 0.];
        let assign = |world: &mut crate::World, location, auto_waypoint| {
            world.goals_mut().set_kind_state(
                goal,
                crate::world::goal::GoalKind::Location(EeUnitsLocationGoal {
                    location,
                    auto_waypoint,
                    ..Default::default()
                }),
            );
        };
        let deliver = |world: &mut crate::World, point: [f32; 3]| {
            let mut step = UnitStep::for_tick(world, handle);
            step.drop_path();
            let [x, y, z] = point;
            assert!(matches!(
                step.publish_path(PathDelivery::Failed(&[EePathPoint { x, y, z }])),
                Snap::Ready(Some(_))
            ));
            world.units().get_by_handle(handle).unwrap().waypoints.as_deref().unwrap().back().unwrap().location
        };
        let start = [3.5, 4.5, 0.];
        let partial = [3.5, 5.5, 0.];
        assign(&mut world, location, true);
        assert_eq!(deliver(&mut world, start), start, "automatic leg");
        assign(&mut world, [6.5, 4.5, 0.], false);
        assert_eq!(deliver(&mut world, start), start, "close approach");
        assign(&mut world, location, false);
        assert_eq!(deliver(&mut world, partial), partial, "usable fallback");
        world.units_mut().get_by_handle_mut(other).unwrap().rts.mPlayer = crate::ids::PlayerId::new(2);
        assert_eq!(deliver(&mut world, start), start, "enemy contact");
        world.units_mut().get_by_handle_mut(other).unwrap().rts.mPlayer = crate::ids::PlayerId::new(1);
        world.units_mut().get_by_handle_mut(handle).unwrap().complex.mVelocity = 0.01875;
        assert_eq!(deliver(&mut world, start), start, "still moving through traffic");
        world.units_mut().get_by_handle_mut(handle).unwrap().complex.mVelocity = 0.;
        assert_eq!(deliver(&mut world, start), location);
        let ship = world.units().get_by_handle(handle).unwrap();
        let path = ship.waypoints.as_deref().unwrap();
        assert_ne!(path.front().unwrap().location[1], 4.5);
        assert_eq!(ship.complex.mGoalState, Some(goal));
        assert!(!ship.complex.mHasArrived);
    }
}

#[test]
fn fleet_finishes_across_a_waypoint_boundary_only_on_a_clear_forward_approach() {
    use crate::units::group::{EE_MOVEMENT_SEA, EE_MOVEMENT_SPACE};
    for (domain, terrain) in [(EE_MOVEMENT_SEA, 1), (EE_MOVEMENT_SPACE, 12)] {
        let (mut world, handle, goal) = fleet_berth_fixture(domain, terrain);
        // Physics accepted (3.5, 6.5) just after the bow crossed into tile 4.
        // The assigned berth is one tile ahead, still over 1.5 units away.
        let ship = world.units_mut().get_by_handle_mut(handle).unwrap();
        ship.rts.mTileX = 4;
        ship.rts.mTileY = 6;
        ship.complex.mHasArrived = true;
        let m = &mut ship.physical_model.location.m;
        m[0][3] = 4.01;
        m[1][3] = 6.08;
        m[0][1] = 1.0;
        m[1][1] = 0.0;
        let tail = |w: &mut crate::World| UnitStep::for_tick(w, handle).ship_continuation();
        assert_eq!(tail(&mut world), Some(vec![goal]));
        world.map_mut().unwrap().tile_mut(5, 6).unwrap().set_terrain_type(0);
        assert_eq!(tail(&mut world), None);
        world.map_mut().unwrap().tile_mut(5, 6).unwrap().set_terrain_type(terrain);
        world.units_mut().get_by_handle_mut(handle).unwrap().physical_model.location.m[0][1] = -1.0;
        assert_eq!(tail(&mut world), None);
        let m = &mut world.units_mut().get_by_handle_mut(handle).unwrap().physical_model.location.m;
        m[0][1] = 1.0;
        m[0][3] = 4.2;
        assert_eq!(tail(&mut world), None, "already within the berth");
        let ship = world.units_mut().get_by_handle_mut(handle).unwrap();
        ship.physical_model.location.m[0][3] = 4.01;
        ship.complex.mActiveGroup = None;
        assert_eq!(tail(&mut world), None);
    }
}

#[test]
fn fleet_approaches_an_occupied_berth_without_crossing_another_hull() {
    use crate::units::group::{EE_MOVEMENT_SEA, EE_MOVEMENT_SPACE};
    use crate::units::location::EeUnitsLocationGoal;
    for (domain, terrain) in [(EE_MOVEMENT_SEA, 1), (EE_MOVEMENT_SPACE, 12)] {
        let (mut world, handle, _) = fleet_berth_fixture(domain, terrain);
        let unit = world.units_mut().get_by_handle_mut(handle).unwrap();
        unit.rts.mPlayer = crate::ids::PlayerId::new(1);
        unit.rts.mTileY = 7;
        unit.physical_model.location.m[0][3] = 3.7;
        unit.physical_model.location.m[1][3] = 7.01;
        unit.complex.mHasArrived = true;
        let goal = unit.complex.mGoalState.unwrap();
        let mut peer = Box::new(crate::world::Unit::new(true));
        peer.unit.mUnitClass = unit.unit.mUnitClass;
        peer.rts.mPlayer = unit.rts.mPlayer;
        peer.complex.mIsCollidable = 1;
        let (_, other) = world.units_mut().insert(peer, true);
        let location = [21.5, 7.5, 0.];
        world.goals_mut().set_kind_state(
            goal,
            crate::world::goal::GoalKind::Location(EeUnitsLocationGoal { location, ..Default::default() }),
        );
        let tail = |w: &mut crate::World| UnitStep::for_tick(w, handle).ship_continuation();
        assert_eq!(tail(&mut world).unwrap().last(), Some(&location));
        world.map_mut().unwrap().tile_mut(21, 7).unwrap().add_unit_raw(UnitHandle::from_u64(other).unwrap());
        let approach = tail(&mut world).unwrap();
        assert_eq!(approach.last(), Some(&[20.5, 7.5, 0.]));
        assert!(!approach.contains(&location));
        // A collision retry closer to the berth can use the same approach.
        world.units_mut().get_by_handle_mut(handle).unwrap().rts.mTileX = 10;
        assert!(UnitStep::for_tick(&mut world, handle).fleet_escape());
        let unit = world.units().get_by_handle(handle).unwrap();
        assert_eq!(unit.complex.mGoalState, Some(goal));
        assert_eq!(unit.waypoints.as_deref().unwrap().back().unwrap().location, [20.5, 7.5, 0.]);
        // The existing short collision and enemy-blocker rules still apply.
        world.units_mut().get_by_handle_mut(handle).unwrap().rts.mTileX = 18;
        assert!(!UnitStep::for_tick(&mut world, handle).fleet_escape());
        world.units_mut().get_by_handle_mut(handle).unwrap().rts.mTileX = 10;
        world.units_mut().get_by_handle_mut(other).unwrap().rts.mPlayer = crate::ids::PlayerId::new(2);
        assert!(!UnitStep::for_tick(&mut world, handle).fleet_escape());
    }
}

#[test]
fn long_fallback_continues_only_after_arrival_and_only_to_a_reachable_berth() {
    use crate::units::group::{EE_MOVEMENT_SEA, EE_MOVEMENT_SPACE};
    use crate::units::location::EeUnitsLocationGoal;
    for (domain, terrain) in [(EE_MOVEMENT_SEA, 1), (EE_MOVEMENT_SPACE, 12)] {
        let (mut world, handle, _) = fleet_berth_fixture(domain, terrain);
        let unit = world.units_mut().get_by_handle_mut(handle).unwrap();
        unit.rts.mTileY = 6;
        let goal = unit.complex.mGoalState.unwrap();
        let location = [21.5, 6.5, 0.];
        world.goals_mut().set_kind_state(
            goal,
            crate::world::goal::GoalKind::Location(EeUnitsLocationGoal { location, ..Default::default() }),
        );
        assert!(UnitStep::for_tick(&mut world, handle).ship_continuation().is_none());
        world.units_mut().get_by_handle_mut(handle).unwrap().complex.mHasArrived = true;
        let tail = UnitStep::for_tick(&mut world, handle).ship_continuation().unwrap();
        assert_eq!(tail.last(), Some(&location));
        world.map_mut().unwrap().tile_mut(21, 6).unwrap().set_terrain_type(0);
        assert!(UnitStep::for_tick(&mut world, handle).ship_continuation().is_none());
    }
}

#[test]
fn stranded_fleet_uses_a_free_lane_once_and_keeps_its_berth() {
    use crate::units::group::{EE_MOVEMENT_SEA, EE_MOVEMENT_SPACE};
    for (domain, terrain) in [(EE_MOVEMENT_SEA, 1), (EE_MOVEMENT_SPACE, 12)] {
        let (mut world, handle, location) = fleet_berth_fixture(domain, terrain);
        let mut peer = Box::new(crate::world::Unit::new(true));
        peer.complex.mIsCollidable = 1;
        let (_, other) = world.units_mut().insert(peer, true);
        world.map_mut().unwrap().tile_mut(3, 5).unwrap().add_unit_raw(UnitHandle::from_u64(other).unwrap());
        assert!(UnitStep::for_tick(&mut world, handle).fleet_escape());
        let unit = world.units().get_by_handle(handle).unwrap();
        let path = unit.waypoints.as_deref().unwrap();
        assert_eq!(path.front().unwrap().location, [4.5, 4.5, 0.]);
        assert_eq!(path.back().unwrap().location, location);
        assert_eq!(unit.complex.mCollisionState, 1);
        assert!(!UnitStep::for_tick(&mut world, handle).fleet_escape());
        world.map_mut().unwrap().tile_mut(5, 6).unwrap().add_unit_raw(UnitHandle::from_u64(other).unwrap());
        assert!(!UnitStep::for_tick(&mut world, handle).fleet_escape());
    }
}

#[test]
fn fleet_takes_a_clear_berth_before_turning_toward_a_short_endpoint() {
    use crate::units::group::{EE_MOVEMENT_SEA, EE_MOVEMENT_SPACE};
    for (domain, terrain) in [(EE_MOVEMENT_SEA, 1), (EE_MOVEMENT_SPACE, 12)] {
        let (mut world, handle, location) = fleet_berth_fixture(domain, terrain);
        world.map_mut().unwrap().tile_mut(4, 5).unwrap().set_terrain_type(0);
        assert!(UnitStep::for_tick(&mut world, handle).fleet_finish(location).is_none());
        world.map_mut().unwrap().tile_mut(4, 5).unwrap().set_terrain_type(terrain);
        assert_eq!(UnitStep::for_tick(&mut world, handle).fleet_finish(location), Some(vec![location]));
        // A shore tile beside the berth prevents a direct shortcut.
        // The intermediate tile still permits a forward approach.
        world.map_mut().unwrap().tile_mut(5, 5).unwrap().set_terrain_type(0);
        let tail = UnitStep::for_tick(&mut world, handle).fleet_finish(location).unwrap();
        assert_eq!(tail, vec![[4.5, 6.5, 0.], location]);
        world.map_mut().unwrap().tile_mut(5, 5).unwrap().set_terrain_type(terrain);
        let mut peer = Box::new(crate::world::Unit::new(true));
        peer.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        peer.unit.mUnitClass = world.units().get_by_handle(handle).unwrap().unit.mUnitClass;
        peer.unit.mHitPoints = 10;
        peer.complex.mIsCollidable = 1;
        peer.complex.mVelocity = 0.5;
        let (_, other) = world.units_mut().insert(peer, true);
        world.map_mut().unwrap().tile_mut(4, 5).unwrap().add_unit_raw(UnitHandle::from_u64(other).unwrap());
        assert!(UnitStep::for_tick(&mut world, handle).fleet_finish(location).is_none());
        // A fallback on the first playable row keeps its original approach
        // and gains a complete route to the assigned berth.
        world.map_mut().unwrap().rts.mL195608 = 8;
        let far = [9.5, 6.5, 0.];
        let tail = UnitStep::for_tick(&mut world, handle).fleet_finish(far).unwrap();
        assert_eq!(tail[0], [3.5, 6.5, 0.]);
        assert_eq!(tail.last(), Some(&far));
        assert!(tail.iter().all(|p| p[0].floor() + p[1].floor() > 8.));
        world.map_mut().unwrap().rts.mL195608 = 0;
        assert!(UnitStep::for_tick(&mut world, handle).fleet_finish(far).is_none());
        let path = world.units_mut().get_by_handle_mut(handle).unwrap().waypoints.as_deref_mut().unwrap();
        path.add([3.5, 7.5, 0.], [3.5, 4.5, 0.]);
        path.add([3.5, 8.5, 0.], [3.5, 4.5, 0.]);
        let can_skip = |w: &crate::World| near_fleet_waypoint(w, handle, w.units().get_by_handle(handle).unwrap(), 2.);
        assert_eq!(can_skip(&world), domain == EE_MOVEMENT_SPACE);
        assert!(near_fleet_waypoint(&world, handle, world.units().get_by_handle(handle).unwrap(), 1.5));
        world.map_mut().unwrap().tile_mut(3, 5).unwrap().set_terrain_type(0);
        assert!(!can_skip(&world));
        world.map_mut().unwrap().tile_mut(3, 5).unwrap().set_terrain_type(terrain);
        let path = world.units_mut().get_by_handle_mut(handle).unwrap().waypoints.as_deref_mut().unwrap();
        path.pop_back();
        path.add([4.5, 7.5, 0.], [3.5, 4.5, 0.]);
        assert!(!can_skip(&world));
        world.units_mut().get_by_handle_mut(handle).unwrap().complex.mActiveGroup = None;
        assert!(UnitStep::for_tick(&mut world, handle).fleet_finish(location).is_none());
    }
}
