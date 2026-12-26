//! A completed path can resume without any live path manager or goal arena.
use ee_data::known;
use ee_sim::game_ids::ResourceType;
use ee_sim::game_ids::TerrainType;
use ee_sim::ids::TechnologyId;
use ee_sim::ids::UnitHandle;
use ee_sim::unit_ids::Domains;
use ee_sim::unit_ids::EEUnitGoalKind;
use ee_sim::{
    ids::{ClassId, PlayerId, SavedUnitId, UnitId},
    units::{
        goals::{grow_unit_goal_queues, EeUnitsGoalQueue},
        kinds::ObjectKind,
        tick_driver::offline::UnitArchive,
        waypoints::EeUnitsWaypoint,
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

/// A destination without the actor. Two worlds number their records alike, so it leaves out the first serials: a handle
/// of the source is then foreign to it.
fn prepared() -> World {
    prepared_after(9)
}

fn prepared_after(serial: u32) -> World {
    let mut world = World::new();
    world.skip_handles(serial);
    let mut player = Box::new(Player::new());
    player.rts.player_id = PlayerId::new(1).unwrap();
    world.set_player(owner(), player);
    let mut class = UnitClass::new();
    class.fields.is_complex = 1;
    class.fields.unit_type = ClassId::new(18);
    world.unit_classes_mut().insert(ClassId::new(18), class);
    world
}

fn actor() -> (World, UnitId) {
    let mut world = prepared_after(0);
    let key = add_actor(&mut world);
    (world, key)
}

fn add_actor(world: &mut World) -> UnitId {
    let mut unit = Box::new(Unit::new(true));
    unit.rts.player = Some(owner());
    unit.rts.unit_id = saved().raw();
    unit.rts.object_kind = ObjectKind::ComplexUnit;
    unit.rts.is_valid = true;
    unit.unit.unit_class = Some(ClassId::new(18));
    unit.unit.hit_points = 75;
    let (key, h) = world.units_mut().insert(unit, false);
    world.units_mut().register_saved_id(saved(), key);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    let player = world.player_mut(owner()).unwrap();
    player.rts.unit_count = 1;
    player.objects.first_unit = Some(h);
    player.objects.last_unit = player.objects.first_unit;
    player.buckets[3].first = Some(h);
    player.buckets[3].count = 1;
    key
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
    unit.complex.is_path_done = true;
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
    assert_ne!(actor.key().unwrap(), source.units().get_by_saved(saved()).unwrap().key().unwrap());
    let queue = actor.owned_goal_queue(1).unwrap();
    assert_eq!(queue.unit, actor.key());
    assert_eq!(queue.time_left(7), 18);
    assert!(actor.complex.is_path_done);
    let path = actor.waypoints.as_ref().unwrap();
    assert_eq!(path.path_start(), Some(([6., 8., 0.], 7.)));
    assert_eq!(path.front().unwrap().start_distance, 5.);
    let handle = actor.key().unwrap();
    let actor = world.units_mut().get_mut(key).unwrap();
    actor.waypoints.as_mut().unwrap().pop_front();
    actor.owned_goal_queue_mut(1).unwrap().reset_timer();
    archive.restore(&mut world).unwrap();
    let actor = world.units().get(key).unwrap();
    assert_eq!((actor.key().unwrap(), actor.goal_queue_count()), (handle, 2));
    assert_eq!(UnitArchive::capture(&world).unwrap().encode().unwrap(), bytes);
}

#[test]
fn live_goals_and_external_queues_never_get_overwritten() {
    let (mut world, key) = actor();
    route(world.units_mut().get_mut(key).unwrap());
    let archive = UnitArchive::capture(&world).unwrap();
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, true, 1);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.unit.hit_points = 4;
    unit.owned_goal_queue_mut(0).unwrap().goals.push(Some(goal));
    assert!(archive.restore(&mut world).is_err());
    assert_eq!(world.units().get(key).unwrap().unit.hit_points, 4);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.owned_goal_queue_mut(0).unwrap().goals.clear();
    unit.owned_goal_queue_mut(1).unwrap().unit = None;
    assert!(UnitArchive::capture(&world).is_err());
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.owned_goal_queue_mut(1).unwrap().unit = unit.key();
    unit.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { unit: UnitHandle::from_u64(1), ..Default::default() }));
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

fn worker_content(world: &mut World, arrival: bool) {
    use ee_sim::{
        unit_ids::EEUnitCategory,
        units::{pm, script},
    };
    let mut script = Box::<script::Script>::default();
    let mut transition = |from: &[u8], event: &[u8], to: &[u8]| {
        let id = script::action_id(from);
        let mut action = script::Action::new(id);
        action.push_trigger(script::Trigger {
            conditions: vec![script::trigger_id(event)],
            any_of: true,
            true_id: script::action_id(to),
            ..Default::default()
        });
        script.actions.insert(id, Box::new(action));
    };
    transition(b"PrepareToMove", b"MovePreparationComplete", b"Advance");
    if arrival {
        transition(b"Advance", b"ArrivedAtMoveWaypoint", b"GetNextMoveWaypoint");
    }
    for name in [
        b"CheckRange".as_slice(),
        b"InitialAttackState",
        b"TurnToFaceHealee",
        b"HealUnit",
        b"MoveToResource",
        b"GatherResource",
        b"FindStorage",
        b"CheckPreviousResource",
        b"ReacquireGoal",
        b"LookForEnemies",
        b"RepairBuilding",
        b"WaitForTransport",
        b"GetContainerProgress",
        b"ResourcesRotting",
        b"ResourcesDepleting",
    ] {
        let action = script::action_id(name);
        script.actions.insert(action, Box::new(script::Action::new(action)));
    }
    script::link(&mut script);
    let installed = script.install(world, b"worker");
    let class = world.unit_classes_mut().get_mut(ClassId::new(18)).unwrap();
    class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
    class.fields.domains = Domains::LAND;
    class.links.ai_script = Some(installed);
    class.links.physics_model = Some(pm::Kind::Land);
}

#[test]
fn moving_citizen_rebinds_linked_actions_and_resumes_partial_route() {
    use ee_sim::units::{hidden::HiddenFlags, script};
    for name in [b"PrepareToMove".as_slice(), b"Advance"] {
        let (mut source, key) = issued_route();
        worker_content(&mut source, true);
        let action = script::action_id(name);
        let handle = script::class_action(&source, source.class(ClassId::new(18)).unwrap(), action);
        let unit = source.units_mut().get_mut(key).unwrap();
        let cx = &mut unit.complex;
        cx.command = handle;
        cx.current_physics_action = 3;
        cx.current_physics_order = ee_sim::world::unit_fields::TurnOrder::Ahead;
        cx.is_citizen = true;
        cx.velocity = 0.875;
        cx.angular_velocity.yaw = 0.125;
        cx.orientation.yaw = -0.25;
        cx.u0dc.x = 3.;
        cx.last_map_position.y = 4.;
        cx.push_velocity_x = 0.125;
        cx.unit_variables = vec![2, -1, 8];
        unit.hidden_flags.mark_moved();
        let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
        let archive = UnitArchive::decode(&bytes).unwrap();
        let mut target = prepared();
        worker_content(&mut target, true);
        archive.install(&mut target).unwrap();
        let unit = target.units().get_by_saved(saved()).unwrap();
        assert_ne!(unit.complex.command, handle);
        assert_eq!(script::registered_command(&target, unit.complex.command), Some(action));
        assert_eq!(unit.hidden_flags.get(), HiddenFlags::MOVED);
        assert_eq!(unit.complex.velocity, 0.875);
        assert_eq!(unit.complex.angular_velocity.yaw, 0.125);
        assert_eq!(unit.complex.unit_variables, [2, -1, 8]);
        assert_eq!(unit.owned_goal_queue(1).unwrap().time_left(7), 18);
        assert_eq!(unit.waypoints.as_ref().unwrap().path_start(), Some(([6., 8., 0.], 7.)));
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
        unit.hidden_flags.set(HiddenFlags::from_bits(0x30));
        assert!(UnitArchive::capture(&target).is_err());
        let (mut changed, dest) = actor();
        worker_content(&mut changed, false);
        changed.units_mut().get_mut(dest).unwrap().unit.hit_points = 1;
        assert!(archive.restore(&mut changed).is_err());
        assert_eq!(changed.units().get(dest).unwrap().unit.hit_points, 1);
        assert!(changed.units().get(dest).unwrap().waypoints.is_none());
        source.units_mut().get_mut(key).unwrap().complex.velocity = f32::INFINITY;
        assert!(UnitArchive::capture(&source).is_err());
    }
}

#[test]
fn cleared_research_is_distinct_from_zero_and_excludes_active_research() {
    let (mut source, key) = actor();
    for value in [Some(TechnologyId::new(0)), None] {
        source.units_mut().get_mut(key).unwrap().complex.current_research = value;
        let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
        let mut target = prepared();
        UnitArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
        assert_eq!(target.units().get_by_saved(saved()).unwrap().complex.current_research, value);
    }
    source.units_mut().get_mut(key).unwrap().complex.current_research = Some(TechnologyId::new(17));
    assert!(UnitArchive::capture(&source).is_err());
}

fn issued_route() -> (World, UnitId) {
    use ee_sim::{units::location::EeUnitsLocationGoal, world::GoalKind};
    let (mut world, key) = actor();
    world.goals_mut().set_counter(40);
    let [auto, order, later] = [1u32, 2, 3].map(|n| {
        let id = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, n == 2, 100 + n);
        let goal = world.goals_mut().get_mut(id).unwrap();
        goal.action = ee_sim::unit_ids::EEUnitActionID::kActionPrepareToMove;
        goal.start_time = 200 + n;
        goal.path_attempts = 2;
        goal.b1d = n == 3;
        goal.state = GoalKind::Location(EeUnitsLocationGoal {
            location: [6., 8., n as f32],
            yaw: 0.25,
            forced_move: n == 2,
            should_face: true,
            auto_waypoint: n == 1,
            ..Default::default()
        });
        id
    });
    let unit = world.units_mut().get_mut(key).unwrap();
    route(unit);
    unit.owned_goal_queue_mut(0).unwrap().goals.extend([Some(auto), Some(order)]);
    unit.owned_goal_queue_mut(1).unwrap().goals.push(Some(later));
    unit.complex.goal_state = Some(auto);
    unit.complex.active_goal = Some(order);
    (world, key)
}

#[test]
fn independent_orders_rebind_current_and_active_goals_and_preserve_queue_order() {
    use ee_sim::{units::goals::clear_queue_in, world::game_hooks::WorldStore};
    let (source, _) = issued_route();
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEU6");
    assert!(UnitArchive::decode(&bytes[..bytes.len() - 1]).is_err());
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    let stale = dest.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, true, 0);
    assert!(archive.install(&mut dest).is_err());
    assert!(dest.units().get_by_saved(saved()).is_none());
    dest.goals_mut().remove(stale).unwrap();
    archive.install(&mut dest).unwrap();
    let actor = dest.units().get_by_saved(saved()).unwrap();
    let handle = actor.key().unwrap();
    let current = actor.complex.goal_state.unwrap();
    let active = actor.complex.active_goal.unwrap();
    assert_ne!(current, source.units().get_by_saved(saved()).unwrap().complex.goal_state.unwrap());
    assert_eq!(actor.owned_goal_queue(0).unwrap().goals, [Some(current), Some(active)]);
    let later = actor.owned_goal_queue(1).unwrap();
    assert_eq!(later.time_left(7), 18);
    assert_eq!(dest.goals().get(current).unwrap().id, 41);
    assert_eq!(dest.goals().get(active).unwrap().id, 42);
    assert_eq!(dest.goals().get(later.goals[0]).unwrap().id, 43);
    assert_eq!(dest.goal_counter(), 43);
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    dest.goals_mut().get_mut(active).unwrap().path_attempts = 9;
    archive.restore(&mut dest).unwrap();
    archive.restore(&mut dest).unwrap();
    assert_eq!(dest.goals().get(active).unwrap().path_attempts, 2);
    assert_eq!(dest.goals().len(), 3);
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    let store = WorldStore::new(dest);
    store.update(|sim_world| clear_queue_in(&store, handle, 0, sim_world));
    store.update(|sim_world| clear_queue_in(&store, handle, 1, sim_world));
    store.inspect(|w| assert!(w.goals().is_empty()));
}

#[test]
fn member_path_phases_survive_without_the_original_formation() {
    use ee_sim::world::GoalKind;
    let (mut world, key) = issued_route();
    let order = world.units().get(key).unwrap().complex.active_goal.unwrap();
    for phase in 1..=5 {
        let GoalKind::Location(goal) = &mut world.goals_mut().get_mut(order).unwrap().state else { unreachable!() };
        goal.group_path_state = phase;
        let snapshot = UnitArchive::capture(&world);
        if phase == 5 {
            assert!(snapshot.is_err());
            continue;
        }
        let bytes = snapshot.unwrap().encode().unwrap();
        assert_eq!(&bytes[..4], b"EEU7");
        let mut fresh = prepared();
        UnitArchive::decode(&bytes).unwrap().install(&mut fresh).unwrap();
        let active = fresh.units().get_by_saved(saved()).unwrap().complex.active_goal.unwrap();
        let GoalKind::Location(goal) = &fresh.goals().get(active).unwrap().state else { unreachable!() };
        assert_eq!(goal.group_path_state, phase);
        assert!(!goal.group_movement);
        assert_eq!(UnitArchive::capture(&fresh).unwrap().encode().unwrap(), bytes);
    }
}

#[test]
fn a_tagged_member_location_requires_a_nonzero_known_phase() {
    let (mut world, key) = issued_route();
    let last = world.units().get(key).unwrap().owned_goal_queue(1).unwrap().goals[0];
    let ee_sim::world::GoalKind::Location(goal) = &mut world.goals_mut().get_mut(last).unwrap().state else {
        unreachable!()
    };
    goal.group_path_state = 2;
    let mut bytes = UnitArchive::capture(&world).unwrap().encode().unwrap();
    // This route ends in the second queue's phase byte and common flags.
    let phase = bytes.len() - 2;
    assert_eq!(bytes[phase], 2);
    UnitArchive::decode(&bytes).unwrap();
    for invalid in [0, 5, u8::MAX] {
        bytes[phase] = invalid;
        assert_eq!(UnitArchive::decode(&bytes).unwrap_err(), "invalid queued goals");
    }
}

#[test]
fn refuse_partial_shared_or_grouped_orders_and_changed_goal_identity() {
    let (mut world, key) = issued_route();
    let archive = UnitArchive::capture(&world).unwrap();
    assert!(UnitArchive::capture_player(&world, owner()).is_err());
    let actor = world.units_mut().get_mut(key).unwrap();
    actor.unit.hit_points = 2;
    let order = actor.complex.active_goal.unwrap();
    world.goals_mut().get_mut(order).unwrap().id = 37;
    assert!(archive.restore(&mut world).is_err());
    assert_eq!(world.units().get(key).unwrap().unit.hit_points, 2);
    let actor = world.units_mut().get_mut(key).unwrap();
    actor.owned_goal_queue_mut(1).unwrap().goals.push(Some(order));
    assert!(UnitArchive::capture(&world).is_err());
    let actor = world.units_mut().get_mut(key).unwrap();
    actor.owned_goal_queue_mut(1).unwrap().goals.pop();
    let ee_sim::world::GoalKind::Location(body) = &mut world.goals_mut().get_mut(order).unwrap().state else {
        unreachable!()
    };
    body.group_movement = true;
    assert!(UnitArchive::capture(&world).is_err());
}

#[test]
fn retired_goals_preserve_the_next_logical_id_even_without_queues() {
    let (mut world, _) = actor();
    let old = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, true, 0);
    world.goals_mut().remove(old).unwrap();
    let bytes = UnitArchive::capture(&world).unwrap().encode().unwrap();
    let mut fresh = prepared();
    UnitArchive::decode(&bytes).unwrap().install(&mut fresh).unwrap();
    let next = fresh.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, true, 0);
    assert_eq!(fresh.goals().get(next).unwrap().id, 2);
}

#[test]
fn issued_move_restores_its_contact_and_replaces_the_goal_without_a_leak() {
    use ee_sim::{
        units::{sweep_game::UnitSweepHost, unit_sweep::Order},
        world::{game_hooks::WorldStore, GoalKind},
    };
    let (mut source, key) = actor();
    worker_content(&mut source, true);
    let actor = source.units_mut().get_mut(key).unwrap();
    grow_unit_goal_queues(actor, 1);
    let handle = actor.key().unwrap();
    let store = WorldStore::new(source);
    let destination = [10.5, 9.5, 0.];
    store.update(|sim_world| UnitSweepHost(&store).order(handle, Order::Move(destination), sim_world));
    let bytes = store.update(|world| {
        let cx = &mut world.units_mut().get_mut(key).unwrap().complex;
        cx.initial_contact_location.x = 10.5;
        cx.initial_contact_location.y = 1.5;
        cx.initial_contact_heading = -0.;
        cx.collision_state = 2;
        cx.collision_tile.x = 10;
        cx.collision_tile.y = 6;
        UnitArchive::capture(world).unwrap().encode().unwrap()
    });
    let mut dest = prepared();
    worker_content(&mut dest, true);
    UnitArchive::decode(&bytes).unwrap().install(&mut dest).unwrap();
    let actor = dest.units().get_by_saved(saved()).unwrap();
    let handle = actor.key().unwrap();
    let cx = &actor.complex;
    let goal = cx.active_goal.unwrap();
    assert_eq!(cx.goal_state, Some(goal));
    let GoalKind::Location(body) = &dest.goals().get(goal).unwrap().state else { panic!("expected location") };
    assert_eq!(body.location, destination);
    assert!(body.forced_move);
    assert_eq!(cx.initial_contact_location.x, 10.5);
    assert_eq!(cx.initial_contact_location.y, 1.5);
    assert_eq!(cx.initial_contact_heading.to_bits(), (-0f32).to_bits());
    assert_eq!((cx.collision_state, cx.collision_tile.x, cx.collision_tile.y), (2, 10, 6));
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    let restored = WorldStore::new(dest);
    restored.update(|sim_world| UnitSweepHost(&restored).order(handle, Order::Move([1., 2., 0.]), sim_world));
    restored.update(|world| {
        assert!(world.goals().get(goal).is_none());
        assert_eq!(world.goals().len(), 1);
        assert_eq!(world.goal_counter(), 2);
        let unit = world.units_mut().get_by_handle_mut(handle).unwrap();
        assert_ne!(unit.complex.active_goal, Some(goal));
        unit.complex.initial_contact_heading = f32::NAN;
        assert!(UnitArchive::capture(world).is_err());
    });
}

#[test]
fn worker_keeps_cleared_effect_sentinels_but_rejects_live_handles() {
    for (heal, convert) in [(0, u32::MAX), (u32::MAX, 0), (u32::MAX, u32::MAX)] {
        let (mut source, key) = actor();
        worker_content(&mut source, true);
        let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
        cx.heal_effect.value = heal;
        cx.conversion_effect.value = convert;
        let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
        let mut dest = prepared();
        worker_content(&mut dest, true);
        UnitArchive::decode(&bytes).unwrap().install(&mut dest).unwrap();
        let cx = &dest.units().get_by_saved(saved()).unwrap().complex;
        assert_eq!((cx.heal_effect.value, cx.conversion_effect.value), (heal, convert));
        source.units_mut().get_mut(key).unwrap().complex.heal_effect.value = 13;
        assert!(UnitArchive::capture(&source).is_err());
        let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
        cx.heal_effect.value = heal;
        cx.conversion_effect.value = u32::MAX - 1;
        assert!(UnitArchive::capture(&source).is_err());
    }
}

#[test]
fn completed_requests_keep_the_lifetime_counter_even_after_arrival() {
    let (mut source, key) = actor();
    worker_content(&mut source, true);
    let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
    cx.num_path_requests = 1;
    cx.is_path_done = false;
    assert_eq!(UnitArchive::capture(&source).unwrap_err(), "unfinished worker path request");
    for (requests, arrived) in [(1, false), (7, true), (i32::MIN, true)] {
        let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
        cx.num_path_requests = requests;
        cx.is_path_done = true;
        cx.has_arrived = arrived;
        let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
        let mut dest = prepared();
        worker_content(&mut dest, true);
        UnitArchive::decode(&bytes).unwrap().install(&mut dest).unwrap();
        let cx = &dest.units().get_by_saved(saved()).unwrap().complex;
        assert_eq!(cx.num_path_requests, requests);
        assert!(cx.is_path_done);
        assert_eq!(cx.has_arrived, arrived);
        assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    }
}

fn victim_id() -> SavedUnitId {
    SavedUnitId::from_parts(PlayerId::new(2).unwrap(), 7)
}

fn add_enemy_seat(world: &mut World) {
    let mut seat = Box::new(Player::new());
    seat.rts.player_id = PlayerId::new(2).unwrap();
    world.set_player(victim_id().player().unwrap(), seat);
}

fn attack_order(configure: fn(&mut World)) -> ee_sim::world::game_hooks::WorldStore {
    let (mut source, key) = actor();
    add_enemy_seat(&mut source);
    configure(&mut source);
    issue_attack(source, key)
}

fn issue_attack(mut source: World, key: UnitId) -> ee_sim::world::game_hooks::WorldStore {
    use ee_sim::{
        units::{placement::link_in, sweep_game::UnitSweepHost, unit_sweep::Order},
        world::game_hooks::WorldStore,
    };
    let attacker = source.units_mut().get_mut(key).unwrap();
    grow_unit_goal_queues(attacker, 1);
    let actor = attacker.key().unwrap();
    let mut enemy = Box::new(Unit::new(true));
    enemy.rts.player = victim_id().player();
    enemy.rts.unit_id = victim_id().raw();
    enemy.rts.object_kind = ObjectKind::ComplexUnit;
    enemy.rts.is_valid = true;
    enemy.rts.tile_xy = Some([12, 19]);
    enemy.unit.unit_class = Some(ClassId::new(18));
    enemy.unit.hit_points = 74;
    let (victim, target) = source.units_mut().insert(enemy, false);
    source.units_mut().register_saved_id(victim_id(), victim);
    let enemy = source.units_mut().get_mut(victim).unwrap();
    enemy.unit.complex_unit = Some(victim);
    enemy.rts.tile_node = Some(victim);
    enemy.tile_node = Some(Default::default());
    link_in(&mut source, target, ee_sim::world::unit::Before::Head);
    let seat = source.player_mut(victim_id().player().unwrap()).unwrap();
    seat.rts.unit_count = 1;
    seat.objects.first_unit = Some(target);
    seat.objects.last_unit = seat.objects.first_unit;
    seat.buckets[7].first = Some(target);
    seat.buckets[7].count = 1;
    let store = WorldStore::new(source);
    store.update(|sim_world| UnitSweepHost(&store).order(actor, Order::Attack(Some(target)), sim_world));
    store
}

#[test]
fn attack_order_rebinds_both_units_and_releases_target_once() {
    use ee_sim::{
        units::{sweep_game::UnitSweepHost, unit_sweep::Order},
        world::{game_hooks::WorldStore, GoalKind},
    };
    let source = attack_order(|_| {});
    let (bytes, old_target) = source.update(|w| {
        let attacker = w.units().get_by_saved(saved()).unwrap();
        let goal = attacker.complex.goal_state.unwrap();
        let GoalKind::AttackUnit(body) = &mut w.goals_mut().get_mut(goal).unwrap().state else { unreachable!() };
        body.sidestep = 4;
        body.tile = [11, 18];
        let old = body.target;
        assert_eq!(w.player(owner()).unwrap().fields.num_attacks, 1);
        assert!(UnitArchive::capture_player(w, owner()).is_err());
        (UnitArchive::capture(w).unwrap().encode().unwrap(), old)
    });
    assert_eq!(&bytes[..4], b"EEU7");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    add_enemy_seat(&mut dest);
    dest.player_mut(owner()).unwrap().saved.combat_state = 7;
    archive.install(&mut dest).unwrap();
    let key = dest.units().id_by_saved(victim_id()).unwrap();
    let handle = |unit: &ee_sim::world::Unit| unit.key();
    let attacker = handle(dest.units().get_by_saved(saved()).unwrap());
    let target = handle(dest.units().get_by_saved(victim_id()).unwrap());
    assert_ne!(target, old_target);
    let goal = dest.units().get_by_saved(saved()).unwrap().complex.active_goal.unwrap();
    for _ in 0..2 {
        archive.restore(&mut dest).unwrap();
        let GoalKind::AttackUnit(body) = &dest.goals().get(goal).unwrap().state else { unreachable!() };
        assert_eq!((body.attacker, body.target), (attacker, target));
        assert_eq!((body.tile, body.sidestep), ([11, 18], 4));
        assert_eq!(body.location, [12.5f32.to_bits(), 19.5f32.to_bits(), 0]);
        assert_eq!(dest.units().holders(key), Some(2));
        assert_eq!(dest.units().get(key).unwrap().complex.num_attackers, 1);
        let player = dest.player(owner()).unwrap();
        assert_eq!((player.fields.num_attacks, player.saved.combat_state), (1, 7));
        assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    }
    let restored = WorldStore::new(dest);
    restored
        .update(|sim_world| UnitSweepHost(&restored).order(attacker.unwrap(), Order::Move([1., 2., 0.]), sim_world));
    restored.inspect(|w| {
        assert!(w.goals().get(goal).is_none());
        assert_eq!(w.units().holders(key), Some(1));
        assert_eq!(w.units().get(key).unwrap().complex.num_attackers, 0);
        assert_eq!(w.player(owner()).unwrap().fields.num_attacks, 0);
        assert_eq!(w.player(owner()).unwrap().saved.combat_state, 1);
        UnitArchive::capture(w).unwrap();
    });
}

#[test]
fn projectile_attack_counts_on_player_only_and_rejects_a_different_actor_classification() {
    use ee_sim::{
        units::{sweep_game::UnitSweepHost, unit_sweep::Order},
        world::game_hooks::WorldStore,
    };
    fn configure(world: &mut World) {
        let mut shot = UnitClass::new();
        shot.fields.is_complex = 1;
        shot.fields.unit_type = ClassId::new(289);
        shot.fields.is_projectile = true;
        world.unit_classes_mut().insert(ClassId::new(289), shot);
    }
    let source = attack_order(|w| {
        configure(w);
        let shooter = w.units().id_by_saved(saved()).unwrap();
        w.units_mut().get_mut(shooter).unwrap().unit.unit_class = Some(ClassId::new(289));
    });
    let bytes = source.inspect(|w| UnitArchive::capture(w).unwrap().encode().unwrap());
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    add_enemy_seat(&mut dest);
    configure(&mut dest);
    dest.class_mut(ClassId::new(289)).unwrap().fields.is_projectile = false;
    assert!(archive.install(&mut dest).is_err());
    assert!(dest.units().get_by_saved(saved()).is_none());
    dest.class_mut(ClassId::new(289)).unwrap().fields.is_projectile = true;
    archive.install(&mut dest).unwrap();
    let victim = dest.units().id_by_saved(victim_id()).unwrap();
    for _ in 0..2 {
        archive.restore(&mut dest).unwrap();
        assert_eq!(dest.units().holders(victim), Some(2));
        assert_eq!(dest.units().get(victim).unwrap().complex.num_attackers, 0);
        assert_eq!(dest.player(owner()).unwrap().fields.num_attacks, 1);
        assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    }
    let actor = dest.units().get_by_saved(saved()).unwrap().key().unwrap();
    let restored = WorldStore::new(dest);
    restored.update(|sim_world| UnitSweepHost(&restored).order(actor, Order::Move([1., 2., 0.]), sim_world));
    restored.inspect(|w| {
        assert_eq!(w.units().holders(victim), Some(1));
        assert_eq!(w.units().get(victim).unwrap().complex.num_attackers, 0);
        assert_eq!(w.player(owner()).unwrap().fields.num_attacks, 0);
    });
}

#[test]
fn last_attacker_has_a_separate_hold_and_repeated_restore_never_adds_another() {
    let source = attack_order(|_| {});
    let (before, bytes) = source.update(|w| {
        let before = UnitArchive::capture(w).unwrap();
        let actor = w.units().id_by_saved(saved()).unwrap();
        let victim = w.units().id_by_saved(victim_id()).unwrap();
        w.units_mut().get_mut(victim).unwrap().complex.last_attacker = Some(actor);
        assert_eq!(UnitArchive::capture(w).unwrap_err(), "missing last attacker reference");
        w.units_mut().add_holder(actor).unwrap();
        let saved = UnitArchive::capture(w).unwrap();
        assert!(UnitArchive::capture_player(w, victim_id().player().unwrap()).is_err());
        (before, saved.encode().unwrap())
    });
    let archive = UnitArchive::decode(&bytes).unwrap();
    for in_place in [false, true] {
        let mut dest = prepared();
        add_enemy_seat(&mut dest);
        if in_place {
            before.install(&mut dest).unwrap();
            archive.restore(&mut dest).unwrap();
        } else {
            archive.install(&mut dest).unwrap();
        }
        let actor = dest.units().id_by_saved(saved()).unwrap();
        for _ in 0..2 {
            archive.restore(&mut dest).unwrap();
            assert_eq!(dest.units().get_by_saved(victim_id()).unwrap().complex.last_attacker, Some(actor));
            assert_eq!(dest.units().holders(actor), Some(2));
        }
        // Replacing a live retained link would require a retirement callback.
        assert!(before.restore(&mut dest).is_err());
        assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    }
}

#[test]
fn a_full_turn_can_rebind_an_attack_without_charging_the_target_again() {
    use ee_sim::{
        units::tick_driver::offline::{MatchArchive, MatchSections, MatchUnits, Roster, Seat, Server},
        world::game_hooks::WorldStore,
    };
    fn world(roster: &Roster) -> World {
        let mut world = prepared();
        world.take_player(owner());
        roster.install(&mut world).unwrap();
        world.set_standalone_rate(4, 1.);
        world.start_offline_projectiles();
        drop(world.take_outputs());
        world
    }
    let mut source = world(&Roster {
        seats: vec![Seat::computer(owner(), Default::default()), Seat::human(victim_id().player().unwrap())],
        teams: Vec::new(),
    });
    let shooter = add_actor(&mut source);
    let game = issue_attack(source, shooter);
    let save = |store: &WorldStore| {
        MatchArchive::save(
            store,
            &Server::default(),
            MatchSections { units: MatchUnits::All, ai: false, terrain: false, round: None },
        )
    };
    let target = game.update(|w| {
        drop(w.take_outputs());
        let key = w.units().id_by_saved(victim_id()).unwrap();
        w.units_mut().get_mut(key).unwrap().complex.num_attackers = 0;
        assert!(UnitArchive::capture(w).is_err());
        key
    });
    let bytes = save(&game).unwrap();
    game.update(|w| w.units_mut().release_holder(target).unwrap());
    assert!(save(&game).is_err());
    game.update(|w| {
        w.units_mut().add_holder(target).unwrap();
        w.player_mut(owner()).unwrap().fields.num_attacks = 0;
    });
    assert!(save(&game).is_err());

    let archive = MatchArchive::decode(&bytes).unwrap();
    let mut dest = world(&archive.roster);
    let units = archive.units.unwrap();
    units.install(&mut dest).unwrap();
    let victim = dest.units().id_by_saved(victim_id()).unwrap();
    for _ in 0..2 {
        units.restore(&mut dest).unwrap();
        assert_eq!(dest.units().holders(victim), Some(2));
        assert_eq!(dest.units().get(victim).unwrap().complex.num_attackers, 0);
        assert_eq!(dest.player(owner()).unwrap().fields.num_attacks, 1);
    }
    assert_eq!(save(&WorldStore::new(dest)).unwrap(), bytes);
}

#[test]
fn missing_or_unaccounted_attack_links_fail_before_installation() {
    let source = attack_order(|_| {});
    let mut bytes = source.update(|w| {
        let bytes = UnitArchive::capture(w).unwrap().encode().unwrap();
        let key = w.units().id_by_saved(victim_id()).unwrap();
        w.units_mut().release_holder(key).unwrap();
        assert!(UnitArchive::capture(w).is_err());
        w.units_mut().add_holder(key).unwrap();
        w.units_mut().get_mut(key).unwrap().complex.num_attackers = 0;
        assert!(UnitArchive::capture(w).is_err());
        bytes
    });
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    add_enemy_seat(&mut dest);
    dest.player_mut(owner()).unwrap().fields.num_attacks = 9;
    assert!(archive.install(&mut dest).is_err());
    assert!(dest.units().get_by_saved(saved()).is_none());
    // The final attack body starts with its stable target ID, followed by
    // the location, last tile, sidestep count and packed flags.
    let start = bytes.len() - 29;
    assert_eq!(&bytes[start..start + 4], &victim_id().raw().to_le_bytes());
    bytes[start..start + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(UnitArchive::decode(&bytes).is_err());
}

#[test]
fn human_attack_on_an_animal_retains_the_target_without_incrementing_either_counter() {
    use ee_sim::units::{
        goal_calls::goal_new_location_in,
        goals::{unit_queue_goal_in, QueueEntry},
        location::EeUnitsLocationGoal,
        player_kind::EeUnitsPlayerKindTag,
    };
    fn configure(world: &mut World) {
        world.player_mut(owner()).unwrap().kind.kind = EeUnitsPlayerKindTag::Human;
        world.class_mut(ClassId::new(18)).unwrap().fields.family = known::family::ANIMAL;
    }
    let source = attack_order(configure);
    let actor = source.inspect(|w| w.units().get_by_saved(saved()).unwrap().key().unwrap());
    let next = source.update(|sim_world| {
        goal_new_location_in(
            &source,
            false,
            EeUnitsLocationGoal { location: [4., 8., 0.], ..Default::default() },
            sim_world,
        )
    });
    source.update(|sim_world| unit_queue_goal_in(&source, actor, QueueEntry { index: 0, goal: Some(next) }, sim_world));
    let bytes = source.inspect(|w| UnitArchive::capture(w).unwrap().encode().unwrap());
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    add_enemy_seat(&mut dest);
    assert!(archive.install(&mut dest).is_err());
    assert!(dest.goals().is_empty());
    assert!(dest.units().get_by_saved(saved()).is_none());
    configure(&mut dest);
    archive.install(&mut dest).unwrap();
    archive.restore(&mut dest).unwrap();
    let actor = dest.units().get_by_saved(saved()).unwrap();
    let q = actor.owned_goal_queue(0).unwrap();
    assert_eq!(q.goals.len(), 2);
    assert_eq!(actor.complex.active_goal, q.goals[0]);
    assert_eq!(ee_sim::units::location::get_in(&dest, q.goals[1]).location, [4., 8., 0.]);
    let target = dest.units().get_by_saved(victim_id()).unwrap();
    assert_eq!(target.reference_count, 2);
    assert_eq!(target.complex.num_attackers, 0);
    assert_eq!(dest.player(owner()).unwrap().fields.num_attacks, 0);
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
}

#[test]
fn active_ground_attack_rebinds_script_and_target_point() {
    use ee_sim::{
        units::{
            goal_calls, goal_obj,
            goals::{unit_set_goal_in, QueueEntry},
            rust_goal::GoalAction,
            script,
        },
        world::{game_hooks::WorldStore, GoalKind},
    };
    let (mut source, key) = actor();
    worker_content(&mut source, true);
    let actor = source.units_mut().get_mut(key).unwrap();
    grow_unit_goal_queues(actor, 1);
    actor.complex.heal_effect.value = u32::MAX;
    actor.complex.conversion_effect.value = u32::MAX;
    let unit = actor.key().unwrap();
    let store = WorldStore::new(source);
    let target = [10.5, 12.25, -0.0];
    let goal = store.update(|sim_world| goal_calls::attack_ground_in(&store, true, target, sim_world));
    store.update(|sim_world| {
        unit_set_goal_in(&store, unit, QueueEntry { index: 0, goal: Some(goal) }, false, sim_world)
    });
    store.update(|sim_world| {
        goal_obj::invoke_in(
            &store,
            goal,
            GoalAction::Start,
            ee_sim::units::rust_goal::GoalArgs::Unit(Some(unit)),
            sim_world,
        )
    });
    let bytes = store.inspect(|w| UnitArchive::capture(w).unwrap().encode().unwrap());
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    worker_content(&mut dest, true);
    archive.install(&mut dest).unwrap();
    let actor = dest.units().get_by_saved(saved()).unwrap();
    let goal = actor.complex.goal_state.unwrap();
    let GoalKind::AttackGround(g) = dest.goals().get(goal).unwrap().state else { unreachable!() };
    assert_eq!(g.target, target.map(f32::to_bits));
    assert_eq!(
        script::registered_command(&dest, actor.complex.command),
        Some(script::action_id(b"InitialAttackState"))
    );
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    let mut bad = bytes;
    *bad.last_mut().unwrap() &= !64;
    assert!(UnitArchive::decode(&bad).is_err());
}

#[test]
fn a_full_turn_rebinds_a_heal_emitter_only_to_its_patient() {
    use ee_sim::{
        units::{
            goal_calls,
            goals::{unit_set_goal_in, QueueEntry},
            script,
            tick_driver::offline::{MatchArchive, MatchSections, MatchUnits, Roster, Seat, Server},
        },
        world::{
            effects::{EffectPlace, EffectRequest},
            game_hooks::WorldStore,
            graphic_effects::EffectRow,
        },
    };
    fn definitions(roster: &Roster, skip: u32) -> World {
        let mut world = prepared_after(skip);
        world.take_player(owner());
        roster.install(&mut world).unwrap();
        worker_content(&mut world, true);
        world.set_standalone_rate(4, 1.);
        let graphics = world.shared.graphic_effects.clone();
        graphics.replace(vec![
            None,
            Some(EffectRow {
                fields: ee_data::tables::EeDataGraphicEffectFields { kind: 0x3a, duration: 2000, ..Default::default() },
                linked: [0; 3],
                object: None,
            }),
        ]);
        world.class_mut(ClassId::new(18)).unwrap().links.heal_effect = Some(graphics.id(1).unwrap());
        drop(world.take_outputs());
        world
    }
    let mut source = definitions(
        &Roster {
            seats: vec![Seat::computer(owner(), Default::default()), Seat::human(victim_id().player().unwrap())],
            teams: Vec::new(),
        },
        0,
    );
    source.start_offline_projectiles();
    let actor = add_actor(&mut source);
    let game = issue_attack(source, actor);
    let (healer, patient) = game.inspect(|world| {
        (world.units().key_of(actor).unwrap(), world.units().get_by_saved(victim_id()).unwrap().key().unwrap())
    });
    let heal = game.update(|world| goal_calls::heal_in(&game, false, patient, world));
    let handle = game.update(|world| {
        unit_set_goal_in(&game, healer, QueueEntry { index: 0, goal: Some(heal) }, false, world);
        let class = world.class(ClassId::new(18)).unwrap();
        let command = script::class_action(world, class, script::action_id(b"HealUnit")).unwrap();
        let graphic_effect = class.links.heal_effect;
        let request = |unit| EffectRequest {
            graphic_effect,
            place: EffectPlace::Unit { unit: Some(unit), keeps_unit: false, tag_point: 0, goal_index: 0 },
        };
        let wrong = world.create_effect(request(healer)).handle;
        let live = world.create_effect(request(patient)).handle;
        assert!(!live.is_none() && live != wrong);
        let cx = &mut world.units_mut().get_mut(actor).unwrap().complex;
        cx.command = Some(command);
        cx.heal_effect.value = wrong.0;
        drop(world.take_outputs());
        assert!(world.checkpoint_projectiles().is_err());
        world.units_mut().get_mut(actor).unwrap().complex.heal_effect.value = live.0;
        assert!(UnitArchive::capture(world).is_err());
        live
    });
    let save = |store: &WorldStore, server: &Server| {
        MatchArchive::save(
            store,
            server,
            MatchSections { units: MatchUnits::All, terrain: false, ai: false, round: None },
        )
    };
    let bytes = save(&game, &Server::default()).unwrap();
    let projectiles = game.inspect(|w| w.checkpoint_projectiles().unwrap());
    assert_eq!(&projectiles[..4], b"PRJ4");
    let archive = MatchArchive::decode(&bytes).unwrap();
    let mut dest = definitions(&archive.roster, 20);
    archive.units.as_ref().unwrap().install(&mut dest).unwrap();
    let new_healer = dest.units().id_by_saved(saved()).unwrap();
    let new_patient = dest.units().id_by_saved(victim_id()).unwrap();
    assert_ne!(dest.units().key_of(new_healer), Some(healer));
    let mut invalid = projectiles.clone();
    let offsets: Vec<_> =
        invalid.windows(4).enumerate().filter_map(|(i, b)| (b == saved().raw().to_le_bytes()).then_some(i)).collect();
    // The newer patient emitter names the healer. The second ID
    // is the old emitter's attachment, which has no healer.
    assert_eq!(offsets.len(), 2);
    let i = offsets[0];
    invalid[i..i + 4].copy_from_slice(&victim_id().raw().to_le_bytes());
    assert!(dest.restore_projectiles(&invalid).is_err());
    assert_eq!(dest.units().get(new_healer).unwrap().complex.heal_effect.value, 0);
    assert_eq!(dest.units().holders(new_patient), Some(2));
    let target = WorldStore::new(dest);
    let server = archive.restore_turn(&target, None).unwrap();
    target.inspect(|world| {
        assert_eq!(world.units().get(new_healer).unwrap().complex.heal_effect.value, handle.0);
        assert_eq!(world.units().holders(new_patient), Some(3));
        assert_eq!(world.units().holders(new_healer), Some(2));
        assert_eq!(world.checkpoint_projectiles().unwrap(), projectiles);
    });
    assert_eq!(save(&target, &server).unwrap(), bytes);
}

#[test]
fn heal_order_keeps_its_initial_position_and_timer_then_releases_the_patient() {
    use ee_sim::{
        units::{
            goal_calls,
            goals::{unit_set_goal_in, QueueEntry},
            script,
            sweep_game::UnitSweepHost,
            unit_sweep::Order,
        },
        world::{game_hooks::WorldStore, GoalKind},
    };
    let source = attack_order(|w| worker_content(w, true));
    let (healer, patient) = source.update(|w| {
        let patient = w.units().id_by_saved(victim_id()).unwrap();
        let u = w.units_mut().get_mut(patient).unwrap();
        u.physical_model.location.m[0][3] = 8.5;
        u.complex.heal_effect.value = u32::MAX;
        let handle = u.key().unwrap();
        (w.units().get_by_saved(saved()).unwrap().key().unwrap(), handle)
    });
    let heal = source.update(|sim_world| goal_calls::heal_in(&source, false, patient, sim_world));
    source.update(|sim_world| {
        unit_set_goal_in(&source, healer, QueueEntry { index: 0, goal: Some(heal) }, false, sim_world)
    });
    let bytes = source.update(|w| {
        let GoalKind::Heal(g) = &mut w.goals_mut().get_mut(heal).unwrap().state else { unreachable!() };
        g.elapsed = 230;
        let command =
            script::class_action(w, w.class(ClassId::new(18)).unwrap(), script::action_id(b"TurnToFaceHealee"));
        w.units_mut().get_by_handle_mut(healer).unwrap().complex.command = command;
        w.units_mut().get_by_handle_mut(patient).unwrap().physical_model.location.m[0][3] = 11.;
        UnitArchive::capture(w).unwrap().encode().unwrap()
    });
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    add_enemy_seat(&mut dest);
    worker_content(&mut dest, true);
    archive.install(&mut dest).unwrap();
    archive.restore(&mut dest).unwrap();
    let actor = dest.units().get_by_saved(saved()).unwrap();
    let goal = actor.complex.active_goal.unwrap();
    let healer = actor.key().unwrap();
    let patient = dest.units().id_by_saved(victim_id()).unwrap();
    let GoalKind::Heal(g) = dest.goals().get(goal).unwrap().state else { unreachable!() };
    assert_eq!(g.target, Some(dest.units().key_of(patient).unwrap()));
    assert_eq!(g.elapsed, 230);
    assert_eq!(g.location[0], 8.5f32.to_bits());
    assert_eq!(dest.units().holders(patient), Some(2));
    assert_eq!(dest.units().get(patient).unwrap().complex.num_attackers, 0);
    assert_eq!(dest.player(owner()).unwrap().fields.num_attacks, 0);
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    let restored = WorldStore::new(dest);
    restored.update(|sim_world| UnitSweepHost(&restored).order(healer, Order::Move([1., 2., 0.]), sim_world));
    restored.inspect(|w| {
        assert!(w.goals().get(goal).is_none());
        assert_eq!(w.units().holders(patient), Some(1));
        assert!(UnitArchive::capture(w).is_err(), "stale healing action on a movement order");
    });
}

fn gather_order(same_storage: bool) -> ee_sim::world::game_hooks::WorldStore {
    use ee_sim::units::{
        goal_calls,
        goals::{unit_set_goal_in, QueueEntry},
        script,
    };
    let store = attack_order(|w| worker_content(w, true));
    let (worker, resource) = store.inspect(|w| {
        (
            w.units().get_by_saved(saved()).unwrap().key().unwrap(),
            w.units().get_by_saved(victim_id()).unwrap().key().unwrap(),
        )
    });
    let storage = same_storage.then_some(resource);
    let goal = store.update(|sim_world| goal_calls::gather_in(&store, false, Some(resource), storage, sim_world));
    store.update(|sim_world| {
        unit_set_goal_in(&store, worker, QueueEntry { index: 0, goal: Some(goal) }, false, sim_world)
    });
    store.update(|w| {
        let command = script::class_action(w, w.class(ClassId::new(18)).unwrap(), script::action_id(b"MoveToResource"));
        w.units_mut().get_by_handle_mut(worker).unwrap().complex.command = Some(command.unwrap());
    });
    store
}

#[test]
fn fishing_boat_rebinds_resource_and_goal_reacquisition_commands() {
    use ee_sim::{
        unit_ids::EEUnitCategory,
        units::{pm, script},
    };
    fn fishing_boat(w: &mut World) {
        let class = w.class_mut(ClassId::new(18)).unwrap();
        class.fields.category = EEUnitCategory::kUnitCategoryNavalCitizen;
        class.fields.domains = Domains::SEA;
        class.links.physics_model = Some(pm::Kind::Naval);
    }
    for name in [b"CheckPreviousResource".as_slice(), b"ReacquireGoal", b"LookForEnemies"] {
        let source = gather_order(true);
        let kind = script::action_id(name);
        let bytes = source.update(|w| {
            fishing_boat(w);
            let handle = script::class_action(w, w.class(ClassId::new(18)).unwrap(), kind);
            let key = w.units().id_by_saved(saved()).unwrap();
            w.units_mut().get_mut(key).unwrap().complex.command = Some(handle.unwrap());
            UnitArchive::capture(w).unwrap().encode().unwrap()
        });
        let mut world = prepared();
        add_enemy_seat(&mut world);
        worker_content(&mut world, true);
        fishing_boat(&mut world);
        UnitArchive::decode(&bytes).unwrap().install(&mut world).unwrap();
        let command = world.units().get_by_saved(saved()).unwrap().complex.command;
        assert_eq!(script::registered_command(&world, command), Some(kind));
        assert_eq!(UnitArchive::capture(&world).unwrap().encode().unwrap(), bytes);
    }
}

#[test]
fn gather_order_rebinds_resource_and_storage_as_independent_references() {
    use ee_sim::{
        units::{gather, sweep_game::UnitSweepHost, unit_sweep::Order},
        world::game_hooks::WorldStore,
    };
    for same in [false, true] {
        let source = gather_order(same);
        let bytes = source.inspect(|w| UnitArchive::capture(w).unwrap().encode().unwrap());
        let archive = UnitArchive::decode(&bytes).unwrap();
        let mut world = prepared();
        add_enemy_seat(&mut world);
        worker_content(&mut world, true);
        archive.install(&mut world).unwrap();
        archive.restore(&mut world).unwrap();
        let key = world.units().id_by_saved(victim_id()).unwrap();
        let target = world.units().key_of(key).unwrap();
        let unit = world.units().get_by_saved(saved()).unwrap();
        let actor = unit.key().unwrap();
        let goal = unit.complex.active_goal.unwrap();
        assert_eq!(gather::gather_units_in(&world, goal), (Some(target), same.then_some(target)));
        assert_eq!(world.units().holders(key), Some(if same { 3 } else { 2 }));
        assert_eq!(UnitArchive::capture(&world).unwrap().encode().unwrap(), bytes);
        let restored = WorldStore::new(world);
        restored.update(|sim_world| UnitSweepHost(&restored).order(actor, Order::Move([1., 2., 0.]), sim_world));
        restored.inspect(|w| {
            assert!(w.goals().get(goal).is_none());
            assert_eq!(w.units().holders(key), Some(1));
        });
        let mut malformed = bytes;
        *malformed.last_mut().unwrap() |= 24;
        assert!(UnitArchive::decode(&malformed).is_err());
    }
}

#[test]
fn active_gatherer_restores_capacity_and_last_resource_once_then_releases_both() {
    use ee_sim::{
        units::{
            cu_body::game::Game, cu_misc::set_gathered_resource, cu_world::set_last_resource, script,
            sweep_game::UnitSweepHost, unit_sweep::Order,
        },
        world::game_hooks::WorldStore,
    };
    let source = gather_order(true);
    let (worker, target) = source.update(|w| {
        let action = script::class_action(w, w.class(ClassId::new(18)).unwrap(), script::action_id(b"GatherResource"));
        let key = w.units().id_by_saved(saved()).unwrap();
        let worker = w.units_mut().get_mut(key).unwrap();
        worker.complex.command = Some(action.unwrap());
        worker.complex.work_timer = 167;
        let handle = worker.key().unwrap();
        (handle, w.units().get_by_saved(victim_id()).unwrap().key().unwrap())
    });
    let mut game = Game::for_owner(&source);
    source.update(|sim_world| set_last_resource(&mut game, Some(worker), Some(target), sim_world));
    source.update(|sim_world| set_gathered_resource(&mut game, Some(worker), Some(target), sim_world));
    let bytes = source.inspect(|w| UnitArchive::capture(w).unwrap().encode().unwrap());
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    add_enemy_seat(&mut dest);
    worker_content(&mut dest, true);
    archive.install(&mut dest).unwrap();
    let resource = dest.units().id_by_saved(victim_id()).unwrap();
    for _ in 0..2 {
        archive.restore(&mut dest).unwrap();
        let cx = &dest.units().get_by_saved(saved()).unwrap().complex;
        assert_eq!((cx.gathered_resource, cx.last_resource), (Some(resource), Some(resource)));
        assert_eq!(cx.work_timer, 167);
        // Roster, goal resource, goal storage, active claim and last resource.
        assert_eq!(dest.units().holders(resource), Some(5));
        assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    }
    let worker = dest.units().get_by_saved(saved()).unwrap().key().unwrap();
    let restored = WorldStore::new(dest);
    // Stop the command first, so no waiting worker search is necessary.
    restored.update(|w| w.units_mut().get_by_handle_mut(worker).unwrap().complex.command = None);
    let mut game = Game::for_owner(&restored);
    restored.update(|sim_world| set_gathered_resource(&mut game, Some(worker), None, sim_world));
    restored.update(|sim_world| set_last_resource(&mut game, Some(worker), None, sim_world));
    restored.update(|sim_world| UnitSweepHost(&restored).order(worker, Order::Move([2., 3., 0.]), sim_world));
    restored.inspect(|w| {
        assert_eq!(w.units().holders(resource), Some(1));
        UnitArchive::capture(w).unwrap();
    });
    source.update(|w| {
        let u = w.units_mut().get_by_handle_mut(worker);
        assert!(u.is_none(), "the restored handle must not resolve in the source");
        let key = w.units().id_by_saved(saved()).unwrap();
        w.units_mut().get_mut(key).unwrap().complex.gathered_resource = None;
        let resource = w.units().id_by_saved(victim_id()).unwrap();
        w.units_mut().release_holder(resource).unwrap();
        assert_eq!(UnitArchive::capture(w).unwrap_err(), "unaccounted gathering capacity");
    });
}

/// A citizen of the Nano Age mines with a beam. It keeps the beam's handle, so the beam ends when the citizen starts
/// on the next load, turns to wood, looks for a storage, dies or goes off the map.
#[test]
fn a_mining_citizen_never_has_more_than_one_beam_and_leaves_none_behind() {
    use ee_sim::{
        game_ids::EEGraphicEffectID::kGraphicEffectSpaceCitizenMiningBeam,
        units::{
            cu_body,
            cu_body::game::Game,
            cu_misc,
            goal_calls::goal_call3_in,
            rust_goal::{GoalAction, GoalArgs},
            script,
        },
        world::{graphic_effects::EffectRow, outputs::Output},
    };
    const NANO: i32 = 13;
    const ORE: ClassId = ClassId::new(20);
    #[derive(Clone, Copy, Debug)]
    enum Leave {
        Storage,
        Death,
        OffMap,
    }
    for epoch in [NANO - 1, NANO] {
        for leave in [Leave::Storage, Leave::Death, Leave::OffMap] {
            let store = gather_order(false);
            let row = EffectRow {
                fields: ee_data::tables::EeDataGraphicEffectFields { kind: 51, ..Default::default() },
                object: None,
                linked: [0; 3],
            };
            let beam = kGraphicEffectSpaceCitizenMiningBeam as usize;
            store.shared().graphic_effects.replace((0..beam).map(|_| None).chain([Some(row)]).collect());
            let (worker, resource, goal) = store.update(|w| {
                let tree = w.tech_mut().new_tree();
                // The player asks the citizen's technology when a unit dies.
                let first = w.tech_mut().prepare_epoch(tree, 0);
                let node = w.tech_mut().prepare_node(first);
                w.tech_mut().node_data_mut(node).unwrap().fields.id = known::tech::CITIZEN;
                w.tech_mut().index_database_node(first, 0, node);
                w.tech_mut().tree_mut(tree).unwrap().current_epoch = epoch;
                w.player_mut(owner()).unwrap().objects.technologies = Some(tree);
                let mut ore = UnitClass::new();
                ore.fields.unit_type = ClassId::new(20);
                w.unit_classes_mut().insert(ORE, ore);
                let resource = w.units().id_by_saved(victim_id()).unwrap();
                let resource = w.units_mut().get_mut(resource).unwrap();
                resource.unit.unit_class = Some(ORE);
                let resource = resource.key().unwrap();
                let worker = w.units().get_by_saved(saved()).unwrap();
                let found = (worker.key().unwrap(), resource, worker.complex.active_goal.unwrap());
                // No heal and no conversion, as a game's units start.
                let effects = &mut w.units_mut().get_by_handle_mut(found.0).unwrap().complex;
                (effects.heal_effect.value, effects.conversion_effect.value) = (u32::MAX, u32::MAX);
                drop(w.take_outputs());
                found
            });
            let mut beams = std::collections::BTreeSet::new();
            // The unit's beam and the beams alive after the events so far.
            let mut settle = || {
                store.update(|w| {
                    let graphic = w.shared.graphic_effects.id(beam as u32);
                    for event in w.take_outputs().unwrap_or_default() {
                        match event {
                            Output::Effect { request, reserved } if request.graphic_effect == graphic => {
                                let handle = reserved.expect("nobody can end a beam without a handle");
                                assert!(beams.insert(handle.0));
                            }
                            Output::DestroyEffect(handle) => {
                                assert!(beams.remove(&handle.0), "{handle:?} is not one of {beams:?}")
                            }
                            _ => {}
                        }
                    }
                    let kept = w.units().get_by_handle(worker).unwrap().complex.fire_effect.value;
                    (kept, beams.iter().copied().collect::<Vec<_>>())
                })
            };
            let step = |name: &[u8], kind: ResourceType| {
                store.update(|w| {
                    w.units_mut().get_by_handle_mut(resource).unwrap().unit.resource_type = kind;
                    let action = script::class_action(w, w.class(ClassId::new(18)).unwrap(), script::action_id(name));
                    w.units_mut().get_by_handle_mut(worker).unwrap().complex.command = Some(action.unwrap());
                    let unit = GoalArgs::Unit(Some(worker));
                    goal_call3_in(&store, GoalAction::Step, goal, unit, [0; 3], w);
                });
            };
            let mut last = 0;
            for kind in
                [ResourceType::GOLD, ResourceType::GOLD, ResourceType::WOOD, ResourceType::GOLD, ResourceType::GOLD]
            {
                step(b"GatherResource", kind);
                let (kept, live) = settle();
                if epoch < NANO || kind == ResourceType::WOOD {
                    assert_eq!((kept, live), (0, vec![]), "{leave:?} in epoch {epoch}");
                } else {
                    assert_ne!(kept, last, "every load has its own beam");
                    assert_eq!(live, [kept]);
                    last = kept;
                }
            }
            match leave {
                Leave::Storage => step(b"FindStorage", ResourceType::GOLD),
                Leave::Death => store.update(|w| {
                    cu_body::kill(&mut Game::for_owner(&store), Some(worker), true, false, false, w);
                }),
                Leave::OffMap => store.update(|w| {
                    cu_misc::take_off_map(&mut Game::for_owner(&store), Some(worker), w);
                }),
            }
            assert_eq!(settle(), (0, vec![]), "{leave:?} in epoch {epoch}");
        }
    }
}

fn building_content(w: &mut World, time: i32) {
    use ee_sim::world::UnitClassUpgrade;
    worker_content(w, true);
    let mut site = UnitClass::new();
    site.fields.is_complex = 1;
    site.fields.unit_type = ClassId::new(19);
    site.fields.technology = Some(TechnologyId::new(42));
    site.fields.tile_size = 2;
    w.unit_classes_mut().insert(ClassId::new(19), site);
    let tree = w.tech_mut().new_tree();
    w.player_mut(owner()).unwrap().objects.technologies = Some(tree);
    let epoch = w.tech_mut().prepare_epoch(tree, 0);
    let node = w.tech_mut().prepare_node(epoch);
    let data = &mut w.tech_mut().node_data_mut(node).unwrap().fields;
    data.id = TechnologyId::new(42);
    data.build_time = time;
    w.tech_mut().index_database_node(epoch, 0, node);
    for (unit, kind) in [(saved(), 18), (victim_id(), 19)] {
        let class = ClassId::new(kind);
        let mut stats = UnitClassUpgrade::new(Some(class));
        stats.fields.max_hit_points = 100;
        stats.fields.build_time_scale = 1.;
        stats.fields.work_rate = 50;
        let handle = w.register_upgrade(stats);
        let upgrades = &mut w.player_mut(unit.player().unwrap()).unwrap().objects.upgrades;
        upgrades.resize(20, None);
        upgrades[kind as usize] = Some(handle);
        if let Some(id) = w.units().id_by_saved(unit) {
            let row = w.units_mut().get_mut(id).unwrap();
            row.unit.unit_class = Some(class);
            row.unit.stats = Some(handle);
        }
    }
}

#[test]
fn active_builder_rebinds_technology_and_resumes_work_without_double_counting() {
    use ee_sim::{
        units::{
            build, goal_calls, goal_obj,
            goals::{unit_set_goal_in, QueueEntry},
            rust_goal::GoalAction,
            script,
            sweep_game::UnitSweepHost,
            unit_sweep::Order,
        },
        world::game_hooks::WorldStore,
    };
    let source = attack_order(|_| {});
    let (worker, player, target) = source.update(|w| {
        building_content(w, 1000);
        (
            w.units().get_by_saved(saved()).unwrap().key().unwrap(),
            w.player(owner()).unwrap().handle(),
            w.units().get_by_saved(victim_id()).unwrap().key().unwrap(),
        )
    });
    let goal = source.update(|sim_world| goal_calls::build_in(&source, true, Some(player), Some(target), sim_world));
    source.update(|sim_world| {
        unit_set_goal_in(&source, worker, QueueEntry { index: 0, goal: Some(goal) }, false, sim_world)
    });
    source.update(|w| {
        let command = script::class_action(w, w.class(ClassId::new(18)).unwrap(), script::action_id(b"RepairBuilding"));
        w.units_mut().get_by_handle_mut(worker).unwrap().complex.command = Some(command.unwrap());
    });
    source.update(|sim_world| {
        goal_obj::invoke_in(
            &source,
            goal,
            GoalAction::Work,
            ee_sim::units::rust_goal::GoalArgs::Unit(Some(worker)),
            sim_world,
        )
    });
    let bytes = source.update(|w| {
        let site = w.units().id_by_saved(victim_id()).unwrap();
        let row = w.units_mut().get_mut(site).unwrap();
        assert_eq!(row.complex.num_builders, 1);
        assert_eq!(row.unit.hit_points, 79);
        row.complex.num_builders = 2;
        assert_eq!(UnitArchive::capture(w).unwrap_err(), "unaccounted builder count");
        w.units_mut().get_mut(site).unwrap().complex.num_builders = 1;
        assert_eq!(w.units().get_by_saved(saved()).unwrap().complex.production_time, 210);
        UnitArchive::capture(w).unwrap().encode().unwrap()
    });
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    add_enemy_seat(&mut dest);
    // Shift tech IDs. Reusing the source index would now read the epoch.
    let _ = dest.tech_mut().new_node(false);
    building_content(&mut dest, 900);
    assert_eq!(archive.install(&mut dest), Err("mismatched construction time"));
    assert!(dest.units().get_by_saved(saved()).is_none());
    let tree = dest.player(owner()).unwrap().objects.technologies.unwrap();
    let node = dest.tech().tree_get(tree, TechnologyId::new(42)).unwrap();
    dest.tech_mut().node_data_mut(node).unwrap().fields.build_time = 1000;
    archive.install(&mut dest).unwrap();
    let site = dest.units().id_by_saved(victim_id()).unwrap();
    let builder = dest.units().get_by_saved(saved()).unwrap();
    let new_worker = builder.key().unwrap();
    let new_goal = builder.complex.goal_state.unwrap();
    for _ in 0..2 {
        archive.restore(&mut dest).unwrap();
        assert_eq!(build::technology_in(&dest, new_goal), Some(TechnologyId::new(42)));
        assert_eq!(
            build::target_type_and_class_in(&dest, new_goal),
            (ClassId::new(19), dest.class(ClassId::new(19)).map(|class| class.as_handle()))
        );
        assert_eq!(dest.units().holders(site), Some(2));
        assert_eq!(dest.units().get(site).unwrap().complex.num_builders, 1);
        assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    }
    let restored = WorldStore::new(dest);
    source.update(|sim_world| {
        goal_obj::invoke_in(
            &source,
            goal,
            GoalAction::Work,
            ee_sim::units::rust_goal::GoalArgs::Unit(Some(worker)),
            sim_world,
        )
    });
    restored.update(|sim_world| {
        goal_obj::invoke_in(
            &restored,
            new_goal,
            GoalAction::Work,
            ee_sim::units::rust_goal::GoalArgs::Unit(Some(new_worker)),
            sim_world,
        )
    });
    let expected = source.inspect(|w| UnitArchive::capture(w).unwrap().encode().unwrap());
    restored.inspect(|w| {
        assert_eq!(w.units().get(site).unwrap().unit.hit_points, 84);
        assert_eq!(UnitArchive::capture(w).unwrap().encode().unwrap(), expected);
    });
    restored.update(|sim_world| UnitSweepHost(&restored).order(new_worker, Order::Move([1., 2., 0.]), sim_world));
    restored.inspect(|w| {
        assert_eq!(w.units().holders(site), Some(1));
        assert_eq!(w.units().get(site).unwrap().complex.num_builders, 0);
    });
}

fn boarding_content(w: &mut World, garrison: bool) {
    use ee_sim::unit_ids::EEUnitCategory;
    worker_content(w, true);
    let worker = &mut w.unit_classes_mut().get_mut(ClassId::new(18)).unwrap().fields;
    worker.can_garrison = true;
    worker.inner_collision_sphere = 1.25;
    worker.weight = 1;
    let mut c = UnitClass::new();
    c.fields.is_complex = 1;
    c.fields.unit_type = if garrison { ClassId::new(0x29) } else { ClassId::new(0x2a0) };
    c.fields.category =
        if garrison { EEUnitCategory::kUnitCategoryBuilding } else { EEUnitCategory::kUnitCategoryFortress };
    c.fields.tile_size = 3;
    c.fields.garrison_capacity = 4;
    c.fields.transport_capacity = 8;
    c.fields.load_range = 2.25;
    w.unit_classes_mut().insert(ClassId::new(19), c);
}

fn append_boarding_unit(w: &mut World, prev: UnitId, saved: SavedUnitId, class: ClassId) -> UnitId {
    let mut unit = Box::new(Unit::new(true));
    unit.rts.previous = Some(prev);
    unit.rts.player = Some(owner());
    unit.rts.unit_id = saved.raw();
    unit.rts.object_kind = ObjectKind::ComplexUnit;
    unit.rts.is_valid = true;
    unit.rts.tile_xy = Some([14, 23]);
    unit.unit.unit_class = Some(class);
    unit.unit.hit_points = 100;
    let (key, h) = w.units_mut().insert(unit, false);
    w.units_mut().register_saved_id(saved, key);
    w.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    w.units_mut().get_mut(prev).unwrap().rts.next = Some(key);
    let seat = w.player_mut(owner()).unwrap();
    seat.rts.unit_count += 1;
    seat.objects.last_unit = Some(h);
    let bucket = &mut seat.buckets[saved.sequence() as usize];
    bucket.first = Some(h);
    bucket.count = 1;
    key
}

#[test]
fn boarding_orders_keep_cloned_holders_and_non_sorted_append_order() {
    use ee_sim::{
        units::{
            goal_calls, goal_obj,
            goals::{unit_set_goal_in, QueueEntry},
            load,
            rust_goal::GoalAction,
            script,
            sweep_game::UnitSweepHost,
            unit_sweep::Order,
        },
        world::game_hooks::WorldStore,
    };
    for kind in [EEUnitGoalKind::kGoalLoadTransport, EEUnitGoalKind::kGoalLoadGarrison] {
        let garrison = kind == EEUnitGoalKind::kGoalLoadGarrison;
        let (mut w, first) = actor();
        boarding_content(&mut w, garrison);
        let other = SavedUnitId::from_parts(owner(), 7);
        let carrier = SavedUnitId::from_parts(owner(), 8);
        let second = append_boarding_unit(&mut w, first, other, ClassId::new(18));
        let container = append_boarding_unit(&mut w, second, carrier, ClassId::new(19));
        let [c, a, b] = [container, first, second].map(|key| {
            let unit = w.units_mut().get_mut(key).unwrap();
            grow_unit_goal_queues(unit, 1);
            unit.key().unwrap()
        });
        let source = WorldStore::new(w);
        let goal = source
            .update(|sim_world| goal_calls::new_load_in(&source, kind, !garrison, Some(c), &mut vec![b], sim_world));
        // The first constructor sorts. Commands arriving later append in
        // request order, including a lower saved ID than the first passenger.
        for _ in 0..2 {
            source.update(|sim_world| {
                goal_obj::invoke_in(
                    &source,
                    goal,
                    GoalAction::LoadAddUnit,
                    ee_sim::units::rust_goal::GoalArgs::Unit(Some(a)),
                    sim_world,
                )
            });
        }
        source.update(|sim_world| {
            unit_set_goal_in(&source, c, QueueEntry { index: 0, goal: Some(goal) }, false, sim_world)
        });
        for passenger in [a, b] {
            let mut io = ee_sim::units::rust_goal::EeUnitsGoalIo::default();
            source.update(|sim_world| {
                goal_obj::invoke_io_in(
                    &source,
                    goal,
                    GoalAction::Clone,
                    ee_sim::units::rust_goal::GoalArgs::Copy(true),
                    &mut io,
                    sim_world,
                )
            });
            source.update(|sim_world| {
                unit_set_goal_in(&source, passenger, QueueEntry { index: 0, goal: io.goal }, false, sim_world)
            });
        }
        let bytes = source.update(|w| {
            assert_eq!(load::is_valid_in(w, goal), garrison);
            assert_eq!(load::load_unit_tile_in(w, goal), [14, 23]);
            // A fresh constructor at the current position would pick a different tile.
            w.units_mut().get_mut(container).unwrap().rts.tile_xy.get_or_insert_default()[0] = 15;
            let command =
                script::class_action(w, w.class(ClassId::new(18)).unwrap(), script::action_id(b"WaitForTransport"));
            w.units_mut().get_mut(first).unwrap().complex.command = Some(command.unwrap());
            let progress =
                script::class_action(w, w.class(ClassId::new(18)).unwrap(), script::action_id(b"GetContainerProgress"))
                    .unwrap();
            let passenger = &mut w.units_mut().get_mut(second).unwrap().complex;
            passenger.is_citizen = true;
            passenger.command = Some(progress);
            UnitArchive::capture(w).unwrap().encode().unwrap()
        });
        let checksum = source.update(|sim_world| {
            goal_obj::invoke_in(
                &source,
                goal,
                GoalAction::Checksum,
                ee_sim::units::rust_goal::GoalArgs::None,
                sim_world,
            )
        });
        let archive = UnitArchive::decode(&bytes).unwrap();
        let mut dest = prepared();
        boarding_content(&mut dest, garrison);
        archive.install(&mut dest).unwrap();
        // A duplicate would invent an extra hold. Reordering is valid for
        // a fresh installation, but cannot silently rebind a live queue.
        let manifest = [carrier.raw(), 2, other.raw(), saved().raw()].map(u32::to_le_bytes).concat();
        // Preserve the three distinct IDs but make the unit checking
        // progress the carrier. Counts alone cannot catch the role swap.
        let mut swapped = bytes.clone();
        let copies: Vec<_> = bytes
            .windows(manifest.len())
            .enumerate()
            .filter_map(|(at, window)| (window == manifest).then_some(at))
            .collect();
        assert_eq!(copies.len(), 3);
        for &at in &copies {
            swapped[at..at + 4].copy_from_slice(&other.raw().to_le_bytes());
            swapped[at + 8..at + 12].copy_from_slice(&carrier.raw().to_le_bytes());
        }
        assert_eq!(UnitArchive::decode(&swapped).unwrap_err(), "container progress requires a passenger");
        let at = copies[0];
        let mut changed = bytes.clone();
        changed[at + 12..at + 16].copy_from_slice(&other.raw().to_le_bytes());
        assert_eq!(UnitArchive::decode(&changed).unwrap_err(), "invalid boarding participants");
        changed[at + 8..at + 12].copy_from_slice(&saved().raw().to_le_bytes());
        assert!(UnitArchive::decode(&changed).unwrap().restore(&mut dest).is_err());
        assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
        let keys = [carrier, saved(), other].map(|id| dest.units().id_by_saved(id).unwrap());
        let progress = dest.units().get(keys[2]).unwrap().complex.command;
        assert_eq!(script::registered_command(&dest, progress), Some(script::action_id(b"GetContainerProgress")));
        let handles = keys.map(|key| dest.units().key_of(key).unwrap());
        let goals = keys.map(|key| dest.units().get(key).unwrap().complex.goal_state.unwrap());
        for _ in 0..2 {
            archive.restore(&mut dest).unwrap();
            for key in keys {
                assert_eq!(dest.units().holders(key), Some(4));
            }
            assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
        }
        let restored = WorldStore::new(dest);
        assert_eq!(
            restored.update(|sim_world| goal_obj::invoke_in(
                &restored,
                goals[0],
                GoalAction::Checksum,
                ee_sim::units::rust_goal::GoalArgs::None,
                sim_world
            )),
            checksum
        );
        for order in goals {
            restored.inspect(|w| {
                assert_eq!(load::container_in(w, order), Some(handles[0]));
                assert_eq!(load::passengers_in(w, order), [handles[2], handles[1]]);
            });
        }
        // Cancel carrier first so passenger abandonment has no carrier
        // manifest to edit. Each cancellation relinquishes one complete set.
        for (index, unit) in handles.into_iter().enumerate() {
            restored.update(|sim_world| UnitSweepHost(&restored).order(unit, Order::Move([1., 2., 0.]), sim_world));
            restored.inspect(|w| {
                for key in keys {
                    assert_eq!(w.units().holders(key), Some(3 - index as u32));
                }
            });
        }
    }
}

fn loaded_fortress() -> (World, [UnitId; 3]) {
    use ee_sim::units::{obj_fields::ImageLink, player_lists::EeUnitsOffMapInfo};
    let (mut w, first) = actor();
    boarding_content(&mut w, false);
    let second = append_boarding_unit(&mut w, first, SavedUnitId::from_parts(owner(), 7), ClassId::new(18));
    let carrier = append_boarding_unit(&mut w, second, SavedUnitId::from_parts(owner(), 8), ClassId::new(19));
    let hold = &mut w.units_mut().get_mut(carrier).unwrap().complex;
    hold.cargo_room = 6;
    hold.cargo = vec![Some(second), Some(first)];
    hold.garrison_count = 2;
    hold.garrison_population = 3;
    // The off-map roster need not be in the same order as cargo slots.
    for (time, key) in [(42, first), (43, second)] {
        let passenger = w.units_mut().get_mut(key).unwrap();
        passenger.complex.container = Some(carrier);
        let record = EeUnitsOffMapInfo {
            location: passenger.rts.tile_or_far(),
            unit: ImageLink::to(passenger.key()),
            time,
            reason: 6,
        };
        passenger.rts.tile_xy = None;
        w.player_mut(owner()).unwrap().lists.get_or_insert_with(Default::default).off_map.push(record);
        w.units_mut().add_holder(key).unwrap();
        w.units_mut().add_holder(key).unwrap();
        w.units_mut().add_holder(carrier).unwrap();
    }
    (w, [carrier, first, second])
}

#[test]
fn spell_departure_can_stay_in_the_chain_without_a_tile() {
    use ee_sim::{
        units::{obj_fields::ImageLink, placement::link_in, player_lists::EeUnitsOffMapInfo},
        world::unit::Before,
    };
    let (mut w, key) = actor();
    let actor = w.units_mut().get_mut(key).unwrap();
    actor.rts.tile_node = Some(key);
    actor.tile_node = Some(Default::default());
    let handle = actor.key().unwrap();
    link_in(&mut w, handle, Before::Head);
    assert!(UnitArchive::capture(&w).is_err());
    let unit = ImageLink::to(Some(handle));
    let departure = EeUnitsOffMapInfo { location: [4, 8], unit, time: 92, reason: 3 };
    w.player_mut(owner()).unwrap().lists.get_or_insert_with(Default::default).off_map.push(departure);
    w.units_mut().add_holder(key).unwrap();
    let bytes = UnitArchive::capture(&w).unwrap().encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    archive.install(&mut dest).unwrap();
    archive.restore(&mut dest).unwrap();
    let actor = dest.units().id_by_saved(saved()).unwrap();
    assert_eq!(dest.units().first_placed().unwrap().key(), dest.units().key_of(actor));
    assert_eq!(dest.units().holders(actor), Some(2));
    let rts = &dest.units().get(actor).unwrap().rts;
    assert_eq!((rts.tile, rts.tile_xy, rts.tile_node), (None, None, Some(actor)));
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    w.units_mut().get_mut(key).unwrap().rts.tile_xy = Some([-1, -1]);
    assert!(UnitArchive::capture(&w).is_err());
}

#[test]
fn spell_departures_keep_one_off_map_hold_without_a_carrier() {
    use ee_sim::units::{obj_fields::ImageLink, player_lists::EeUnitsOffMapInfo};
    for reason in [3, 4] {
        let (mut w, key) = actor();
        let unit = ImageLink::to(w.units().key_of(key));
        let record = EeUnitsOffMapInfo { location: [4, 8], unit, time: 92, reason };
        w.player_mut(owner()).unwrap().lists.get_or_insert_with(Default::default).off_map.push(record);
        assert!(UnitArchive::capture(&w).is_err());
        w.units_mut().add_holder(key).unwrap();
        let bytes = UnitArchive::capture(&w).unwrap().encode().unwrap();
        let archive = UnitArchive::decode(&bytes).unwrap();
        let mut dest = prepared();
        archive.install(&mut dest).unwrap();
        let actor = dest.units().id_by_saved(saved()).unwrap();
        for _ in 0..2 {
            archive.restore(&mut dest).unwrap();
            let rows = &dest.player(owner()).unwrap().lists.as_ref().unwrap().off_map;
            assert_eq!(rows.len(), 1);
            assert_eq!((rows[0].location, rows[0].time, rows[0].reason), ([4, 8], 92, reason));
            assert_eq!(rows[0].unit.live(), dest.units().key_of(actor));
            assert_eq!(dest.units().holders(actor), Some(2));
            assert!(dest.units().get(actor).unwrap().complex.container.is_none());
            assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
        }
        w.units_mut().get_mut(key).unwrap().rts.tile_xy = Some([4, 8]);
        assert!(UnitArchive::capture(&w).is_err());
        w.units_mut().get_mut(key).unwrap().rts.tile_xy = None;
        w.player_mut(owner()).unwrap().lists.as_mut().unwrap().off_map[0].reason = 1;
        assert!(UnitArchive::capture(&w).is_err());
    }
    let (mut w, _) = loaded_fortress();
    w.player_mut(owner()).unwrap().lists.as_mut().unwrap().off_map[0].reason = 3;
    assert!(UnitArchive::capture(&w).is_err());
}

#[test]
fn cargo_rebinds_both_directions_and_off_map_order_then_releases_once() {
    use ee_sim::{
        units::{cu_body::game::Game, cu_cargo::release_cargo},
        world::game_hooks::WorldStore,
    };
    let (source, original) = loaded_fortress();
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEU8");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    boarding_content(&mut dest, false);
    dest.player_mut(owner()).unwrap().saved.population_count = 11;
    archive.install(&mut dest).unwrap();
    let [carrier, first, second] = original.map(|key| {
        let src = source.units().get(key).unwrap();
        let id = dest.units().id_by_saved(SavedUnitId::new(src.rts.unit_id)).unwrap();
        assert_ne!(dest.units().key_of(id).unwrap(), src.key().unwrap());
        id
    });
    let handles = [carrier, first, second].map(|key| dest.units().key_of(key).unwrap());
    for _ in 0..2 {
        archive.restore(&mut dest).unwrap();
        let hold = &dest.units().get(carrier).unwrap().complex;
        assert_eq!(hold.cargo, [Some(second), Some(first)]);
        assert_eq!((hold.cargo_room, hold.garrison_count, hold.garrison_population), (6, 2, 3));
        assert_eq!(dest.units().holders(carrier), Some(3));
        let p = dest.player(owner()).unwrap();
        assert_eq!(p.saved.population_count, 11);
        let records = &p.lists.as_ref().unwrap().off_map;
        assert_eq!(records.len(), 2);
        for (i, key) in [first, second].into_iter().enumerate() {
            assert_eq!(dest.units().get(key).unwrap().complex.container, Some(carrier));
            assert_eq!(dest.units().holders(key), Some(3));
            assert_eq!(records[i].unit, ee_sim::units::obj_fields::ImageLink::Live(handles[i + 1]));
            assert_eq!((records[i].time, records[i].reason), (42 + i as u32, 6));
        }
        assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    }
    let store = WorldStore::new(dest);
    for _ in 0..2 {
        store.update(|sim_world| {
            release_cargo(&mut Game::for_owner(&store), Some(handles[0]), Some(handles[2]), sim_world)
        });
        store.inspect(|w| {
            let hold = &w.units().get(carrier).unwrap().complex;
            assert_eq!(hold.cargo, [Some(first)]);
            assert_eq!(hold.cargo_room, 7);
            assert_eq!(w.units().get(second).unwrap().complex.container, None);
            assert_eq!(w.units().holders(carrier), Some(2));
            assert_eq!(w.units().holders(first), Some(3));
            // ReleaseCargo does not place the unit back on the map.
            assert_eq!(w.units().holders(second), Some(2));
            assert_eq!(w.player(owner()).unwrap().saved.population_count, 12);
        });
    }
}

#[test]
fn cargo_rejects_stale_links_and_incompatible_content_before_install() {
    let (mut source, [carrier, first, second]) = loaded_fortress();
    let archive = UnitArchive::capture(&source).unwrap();
    assert!(UnitArchive::capture_player(&source, owner()).is_err());
    source.units_mut().get_mut(second).unwrap().complex.container = None;
    assert_eq!(UnitArchive::capture(&source).unwrap_err(), "inconsistent cargo links");
    source.units_mut().get_mut(second).unwrap().complex.container = Some(carrier);
    source.units_mut().get_mut(carrier).unwrap().complex.cargo.swap(0, 1);
    assert!(archive.restore(&mut source).is_err());
    assert_eq!(source.units().get(carrier).unwrap().complex.cargo, [Some(first), Some(second)]);
    source.units_mut().get_mut(carrier).unwrap().complex.cargo[1] = Some(first);
    assert_eq!(UnitArchive::capture(&source).unwrap_err(), "inconsistent cargo links");
    let mut dest = prepared();
    boarding_content(&mut dest, false);
    dest.unit_classes_mut().get_mut(ClassId::new(18)).unwrap().fields.weight = 2;
    assert_eq!(archive.install(&mut dest), Err("changed passenger weight"));
    assert_eq!(dest.player(owner()).unwrap().rts.unit_count, 0);
    assert!(dest.units().get_by_saved(saved()).is_none());
}

#[test]
fn active_unload_restores_its_carrier_command_and_picked_tiles_without_repeating_the_search() {
    use ee_sim::{
        unit_ids::EEUnitCategory,
        units::{
            goal_calls, goal_obj,
            goals::{clear_queue_in, unit_set_goal_in, QueueEntry},
            pm,
            rust_goal::GoalAction,
            script,
        },
        world::game_hooks::WorldStore,
    };
    const CLASS: ClassId = ClassId::new(19);
    fn configure(w: &mut World) {
        let mut script = Box::<script::Script>::default();
        let action = script::action_id(b"UnloadTransport");
        script.actions.insert(action, Box::new(script::Action::new(action)));
        script::link(&mut script);
        let installed = script.install(w, b"transport");
        let carrier = w.unit_classes_mut().get_mut(CLASS).unwrap();
        carrier.fields.category = EEUnitCategory::kUnitCategoryLandTransport;
        carrier.fields.unload_range = 3.5;
        carrier.fields.domains = Domains::LAND;
        carrier.links.ai_script = Some(installed);
        carrier.links.physics_model = Some(pm::Kind::Land);
    }
    let (mut world, [carrier, _, _]) = loaded_fortress();
    configure(&mut world);
    // Only the issuing session has a map. A new tile search during
    // restore would leave the two staging points at their zero defaults.
    world.set_standalone_rate(2, 1.);
    let mut map = Box::new(ee_sim::world::Map::new(1.));
    map.rts.size = 32;
    map.reserve_tiles(2);
    map.reset_grid(32 * 32);
    for (x, y) in [(14, 23), (17, 24)] {
        let (tile, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(x, y, Some(tile));
    }
    world.install_map(map);
    let mut terrain = ee_sim::astar::cm::EeAStarCmRecord::new();
    terrain.width = 32;
    terrain.height = 32;
    terrain.continent_ids = Some(vec![1; 32 * 32].into());
    ee_sim::astar::pm::install_standalone(&mut world, terrain);
    let row = world.units_mut().get_mut(carrier).unwrap();
    grow_unit_goal_queues(row, 1);
    let handle = row.key().unwrap();
    let id = SavedUnitId::new(row.rts.unit_id);
    let source = WorldStore::new(world);
    let goal = source.update(|sim_world| goal_calls::unload_in(&source, true, handle, [17, 24], sim_world));
    source.update(|sim_world| {
        unit_set_goal_in(&source, handle, QueueEntry { goal: Some(goal), index: 0 }, false, sim_world)
    });
    let expected = source.update(|sim_world| {
        goal_obj::invoke_in(&source, goal, GoalAction::Checksum, ee_sim::units::rust_goal::GoalArgs::None, sim_world)
    });
    let bytes = source.update(|w| {
        let command = script::class_action(w, w.class(CLASS).unwrap(), script::action_id(b"UnloadTransport"));
        let cx = &mut w.units_mut().get_mut(carrier).unwrap().complex;
        cx.command = Some(command.unwrap());
        assert_eq!(w.units().holders(carrier), Some(4));
        UnitArchive::capture(w).unwrap().encode().unwrap()
    });
    // On connected land the carrier and first passenger use the same tile.
    let pattern = [id.raw(), 17, 24, 17, 24, 17, 24, 12.25f32.to_bits()].map(u32::to_le_bytes).concat();
    let at = bytes.windows(pattern.len()).position(|window| window == pattern).unwrap();
    let mut invalid = bytes.clone();
    invalid[at..at + 4].copy_from_slice(&saved().raw().to_le_bytes());
    assert_eq!(UnitArchive::decode(&invalid).unwrap_err(), "invalid unload order");
    let mut invalid = bytes.clone();
    invalid[at + 28..at + 32].copy_from_slice(&f32::NAN.to_le_bytes());
    assert_eq!(UnitArchive::decode(&invalid).unwrap_err(), "invalid unload order");

    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    boarding_content(&mut dest, false);
    configure(&mut dest);
    archive.install(&mut dest).unwrap();
    let key = dest.units().id_by_saved(id).unwrap();
    let installed = dest.units().key_of(key).unwrap();
    assert_ne!(installed, handle);
    for _ in 0..2 {
        archive.restore(&mut dest).unwrap();
        let cx = &dest.units().get(key).unwrap().complex;
        assert_eq!(script::registered_command(&dest, cx.command), Some(script::action_id(b"UnloadTransport")));
        assert_eq!(dest.units().holders(key), Some(4));
        assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    }
    let resumed = dest.units().get(key).unwrap().complex.goal_state.unwrap();
    let store = WorldStore::new(dest);
    let transport = store.inspect(|w| ee_sim::units::unload::transport_in(w, resumed));
    assert_eq!(transport, (Some(installed), [17, 24]));
    assert_eq!(
        store.update(|sim_world| goal_obj::invoke_in(
            &store,
            resumed,
            GoalAction::Checksum,
            ee_sim::units::rust_goal::GoalArgs::None,
            sim_world
        )),
        expected
    );
    store.update(|sim_world| clear_queue_in(&store, installed, 0, sim_world));
    store.inspect(|w| {
        assert!(w.goals().is_empty());
        assert_eq!(w.units().holders(key), Some(3));
        assert_eq!(w.units().get(key).unwrap().complex.cargo.len(), 2);
    });
}

#[test]
fn loaded_transport_can_move_and_release_its_own_passengers_after_riding_another() {
    use ee_sim::{
        units::{
            cu_body::game::Game,
            cu_cargo::{load_cargo, release_cargo},
            u12a_small::set_location_xy,
        },
        world::game_hooks::WorldStore,
    };
    fn configure(w: &mut World) {
        use ee_sim::{unit_ids::EEUnitCategory, units::pm};
        w.initialize_player_groups(owner());
        let transport = w.unit_classes_mut().get_mut(ClassId::new(19)).unwrap();
        transport.fields.weight = 2;
        transport.fields.is_inactive = false;
        transport.fields.category = EEUnitCategory::kUnitCategoryLandTransport;
        transport.fields.domains = Domains::LAND;
        transport.links.physics_model = Some(pm::Kind::Land);
    }
    use ee_sim::units::player::{refs_of, with_ref};
    let mut world = prepared_after(0);
    boarding_content(&mut world, false);
    configure(&mut world);
    let tree = world.tech_mut().new_tree();
    let player = world.player_mut(owner()).unwrap();
    player.objects.technologies = Some(tree);
    player.lists.get_or_insert_with(Default::default);
    let epoch = world.tech_mut().prepare_epoch(tree, 0);
    let citizen = world.tech_mut().prepare_node(epoch);
    world.tech_mut().node_data_mut(citizen).unwrap().fields.id = known::tech::CITIZEN;
    world.tech_mut().index_database_node(epoch, 0, citizen);
    let inner_id = SavedUnitId::from_parts(owner(), 8);
    let outer_id = SavedUnitId::from_parts(owner(), 9);
    let source = WorldStore::new(world);
    let refs = refs_of(&source, source.inspect(|w| w.player_key(owner()))).unwrap();
    let [carrier, rider, passenger, other] =
        [outer_id, inner_id, saved(), SavedUnitId::from_parts(owner(), 7)].map(|id| {
            let (key, handle) = source.update(|world| {
                let mut unit = Box::new(Unit::new(true));
                unit.rts.player = Some(owner());
                unit.rts.unit_id = id.raw();
                unit.rts.object_kind = ObjectKind::ComplexUnit;
                unit.rts.is_valid = true;
                unit.rts.tile_xy = Some([14, 23]);
                let transport = id == outer_id || id == inner_id;
                unit.unit.unit_class = Some(ClassId::new(if transport { 19 } else { 18 }));
                unit.unit.hit_points = 100;
                unit.complex.cargo_room = if transport { 8 } else { 0 };
                let (key, h) = world.units_mut().insert(unit, false);
                world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
                (key, h)
            });
            with_ref(&refs, |p| source.update(|sim_world| p.add_unit(&source, handle, true, sim_world)));
            source.update(|w| {
                w.units_mut().release_holder(key).unwrap();
            });
            handle
        });
    source.update(|sim_world| ee_sim::app::active::update_active_units(&source, sim_world));
    let mut game = Game::for_owner(&source);
    for (a, b) in [(rider, other), (rider, passenger), (carrier, rider)] {
        assert_eq!(source.update(|sim_world| load_cargo(&mut game, Some(a), Some(b), false, false, sim_world)), 0);
    }
    source.update(|sim_world| ee_sim::app::active::update_active_units(&source, sim_world));
    let bytes = source.inspect(|w| UnitArchive::capture(w).unwrap().encode().unwrap());
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    boarding_content(&mut dest, false);
    configure(&mut dest);
    archive.install(&mut dest).unwrap();
    archive.restore(&mut dest).unwrap();
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    let [outer, inner, first] = [outer_id, inner_id, saved()].map(|id| dest.units().id_by_saved(id).unwrap());
    let [a, b, c] = [outer, inner, first].map(|id| dest.units().key_of(id).unwrap());
    assert_ne!(b, rider);
    assert_eq!(dest.units().holders(outer), Some(4));
    assert_eq!(dest.units().holders(inner), Some(5));
    let store = WorldStore::new(dest);
    let mut game = Game::for_owner(&store);
    store.update(|sim_world| set_location_xy(&mut game, Some(a), 16., 25., true, sim_world));
    store.inspect(|w| {
        let moved = w.units().get(outer).unwrap();
        assert_eq!(moved.rts.tile_xy, Some([16, 25]));
        assert_eq!(moved.complex.cargo, [Some(inner)]);
        assert_eq!(w.units().get(inner).unwrap().complex.container, Some(outer));
        assert_eq!(w.units().get(first).unwrap().complex.container, Some(inner));
    });
    store.update(|sim_world| release_cargo(&mut game, Some(a), Some(b), sim_world));
    store.update(|sim_world| set_location_xy(&mut game, Some(b), 17., 25., true, sim_world));
    store.inspect(|w| {
        assert_eq!(w.units().holders(outer), Some(3));
        assert_eq!(w.units().get(outer).unwrap().complex.cargo_room, 8);
        assert_eq!(w.units().holders(inner), Some(3));
        let unit = w.units().get(inner).unwrap();
        assert_eq!(unit.rts.tile_xy, Some([17, 25]));
        assert_eq!(unit.complex.container, None);
        assert_eq!(unit.complex.cargo[1], Some(first));
        assert_eq!(w.player(owner()).unwrap().lists.as_ref().unwrap().off_map.len(), 2);
    });
    store.update(|sim_world| release_cargo(&mut game, Some(b), Some(c), sim_world));
    store.inspect(|w| {
        assert_eq!(w.units().holders(inner), Some(2));
        assert_eq!(w.units().get(inner).unwrap().complex.cargo_room, 7);
        assert_eq!(w.units().get(first).unwrap().complex.container, None);
    });
}

#[test]
fn nested_transport_rejects_cycles_and_broken_links_before_any_restore() {
    let (mut world, [inner, first, second]) = loaded_fortress();
    let outer_id = SavedUnitId::from_parts(owner(), 9);
    let outer = append_boarding_unit(&mut world, inner, outer_id, ClassId::new(19));
    let hold = &mut world.units_mut().get_mut(outer).unwrap().complex;
    hold.cargo = vec![Some(inner)];
    hold.cargo_room = 7;
    world.unit_classes_mut().get_mut(ClassId::new(19)).unwrap().fields.weight = 1;
    world.units_mut().get_mut(inner).unwrap().complex.container = Some(outer);
    for id in [outer, inner] {
        world.units_mut().add_holder(id).unwrap();
    }
    let bytes = UnitArchive::capture(&world).unwrap().encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let [inside, passenger] = [inner, second].map(|id| world.units().get(id).unwrap().rts.unit_id);
    let manifest =
        [inside, 8, 6, 4, 2, 3, 2, passenger, 1, saved().raw(), 1, outer_id.raw(), 8, 7, 4, 0, 0, 1, inside, 1]
            .map(u32::to_le_bytes)
            .concat();
    let at = bytes.windows(manifest.len()).position(|window| window == manifest).unwrap();
    // Keep room and slot counts intact. A loop through both carriers, a
    // self-loop and a passenger claimed by both must all fail at decode.
    for (slot, id, error) in [
        (7, outer_id.raw(), "cyclic cargo links"),
        (18, outer_id.raw(), "cyclic cargo links"),
        (18, passenger, "invalid cargo passenger"),
        (18, SavedUnitId::from_parts(owner(), 99).raw(), "invalid cargo passenger"),
    ] {
        let mut invalid = bytes.clone();
        let start = at + slot * 4;
        invalid[start..start + 4].copy_from_slice(&id.to_le_bytes());
        assert_eq!(UnitArchive::decode(&invalid).unwrap_err(), error);
    }
    let keys = [outer, inner, first, second];
    let retains = keys.map(|id| world.units().holders(id));
    world.units_mut().get_mut(first).unwrap().unit.hit_points = 19;
    for (key, parent) in [(inner, outer), (first, inner)] {
        world.units_mut().get_mut(key).unwrap().complex.container = None;
        assert_eq!(archive.restore(&mut world), Err("inconsistent cargo links"));
        assert_eq!(world.units().get(first).unwrap().unit.hit_points, 19);
        assert_eq!(world.units().get(key).unwrap().complex.container, None);
        assert_eq!(keys.map(|id| world.units().holders(id)), retains);
        world.units_mut().get_mut(key).unwrap().complex.container = Some(parent);
    }
    archive.restore(&mut world).unwrap();
    assert_eq!(UnitArchive::capture(&world).unwrap().encode().unwrap(), bytes);
}

// Exercise the production decoder, including the three legacy variable
// words that precede the optional water state and bob phase.
fn check_ship_encoding(bytes: &[u8]) {
    let mut row = vec![0x83];
    for word in [7_i32, -3, 1] {
        row.extend_from_slice(&word.to_le_bytes());
    }
    let water = row.len();
    row.push(2);
    let phase = row.len();
    row.extend_from_slice(&(-0.625_f32).to_le_bytes());
    let at = bytes.windows(row.len()).position(|w| w == row).expect("ship movement row");
    for end in water..row.len() {
        assert!(UnitArchive::decode(&bytes[..at + end]).is_err());
    }
    for count in [4, 0x40, 0x84, 0xff] {
        let mut invalid = bytes.to_vec();
        invalid[at] = count;
        assert!(UnitArchive::decode(&invalid).is_err());
    }
    let mut invalid = bytes.to_vec();
    invalid[at + water] = 4;
    assert!(UnitArchive::decode(&invalid).is_err());
    for angle in [f32::NAN, f32::INFINITY, 100.] {
        let mut invalid = bytes.to_vec();
        invalid[at + phase..at + row.len()].copy_from_slice(&angle.to_le_bytes());
        assert!(UnitArchive::decode(&invalid).is_err());
    }
}

#[test]
fn surface_ship_rebinds_movement_and_keeps_water_state_and_bob_phase() {
    use ee_sim::{
        ids::TilePos,
        unit_ids::EEUnitCategory,
        units::{placement::link_in, pm, script, uu_ffi::can_stand_on_in},
    };
    let configure = |world: &mut World| {
        world.set_standalone_rate(2, 1.);
        let mut map = Box::new(ee_sim::world::Map::new(1.));
        map.rts.size = 8;
        map.reserve_tiles(3);
        map.reset_grid(64);
        map.init_unit_regions(2, 4);
        for x in 2..=4 {
            let (slot, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, 3, Some(slot));
            let tile = map.tile_mut(x as i64, 3).unwrap();
            tile.set_terrain_type(TerrainType::DEEP_WATER);
            tile.set_ai_value(x as i8 - 3);
        }
        world.install_map(map);
        worker_content(world, true);
        let class = world.unit_classes_mut().get_mut(ClassId::new(18)).unwrap();
        class.fields.category = EEUnitCategory::kUnitCategoryNaval;
        class.fields.domains = Domains::SEA;
        class.fields.terrain_types[1] = true;
        class.links.physics_model = Some(pm::Kind::Naval);
    };
    for initialized in [false, true] {
        let (mut source, key) = issued_route();
        configure(&mut source);
        let action = script::action_id(b"Advance");
        let command = script::class_action(&source, source.class(ClassId::new(18)).unwrap(), action);
        let unit = source.units_mut().get_mut(key).unwrap();
        let original = unit.key().unwrap();
        unit.rts.tile = Some(TilePos::new(3, 3));
        unit.rts.tile_xy = Some([3, 3]);
        unit.rts.tile_node = Some(key);
        unit.tile_node = Some(Default::default());
        link_in(&mut source, original, ee_sim::world::unit::Before::Head);
        source.units_mut().add_holder(key);
        let map = source.map_mut().unwrap();
        map.tile_mut(3, 3).unwrap().add_unit_raw(original);
        map.unit_regions_mut().unwrap().add(0, 0, Some(original));
        let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
        cx.command = command;
        cx.current_physics_action = 3;
        cx.velocity = 0.75;
        cx.unit_variables = vec![7, -3, 1];
        cx.water_state = 2;
        cx.f220 = -0.625;
        if initialized {
            cx.growth = 1.;
            cx.exiting_unit_id = -1;
            cx.color = ee_base::math::types::GeColor { red: 1., green: 1., blue: 1. };
        }
        let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
        check_ship_encoding(&bytes);
        let archive = UnitArchive::decode(&bytes).unwrap();
        let mut target = prepared();
        configure(&mut target);
        archive.install(&mut target).unwrap();
        let ship = target.units().get_by_saved(saved()).unwrap();
        assert_eq!(ship.complex.f220, -0.625);
        assert_eq!(ship.complex.water_state, 2);
        assert_eq!(ship.complex.exiting_unit_id == -1, initialized);
        assert_eq!(ship.complex.velocity, 0.75);
        assert_eq!(ship.complex.unit_variables, [7, -3, 1]);
        assert_eq!(script::registered_command(&target, ship.complex.command), Some(action));
        assert_ne!(ship.complex.command, command);
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
        let rebound = ship.key().unwrap();
        assert_ne!(original, rebound);
        let map = target.map().unwrap();
        assert_eq!(map.tile(3, 3).unwrap().units(), vec![rebound]);
        assert_eq!(map.unit_regions_ref().unwrap().region(0, 0).unwrap(), &[Some(rebound)]);
        // Water state 2 admits the positive flag and forbids the negative one.
        let store = ee_sim::world::game_hooks::WorldStore::new(target);
        assert!(!store.inspect(|sim_world| can_stand_on_in(&store, [2, 3], Some(rebound), sim_world)));
        assert!(store.inspect(|sim_world| can_stand_on_in(&store, [4, 3], Some(rebound), sim_world)));
        source.units_mut().get_mut(key).unwrap().complex.water_state = 7;
        assert!(UnitArchive::capture(&source).is_err());
        let mut wrong = prepared();
        configure(&mut wrong);
        wrong.unit_classes_mut().get_mut(ClassId::new(18)).unwrap().links.physics_model = Some(pm::Kind::Land);
        assert!(archive.install(&mut wrong).is_err());
        assert!(wrong.units().get_by_saved(saved()).is_none());
    }
}

#[test]
fn resource_actions_resume_the_exact_decay_interval_on_the_destination_script() {
    use ee_sim::units::{script, step::resources_rot};
    for (name, time) in [(b"ResourcesRotting".as_slice(), 4000), (b"ResourcesDepleting", 0)] {
        let (mut source, key) = actor();
        worker_content(&mut source, true);
        let action = script::action_id(name);
        let handle = script::class_action(&source, source.class(ClassId::new(18)).unwrap(), action);
        let unit = source.units_mut().get_mut(key).unwrap();
        unit.complex.command = handle;
        unit.complex.rotting_away_time = time;
        unit.unit.resource_amount = 17;
        let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
        let mut target = prepared();
        worker_content(&mut target, true);
        UnitArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
        let peer = target.units().get_by_saved(saved()).unwrap();
        assert_eq!(script::registered_command(&target, peer.complex.command), Some(action));
        assert_ne!(peer.complex.command, handle);
        assert_eq!(peer.complex.rotting_away_time, time);
        if time == 4000 {
            assert_eq!(resources_rot(time.into(), peer.unit.resource_amount.into(), 1), (1, Some(16)));
        }
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
        source.units_mut().get_mut(key).unwrap().complex.rotting_away_time = time + 1;
        assert!(UnitArchive::capture(&source).is_err());
    }
}

#[test]
fn special_attack_survives_independently_of_group_and_disable_reason() {
    use ee_sim::ids::CalamityId;

    for reason in [None, Some(CalamityId::new(u16::MAX))] {
        let (mut source, key) = actor();
        let write = |world: &World| UnitArchive::capture(world).unwrap().encode().unwrap();
        let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
        cx.disabled_reason = reason;
        cx.is_disabled = reason.is_some();
        // Keep a status record even with both options clear.
        cx.experience = 7;
        let before = write(&source);
        source.units_mut().get_mut(key).unwrap().complex.is_special_attack = true;
        let bytes = write(&source);
        assert_eq!(before.len(), bytes.len());
        let changes: Vec<_> = bytes
            .iter()
            .zip(&before)
            .enumerate()
            .filter_map(|(i, (new, old))| (new != old).then_some((i, new ^ old)))
            .collect();
        assert_eq!(changes.len(), 1);
        let (offset, bit) = changes[0];
        assert_eq!(bit, 0x80);
        let mut bad = bytes.clone();
        bad[offset] |= 0x40;
        assert!(UnitArchive::decode(&bad).is_err());

        let mut dest = prepared();
        UnitArchive::decode(&bytes).unwrap().install(&mut dest).unwrap();
        let restored = &dest.units().get_by_saved(saved()).unwrap().complex;
        assert!(restored.is_special_attack);
        assert_eq!(restored.disabled_reason, reason);
        assert_eq!(write(&dest), bytes);
        UnitArchive::decode(&before).unwrap().restore(&mut dest).unwrap();
        assert!(!dest.units().get_by_saved(saved()).unwrap().complex.is_special_attack);
        assert_eq!(write(&dest), before);
    }
}

#[test]
fn portable_units_keep_grazing_deadlines_growth_and_motion_bits() {
    for initialized in [false, true] {
        for growth in [0_f32, -0., 0.625, 1.] {
            let (mut source, key) = actor();
            if initialized {
                worker_content(&mut source, true);
            }
            let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
            if initialized {
                cx.heal_effect.value = u32::MAX;
                cx.exiting_unit_id = -1;
                cx.color = ee_base::math::types::GeColor { red: 1., green: 1., blue: 1. };
            }
            cx.graze_time = u32::MAX;
            cx.grow_time = 1 << 31;
            cx.growth = growth;
            cx.f21c = -0.;
            cx.f24c = 2.25;
            cx.launch_yaw = -0.;
            cx.opacity = 0.75;
            cx.is_regrowing = true;
            let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
            let mut dest = prepared();
            if initialized {
                worker_content(&mut dest, true);
            }
            UnitArchive::decode(&bytes).unwrap().install(&mut dest).unwrap();
            let restored = &dest.units().get_by_saved(saved()).unwrap().complex;
            assert_eq!((restored.graze_time, restored.grow_time), (u32::MAX, 1 << 31));
            assert_eq!(restored.growth.to_bits(), growth.to_bits());
            assert_eq!(restored.f21c.to_bits(), (-0_f32).to_bits());
            assert_eq!(restored.f24c, 2.25);
            assert_eq!(restored.launch_yaw.to_bits(), (-0_f32).to_bits());
            assert_eq!(restored.opacity, 0.75);
            assert!(restored.is_regrowing);
            let mut corrupt = bytes.clone();
            let end = corrupt.len();
            corrupt[end - 4..].copy_from_slice(&f32::INFINITY.to_le_bytes());
            assert!(UnitArchive::decode(&corrupt).is_err());
            assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
        }
    }
}

#[test]
fn worker_restores_ordered_detour_tiles_and_ignored_target_history_without_live_links() {
    use ee_sim::world::unit_fields::{EeUnitsIgnoredTarget, EeUnitsTilePoint};
    let (mut source, key) = actor();
    worker_content(&mut source, true);
    let pristine = UnitArchive::capture(&source).unwrap();
    let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
    let tiles = [(8, 9), (7, 10), (8, 9)].map(|(m_x, m_y)| EeUnitsTilePoint { x: m_x, y: m_y });
    let ignored = [(51, 13), (42, u32::MAX)].map(|(id, time)| EeUnitsIgnoredTarget {
        tile_x: 7,
        tile_y: 8,
        from_x: 4,
        from_y: 2,
        unit_id: id,
        time,
    });
    cx.bounded_path_tiles.extend(tiles);
    cx.ignored_targets.extend(ignored);
    cx.is_path_done = false;
    cx.num_path_requests = 1;
    assert_eq!(UnitArchive::capture(&source).unwrap_err(), "unfinished worker path request");
    source.units_mut().get_mut(key).unwrap().complex.num_path_requests = 0;
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    worker_content(&mut dest, true);
    archive.install(&mut dest).unwrap();
    let read = |w: &World| {
        let cx = &w.units().get_by_saved(saved()).unwrap().complex;
        (cx.bounded_path_tiles.clone(), cx.ignored_targets.clone())
    };
    assert_eq!(read(&dest), (tiles.to_vec(), ignored.to_vec()));
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    pristine.restore(&mut dest).unwrap();
    assert_eq!(read(&dest), (vec![], vec![]));
    archive.restore(&mut dest).unwrap();
    assert_eq!(read(&dest), (tiles.to_vec(), ignored.to_vec()));
}

#[test]
fn turret_angles_follow_installed_mounts_and_keep_the_native_file_count() {
    use ee_sim::{
        geom::{
            graphic::TurretLayout,
            graphic_store::{GraphicDefinition, GraphicTable},
            model_info::ModelInfo,
        },
        ids::StatsHandle,
        world::UnitClassUpgrade,
    };
    fn equip(world: &mut World, mounts: usize) -> StatsHandle {
        let mut model = ModelInfo::default();
        for _ in 0..mounts {
            let mut part = ModelInfo::default();
            part.name.extend_from_slice(b"turret_base");
            model.sub_models.push(Some(part.into()));
        }
        let mut table = GraphicTable::default();
        let graphic = GraphicDefinition::default();
        let handle = table.push_with_layout(graphic, TurretLayout::from_model(&model));
        world.install_graphics(table);
        worker_content(world, true);
        let mut stats = UnitClassUpgrade::new(Some(ClassId::new(18)));
        stats.links.model = handle;
        stats.fields.max_hit_points = 100;
        let stats = world.register_upgrade(stats);
        let upgrades = &mut world.player_mut(owner()).unwrap().objects.upgrades;
        upgrades.resize(19, None);
        upgrades[18] = Some(stats);
        stats
    }
    let mut source = prepared_after(0);
    let stats = equip(&mut source, 2);
    let key = add_actor(&mut source);
    let unit = source.units_mut().get_mut(key).unwrap();
    unit.unit.stats = Some(stats);
    unit.complex.num_turret_angles = 1;
    unit.complex.weapon_tag_point = 3;
    unit.complex.is_firing_high = true;
    unit.complex.turret_angles = vec![0.125, -0.0];
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    equip(&mut dest, 1);
    assert_eq!(archive.install(&mut dest).unwrap_err(), "turret mount mismatch");
    assert!(dest.units().get_by_saved(saved()).is_none());
    let mut dest = prepared();
    equip(&mut dest, 2);
    archive.install(&mut dest).unwrap();
    let cx = &dest.units().get_by_saved(saved()).unwrap().complex;
    assert_eq!(cx.num_turret_angles, 1);
    assert_eq!(cx.weapon_tag_point, 3);
    assert!(cx.is_firing_high);
    assert_eq!(cx.turret_angles, [0.125, -0.0]);
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    source.units_mut().get_mut(key).unwrap().complex.turret_angles[0] = f32::NAN;
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn prior_attack_count_survives_queue_rebinding_without_a_phantom_holder() {
    let source = attack_order(|_| {});
    let bytes = source.update(|world| {
        let key = world.units().id_by_saved(victim_id()).unwrap();
        world.units_mut().get_mut(key).unwrap().complex.num_attackers = 7;
        UnitArchive::capture(world).unwrap().encode().unwrap()
    });
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = prepared();
    add_enemy_seat(&mut dest);
    archive.install(&mut dest).unwrap();
    let key = dest.units().id_by_saved(victim_id()).unwrap();
    let holds = dest.units().holders(key);
    for _ in 0..2 {
        archive.restore(&mut dest).unwrap();
        assert_eq!(dest.units().get(key).unwrap().complex.num_attackers, 7);
        assert_eq!(dest.units().holders(key), holds);
        assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    }
}
