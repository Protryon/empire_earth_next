use super::*;

/// Goals as numbers: a clone is the goal + 100 (numbered in order), deletes and owners logged.
#[derive(Default)]
struct Fake {
    log: Vec<String>,
}

impl GoalWorld for Fake {
    fn clone_goal(&mut self, goal: Option<GoalId>, _sim_world: &mut crate::World) -> Option<GoalId> {
        self.log.push(format!("clone {goal}", goal = GoalId::tag(goal)));
        GoalId::tagged(GoalId::tag(goal) + 100)
    }
    fn set_owner(&mut self, goal: Option<GoalId>, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        let unit = UnitHandle::opt_u64(unit);
        self.log.push(format!("owner {goal} {unit}", goal = GoalId::tag(goal)));
    }
    fn delete(&mut self, goal: GoalId, _sim_world: &mut crate::World) {
        self.log.push(format!("delete {goal}", goal = GoalId::tag(goal)));
    }
}

#[test]
fn assigning_an_attack_goal_uses_the_queue_owner_without_changing_its_target() {
    use crate::world::GoalKind;
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.units_mut().get_mut(id).unwrap().push_owned_goal_queue(Box::new(queue(UnitHandle::fixture(77), &[])));
    let goals = world.goals_mut();
    goals.enable_fixture_orders();
    let goal = goals.alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    goals.set_kind_state(
        goal,
        GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
            target: Some(crate::ids::UnitHandle::fixture(99)),
            sidestep: 11,
            ..Default::default()
        }),
    );
    let insert = |index, insertion| InsertGoal { index, insertion, goal: Some(goal) };
    let (owner, call) = insert(0, Insertion::Copied).apply(&mut world, unit).unwrap();
    assert_eq!(owner, Some(UnitHandle::fixture(77)));
    assert!(call.is_none());
    let check = |world: &crate::World, owner| {
        let Some(GoalKind::AttackUnit(a)) = world.goals().kind_state(goal) else { panic!() };
        assert_eq!(
            (a.attacker, a.target, a.sidestep),
            (crate::ids::UnitHandle::from_u64(owner), Some(crate::ids::UnitHandle::fixture(99)), 11)
        );
    };
    check(&world, 77);
    assert!(insert(1, Insertion::At(0)).apply(&mut world, unit).is_none());
    check(&world, 77);
    let (owner, _) = insert(1, Insertion::Copied).apply(&mut world, unit).unwrap();
    assert_eq!(owner, None);
    check(&world, 0);
}

#[test]
fn projectile_orders_bind_the_complex_unit_and_retain_the_landed_target() {
    use crate::world::{GoalKind, Unit};
    let mut w = crate::World::new();
    w.goals_mut().enable_fixture_orders();
    let (id, shot) = w.units_mut().insert(Box::new(Unit::new(true)), false);
    grow_unit_goal_queues(w.units_mut().get_mut(id).unwrap(), 1);
    let mut part = Box::new(Unit::new(false));
    part.unit.complex_unit = Some(id);
    let (_, handle) = w.units_mut().insert(part, false);
    let (victim, target) = w.units_mut().insert(Box::new(Unit::new(true)), false);
    let order = CombatOrder::Launch { target: Some(target), point: [1., 2., 3.] }.begin(&mut w, Some(handle));
    assert!(order.callback.is_none());
    assert_eq!(w.units().holders(victim), Some(2));
    let Some(GoalKind::AttackUnit(state)) = w.goals().kind_state(order.goal) else { panic!("expected attack") };
    assert_eq!((state.attacker, state.target), (Some(shot), Some(target)));
    let row = w.units().get(id).unwrap();
    assert_eq!(row.owned_goal_queue(0).unwrap().goals, [Some(order.goal)]);
    assert_eq!(row.complex.goal_state, Some(order.goal));
    assert_eq!(row.complex.active_goal, row.complex.goal_state);
}

#[test]
fn switching_to_ground_copies_the_flag_only_from_the_original_goal() {
    use crate::world::{GoalKind, Unit};
    for retired in [false, true] {
        let mut w = crate::World::new();
        w.goals_mut().enable_fixture_orders();
        let (id, unit) = w.units_mut().insert(Box::new(Unit::new(true)), false);
        grow_unit_goal_queues(w.units_mut().get_mut(id).unwrap(), 1);
        let previous = w.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, true, 0);
        let point = [1.5, 2.25, -0.];
        if retired {
            goal_obj::dealloc_in(&mut w, previous);
            let replacement = w.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, true, 0);
            assert_ne!(previous, replacement);
        }
        let order = CombatOrder::SwitchToGround { point, previous: Some(previous) }.begin(&mut w, Some(unit));
        assert!(!order.needs_callback());
        assert_eq!(goal_obj::goal_b1c_in(&w, order.goal), !retired);
        let Some(GoalKind::AttackGround(state)) = w.goals().kind_state(order.goal) else {
            panic!("expected ground order");
        };
        assert_eq!(state.target, point.map(f32::to_bits));
    }
}

#[test]
fn special_orders_keep_the_forced_goal_flag_and_bind_to_the_actor() {
    use crate::world::{GoalKind, Unit};
    for attack in [true, false] {
        let mut w = crate::World::new();
        w.goals_mut().enable_fixture_orders();
        let (id, actor) = w.units_mut().insert(Box::new(Unit::new(true)), false);
        grow_unit_goal_queues(w.units_mut().get_mut(id).unwrap(), 1);
        let (victim, target) = w.units_mut().insert(Box::new(Unit::new(true)), false);
        let point = [1.25, 2.5, 3.75];
        let order = if attack {
            CombatOrder::Attack { target: Some(target), flag: true }
        } else {
            CombatOrder::ForcedMove(point)
        };
        let pending = order.begin(&mut w, Some(actor));
        assert!(!pending.needs_callback());
        let goal = pending.goal;
        assert!(goal_obj::goal_b1c_in(&w, goal));
        assert_eq!(w.units().get(id).unwrap().owned_goal_queue(0).unwrap().goals, [Some(goal)]);
        if attack {
            let Some(GoalKind::AttackUnit(state)) = w.goals().kind_state(goal) else { panic!("expected attack") };
            assert_eq!((state.attacker, state.target, state.convert), (Some(actor), Some(target), 0));
            assert_eq!(w.units().holders(victim), Some(2));
        } else {
            let Some(GoalKind::Location(state)) = w.goals().kind_state(goal) else { panic!("expected location") };
            assert_eq!(state.location, point);
            assert!(state.forced_move && !state.group_movement);
        }
    }
}

#[test]
fn impact_replaces_the_ground_order_while_retaliation_preserves_it() {
    use crate::world::{
        game_hooks::{GameWorld, TestOwner},
        GoalKind, Unit,
    };
    for retaliate in [false, true] {
        let mut w = crate::World::new();
        w.goals_mut().enable_fixture_orders();
        let (id, unit) = w.units_mut().insert(Box::new(Unit::new(true)), false);
        w.units_mut().get_mut(id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        grow_unit_goal_queues(w.units_mut().get_mut(id).unwrap(), 1);
        let (_, target) = w.units_mut().insert(Box::new(Unit::new(true)), false);
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(w));
        let point = [2.5, 3.5, 0.];
        owner.update(|sim_world| CombatOrder::Ground { point, flag: true }.assign(owner, Some(unit), sim_world));
        let (old, pending) = owner.update(|w| {
            let old = w.units().get(id).unwrap().complex.goal_state.unwrap();
            assert!(goal_obj::goal_b1c_in(w, old));
            let Some(GoalKind::AttackGround(state)) = w.goals().kind_state(old) else { panic!("expected ground") };
            assert_eq!(state.target, point.map(f32::to_bits));
            let order = if retaliate {
                CombatOrder::Retaliate { target: Some(target), location: Some(point) }
            } else {
                CombatOrder::Attack { target: Some(target), flag: false }
            };
            (old, order.begin(w, Some(unit)))
        });
        let goal = owner.update(|sim_world| pending.finish(owner, sim_world));
        owner.inspect(|w| {
            let row = w.units().get(id).unwrap();
            let queue = &row.owned_goal_queue(0).unwrap().goals;
            assert_eq!(row.complex.goal_state, Some(goal));
            if retaliate {
                assert_eq!(queue, &[Some(goal), Some(old)]);
                let Some(GoalKind::Location(state)) = w.goals().kind_state(goal) else { panic!("expected pursuit") };
                assert_eq!(state.location, point);
                assert!(!state.forced_move);
            } else {
                assert_eq!(queue, &[Some(goal)]);
                assert!(w.goals().get(old).is_none());
                assert!(
                    matches!(w.goals().kind_state(goal), Some(GoalKind::AttackUnit(a)) if a.target == Some(target))
                );
            }
        });
    }
}

#[test]
fn flight_order_samples_the_command_only_after_owner_binding() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.units_mut().get_mut(id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    grow_unit_goal_queues(world.units_mut().get_mut(id).unwrap(), 1);
    world.goals_mut().enable_fixture_orders();
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalCastCalamity, false, 0);
    let mut pass = QueuePass::flight(goal);
    // Mark the output to distinguish an untouched slot from a sampled
    // command of zero (the unit has no script command installed).
    pass.after = AfterQueue::Flight(EEUnitActionID::kActionDead);
    assert!(matches!(pass.apply(&mut world, unit), Some(Callback::Bind { .. })));
    assert_eq!(pass.command(), EEUnitActionID::kActionDead);
    assert!(pass.apply(&mut world, unit).is_none());
    assert_eq!(pass.command(), EEUnitActionID::kActionInvalid);
}

#[test]
fn queue_links_publish_immediately_unless_an_owner_callback_is_pending() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    grow_unit_goal_queues(world.units_mut().get_mut(id).unwrap(), 2);
    let goals = world.goals_mut();
    goals.enable_fixture_orders();
    let movement = goals.alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let cast = goals.alloc(EEUnitGoalKind::kGoalCastCalamity, false, 0);
    let mut append = QueuePass::append(QueueEntry { index: 0, goal: Some(movement) }, false);
    assert!(append.apply(&mut world, unit).is_none());
    let record = &mut world.units_mut().get_mut(id).unwrap().complex;
    assert_eq!(record.goal_state, Some(movement));
    assert_eq!(record.active_goal, Some(movement));
    record.active_goal = None;
    let mut append = QueuePass::append(QueueEntry { index: 1, goal: Some(cast) }, true);
    assert!(matches!(append.apply(&mut world,unit),Some(Callback::Bind {owner,..}) if owner == Some(unit)));
    assert_eq!(world.units().get(id).unwrap().complex.active_goal, None);
}

#[test]
fn shift_gather_follows_all_the_earlier_worksites() {
    use crate::world::{
        game_hooks::{GameWorld, TestOwner},
        GoalKind, Unit,
    };
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let (id, worker) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let mut site = |valid| {
        let mut site = Box::new(Unit::new(false));
        site.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
        site.rts.is_valid = valid;
        let (key, target) = world.units_mut().insert(site, false);
        world.units_mut().set_holders(key, 2);
        (key, target)
    };
    let (a, _) = site(false);
    let (b, dock) = site(true);
    let (c, tower) = site(true);
    let current = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, false, 0);
    let next = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    let later = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let actor = world.units_mut().get_mut(id).unwrap();
    grow_unit_goal_queues(actor, 2);
    actor.owned_goal_queue_mut(0).unwrap().goals.push(Some(current));
    actor.complex.goal_state = Some(current);
    actor.complex.has_shift_queued_build = true;
    actor.complex.citizen_build_queue = vec![None, Some(a), Some(b), Some(c)];
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
    owner.update(|w| {
        let append = |w: &mut crate::World, index, goal| {
            queue_and_refresh(owner, UnitQueries { unit: worker, class: None }, QueueEntry { index, goal }, w)
        };
        append(w, 1, None);
        assert_eq!(w.units().get(id).unwrap().complex.citizen_build_queue.len(), 4);
        append(w, 0, Some(next));
        append(w, 0, Some(later));
        let u = w.units().get(id).unwrap();
        let jobs = &u.owned_goal_queue(0).unwrap().goals;
        assert_eq!(jobs.len(), 5, "the gather job jumped past the two waiting worksites");
        assert_eq!(jobs[0], Some(current));
        for (goal, target) in [(jobs[1], dock), (jobs[2], tower)] {
            let Some(GoalKind::Build(build)) = w.goals().kind_state(goal) else { panic!("expected a build") };
            assert_eq!(build.target(), Some(target));
        }
        assert_eq!(&jobs[3..], &[Some(next), Some(later)]);
        assert_eq!(u.complex.goal_state, Some(current));
        assert!(u.complex.citizen_build_queue.is_empty());
        assert_eq!(w.units().holders(a), Some(1));
        assert_eq!(w.units().holders(b), Some(2));
        assert_eq!(w.units().holders(c), Some(2));
    });
}

/// A build click leaves its site in the worker's own list until the next idle
/// action. A Shift order of the same turn must not run before it.
#[test]
fn shift_order_after_a_fresh_build_waits_for_the_site() {
    use crate::world::{
        game_hooks::{GameWorld, TestOwner},
        GoalKind, Unit,
    };
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let class = crate::ids::ClassId::new(1);
    let mut citizen = crate::world::UnitClass::new();
    citizen.fields.category = crate::unit_ids::EEUnitCategory::kUnitCategoryLandCitizen;
    world.unit_classes_mut().insert(class, citizen);
    let (id, worker) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let mut house = Box::new(Unit::new(false));
    house.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    house.rts.is_valid = true;
    let (site, target) = world.units_mut().insert(house, false);
    world.units_mut().set_holders(site, 2);
    let next = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let actor = world.units_mut().get_mut(id).unwrap();
    actor.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    actor.unit.unit_class = Some(class);
    grow_unit_goal_queues(actor, 1);
    // no Shift key was down when the house was placed
    actor.complex.has_shift_queued_build = false;
    actor.complex.citizen_build_queue = vec![Some(site)];
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
    owner.update(|w| {
        let entry = QueueEntry { index: 0, goal: Some(next) };
        queue_and_refresh(owner, UnitQueries { unit: worker, class: None }, entry, w);
        let u = w.units().get(id).unwrap();
        let jobs = &u.owned_goal_queue(0).unwrap().goals;
        assert_eq!((jobs.len(), jobs[1]), (2, Some(next)));
        let Some(GoalKind::Build(build)) = w.goals().kind_state(jobs[0]) else { panic!("expected a build") };
        assert_eq!(build.target(), Some(target));
        assert_eq!(u.complex.goal_state, jobs[0]);
        assert!(u.complex.citizen_build_queue.is_empty());
    });
}

#[test]
fn an_immediate_order_drops_the_waiting_ones() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let mut goal = || world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let [a, b, c, order] = [goal(), goal(), goal(), goal()];
    let owner = crate::world::game_hooks::TestOwner::default();
    for (new, left) in [(None, a), (Some(order), order)] {
        let u = world.units_mut().get_mut(id).unwrap();
        u.owned_goal_queue_mut(0);
        if u.goal_queue_count() == 0 {
            grow_unit_goal_queues(u, 1);
        }
        u.owned_goal_queue_mut(0).unwrap().goals =
            if new.is_none() { vec![Some(a), Some(b), None, Some(c)] } else { vec![Some(a)] };
        QueuePass::new(0, Phase::Truncate { goal: new }).run(&owner, unit, &mut world);
        let u = world.units().get(id).unwrap();
        assert_eq!(u.owned_goal_queue(0).unwrap().goals, [Some(left)]);
        assert_eq!(u.complex.goal_state, Some(left));
    }
}

#[test]
fn a_planes_waiting_orders_outlive_its_landing() {
    use crate::units::player_kind::EeUnitsPlayerKindTag::{Computer, Human};
    use EEUnitGoalKind::{kGoalAttackGround, kGoalExplore, kGoalLocation};
    let mut world = crate::World::new();
    let player = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(player, Box::new(crate::world::Player::new()));
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let u = world.units_mut().get_mut(id).unwrap();
    u.rts.player = Some(player);
    grow_unit_goal_queues(u, 2);
    let mut goal = |kind, ordered| Some(world.goals_mut().alloc(kind, ordered, 0));
    let landing = goal(kGoalLocation, false);
    let [bomb, next, last] = [kGoalAttackGround, kGoalLocation, kGoalAttackGround].map(|kind| goal(kind, true));
    let explore = goal(kGoalExplore, true);
    for (kind, queue, waits, stay, rally) in [
        (Human, vec![bomb], false, vec![bomb], vec![]),
        (Human, vec![landing, next, last], true, vec![landing], vec![next, last]),
        // the landing is over and the next order has started already
        (Human, vec![next, last], true, vec![], vec![next, last]),
        (Human, vec![explore, next], false, vec![explore, next], vec![]),
        (Computer, vec![landing, next], false, vec![landing, next], vec![]),
    ] {
        world.player_mut(player).unwrap().kind.kind = kind;
        let u = world.units_mut().get_mut(id).unwrap();
        u.owned_goal_queue_mut(0).unwrap().goals = queue;
        *u.owned_goal_queue_mut(1).unwrap() = Default::default();
        assert_eq!(waits_for_refuel(&world, Some(unit)), waits);
        if stay == [bomb] {
            continue; // still flying
        }
        OrdersAfterRefuel.apply(&mut world, Some(unit));
        let u = world.units().get(id).unwrap();
        assert_eq!(u.owned_goal_queue(0).unwrap().goals, stay);
        assert_eq!(u.owned_goal_queue(1).unwrap().goals, rally);
        assert_eq!(u.owned_goal_queue(1).unwrap().timer.started, !rally.is_empty());
    }
}

#[test]
fn host_append_refreshes_the_main_queue_when_a_secondary_slot_is_missing() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    grow_unit_goal_queues(world.units_mut().get_mut(id).unwrap(), 1);
    let movement = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    world.units_mut().get_mut(id).unwrap().owned_goal_queue_mut(0).unwrap().goals.push(Some(movement));
    for refresh in [false, true] {
        let mut pass = QueuePass::append(QueueEntry { index: 1, goal: Some(movement) }, refresh);
        assert!(pass.apply(&mut world, unit).is_none());
        let links = &world.units().get(id).unwrap().complex;
        let expected = refresh.then_some(movement);
        assert_eq!((links.goal_state, links.active_goal), (expected, expected));
    }
}

#[test]
fn cleanup_rechecks_kind_and_list_length() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let row = world.units_mut().get_mut(id).unwrap();
    row.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    row.push_owned_goal_queue(Box::default());
    let present = |world: &mut crate::World, index, phase| {
        let mut pass = QueuePass::new(index, phase);
        assert!(pass.apply(world, unit).is_none());
        !matches!(pass.phase, Phase::Missing)
    };
    assert!(present(&mut world, 0, Phase::RequireQueue));
    assert!(!present(&mut world, 1, Phase::RequireQueue));
    assert!(present(&mut world, 0, Phase::RequireListed { complex_only: true }));
    assert!(!present(&mut world, 1, Phase::RequireListed { complex_only: true }));
    world.units_mut().get_mut(id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::RtsUnit;
    assert!(!present(&mut world, 0, Phase::RequireListed { complex_only: true }));
    assert!(present(&mut world, 0, Phase::RequireListed { complex_only: false }));
}

#[test]
fn abandoning_a_queue_resumes_on_the_live_slots_after_each_callback() {
    let mut world = crate::World::new();
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let mut missing = QueuePass::new(0, Phase::RequireQueue);
    assert!(missing.apply(&mut world, unit).is_none());
    assert!(matches!(missing.phase, Phase::Missing));
    world.units_mut().get_mut(key).unwrap().push_owned_goal_queue(Box::new(queue(unit, &[None])));
    let mut pass = QueuePass::abandon(0);
    assert!(matches!(pass.apply(&mut world, unit), Some(Callback::Abandon(_))));
    world.units_mut().get_mut(key).unwrap().owned_goal_queue_mut(0).unwrap().goals.push(None);
    assert!(matches!(pass.apply(&mut world, unit), Some(Callback::Abandon(_))));
    assert!(pass.apply(&mut world, unit).is_none());
    assert!(world.units().get(key).unwrap().owned_goal_queue(0).unwrap().is_empty());
}

#[test]
fn release_from_spell_enables_only_after_the_last_goal_callback() {
    use super::super::step::UnitStep;
    let mut world = crate::World::new();
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let actor = world.units_mut().get_mut(key).unwrap();
    actor.complex.is_disabled = true;
    actor.push_owned_goal_queue(Box::new(queue(unit, &[None])));
    let (_, mut pass, callback) = QueuePass::begin_cancel(UnitStep::retained(&mut world, key), 0, true);
    assert!(matches!(callback, Some(Callback::Abandon(_))));
    assert!(world.units().get(key).unwrap().complex.is_disabled);
    assert!(pass.apply(&mut world, unit).is_none());
    assert!(!world.units().get(key).unwrap().complex.is_disabled);
    world.units_mut().get_mut(key).unwrap().complex.is_disabled = true;
    let (_, _, callback) = QueuePass::begin_cancel(UnitStep::retained(&mut world, key), 0, false);
    assert!(callback.is_none());
    assert!(world.units().get(key).unwrap().complex.is_disabled);
}

#[test]
fn cancellation_reselects_the_front_after_abandon() {
    let mut world = crate::World::new();
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let next = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, false, 0);
    world.units_mut().get_mut(key).unwrap().push_owned_goal_queue(Box::new(queue(unit, &[None])));
    let mut pass = QueuePass::new(0, Phase::Cancel);
    assert!(matches!(pass.apply(&mut world, unit), Some(Callback::Abandon(_))));
    world.units_mut().get_mut(key).unwrap().owned_goal_queue_mut(0).unwrap().goals.push(Some(next));
    assert!(matches!(pass.apply(&mut world,unit),Some(Callback::StartOrCancel{goal,..}) if goal==Some(next)));
    assert_eq!(world.units().get(key).unwrap().complex.goal_state, Some(next));
}

#[test]
fn queue_commands_follow_the_live_id_after_reload() {
    use super::goal_obj::GoalMutation;
    let mut world = crate::World::new();
    let mut make_unit = || {
        let mut unit = Box::new(crate::world::Unit::new(true));
        world.units_mut().name(&mut unit);
        grow_unit_goal_queues(&mut unit, 1);
        world.units_mut().insert(unit, false).1
    };
    let (old, new) = (make_unit(), make_unit());
    let timer = || (7, QueueCommand::Timer { index: 0, update: TimerUpdate::Extend { delay: 9 } });
    assert!(!timer().prepare_in(&mut world));
    world.unit_ids.register(7, Some(old));
    world.unit_ids.register(7, Some(new));
    assert!(timer().prepare_in(&mut world));
    let read = |u| with_queue_in(&world, u, 0, |q| q.timer.time).unwrap();
    assert_eq!((read(old), read(new)), (0, 9));
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, false, 0);
    let entry = QueueEntry { index: 0, goal: Some(goal) };
    let mut pass = QueuePass::append(entry, true);
    let (resolved, pending) = (UnitQueries::order(7).unit, &mut pass).prepare_in(&mut world).unwrap();
    assert_eq!(resolved, new);
    assert!(pending.is_none());
    assert_eq!(world.units().get_by_handle(new).unwrap().complex.goal_state, Some(goal));
    assert!(world.units().get_by_handle(old).unwrap().owned_goal_queue(0).unwrap().goals.is_empty());
    (7, QueueCommand::Refresh).prepare_in(&mut world);
    assert_eq!(world.units().get_by_handle(new).unwrap().complex.goal_state, Some(goal));
    assert_eq!(world.units().get_by_handle(old).unwrap().complex.goal_state, None);
}

#[test]
fn standalone_queue_uses_simulation_time_without_publishing_a_live_clock() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.units_mut().get_mut(id).unwrap().push_owned_goal_queue(Box::default());
    world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
        game_time: 1200,
        ..world.saved_physics()
    });
    assert_eq!(world.simulation_time_ms(), 0);
    world.set_standalone_rate(20, 1.0);
    let update = TimerUpdate::Restart { delay: 100 };
    assert!(QueueCommand::Timer { index: 0, update }.apply(&mut world, unit));
    let mut saved = world.saved_physics();
    saved.game_time += saved.tick_time_ms;
    world.install_legacy_physics(saved);
    assert_eq!(queue_time_left(&world, world.units().get(id).unwrap(), 0), 50);
    assert!(world.published_physics().is_none());
}

#[test]
fn queue_changes_retain_owner_and_distinguish_timer_reset_from_extension() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.units_mut().get_mut(id).unwrap().push_owned_goal_queue(Box::default());
    assert_eq!(
        QueueChange::Restore(0, queue(UnitHandle::fixture(7), &tagged([8]))).apply(&mut world, unit),
        Some(Some(UnitHandle::fixture(7)))
    );
    for (at, tag) in [(0, 6), (usize::MAX, 9)] {
        let goal = GoalId::tagged(tag);
        assert_eq!(
            (QueueChange::Insert { index: 0, at, goal }).apply(&mut world, unit),
            Some(Some(UnitHandle::fixture(7)))
        );
    }
    for (reset, delay, now, remaining) in [(true, 11, 20, 11), (false, 5, 22, 14), (true, 2, 25, 2)] {
        world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
            game_time: now as i32,
            ..world.saved_physics()
        });
        world.publish_clock();
        let update = if reset { TimerUpdate::Restart { delay } } else { TimerUpdate::Extend { delay } };
        assert!(QueueCommand::Timer { index: 0, update }.apply(&mut world, unit));
        let current = world.units().get(id).unwrap().owned_goal_queue(0).unwrap();
        assert_eq!(current.time_left(now), remaining);
        let owner = world.units().get(id).unwrap();
        assert_eq!(queue_time_left(&world, owner, 0), remaining);
        assert_eq!(queue_time_left(&world, owner, 1), 0);
        assert_eq!(current.goals, tagged([6, 8, 9]));
    }
    assert_eq!(QueueChange::Empty(1).apply(&mut world, unit), None);
    assert_eq!(QueueChange::Empty(0).apply(&mut world, unit), Some(Some(UnitHandle::fixture(7))));
    assert_eq!(world.units().get(id).unwrap().owned_goal_queue(0), Some(&queue(UnitHandle::fixture(7), &[])));
}

#[test]
fn group_marker_keeps_the_latest_time_and_breaks_ties_by_queue_order() {
    let mut world = crate::World::new();
    let mut carrier = crate::world::Unit::new(true);
    carrier.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    world.units_mut().name(&mut carrier);
    grow_unit_goal_queues(&mut carrier, 3);
    let older = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 7);
    let first = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, false, 9);
    let second = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 9);
    carrier.owned_goal_queue_mut(0).unwrap().goals.extend([Some(first), Some(older)]);
    carrier.owned_goal_queue_mut(1).unwrap().goals.push(Some(first));
    carrier.owned_goal_queue_mut(2).unwrap().goals.push(Some(second));
    let mut selection = MarkerQueue { index: 0, latest: 0 };
    assert_eq!(selection.last(&world, &carrier, false), (Some(older), Some(EEUnitGoalKind::kGoalLocation)));
    assert_eq!(selection.last(&world, &carrier, true), (Some(second), Some(EEUnitGoalKind::kGoalGather)));
    assert_eq!((selection.index, selection.latest), (2, 9));
    carrier.owned_goal_queue_mut(2).unwrap().goals.clear();
    carrier.owned_goal_queue_mut(1).unwrap().goals.clear();
    assert_eq!(selection.last(&world, &carrier, true), (None, None));
    assert_eq!((selection.index, selection.latest), (2, 9));
}

fn tagged<const N: usize>(tags: [u64; N]) -> [Option<GoalId>; N] {
    tags.map(GoalId::tagged)
}

fn queue(unit: UnitHandle, goals: &[Option<GoalId>]) -> EeUnitsGoalQueue {
    EeUnitsGoalQueue { unit: Some(unit), goals: goals.to_vec(), timer: GoalTimer::default() }
}

#[test]
fn the_copy_clears_then_clones_last_to_first() {
    let sim_world = &mut crate::World::new();
    let mut w = Fake::default();
    let mut q = queue(UnitHandle::fixture(1), &tagged([5]));
    let mut other = queue(UnitHandle::fixture(7), &tagged([2, 3]));
    other.timer = GoalTimer { start: 10, time: 20, started: true };
    q.assign_from(&other, &mut w, sim_world);
    assert_eq!(w.log, ["delete 5", "clone 3", "owner 103 7", "clone 2", "owner 102 7"]);
    assert_eq!(q.goals, tagged([102, 103]));
    assert_eq!((q.unit, q.timer), (Some(UnitHandle::fixture(7)), other.timer));
}

#[test]
fn the_timer_starts_once_and_counts_down() {
    let mut q = queue(UnitHandle::fixture(1), &[]);
    assert_eq!(q.time_left(50), 0);
    q.add_time(60000, 1000);
    q.add_time(5, 2000);
    assert_eq!(q.timer, GoalTimer { start: 1000, time: 60005, started: true });
    assert_eq!(q.time_left(31000), 30005);
}

#[test]
fn inserts_own_and_pops_delete() {
    let sim_world = &mut crate::World::new();
    let mut w = Fake::default();
    let mut q = queue(UnitHandle::fixture(4), &tagged([1, 2]));
    q.insert_owned(1, GoalId::fixture(9), &mut w, sim_world);
    q.insert_owned(10, GoalId::fixture(8), &mut w, sim_world);
    assert_eq!(q.goals, tagged([1, 9, 2, 8]));
    q.pop_delete_owned(true, &mut w, sim_world);
    q.pop_delete_owned(false, &mut w, sim_world);
    assert_eq!(q.goals, tagged([9, 2]));
    assert_eq!(w.log, ["owner 9 4", "owner 8 4", "delete 1", "delete 8"]);
    q.clear_owned(&mut w, sim_world);
    assert!(q.goals.is_empty() && !q.timer.started);
}

#[test]
fn the_reads_and_the_timer() {
    let mut q = queue(UnitHandle::fixture(3), &tagged([2, 0, 1]));
    assert_eq!((q.len(), q.is_empty()), (3, false));
    // a null entry is present; past the end there is none
    assert_eq!((q.goal(1), q.goal(2), q.goal(9)), (Some(None), Some(GoalId::tagged(1)), None));
    q.add_time(5, 100);
    assert_eq!(q.timer, GoalTimer { start: 100, time: 5, started: true });
    assert_eq!(q.time_left(102), 3);
    q.reset_timer();
    // The runtime entry points use the zero clock until physics is installed.
    let world = crate::World::new();
    q.add_time(5, world.simulation_time_ms());
    assert_eq!(q.timer, GoalTimer { start: 0, time: 5, started: true });
    assert_eq!(q.time_left(world.simulation_time_ms()), 5);
    q.reset_timer();
    assert_eq!(q.timer, GoalTimer::default());
    assert!(queue(UnitHandle::fixture(3), &[]).is_empty());
}

/// A file of words and the goals' records as their kinds.
#[derive(Default)]
struct File {
    words: Vec<u32>,
    at: usize,
    kind_status: i32,
}

impl QueueWriter for (&mut File, &crate::World) {
    type Entry = Option<GoalId>;
    fn prepare_entry(&self, goal: Option<GoalId>) -> (u8, Self::Entry) {
        (goal_obj::goal_base(goal, self.1).map_or(0, |base| base.kind as u8), goal)
    }
    fn write_u32(&mut self, value: u32) -> i32 {
        self.0.words.push(value);
        0
    }
    fn write_u8(&mut self, value: u8) -> i32 {
        self.0.words.push(u32::from(value));
        self.0.kind_status
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        self.0.words.push(u32::from(value));
        0
    }
}
impl GoalQueueHost for File {
    fn read_u32(&mut self, value: &mut u32) -> i32 {
        *value = self.words[self.at];
        self.at += 1;
        0
    }
    fn read_u8(&mut self, value: &mut u8) -> i32 {
        *value = self.words[self.at] as u8;
        self.at += 1;
        0
    }
    fn read_bool(&mut self, value: &mut bool) -> i32 {
        *value = self.words[self.at] != 0;
        self.at += 1;
        0
    }
    fn load_goal(&mut self, kind: EEUnitGoalKind, _sim_world: &mut crate::World) -> Result<GoalId, i32> {
        let record = self.words[self.at];
        self.at += 1;
        Ok(GoalId::fixture(record.wrapping_sub(0x5000) + kind as u32 * 1000))
    }
}

#[test]
fn forced_move_replaces_the_front_and_an_outer_pop_leaves_links_for_the_caller() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let goals = world.goals_mut();
    goals.enable_fixture_orders();
    let first = goals.alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let last = goals.alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    world.units_mut().get_mut(id).unwrap().push_owned_goal_queue(Box::new(queue(unit, &[Some(first), Some(last)])));
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let point = [10., 20., 0.];
    (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| force_move(&owner, unit, point, sim_world));
    (&owner as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| pop_delete_queue(&owner, unit, 0, false, sim_world));
    {
        let world = owner.0.try_lock().unwrap();
        assert!(world.goals().get(first).is_none());
        assert!(world.goals().get(last).is_none());
        let u = world.units().get(id).unwrap();
        let current = u.complex.goal_state.unwrap();
        assert_eq!(u.complex.active_goal, Some(current));
        assert_eq!(u.owned_goal_queue(0).unwrap().goals, [Some(current)]);
        let crate::world::GoalKind::Location(state) = &world.goals().get(current).unwrap().state else { panic!() };
        assert_eq!(state.location, point);
        assert!(state.forced_move);
    }
    (&owner as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| pop_delete_queue(&owner, unit, 0, true, sim_world));
    let world = owner.0.into_inner().unwrap();
    assert_eq!(world.goals().len(), 0);
    let u = world.units().get(id).unwrap();
    assert!(u.owned_goal_queue(0).unwrap().is_empty());
    assert!(u.complex.goal_state.is_some());
}

#[test]
fn tick_refreshes_running_queues_and_deletes_expired_orders() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let goals = world.goals_mut();
    goals.enable_fixture_orders();
    let first = goals.alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let expired = goals.alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let record = world.units_mut().get_mut(id).unwrap();
    let mut current = queue(unit, &[Some(first)]);
    current.add_time(100, 0);
    record.push_owned_goal_queue(Box::new(current));
    let mut q = queue(unit, &[Some(expired)]);
    q.add_time(0, 0);
    record.push_owned_goal_queue(Box::new(q));
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    (&owner as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| tick(&owner, &UnitQueries { unit: Some(unit), class: None }, sim_world));
    let world = owner.0.into_inner().unwrap();
    let u = world.units().get(id).unwrap();
    assert_eq!(u.complex.goal_state, Some(first));
    assert_eq!(u.complex.active_goal, Some(first));
    assert_eq!(u.owned_goal_queue(1), Some(&queue(unit, &[])));
    assert!(world.goals().get(expired).is_none());
    assert!(world.goals().get(first).is_some());
}

#[test]
fn a_clear_pass_releases_before_callbacks_then_reads_the_replaced_slot() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let goals = world.goals_mut();
    goals.enable_fixture_orders();
    let [first, removed, replacement, appended] =
        std::array::from_fn(|_| goals.alloc(EEUnitGoalKind::kGoalLocation, false, 0));
    let combat = goals.alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    let mut list = queue(unit, &[Some(first), Some(combat), Some(removed)]);
    list.add_time(80, 3);
    world.units_mut().get_mut(id).unwrap().push_owned_goal_queue(Box::new(list));
    let mut clear = ClearPass { index: 0, slots: 0..3 };
    let pending = clear.advance(&mut world, unit);
    assert!(pending.is_some());
    assert_eq!(clear.slots.start, 2);
    assert!(world.goals().get(first).is_none());
    assert!(world.goals().get(combat).is_some());
    // Model a destructor replacing slot 2 and appending a fourth goal.
    let q = world.units_mut().get_mut(id).unwrap().owned_goal_queue_mut(0).unwrap();
    q.goals[2] = Some(replacement);
    q.goals.push(Some(appended));
    world.goals_mut().remove(combat);
    assert!(clear.advance(&mut world, unit).is_none());
    assert!(world.goals().get(removed).is_some());
    assert!(world.goals().get(replacement).is_none());
    assert!(world.goals().get(appended).is_some());
    assert_eq!(world.units().get(id).unwrap().owned_goal_queue(0), Some(&queue(unit, &[])));
}

#[test]
fn passenger_departure_checks_the_rally_and_id_after_deletion() {
    use crate::units::ucb_release::Rally;
    let mut world = crate::World::new();
    let (building_id, building) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let (id, cargo) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let goals = world.goals_mut();
    goals.enable_fixture_orders();
    let combat = goals.alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    let location = goals.alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let passenger = world.units_mut().get_mut(id).unwrap();
    passenger.rts.unit_id = 7;
    passenger.push_owned_goal_queue(Box::new(queue(cargo, &[Some(combat)])));
    passenger.push_owned_goal_queue(Box::new(queue(cargo, &[])));
    passenger.complex.goal_state = Some(combat);
    passenger.complex.active_goal = Some(combat);
    let mut pass = QueuePass {
        after: AfterQueue::Passenger { building, refresh: true, rally: None },
        ..QueuePass::new(0, Phase::Clear)
    };
    assert!(matches!(pass.apply(&mut world, cargo), Some(Callback::Delete(_))));
    assert_ne!(world.units().get(building_id).unwrap().complex.exiting_unit_id, 7);
    // Simulate the destructor assigning a new ID and setting a rally.
    let passenger = world.units_mut().get_mut(id).unwrap();
    passenger.rts.unit_id = 41;
    passenger.owned_goal_queue_mut(1).unwrap().goals.push(Some(location));
    pass.released = Some(combat);
    assert!(pass.apply(&mut world, cargo).is_none());
    assert!(matches!(pass.after, AfterQueue::Passenger { rally: Some(Rally::Location), .. }));
    assert_eq!(world.units().get(building_id).unwrap().complex.exiting_unit_id, 41);
    let passenger = world.units().get(id).unwrap();
    assert!(passenger.complex.goal_state.is_none() && passenger.complex.active_goal.is_none());
    assert_eq!(passenger.owned_goal_queue(1).unwrap().goal(0), Some(Some(location)));
}

#[test]
fn tick_rechecks_later_queues_after_a_destructor_resizes_them() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let goals = world.goals_mut();
    goals.enable_fixture_orders();
    let combat = goals.alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    let [old, replacement, appended, later] =
        std::array::from_fn(|_| goals.alloc(EEUnitGoalKind::kGoalLocation, false, 0));
    let mut first = queue(unit, &[Some(combat), Some(old)]);
    first.add_time(0, 0);
    world.units_mut().get_mut(id).unwrap().push_owned_goal_queue(Box::new(first));
    let mut pass = QueuePass::new(0, Phase::Tick);
    assert!(matches!(pass.apply(&mut world, unit), Some(Callback::Delete(_))));
    // A destructor replaces a slot, appends one beyond the captured
    // length and adds an entirely new expired queue.
    let u = world.units_mut().get_mut(id).unwrap();
    let q = u.owned_goal_queue_mut(0).unwrap();
    q.goals[1] = Some(replacement);
    q.goals.push(Some(appended));
    let mut other = queue(unit, &[Some(later)]);
    other.add_time(0, 0);
    u.push_owned_goal_queue(Box::new(other));
    pass.released = Some(combat);
    assert!(pass.apply(&mut world, unit).is_none());
    for dead in [combat, replacement, later] {
        assert!(world.goals().get(dead).is_none());
    }
    for live in [old, appended] {
        assert!(world.goals().get(live).is_some());
    }
    for i in 0..2 {
        assert_eq!(world.units().get(id).unwrap().owned_goal_queue(i), Some(&queue(unit, &[])));
    }
}

#[test]
fn replacement_rechecks_the_queue_after_each_delete() {
    use crate::units::location::EeUnitsLocationGoal;
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let goals = world.goals_mut();
    goals.enable_fixture_orders();
    let auto = goals.alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    goals.get_mut(auto).unwrap().state =
        crate::world::GoalKind::Location(EeUnitsLocationGoal { auto_waypoint: true, ..Default::default() });
    let combat = goals.alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    let replacement = goals.alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let u = world.units_mut().get_mut(id).unwrap();
    u.push_owned_goal_queue(Box::new(queue(unit, &[Some(auto), Some(combat)])));
    u.complex.goal_state = Some(combat);
    u.complex.active_goal = Some(combat);
    // The linked goal is ordinary even though the front is automatic.
    let mut finished = QueuePass::new(0, Phase::Finished { start_all: false });
    assert!(finished.apply(&mut world, unit).is_none());
    assert!(world.goals().get(auto).is_some());
    use super::goal_obj::GoalMutation;
    let mut pass = QueuePass::new(0, Phase::Set { goal: Some(replacement), keep: false });
    world.unit_ids.register(7, Some(unit));
    let mut missing = QueuePass::new(0, Phase::RequireQueue);
    let saved = (crate::units::unit_queries::SavedComplex(7), &mut missing).prepare_in(&mut world);
    assert!(saved.is_none());
    assert!(matches!(missing.phase, Phase::Missing));
    let (recipient, pending) = (UnitQueries::order(7).unit, &mut pass).prepare_in(&mut world).unwrap();
    assert_eq!(recipient, unit);
    assert!(matches!(pending, Some(Callback::Delete(_))));
    let other = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false).1;
    world.unit_ids.register(7, Some(other));
    assert!(world.goals().get(auto).is_none());
    let u = world.units_mut().get_mut(id).unwrap();
    assert!(u.complex.active_goal.is_none());
    assert_eq!(u.owned_goal_queue(0).unwrap().goals, [Some(combat)]);
    // Reuse the released slot and replace the front during destruction.
    u.owned_goal_queue_mut(0).unwrap().goals.insert(0, None);
    world.goals_mut().remove(combat);
    let reused = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    pass.released = Some(combat);
    assert!(pass.apply(&mut world, recipient).is_none());
    assert_eq!(world.units().get_by_handle(other).unwrap().complex.goal_state, None);
    assert!(world.goals().get(reused).is_some());
    let u = world.units().get(id).unwrap();
    assert_eq!(u.owned_goal_queue(0).unwrap().goals, [Some(replacement), Some(combat)]);
    assert_eq!(u.complex.active_goal, Some(replacement));
    assert_eq!(u.complex.goal_state, Some(replacement));
}

#[test]
fn deletion_can_clear_the_queue_before_the_outer_pop() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let goals = world.goals_mut();
    goals.enable_fixture_orders();
    let combat = goals.alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    let u = world.units_mut().get_mut(id).unwrap();
    u.push_owned_goal_queue(Box::new(queue(unit, &[Some(combat), GoalId::tagged(18)])));
    u.complex.goal_state = Some(combat);
    let mut pass = QueuePass::new(0, Phase::DropUnsuited);
    assert!(matches!(pass.apply(&mut world, unit), Some(Callback::Delete(_))));
    world.units_mut().get_mut(id).unwrap().owned_goal_queue_mut(0).unwrap().goals.clear();
    pass.released = Some(combat);
    assert!(pass.apply(&mut world, unit).is_none());
    let u = world.units().get(id).unwrap();
    assert!(u.owned_goal_queue(0).unwrap().goals.is_empty());
    assert_eq!(u.complex.goal_state, None);
}

#[test]
fn refresh_links_skips_only_leading_automatic_locations() {
    use crate::units::location::EeUnitsLocationGoal;
    let mut world = crate::World::new();
    let (_, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let auto = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    world.goals_mut().get_mut(auto).unwrap().state =
        crate::world::goal::GoalKind::Location(EeUnitsLocationGoal { auto_waypoint: true, ..Default::default() });
    let normal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let u = world.units_mut().get_by_handle_mut(unit).unwrap();
    u.push_owned_goal_queue(Box::new(queue(unit, &[Some(auto), Some(normal)])));
    assert_eq!(update_links_in(&mut world, unit, LinkUpdate::Both), Some(auto));
    let u = world.units_mut().get_by_handle_mut(unit).unwrap();
    assert_eq!(u.complex.goal_state, Some(auto));
    assert_eq!(u.complex.active_goal, Some(normal));
    u.complex.is_firing_high = true;
    u.owned_goal_queue_mut(0).unwrap().goals.clear();
    update_links_in(&mut world, unit, LinkUpdate::Install { goal: Some(auto), main: true });
    let u = world.units().get_by_handle(unit).unwrap();
    assert_eq!(u.complex.active_goal, Some(normal));
    assert!(!u.complex.is_firing_high);
    update_links_in(&mut world, unit, LinkUpdate::Both);
    let u = world.units().get_by_handle(unit).unwrap();
    assert_eq!((u.complex.goal_state, u.complex.active_goal), (None, None));
}

/// Goal records as numbers: a made goal is the kind + 500, a load fails for an odd kind, every call logged.
#[derive(Default)]
struct Records {
    log: Vec<String>,
}

impl GoalRecords for Records {
    fn create(&mut self, kind: EEUnitGoalKind, _sim_world: &mut crate::World) -> GoalId {
        self.log.push(format!("create {}", kind as u8));
        GoalId::fixture(kind as u32 + 500)
    }
    fn load(&mut self, goal: GoalId, _sim_world: &mut crate::World) -> i32 {
        self.log.push(format!("load {goal}", goal = GoalId::tag(goal)));
        if goal.index() % 2 == 1 {
            0x12
        } else {
            0
        }
    }
    fn delete(&mut self, goal: GoalId, _sim_world: &mut crate::World) {
        self.log.push(format!("delete {goal}", goal = GoalId::tag(goal)));
    }
}

#[test]
fn a_goal_record_is_kept_on_a_good_load_and_deleted_on_a_failed_one() {
    let sim_world = &mut crate::World::new();
    let mut r = Records::default();
    assert_eq!(load_goal_record(&mut r, EEUnitGoalKind::kGoalBuildRepair, sim_world), Ok(GoalId::fixture(504)));
    assert_eq!(load_goal_record(&mut r, EEUnitGoalKind::kGoalAttackGround, sim_world), Err(0x12));
    assert_eq!(r.log, ["create 4", "load 504", "create 3", "load 503", "delete 503"]);
}

fn save(q: &EeUnitsGoalQueue, file: &mut File, sim_world: &crate::World) -> i32 {
    let mut stream = QueueSave::new(1);
    loop {
        match stream.advance(&mut (&mut *file, sim_world), |_| q.clone()) {
            Ok(Some(goal)) => file.words.push(goal.map_or(0, GoalId::index).wrapping_add(0x5000)),
            Ok(None) => return 0,
            Err(code) => return code,
        }
    }
}

#[test]
fn saving_preserves_the_open_queue_but_fetches_later_slots_after_the_callback() {
    let sim_world = &mut crate::World::new();
    let first = goal_obj::goal_new(EEUnitGoalKind::kGoalPatrol, false, sim_world);
    let second = goal_obj::goal_new(EEUnitGoalKind::kGoalLocation, false, sim_world);
    let mut slots = [queue(UnitHandle::fixture(1), &[Some(first), Some(second)]), queue(UnitHandle::fixture(1), &[])];
    slots[0].timer.time = 12;
    let mut file = File::default();
    let mut stream = QueueSave::new(2);
    assert_eq!(stream.advance(&mut (&mut file, &*sim_world), |i| slots[i].clone()), Ok(Some(Some(first))));
    slots[0] = queue(UnitHandle::fixture(1), &[]);
    slots[1] = queue(UnitHandle::fixture(1), &[Some(first)]);
    assert_eq!(
        stream.advance(&mut (&mut file, &*sim_world), |_| panic!("first queue already loaded")),
        Ok(Some(Some(second)))
    );
    assert_eq!(stream.advance(&mut (&mut file, &*sim_world), |i| slots[i].clone()), Ok(Some(Some(first))));
    assert_eq!(file.words, [2, 9, 1, 0, 12, 0, 1, 9]);
    assert_eq!(stream.advance(&mut (&mut file, &*sim_world), |_| panic!("no more slots")), Ok(None));
    assert_eq!(file.words, [2, 9, 1, 0, 12, 0, 1, 9, 0, 0, 0]);
    goal_obj::dealloc(first, sim_world);
    goal_obj::dealloc(second, sim_world);
}

#[test]
fn a_failed_kind_write_skips_the_body_and_timer() {
    let sim_world = &mut crate::World::new();
    let goal = goal_obj::goal_new(EEUnitGoalKind::kGoalPatrol, false, sim_world);
    let mut file = File { kind_status: 17, ..Default::default() };
    assert_eq!(save(&queue(UnitHandle::fixture(1), &[Some(goal), None]), &mut file, sim_world), 17);
    assert_eq!(file.words, [2, 9]);
    goal_obj::dealloc(goal, sim_world);
}

#[test]
fn a_stored_number_of_no_kind_fails_the_load_before_any_goal_is_made() {
    let sim_world = &mut crate::World::new();
    for number in 0..=255 {
        let mut file = File { words: vec![1, number, 0x5007, 3, 4, 1], ..Default::default() };
        let mut back = queue(UnitHandle::fixture(1), &[]);
        let status = load(&mut back, &mut file, &mut Fake::default(), sim_world);
        if EEUnitGoalKind::from_id(number).is_some() {
            assert_eq!((status, back.goals.len(), file.at), (0, 1, 6), "{number}");
        } else {
            assert_eq!((status, back.goals.len()), (ee_base::fs::Error::Failed.code(), 0), "{number}");
            assert_eq!(file.at, 2, "{number}: the record's bytes are not read");
        }
    }
}

#[test]
fn the_record_round_trips() {
    let sim_world = &mut crate::World::new();
    let mut made = |kind| goal_obj::goal_new(kind, false, sim_world);
    let goals = [made(EEUnitGoalKind::kGoalPatrol), made(EEUnitGoalKind::kGoalLocation)];
    let mut q = queue(UnitHandle::fixture(1), &goals.map(Some));
    q.timer = GoalTimer { start: 3, time: 4, started: true };
    let mut f = File::default();
    assert_eq!(save(&q, &mut f, sim_world), 0);
    let g = |i: usize| goals[i].index().wrapping_add(0x5000);
    assert_eq!(f.words, [2, 9, g(0), 1, g(1), 3, 4, 1]);
    let mut back = queue(UnitHandle::fixture(1), &[]);
    let mut w = Fake::default();
    assert_eq!(load(&mut back, &mut f, &mut w, sim_world), 0);
    assert_eq!(back.goals, tagged([GoalId::tag(goals[0]) + 9000, GoalId::tag(goals[1]) + 1000]));
    assert_eq!(back.timer, q.timer);
    for goal in goals {
        goal_obj::dealloc(goal, sim_world);
    }
}
