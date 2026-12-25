use super::*;
use crate::ids::FamilyId;

#[test]
fn queued_heal_repair_retains_the_complex_unit_and_preserves_the_saved_timer() {
    use crate::combat::goal_heal::EeCombatHealGoal;
    let mut world = World::new();
    world.goals_mut().enable_fixture_orders();
    let (parent, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let (part, child) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    world.units_mut().get_mut(part).unwrap().unit.complex_unit = Some(parent);
    world.unit_ids.register(41, child);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalHealUnit, false, 0);
    let version = crate::units::dop_repair::Version { major: 1, minor: 0 };
    for (target, status) in [(43, 3), (41, 0)] {
        let saved = EeCombatHealGoal {
            target: None,
            saved: std::num::NonZeroU32::new(target),
            elapsed: 81,
            location: [1, 2, 3],
        };
        world.goals_mut().set_kind_state(goal, crate::world::GoalKind::Heal(saved));
        assert_eq!(GoalLinks::repair_queued(&mut world, goal, version), Some(status));
        let expected = (status == 0).then_some(handle);
        assert_eq!(
            GoalRecord::in_world(&world, goal).heal(),
            EeCombatHealGoal { target: expected, saved: None, ..saved }
        );
    }
    assert_eq!(world.units().holders(parent), Some(2));
    assert_eq!(world.units().holders(part), Some(1));
}

#[test]
fn goal_allocation_distinguishes_saved_and_live_targets() {
    use crate::units::unit_queries::{SavedComplex, UnitQueries};
    let mut world = World::new();
    world.goals_mut().enable_fixture_orders();
    let mut add = || {
        let mut carrier = Box::new(crate::world::Unit::new(true));
        carrier.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        let (key, handle) = world.units_mut().insert(carrier, true);
        world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
        (key, handle)
    };
    let (loaded, saved) = add();
    let (registered, live) = add();
    let id = 0x0100_0007;
    world.units_mut().get_mut(loaded).unwrap().rts.unit_id = id;
    let mut player = Box::new(crate::world::Player::new());
    player.buckets[7].first = Some(saved);
    player.buckets[7].count = 1;
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    world.unit_ids.register(id, live);
    let holders = world.units().holders(loaded).unwrap();
    let live_holders = world.units().holders(registered).unwrap();
    let (first, pending) = UnloadOrder { transport: SavedComplex(id), arg: true, tile: [-3, 4] }.prepare_in(&mut world);
    assert!(pending.is_none());
    let (second, pending) =
        UnloadOrder { transport: UnitQueries::order(id).unit, arg: false, tile: [2, 1] }.prepare_in(&mut world);
    assert!(pending.is_none());
    let Some(PreparedClone::Copied(copy)) =
        (CloneOrder { goal: Some(first), dispatch_missing: false }).prepare_in(&mut world)
    else {
        panic!("empty carrier clone should be installed")
    };
    for (goal, transport, tile, arg) in
        [(first, saved, (-3, 4), true), (second, live, (2, 1), false), (copy, saved, (-3, 4), true)]
    {
        let record = world.goals().get(goal).unwrap();
        let crate::world::GoalKind::Unload(u) = &record.state else { panic!("expected unload state") };
        assert_eq!((u.transport(), u.destination(), record.b1c), (Some(transport), tile, arg));
    }
    assert_eq!(world.units().holders(loaded), Some(holders + 2));
    assert_eq!(world.units().holders(registered), Some(live_holders + 1));
}

#[test]
fn prepared_locations_follow_the_arena_even_for_equal_goal_ids() {
    let prepare = |x| {
        let mut world = World::new();
        world.goals_mut().enable_fixture_orders();
        let state = crate::units::location::EeUnitsLocationGoal { location: [x, 1., 2.], ..Default::default() };
        let id = GoalSeed::Location(state).insert_in(&mut world, false).unwrap();
        GoalLink::read(&world, Some(id)).prepare(GoalAction::Location)
    };
    let a = prepare(3042.);
    let b = prepare(81.);
    assert_eq!(a.goal, b.goal);
    let stale = GoalLink::read(&World::new(), a.goal).prepare(GoalAction::Location);
    assert!(matches!(a.dispatch, Dispatch::Location(_, l) if l.location == [3042.,1.,2.]));
    assert!(matches!(b.dispatch, Dispatch::Location(_, l) if l.location == [81.,1.,2.]));
    assert!(matches!(stale.dispatch, Dispatch::Kind(None)));
}

#[test]
fn combat_reads_keep_the_patient_and_attempts_from_the_prepared_generation() {
    use crate::combat::goal_heal::EeCombatHealGoal;
    use crate::world::{
        game_hooks::{GameWorld, TestOwner},
        GoalKind,
    };
    let session = TestOwner::default();
    let owner: &dyn GameWorld = &session;
    let (point, sum, attempts, unchanged) = owner.update(|world| {
        world.goals_mut().enable_fixture_orders();
        let mut patient = Box::new(crate::world::Unit::new(true));
        patient.rts.unit_id = 41;
        patient.physical_model.location.m[0][3] = -0.;
        patient.physical_model.location.m[1][3] = 8.5;
        let (id, target) = world.units_mut().insert(patient, false);
        let heal = world.goals_mut().alloc(EEUnitGoalKind::kGoalHealUnit, false, 0);
        let attack = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
        world.goals_mut().get_mut(attack).unwrap().path_attempts = i32::MAX;
        world.goals_mut().set_kind_state(
            heal,
            GoalKind::Heal(EeCombatHealGoal { target: Some(target), elapsed: 11, ..Default::default() }),
        );
        let link = GoalLink::read(world, Some(heal));
        let point = link.prepare(GoalAction::Location);
        let sum = link.prepare(GoalAction::Checksum);
        let attempts = GoalLink::read(world, Some(attack)).prepare(GoalAction::MaxPathAttempts);
        world.units_mut().remove(id);
        world.goals_mut().set_kind_state(heal, GoalKind::Heal(Default::default()));
        world.goals_mut().get_mut(attack).unwrap().path_attempts = 0;
        (point, sum, attempts, GoalLink::read(world, Some(heal)).prepare(GoalAction::Location))
    });
    let p = owner.update(|sim_world| point.point_for_owner(owner, [1., 2., 3.], sim_world));
    assert_eq!(p.map(f32::to_bits), [-0.0_f32, 8.5, 0.].map(f32::to_bits));
    assert_eq!(owner.update(|sim_world| sum.invoke_in(owner, GoalArgs::None, sim_world)), 52);
    assert_eq!(owner.update(|sim_world| attempts.invoke_in(owner, GoalArgs::None, sim_world)), i64::from(i32::MAX) + 1);
    assert_eq!(owner.update(|sim_world| unchanged.point_for_owner(owner, [1., 2., 3.], sim_world)), [1., 2., 3.]);
}

#[test]
fn prepared_ground_text_keeps_its_point_but_archive_waits_for_the_base_stream() {
    use crate::combat::goal_objects::GroundGoal;
    use crate::world::GoalKind;
    let mut world = World::new();
    world.goals_mut().enable_fixture_orders();
    let goal = GoalSeed::Ground([1.5, -2.25, 0.]).insert_in(&mut world, false).unwrap();
    let record = GoalRecord::in_world(&world, goal);
    for op in [GoalAction::Save, GoalAction::Load] {
        assert!(matches!(record.prepare(Some(goal), op).2.dispatch, Dispatch::Archive(..)));
    }
    let call = record.prepare(Some(goal), GoalAction::DebugLine).2;
    world.goals_mut().set_kind_state(goal, GoalKind::AttackGround(GroundGoal { target: [0; 3] }));
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let host = EeUnitsGoalHost::default();
    (&session as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| call.run_in(&session, GoalArgs::None, &mut EeUnitsGoalIo::default(), &host, sim_world));
    assert_eq!(host.context.dump.into_inner(), " attack grnd 1.50,-2.25:");
    assert_eq!(
        (&session as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| debug_line(&session, goal, sim_world)),
        " attack grnd 0.00,0.00:"
    );
}

#[test]
fn debug_line_uses_the_supplied_arena_and_a_fresh_buffer() {
    let mut world = World::new();
    world.goals_mut().enable_fixture_orders();
    let state = crate::units::location::EeUnitsLocationGoal {
        location: [1.5, -2., 3.],
        auto_waypoint: true,
        ..Default::default()
    };
    let goal = GoalSeed::Location(state).insert_in(&mut world, false).unwrap();
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let expected = "loc 1.50,-2.00,3.00: auto(1)";
    assert_eq!(
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| debug_line(&owner, goal, sim_world)),
        expected
    );
    assert_eq!(
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| debug_line(&owner, goal, sim_world)),
        expected
    );
}

#[test]
fn goal_in_world_helpers_work_without_global_world() {
    let mut world = World::new();
    let g = goal_new_in(&mut world, EEUnitGoalKind::kGoalPatrol, true, 1234);
    assert_eq!(goal_kind_at_in(&world, g), Some(EEUnitGoalKind::kGoalPatrol));
    assert!(goal_b1c_in(&world, g));
    assert!(!goal_b1d_in(&world, g));
    assert!(goal_is_active_in(&world, g));
    assert_eq!(goal_creation_time_in(&world, g), 1234);
    goal_set_b1d_in(&mut world, g, true);
    goal_set_path_attempts_in(&mut world, g, 2);
    goal_add_path_attempts_in(&mut world, g, 3);
    goal_set_action_in(&mut world, g, EEUnitActionID::kActionIdle);
    goal_set_start_time_in(&mut world, g, 5678);
    goal_set_id_in(&mut world, g, 99);
    assert!(goal_b1d_in(&world, g));
    assert_eq!(goal_path_attempts_in(&world, g), 5);
    assert_eq!(goal_start_time_in(&world, g), 5678);
    assert_eq!(goal_id_at_in(&world, g), 99);
    let snap = goal_base_in(&world, g).unwrap();
    assert_eq!((snap.action, snap.id, snap.path_attempts, snap.b1d), (EEUnitActionID::kActionIdle, 99, 5, true));
    dealloc_in(&mut world, g);
    assert!(goal_base_in(&world, g).is_none());
}

#[test]
fn a_prepared_action_keeps_its_generation_and_never_dispatches_to_a_replacement() {
    use crate::units::step::UnitStep;
    let mut world = World::new();
    let id = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, true, 0);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.goal_state = Some(id);
    let (key, handle) = world.units_mut().insert(unit, false);
    let call = UnitStep::new(&mut world, handle, false).current_goal_call(GoalAction::Work);
    world.goals_mut().remove(id);
    let other = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, true, 0);
    assert_ne!(other, id);
    assert_eq!(call.goal, Some(id));
    let stale = UnitStep::new(&mut world, handle, false).current_goal_call(GoalAction::Step);
    assert_eq!(stale.goal, Some(id));
    assert!(matches!(stale.dispatch, Dispatch::Kind(None)));
    world.units_mut().remove(key);
    let missing = UnitStep::new(&mut world, handle, false).current_goal_call(GoalAction::FaceYaw);
    assert_eq!(missing.goal, None);
    assert!(matches!(missing.dispatch, Dispatch::Kind(None)));
}

#[test]
fn current_goal_is_stamped_by_live_generation_only() {
    let mut world = World::new();
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 123);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.goal_state = Some(goal);
    let (_, handle) = world.units_mut().insert(unit, false);
    world.goals_mut().get_mut(goal).unwrap().start_time = 42;
    start_current(&mut world, handle);
    assert_eq!(goal_start_time_in(&world, goal), 0);
    world.goals_mut().remove(goal);
    let other = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 321);
    world.goals_mut().get_mut(other).unwrap().start_time = 17;
    start_current(&mut world, handle);
    assert_eq!(goal_start_time_in(&world, other), 17);
}

#[test]
fn attack_restart_only_resets_sidestep_at_zero_when_requested() {
    use crate::world::GoalKind;
    let mut goals = Goals::new();
    let goal = goals.alloc(EEUnitGoalKind::kGoalAttackUnit, false, 22);
    goals.set_kind_state(
        goal,
        GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
            sidestep: 5,
            target: Some(UnitHandle::fixture(44)),
            ..Default::default()
        }),
    );
    for (attempts, reset, expected) in [(2, true, 5), (0, false, 5), (0, true, 0)] {
        update_attempts(&mut goals, goal, attempts, Some(EEUnitActionID::kActionIdle), reset);
        let g = goals.get(goal).unwrap();
        let GoalKind::AttackUnit(a) = &g.state else { panic!() };
        assert_eq!(
            (g.action, g.path_attempts, a.sidestep, a.target),
            (EEUnitActionID::kActionIdle, attempts, expected, Some(UnitHandle::fixture(44)))
        );
    }
}

#[test]
fn standalone_destroy_detaches_unload_and_keeps_its_base_until_free() {
    use crate::world::GoalKind;
    let mut goals = Goals::new();
    let id = goals.alloc(EEUnitGoalKind::kGoalUnloadTransport, false, 22);
    goals.set_kind_state(id, GoalKind::Unload(crate::units::unload::EMPTY));
    assert!(matches!(GoalUpdate::Detach.apply_in(&mut goals, id), GoalEffect::Detached(GoalKind::Unload(_))));
    let record = goals.get(id).unwrap();
    assert!(matches!(&record.state, GoalKind::Empty));
    assert_eq!(record.creation_time, 22);
    goals.set_kind_state(id, GoalKind::Unload(crate::units::unload::EMPTY));
    assert!(matches!(GoalUpdate::Delete.apply_in(&mut goals, id), GoalEffect::Detached(GoalKind::Unload(_))));
    GoalUpdate::FreeSlot.apply_in(&mut goals, id);
    assert!(goals.get(id).is_none());
}

#[test]
fn cloning_missing_orders_keeps_unit_dispatch_distinct_and_never_allocates() {
    let mut world = World::new();
    let missing = |dispatch_missing| CloneOrder { goal: None, dispatch_missing };
    assert!(missing(true).prepare_in(&mut world).is_none());
    world.goals_mut().enable_fixture_orders();
    let before = world.goal_counter();
    assert!(missing(false).prepare_in(&mut world).is_none());
    let pending = missing(true).prepare_in(&mut world);
    assert!(matches!(pending, Some(PreparedClone::Dispatch(_, false))));
    assert_eq!(world.goal_counter(), before);
}

#[test]
fn formation_clone_samples_the_selected_queue_before_copying() {
    let mut world = World::new();
    world.goals_mut().enable_fixture_orders();
    let goal = GoalSeed::Location(Default::default()).insert_in(&mut world, true).unwrap();
    let mut shipyard = Box::new(crate::world::Unit::new(true));
    world.units_mut().name(&mut shipyard);
    crate::units::goals::grow_unit_goal_queues(&mut shipyard, 3);
    shipyard.owned_goal_queue_mut(2).unwrap().goals.push(Some(goal));
    let (_, unit) = world.units_mut().insert(shipyard, false);
    for (index, expected) in [(0, false), (2, true)] {
        let order = CloneOrder { goal: Some(goal), dispatch_missing: false };
        let (clone, append) = (order, Some((unit, index))).prepare_in(&mut world);
        assert_eq!(append, expected);
        assert!(matches!(clone,Some(PreparedClone::Copied(copy)) if copy!=goal));
    }
}

#[test]
fn location_clone_preserves_flags_but_gets_a_new_base() {
    use crate::world::GoalKind;
    let mut world = World::new();
    let state = crate::units::location::EeUnitsLocationGoal {
        group_movement: true,
        group_path_state: 9,
        auto_waypoint: true,
        ..Default::default()
    };
    world.goals_mut().enable_fixture_orders();
    let source = GoalSeed::Location(state).insert_in(&mut world, true).unwrap();
    let original = world.goals_mut().get_mut(source).unwrap();
    original.path_attempts = 77;
    let Some(PreparedClone::Copied(copy)) =
        (CloneOrder { goal: Some(source), dispatch_missing: false }).prepare_in(&mut world)
    else {
        panic!("location clone must not run a constructor callback")
    };
    let copied = world.goals().get(copy).unwrap();
    assert_ne!(copied.id, world.goals().get(source).unwrap().id);
    assert_eq!((copied.b1c, copied.path_attempts), (true, 0));
    assert!(matches!(&copied.state,GoalKind::Location(l) if *l==state));
}

#[test]
fn restarting_keeps_the_kind_and_updates_only_the_live_goal() {
    let mut world = World::new();
    let goal = goal_new_in(&mut world, EEUnitGoalKind::kGoalGather, true, 123);
    update_attempts(world.goals_mut(), goal, 2, Some(EEUnitActionID::kActionIdle), true);
    update_attempts(world.goals_mut(), goal, -1, None, true);
    let g = goal_base_in(&world, goal).unwrap();
    assert_eq!((g.action, g.path_attempts, g.creation_time), (EEUnitActionID::kActionIdle, -1, 123));
    dealloc_in(&mut world, goal);
    let other = goal_new_in(&mut world, EEUnitGoalKind::kGoalLocation, false, 321);
    update_attempts(world.goals_mut(), goal, 42, Some(EEUnitActionID::kActionGatherResource), true);
    let g = goal_base_in(&world, other).unwrap();
    assert_eq!((g.action, g.path_attempts), (EEUnitActionID::kActionIdle, 0));
}

#[test]
fn unload_step_refreshes_the_transport_after_reading_the_unit_command() {
    let mut goals = Goals::new();
    let id = goals.alloc(EEUnitGoalKind::kGoalUnloadTransport, false, 0);
    goals.set_kind_state(id, crate::world::GoalKind::Unload(crate::units::unload::EMPTY));
    assert!(matches!(resolve_dispatch(goals.get(id), GoalAction::Location), Dispatch::Unload(_)));
    assert!(matches!(
        resolve_dispatch(goals.get(id), GoalAction::Step),
        Dispatch::Kind(Some(EEUnitGoalKind::kGoalUnloadTransport))
    ));
    assert!(matches!(
        resolve_dispatch(goals.get(id), GoalAction::Save),
        Dispatch::Archive(EEUnitGoalKind::kGoalUnloadTransport, _)
    ));
}

#[test]
fn dispatch_uses_only_live_initialized_gather_state_before_callbacks() {
    use crate::units::gather::{Gather, GatherRead};

    let mut goals = Goals::new();
    let id = goals.alloc(EEUnitGoalKind::kGoalGather, false, 0);
    assert!(matches!(
        resolve_dispatch(goals.get(id), GoalAction::Work),
        Dispatch::Kind(Some(EEUnitGoalKind::kGoalGather))
    ));
    goals.set_kind_state(id, crate::world::goal::GoalKind::Gather(Gather::empty()));
    assert!(matches!(resolve_dispatch(goals.get(id), GoalAction::Work), Dispatch::Gather(GatherRead::Work, _)));
    assert!(matches!(
        resolve_dispatch(goals.get(id), GoalAction::Step),
        Dispatch::Kind(Some(EEUnitGoalKind::kGoalGather))
    ));
    let order = GoalOrder::read_in(&goals, id);
    let copy = GoalCall::from_record(id, GoalAction::Clone, goals.get(id));
    goals.remove(id).unwrap();
    let replacement = goals.alloc(EEUnitGoalKind::kGoalLocation, true, 0);
    assert_eq!(order.base.unwrap().kind, EEUnitGoalKind::kGoalGather);
    assert!(matches!(order.body, crate::units::rust_goal::BodySnapshot::Gather(_)));
    assert!(matches!(copy.dispatch, Dispatch::Gather(GatherRead::Clone, _)));
    assert!(GoalOrder::read_in(&goals, id).base.is_none());
    assert!(GoalOrder::read_in(&goals, replacement).base.unwrap().b1c);
    assert!(matches!(resolve_dispatch(goals.get(id), GoalAction::Work), Dispatch::Kind(None)));
}

#[test]
fn build_patrol_and_cast_reads_require_matching_live_records() {
    use crate::units::{
        build::{Build, BuildRead},
        calamity::{CastRead, EMPTY},
        patrol::{Patrol, PatrolRead},
    };
    use crate::world::GoalKind;
    let mut goals = Goals::new();
    let build = goals.alloc(EEUnitGoalKind::kGoalBuildRepair, false, 0);
    assert!(matches!(
        resolve_dispatch(goals.get(build), GoalAction::Location),
        Dispatch::Kind(Some(EEUnitGoalKind::kGoalBuildRepair))
    ));
    goals.set_kind_state(build, GoalKind::Build(Build::empty()));
    assert!(matches!(
        resolve_dispatch(goals.get(build), GoalAction::Location),
        Dispatch::Build(BuildRead::Location, _)
    ));
    assert!(matches!(
        resolve_dispatch(goals.get(build), GoalAction::Step),
        Dispatch::Kind(Some(EEUnitGoalKind::kGoalBuildRepair))
    ));
    let route = goals.alloc(EEUnitGoalKind::kGoalPatrol, false, 0);
    goals.set_kind_state(route, GoalKind::Patrol(Patrol::empty(PatrolGroupId::from_parts(123, 1))));
    let prepared = resolve_dispatch(goals.get(route), GoalAction::Location);
    goals.remove(route);
    assert!(
        matches!(prepared,Dispatch::Patrol(PatrolRead::Location, p) if p.group_handle()==Some(PatrolGroupId::from_parts(123, 1)))
    );
    assert!(matches!(resolve_dispatch(goals.get(route), GoalAction::Location), Dispatch::Kind(None)));
    let cast = goals.alloc(EEUnitGoalKind::kGoalCastCalamity, false, 0);
    goals.set_kind_state(cast, GoalKind::Calamity(EMPTY));
    assert!(matches!(
        resolve_dispatch(goals.get(cast), GoalAction::Location),
        Dispatch::Calamity(CastRead::Location, _)
    ));
    assert!(matches!(
        resolve_dispatch(goals.get(cast), GoalAction::Load),
        Dispatch::Archive(EEUnitGoalKind::kGoalCastCalamity, _)
    ));
}

#[test]
fn location_dispatch_reads_the_point_but_leaves_codec_lookups_live() {
    use crate::units::location::{EeUnitsLocationGoal, LocationRead};

    let mut goals = Goals::new();
    let id = goals.alloc(EEUnitGoalKind::kGoalLocation, true, 0);
    let location = EeUnitsLocationGoal { location: [2.0, 3.0, 4.0], ..Default::default() };
    goals.set_kind_state(id, crate::world::GoalKind::Location(location));
    assert!(matches!(
        resolve_dispatch(goals.get(id), GoalAction::Destination),
        Dispatch::Location(LocationRead::Destination, point) if point == location
    ));
    let heal = goals.alloc(EEUnitGoalKind::kGoalHealUnit, true, 0);
    for action in [GoalAction::Save, GoalAction::Load] {
        let Dispatch::Archive(EEUnitGoalKind::kGoalLocation, base) = resolve_dispatch(goals.get(id), action) else {
            panic!()
        };
        assert_eq!(base.id, goals.get(id).unwrap().id);
        assert!(base.b1c);
        assert!(matches!(
            resolve_dispatch(goals.get(heal), action),
            Dispatch::Archive(EEUnitGoalKind::kGoalHealUnit, _)
        ));
    }
}

#[test]
fn retiring_a_move_discards_the_slot_but_a_reference_owner_keeps_its_base() {
    use crate::world::GoalKind;
    let mut goals = Goals::new();
    let movement = goals.alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    assert!(matches!(retire_in(&mut goals, movement), GoalEffect::Done));
    assert!(goals.get(movement).is_none());
    let empty = goals.alloc(EEUnitGoalKind::kGoalGather, true, 0);
    assert!(matches!(GoalUpdate::Delete.apply_in(&mut goals, empty), GoalEffect::Done));
    assert!(goals.get(empty).is_none());
    let gather = goals.alloc(EEUnitGoalKind::kGoalGather, true, 0);
    goals.set_kind_state(gather, GoalKind::Gather(crate::units::gather::Gather::empty()));
    assert!(matches!(retire_in(&mut goals, gather), GoalEffect::Detached(GoalKind::Gather(_))));
    let record = goals.get(gather).unwrap();
    assert!(record.b1c && matches!(record.state, GoalKind::Empty));
    goals.remove(gather);
    let replacement = goals.alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    assert!(matches!(retire_in(&mut goals, gather), GoalEffect::Done));
    assert!(matches!(retire_in(&mut goals, replacement), GoalEffect::Destroy(EEUnitGoalKind::kGoalAttackUnit)));
    assert!(goals.get(replacement).is_some());
}

#[test]
fn a_new_goal_is_active_idle_and_numbered() {
    let first =
        crate::world::game_hooks::with_world_mut(|world| goal_new_in(world, EEUnitGoalKind::kGoalPatrol, true, 1234));
    let second =
        crate::world::game_hooks::with_world_mut(|sim_world| goal_new(EEUnitGoalKind::kGoalLocation, false, sim_world));
    let (f, s) = (
        crate::world::game_hooks::with_world_mut(|sim_world| goal_base(first, sim_world)).unwrap(),
        crate::world::game_hooks::with_world_mut(|sim_world| goal_base(second, sim_world)).unwrap(),
    );
    assert!(
        f.is_active
            && f.b1c
            && !f.b1d
            && f.kind == EEUnitGoalKind::kGoalPatrol
            && f.action == EEUnitActionID::kActionIdle
            && f.path_attempts == 0
    );
    assert_eq!(f.creation_time, 1234);
    assert_eq!(s.creation_time, 0, "no physics clock installed");
    assert_eq!(s.id, f.id.wrapping_add(1));
    assert!(!s.b1c && s.kind == EEUnitGoalKind::kGoalLocation);
    assert_eq!(goal_counter(), s.id);
    assert_eq!(with_goals_mut(Goals::counter_back), f.id);
    with_goals_mut(|goals| goals.set_counter(s.id));
    crate::world::game_hooks::with_world_mut(|sim_world| dealloc(first, sim_world));
    crate::world::game_hooks::with_world_mut(|sim_world| dealloc(second, sim_world));
}

#[test]
fn base_operations_and_the_dump_buffer_work_on_the_supplied_owner() {
    let sim_world = &mut crate::World::new();
    let goal = goal_new(EEUnitGoalKind::kGoalLocation, true, sim_world);
    let inner = EeUnitsGoalHost::default();
    use super::super::rust_goal::{GoalBase, GoalUpdate};
    let owner = crate::units::rust_goal::TEST_GOAL_OWNER;
    assert!(goal_b1c(goal, sim_world));
    let fields = GoalBase {
        action: EEUnitActionID::kActionFly,
        b1c: false,
        id: 99,
        b1d: true,
        start_time: 5,
        creation_time: 6,
        path_attempts: 4,
        inactive: true,
    };
    GoalUpdate::Restore(fields).apply(goal, sim_world);
    assert!(!goal_base(goal, sim_world).unwrap().is_active);
    assert_eq!(GoalOrder::read_for(owner, goal, sim_world).base.map(GoalBase::from), Some(fields));
    inner.append("goal dump");
    dealloc(goal, sim_world);
    assert_eq!(inner.context.dump.into_inner(), "goal dump");
}

/// A file of a byte buffer: each call logged, reads from the front, writes appended.
#[derive(Default)]
struct TestFile {
    data: Vec<u8>,
    log: Vec<String>,
}

impl TestFile {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        if self.data.len() < N {
            return None;
        }
        let bytes: [u8; N] = self.data[..N].try_into().ok()?;
        self.data.drain(..N);
        Some(bytes)
    }
}

impl GoalFile for TestFile {
    fn is_open(&mut self) -> bool {
        self.log.push("open".into());
        true
    }
    fn write_u32(&mut self, v: u32) -> i32 {
        self.log.push(format!("w u32 {v}"));
        0
    }
    fn write_i32(&mut self, v: i32) -> i32 {
        self.log.push(format!("w i32 {v}"));
        0
    }
    fn write_f32(&mut self, v: f32) -> i32 {
        self.log.push(format!("w f32 {v}"));
        0
    }
    fn write_bool(&mut self, v: bool) -> i32 {
        self.log.push(format!("w bool {v}"));
        0
    }
    fn read_u32(&mut self, v: &mut u32) -> i32 {
        self.log.push("r u32".into());
        self.take::<4>().map_or(0x12, |b| {
            *v = u32::from_le_bytes(b);
            0
        })
    }
    fn read_i32(&mut self, v: &mut i32) -> i32 {
        self.log.push("r i32".into());
        self.take::<4>().map_or(0x12, |b| {
            *v = i32::from_le_bytes(b);
            0
        })
    }
    fn read_f32(&mut self, v: &mut f32) -> i32 {
        self.log.push("r f32".into());
        self.take::<4>().map_or(0x12, |b| {
            *v = f32::from_le_bytes(b);
            0
        })
    }
    fn read_bool(&mut self, v: &mut bool) -> i32 {
        self.log.push("r bool".into());
        self.take::<1>().map_or(0x12, |b| {
            *v = b[0] != 0;
            0
        })
    }
}

#[test]
fn combat_fields_retain_wire_width_and_failed_read_values() {
    use crate::combat::goal_objects::{load_point, save_point};
    let mut f = TestFile::default();
    assert_eq!(f.write_u32(u32::MAX), 0);
    assert_eq!(f.write_i32(-2), 0);
    assert_eq!(save_point(&mut f, [1.5f32, 2.5, -3.0].map(f32::to_bits)), 0);
    assert_eq!(f.write_bool(true), 0);
    assert_eq!(
        f.log,
        ["w u32 4294967295", "w i32 -2", "open", "w f32 1.5", "open", "w f32 2.5", "open", "w f32 -3", "w bool true"]
    );
    f.data = [0xffu8, 0xff, 0xff, 0xff, 0xfe, 0xff, 0xff, 0xff].to_vec();
    let mut raw = 0;
    assert_eq!(f.read_u32(&mut raw), 0);
    assert_eq!(raw, u32::MAX);
    let mut signed = 0;
    assert_eq!(f.read_i32(&mut signed), 0);
    assert_eq!(signed, -2);
    f.data.push(3);
    let mut flag = false;
    assert_eq!(f.read_bool(&mut flag), 0);
    assert!(flag);
    assert_eq!(f.read_bool(&mut flag), 0x12);
    assert!(flag);
    assert_eq!(f.read_i32(&mut signed), 0x12);
    assert_eq!(signed, -2);
    let mut point = [0, 1, 2];
    f.data.extend_from_slice(&2.5f32.to_le_bytes());
    assert_eq!(load_point(&mut f, &mut point), 0x12);
    assert_eq!(point, [2.5f32.to_bits(), 1, 2]);
}

#[test]
fn explore_goal_step_runs_isolated_on_independent_worlds_with_equal_ids() {
    use crate::astar::cm::EeAStarCmTable;
    use crate::astar::continent_grid::TilePoint;
    struct Owner(std::sync::Mutex<World>);
    impl crate::world::game_hooks::GameWorld for Owner {
        fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&World)) {
            f(&self.0.try_lock().expect("no outstanding goal world borrow"));
        }
        fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut World)) {
            f(&mut self.0.try_lock().expect("no outstanding goal world borrow"));
        }
    }
    const CONTINENT: crate::ids::AreaHandle = crate::ids::AreaHandle::fixture(0xc201);
    let make_world = |target: TilePoint| {
        let cell = Owner(std::sync::Mutex::new(World::new()));
        let owner: &dyn crate::world::game_hooks::GameWorld = &cell;
        let (goal, unit) = owner.update(|w| {
            w.goals_mut().enable_fixture_orders();
            let goal = GoalSeed::Explore.insert_in(w, true).unwrap();
            let mut cont = Box::<crate::astar::objects::EeAStarContinentObj>::default();
            cont.rec.id = 1;
            cont.rec.category = Some(crate::astar::kinds::ContinentCategory::Land);
            cont.base.tiles.set.create(&[target]);
            w.areas_mut().insert_continent_for_test(CONTINENT, cont);
            {
                let rec = crate::astar::world_view::install_manager(w);
                rec.width = 8;
                rec.height = 8;
                rec.continent_ids = Some(vec![1u16; 64].into_boxed_slice());
                rec.tables_mut().tables[EeAStarCmTable::Continents as usize] = vec![None, Some(CONTINENT)];
            }
            let pid = crate::ids::PlayerId::new(1).unwrap();
            let mut player = Box::new(crate::world::Player::new());
            player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
            player.rts.sees_all = true;
            w.set_player(pid, player);
            let cid = crate::ids::ClassId::new(0);
            let mut cls = crate::world::UnitClass::new();
            cls.fields.family = FamilyId::new(1);
            w.unit_classes_mut().insert(cid, cls);
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            u.rts.player = Some(pid);
            u.rts.tile_xy = Some([2, 3]);
            u.unit.unit_class = Some(cid);
            u.complex.goal_state = Some(goal);
            u.complex.command =
                Some(crate::units::script::fixture_command(w, EEUnitActionID::kActionFindUnexploredArea));
            let (uid, uh) = w.units_mut().insert(u, true);
            w.units_mut().get_mut(uid).unwrap().unit.complex_unit = Some(uid);
            (goal, uh)
        });
        (cell, goal, unit)
    };
    let (first_cell, goal_a, unit_a) = make_world(TilePoint { x: 19, y: 23 });
    let (second_cell, goal_b, unit_b) = make_world(TilePoint { x: 61, y: 67 });
    assert_eq!(goal_a, goal_b);
    let first: &dyn crate::world::game_hooks::GameWorld = &first_cell;
    let second: &dyn crate::world::game_hooks::GameWorld = &second_cell;

    let prepared_a = first.inspect(|w| GoalLink::read(w, Some(goal_a)).prepare(GoalAction::Step));
    first.update(|sim_world| prepared_a.invoke_in(first, GoalArgs::Unit(Some(unit_a)), sim_world));
    second.update(|sim_world| invoke_in(second, goal_b, GoalAction::Step, GoalArgs::Unit(Some(unit_b)), sim_world));

    let mut io_a = EeUnitsGoalIo::default();
    let mut io_b = EeUnitsGoalIo::default();
    first
        .update(|sim_world| invoke_io_in(first, goal_a, GoalAction::ExploreTile, GoalArgs::None, &mut io_a, sim_world));
    second.update(|sim_world| {
        invoke_io_in(second, goal_b, GoalAction::ExploreTile, GoalArgs::None, &mut io_b, sim_world)
    });
    assert_eq!((io_a.i[0], io_a.i[1]), (19, 23));
    assert_eq!((io_b.i[0], io_b.i[1]), (61, 67));
}

#[test]
fn goal_reads_dispatch_clones_and_deletions_stay_isolated_across_equal_handles() {
    let sim_world = &mut crate::World::new();
    use crate::units::goal_calls::{
        explore_in, gather_in, goal_location_point_any_in, goal_location_yaw_any_in, goal_new_location_in,
        location_goal_of_in, location_goal_set_point_in, new_load_in, patrol_in, set_group_movement_in,
        set_path_attempts_in,
    };
    use crate::units::load::{is_valid_in, load_unit_tile_in};
    use crate::units::location::EeUnitsLocationGoal;
    use crate::units::patrol_group::new_group_in;

    struct Owner(std::sync::Mutex<World>);
    impl crate::world::game_hooks::GameWorld for Owner {
        fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&World)) {
            f(&self.0.try_lock().expect("no outstanding goal world borrow"));
        }
        fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut World)) {
            f(&mut self.0.try_lock().expect("no outstanding goal world borrow"));
        }
    }

    let seed_world = |offset: i32| {
        let cell = Owner(std::sync::Mutex::new(World::new()));
        let owner: &dyn crate::world::game_hooks::GameWorld = &cell;
        let handles = owner.update(|w| {
            w.goals_mut().enable_fixture_orders();
            let cid = crate::ids::ClassId::new(0);
            let mut cls = crate::world::UnitClass::new();
            cls.fields.load_range = 2.0 + offset as f32;
            w.unit_classes_mut().insert(cid, cls);
            let mut insert_unit = |unit_id: u32, tx: i32, ty: i32| {
                let mut u = Box::new(crate::world::Unit::new(true));
                u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
                u.rts.unit_id = unit_id;
                u.rts.tile_xy = Some([tx, ty]);
                u.unit.unit_class = Some(cid);
                let (id, handle) = w.units_mut().insert(u, true);
                w.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
                handle
            };
            let resource = insert_unit(100 + offset as u32, 3 + offset, 4 + offset);
            let storage = insert_unit(200 + offset as u32, 7 + offset, 8 + offset);
            let alt_storage = insert_unit(300 + offset as u32, 11 + offset, 12 + offset);
            let transport = insert_unit(400 + offset as u32, 15 + offset, 16 + offset);
            let passenger = insert_unit(500 + offset as u32, 17 + offset, 18 + offset);
            let extra = insert_unit(600 + offset as u32, 19 + offset, 20 + offset);
            let route = new_group_in(w.patrol_groups_mut());
            (resource, storage, alt_storage, transport, passenger, extra, route)
        });
        (cell, handles)
    };

    let (first_cell, (res_a, sto_a, alt_a, tr_a, pax_a, extra_a, route_a)) = seed_world(1);
    let (second_cell, (res_b, sto_b, alt_b, tr_b, pax_b, extra_b, route_b)) = seed_world(40);
    let first: &dyn crate::world::game_hooks::GameWorld = &first_cell;
    let second: &dyn crate::world::game_hooks::GameWorld = &second_cell;

    // Ambient thread-local world remains untouched while two independent worlds allocate identical handles.
    let loc_a = first.update(|sim_world| {
        goal_new_location_in(
            first,
            true,
            EeUnitsLocationGoal { location: [1.0, 2.0, 3.0], yaw: 0.25, forced_move: true, ..Default::default() },
            sim_world,
        )
    });
    let loc_b = second.update(|sim_world| {
        goal_new_location_in(
            second,
            false,
            EeUnitsLocationGoal { location: [9.0, 8.0, 7.0], yaw: 1.5, auto_waypoint: true, ..Default::default() },
            sim_world,
        )
    });
    assert_eq!(loc_a, loc_b);
    assert_eq!(goal_base(loc_a, sim_world), None);

    let gather_a = first.update(|sim_world| gather_in(first, true, Some(res_a), Some(sto_a), sim_world));
    let gather_b = second.update(|sim_world| gather_in(second, false, Some(res_b), Some(sto_b), sim_world));
    assert_eq!(gather_a, gather_b);

    let mut list_a = vec![pax_a];
    let mut list_b = vec![pax_b];
    let load_a = first.update(|sim_world| {
        new_load_in(first, EEUnitGoalKind::kGoalLoadTransport, true, Some(tr_a), &mut list_a, sim_world)
    });
    let load_b = second.update(|sim_world| {
        new_load_in(second, EEUnitGoalKind::kGoalLoadTransport, false, Some(tr_b), &mut list_b, sim_world)
    });
    assert_eq!(load_a, load_b);

    let patrol_a = first.update(|sim_world| patrol_in(first, true, Some(route_a), Some(res_a), sim_world));
    let patrol_b = second.update(|sim_world| patrol_in(second, false, Some(route_b), Some(res_b), sim_world));
    assert_eq!(patrol_a, patrol_b);

    let explore_a = first.update(|sim_world| explore_in(first, true, sim_world));
    let explore_b = second.update(|sim_world| explore_in(second, false, sim_world));
    assert_eq!(explore_a, explore_b);

    // Reads and direct world mutations remain strictly scoped to the target World.
    first.update(|w| {
        set_group_movement_in(w, loc_a, true);
        location_goal_set_point_in(w, loc_a, [4.5, 5.5, 6.5]);
        set_path_attempts_in(w, loc_a, 2);
    });
    first.inspect(|w| {
        assert!(goal_b1c_in(w, loc_a));
        assert_eq!(goal_path_attempts_in(w, loc_a), 2);
        assert_eq!(location_goal_of_in(w, loc_a).location, [4.5, 5.5, 6.5]);
        assert!(location_goal_of_in(w, loc_a).group_movement);
        assert_eq!(goal_location_yaw_any_in(w, loc_a), 0.25);
        assert_eq!(gather_units_in(w, gather_a), (Some(res_a), Some(sto_a)));
        assert!(!is_valid_in(w, load_a));
        assert_eq!(load_unit_tile_in(w, load_a), [0, 0]);
    });
    second.inspect(|w| {
        assert!(!goal_b1c_in(w, loc_b));
        assert_eq!(goal_path_attempts_in(w, loc_b), 0);
        assert_eq!(goal_location_point_any_in(w, loc_b).x, 9.0);
        assert!(!location_goal_of_in(w, loc_b).group_movement);
        assert_eq!(goal_location_yaw_any_in(w, loc_b), 1.5);
        assert_eq!(gather_units_in(w, gather_b), (Some(res_b), Some(sto_b)));
    });

    // Dispatch mutations through invoke_in / invoke_io_in touch only the specified owner.
    first.update(|sim_world| {
        invoke_in(first, gather_a, GoalAction::GatherSetStorage, GoalArgs::Unit(Some(alt_a)), sim_world)
    });
    first.update(|sim_world| {
        invoke_in(first, load_a, GoalAction::LoadAddUnit, GoalArgs::Unit(Some(extra_a)), sim_world)
    });
    let mut tile_io = EeUnitsGoalIo::default();
    tile_io.i[0] = 13;
    tile_io.i[1] = 29;
    first.update(|sim_world| {
        invoke_io_in(first, explore_a, GoalAction::ExploreSetTile, GoalArgs::None, &mut tile_io, sim_world)
    });
    tile_io.i[0] = 71;
    tile_io.i[1] = 83;
    second.update(|sim_world| {
        invoke_io_in(second, explore_b, GoalAction::ExploreSetTile, GoalArgs::None, &mut tile_io, sim_world)
    });
    let _ = alt_b;
    let _ = extra_b;

    first.inspect(|w| assert_eq!(gather_units_in(w, gather_a), (Some(res_a), Some(alt_a))));
    second.inspect(|w| assert_eq!(gather_units_in(w, gather_b), (Some(res_b), Some(sto_b))));
    first.inspect(|w| assert_eq!(crate::units::load::passengers_in(w, load_a).len(), 2));
    second.inspect(|w| assert_eq!(crate::units::load::passengers_in(w, load_b).len(), 1));
    first.inspect(|w| assert_eq!(crate::units::patrol::route_in(w, patrol_a).1, Some(res_a)));
    second.inspect(|w| assert_eq!(crate::units::patrol::route_in(w, patrol_b).1, Some(res_b)));

    let mut out_a = EeUnitsGoalIo::default();
    let mut out_b = EeUnitsGoalIo::default();
    first.update(|sim_world| {
        invoke_io_in(first, explore_a, GoalAction::ExploreTile, GoalArgs::None, &mut out_a, sim_world)
    });
    second.update(|sim_world| {
        invoke_io_in(second, explore_b, GoalAction::ExploreTile, GoalArgs::None, &mut out_b, sim_world)
    });
    assert_eq!((out_a.i[0], out_a.i[1]), (13, 29));
    assert_eq!((out_b.i[0], out_b.i[1]), (71, 83));

    // Cloning both seed-copied and reference-owning goals stays isolated per owner.
    let loc_copy_a = first.update(|sim_world| clone_goal_in(first, loc_a, sim_world));
    let loc_copy_b = second.update(|sim_world| clone_goal_in(second, loc_b, sim_world));
    assert_eq!(loc_copy_a, loc_copy_b);
    let gather_copy_a = first.update(|sim_world| clone_goal_in(first, gather_a, sim_world));
    let gather_copy_b = second.update(|sim_world| clone_goal_in(second, gather_b, sim_world));
    assert_eq!(gather_copy_a, gather_copy_b);
    first.inspect(|w| {
        assert_eq!(location_goal_of_in(w, loc_copy_a).location, [4.5, 5.5, 6.5]);
        assert_eq!(gather_units_in(w, gather_copy_a), (Some(res_a), Some(alt_a)));
    });
    second.inspect(|w| {
        assert_eq!(location_goal_of_in(w, loc_copy_b).location, [9.0, 8.0, 7.0]);
        assert_eq!(gather_units_in(w, gather_copy_b), (Some(res_b), Some(sto_b)));
    });

    // Deleting in the first world retires only that world's goals, leaving equal handles in the second world live.
    let made = [loc_a, gather_a, load_a, patrol_a, explore_a];
    for g in made.into_iter().chain([loc_copy_a, gather_copy_a].into_iter().flatten()) {
        first.update(|sim_world| goal_delete_in(first, g, sim_world));
    }
    first.inspect(|w| assert_eq!(w.goals().len(), 0));
    second.inspect(|w| {
        assert_eq!(w.goals().len(), 7);
        assert_eq!(goal_kind_at_in(w, gather_b), Some(EEUnitGoalKind::kGoalGather));
        assert_eq!(gather_units_in(w, gather_b), (Some(res_b), Some(sto_b)));
    });
}

#[test]
fn unit_queues_and_goal_geometry_run_isolated_across_two_game_worlds() {
    let sim_world = &mut crate::World::new();
    use crate::units::goal_calls::{
        goal_location_point_any_in, goal_location_yaw_any_in, goal_new_location_in, goal_set_location_point_any_in,
        location_goal_of_in, location_goal_point_in, location_goal_set_point_for, set_group_movement_for,
        set_path_attempts_for,
    };
    use crate::units::goals::{
        queued_goal_in, unit_drop_finished_goals_in, unit_drop_unsuited_goals_in, unit_queue_goal_in, unit_set_goal_in,
        EeUnitsGoalQueue, QueueEntry,
    };
    use crate::units::location::EeUnitsLocationGoal;

    struct Owner(std::sync::Mutex<World>);
    impl crate::world::game_hooks::GameWorld for Owner {
        fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&World)) {
            f(&self.0.try_lock().expect("no outstanding goal world borrow"));
        }
        fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut World)) {
            f(&mut self.0.try_lock().expect("no outstanding goal world borrow"));
        }
    }

    let make_world = |pos: [f32; 3]| {
        let cell = Owner(std::sync::Mutex::new(World::new()));
        let owner: &dyn crate::world::game_hooks::GameWorld = &cell;
        let unit = owner.update(|w| {
            w.goals_mut().enable_fixture_orders();
            let cid = crate::ids::ClassId::new(0);
            let mut cls = crate::world::UnitClass::new();
            cls.fields.category = EEUnitCategory::kUnitCategoryResource;
            w.unit_classes_mut().insert(cid, cls);
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            u.unit.unit_class = Some(cid);
            u.physical_model.location.m[0][3] = pos[0];
            u.physical_model.location.m[1][3] = pos[1];
            u.physical_model.location.m[2][3] = pos[2];
            let (id, handle) = w.units_mut().insert(u, true);
            let u_mut = w.units_mut().get_mut(id).unwrap();
            u_mut.unit.complex_unit = Some(id);
            u_mut.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { unit: Some(handle), ..Default::default() }));
            handle
        });
        (cell, unit)
    };

    let (cell_a, unit_a) = make_world([10.0, 20.0, 3.0]);
    let (cell_b, unit_b) = make_world([50.0, 60.0, 7.0]);
    let first: &dyn crate::world::game_hooks::GameWorld = &cell_a;
    let second: &dyn crate::world::game_hooks::GameWorld = &cell_b;

    let auto_a = first.update(|sim_world| {
        goal_new_location_in(
            first,
            false,
            EeUnitsLocationGoal { location: [1.0, 2.0, 0.0], auto_waypoint: true, ..Default::default() },
            sim_world,
        )
    });
    let auto_b = second.update(|sim_world| {
        goal_new_location_in(
            second,
            false,
            EeUnitsLocationGoal { location: [8.0, 9.0, 0.0], auto_waypoint: true, ..Default::default() },
            sim_world,
        )
    });
    assert_eq!(auto_a, auto_b);
    // Global TLS world stays untouched.
    assert_eq!(goal_base(auto_a, sim_world), None);

    let dest_a = first.update(|sim_world| {
        goal_new_location_in(
            first,
            true,
            EeUnitsLocationGoal { location: [11.0, 22.0, 33.0], yaw: 0.5, ..Default::default() },
            sim_world,
        )
    });
    let dest_b = second.update(|sim_world| {
        goal_new_location_in(
            second,
            true,
            EeUnitsLocationGoal { location: [77.0, 88.0, 99.0], yaw: 1.25, ..Default::default() },
            sim_world,
        )
    });
    assert_eq!(dest_a, dest_b);

    first.update(|sim_world| set_path_attempts_for(first, dest_a, 3, sim_world));
    first.update(|sim_world| set_group_movement_for(first, dest_a, true, sim_world));
    first.update(|sim_world| location_goal_set_point_for(first, dest_a, [12.0, 23.0, 34.0], sim_world));
    second.update(|world| goal_set_location_point_any_in(world, dest_b, [78.0, 89.0, 90.0]));

    assert_eq!(first.inspect(|world| location_goal_of_in(world, dest_a)).location, [12.0, 23.0, 34.0]);
    assert!(first.inspect(|world| location_goal_of_in(world, dest_a)).group_movement);
    assert_eq!(second.inspect(|world| location_goal_point_in(world, dest_b)).x, 78.0);
    first.inspect(|world| {
        assert_eq!(goal_location_point_any_in(world, dest_a).y, 23.0);
        assert_eq!(goal_location_yaw_any_in(world, dest_a), 0.5);
    });
    assert_eq!(second.inspect(|world| goal_location_yaw_any_in(world, dest_b)), 1.25);

    first.update(|sim_world| {
        unit_set_goal_in(first, unit_a, QueueEntry { index: 0, goal: Some(auto_a) }, false, sim_world)
    });
    first.update(|sim_world| unit_queue_goal_in(first, unit_a, QueueEntry { index: 0, goal: Some(dest_a) }, sim_world));
    second.update(|sim_world| {
        unit_set_goal_in(second, unit_b, QueueEntry { index: 0, goal: Some(auto_b) }, false, sim_world)
    });
    second
        .update(|sim_world| unit_queue_goal_in(second, unit_b, QueueEntry { index: 0, goal: Some(dest_b) }, sim_world));

    assert_eq!(first.update(|sim_world| queued_goal_in(unit_a, 0, sim_world)), Some(auto_a));
    assert_eq!(second.update(|sim_world| queued_goal_in(unit_b, 0, sim_world)), Some(auto_b));

    let call = first.update(|sim_world| GoalCall::queued(first, unit_a, (0, 1), GoalAction::Checksum, sim_world));
    assert_eq!(call.goal, Some(dest_a));
    assert_eq!(
        first.update(|sim_world| call.invoke_in(first, GoalArgs::None, sim_world)),
        first.update(|sim_world| invoke_in(first, dest_a, GoalAction::Checksum, GoalArgs::None, sim_world))
    );
    assert_eq!(
        second.update(|sim_world| GoalCall::queued(second, unit_b, (1, 0), GoalAction::Abandon, sim_world)).goal,
        None
    );
    assert_eq!(
        second.update(|sim_world| GoalCall::queued(second, unit_b, (0, 2), GoalAction::Abandon, sim_world)).goal,
        None
    );

    // Location goals always suit; drop_unsuited_goals_in preserves them on `first` without touching `second`.
    first.update(|sim_world| unit_drop_unsuited_goals_in(first, unit_a, 0, sim_world));
    assert_eq!(first.update(|sim_world| queued_goal_in(unit_a, 0, sim_world)), Some(auto_a));

    // Dropping finished auto-waypoints on `first` pops `auto_a` and starts `dest_a`, leaving `second` on `auto_b`.
    first.update(|sim_world| unit_drop_finished_goals_in(first, unit_a, false, sim_world));
    assert_eq!(first.update(|sim_world| queued_goal_in(unit_a, 0, sim_world)), Some(dest_a));
    assert_eq!(second.update(|sim_world| queued_goal_in(unit_b, 0, sim_world)), Some(auto_b));
    first.inspect(|w| assert!(goal_base_in(w, auto_a).is_none()));
    second.inspect(|w| assert!(goal_base_in(w, auto_b).is_some()));
}
