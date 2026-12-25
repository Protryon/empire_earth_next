//! Install native queue records in a fresh staging world. As in queue Load,
//! the goal holds saved IDs until RepairPointers. Nothing here may run a
//! destructor, retain a target, refresh the active links or start an action.

use super::{NativeComplex, NativeOrder};
use crate::save_versions::{SaveFeature, SaveVersion};
use crate::unit_ids::EEUnitGoalKind;
use crate::{
    ids::{SavedUnitId, UnitId},
    units::{
        dop_records::RecordUpdate,
        dop_repair::Repaired,
        goals::{self, EeUnitsGoalQueue},
        rust_goal::{GoalUpdate, Held},
    },
    world::GoalKind,
    World,
};

impl NativeOrder {
    // NativeOrder is also constructible without the byte reader. Never
    // transfer a resolved handle from a different world into a saved order.
    fn check_saved_links(&self) -> Result<(), &'static str> {
        match self {
            Self::Location(_) | Self::Explore(_) => Ok(()),
            Self::Attack(a) if [a.target, a.attacker] == [None; 2] && a.saved.is_some() && a.convert <= 1 => Ok(()),
            Self::Build(b)
                if matches!(b.target, Held::Saved(_))
                    && b.player.is_none()
                    && b.class.is_none()
                    && b.node.is_none() =>
            {
                Ok(())
            }
            Self::Gather(g) if matches!((g.resource, g.storage), (Held::Saved(_), Held::Saved(_))) => Ok(()),
            _ => Err("invalid saved goal links"),
        }
    }

    fn saved_body(&self) -> (EEUnitGoalKind, GoalKind) {
        match self {
            Self::Location(g) => (EEUnitGoalKind::kGoalLocation, GoalKind::Location(*g)),
            Self::Explore(g) => (EEUnitGoalKind::kGoalExplore, GoalKind::Explore(g.clone())),
            Self::Attack(g) => (EEUnitGoalKind::kGoalAttackUnit, GoalKind::AttackUnit(*g)),
            Self::Build(g) => (EEUnitGoalKind::kGoalBuildRepair, GoalKind::Build(*g)),
            Self::Gather(g) => (EEUnitGoalKind::kGoalGather, GoalKind::Gather(*g)),
        }
    }
}

impl NativeComplex {
    pub(super) fn stage_queues(&self, world: &mut World, unit: UnitId) -> Result<(), &'static str> {
        let owner = world.units().get(unit).ok_or("missing native queue owner")?;
        if !owner.is_complex_alloc()
            || owner.goal_queue_count() != 0
            || owner.complex.goal_state.is_some()
            || owner.complex.active_goal.is_some()
        {
            return Err("native queues require a fresh complex unit");
        }
        let handle = owner.key();
        // Validate the entire unit before allocating even the first goal.
        for queue in &self.queues {
            for (_, order) in &queue.goals {
                order.check_saved_links()?;
            }
        }
        for queue in &self.queues {
            let mut staged =
                EeUnitsGoalQueue { unit: handle, goals: Vec::with_capacity(queue.goals.len()), timer: queue.timer };
            let goals = world.goals_mut();
            for (base, order) in &queue.goals {
                let (kind, body) = order.saved_body();
                let goal = goals.alloc(kind, false, base.creation_time);
                // The saved counter already includes this goal. Return the
                // provisional ID even when allocation wrapped through zero.
                goals.return_load_id(goal);
                GoalUpdate::Restore(*base).apply_in(goals, goal);
                goals.set_kind_state(goal, body);
                staged.goals.push(Some(goal));
            }
            world.units_mut().get_mut(unit).expect("validated owner").push_owned_goal_queue(Box::new(staged));
        }
        Ok(())
    }
}

/// A primary construction order may have replaced the saved current
/// research. Check the installed task and queue against the owner's tree.
pub(super) fn repair_research(world: &mut World, unit: UnitId) -> Result<(), &'static str> {
    let owner = world.units().get(unit).ok_or("missing native production owner")?;
    if !owner.is_complex_alloc()
        || owner.rts.player.and_then(|id| world.player(id)).is_none()
        || owner.unit.unit_class.and_then(|id| world.class(id)).is_none()
    {
        return Err("unbound native producer");
    }
    crate::units::dop_repair::repair_research_in(world, unit);
    Ok(())
}

/// Match the live walk in queue and goal order. The caller owns a private
/// candidate and discards it on failure, including any ghosts already made.
/// The final follow-up flag belongs to the post-effects waypoint trim.
pub(super) fn repair_queues(world: &mut World, unit: UnitId, version: SaveVersion) -> Result<bool, &'static str> {
    let owner = world.units().get(unit).ok_or("missing native queue owner")?;
    let handle = owner.key().ok_or("unregistered native queue owner")?;
    let count = owner.goal_queue_count();
    let mut auto = false;
    for index in 0..count {
        let queue =
            world.units().get(unit).and_then(|u| u.owned_goal_queue(index)).ok_or("missing owned native queue")?;
        if queue.unit != Some(handle) {
            return Err("foreign native queue");
        }
        // Ghost allocation can grow the unit arena. Keep only goal IDs.
        for goal in queue.goals.clone() {
            repair_goal(world, goal, version)?;
            auto = Repaired::native(goal, version, index == 0).apply(world, handle);
        }
    }
    goals::refresh_both_in(world, handle);
    Ok(auto)
}

fn repair_goal(world: &mut World, goal: Option<crate::ids::GoalId>, version: SaveVersion) -> Result<(), &'static str> {
    use crate::units::gather::Edit;
    let goal = goal.ok_or("missing native order")?;
    let record = world.goals().get(goal).ok_or("missing native order")?;
    match (record.kind, &record.state) {
        (EEUnitGoalKind::kGoalLocation, GoalKind::Location(_))
        | (EEUnitGoalKind::kGoalExplore, GoalKind::Explore(_)) => {}
        (EEUnitGoalKind::kGoalBuildRepair, GoalKind::Build(order)) => {
            if !matches!(order.target, Held::Saved(_))
                || crate::units::build::restore(world, goal, (version.major, version.minor)) != 0
            {
                return Err("unresolved native construction site");
            }
        }
        (EEUnitGoalKind::kGoalAttackUnit, GoalKind::AttackUnit(order)) => {
            let mut attack = *order;
            let target = attack.saved.map(|saved| saved.target).filter(|&id| id != u32::MAX);
            let target = target.ok_or("missing native attack target")?;
            attack.target = Some(super::native_target(world, SavedUnitId::new(target), false)?);
            let restore = crate::combat::goal_attack::RestoreAttack {
                goal: Some(goal),
                live: version.has(SaveFeature::LiveState),
            };
            if restore.publish(world, attack) != 0 {
                return Err("unresolved native attack target");
            }
        }
        (EEUnitGoalKind::kGoalGather, GoalKind::Gather(order)) => {
            let (Held::Saved(resource), Held::Saved(storage)) = (order.resource, order.storage) else {
                return Err("invalid native gather links");
            };
            for target in [super::SavedTarget::Resource(resource), super::SavedTarget::Storage(storage)] {
                let (id, complex) = target.request();
                if id == u32::MAX {
                    let absent = match target {
                        super::SavedTarget::Resource(_) => Edit::NoResource,
                        super::SavedTarget::Storage(_) => Edit::Storage(Held::None),
                    };
                    absent.apply_in(world.goals_mut(), goal);
                    continue;
                }
                let handle = super::native_target(world, SavedUnitId::new(id), complex)?;
                target.link(Some(handle)).apply_in(world.goals_mut(), goal);
                crate::units::step::UnitStep::for_tick(world, handle)
                    .retain()
                    .ok_or("unresolved native gather target")?;
            }
        }
        _ => return Err("unsupported native order repair"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::NativeQueue;
    use super::*;
    use crate::ids::TechnologyId;
    use crate::ids::UnitHandle;
    use crate::unit_ids::EEUnitActionID;
    use crate::{
        combat::goal_attack::{EeCombatAttackGoal, SavedAttack},
        units::{build::Build, gather::Gather, goals::GoalTimer, rust_goal::GoalBase},
        world::Unit,
    };

    fn orders() -> NativeComplex {
        let mut queue = NativeQueue { goals: Vec::new(), timer: GoalTimer { start: 12, time: 55, started: true } };
        let saved = GoalBase {
            action: EEUnitActionID::kActionIdle,
            id: 43,
            b1c: true,
            b1d: true,
            start_time: 5,
            creation_time: 2,
            path_attempts: 6,
            inactive: false,
        };
        queue.goals.push((saved, NativeOrder::Location(Default::default())));
        queue.goals.push((
            GoalBase { id: 45, ..saved },
            NativeOrder::Attack(EeCombatAttackGoal {
                saved: Some(SavedAttack { attacker: 7, target: 21 }),
                ..Default::default()
            }),
        ));
        queue.goals.push((GoalBase { id: 49, ..saved }, NativeOrder::Explore(Default::default())));
        let next = NativeQueue {
            timer: GoalTimer::default(),
            goals: vec![
                (GoalBase { id: 50, ..saved }, NativeOrder::Build(Build { target: Held::Saved(21), ..Build::empty() })),
                (
                    GoalBase { id: 54, ..saved },
                    NativeOrder::Gather(Gather {
                        resource: Held::Saved(7),
                        storage: Held::Saved(u32::MAX),
                        ..Gather::empty()
                    }),
                ),
            ],
        };
        NativeComplex {
            fields: Unit::new(true).complex,
            refs: Box::default(),
            waypoints: Box::default(),
            queues: vec![queue, NativeQueue { goals: vec![], timer: GoalTimer::default() }, next],
            location: ee_base::math::types::GeTransformation::IDENTITY,
            scale: 1.,
            frame: 0,
            launcher: 0,
            action: 0,
            path: None,
            live: Default::default(),
        }
    }

    #[test]
    fn staging_preserves_order_and_counter_without_resolving_or_activating() {
        let mut world = World::new();
        let (owner, handle) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        world.goals_mut().set_counter(u32::MAX);
        let saved = orders();
        saved.stage_queues(&mut world, owner).unwrap();
        assert_eq!(world.goals().counter(), u32::MAX);
        assert_eq!(world.goals().len(), 5);
        let worker = world.units().get(owner).unwrap();
        assert_eq!(worker.goal_queue_count(), 3);
        assert!(worker.complex.goal_state.is_none() && worker.complex.active_goal.is_none());
        for (index, q) in saved.queues.iter().enumerate() {
            let restored = worker.owned_goal_queue(index).unwrap();
            assert_eq!(restored.unit, Some(handle));
            assert_eq!(restored.timer, q.timer);
            assert_eq!(restored.goals.len(), q.goals.len());
            for (&raw, (base, body)) in restored.goals.iter().zip(&q.goals) {
                let goal = world.goals().get(raw).unwrap();
                assert!(goal.is_active);
                assert_eq!((goal.action, goal.id, goal.path_attempts), (base.action, base.id, base.path_attempts));
                assert_eq!((goal.creation_time, goal.start_time, goal.b1c, goal.b1d), (2, 5, true, true));
                assert_eq!(goal.kind, body.saved_body().0);
            }
        }
        let queue = worker.owned_goal_queue(2).unwrap();
        assert!(
            matches!(&world.goals().get(queue.goals[1]).unwrap().state,GoalKind::Gather(g) if g.resource==Held::Saved(7) && g.storage==Held::Saved(u32::MAX))
        );
        assert!(saved.stage_queues(&mut world, owner).is_err());
        assert_eq!(world.goals().len(), 5);
    }

    #[test]
    fn foreign_order_in_last_queue_rejects_entire_unit() {
        let mut world = World::new();
        let (owner, handle) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let mut saved = orders();
        let NativeOrder::Gather(g) = &mut saved.queues[2].goals[1].1 else { panic!() };
        g.resource = Held::Object(handle);
        assert_eq!(saved.stage_queues(&mut world, owner), Err("invalid saved goal links"));
        assert!(world.goals().is_empty());
        assert_eq!(world.units().get(owner).unwrap().goal_queue_count(), 0);
        assert_eq!(world.units().holders(owner), Some(1));
    }

    fn complex(world: &mut World, id: u32) -> (UnitId, u64) {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.rts.unit_id = id;
        unit.rts.tile_xy = Some([8, 3]);
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().register_saved_id(SavedUnitId::new(id), key);
        world.unit_ids.register(id, handle);
        (key, handle.raw_u64())
    }

    #[test]
    fn repair_retains_each_target_once_and_selects_the_first_nonautomatic_order() {
        let mut saved = orders();
        let NativeOrder::Location(first) = &mut saved.queues[0].goals[0].1 else { panic!() };
        first.auto_waypoint = true;
        let last = *first;
        saved.queues[2].goals.remove(0);
        let NativeOrder::Gather(gather) = &mut saved.queues[2].goals[0].1 else { panic!() };
        gather.storage = Held::Saved(21);
        saved.queues[2].goals.push((GoalBase { id: 55, ..Default::default() }, NativeOrder::Location(last)));
        let mut world = World::new();
        let (owner, attacker) = complex(&mut world, 7);
        let (target, victim) = complex(&mut world, 21);
        saved.stage_queues(&mut world, owner).unwrap();
        assert!(repair_queues(&mut world, owner, SaveVersion::CURRENT).unwrap());
        let worker = world.units().get(owner).unwrap();
        let queue = &worker.owned_goal_queue(0).unwrap().goals;
        assert_eq!(worker.complex.goal_state, queue[0]);
        assert_eq!(worker.complex.active_goal, queue[1]);
        let GoalKind::AttackUnit(attack) = world.goals().kind_state(queue[1]).unwrap() else { panic!() };
        assert_eq!([attack.attacker, attack.target], [attacker, victim].map(UnitHandle::from_u64));
        assert_eq!((attack.saved, attack.tile), (None, [8, 3]));
        let order = worker.owned_goal_queue(2).unwrap().goals[0];
        let GoalKind::Gather(gather) = world.goals().kind_state(order).unwrap() else { panic!() };
        assert_eq!(gather.handles(), (UnitHandle::from_u64(attacker), UnitHandle::from_u64(victim)));
        assert_eq!(world.units().holders(owner), Some(2));
        assert_eq!(world.units().holders(target), Some(3));
    }

    #[test]
    fn absent_gather_resource_clears_both_motion_flags_and_missing_attack_target_fails() {
        let mut saved = orders();
        let mut world = World::new();
        let (owner, _) = complex(&mut world, 7);
        let mut queue = saved.queues.pop().unwrap();
        queue.goals.remove(0);
        let NativeOrder::Gather(gather) = &mut queue.goals[0].1 else { panic!() };
        gather.resource = Held::Saved(u32::MAX);
        gather.gathering = true;
        gather.waiting = true;
        saved.queues = vec![queue];
        saved.stage_queues(&mut world, owner).unwrap();
        assert!(!repair_queues(&mut world, owner, SaveVersion::CURRENT).unwrap());
        let goal = world.units().get(owner).unwrap().complex.goal_state.unwrap();
        let GoalKind::Gather(g) = &world.goals().get(goal).unwrap().state else { panic!() };
        assert_eq!((g.resource, g.storage, g.gathering, g.waiting), (Held::None, Held::None, false, false));
        let (other, _) = complex(&mut world, 8);
        orders().stage_queues(&mut world, other).unwrap();
        assert!(repair_queues(&mut world, other, SaveVersion::CURRENT).is_err());
        assert!(world.units().get(other).unwrap().complex.goal_state.is_none());
    }

    #[test]
    fn production_repair_uses_the_installed_task_and_keeps_ordered_duplicate_flags() {
        use crate::{
            ids::{ClassId, PlayerId},
            units::cu_records::production_entry,
            world::{Player, UnitClass},
        };
        let mut world = World::new();
        let (key, _) = complex(&mut world, 7);
        let seat = PlayerId::new(1).unwrap();
        let tech = world.tech_mut();
        tech.begin_database();
        let tree = tech.new_tree();
        let epoch = tech.prepare_epoch(tree, 0);
        let node = tech.prepare_node(epoch);
        let data = &mut tech.node_data_mut(node).unwrap().fields;
        data.id = TechnologyId::new(18);
        data.unit_class = Some(crate::ids::ClassId::new(77));
        tech.fields_mut(node).is_allowed = true;
        tech.index_database_node(epoch, 0, node);
        tech.finish_database(tree, 1);
        let mut player = Box::new(Player::new());
        player.objects.technologies = Some(tree);
        world.set_player(seat, player);
        let class = ClassId::new(2);
        world.unit_classes_mut().insert(class, UnitClass::new());
        let producer = world.units_mut().get_mut(key).unwrap();
        producer.rts.player = Some(seat);
        producer.unit.unit_class = Some(class);
        producer.complex.current_research = Some(TechnologyId::new(18));
        producer.complex.production_time = 61;
        let first = production_entry(TechnologyId::new(18), 1);
        let second = production_entry(TechnologyId::new(18), 0);
        producer.complex.build_queue = vec![
            production_entry(TechnologyId::new(19), 0),
            first,
            production_entry(TechnologyId::new(200000), 1),
            second,
        ];
        repair_research(&mut world, key).unwrap();
        let repaired = &world.units().get(key).unwrap().complex;
        assert_eq!((repaired.current_research, repaired.production_time), (Some(TechnologyId::new(18)), 61));
        assert_eq!(repaired.build_queue, [first, second]);
        assert!(!world.tech().fields(node).is_allowed);

        world.units_mut().get_mut(key).unwrap().complex.current_research = Some(TechnologyId::new(200000));
        repair_research(&mut world, key).unwrap();
        let repaired = &world.units().get(key).unwrap().complex;
        assert_eq!((repaired.current_research, repaired.production_time), (Some(TechnologyId::new(200000)), 61));

        world.units_mut().get_mut(key).unwrap().complex.current_research = Some(TechnologyId::new(19));
        repair_research(&mut world, key).unwrap();
        let repaired = &world.units().get(key).unwrap().complex;
        assert_eq!((repaired.current_research, repaired.production_time), (None, 0));
        assert_eq!(repaired.build_queue, [first, second]);
    }

    #[test]
    fn unbound_native_producer_rejects_before_discarding_its_orders() {
        let mut world = World::new();
        let (key, _) = complex(&mut world, 7);
        let order = crate::units::cu_records::production_entry(TechnologyId::new(42), 1);
        world.units_mut().get_mut(key).unwrap().complex.build_queue.push(order);
        assert_eq!(repair_research(&mut world, key), Err("unbound native producer"));
        assert_eq!(world.units().get(key).unwrap().complex.build_queue, [order]);
    }
}
