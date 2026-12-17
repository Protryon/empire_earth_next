//! Install native queue records in a fresh staging world. As in queue Load,
//! the goal holds saved IDs until RepairPointers. Nothing here may run a
//! destructor, retain a target, refresh the active links or start an action.

use super::{NativeComplex, NativeOrder};
use crate::{
    combat::goal_dispatch::GOAL_ATTACK_UNIT,
    ids::{SavedUnitId, UnitId},
    units::{
        build::GOAL_BUILD_REPAIR,
        dop_records::RecordUpdate,
        dop_repair::Repaired,
        gather::GOAL_GATHER,
        goals::{self, EeUnitsGoalQueue},
        location::GOAL_LOCATION,
        rust_goal::{GoalUpdate, Held, GOAL_EXPLORE},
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
            Self::Attack(a)
                if u32::try_from(a.target).is_ok() && u32::try_from(a.attacker).is_ok() && a.convert <= 1 =>
            {
                Ok(())
            }
            Self::Build(b) if matches!(b.target, Held::Saved(_)) && b.player == 0 && b.class == 0 && b.node == 0 => {
                Ok(())
            }
            Self::Gather(g) if matches!((g.resource, g.storage), (Held::Saved(_), Held::Saved(_))) => Ok(()),
            _ => Err("invalid saved goal links"),
        }
    }

    fn saved_body(&self) -> (u8, GoalKind) {
        match self {
            Self::Location(g) => (GOAL_LOCATION, GoalKind::Location(*g)),
            Self::Explore(g) => (GOAL_EXPLORE, GoalKind::Explore(g.clone())),
            Self::Attack(g) => (GOAL_ATTACK_UNIT, GoalKind::AttackUnit(*g)),
            Self::Build(g) => (GOAL_BUILD_REPAIR, GoalKind::Build(*g)),
            Self::Gather(g) => (GOAL_GATHER, GoalKind::Gather(*g)),
        }
    }
}

impl NativeComplex {
    pub(super) fn stage_queues(&self, world: &mut World, unit: UnitId) -> Result<(), &'static str> {
        let owner = world.units().get(unit).ok_or("missing native queue owner")?;
        if !owner.is_complex_alloc()
            || !owner.goal_queues().is_empty()
            || owner.complex.mGoalState.is_some()
            || owner.complex.mActiveGoal.is_some()
        {
            return Err("native queues require a fresh complex unit");
        }
        let handle = owner.as_handle();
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
                let raw = goals.alloc(kind, false, base.creation_time).to_raw();
                // The saved counter already includes this goal. Return the
                // provisional ID even when allocation wrapped through zero.
                goals.return_load_id(raw);
                GoalUpdate::Restore(*base).apply_in(goals, raw);
                goals.set_kind_state(raw, body);
                staged.goals.push(raw);
            }
            world.units_mut().get_mut(unit).expect("validated owner").push_owned_goal_queue(Box::new(staged));
        }
        Ok(())
    }
}

/// Match the live walk in queue and goal order. The caller owns a private
/// candidate and discards it on failure, including any ghosts already made.
/// The final follow-up flag belongs to the post-effects waypoint trim.
pub(super) fn repair_queues(world: &mut World, unit: UnitId, version: (u32, u32)) -> Result<bool, &'static str> {
    let owner = world.units().get(unit).ok_or("missing native queue owner")?;
    let handle = owner.as_handle();
    let count = owner.goal_queues().len();
    let mut auto = false;
    for index in 0..count {
        let queue =
            world.units().get(unit).and_then(|u| u.owned_goal_queue(index)).ok_or("missing owned native queue")?;
        if queue.unit != handle {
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

fn repair_goal(world: &mut World, goal: u64, version: (u32, u32)) -> Result<(), &'static str> {
    use crate::units::gather::Edit;
    let record = world.goals().get_raw(goal).ok_or("missing native order")?;
    match (record.kind, &record.state) {
        (GOAL_LOCATION, GoalKind::Location(_)) | (GOAL_EXPLORE, GoalKind::Explore(_)) => {}
        (GOAL_BUILD_REPAIR, GoalKind::Build(order)) => {
            if !matches!(order.target, Held::Saved(_)) || crate::units::build::restore(world, goal, version) != 0 {
                return Err("unresolved native construction site");
            }
        }
        (GOAL_ATTACK_UNIT, GoalKind::AttackUnit(order)) => {
            let mut attack = *order;
            let target = u32::try_from(attack.target).map_err(|_| "invalid native attack target")?;
            if target == u32::MAX {
                return Err("missing native attack target");
            }
            attack.target = super::native_target(world, SavedUnitId::new(target), false)?;
            let restore = crate::combat::goal_attack::RestoreAttack {
                goal,
                live: crate::save_versions::EESaveHasLiveState(version.0, version.1),
            };
            if restore.publish(world, attack) != 0 {
                return Err("unresolved native attack target");
            }
        }
        (GOAL_GATHER, GoalKind::Gather(order)) => {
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
                target.link(handle).apply_in(world.goals_mut(), goal);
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
    use crate::{
        units::{build::Build, gather::Gather, goals::GoalTimer, rust_goal::GoalBase},
        world::Unit,
    };

    fn orders() -> NativeComplex {
        let mut queue = NativeQueue { goals: Vec::new(), timer: GoalTimer { start: 12, time: 55, started: true } };
        let saved =
            GoalBase { action: 5010, id: 43, b1c: true, b1d: true, start_time: 5, creation_time: 2, path_attempts: 6 };
        queue.goals.push((saved, NativeOrder::Location(Default::default())));
        queue.goals.push((
            GoalBase { id: 45, ..saved },
            NativeOrder::Attack(crate::combat::goal_attack::EeCombatAttackGoal {
                attacker: 7,
                target: 21,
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
        assert_eq!(worker.goal_queues().len(), 3);
        assert!(worker.complex.mGoalState.is_none() && worker.complex.mActiveGoal.is_none());
        for (index, q) in saved.queues.iter().enumerate() {
            let restored = worker.owned_goal_queue(index).unwrap();
            assert_eq!(restored.unit, handle);
            assert_eq!(restored.timer, q.timer);
            assert_eq!(restored.goals.len(), q.goals.len());
            for (&raw, (base, body)) in restored.goals.iter().zip(&q.goals) {
                let goal = world.goals().get_raw(raw).unwrap();
                assert!(goal.is_active);
                assert_eq!((goal.action, goal.id, goal.path_attempts), (base.action, base.id, base.path_attempts));
                assert_eq!((goal.creation_time, goal.start_time, goal.b1c, goal.b1d), (2, 5, true, true));
                assert_eq!(goal.kind, body.saved_body().0);
            }
        }
        let queue = worker.owned_goal_queue(2).unwrap();
        assert!(
            matches!(&world.goals().get_raw(queue.goals[1]).unwrap().state,GoalKind::Gather(g) if g.resource==Held::Saved(7) && g.storage==Held::Saved(u32::MAX))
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
        assert!(world.units().get(owner).unwrap().goal_queues().is_empty());
        assert_eq!(world.units().holders(owner), Some(1));
    }

    fn complex(world: &mut World, id: u32) -> (UnitId, u64) {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mUnitID = id;
        unit.rts.mTileX = 8;
        unit.rts.mTileY = 3;
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().register_saved_id(SavedUnitId::new(id), key);
        world.unit_ids.register(id, handle as usize);
        (key, handle)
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
        assert!(repair_queues(&mut world, owner, crate::save_versions::CURRENT).unwrap());
        let worker = world.units().get(owner).unwrap();
        let queue = &worker.owned_goal_queue(0).unwrap().goals;
        assert_eq!(worker.complex.mGoalState.unwrap().to_raw(), queue[0]);
        assert_eq!(worker.complex.mActiveGoal.unwrap().to_raw(), queue[1]);
        let GoalKind::AttackUnit(attack) = world.goals().kind_state(queue[1]).unwrap() else { panic!() };
        assert_eq!((attack.attacker, attack.target, attack.tile), (attacker, victim, [8, 3]));
        let order = worker.owned_goal_queue(2).unwrap().goals[0];
        let GoalKind::Gather(gather) = world.goals().kind_state(order).unwrap() else { panic!() };
        assert_eq!(gather.handles(), (attacker, victim));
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
        assert!(!repair_queues(&mut world, owner, crate::save_versions::CURRENT).unwrap());
        let goal = world.units().get(owner).unwrap().complex.mGoalState.unwrap();
        let GoalKind::Gather(g) = &world.goals().get(goal).unwrap().state else { panic!() };
        assert_eq!((g.resource, g.storage, g.gathering, g.waiting), (Held::None, Held::None, false, false));
        let (other, _) = complex(&mut world, 8);
        orders().stage_queues(&mut world, other).unwrap();
        assert!(repair_queues(&mut world, other, crate::save_versions::CURRENT).is_err());
        assert!(world.units().get(other).unwrap().complex.mGoalState.is_none());
    }
}
