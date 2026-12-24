use super::*;
use crate::ids::{PatrolGroupId, PlayerHandle, UnitHandle};
use crate::unit_ids::EEUnitGoalKind;
use crate::units::rust_goal::{GoalAction, GoalArgs};

// units by id: 7 -> 0x700, 8 -> 0x800; a complex unit 0x1700 and a player 0x2700 for each
fn unit(id: u32) -> Option<UnitHandle> {
    matches!(id, 7 | 8).then(|| UnitHandle::fixture((id as usize) << 8))
}
fn complex_of(u: UnitHandle) -> Option<UnitHandle> {
    Some(UnitHandle::fixture(u.raw() + 0x1000))
}
fn player_of(u: UnitHandle) -> Option<PlayerHandle> {
    Some(PlayerHandle::fixture(u.raw() + 0x2000))
}
fn plan_of(spec: &EeGoalSpec) -> Option<GoalPlan> {
    plan(spec, &unit, &complex_of, &player_of)
}

#[test]
fn explore_patrol_and_ground() {
    let s = EeGoalSpec::Explore { b1c: true };
    assert_eq!(
        plan_of(&s),
        Some(GoalPlan::new(EEUnitGoalKind::kGoalExplore, true, GoalAction::NewExplore, GoalArgs::None))
    );
    let s = EeGoalSpec::Patrol { b1c: false };
    assert_eq!(
        plan_of(&s),
        Some(GoalPlan::new(EEUnitGoalKind::kGoalPatrol, false, GoalAction::PatrolNewEmpty, GoalArgs::None))
    );
    let route = PatrolGroupId::from_parts(5, 1);
    let s = EeGoalSpec::PatrolRoute { route: Some(route), target: 8, b1c: false };
    let p = plan_of(&s).unwrap();
    assert_eq!((p.kind, p.op), (EEUnitGoalKind::kGoalPatrol, GoalAction::NewPatrol));
    assert_eq!(p.args, GoalArgs::Route { group: Some(route), point: unit(8) });
    let s = EeGoalSpec::AttackGround { point: [1.5, 2.5, 3.5], b1c: false };
    let p = plan_of(&s).unwrap();
    assert_eq!((p.kind, p.op, p.f), (EEUnitGoalKind::kGoalAttackGround, GoalAction::NewGround, [1.5, 2.5, 3.5, 0.0]));
}

#[test]
fn units_resolved_or_none() {
    let s = EeGoalSpec::AttackUnit { attacker: 7, target: 8, convert: true, b1c: true };
    let p = plan_of(&s).unwrap();
    assert_eq!(
        (p.kind, p.arg, p.op, p.args, p.i[0]),
        (
            EEUnitGoalKind::kGoalAttackUnit,
            true,
            GoalAction::NewAttack { convert: true },
            GoalArgs::Units(unit(7), unit(8)),
            0
        )
    );
    let s = EeGoalSpec::AttackUnit { attacker: 7, target: 9, b1c: true, convert: true }; // gone
    assert_eq!(plan_of(&s), None);
    let s = EeGoalSpec::Gather { resource: EE_UNIT_ID_NONE, dropoff: 7, b1c: false }; // no resource: the C++ made the goal anyway
    let p = plan_of(&s).unwrap();
    assert_eq!((p.op, p.args), (GoalAction::NewGather, GoalArgs::Units(None, unit(7))));
    let s = EeGoalSpec::Heal { target: EE_UNIT_ID_NONE, b1c: false };
    assert_eq!(plan_of(&s), None);
    let s = EeGoalSpec::Heal { target: 7, b1c: false };
    assert_eq!(plan_of(&s).map(|p| (p.kind, p.args)), Some((EEUnitGoalKind::kGoalHealUnit, GoalArgs::Unit(unit(7)))));
    let s = EeGoalSpec::Build { target: 8, b1c: false };
    assert_eq!(
        plan_of(&s).map(|p| (p.kind, p.args)),
        Some((
            EEUnitGoalKind::kGoalBuildRepair,
            GoalArgs::Site { player: player_of(unit(8).unwrap()), building: unit(8) }
        ))
    );
}

#[test]
fn locations() {
    let s = EeGoalSpec::Location {
        point: [4.0, 5.0, 6.0],
        forced: true,
        rotating: false,
        facing: 0.75,
        group_movement: true,
    };
    let p = plan_of(&s).unwrap();
    assert_eq!((p.kind, p.arg, p.op), (EEUnitGoalKind::kGoalLocation, true, GoalAction::NewLocation));
    assert_eq!((p.i, p.f, p.group_movement), ([1, 0, 0, 0], [4.0, 5.0, 6.0, 0.75], Some(true)));
    let s = EeGoalSpec::Move { point: [4.0, 5.0], b1c: false };
    let p = plan_of(&s).unwrap();
    assert_eq!((p.arg, p.i, p.f, p.group_movement), (false, [1, 0, 0, 0], [4.0, 5.0, 0.0, 0.0], None));
    let s = EeGoalSpec::Move { point: [4., 5.], b1c: true };
    let p = plan_of(&s).unwrap();
    assert_eq!((p.arg, p.i, p.f), (true, [1, 0, 0, 0], [4.0, 5.0, 0.0, 0.0]));
}

#[test]
fn unload_and_cast_take_longs() {
    let s = EeGoalSpec::Unload { first: 7, tile: [12.9, -3.7], b1c: false };
    let p = plan_of(&s).unwrap();
    assert_eq!(
        (p.kind, p.args, p.i[0], p.i[1]),
        (EEUnitGoalKind::kGoalUnloadTransport, GoalArgs::Unit(complex_of(unit(7).unwrap())), 12, -3)
    );
    let s = EeGoalSpec::Cast {
        caster: 7,
        target: EE_UNIT_ID_NONE,
        tile: [5, 6],
        technology: TechnologyId::new(-1),
        b1c: false,
    };
    let p = plan_of(&s).unwrap();
    assert_eq!(
        (p.kind, p.args, &p.i[..3]),
        (EEUnitGoalKind::kGoalCastCalamity, GoalArgs::Units(unit(7), None), &[5, 6, -1][..])
    );
}

#[test]
fn gather_resolves_both_ids_in_the_borrowed_world() {
    let spec = EeGoalSpec::Gather { resource: 7, dropoff: 8, b1c: false };
    let mut world = crate::World::new();
    let [resource, dropoff] = [7, 8].map(|id| {
        let (_, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        world.unit_ids.register(id, Some(handle));
        handle
    });
    assert_eq!(
        plan_in(&world, &spec),
        Some(GoalPlan { args: GoalArgs::Units(Some(resource), Some(dropoff)), ..plan_of(&spec).unwrap() })
    );
    let absent = plan_in(&crate::World::new(), &spec).unwrap();
    assert_eq!(absent.args, GoalArgs::Units(None, None));
}

#[test]
fn dry_goal_tags_follow_wire_order_and_match_the_live_goal_kinds() {
    use EeGoalSpec::*;
    let specs = [
        Explore { b1c: false },
        AttackGround { point: [0.; 3], b1c: true },
        AttackUnit { attacker: 7, target: 8, convert: true, b1c: true },
        Gather { resource: 7, dropoff: 8, b1c: true },
        Heal { target: 7, b1c: true },
        Patrol { b1c: true },
        PatrolRoute { route: None, target: 7, b1c: true },
        Location { point: [1., 2., 3.], forced: false, rotating: true, facing: 0.75, group_movement: true },
        Unload { first: 7, tile: [3., 2.], b1c: false },
        Move { point: [3., 2.], b1c: false },
        Move { point: [3., 2.], b1c: true },
        Cast { caster: 7, target: 8, tile: [-4, 5], technology: TechnologyId::new(7), b1c: true },
        Build { target: 8, b1c: true },
    ];
    let kinds = [
        EEUnitGoalKind::kGoalExplore,
        EEUnitGoalKind::kGoalAttackGround,
        EEUnitGoalKind::kGoalAttackUnit,
        EEUnitGoalKind::kGoalGather,
        EEUnitGoalKind::kGoalHealUnit,
        EEUnitGoalKind::kGoalPatrol,
        EEUnitGoalKind::kGoalPatrol,
        EEUnitGoalKind::kGoalLocation,
        EEUnitGoalKind::kGoalUnloadTransport,
        EEUnitGoalKind::kGoalLocation,
        EEUnitGoalKind::kGoalLocation,
        EEUnitGoalKind::kGoalCastCalamity,
        EEUnitGoalKind::kGoalBuildRepair,
    ];
    for (n, spec) in specs.iter().enumerate() {
        let trace = crate::units::dry::goal_trace(*spec);
        let plan = plan_of(spec).unwrap();
        assert_eq!((trace.tag, trace.kind, plan.kind), (n as u32 + 1, kinds[n] as u8, kinds[n]));
    }
}

#[test]
fn missing_required_target_does_not_allocate_a_goal() {
    use crate::units::goal_obj;
    let before = goal_obj::goal_counter();
    assert_eq!(
        crate::world::game_hooks::with_world_mut(|sim_world| new_goal(
            &EeGoalSpec::Heal { target: EE_UNIT_ID_NONE, b1c: true },
            sim_world
        )),
        None
    );
    assert_eq!(goal_obj::goal_counter(), before);
    let goal =
        crate::world::game_hooks::with_world_mut(|sim_world| new_goal(&EeGoalSpec::Explore { b1c: true }, sim_world))
            .expect("exploration goal");
    let fields =
        crate::world::game_hooks::with_world_mut(|sim_world| goal_obj::goal_base(Some(goal), sim_world)).unwrap();
    assert_eq!(fields.kind, EEUnitGoalKind::kGoalExplore);
    assert!(fields.b1c);
    assert_eq!(goal_obj::goal_counter(), before.wrapping_add(1));
    crate::world::game_hooks::with_world_mut(|sim_world| goal_obj::dealloc(Some(goal), sim_world));
}

#[test]
fn combat_and_gather_constructors_retain_the_resolved_target_before_the_borrow_ends() {
    use crate::world::{GoalKind, Unit};
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let (key, target) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.rts.tile_x = 4;
    unit.rts.tile_y = -2;
    world.unit_ids.register(8, Some(target));
    let initial = world.units().holders(key).unwrap();
    for (index, spec) in [
        EeGoalSpec::AttackUnit { attacker: EE_UNIT_ID_NONE, target: 8, b1c: true, convert: true },
        EeGoalSpec::Heal { target: 8, b1c: true },
        EeGoalSpec::Gather { resource: 8, dropoff: EE_UNIT_ID_NONE, b1c: true },
    ]
    .iter()
    .enumerate()
    {
        let (id, pending) = Order::Spec(spec).prepare_in(&mut world).unwrap();
        assert!(pending.is_none());
        let goal = world.goals().get(id).unwrap();
        assert!(goal.b1c);
        match (&goal.state, index) {
            (GoalKind::AttackUnit(attack), 0) => {
                assert_eq!((attack.attacker, attack.target, attack.convert), (None, Some(target), 1));
                assert_eq!(attack.tile, [4, -2]);
                assert_eq!(attack.location.map(f32::from_bits), [4.5, -1.5, 0.]);
            }
            (GoalKind::Heal(heal), 1) => assert_eq!(heal.target, Some(target)),
            (GoalKind::Gather(gather), 2) => assert_eq!(gather.handles(), (Some(target), None)),
            _ => panic!("uninitialized goal"),
        }
        assert_eq!(world.units().holders(key).unwrap() - initial, (index + 1) as u32);
    }
}

#[test]
fn location_is_seeded_with_movement_flags_and_no_deferred_callback() {
    let mut world = crate::World::new();
    let mut p = location(true, true, true, [2.5, 3.25, -0.0], 1.5);
    p.group_movement = Some(true);
    p.i[2] = 1;
    p.i[3] = 0x1ff;
    let (_, deferred) = Order::Plan(&p).prepare_in(&mut world).unwrap();
    assert_eq!(deferred, Some(Constructor::Plan(p.clone())));
    world.goals_mut().enable_fixture_orders();
    let (id, deferred) = Order::Plan(&p).prepare_in(&mut world).unwrap();
    assert!(deferred.is_none());
    let goal = world.goals().get(id).unwrap();
    assert!(goal.b1c);
    let crate::world::GoalKind::Location(l) = &goal.state else { panic!() };
    assert_eq!(l.location.map(f32::to_bits), [2.5, 3.25, -0.0].map(f32::to_bits));
    assert_eq!(l.yaw, 1.5);
    assert!(l.forced_move && l.should_face && l.auto_waypoint && l.group_movement);
    assert_eq!(l.group_path_state, 255);
}

#[test]
fn loaded_transport_holds_its_original_carrier_until_tile_search_publishes_the_body() {
    use crate::world::{GoalKind, Unit, UnitClass};
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let class_id = crate::ids::ClassId::new(1);
    let mut class = UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryNavalTransport;
    class.fields.unload_range = 3.25;
    world.unit_classes_mut().insert(class_id, class);
    let (passenger, _) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let mut ship = Box::new(Unit::new(true));
    ship.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    ship.unit.unit_class = Some(class_id);
    ship.complex.cargo.push(Some(passenger));
    let (carrier, handle) = world.units_mut().insert(ship, true);
    world.units_mut().get_mut(carrier).unwrap().unit.complex_unit = Some(carrier);
    world.unit_ids.register(7, Some(handle));
    let holders = world.units().holders(carrier).unwrap();
    let spec = EeGoalSpec::Unload { first: 7, tile: [8.0, 11.0], b1c: true };
    let pending = Order::Spec(&spec).prepare_in(&mut world).unwrap();
    let goal = pending.0;
    assert!(matches!(&pending.1, Some(Constructor::Unload(_))));
    assert!(matches!(&world.goals().get(goal).unwrap().state, GoalKind::Empty));
    assert_eq!(world.units().holders(carrier), Some(holders + 1));
    world.unit_ids.register(7, None);
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    assert_eq!(
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| finish(&owner, pending, sim_world)),
        goal
    );
    let owner: &dyn crate::world::game_hooks::GameWorld = &owner;
    owner.inspect(|world| {
        let GoalKind::Unload(u) = &world.goals().get(goal).unwrap().state else { panic!("completed unload order") };
        assert_eq!((u.transport(), u.destination()), (Some(handle), (8, 11)));
        assert_eq!(world.units().holders(carrier), Some(holders + 1));
    });
}

#[test]
fn a_transport_uses_saved_cargo_but_assigns_the_live_complex_unit() {
    use crate::ids::{ClassId, SavedUnitId};
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let class_id = ClassId::new(8);
    let mut class = UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryLandTransport;
    world.unit_classes_mut().insert(class_id, class);
    let (live, actor) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (loaded, _) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    world.units_mut().get_mut(live).unwrap().unit.complex_unit = Some(live);
    world.unit_ids.register(42, Some(actor));
    world.units_mut().register_saved_id(SavedUnitId::new(42), loaded);
    let unit = world.units_mut().get_mut(loaded).unwrap();
    unit.unit.complex_unit = Some(loaded);
    unit.unit.unit_class = Some(class_id);
    assert!(!can_unload_in(&world, 42));
    world.units_mut().get_mut(loaded).unwrap().complex.cargo.push(Some(live));
    assert!(can_unload_in(&world, 42));
    assert!(!can_unload_in(&world, u32::MAX));
    assert_eq!(transport_assignment(&world, None, 42).1, Some(actor));
    world.units_mut().remove(live);
    assert_eq!(transport_assignment(&world, None, 42).1, None);
}

#[test]
fn explicit_patient_resolves_live_ids_without_requiring_a_present_spec_target() {
    use crate::units::unit_queries::UnitQueries;
    use crate::world::{GoalKind, Unit};
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let (key, target) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let initial = world.units().holders(key).unwrap();
    let patient = UnitQueries::order(8).unit;
    let spec = EeGoalSpec::Heal { target: 8, b1c: true };
    assert!(Order::Spec(&spec).prepare_in(&mut world).is_none());
    let (empty, pending) = Construction::Heal { patient, arg: false }.prepare_in(&mut world).unwrap();
    assert!(pending.is_none());
    let GoalKind::Heal(state) = &world.goals().get(empty).unwrap().state else { panic!("empty healing order") };
    assert_eq!(state.target, None);
    world.unit_ids.register(8, Some(target));
    let (bound, pending) = Construction::Heal { patient, arg: true }.prepare_in(&mut world).unwrap();
    assert!(pending.is_none());
    assert_eq!(world.units().holders(key), Some(initial + 1));
    world.unit_ids.register(8, None);
    let record = world.goals().get(bound).unwrap();
    assert!(record.b1c);
    let GoalKind::Heal(state) = &record.state else { panic!("bound healing order") };
    assert_eq!(state.target, Some(target));
}
