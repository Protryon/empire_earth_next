use super::super::rust_goal::EeUnitsGoalHost;
use super::*;
use crate::ids::UnitHandle;

#[test]
fn goal_diagnostics_are_local_to_the_call() {
    let first = EeUnitsGoalHost::default();
    let second = EeUnitsGoalHost::default();
    first.append("debug");
    second.append("other");
    first.append(" line");
    assert_eq!(first.context.dump.into_inner(), "debug line");
    assert_eq!(second.context.dump.into_inner(), "other");
}

#[test]
fn contact_distance_includes_height_and_reads_both_units_in_one_session() {
    let mut world = crate::World::new();
    let mut insert = |position: [f32; 3]| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        for (axis, value) in position.into_iter().enumerate() {
            unit.physical_model.location.m[axis][3] = value;
        }
        world.units_mut().insert(unit, false).1
    };
    let a = insert([1., 2., 3.]);
    let b = insert([4., 6., 15.]);
    assert_eq!(contact_distance(&world, UnitHandle::from_u64(a), UnitHandle::from_u64(b)), 169.);
}

#[test]
fn health_is_resolved_again_after_a_building_part_changes() {
    use crate::world::{Unit, UnitClassUpgrade};
    let mut world = crate::World::new();
    let mut stats = UnitClassUpgrade::new(None);
    stats.fields.mMaxHitPoints = 250;
    let mut part = Box::new(Unit::new(true));
    part.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    part.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
    let (id, part) = world.units_mut().insert(part, false);
    let mut outer = Box::new(Unit::new(true));
    outer.complex.mNextPart = Some(id);
    let (key, outer) = world.units_mut().insert(outer, false);
    assert_eq!(
        next_part_health(&world, UnitHandle::from_u64(outer).unwrap()),
        Some((UnitHandle::from_u64(part).unwrap(), Some(250)))
    );
    assert_eq!(next_part_health(&world, UnitHandle::from_u64(part).unwrap()), None);
    world.units_mut().get_mut(key).unwrap().complex.mNextPart = None;
    assert_eq!(next_part_health(&world, UnitHandle::from_u64(outer).unwrap()), None);
}

#[test]
fn a_deposit_needs_a_load_the_container_takes() {
    let mut world = crate::World::new();
    let mut carrier = Box::new(crate::world::Unit::new(true));
    carrier.unit.mResourceType = 3;
    let (id, source) = world.units_mut().insert(carrier, false);
    let (dest, container) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    for (amount, kind, allowed) in [(0, 1, false), (-1, 3, false), (5, 4, false), (5, 1, true), (5, 3, true)] {
        world.units_mut().get_mut(id).unwrap().unit.mResourceAmount = amount;
        world.units_mut().get_mut(dest).unwrap().unit.mResourceType = kind;
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        assert_eq!(
            (&session as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| deposit_allowed(
                &session,
                UnitHandle::from_u64(source).unwrap(),
                UnitHandle::from_u64(container),
                sim_world
            )),
            allowed
        );
        world = session.0.into_inner().unwrap();
    }
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    assert!(!(&session as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| deposit_allowed(
        &session,
        UnitHandle::from_u64(source).unwrap(),
        None,
        sim_world
    )));
}

#[test]
fn gather_timing_uses_the_work_factor_from_the_same_world_as_the_unit() {
    use crate::world::{Unit, UnitClassUpgrade};
    use ee_data::tables::{EeDataGameVariantFields, SimulationData};

    fn fixture(factor: f32) -> (crate::World, u64, u64) {
        let mut world = crate::World::new();
        let mut data = SimulationData::default();
        data.variants.push(EeDataGameVariantFields { mWorkTimeFactor: factor, ..Default::default() });
        world.install_data(std::sync::Arc::new(data));
        let mut stats = UnitClassUpgrade::new(None);
        stats.fields.mGatherTimes[0] = 8;
        let mut worker = Box::new(Unit::new(true));
        worker.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        worker.unit.mStats = crate::ids::StatsHandle::from_u64(world.register_upgrade(stats));
        let (_, unit) = world.units_mut().insert(worker, true);
        let mut wood = Box::new(Unit::new(false));
        wood.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        wood.unit.mResourceType = 3;
        let (_, resource) = world.units_mut().insert(wood, false);
        (world, unit, resource)
    }

    let (mut a, worker_a, wood_a) = fixture(1.5);
    let (mut b, worker_b, wood_b) = fixture(0.5);
    GatherTime::start(&mut a, UnitHandle::from_u64(worker_a).unwrap(), UnitHandle::from_u64(wood_a));
    GatherTime::start(&mut b, UnitHandle::from_u64(worker_b).unwrap(), UnitHandle::from_u64(wood_b));
    assert_eq!(b.units().get_by_handle(worker_b).unwrap().complex.mWorkTimer, 4);
    assert_eq!(a.units().get_by_handle(worker_a).unwrap().complex.mWorkTimer, 12);
}

#[test]
fn a_resource_without_a_rate_still_controls_variant_scaling() {
    let mut world = crate::World::new();
    let mut resource = Box::new(crate::world::Unit::new(false));
    resource.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
    resource.unit.mResourceType = RESOURCE_STONE as u32;
    let (id, handle) = world.units_mut().insert(resource, false);
    let stone = GatherTime::read(&world, UnitHandle::fixture(999), UnitHandle::from_u64(handle));
    assert_eq!(stone.work_factor, None);
    assert_eq!(stone.work_ticks(), 0);
    assert_eq!(stone.ticks, 0);
    world.units_mut().get_mut(id).unwrap().unit.mResourceType = u32::MAX;
    let unknown = GatherTime::read(&world, UnitHandle::fixture(999), UnitHandle::from_u64(handle));
    assert!(unknown.work_factor.is_some());
    assert_eq!(unknown.ticks, 0);
}
