//! goal_reads.rs' tests: a worker's queued builds as line segments, and a selection that changes between two reads.

use super::*;
use ee_sim::ids::UnitHandle;

fn set_position(t: &mut GeTransformation, x: f32, y: f32, z: f32) {
    (t.m[0][3], t.m[1][3], t.m[2][3]) = (x, y, z);
}

#[test]
fn queued_builds_extend_only_the_primary_path_and_skip_dead_sites() {
    use ee_sim::units::{goals::EeUnitsGoalQueue, location::EeUnitsLocationGoal};
    let mut world = World::new();
    let class_id = ee_sim::ids::ClassId::new(1);
    let mut class = ee_sim::world::UnitClass::new();
    class.fields.mCategory = 2;
    class.fields.mTileSize = 2;
    world.unit_classes_mut().insert(class_id, class);
    let [first, dead, last] = [6., 8., 10.].map(|x| {
        let mut site = Box::new(ee_sim::world::Unit::new(true));
        site.rts.mIsValid = true;
        site.unit.mUnitClass = Some(class_id);
        set_position(&mut site.physical_model.location, x, 5., 0.);
        world.units_mut().insert(site, false).0
    });
    world.units_mut().get_mut(dead).unwrap().rts.mIsValid = false;
    let active = world.goals_mut().alloc(1, false, 0);
    world.goals_mut().set_kind_state(
        active,
        ee_sim::world::GoalKind::Location(EeUnitsLocationGoal { location: [3., 4., 0.], ..Default::default() }),
    );
    let mut worker = Box::new(ee_sim::world::Unit::new(true));
    set_position(&mut worker.physical_model.location, 1., 2., 0.);
    worker.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { goals: vec![Some(active)], ..Default::default() }));
    worker.push_owned_goal_queue(Box::default());
    worker.complex.mCitizenBuildQueue = vec![Some(first), None, Some(dead), Some(last)];
    let (key, handle) = world.units_mut().insert(worker, false);
    let group = world
        .groups_mut()
        .alloc(ee_sim::world::Group { units: vec![UnitHandle::from_u64(handle).unwrap()], ..Default::default() });
    let segment = |world: &World, index: u32| {
        let step = goal(
            group,
            GoalSegment {
                unit: 0,
                queue: 0,
                goal: index,
                previous: index.checked_sub(1),
                on_tile: true,
                previous_target: None,
            },
            world,
        );
        [step.from.x, step.from.y, step.to.x, step.to.y]
    };
    assert_eq!(goal_count(group, 0, 0, &world), 3);
    assert_eq!(goal_count(group, 0, 1, &world), 0);
    assert_eq!(segment(&world, 0), [1., 2., 3., 4.]);
    assert_eq!(segment(&world, 1), [3., 4., 6.75, 4.25]);
    assert_eq!(segment(&world, 2), [6.75, 4.25, 10.75, 4.25]);
    let worker = world.units_mut().get_mut(key).unwrap();
    assert_eq!(worker.complex.mCitizenBuildQueue.len(), 4);
    worker.owned_goal_queue_mut(0).unwrap().goals.clear();
    world.units_mut().get_mut(first).unwrap().rts.mIsQueuedForDelete = true;
    assert_eq!(goal_count(group, 0, 0, &world), 1);
    assert_eq!(segment(&world, 0), [1., 2., 10.75, 4.25]);
}

#[test]
fn markers_resolve_the_current_selection_after_a_reorder() {
    let mut world = World::new();
    let units = [1, 2].map(|index| {
        let key = ee_sim::ids::ClassId::new(index);
        let mut class = ee_sim::world::UnitClass::new();
        class.fields.mUnitType = index as u32;
        world.unit_classes_mut().insert(key, class);
        let mut unit = Box::new(ee_sim::world::Unit::new(true));
        unit.unit.mUnitClass = Some(key);
        world.units_mut().insert(unit, false).1
    });
    let group = world.groups_mut().alloc(ee_sim::world::Group {
        units: units.map(|unit| ee_sim::ids::UnitHandle::from_u64(unit).unwrap()).to_vec(),
        ..Default::default()
    });
    assert_eq!(unit(group, 0, &world).unit_type, 1);
    world.groups_mut().get_mut(group).unwrap().units.swap(0, 1);
    assert_eq!(unit(group, 0, &world).unit_type, 2);
}
