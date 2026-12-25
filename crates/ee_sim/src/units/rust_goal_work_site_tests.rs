use super::*;

#[test]
fn shift_queue_skips_current_and_automatic_waypoints_but_facing_counts_every_slot() {
    use crate::units::location::{EeUnitsLocationGoal, LocationHost};
    let mut world = crate::World::new();
    let current = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, false, 0);
    let another = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, false, 0);
    let auto = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let ordinary = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    for (id, auto_waypoint) in [(auto, true), (ordinary, false)] {
        world.goals_mut().set_kind_state(
            id,
            crate::world::GoalKind::Location(EeUnitsLocationGoal { auto_waypoint, ..Default::default() }),
        );
    }
    let mut cases = Vec::new();
    for (queue, other) in [
        (vec![], false),
        (vec![Some(current)], false),
        (vec![Some(auto), Some(current)], false),
        (vec![Some(current), Some(ordinary)], true),
        (vec![Some(current), Some(auto), Some(another)], true),
    ] {
        let mut unit = Box::new(crate::world::Unit::new(true));
        world.units_mut().name(&mut unit);
        goals::grow_unit_goal_queues(&mut unit, 1);
        unit.owned_goal_queue_mut(0).unwrap().goals.clone_from(&queue);
        let (_, handle) = world.units_mut().insert(unit, true);
        cases.push((handle, queue, other));
    }
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, &session);
    for (handle, queue, expected) in cases {
        assert_eq!(host.owner.update(|sim_world| host.goal_queue_len(handle, sim_world)), queue.len() as i64);
        (&session as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| {
                crate::units::rec::with_world_unit_in(
                    &session,
                    handle,
                    |world, _, u| {
                        assert_eq!(crate::units::build::other_goal_queued(world, handle, current), expected);
                        assert_eq!(u.owned_goal_queue(0).unwrap().goals, queue);
                    },
                    sim_world,
                )
            })
            .expect("queued worker");
    }
}

#[test]
fn replacement_reads_only_the_front_of_the_requested_queue() {
    let mut world = crate::World::new();
    let another = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, false, 0);
    let garrison = world.goals_mut().alloc(EEUnitGoalKind::kGoalLoadGarrison, false, 0);
    let mut cases = Vec::new();
    for (queue, kind) in [
        (vec![], -1),
        (vec![None, Some(garrison)], -1),
        (vec![Some(garrison), Some(another)], EEUnitGoalKind::kGoalLoadGarrison as i64),
        (vec![Some(another), Some(garrison)], EEUnitGoalKind::kGoalBuildRepair as i64),
    ] {
        let mut unit = Box::new(crate::world::Unit::new(true));
        world.units_mut().name(&mut unit);
        goals::grow_unit_goal_queues(&mut unit, 2);
        unit.owned_goal_queue_mut(0).unwrap().goals.push(Some(another));
        unit.owned_goal_queue_mut(1).unwrap().goals.clone_from(&queue);
        let (_, handle) = world.units_mut().insert(unit, true);
        cases.push((handle, queue, kind));
    }
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, &session);
    use super::super::load::Replacement;
    let (old, new) = (cases[0].0, cases[1].0);
    assert_eq!(
        host.owner.update(|sim_world| host.replacement(old, Some(new), None, sim_world)),
        Replacement::SamePlayer
    );
    for (handle, queue, kind) in cases {
        let expected = if kind == EEUnitGoalKind::kGoalLoadGarrison as i64 {
            Replacement::ClearGarrison
        } else {
            Replacement::SamePlayer
        };
        assert_eq!(host.owner.update(|sim_world| host.replacement(old, Some(new), Some(handle), sim_world)), expected);
        assert_eq!(
            host.owner.update(|sim_world| host.replacement(old, Some(new), None, sim_world)),
            Replacement::SamePlayer
        );
        assert_eq!(
            (&session as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
                crate::units::rec::with_unit_in(
                    &session,
                    handle,
                    |u| u.owned_goal_queue(1).unwrap().goals.clone(),
                    sim_world,
                )
            }),
            Some(queue)
        );
    }
}

#[test]
fn goal_updates_preserve_signed_timer_values_and_builder_overflow() {
    use crate::units::{build::BuilderChange, location::LocationHost};
    let mut world = crate::World::new();
    let mut u = Box::new(crate::world::Unit::new(true));
    u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    u.complex.num_builders = i32::MAX;
    u.complex.target_search_timer = -1;
    let (key, unit) = world.units_mut().insert(u, false);
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, &owner);
    host.count_builder(unit, BuilderChange::Join);
    let mut destination = crate::units::location::EeUnitsLocationGoal {
        location: [40., 5., 0.],
        forced_move: true,
        ..Default::default()
    };
    host.owner.update(|sim_world| host.start_location(unit, destination, sim_world));
    host.owner.inspect(|w| {
        let c = &w.units().get(key).unwrap().complex;
        assert_eq!(c.num_builders, i32::MIN);
        assert_eq!(c.target_search_timer, -1);
    });
    destination.forced_move = false;
    host.owner.update(|sim_world| host.start_location(unit, destination, sim_world));
    assert_eq!(host.owner.inspect(|w| w.units().get(key).unwrap().complex.target_search_timer), 0);
}

#[test]
fn completion_resets_production_but_keeps_a_replacement_order() {
    use crate::units::build::BuilderChange;
    let mut world = crate::World::new();
    let original = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, false, 0);
    let replacement = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.complex.goal_state = Some(replacement);
    unit.complex.production_time = 50;
    unit.complex.num_builders = 0;
    let (key, handle) = world.units_mut().insert(unit, false);
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, &owner);
    assert!(!host.finish_production(handle, original));
    host.count_builder(handle, BuilderChange::Leave);
    host.count_builder(handle, BuilderChange::Join);
    host.owner.inspect(|world| {
        let c = &world.units().get(key).unwrap().complex;
        assert_eq!(c.production_time, 0);
        assert_eq!(c.goal_state, Some(replacement));
        assert_eq!(c.num_builders, 1);
    });
    assert!(host.finish_production(handle, replacement));
}

#[test]
fn live_goals_distinguish_held_units_and_screen_missing_map_data() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let (key, handle) = world.units_mut().insert(unit, false);
    let before = world.units().holders(key).unwrap();
    world.unit_ids.register(9, handle);
    assert!(world.unit_ids.unregister(9, handle));
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, &session);
    use crate::units::ffi::UnitLookup;
    host.owner.update(|world| {
        assert_eq!(goal_obj::retain_saved(world, 9, UnitLookup::Live), None);
        assert_eq!(world.units().holders(key), Some(before));
        assert_eq!(goal_obj::retain_saved(world, 9, UnitLookup::Held), Some(handle));
        assert_eq!(world.units().holders(key), Some(before + 1));
    });
    assert_eq!(host.owner.inspect(|w| super::super::explore::area_bounds(w, handle)), None);
    assert!(host.owner.inspect(|w| crate::units::explore::screened(w, handle, (3, 4), false)));
    let mut expected =
        ee_base::random::LcgRandom { seed: host.owner.inspect(|w| w.gameplay_seed()), ..Default::default() };
    expected.generate_int(0, -1);
    expected.generate_int(0, -1);
    assert_eq!(host.owner.update(|sim_world| host.fallback(handle, &mut Default::default(), sim_world)), Some((-2, 0)));
    assert_eq!(host.owner.inspect(|w| w.gameplay_seed()), expected.seed);
}

#[test]
fn installed_exploration_draws_twice() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let (key, handle) = world.units_mut().insert(unit, false);
    world.restore_gameplay_seed(27);
    world.observe_draws(move |_, world| assert!(world.units().get(key).is_some()));
    let store = std::rc::Rc::new(crate::world::game_hooks::WorldStore::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, store.as_ref());
    assert_eq!(host.owner.update(|sim_world| host.fallback(handle, &mut Default::default(), sim_world)), Some((-2, 0)));
    let mut expected = ee_base::random::URandom::new(27);
    expected.generate();
    expected.generate();
    assert_eq!(store.inspect(|world| world.gameplay_seed()), expected.seed);
}

#[test]
fn installed_exploration_and_farm_goals_use_order_tiles_only_after_admission() {
    use crate::{
        ids::ClassId,
        world::{Map, Unit, UnitClass},
    };
    let mut world = crate::World::new();
    let mut farm = Box::new(Unit::new(true));
    farm.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let class = ClassId::new(42);
    let mut row = UnitClass::new();
    row.fields.unit_type = ClassId::new(42);
    world.unit_classes_mut().insert(class, row);
    farm.unit.unit_class = Some(class);
    let (_, farm) = world.units_mut().insert(farm, false);
    let mut worker = Box::new(Unit::new(true));
    worker.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    worker.rts.tile_xy = Some([3, 4]);
    let (_, worker) = world.units_mut().insert(worker, false);
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 8;
    map.reserve_tiles(2);
    map.reset_grid(64);
    for y in [3, 4] {
        let (tile, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(3, y, Some(tile));
    }
    map.tile_mut(3, 4).unwrap().add_unit_raw(farm);
    world.install_map(map);
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, &session);
    // During loading the map alone cannot supply gameplay records.
    assert!(host.owner.inspect(|w| crate::units::explore::screened(w, worker, (3, 4), false)));
    assert!(!host.owner.update(|sim_world| host.at_resource(worker, farm, sim_world)));
    host.owner.update(|w| w.set_standalone_rate(10, 1.));
    assert!(!host.owner.inspect(|w| crate::units::explore::screened(w, worker, (3, 4), false)));
    assert!(host.owner.inspect(|w| crate::units::explore::screened(w, worker, (3, 4), true)));
    assert!(host.owner.inspect(|w| crate::units::explore::screened(w, worker, (3, 3), false)));
    assert!(host.owner.update(|sim_world| host.at_resource(worker, farm, sim_world)));
    host.owner.update(|w| w.units_mut().get_by_handle_mut(worker).unwrap().rts.tile_xy.get_or_insert_default()[1] = 3);
    assert!(!host.owner.update(|sim_world| host.at_resource(worker, farm, sim_world)));
}

#[test]
fn only_the_cast_and_face_commands_enter_cast_physics() {
    use goal_obj::GoalMutation;
    for (kind, expected) in [
        (EEUnitActionID::kActionCastCalamity, 1),
        (EEUnitActionID::kActionFaceEnemyUnit, 1),
        (EEUnitActionID::kActionInvalid, 6),
    ] {
        let mut world = crate::World::new();
        let mut caster = Box::new(crate::world::Unit::new(true));
        caster.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        caster.complex.current_physics_action = 6;
        caster.complex.command = Some(crate::units::script::fixture_command(&mut world, kind));
        let (key, unit) = world.units_mut().insert(caster, true);
        let action = BeginCastStep { unit, goal: GoalId::fixture(1) }.prepare_in(&mut world);
        assert_eq!(action.is_some(), kind != EEUnitActionID::kActionInvalid);
        assert_eq!(world.units().get(key).unwrap().complex.current_physics_action, expected);
    }
}

#[test]
fn missing_cast_class_stops_the_caster_without_spending_power() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.complex.power = 9;
    let (key, handle) = world.units_mut().insert(unit, false);
    let admission =
        super::super::step::UnitStep::for_tick(&mut world, handle).cast_after_animation(super::super::calamity::EMPTY);
    assert!(admission.is_none());
    let caster = &world.units().get(key).unwrap().complex;
    assert_eq!((caster.current_physics_action, caster.power), (6, 9));
}

#[test]
fn casts_use_the_paying_units_player_and_only_read_a_unit_target_for_unit_casts() {
    use crate::tech::calamity_record::{CastOrder, CastTarget};
    let mut world = crate::World::new();
    let owner = crate::ids::PlayerId::new(1).unwrap();
    let mut payer = Box::new(crate::world::Player::new());
    payer.rts.player_id = crate::ids::PlayerId::new(3).unwrap();
    world.set_player(owner, payer);
    let mut paying_unit = Box::new(crate::world::Unit::new(true));
    paying_unit.rts.player = Some(owner);
    let (_, unit) = world.units_mut().insert(paying_unit, false);
    let mut victim = Box::new(crate::world::Unit::new(true));
    victim.rts.unit_id = 0x206;
    let (_, target) = world.units_mut().insert(victim, false);
    let cast = |kind, target| {
        PendingCast {
            class: CalamityId::new(17),
            caster: 0x104,
            payer: Some(unit),
            target: CastAim::from_goal(kind, target, (30, -31)),
        }
        .resolve(&world)
    };
    let expected = CastOrder { class: CalamityId::new(17), caster: 0x104, player: 3, target: CastTarget::Unit(0x206) };
    assert_eq!(cast(TargetKind::Unit, Some(target)), expected);
    assert_eq!(cast(TargetKind::Location, None), CastOrder { target: CastTarget::Location(30, -31), ..expected });
    assert_eq!(cast(TargetKind::Global, None), CastOrder { target: CastTarget::Global, ..expected });
    let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(5), crate::world::UnitClass::new());
    assert!(replacement_for(&world, unit, ClassId::new(77)).is_none());
    let request = replacement_for(&world, unit, ClassId::new(5)).unwrap();
    assert_eq!(
        (request.unit, request.class, request.player.slot()),
        (Some(unit), Some(class), crate::ids::PlayerId::new(3))
    );
}

#[test]
fn storage_clears_only_nonempty_ai_groups_then_uses_the_current_order() {
    use crate::units::player_kind::EeUnitsPlayerKindTag;
    let mut world = crate::World::new();
    let owner = crate::ids::PlayerId::new(1).unwrap();
    let cp_id = crate::ids::PlayerId::new(2).unwrap();
    let group = world.groups_mut().alloc(Default::default());
    let mut cp = Box::new(crate::world::Player::new());
    cp.objects.active_group = Some(group);
    let mut player = Box::new(crate::world::Player::new());
    player.kind.kind = EeUnitsPlayerKindTag::Computer;
    player.objects.computer_player = Some(world.name_player(&mut cp));
    world.set_player(owner, player);
    world.set_player(cp_id, cp);
    let mut worker = Box::new(crate::world::Unit::new(true));
    worker.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    worker.rts.player = Some(owner);
    worker.complex.command =
        Some(crate::units::script::fixture_command(&mut world, EEUnitActionID::kActionFindNewStorage));
    let (_, unit) = world.units_mut().insert(worker, true);
    let next = |world: &crate::World, command| StorageRequest::Released { command }.resolve(world, Some(unit));
    assert_eq!(StorageRequest::Worker { any: false }.resolve(&world, Some(unit)), StorageAction::Search(None, false));
    assert_eq!(
        StorageRequest::Dispatched { class: Some(UnitClassHandle::fixture(73)), any: true }.resolve(&world, Some(unit)),
        StorageAction::Search(Some(UnitClassHandle::fixture(73)), true)
    );
    assert_eq!(next(&world, EEUnitActionID::kActionFindStorage), StorageAction::Search(None, true));
    world.groups_mut().get_mut(group).unwrap().units.push(unit);
    assert_eq!(next(&world, EEUnitActionID::kActionFindStorage), StorageAction::Clear(group));
    // A group callback may reselect units. Never clear the group twice.
    assert_eq!(StorageRequest::Cleared.resolve(&world, Some(unit)), StorageAction::Search(None, true));
    assert_eq!(next(&world, EEUnitActionID::kActionInvalid), StorageAction::Search(None, true));
    world.player_mut(owner).unwrap().kind.kind = EeUnitsPlayerKindTag::Human;
    assert_eq!(next(&world, EEUnitActionID::kActionFindNewStorage), StorageAction::Search(None, true));
}

#[test]
fn waiting_changes_physics_and_only_draws_for_a_new_animation() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.complex.animation = 8;
    unit.complex.command =
        Some(crate::units::script::fixture_command(&mut world, EEUnitActionID::kActionWaitForTransport));
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLoadTransport, false, 0);
    world.goals_mut().set_kind_state(
        goal,
        crate::world::GoalKind::Load(crate::units::load::Load::empty(EEUnitGoalKind::kGoalLoadTransport).into()),
    );
    let (key, handle) = world.units_mut().insert(unit, true);
    world.restore_gameplay_seed(8000);
    let session = std::sync::Arc::new(crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world)));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, session.as_ref());
    assert!(host.owner.update(|sim_world| host.loading_action(goal, handle, sim_world)).is_none());
    {
        let mut world = session.0.try_lock().unwrap();
        assert_eq!(world.gameplay_seed(), 8000);
        assert_eq!(world.units().get(key).unwrap().complex.current_physics_action, 3);
        world.units_mut().get_mut(key).unwrap().complex.animation = 0;
    }
    assert!(matches!(
        host.owner.update(|sim_world| host.loading_action(goal, handle, sim_world)),
        Some(crate::units::load::LoadingAction::Animate(8))
    ));
    let after_one = ee_base::random::URandom::new(8000).next_in_series();
    host.owner.update(|world| {
        assert_eq!(world.gameplay_seed(), after_one);
        world.restore_gameplay_seed(8000);
        world.observe_draws(move |_, world| {
            assert_eq!(world.units().get(key).unwrap().complex.current_physics_action, 3);
            let mut stats = crate::world::UnitClassUpgrade::new(None);
            stats.fields.can_fire_over_walls = true;
            let handle = Some(world.register_upgrade(stats));
            world.units_mut().get_mut(key).unwrap().unit.stats = handle;
        });
    });
    assert!(matches!(
        host.owner.update(|sim_world| host.loading_action(goal, handle, sim_world)),
        Some(crate::units::load::LoadingAction::Animate(7))
    ));
    assert_eq!(host.owner.inspect(|world| world.gameplay_seed()), after_one);
}

#[test]
fn naval_search_reads_the_goals_fish_and_the_workers_sight_without_waiting() {
    use super::super::{
        gather,
        world::{GatheringHost, NavalAction},
    };
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(42);
    let mut row = crate::world::UnitClass::new();
    row.fields.unit_type = ClassId::new(0x13b);
    world.unit_classes_mut().insert(class, row);
    let mut target = Box::new(crate::world::Unit::new(false));
    target.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    target.unit.unit_class = Some(class);
    target.unit.resource_type = ResourceType::WOOD;
    let (_, target) = world.units_mut().insert(target, false);
    let mut worker = Box::new(crate::world::Unit::new(true));
    worker.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    worker.complex.sight = 7.;
    worker.complex.current_physics_action = 6;
    let (key, worker) = world.units_mut().insert(worker, false);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, &session);
    assert!(matches!(host.owner.update(|sim_world| host.naval_start(worker, goal, sim_world)), NavalAction::Idle));
    gather::Edit::Resource(Held::Object(target)).apply_in(session.0.lock().unwrap().goals_mut(), goal);
    assert!(
        matches!(host.owner.update(|sim_world| host.naval_start(worker, goal, sim_world)), NavalAction::FindFish(crate::units::world::FishSearch { fish, kind: ResourceType::WOOD, range: 35 }) if fish == target)
    );
    assert_eq!(session.0.lock().unwrap().units().get(key).unwrap().complex.current_physics_action, 6);
}

#[test]
fn naval_wait_commits_physics_before_the_animation_draw() {
    use super::super::world::{GatheringHost, NavalAction};
    let mut world = crate::World::new();
    let mut worker = Box::new(crate::world::Unit::new(true));
    worker.rts.object_kind = super::super::kinds::ObjectKind::ComplexUnit;
    let (key, worker) = world.units_mut().insert(worker, false);
    let mut resource = Box::new(crate::world::Unit::new(false));
    resource.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    let (_, resource) = world.units_mut().insert(resource, false);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    crate::units::gather::Edit::Resource(Held::Object(resource)).apply_in(world.goals_mut(), goal);
    world.restore_gameplay_seed(8000);
    world.observe_draws(move |_, world| {
        assert_eq!(world.units().get(key).unwrap().complex.current_physics_action, 4);
    });
    let session = std::sync::Arc::new(crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world)));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, session.as_ref());
    let NavalAction::Wait(draw) = host.owner.update(|sim_world| host.naval_start(worker, goal, sim_world)) else {
        panic!("worker must wait")
    };
    let mut expected = ee_base::random::URandom::new(8000);
    assert_eq!(draw, expected.generate());
    assert_eq!(host.owner.inspect(|world| world.gameplay_seed()), expected.seed);
}

#[test]
fn harvesting_refreshes_the_resource_after_a_hit() {
    use super::super::world::GatheringHost;
    let mut world = crate::World::new();
    let mut worker = Box::new(crate::world::Unit::new(true));
    worker.rts.object_kind = super::super::kinds::ObjectKind::ComplexUnit;
    worker.complex.animation = 11;
    let (_, worker) = world.units_mut().insert(worker, false);
    let mut animal = Box::new(crate::world::Unit::new(false));
    animal.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    animal.unit.hit_points = 4;
    animal.unit.resource_type = ResourceType::FOOD;
    let (key, animal) = world.units_mut().insert(animal, false);
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, &session);
    let before = host.owner.update(|sim_world| host.harvest(worker, Some(animal), sim_world));
    assert_eq!((before.animation, before.hit_points, before.resource_type), (11, 4, ResourceType::FOOD));
    host.owner.update(|w| w.units_mut().get_mut(key).unwrap().unit.hit_points = 0);
    assert_eq!(host.owner.update(|sim_world| host.harvest(worker, Some(animal), sim_world)).hit_points, 0);
}

#[test]
fn carrier_reads_follow_the_first_passenger_and_live_class() {
    use crate::ids::ClassId;
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let ship_id = ClassId::new(1);
    let mut ship = UnitClass::new();
    ship.fields.category = EEUnitCategory::kUnitCategoryNavalTransport;
    ship.fields.unload_range = 3.25;
    let ship_class = world.unit_classes_mut().insert(ship_id, ship);
    let citizen_id = ClassId::new(2);
    let mut citizen = UnitClass::new();
    citizen.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
    world.unit_classes_mut().insert(citizen_id, citizen);
    let mut passenger = Box::new(Unit::new(true));
    passenger.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    passenger.unit.hit_points = 0;
    passenger.unit.unit_class = Some(citizen_id);
    let (first, passenger) = world.units_mut().insert(passenger, true);
    let mut ship = Box::new(Unit::new(true));
    ship.rts.object_kind = super::super::kinds::ObjectKind::ComplexUnit;
    ship.rts.tile_xy = Some([-7, 31]);
    ship.unit.unit_class = Some(ship_id);
    ship.unit.hit_points = 1;
    ship.complex.cargo.push(Some(first));
    let (key, unit) = world.units_mut().insert(ship, true);
    world.units_mut().get_mut(first).unwrap().unit.complex_unit = Some(key);
    world.unit_ids.register(11, passenger);
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, &session);
    assert!(host.owner.update(|sim_world| host.carried(unit, passenger, false, sim_world)));
    assert!(host.owner.update(|sim_world| host.carried(unit, passenger, true, sim_world)));
    assert!(!host.owner.update(|sim_world| host.carried(passenger, unit, false, sim_world)));
    let holders = host.owner.inspect(|w| w.units().holders(key).unwrap());
    let restored = restore_carrier_in(&mut session.0.lock().unwrap(), 11).unwrap();
    assert_eq!((restored.unit, restored.range), (unit, 3.25));
    assert!(restore_carrier_in(&mut session.0.lock().unwrap(), 12).is_none());
    assert_eq!(host.owner.inspect(|w| w.units().holders(key)), Some(holders + 1));
    assert_eq!(host.owner.update(|sim_world| host.transport_class(unit, sim_world)), Some(ship_class));
    let before = host.owner.update(|sim_world| host.carrier(unit, sim_world));
    assert_eq!(before.unloading, super::super::ucx_transports::UnloadPlan::Transport { tower: false });
    assert_eq!((before.unit, before.class, before.first, before.count), (unit, Some(ship_class), Some(passenger), 1));
    assert_eq!((before.range, before.kind, before.teleporter), (3.25, super::super::unload::TRANSPORT_CLASS, false));
    assert_eq!(host.owner.update(|sim_world| host.departure(unit, sim_world)), Departure::Recalculate);
    let mut tiles = [(0, 0); 2];
    host.owner.update(|sim_world| host.rendezvous_tiles(Some(unit), &[passenger], true, &mut tiles, sim_world));
    assert_eq!(tiles, [(-7, 31); 2]);
    host.owner.update(|world| {
        let ship = world.units_mut().get_mut(key).unwrap();
        ship.complex.cargo.clear();
        ship.unit.unit_class = Some(citizen_id);
    });
    assert!(!host.owner.update(|sim_world| host.carried(unit, passenger, false, sim_world)));
    assert_eq!(host.owner.update(|sim_world| host.transport_class(unit, sim_world)), None);
    assert_eq!(host.owner.update(|sim_world| host.departure(unit, sim_world)), Departure::Empty);
    let after = host.owner.update(|sim_world| host.carrier(unit, sim_world));
    assert_eq!((after.count, after.first, after.kind), (0, None, 0));
}

#[test]
fn load_class_follows_the_units_current_class() {
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(0);
    let mut class = crate::world::UnitClass::new();
    class.fields.transport_capacity = 15;
    class.fields.load_range = 3.5;
    world.unit_classes_mut().insert(id, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.unit_class = Some(id);
    let (key, handle) = world.units_mut().insert(unit, true);
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let table = EeUnitsGoalHost::default();
    let mut host = OpHost::with_owner(&table, &session);
    assert_eq!(host.owner.update(|sim_world| host.load_class(None, sim_world)), LoadClass::default());
    let initial = host.owner.update(|sim_world| host.load_class(Some(handle), sim_world));
    assert_eq!((initial.transport_capacity, initial.load_range), (15, 3.5));
    host.owner.update(|world| world.units_mut().get_mut(key).unwrap().unit.unit_class = None);
    assert_eq!(host.owner.update(|sim_world| host.load_class(Some(handle), sim_world)), LoadClass::default());
}

#[test]
fn site_uses_the_first_part_and_only_owned_players_report_human() {
    let mut world = crate::World::new();
    let owner = crate::ids::PlayerId::new(1).unwrap();
    let mut human = Box::new(crate::world::Player::new());
    human.kind.kind = crate::units::player_kind::EeUnitsPlayerKindTag::Human;
    let owner_handle = world.name_player(&mut human);
    world.stage_player(owner, owner_handle);
    let (first, first_handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let (second, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    for id in [first, second] {
        world.units_mut().get_mut(id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    }
    let target = world.units_mut().get_mut(second).unwrap();
    target.rts.player = Some(owner);
    target.unit.complex_unit = Some(second);
    target.complex.previous_part = Some(first);
    let view = crate::world::UnitView::from_world_handle(&world, handle).unwrap();
    assert_eq!(work_site_in(&world, &view).outer, Some(first_handle));
    assert!(!build_unit_in(&world, &view, false).human);
    world.set_player(owner, human);
    let view = crate::world::UnitView::from_world_handle(&world, handle).unwrap();
    assert!(build_unit_in(&world, &view, false).human);
    assert!(!build_unit_in(&world, &view, true).human);
}

#[test]
fn the_gather_read_agrees_with_the_full_one() {
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(4);
    let mut class = crate::world::UnitClass::new();
    class.fields.unit_type = ClassId::new(77);
    world.unit_classes_mut().insert(id, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    (unit.rts.is_valid, unit.rts.tile_xy) = (true, Some([5, 9]));
    (unit.unit.hit_points, unit.unit.resource_type, unit.unit.resource_amount) = (31, ResourceType::FOOD, 14);
    unit.unit.unit_class = Some(id);
    unit.complex.is_disabled = true;
    let (_, handle) = world.units_mut().insert(unit, true);
    let view = crate::world::UnitView::from_world_handle(&world, handle).unwrap();
    let read = GatherUnit::read(&world, &view);
    assert_eq!(read, build_unit_in(&world, &view, false).into());
    assert_eq!((read.unit_type, read.resource_amount, read.disabled), (ClassId::new(77), 14, true));
}
