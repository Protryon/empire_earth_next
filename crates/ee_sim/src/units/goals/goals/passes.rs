//! The pass over a unit's queue, step by step, and the links it sets.

use super::*;

/// Use one clock sample across all queues, including those added by releases.
pub(in crate::units) fn tick(
    owner: &dyn crate::world::game_hooks::GameWorld,
    queries: &UnitQueries,
    sim_world: &mut crate::World,
) {
    QueuePass::new(0, Phase::Tick).run(owner, queries.unit, sim_world);
}

// ---- the unit's goal calls (EEComplexUnit's GetQueuedGoal, RefreshGoals, RefreshActiveGoal, SetGoal,
// DropUnsuitedGoals over its queues and its goal_state and active_goal)

pub(crate) fn auto_waypoint_in(goals: &crate::world::goal::Goals, goal: impl Into<Option<GoalId>>) -> bool {
    goals.get(goal).is_some_and(automatic_location)
}

fn automatic_location(record: &crate::world::Goal) -> bool {
    use crate::world::goal::GoalKind;
    record.kind == EEUnitGoalKind::kGoalLocation && matches!(&record.state, GoalKind::Location(l) if l.auto_waypoint)
}

#[derive(Clone, Copy)]
pub(super) enum End {
    Front,
    Back,
}

impl End {
    fn select(self, queue: &EeUnitsGoalQueue) -> Option<Option<GoalId>> {
        match self {
            Self::Front => queue.goals.first(),
            Self::Back => queue.goals.last(),
        }
        .copied()
    }

    pub(super) fn pop(self, queue: &mut EeUnitsGoalQueue) {
        match self {
            Self::Front if !queue.goals.is_empty() => {
                queue.goals.remove(0);
            }
            Self::Back => {
                queue.goals.pop();
            }
            Self::Front => {} // A destructor already emptied the queue.
        }
    }
}

/// Operations are local until an external goal body must run. The next phase
/// describes what remains after it returns, without retaining arena records.
pub(super) enum Phase {
    RequireQueue,
    RequireListed {
        complex_only: bool,
    },
    Missing,
    Abandon(usize),
    Cancel,
    RemoveCancelled,
    Reselect,
    Clear,
    Clearing {
        pass: ClearPass,
        tick: Option<u32>,
    },
    Tick,
    Scan(u32),
    Set {
        goal: Option<GoalId>,
        keep: bool,
    },
    Replace(Option<GoalId>),
    /// Drop every order behind the front one, newest first, then replace the
    /// front with `goal` or, without one, leave it running.
    Truncate {
        goal: Option<GoalId>,
    },
    DropTail {
        goal: Option<GoalId>,
    },
    Insert {
        goal: Option<GoalId>,
        end: End,
        refresh_missing: bool,
    },
    ForcedMove([f32; 3]),
    Pop(End),
    Check {
        popped: bool,
    },
    DropUnsuited,
    Finished {
        start_all: bool,
    },
    DropFinished {
        start_all: bool,
    },
    Advance {
        start_all: bool,
    },
    Relink(LinkUpdate),
    Done,
}

pub(in crate::units) enum Callback {
    Abandon(goal_obj::GoalCall),
    StartOrCancel { suits: goal_obj::GoalCall, goal: Option<GoalId> },
    Delete(goal_obj::PendingDelete),
    Bind { call: goal_obj::GoalCall, owner: Option<UnitHandle> },
    Suits(goal_obj::GoalCall),
    TryStart { suits: goal_obj::GoalCall, goal: GoalId },
}

pub(super) enum AfterQueue {
    Done,
    Enable,
    Flight(EEUnitActionID),
    Passenger { building: UnitHandle, refresh: bool, rally: Option<super::super::ucb_release::Rally> },
}

pub(in crate::units) struct QueuePass {
    pub(super) index: usize,
    pub(super) phase: Phase,
    pub(super) remove: Option<End>,
    pub(super) released: Option<GoalId>,
    pub(super) after: AfterQueue,
}

impl QueuePass {
    pub(super) fn new(index: usize, phase: Phase) -> Self {
        Self { index, phase, remove: None, released: None, after: AfterQueue::Done }
    }

    /// Host order commands refresh both goal links even if the requested
    /// slot is absent. Ordinary QueueGoal leaves the links alone on failure.
    pub(super) fn append(entry: QueueEntry, refresh_missing: bool) -> Self {
        Self::new(entry.index, Phase::Insert { goal: entry.goal, end: End::Back, refresh_missing })
    }

    pub(in crate::units) fn flight(goal: GoalId) -> Self {
        Self {
            after: AfterQueue::Flight(EEUnitActionID::kActionInvalid),
            ..Self::new(0, Phase::Set { goal: Some(goal), keep: false })
        }
    }

    pub(in crate::units) fn command(&self) -> EEUnitActionID {
        let AfterQueue::Flight(command) = self.after else { unreachable!("flight order") };
        command
    }

    #[cfg(not(test))]
    pub(in crate::units) fn clear_passenger(
        owner: &dyn crate::world::game_hooks::GameWorld,
        (cargo, building): (Option<UnitHandle>, Option<UnitHandle>),
        refresh: bool,
        rally: Option<super::super::ucb_release::Rally>,
        sim_world: &mut crate::World,
    ) -> Option<super::super::ucb_release::Rally> {
        if !refresh && rally.is_none() {
            return None;
        }
        let building = building?;
        let pass = Self { after: AfterQueue::Passenger { building, refresh, rally }, ..Self::new(0, Phase::Clear) };
        let AfterQueue::Passenger { rally, .. } = pass.run(owner, cargo, sim_world).after else {
            unreachable!("passenger order")
        };
        rally
    }

    pub(in crate::units) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: impl UnitAddress,
        sim_world: &mut crate::World,
    ) -> Self {
        self.run_for(owner, unit, sim_world).1
    }

    /// An interrupted repair keeps its old target before refreshing the goal
    /// links. Only goal callbacks need to leave the worker's edit.
    pub(in crate::units) fn begin_finished(
        world: &mut crate::World,
        unit: impl crate::ids::UnitHandleKey,
    ) -> (Self, Option<Callback>) {
        let mut pass = Self::new(0, Phase::Finished { start_all: false });
        let callback = unit.key().and_then(|unit| pass.advance(world, unit));
        (pass, callback)
    }

    pub(in crate::units) fn resume(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: impl crate::ids::UnitHandleKey,
        mut pending: Option<Callback>,
        sim_world: &mut crate::World,
    ) -> Self {
        let Some(unit) = unit.key() else { return self };
        while let Some(callback) = pending {
            match callback {
                Callback::Abandon(call) => {
                    call.invoke_in(owner, crate::units::rust_goal::GoalArgs::Unit(Some(unit)), sim_world);
                }
                Callback::StartOrCancel { suits, goal } => {
                    if suits.invoke_in(owner, crate::units::rust_goal::GoalArgs::Unit(Some(unit)), sim_world) != 0 {
                        goal_obj::invoke_in(
                            owner,
                            goal,
                            GoalAction::Start,
                            crate::units::rust_goal::GoalArgs::Unit(Some(unit)),
                            sim_world,
                        );
                    } else {
                        self.phase = Phase::Cancel;
                    }
                }
                Callback::Delete(delete) => self.released = Some(delete.release(owner, sim_world)),
                Callback::Bind { call, owner: recipient } => {
                    call.invoke_in(owner, crate::units::rust_goal::GoalArgs::Unit(recipient), sim_world);
                }
                Callback::Suits(call) => {
                    if call.invoke_in(owner, crate::units::rust_goal::GoalArgs::Unit(Some(unit)), sim_world) == 0 {
                        self.phase = Phase::DropUnsuited;
                    }
                }
                Callback::TryStart { suits, goal } => {
                    if suits.invoke_in(owner, crate::units::rust_goal::GoalArgs::Unit(Some(unit)), sim_world) != 0 {
                        // Suits can change the goal body. Resolve Start only now.
                        goal_obj::invoke_in(
                            owner,
                            goal,
                            GoalAction::Start,
                            crate::units::rust_goal::GoalArgs::Unit(Some(unit)),
                            sim_world,
                        );
                    }
                }
            }
            pending = (&mut self).commit_in(owner, unit, sim_world);
        }
        self
    }
}

/// An impact replaces the projectile's order. A defender keeps its
/// previous order behind the response, including a pursuit to a location.
pub(crate) enum CombatOrder {
    Cast { target: Option<UnitHandle>, tile: [i32; 2], technology: TechnologyId },
    Launch { target: Option<UnitHandle>, point: [f32; 3] },
    Ground { point: [f32; 3], flag: bool },
    SwitchToGround { point: [f32; 3], previous: Option<GoalId> },
    Attack { target: Option<UnitHandle>, flag: bool },
    ForcedMove([f32; 3]),
    Retaliate { target: Option<UnitHandle>, location: Option<[f32; 3]> },
}

#[must_use]
pub(crate) struct PendingCombatOrder {
    unit: Option<UnitHandle>,
    pub(super) goal: GoalId,
    pass: QueuePass,
    pub(super) callback: Option<Callback>,
}

impl PendingCombatOrder {
    pub(in crate::units) fn install(
        world: &mut crate::World,
        unit: Option<UnitHandle>,
        goal: GoalId,
        keep: bool,
    ) -> Self {
        let mut pass = QueuePass::new(0, Phase::Set { goal: Some(goal), keep });
        let callback = unit.and_then(|unit| pass.advance(world, unit));
        Self { unit, goal, pass, callback }
    }

    pub(crate) fn needs_callback(&self) -> bool {
        self.callback.is_some()
    }

    pub(crate) fn finish(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> GoalId {
        self.pass.resume(owner, self.unit, self.callback, sim_world);
        self.goal
    }
}

impl CombatOrder {
    /// Bind the new goal and start the queue transition before yielding to
    /// an old goal's destructor. A launcher may be a part of a larger unit.
    pub(crate) fn begin(self, world: &mut crate::World, unit: Option<UnitHandle>) -> PendingCombatOrder {
        use super::super::goal_obj::GoalSeed;
        let unit = if matches!(self, Self::Launch { .. }) { super::super::rec::complex_of(world, unit) } else { unit };
        let attack = |target| GoalSeed::Attack { attacker: unit, target, convert: false };
        let keep = matches!(self, Self::Retaliate { .. });
        let (seed, flag) = match self {
            Self::Cast { target, tile, technology } => {
                (GoalSeed::Cast(super::super::calamity::Cast::new(unit, target, tile, technology)), true)
            }
            Self::Launch { target: None, point } => (GoalSeed::Ground(point), false),
            Self::Ground { point, flag } => (GoalSeed::Ground(point), flag),
            // A location handler can retire the source goal. Sample the flag
            // from the original generation immediately before allocation.
            Self::SwitchToGround { point, previous } => {
                (GoalSeed::Ground(point), goal_obj::goal_b1c_in(world, previous))
            }
            Self::Retaliate { location: Some(location), .. } => (
                GoalSeed::Location(super::super::location::EeUnitsLocationGoal { location, ..Default::default() }),
                false,
            ),
            Self::Attack { target, flag } => (attack(target), flag),
            Self::ForcedMove(location) => (
                GoalSeed::Location(super::super::location::EeUnitsLocationGoal {
                    location,
                    forced_move: true,
                    ..Default::default()
                }),
                true,
            ),
            Self::Launch { target, .. } | Self::Retaliate { target, .. } => (attack(target), false),
        };
        let goal = seed.insert_in(world, flag).expect("combat goals accept absent targets");
        PendingCombatOrder::install(world, unit, goal, keep)
    }

    pub(crate) fn assign(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        self.commit_in(owner, unit, sim_world).finish(owner, sim_world);
    }
}

impl RecordUpdate<Option<UnitHandle>> for CombatOrder {
    type Output = PendingCombatOrder;
    fn apply(self, world: &mut crate::World, unit: Option<UnitHandle>) -> Self::Output {
        self.begin(world, unit)
    }
}

/// Choose and install a worker's order in one edit. Hunting keeps the
/// previous gather goal, while mining and farming replace the front goal.
/// Only queue callbacks (including old goal destruction) suspend the edit.
pub(in crate::units) enum WorkerOrder<'a> {
    Hunt { worker: UnitHandle, goal: GoalId, resource: UnitHandle },
    Mine { search: &'a mut super::super::gather_world::MineSearch, resource: Option<UnitHandle> },
    Gather { worker: UnitHandle, resource: Option<UnitHandle>, storage: Option<UnitHandle> },
    ScoutFish { worker: UnitHandle, goal: GoalId },
}

impl goal_obj::GoalMutation for WorkerOrder<'_> {
    type Pending = Option<(UnitHandle, QueuePass, Option<Callback>)>;

    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        use super::super::goal_obj::GoalSeed;
        let (worker, goal, keep) = match self {
            Self::Hunt { worker, goal, resource } => {
                super::super::uc_body::UnitEdit::PhysicsAction(0).apply_in(world, worker);
                let arg = goal_obj::goal_b1c_in(world, goal);
                let target = crate::world::UnitView::from_world_handle(world, resource).expect("a unit handle");
                if target.hit_points() <= 0
                    || super::super::rec::unit_and_class_in(world, worker).and_then(|(_, class)| class).is_none_or(
                        |class| super::super::script::class_action(world, class, Self::HUNT_ACTION).is_none(),
                    )
                {
                    return None;
                }
                let attack = GoalSeed::Attack { attacker: Some(worker), target: Some(resource), convert: false };
                (worker, attack.insert_in(world, arg)?, true)
            }
            Self::Mine { search, resource } => {
                let goal = search.try_resource(super::super::step::UnitStep::for_tick(world, resource))?;
                (search.worker, goal, false)
            }
            Self::Gather { worker, resource, storage } => {
                (worker, GoalSeed::Gather { resource, storage }.insert_in(world, false)?, false)
            }
            Self::ScoutFish { worker, goal } => {
                if !super::super::explore::can_scout_fish(world, worker, goal) {
                    return None;
                }
                (worker, GoalSeed::ScoutFish.insert_in(world, false)?, false)
            }
        };
        let mut pass = QueuePass::new(0, Phase::Set { goal: Some(goal), keep });
        let pending = pass.advance(world, worker);
        Some((worker, pass, pending))
    }
}

impl WorkerOrder<'_> {
    pub(in crate::units) const HUNT_ACTION: EEUnitActionID = EEUnitActionID::kActionInitialAttackState;
    pub(in crate::units) fn assign(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> bool {
        use super::super::goal_obj::GoalMutation;
        let Some((worker, pass, pending)) = self.commit_for(owner, sim_world) else { return false };
        pass.resume(owner, worker, pending, sim_world);
        true
    }
}

/// Resolve an order once, in the edit that begins replacing the queue.
/// A destructor can rebind the ID, but the remaining steps still belong to
/// the original handle.
impl<U: UnitAddress> goal_obj::GoalMutation for (U, &mut QueuePass) {
    type Pending = Option<(UnitHandle, Option<Callback>)>;

    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let (source, pass) = self;
        let Some(unit) = source.handle(world) else {
            pass.phase = Phase::Missing;
            return None;
        };
        Some((unit, pass.apply(world, unit)))
    }
}

/// Install a player's immediate order. It replaces the whole queue: without
/// a Shift key, the waypoints of the previous order must not resume after it.
#[cfg(not(test))]
pub(in crate::units) fn set_order_goal(
    owner: &dyn crate::world::game_hooks::GameWorld,
    id: u32,
    goal: GoalId,
    sim_world: &mut crate::World,
) {
    QueuePass::new(0, Phase::Truncate { goal: Some(goal) }).run_for(owner, UnitQueries::order(id).unit, sim_world);
}

/// Drop the orders waiting behind the current one.
#[cfg(not(test))]
pub(crate) fn drop_waiting_orders(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    QueuePass::new(0, Phase::Truncate { goal: None }).run(owner, unit, sim_world);
}

#[cfg(not(test))]
pub(in crate::units) fn clear_order_queue(
    owner: &dyn crate::world::game_hooks::GameWorld,
    id: u32,
    index: usize,
    sim_world: &mut crate::World,
) {
    QueuePass::new(index, Phase::Clear).run_for(owner, UnitQueries::order(id).unit, sim_world);
}

impl QueuePass {
    pub(in crate::units) fn run_for(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        source: impl UnitAddress,
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, Self) {
        use super::super::goal_obj::GoalMutation;
        let Some((unit, pending)) = (source, &mut self).commit_for(owner, sim_world) else { return (None, self) };
        (Some(unit), self.resume(owner, unit, pending, sim_world))
    }
}

#[cfg(not(test))]
#[derive(Clone, Copy)]
pub(crate) enum QueueActor {
    Live(u32),
    Handle(Option<UnitHandle>),
    /// Cleanup follows the list length, including slots without an owned queue.
    Listed {
        unit: Option<UnitHandle>,
        complex_only: bool,
    },
}

impl QueuePass {
    /// Cancellation starts in the final resource edit. A released spell
    /// restores the unit only after the last goal has finished running.
    pub(in crate::units) fn begin_cancel(
        step: super::super::step::UnitStep<'_>,
        index: usize,
        enable: bool,
    ) -> (Option<UnitHandle>, Self, Option<Callback>) {
        let mut pass = Self::new(index, Phase::Cancel);
        if enable {
            pass.after = AfterQueue::Enable;
        }
        let unit = step.handle;
        let callback = unit.and_then(|unit| (&mut pass).apply(step.world, unit));
        (unit, pass, callback)
    }

    pub(in crate::units) fn abandon(index: usize) -> Self {
        Self::new(index, if index == 0 { Phase::Abandon(0) } else { Phase::Clear })
    }

    #[cfg(not(test))]
    pub(in crate::units) fn clear_order(
        owner: &dyn crate::world::game_hooks::GameWorld,
        id: u32,
        index: usize,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        Self::abandon(index).run_for(owner, UnitQueries::order(id).unit, sim_world).0
    }

    #[cfg(not(test))]
    pub(in crate::units) fn clear_existing(
        owner: &dyn crate::world::game_hooks::GameWorld,
        source: QueueActor,
        index: usize,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        let (unit, pass) = match source {
            QueueActor::Live(id) => {
                Self::new(index, Phase::RequireQueue).run_for(owner, UnitQueries::order(id).unit, sim_world)
            }
            QueueActor::Handle(unit) => (unit, Self::new(index, Phase::RequireQueue).run(owner, unit, sim_world)),
            QueueActor::Listed { unit, complex_only } => {
                (unit, Self::new(index, Phase::RequireListed { complex_only }).run(owner, unit, sim_world))
            }
        };
        unit.filter(|_| !matches!(pass.phase, Phase::Missing))
    }
}

impl RecordUpdate<UnitHandle> for &mut QueuePass {
    type Output = Option<Callback>;
    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> Self::Output {
        loop {
            if let Some(callback) = self.advance(world, unit) {
                return Some(callback);
            }
            match &mut self.after {
                AfterQueue::Done => {}
                AfterQueue::Enable => super::super::step::UnitStep::for_tick(world, unit).enable(),
                AfterQueue::Flight(command) => {
                    *command = crate::world::UnitView::from_world_handle(world, unit)
                        .map_or(EEUnitActionID::kActionInvalid, |u| u.command_type());
                }
                AfterQueue::Passenger { building, refresh, rally } => {
                    if std::mem::take(refresh) {
                        refresh_both_in(world, unit);
                        *rally = super::super::ucb_release::RallyOrder::first(world, Some(unit));
                        // A rally triggers a second main-queue clear. Let every
                        // destructor finish before sampling the exiting ID.
                        if rally.is_some() {
                            self.phase = Phase::Clear;
                            continue;
                        }
                    } else {
                        let id = world.units().get_by_handle(unit).map_or(0, |u| u.rts.unit_id);
                        super::super::uc_body::UnitEdit::ExitingUnit(id as i32).apply_in(world, *building);
                    }
                }
            }
            return None;
        }
    }
}

impl QueuePass {
    pub(super) fn advance(&mut self, world: &mut crate::World, unit: UnitHandle) -> Option<Callback> {
        if let Some(goal) = self.released.take() {
            goal_obj::dealloc_in(world, goal);
        }
        loop {
            let index = self.index;
            // The destructor sees the old slot. Pop the live end after it
            // returns, even when its callback has replaced that slot.
            if let Some(end) = self.remove.take() {
                if let Some(q) = world.units_mut().get_by_handle_mut(unit).and_then(|u| u.owned_goal_queue_mut(index)) {
                    end.pop(q);
                }
            }
            let queue = world.units().get_by_handle(unit).and_then(|u| u.owned_goal_queue(index));
            let front = queue.and_then(|q| q.goal(0));
            let mut remove = None;
            self.phase = match std::mem::replace(&mut self.phase, Phase::Done) {
                Phase::Done => return None,
                required @ (Phase::RequireQueue | Phase::RequireListed { .. }) => {
                    let present = match required {
                        Phase::RequireListed { complex_only } => world.units().get_by_handle(unit).is_some_and(|u| {
                            (!complex_only || u.rts.object_kind.is_complex()) && index < u.goal_queue_count()
                        }),
                        _ => queue.is_some(),
                    };
                    if !present {
                        self.phase = Phase::Missing;
                        return None;
                    }
                    if index == 0 {
                        Phase::Abandon(0)
                    } else {
                        Phase::Clear
                    }
                }
                Phase::Missing => return None,
                Phase::Abandon(slot) => {
                    // Abandon can insert or remove goals. Read the next live
                    // slot after each callback before taking the clear range.
                    if let Some(goal) = queue.and_then(|q| q.goal(slot)) {
                        self.phase = Phase::Abandon(slot + 1);
                        return Some(Callback::Abandon(goal_obj::GoalCall::from_record(
                            goal,
                            GoalAction::Abandon,
                            world.goals().get(goal),
                        )));
                    }
                    Phase::Clear
                }
                Phase::Cancel => {
                    queue?;
                    if let Some(goal) = front {
                        self.phase = Phase::RemoveCancelled;
                        return Some(Callback::Abandon(goal_obj::GoalCall::from_record(
                            goal,
                            GoalAction::Abandon,
                            world.goals().get(goal),
                        )));
                    }
                    Phase::Relink(LinkUpdate::Both)
                }
                Phase::RemoveCancelled => {
                    remove = Some(End::Front);
                    Phase::Reselect
                }
                Phase::Reselect => {
                    if index == 0 {
                        use super::super::cu_records::{Change, Field};
                        Change::Field(Field::ClearActiveGoal).apply(world, Some(unit));
                    }
                    refresh_both_in(world, unit);
                    if let Some(goal) = front {
                        self.phase = Phase::Relink(LinkUpdate::Both);
                        let suits = goal_obj::GoalCall::from_record(goal, GoalAction::Suits, world.goals().get(goal));
                        return Some(Callback::StartOrCancel { suits, goal });
                    }
                    Phase::Relink(LinkUpdate::Both)
                }
                Phase::Clear => Phase::Clearing { pass: ClearPass { index, slots: 0..queue?.len() }, tick: None },
                Phase::Clearing { mut pass, tick } => {
                    if let Some(delete) = pass.advance(world, unit) {
                        self.phase = Phase::Clearing { pass, tick };
                        return Some(Callback::Delete(delete));
                    }
                    let now = tick?;
                    refresh_both_in(world, unit);
                    self.index += 1;
                    Phase::Scan(now)
                }
                Phase::Tick => Phase::Scan(world.simulation_time_ms()),
                Phase::Scan(now) => {
                    let q = queue?;
                    let running = q.timer.started && !q.is_empty();
                    if running && now >= q.timer.start.wrapping_add(q.timer.time) {
                        Phase::Clearing { pass: ClearPass { index, slots: 0..q.len() }, tick: Some(now) }
                    } else {
                        if running {
                            refresh_both_in(world, unit);
                        }
                        self.index += 1;
                        Phase::Scan(now)
                    }
                }
                Phase::Set { goal, keep } => {
                    queue?;
                    if let Some(old) = front {
                        if keep {
                            let action = crate::world::UnitView::from_world_handle(world, unit)
                                .map_or(EEUnitActionID::kActionInvalid, |u| u.command_type());
                            goal_obj::update_attempts(world.goals_mut(), old, 0, Some(action), false);
                            Phase::Insert { goal, end: End::Front, refresh_missing: true }
                        } else {
                            if index == 0 {
                                world.units_mut().get_by_handle_mut(unit)?.complex.active_goal = None;
                            }
                            Phase::Replace(goal)
                        }
                    } else {
                        Phase::Insert { goal, end: End::Front, refresh_missing: true }
                    }
                }
                Phase::Truncate { goal } => {
                    let queue = queue?;
                    if queue.len() > 1 {
                        self.phase = Phase::DropTail { goal };
                        let last = queue.goal(queue.len() - 1).flatten();
                        if let Some(last) = last {
                            return Some(Callback::Abandon(goal_obj::GoalCall::from_record(
                                Some(last),
                                GoalAction::Abandon,
                                world.goals().get(last),
                            )));
                        }
                        continue;
                    }
                    match goal {
                        Some(_) => Phase::Set { goal, keep: false },
                        None => Phase::Relink(LinkUpdate::Both),
                    }
                }
                Phase::DropTail { goal } => {
                    // Abandon can change the queue. Never pop its only order.
                    if queue?.len() > 1 {
                        remove = Some(End::Back);
                    }
                    Phase::Truncate { goal }
                }
                Phase::Replace(goal) => {
                    if let Some(old) = front {
                        remove = Some(End::Front);
                        if auto_waypoint_in(world.goals(), old) {
                            Phase::Replace(goal)
                        } else {
                            Phase::Insert { goal, end: End::Front, refresh_missing: true }
                        }
                    } else {
                        Phase::Insert { goal, end: End::Front, refresh_missing: true }
                    }
                }
                Phase::ForcedMove(location) => {
                    let record = super::super::location::EeUnitsLocationGoal {
                        location,
                        forced_move: true,
                        ..Default::default()
                    };
                    let goal = goal_obj::GoalSeed::Location(record)
                        .insert_in(world, false)
                        .expect("a location needs no targets");
                    Phase::Set { goal: Some(goal), keep: false }
                }
                Phase::Insert { goal, end, refresh_missing } => {
                    let (at, change) = match end {
                        End::Front => (0, LinkUpdate::Install { goal, main: index == 0 }),
                        End::Back => (usize::MAX, LinkUpdate::Both),
                    };
                    let insert = InsertGoal { index, insertion: Insertion::At(at), goal };
                    match insert.apply(world, unit) {
                        Some((owner, Some(call))) => {
                            self.phase = Phase::Relink(change);
                            return Some(Callback::Bind { call, owner });
                        }
                        None if !refresh_missing => return None,
                        _ => Phase::Relink(change),
                    }
                }
                Phase::Pop(end) => {
                    remove = Some(end);
                    Phase::Done
                }
                Phase::Check { popped } => {
                    if !popped {
                        queue?;
                    }
                    let next = Phase::Relink(if popped { LinkUpdate::Both } else { LinkUpdate::Current });
                    if let Some(goal) = front {
                        self.phase = next;
                        return Some(Callback::Suits(goal_obj::GoalCall::from_record(
                            goal,
                            GoalAction::Suits,
                            world.goals().get(goal),
                        )));
                    }
                    next
                }
                Phase::DropUnsuited => {
                    remove = Some(End::Front);
                    Phase::Check { popped: true }
                }
                Phase::Finished { start_all } => {
                    // A linked goal can lag the queue. Test the link, then remove the front.
                    let linked = world.units().get_by_handle(unit)?.complex.goal_state;
                    if front.is_some() && auto_waypoint_in(world.goals(), linked) {
                        Phase::DropFinished { start_all }
                    } else {
                        Phase::Relink(LinkUpdate::Both)
                    }
                }
                Phase::DropFinished { start_all } => {
                    if front.is_some() {
                        remove = Some(End::Front);
                        Phase::Advance { start_all }
                    } else {
                        Phase::Relink(LinkUpdate::Both)
                    }
                }
                Phase::Advance { start_all } => {
                    let goal = update_links_in(world, unit, LinkUpdate::Current);
                    let record = world.goals().get(goal);
                    let auto = record.is_some_and(automatic_location);
                    let next = if auto { Phase::DropFinished { start_all } } else { Phase::Relink(LinkUpdate::Both) };
                    if let Some(goal) = goal.filter(|_| start_all || !auto) {
                        self.phase = next;
                        let suits = goal_obj::GoalCall::from_record(goal, GoalAction::Suits, record);
                        return Some(Callback::TryStart { suits, goal });
                    }
                    next
                }
                Phase::Relink(change) => {
                    update_links_in(world, unit, change);
                    return None;
                }
            };
            if let Some(end) = remove {
                if let Some(goal) = with_queue_in(world, unit, index, |q| end.select(q)).flatten() {
                    self.remove = Some(end);
                    if let Some(delete) = goal.and_then(|goal| goal_obj::PendingDelete::prepare(world, goal)) {
                        return Some(Callback::Delete(delete));
                    }
                }
            }
        }
    }
}
