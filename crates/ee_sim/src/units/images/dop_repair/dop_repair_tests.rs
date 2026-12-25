use super::*;
use crate::ids::AreaEffectId;
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;

const OLD: SaveVersion = SaveVersion { major: 0, minor: 0xd0 };
const NEW: SaveVersion = SaveVersion { major: 1, minor: 0 };

#[test]
fn classless_units_forget_links_orders_and_pending_cargo_but_keep_held_slots() {
    let mut w = crate::World::new();
    let (id, _) = w.units_mut().insert(Box::new(Unit::new(true)), false);
    let mut u = Unit::new(true);
    u.complex.owner = Some(id);
    u.complex.mine = Some(id);
    u.complex.held_units = vec![Some(id), None, Some(id)];
    u.complex.current_research = Some(TechnologyId::new(11));
    u.complex.build_queue.push(EeUnitsProductionEntry::default());
    u.pending_load_refs_mut().cargo.push(77);
    assert!(carries(&u, id, 77));
    assert!(!carries(&u, id, 88));
    UnitEdit::RestoreCargo(vec![Some(id)]).apply(&mut u);
    assert!(carries(&u, id, 88));
    UnitEdit::EraseHeld(1).apply(&mut u);
    assert_eq!(u.complex.held_units, [Some(id), Some(id)]);
    UnitEdit::ClearClassless.apply(&mut u);
    assert_eq!(u.complex.held_units, [None, None]);
    assert_eq!(u.complex.current_research, None);
    assert!(u.complex.owner.is_none() && u.complex.mine.is_none());
    assert!(u.complex.build_queue.is_empty());
    assert!(!carries(&u, id, 77));
}

#[test]
fn turret_storage_follows_the_model_preserving_only_serialized_angles() {
    let mut u = Unit::new(true);
    u.complex.num_turret_angles = 1;
    u.complex.turret_angles = vec![1., 2.];
    UnitEdit::ResizeTurrets(3).apply(&mut u);
    assert_eq!(u.complex.turret_angles, [1., 0., 0.]);
    assert_eq!(u.complex.num_turret_angles, 1);
    u.complex.num_turret_angles = 3;
    UnitEdit::ResizeTurrets(1).apply(&mut u);
    assert_eq!(u.complex.turret_angles, [1.]);
}

#[test]
fn old_saves_drop_harass_and_prefer_class_behavior_to_default() {
    let id = BehaviorId::from_index;
    for index in [3, 4] {
        assert_eq!(behavior(OLD, index, None, None, id), id(5));
        assert_eq!(behavior(OLD, index, None, id(1), id), id(1));
        assert_eq!(behavior(NEW, index, None, id(1), id), id(index as usize));
    }
    assert_eq!(behavior(NEW, 99, id(7), id(1), id), id(7));
    assert_eq!(behavior(NEW, 99, id(8), id(1), id), id(1));
}

#[test]
fn repair_restores_live_built_wonders_and_starts_timers_only_for_old_saves() {
    let wonder = Some(EETechKind::kTechKindWonder);
    assert_eq!(wonder_timer(OLD, wonder, 1, true), Some(false));
    assert_eq!(wonder_timer(SaveVersion { major: 0, minor: 0xe2 }, wonder, 1, true), Some(true));
    assert_eq!(wonder_timer(NEW, wonder, 1, true), Some(true));
    assert_eq!(wonder_timer(NEW, wonder, 0, true), None);
    assert_eq!(wonder_timer(NEW, wonder, 1, false), None);
    assert_eq!(wonder_timer(NEW, None, 1, true), None);
}

#[test]
fn queue_keeps_flags_and_duplicates_across_nested_repairs() {
    let entry = |tech, flag| EeUnitsProductionEntry { technology: tech, flag };
    let queue = vec![
        entry(TechnologyId::new(1), -1),
        entry(TechnologyId::new(3), 3),
        entry(TechnologyId::new(200000), 5),
        entry(TechnologyId::new(-1), 6),
        entry(TechnologyId::new(2), 7),
        entry(TechnologyId::new(1), 9),
    ];
    let mut checked = Vec::new();
    let queue = repair_build_queue(queue, |id| {
        checked.push(id);
        if id == TechnologyId::new(2) {
            let nested =
                repair_build_queue(vec![entry(TechnologyId::new(2), 42), entry(TechnologyId::new(1), 13)], |inner| {
                    inner == TechnologyId::new(2)
                });
            assert_eq!(nested, [entry(TechnologyId::new(2), 42)]);
        }
        [1, 2].contains(&id.raw())
    });
    assert_eq!(checked, [1, 3, -1, 2, 1].map(TechnologyId::new));
    assert_eq!(
        queue,
        [entry(TechnologyId::new(1), -1), entry(TechnologyId::new(2), 7), entry(TechnologyId::new(1), 9)]
    );
}

#[test]
fn repair_links_before_the_next_callback_and_keep_a_previous_failure() {
    use crate::units::{goals::EeUnitsGoalQueue, rust_goal::Held, unload};
    use crate::world::GoalKind;
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let patrol = world.goals_mut().alloc(EEUnitGoalKind::kGoalPatrol, false, 0);
    let unload = world.goals_mut().alloc(EEUnitGoalKind::kGoalUnloadTransport, false, 0);
    let gather = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    let order = unload::Unload { transport: Held::Saved(11), destination: (7, 4), ..unload::EMPTY };
    world.goals_mut().set_kind_state(unload, GoalKind::Unload(order));
    let mut ship = Box::new(Unit::new(true));
    ship.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    ship.push_owned_goal_queue(Box::new(EeUnitsGoalQueue {
        goals: vec![Some(patrol), Some(unload), Some(gather)],
        ..Default::default()
    }));
    let (key, unit) = world.units_mut().insert(ship, true);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    world.unit_ids.register(11, unit);
    let holders = world.units().holders(key).unwrap();
    let mut walk = GoalRepairs::new(OLD, RepairPhase::Classless);
    assert!(matches!((&mut walk, Returned::Start).apply(&mut world,unit), GoalWork::Repair(g,_) if g==Some(gather)));
    assert_eq!((walk.index, walk.failed, walk.status), (2, true, 0));
    let Some(GoalKind::Unload(order)) = world.goals().kind_state(unload) else { panic!("unload lost") };
    assert_eq!((order.transport, order.first, order.unload), (Held::of(Some(unit)), (7, 4), (7, 4)));
    assert_eq!(world.units().holders(key), Some(holders + 1));
    world.units_mut().get_mut(key).unwrap().drain_owned_goal_queues();
    let next = (&mut walk, Returned::Goal { goal: Some(gather), status: 0 }).apply(&mut world, unit);
    assert!(matches!(next, GoalWork::Clear(0)));
    assert_eq!(world.units().holders(key), Some(holders + 1));
}

#[test]
fn repair_reads_new_goals_after_callbacks_and_clears_only_failing_queues() {
    use crate::units::goals::EeUnitsGoalQueue;
    use crate::world::GoalKind;
    let mut world = crate::World::new();
    let patrol = world.goals_mut().alloc(Goal::kGoalPatrol, false, 0);
    let build = world.goals_mut().alloc(Goal::kGoalBuildRepair, false, 0);
    world.goals_mut().set_kind_state(build, GoalKind::Build(crate::units::build::Build::empty()));
    let location = world.goals_mut().alloc(Goal::kGoalLocation, false, 0);
    world.goals_mut().set_kind_state(
        location,
        GoalKind::Location(crate::units::location::EeUnitsLocationGoal { auto_waypoint: true, ..Default::default() }),
    );
    let mut u = Box::new(Unit::new(true));
    u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    u.unit.unit_class = Some(crate::ids::ClassId::new(1));
    u.complex.current_research = Some(TechnologyId::new(37));
    u.pending_load_refs_mut().patrol_group = u32::MAX;
    for goals in [vec![Some(patrol)], vec![Some(build), Some(location)]] {
        u.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { goals, ..Default::default() }));
    }
    let (key, unit) = world.units_mut().insert(u, true);
    let mut walk = GoalRepairs::new(OLD, RepairPhase::Goals);
    let GoalWork::Repair(goal, _call) = (&mut walk, Returned::Start).apply(&mut world, unit) else {
        panic!("missing patrol");
    };
    assert_eq!(goal, Some(patrol));
    world.units_mut().get_mut(key).unwrap().owned_goal_queue_mut(0).unwrap().goals.push(Some(build));
    let next = (&mut walk, Returned::Goal { goal, status: 3 }).apply(&mut world, unit);
    assert!(matches!(next, GoalWork::Repair(g, _) if g == Some(build)));
    let clear = (&mut walk, Returned::Goal { goal: Some(build), status: 0 }).apply(&mut world, unit);
    assert!(matches!(clear, GoalWork::Clear(0)));
    let tech = crate::units::build::technology_in(&world, build);
    let u = world.units_mut().get_mut(key).unwrap();
    assert_eq!(u.complex.current_research, tech);
    u.owned_goal_queue_mut(0).unwrap().goals.clear();
    assert!(matches!((&mut walk, Returned::Cleared(0)).apply(&mut world, unit), GoalWork::Idle));
    assert_eq!(EEUnitActionID::kActionIdle, EEUnitActionID::kActionIdle);
    let next = (&mut walk, Returned::Idled).apply(&mut world, unit);
    assert!(matches!(next, GoalWork::Repair(g, _) if g == Some(build)));
    let u = world.units_mut().get_mut(key).unwrap();
    assert_eq!(u.complex.current_physics_action, PHYSICS_ACTION_REPAIRED);
    u.complex.current_research = None;
    let next = (&mut walk, Returned::Goal { goal: Some(build), status: 0 }).apply(&mut world, unit);
    assert!(matches!(next, GoalWork::Repair(g, _) if g == Some(location)));
    let done = (&mut walk, Returned::Goal { goal: Some(location), status: 0 }).apply(&mut world, unit);
    assert!(matches!(
        done,
        GoalWork::Ready { missing_transport: false, references: std::ops::ControlFlow::Continue(false) }
    ));
    assert_eq!((walk.status, walk.auto), (0, true));
    let u = world.units().get(key).unwrap();
    assert_eq!(u.owned_goal_queue(0).unwrap().len(), 0);
    assert_eq!(u.owned_goal_queue(1).unwrap().len(), 2);
}

#[test]
fn classless_repairs_do_not_idle_or_repatrol_and_only_restore_attackers_in_old_saves() {
    use crate::units::goals::EeUnitsGoalQueue;
    for version in [OLD, NEW] {
        let mut world = crate::World::new();
        let attack = world.goals_mut().alloc(Goal::kGoalAttackUnit, false, 0);
        let patrol = world.goals_mut().alloc(Goal::kGoalPatrol, false, 0);
        let mut u = Box::new(Unit::new(true));
        u.push_owned_goal_queue(Box::new(EeUnitsGoalQueue {
            goals: vec![Some(attack), Some(patrol)],
            ..Default::default()
        }));
        let (key, unit) = world.units_mut().insert(u, true);
        let mut walk = GoalRepairs::new(version, RepairPhase::Classless);
        let first = (&mut walk, Returned::Start).apply(&mut world, unit);
        assert!(matches!(first, GoalWork::Repair(g, _) if g == Some(attack)));
        let next = (&mut walk, Returned::Goal { goal: Some(attack), status: 0 }).apply(&mut world, unit);
        assert!(matches!(next, GoalWork::Repair(g, _) if g == Some(patrol)));
        let restored = matches!(world.goals().kind_state(attack), Some(crate::world::GoalKind::AttackUnit(a)) if a.attacker == Some(unit));
        assert_eq!(restored, version.major == 0);
        // Even if the callback removes the entire queue, report its failure.
        world.units_mut().get_mut(key).unwrap().drain_owned_goal_queues();
        let clear = (&mut walk, Returned::Goal { goal: Some(patrol), status: 3 }).apply(&mut world, unit);
        assert!(matches!(clear, GoalWork::Clear(0)));
        assert!(matches!((&mut walk, Returned::Cleared(0)).apply(&mut world, unit), GoalWork::Classless));
        assert_eq!((walk.status, walk.auto), (3, false));
    }
}

#[test]
fn only_trailing_auto_waypoints_are_popped() {
    use crate::units::goals::EeUnitsGoalQueue;
    use crate::world::GoalKind;
    let mut world = crate::World::new();
    let goals: Vec<_> = [true, false, true, true]
        .into_iter()
        .map(|auto_waypoint| {
            let goal = world.goals_mut().alloc(Goal::kGoalLocation, false, 0);
            world.goals_mut().set_kind_state(
                goal,
                GoalKind::Location(crate::units::location::EeUnitsLocationGoal { auto_waypoint, ..Default::default() }),
            );
            Some(goal)
        })
        .collect();
    let mut record = Box::new(Unit::new(true));
    record.unit.hit_points = 1;
    record.complex.num_area_effects = 7;
    record.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { goals: goals.clone(), ..Default::default() }));
    let (id, unit) = world.units_mut().insert(record, false);
    let mut tail = RepairTail::begin(&mut world, unit, NEW);
    for expected in [goals[3], goals[2]] {
        assert!(matches!(tail.advance(&mut world, unit, NEW, true), Some(TailWork::Pop)));
        let record = world.units_mut().get_mut(id).unwrap();
        assert_eq!(record.complex.num_area_effects, 7);
        assert_eq!(record.complex.active_goal, goals[1]);
        assert_eq!(record.owned_goal_queue_mut(0).unwrap().goals.pop(), Some(expected));
    }
    assert!(tail.advance(&mut world, unit, NEW, true).is_none());
    assert_eq!(world.units().get(id).unwrap().owned_goal_queue(0).unwrap().goals, goals[..2]);
}

#[test]
fn repair_does_not_replace_the_expired_list_until_its_last_destructor_returns() {
    use crate::units::cu_world::EffectWork;
    let mut world = crate::World::new();
    let effect = world.area_effects.fixture_healing(1);
    let mut record = Box::new(Unit::new(true));
    record.unit.hit_points = 0;
    record.complex.num_area_effects = 4;
    record.complex.area_effects.items.push(effect);
    let (id, unit) = world.units_mut().insert(record, false);
    let mut tail = RepairTail::begin(&mut world, unit, NEW);
    let Some(TailWork::Effects(EffectWork::Release(links))) = tail.advance(&mut world, unit, NEW, false) else {
        panic!("final effect must release first")
    };
    assert_eq!(links.items, [effect]);
    assert_eq!(world.units().get(id).unwrap().complex.area_effects.items, [effect]);
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    (&session as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| links.release(&session, sim_world));
    let mut world = session.0.into_inner().unwrap();
    assert!(tail.advance(&mut world, unit, NEW, false).is_none());
    let complex = &world.units().get(id).unwrap().complex;
    assert!(complex.area_effects.is_empty());
    assert_eq!(complex.num_area_effects, 4);
}

#[test]
fn repaired_records_follow_the_post_callback_goal_generation() {
    use crate::units::dop_records::RecordUpdate;
    use crate::world::GoalKind;
    let mut world = crate::World::new();
    let (_, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let goal = world.goals_mut().alloc(Goal::kGoalAttackUnit, false, 0);
    let fix = Repaired { goal: Some(goal), version: OLD, classed: false, primary: true, success: true };
    assert!(!fix.apply(&mut world, unit));
    let Some(GoalKind::AttackUnit(attack)) = world.goals().kind_state(goal) else {
        panic!("missing restored attacker")
    };
    assert_eq!(attack.attacker, Some(unit));
    world.goals_mut().remove(goal);
    let next = world.goals_mut().alloc(Goal::kGoalLocation, false, 0);
    world.goals_mut().set_kind_state(
        next,
        GoalKind::Location(crate::units::location::EeUnitsLocationGoal { auto_waypoint: true, ..Default::default() }),
    );
    let fix = Repaired { classed: true, ..fix };
    assert!(!fix.apply(&mut world, unit));
    assert!(Repaired { goal: Some(next), ..fix }.apply(&mut world, unit));
}

#[test]
fn only_a_successful_primary_build_restores_current_research() {
    use crate::units::dop_records::RecordUpdate;
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    world.units_mut().get_mut(id).unwrap().complex.current_research = Some(TechnologyId::new(37));
    let goal = world.goals_mut().alloc(Goal::kGoalBuildRepair, false, 0);
    world.goals_mut().set_kind_state(goal, crate::world::GoalKind::Build(crate::units::build::Build::empty()));
    let restored = Repaired { goal: Some(goal), version: NEW, classed: true, primary: true, success: true };
    for skip in [
        Repaired { primary: false, ..restored },
        Repaired { success: false, ..restored },
        Repaired { classed: false, ..restored },
    ] {
        assert!(!skip.apply(&mut world, unit));
        assert_eq!(world.units().get(id).unwrap().complex.current_research, Some(TechnologyId::new(37)));
    }
    assert!(!restored.apply(&mut world, unit));
    assert_eq!(
        world.units().get(id).unwrap().complex.current_research,
        crate::units::build::technology_in(&world, goal)
    );
}

#[test]
fn roster_repair_prepares_one_complex_unit_then_follows_its_live_link() {
    use crate::units::player_body::{begin_repair, RepairCallback};

    let mut world = crate::World::new();
    let (head, first) = world.units_mut().insert(Box::new(Unit::new(false)), false);
    let mut complex = || {
        let mut u = Box::new(Unit::new(true));
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.complex.current_research = Some(TechnologyId::new(12));
        world.units_mut().insert(u, true)
    };
    let (saved, saved_handle) = complex();
    let (old, _) = complex();
    let (new, new_handle) = complex();
    world.units_mut().get_mut(head).unwrap().rts.next = Some(saved);
    world.units_mut().get_mut(saved).unwrap().rts.next = Some(old);
    let mut player = Box::new(crate::world::Player::new());
    player.objects.first_unit = Some(first);
    let player = world.register_unplaced_player(player);
    let mut repair = begin_repair(player, SaveVersion::new(1, 2));
    let RepairCallback::Unit(next) = repair.advance(&mut world) else { panic!("first complex unit") };
    assert_eq!(next.unit, saved_handle);
    assert_eq!((next.version.major, next.version.minor), (1, 2));
    assert!(matches!(next.phase, RepairPhase::Classless));
    assert_eq!(world.units().get(saved).unwrap().complex.current_research, None);

    world.units_mut().get_mut(saved).unwrap().rts.next = Some(new);
    let RepairCallback::Unit(next) = repair.advance(&mut world) else { panic!("replacement unit") };
    assert_eq!(next.unit, new_handle);
    assert_eq!(world.units().get(old).unwrap().complex.current_research, Some(TechnologyId::new(12)));
}

#[test]
fn pointer_repair_leaves_an_explicitly_empty_command_alone() {
    use crate::units::dop_records::RecordUpdate;
    let mut world = crate::World::new();
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.unit_class = Some(crate::ids::ClassId::new(1));
    unit.pending_load_refs_mut().no_command = true;
    let (_, handle) = world.units_mut().insert(unit, true);
    let repair = BeginRepair(SaveVersion::CURRENT).apply(&mut world, handle).unwrap();
    assert!(matches!(repair.phase, RepairPhase::Goals));
}

#[test]
fn idle_repair_checks_class_again_before_restoring_saved_links() {
    use crate::units::dop_records::RecordUpdate;
    let mut world = crate::World::new();
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.unit_class = Some(crate::ids::ClassId::new(1));
    unit.complex.current_research = Some(TechnologyId::new(12));
    let (id, handle) = world.units_mut().insert(unit, true);
    let repair = BeginRepair(SaveVersion::minor(123)).apply(&mut world, handle).unwrap();
    assert!(matches!(repair.phase, RepairPhase::StartIdle));
    assert_eq!(world.units().get(id).unwrap().complex.current_research, Some(TechnologyId::new(12)));
    world.units_mut().get_mut(id).unwrap().unit.unit_class = None;
    assert!(matches!(RestoreLinks.apply(&mut world, handle), RepairPhase::Classless));
    assert_eq!(world.units().get(id).unwrap().complex.current_research, None);
}

#[test]
fn native_effects_bind_in_slot_order_before_retiring_only_trailing_waypoints() {
    use crate::tech::area_effect::EeAreaEffectData;
    use crate::tech_consts::EEAreaEffectKind;
    use crate::units::{goals::EeUnitsGoalQueue, location::EeUnitsLocationGoal};
    use crate::world::GoalKind;
    use ee_data::tables::{EeDataGameVariantFields, SimulationData};

    let mut world = crate::World::new();
    let mut data = SimulationData::default();
    data.variants.push(EeDataGameVariantFields { morale_bonus: 3, ..Default::default() });
    world.install_data(data.into());
    world.area_templates.push(None);
    for kind in [EEAreaEffectKind::kAreaEffectHealing, EEAreaEffectKind::kAreaEffectMoraleFromBuildings] {
        let template = world.shared.areas.make_template(
            &EeAreaEffectData { id: kind as i32, kind: kind as i32, max_level: 5, ..Default::default() },
            None,
        );
        world.area_templates.push(template);
    }
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.area_effect_templates = [2, 0, -1, 1].map(AreaEffectId::new);
    let stats = world.register_upgrade(stats);
    let goals: Vec<_> = [true, false, true, true]
        .into_iter()
        .map(|auto_waypoint| {
            let goal = world.goals_mut().alloc(Goal::kGoalLocation, false, 0);
            world
                .goals_mut()
                .set_kind_state(goal, GoalKind::Location(EeUnitsLocationGoal { auto_waypoint, ..Default::default() }));
            Some(goal)
        })
        .collect();
    let mut record = Box::new(Unit::new(true));
    record.unit.stats = Some(stats);
    record.unit.hit_points = 1;
    record.complex.num_area_effects = 17;
    record.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { goals: goals.clone(), ..Default::default() }));
    let (id, unit) = world.units_mut().insert(record, true);
    let before = world.units().holders(id).unwrap();
    stage_effects(&mut world, unit, NEW, true).unwrap();
    let record = world.units().get(id).unwrap();
    assert_eq!(record.complex.num_area_effects, 17);
    assert_eq!(world.units().holders(id), Some(before + 2));
    let generated = record.complex.area_effects.items();
    assert_eq!(generated.len(), 2);
    let morale = world.area_effects.fields(generated[0]);
    assert_eq!((morale.kind, morale.max), (Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings), 8));
    assert_eq!(world.area_effects.fields(generated[1]).kind, Some(EEAreaEffectKind::kAreaEffectHealing));
    assert_eq!(record.owned_goal_queue(0).unwrap().goals, goals[..2]);
    assert_eq!(record.complex.active_goal, goals[1]);
    for (slot, goal) in goals.into_iter().enumerate() {
        assert_eq!(world.goals().get(goal).is_some(), slot < 2);
    }
}

#[test]
fn research_post_precedes_rereading_the_repaired_wonder() {
    let mut world = crate::World::new();
    let owner = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    let store = world.tech_mut();
    let tree = store.new_tree();
    let node = store.new_node(true);
    let data = store.new_data();
    store.tree_fields_mut(tree).epochs_mut().push(node);
    store.fields_mut(node).data = Some(data);
    let fields = &mut store.data_mut(data).unwrap().fields;
    fields.id = TechnologyId::new(0);
    fields.kind = EETechKind::kTechKindWonder as i32;
    player.objects.technologies = Some(tree);
    world.set_player(owner, player);
    let class = crate::ids::ClassId::new(1);
    let mut record = crate::world::UnitClass::new();
    record.fields.technology = Some(TechnologyId::new(0));
    world.unit_classes_mut().insert(class, record);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.player = Some(owner);
    unit.unit.unit_class = Some(class);
    unit.unit.hit_points = 1;
    unit.complex.is_built = true;
    unit.complex.current_research = Some(TechnologyId::new(42));
    let (key, handle) = world.units_mut().insert(unit, false);
    let post = research_post(&world, handle).unwrap();
    assert!(repair_wonder(&world, handle, NEW).is_some());
    post.post(&mut world);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.complex.current_research = None;
    unit.complex.is_built = false;
    assert!(research_post(&world, handle).is_none());
    assert!(repair_wonder(&world, handle, NEW).is_none());
}
