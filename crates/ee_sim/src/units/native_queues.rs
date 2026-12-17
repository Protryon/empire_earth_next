//! Install native queue records in a fresh staging world. As in queue Load,
//! the goal holds saved IDs until RepairPointers. Nothing here may run a
//! destructor, retain a target, refresh the active links or start an action.

use super::{NativeComplex, NativeOrder};
use crate::{
    combat::goal_dispatch::GOAL_ATTACK_UNIT,
    ids::UnitId,
    units::{
        build::GOAL_BUILD_REPAIR,
        gather::GOAL_GATHER,
        goals::EeUnitsGoalQueue,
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
}
