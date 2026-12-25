//! A call into a goal.

use super::*;

/// A single operation resolved alongside its owner's goal link. Consume it
/// immediately after releasing the world, before any intervening host call.
pub(in crate::units) struct GoalCall {
    pub(super) goal: Option<GoalId>,
    pub(super) action: GoalAction,
    pub(super) dispatch: Dispatch,
}

impl GoalCall {
    /// Resolve the queue entry and the pointed-to record in one generation.
    /// No reads or callbacks intervene before the resulting call runs.
    #[cfg(test)]
    pub(in crate::units) fn queued(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        (queue, index): (usize, usize),
        action: GoalAction,
        sim_world: &crate::World,
    ) -> Self {
        super::super::unit_queries::UnitQueries { unit, class: None }.inspect_link_for(
            owner,
            |world, unit| {
                let goal = unit.and_then(|u| u.owned_goal_queue(queue)).and_then(|q| q.goal(index)).unwrap_or(None);
                GoalRecord::in_world(world, goal).prepare(goal, action).2
            },
            sim_world,
        )
    }

    /// Resolve exactly one queue entry at a time. Its kind byte and save
    /// action must describe the same goal, even when the handle is stale.
    pub(in crate::units) fn queue_entry(
        owner: &dyn crate::world::game_hooks::GameWorld,
        goal: impl Into<Option<GoalId>>,
        action: GoalAction,
        sim_world: &crate::World,
    ) -> (Option<EEUnitGoalKind>, Self) {
        debug_assert!(matches!(action, GoalAction::Save | GoalAction::Load));
        let (kind, _, call) = prepare_call(owner, goal, action, None, sim_world);
        (kind, call)
    }

    pub(in crate::units) fn archive_in(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        file: &mut ee_base::fs::GameFile,
        (major, minor): (u32, u32),
        sim_world: &mut crate::World,
    ) -> i32 {
        self.run_in(
            owner,
            GoalArgs::Version(major, minor),
            &mut EeUnitsGoalIo::default(),
            &GoalArchive::new(file),
            sim_world,
        ) as i32
    }

    /// SetOwner on an attack changes only its attacker. Other handlers
    /// (notably a calamity) can release references and must run after the borrow.
    pub(in crate::units) fn bind_owner(
        goals: &mut Goals,
        goal: impl Into<Option<GoalId>>,
        owner: Option<UnitHandle>,
    ) -> Option<Self> {
        let goal = goal.into();
        use crate::world::GoalKind;
        #[cfg(test)]
        if !goals.executes_orders() {
            return None;
        }
        let record = goals.get_mut(goal);
        if let Some(attack) = record.filter(|g| g.kind == EEUnitGoalKind::kGoalAttackUnit) {
            match &mut attack.state {
                GoalKind::AttackUnit(state) => state.attacker = owner,
                state => {
                    *state = GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
                        attacker: owner,
                        ..Default::default()
                    })
                }
            }
            return None;
        }
        // These goal kinds inherit the empty SetOwner. Keep the fallback for
        // missing or unknown kinds, which use the combat dispatcher's default.
        let record = goals.get(goal);
        if record.is_some_and(|g| {
            matches!(
                g.kind,
                EEUnitGoalKind::kGoalLocation
                    | EEUnitGoalKind::kGoalGather
                    | EEUnitGoalKind::kGoalBuildRepair
                    | EEUnitGoalKind::kGoalLoadGarrison
                    | EEUnitGoalKind::kGoalLoadTransport
                    | EEUnitGoalKind::kGoalExplore
                    | EEUnitGoalKind::kGoalPatrol
                    | EEUnitGoalKind::kGoalUnloadTransport
                    | EEUnitGoalKind::kGoalHealUnit
                    | EEUnitGoalKind::kGoalAttackGround
            )
        }) {
            return None;
        }
        Some(Self::from_record(goal, GoalAction::SetOwner, record))
    }

    pub(in crate::units) fn from_record(
        goal: impl Into<Option<GoalId>>,
        action: GoalAction,
        record: Option<&crate::world::Goal>,
    ) -> Self {
        Self { goal: goal.into(), action, dispatch: resolve_dispatch(record, action) }
    }

    pub(crate) fn invoke_in(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        args: GoalArgs,
        sim_world: &mut crate::World,
    ) -> i64 {
        let host = EeUnitsGoalHost::default();
        self.run_in(owner, args, &mut EeUnitsGoalIo::default(), &host, sim_world)
    }

    #[cfg(not(test))]
    pub(in crate::units) fn replace_for(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        [old, new]: [Option<UnitHandle>; 2],
        sim_world: &mut crate::World,
    ) {
        debug_assert!(matches!(self.action, GoalAction::ReplaceUnit));
        let args = GoalArgs::Replace { old, new, owner: unit };
        self.run_in(owner, args, &mut EeUnitsGoalIo::default(), &EeUnitsGoalHost::default(), sim_world);
    }

    pub(super) fn run_in(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        args: GoalArgs,
        io: &mut EeUnitsGoalIo,
        host: &dyn GoalContext,
        sim_world: &mut crate::World,
    ) -> i64 {
        use crate::units::rust_goal::{run_goal_in, run_record_in, OpHost};
        #[cfg(test)]
        if !sim_world.goals().executes_orders() {
            return 0;
        }
        let mut scoped = OpHost::with_owner(host, owner);
        // These bodies were copied out of a live goal.
        let live = || self.goal.expect("a prepared body has its goal");
        match self.dispatch {
            #[cfg(not(test))]
            Dispatch::Completion(check) => i64::from(check.finish(
                live(),
                args.unit().expect("a finished building's worker"),
                &mut scoped,
                sim_world,
            )),
            Dispatch::CastCondition(condition) => i64::from(condition.finish()),
            Dispatch::Combat(answer) => answer.run(owner, self.action, self.goal, args, io, host, sim_world),
            Dispatch::Checksum(value) => value,
            Dispatch::BuildDump(summary) => {
                summary.dump(&mut scoped);
                0
            }
            Dispatch::Kind(kind) => run_goal_in(owner, (self.action, kind), self.goal, args, io, host, sim_world),
            Dispatch::Archive(kind, base) => {
                run_record_in(scoped, (self.action, Some(kind)), self.goal, args, io, base, sim_world)
            }
            Dispatch::Build(read, b) => read.run(b, live(), args, io, &mut scoped, sim_world),
            Dispatch::Patrol(read, p) => read.run(p, args, io, &mut scoped, sim_world),
            Dispatch::Calamity(read, c) => read.run(c, args, io, &mut scoped, sim_world),
            Dispatch::Manifest(read, load) => read.run(&load, args, io, &mut scoped, sim_world),
            Dispatch::Unload(u) => u.run_in(owner, self.action, live(), args, io, &mut scoped, sim_world),
            Dispatch::Explore(read) => read.run(args, io, &mut scoped, sim_world),
            Dispatch::Gather(read, g) => read.run(g, args, io, &mut scoped, sim_world),
            Dispatch::Location(read, l) => read.run(l, args, io, &mut scoped, sim_world),
        }
    }
}

fn prepare_call(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    action: GoalAction,
    args: Option<GoalArgs>,
    sim_world: &crate::World,
) -> (Option<EEUnitGoalKind>, u32, GoalCall) {
    let goal = goal.into();
    read_goal(owner, goal, |record| record.prepare_targeted(goal, action, args), sim_world)
}

/// Format a goal through its normal debug action, after releasing the arena borrow.
pub(crate) fn debug_line(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    sim_world: &mut crate::World,
) -> String {
    let (_, _, call) = prepare_call(owner, goal, GoalAction::DebugLine, None, sim_world);
    let host = EeUnitsGoalHost::default();
    call.run_in(owner, GoalArgs::None, &mut EeUnitsGoalIo::default(), &host, sim_world);
    host.context.dump.into_inner()
}

/// Use the caller's diagnostic buffer with the arena that supplied the kind.
pub fn dump_goal(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    host: &EeUnitsGoalHost,
    sim_world: &mut crate::World,
) {
    let (_, _, call) = prepare_call(owner, goal, GoalAction::Dump, None, sim_world);
    call.run_in(owner, GoalArgs::None, &mut EeUnitsGoalIo::default(), host, sim_world);
}

#[cfg(not(test))]
pub fn capture_location_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: GoalId,
    sim_world: &mut crate::World,
) -> (Option<EEUnitGoalKind>, u32, [f32; 3]) {
    let (kind, id, call) = prepare_call(owner, goal, GoalAction::Location, None, sim_world);
    (kind, id, call.location_for_owner(owner, sim_world))
}

#[cfg(not(test))]
impl GoalCall {
    pub(in crate::units) fn location_for_owner(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> [f32; 3] {
        self.point_for_owner(owner, [0.; 3], sim_world)
    }
}

impl GoalCall {
    /// The dump seeds the output with the preceding point. Some actions
    /// only replace a subset of the three coordinates.
    pub(in crate::units) fn point_for_owner(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        seed: [f32; 3],
        sim_world: &mut crate::World,
    ) -> [f32; 3] {
        debug_assert!(matches!(self.action, GoalAction::Location | GoalAction::CalamityTargetLocation));
        self.point(owner, None, seed, sim_world)
    }

    pub(in crate::units) fn destination_for(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> [f32; 3] {
        debug_assert!(matches!(self.action, GoalAction::Destination));
        self.point(owner, unit, [0.; 3], sim_world)
    }

    fn point(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        seed: [f32; 3],
        sim_world: &mut crate::World,
    ) -> [f32; 3] {
        let mut io = EeUnitsGoalIo::default();
        io.f[..3].copy_from_slice(&seed);
        let host = EeUnitsGoalHost::default();
        self.run_in(owner, GoalArgs::Unit(unit), &mut io, &host, sim_world);
        [io.f[0], io.f[1], io.f[2]]
    }
}

/// Runs one body of `goal` in `owner` with a default `EeUnitsGoalIo`.
pub fn invoke_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    action: GoalAction,
    args: GoalArgs,
    sim_world: &mut crate::World,
) -> i64 {
    let mut local = EeUnitsGoalIo::default();
    invoke_io_in(owner, goal, action, args, &mut local, sim_world)
}

/// The action a unit starts when it takes `goal` (`GetStartAction`).
pub fn start_action_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    sim_world: &mut crate::World,
) -> EEUnitActionID {
    let action = invoke_in(owner, goal, GoalAction::StartAction, GoalArgs::None, sim_world);
    EEUnitActionID::from_id(action as u32).unwrap_or_default()
}

/// Runs one body of `goal` in `owner` with a caller-owned `EeUnitsGoalIo`.
pub fn invoke_io_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    action: GoalAction,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    sim_world: &mut crate::World,
) -> i64 {
    let (_, _, call) = prepare_call(owner, goal, action, Some(args), sim_world);
    call.run_in(owner, args, io, &EeUnitsGoalHost::default(), sim_world)
}
