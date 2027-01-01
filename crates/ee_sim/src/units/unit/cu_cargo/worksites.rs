//! What a worker is told to build or repair.

use super::*;

#[derive(Clone, Copy)]
struct BuildTarget;

impl crate::units::cu_records::RecordQuery for BuildTarget {
    type Value = Option<Option<UnitHandle>>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let id = crate::units::rec::unit_in(world, unit)?.complex.goal_state?;
        let goal = world.goals().get(id)?;
        if goal.kind != crate::unit_ids::EEUnitGoalKind::kGoalBuildRepair {
            return None;
        }
        Some(match &goal.state {
            crate::world::GoalKind::Build(b) => b.target(),
            _ => None,
        })
    }
    #[cfg(test)]
    fn recorded(
        self,
        _: Option<u64>,
        mut read: impl FnMut(crate::units::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use crate::units::cu_records::Trace;
        (read(Trace::GoalIsBuild, 0, 0) != 0).then(|| UnitHandle::from_u64(read(Trace::BuildGoalTarget, 0, 0) as u64))
    }
}

/// Shift orders move worksites into the main queue. An interruption drops
/// that queue, so these paid sites have to go back to the worker's own list.
#[derive(Clone, Copy)]
struct WaitingTargets;

impl crate::units::cu_records::RecordQuery for WaitingTargets {
    type Value = Vec<UnitHandle>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let queue = crate::units::rec::unit_in(world, unit).and_then(|u| u.owned_goal_queue(0));
        let waiting = queue.map_or(&[][..], |q| q.goals.get(1..).unwrap_or_default());
        let target = |goal: &Option<_>| match world.goals().kind_state(*goal)? {
            crate::world::GoalKind::Build(b) => b.target(),
            _ => None,
        };
        waiting.iter().filter_map(target).collect()
    }
    #[cfg(test)]
    fn recorded(self, _: Option<u64>, _: impl FnMut(crate::units::cu_records::Trace, u64, i64) -> i64) -> Self::Value {
        Vec::new()
    }
}

/// Retain a new queue entry before storing the link. A repair moves an
/// existing entry without taking another holder.
trait BuildQueue {
    fn query<Q: crate::units::cu_records::RecordQuery>(&mut self, query: Q) -> Q::Value;
    fn hold(&mut self, target: Option<UnitHandle>);
    fn edit(&mut self, change: Change);

    fn save_current(&mut self) {
        for target in self.query(WaitingTargets).into_iter().rev().map(Some) {
            if self.query(Query::BuildQueueIndex(target)) < 0 {
                self.hold(target);
                self.edit(Change::Link(Link::PrependTarget, target));
            }
        }
        if let Some(current) = self.query(BuildTarget) {
            self.hold(current);
            self.edit(Change::Link(Link::PrependTarget, current));
        }
    }

    fn prioritize(&mut self, target: Option<UnitHandle>) {
        let at = self.query(Query::BuildQueueIndex(target));
        if at < 0 {
            self.hold(target);
        } else {
            self.edit(Change::Field(Field::RemoveTarget(at as usize)));
        }
        self.edit(Change::Link(Link::PrependTarget, target));
        self.edit(Change::Field(Field::ClearShiftQueued));
    }

    fn append(&mut self, target: Option<UnitHandle>) {
        if self.query(Query::BuildQueueIndex(target)) < 0 {
            self.hold(target);
            self.edit(Change::Link(Link::AppendTarget, target));
        }
    }
}

impl BuildQueue for UnitStep<'_> {
    fn query<Q: crate::units::cu_records::RecordQuery>(&mut self, query: Q) -> Q::Value {
        query.resolve(self.world, self.handle)
    }
    fn hold(&mut self, target: Option<UnitHandle>) {
        UnitStep::for_tick(self.world, target).retain();
    }
    fn edit(&mut self, change: Change) {
        self.change(change);
    }
}

#[cfg(test)]
impl<H: CuHost + ?Sized> BuildQueue for (&mut H, Option<UnitHandle>) {
    fn query<Q: crate::units::cu_records::RecordQuery>(&mut self, query: Q) -> Q::Value {
        let sim_world = &mut crate::World::new();
        self.0.read_record(self.1, query, sim_world)
    }
    fn hold(&mut self, target: Option<UnitHandle>) {
        let sim_world = &mut crate::World::new();
        self.0.reference_other(self.1, target, sim_world);
    }
    fn edit(&mut self, change: Change) {
        let sim_world = &mut crate::World::new();
        self.0.write_record(self.1, change, sim_world);
    }
}

/// Group orders follow the selected part to its worker. Farm assignments
/// and direct calls already name the worker. Resolve both IDs in the same
/// edit that retains the target or saves the interrupted repair.
#[derive(Clone, Copy)]
pub(in crate::units) enum BuildOrder {
    Direct { unit: Option<UnitHandle>, target: Option<UnitHandle> },
    Live { unit: u32, target: u32 },
    Linked { part: u32, target: u32 },
}

pub(super) enum BuildAction {
    Append,
    Repair,
    AfterDelivery,
    Prioritize,
}

pub(super) struct Repair {
    pub(super) worker: Option<UnitHandle>,
    pub(super) target: Option<UnitHandle>,
    pub(super) finished: Option<(super::super::goals::QueuePass, Option<super::super::goals::Callback>)>,
}

impl BuildOrder {
    fn source(self) -> super::super::step::StepUnit {
        use super::super::step::StepUnit;
        match self {
            Self::Direct { unit, .. } => StepUnit::Handle(unit),
            Self::Live { unit, .. } => StepUnit::Live(unit),
            Self::Linked { part, .. } => StepUnit::Live(part),
        }
    }

    pub(super) fn prepare(self, step: UnitStep<'_>, action: BuildAction) -> Option<Repair> {
        let part = step.handle;
        let worker = if matches!(self, Self::Linked { .. }) {
            super::super::rec::complex_of(step.world, Some(part?))
        } else {
            part
        };
        let target = match self {
            Self::Direct { target, .. } => target,
            Self::Live { target, .. } | Self::Linked { target, .. } => {
                super::super::ffi::UnitLookup::Live.resolve_in(step.world, target)
            }
        };
        let mut queue = UnitStep::for_tick(step.world, worker);
        match action {
            BuildAction::Append => {
                queue.append(target);
                if matches!(self, Self::Linked { .. }) {
                    super::super::eu_more::record::UnitEdit::QueueShiftBuild.apply_in(queue.world, part);
                }
                None
            }
            BuildAction::Repair | BuildAction::AfterDelivery => {
                if matches!(action, BuildAction::Repair) {
                    queue.save_current();
                    // Pending outputs can change the queue before DropFinishedGoals.
                    if queue.world.has_outputs() {
                        return Some(Repair { worker, target, finished: None });
                    }
                }
                let finished = super::super::goals::QueuePass::begin_finished(queue.world, worker);
                Some(Repair { worker, target, finished: Some(finished) })
            }
            BuildAction::Prioritize => {
                queue.prioritize(target);
                None
            }
        }
    }

    pub(super) fn issue(self, world: &mut crate::World, action: BuildAction) -> Option<Repair> {
        self.prepare(UnitStep::resolve(world, self.source()), action)
    }

    #[cfg(not(test))]
    pub(in crate::units) fn append(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) {
        self.run(&mut super::super::cu_body::game::Game::for_owner(owner), BuildAction::Append, sim_world);
    }

    #[cfg(not(test))]
    pub(in crate::units) fn repair(self, h: &mut (impl CuHost + ?Sized), sim_world: &mut crate::World) {
        self.run(h, BuildAction::Repair, sim_world);
    }

    #[cfg(not(test))]
    pub(super) fn run(mut self, h: &mut (impl CuHost + ?Sized), mut action: BuildAction, sim_world: &mut crate::World) {
        while let Some(Repair { worker, target, finished }) =
            h.world_owner().update_in(sim_world, |world| self.issue(world, action))
        {
            // Callbacks can replace either saved ID. Keep the resolved
            // handles, but re-read queue contents after each interruption.
            self = Self::Direct { unit: worker, target };
            let Some((pass, callback)) = finished else {
                action = BuildAction::AfterDelivery;
                continue;
            };
            pass.resume(h.world_owner(), worker, callback, sim_world);
            // Clearing the current goal starts the next one. A hunt's gather
            // order or old waypoints would then run before the new site.
            super::super::goals::drop_waiting_orders(h.world_owner(), worker, sim_world);
            interrupt_worker(h, worker, sim_world);
            action = BuildAction::Prioritize;
        }
    }
}

/// `OrderRepair(target)`: save the current target before interrupting its goal.
/// The callbacks may change the queue, so resolve the target's index afterwards.
pub fn order_repair<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    {
        (&mut *h, unit).save_current();
        h.drop_finished_goals(unit, sim_world);
        interrupt_worker(h, unit, sim_world);
        (h, unit).prioritize(target);
    }
    #[cfg(not(test))]
    BuildOrder::Direct { unit, target }.repair(h, sim_world);
}

fn interrupt_worker<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    h.clear_goals(unit, sim_world);
    h.start_action(unit, EEUnitActionID::kActionIdle, sim_world);
    h.action_changed(unit, sim_world);
}

/// `AddBuildTarget(target)`: append unless already queued.
pub fn add_build_target<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    (h, unit).append(target);
    #[cfg(not(test))]
    BuildOrder::Direct { unit, target }.run(h, BuildAction::Append, sim_world);
}

/// `AddContact(other)`: `other` added to the contacts unless there.
pub(in crate::units) fn add_contact_in(world: &mut crate::World, unit: Option<UnitHandle>, other: Option<UnitHandle>) {
    let Some(peer) = other else { return };
    if Query::ContactMissing(other).get(world, unit) != 0 {
        super::super::step::UnitStep::for_tick(world, other).retain();
        Change::Field(Field::AddContact(peer)).apply(world, unit);
    }
}

#[cfg(test)]
pub fn add_contact<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let Some(peer) = other else { return };
    if h.read_record(unit, Query::ContactMissing(other), sim_world) != 0 {
        h.reference_other(unit, other, sim_world);
        h.write_record(unit, Change::Field(Field::AddContact(peer)), sim_world);
    }
}

#[cfg(test)]
mod waiting_tests {
    use super::*;
    use crate::unit_ids::EEUnitGoalKind;
    use crate::units::cu_records::RecordQuery;
    use crate::units::kinds::ObjectKind;

    #[test]
    fn waiting_targets_are_the_sites_behind_the_current_goal() {
        let mut world = crate::World::new();
        world.goals_mut().enable_fixture_orders();
        let mut add = |complex| {
            let mut unit = Box::new(crate::world::Unit::new(complex));
            unit.rts.is_valid = true;
            unit.rts.object_kind = if complex { ObjectKind::ComplexUnit } else { ObjectKind::Unit };
            world.units_mut().insert(unit, false)
        };
        let ((id, worker), (_, a), (_, b)) = (add(true), add(false), add(false));
        let build = |world: &mut crate::World, target| {
            crate::units::goal_obj::GoalSeed::Build { player: None, target: Some(target) }.insert_in(world, false)
        };
        let (first, second) = (build(&mut world, a), build(&mut world, b));
        let walk = Some(world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0));
        assert!(WaitingTargets.resolve(&world, Some(worker)).is_empty());
        let unit = world.units_mut().get_mut(id).unwrap();
        crate::units::goals::grow_unit_goal_queues(unit, 1);
        unit.owned_goal_queue_mut(0).unwrap().goals = vec![first, walk, second];
        assert_eq!(WaitingTargets.resolve(&world, Some(worker)), [b]);
    }
}
